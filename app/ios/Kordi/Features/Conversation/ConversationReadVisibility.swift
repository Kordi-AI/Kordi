import SwiftUI
import UIKit

struct MentionPresentationModifier: ViewModifier {
    let isPending: Bool
    let viewportFrame: CGRect
    let action: () -> Void

    @ViewBuilder
    func body(content: Content) -> some View {
        if #available(iOS 18.0, *) {
            content.onScrollVisibilityChange(threshold: 0.5) { isVisible in
                guard isPending, isVisible else { return }
                action()
            }
        } else {
            content.onGeometryChange(for: Bool.self) { [isPending, viewportFrame] geometry in
                isPending && geometry.frame(in: .global).intersects(viewportFrame)
            } action: { isVisible in
                if isVisible { action() }
            }
        }
    }
}

/// Visibility is separate from tail geometry: a reply can be readable while
/// the viewport remains slightly above the exact bottom scroll offset.
struct LatestMessageVisibilityModifier: ViewModifier {
    let messageID: String
    let isLatest: Bool
    let isEnabled: Bool
    let update: (Bool) -> Void

    func body(content: Content) -> some View {
        content.background {
            if isLatest && isEnabled {
                ConversationReadVisibilityProbe(messageID: messageID, mode: .latest, update: update)
            }
        }
        .onDisappear { update(false) }
    }
}

struct ConversationReadPresentation: Equatable {
    let conversationID: String
    let isPresented: Bool
    let isAppForeground: Bool
    let isAtLatest: Bool
    var threadRootID: String? = nil
    var visibleMessageID: String? = nil

    var canMarkRead: Bool {
        isPresented && isAppForeground && isAtLatest
    }

    func canMarkRead(latestMessageID: String?) -> Bool {
        canMarkRead && (visibleMessageID == nil || visibleMessageID == latestMessageID)
    }
}

extension AppModel {
    func presentationCanMarkRead(_ presentation: ConversationReadPresentation) -> Bool {
        guard presentation.canMarkRead, presentation.visibleMessageID != nil else { return presentation.canMarkRead }
        let displayed = ChatCallActivityTimeline.collapsingStatuses(in: messagesByConversation[presentation.conversationID] ?? [])
        let projection = MessageThreadProjection(messages: displayed)
        let timeline = presentation.threadRootID.flatMap { projection.thread(rootID: $0)?.messages } ?? projection.mainMessages
        return presentation.canMarkRead(latestMessageID: timeline.last?.id)
    }

    func latestIncomingMessageID(
        for conversation: ConversationSummary,
        throughSequence: Int64? = nil
    ) -> String? {
        messagesByConversation[conversation.id]?
            .last(where: { message in
                guard message.author != .me else { return false }
                return throughSequence.map { sequence in
                    message.conversationSequence.map { $0 <= sequence } ?? false
                } ?? true
            })?
            .id
    }

}

/// Store a content anchor, not a distance from the beginning of a lazy timeline.
/// Earlier rows can be measured differently on the next visit.
struct ConversationReadingAnchor: Equatable {
    let messageID: String
    let offsetFromViewportTop: CGFloat
}

// Bookkeeping is deliberately not observable: scrolling must not invalidate rows.
@MainActor
final class ConversationScrollPosition {
    private final class WeakRow {
        weak var view: UIView?
        init(_ view: UIView) { self.view = view }
    }
    private var rows: [String: WeakRow] = [:]
    private weak var scrollView: UIScrollView?
    private weak var contentView: UIView?
    private weak var navigationAnimator: ConversationTailScrollAnimator?
    private var initialPositioner: ConversationInitialPositioner?
    private var isAnchorCaptureScheduled = false
    var contentOffsetY: CGFloat?
    var isPositioningInitialTimeline = false
    var isTransitionCovered = false
    private(set) var readingAnchor: ConversationReadingAnchor?
    // Native rows can detach before SwiftUI delivers the conversation's exit.
    // Keep the last displayed anchor separately from the current live geometry.
    private(set) var lastVisibleReadingAnchor: ConversationReadingAnchor?
    /// The chat follows its latest message: it opened or went there, and the user
    /// has not scrolled away or navigated since. Size changes never end it, so a
    /// keyboard or a lazy stack's estimate cannot turn it into reading history.
    private(set) var isFollowingLatest = false {
        didSet { if isFollowingLatest != oldValue { onFollowingLatestChange?() } }
    }
    /// Scroll geometry reports at latest while following, so publish it again.
    var onFollowingLatestChange: (() -> Void)?

    func followLatest() { isFollowingLatest = true }
    func stopFollowingLatest() { isFollowingLatest = false }

    func positionInitialViewport(using position: @escaping () -> Bool) async -> Bool {
        let positioner = ConversationInitialPositioner(position: position)
        initialPositioner = positioner
        defer { if initialPositioner === positioner { initialPositioner = nil } }
        return await positioner.waitUntilPositioned()
    }

    func cancelInitialPositioning() {
        initialPositioner?.cancel()
    }

    func attachNavigationAnimator(_ animator: ConversationTailScrollAnimator) { navigationAnimator = animator }
    func cancelScrolling() {
        navigationAnimator?.cancel()
        isTransitionCovered = false
    }

    var isUserScrolling: Bool {
        guard let scrollView else { return false }
        return scrollView.isTracking || scrollView.isDragging || scrollView.isDecelerating
    }

    var contentFitsViewport: Bool {
        guard let scrollView, scrollView.window != nil,
              scrollView.contentSize.height > 0, scrollView.bounds.height > 0 else { return false }
        return scrollView.contentSize.height <= scrollView.bounds.inset(by: scrollView.adjustedContentInset).height + 1
    }

    var contentHeight: CGFloat? { contentView?.bounds.height }

    var shortContentAlignmentOffset: CGFloat {
        guard contentFitsViewport, let scrollView else { return 0 }
        return max(0, -scrollView.adjustedContentInset.top - scrollView.contentOffset.y)
    }

    func expansionLeadingSpace(topPadding: CGFloat) -> CGFloat? {
        guard let contentView, let scrollView, contentView.window === scrollView.window,
              contentView.window != nil else { return nil }
        return max(0, contentView.convert(.zero, to: scrollView).y - topPadding + shortContentAlignmentOffset)
    }

    func hasMountedMessages(_ messageIDs: [String]) -> Bool {
        guard let scrollView, scrollView.window != nil else { return false }
        return messageIDs.allSatisfy { id in
            guard let view = rows[id]?.view else { return false }
            return view.window === scrollView.window && view.isDescendant(of: scrollView) && view.bounds.height > 0
        }
    }

    var visibleHeight: CGFloat? {
        guard let scrollView, scrollView.window != nil else { return nil }
        let inset = scrollView.adjustedContentInset
        return scrollView.bounds.height - inset.top - inset.bottom
    }

    var currentOffsetY: CGFloat? {
        guard let scrollView, scrollView.window != nil else { return nil }
        return scrollView.contentOffset.y
    }

    /// The content offset that centers a mounted message, clamped to the scrollable range.
    func centeredOffsetY(forMessage messageID: String) -> CGFloat? {
        guard let scrollView, scrollView.window != nil,
              let row = rows[messageID]?.view, row.window === scrollView.window,
              row.isDescendant(of: scrollView), row.bounds.height > 0 else { return nil }
        let frame = row.convert(row.bounds, to: scrollView)
        let inset = scrollView.adjustedContentInset
        let visibleHeight = scrollView.bounds.height - inset.top - inset.bottom
        return ConversationTimelineScrollBehavior.clampedContentOffsetY(
            frame.midY - inset.top - visibleHeight / 2,
            contentHeight: scrollView.contentSize.height, containerHeight: scrollView.bounds.height,
            topInset: inset.top, bottomInset: inset.bottom
        )
    }

    /// Returns false when no native scroll view or animator is attached yet.
    func jumpToMessage(
        _ messageID: String,
        movingToOlder: Bool,
        reduceMotion: Bool,
        onRevealed: @escaping () -> Void
    ) -> Bool {
        guard let scrollView, scrollView.window != nil, let navigationAnimator else { return false }
        navigationAnimator.jumpToMessage(
            in: scrollView,
            contentView: contentView,
            movingToOlder: movingToOlder,
            reduceMotion: reduceMotion,
            targetOffsetY: { [weak self] in self?.centeredOffsetY(forMessage: messageID) },
            onRevealed: onRevealed
        )
        return true
    }

    /// Native UIKit scrolling keeps a message jump on the render thread instead of
    /// re-evaluating SwiftUI rows every animation frame.
    func setOffsetY(_ offsetY: CGFloat, animated: Bool) {
        guard let scrollView, scrollView.window != nil else { return }
        scrollView.setContentOffset(CGPoint(x: scrollView.contentOffset.x, y: offsetY), animated: animated)
    }

    func attach(to scrollView: UIScrollView, contentView: UIView? = nil) {
        self.scrollView = scrollView
        self.contentView = contentView
    }

    func register(_ view: UIView, messageID: String) {
        rows[messageID] = WeakRow(view)
    }

    func unregister(_ view: UIView, messageID: String) {
        if rows[messageID]?.view === view { rows[messageID] = nil }
    }

    func scheduleReadingAnchorCapture() {
        guard !isAnchorCaptureScheduled else { return }
        isAnchorCaptureScheduled = true
        DispatchQueue.main.async { [weak self] in
            guard let self else { return }
            self.isAnchorCaptureScheduled = false
            self.captureReadingAnchor()
        }
    }

    func captureReadingAnchor() {
        guard let scrollView, scrollView.window != nil else { return }
        let viewport = scrollView.bounds.inset(by: scrollView.adjustedContentInset)
        let candidates = rows.compactMap { id, row -> ConversationReadingAnchor? in
            guard let view = row.view, view.window === scrollView.window,
                  view.isDescendant(of: scrollView), view.bounds.height > 0 else { return nil }
            let frame = view.convert(view.bounds, to: scrollView)
            guard frame.intersection(viewport).height > 0 else { return nil }
            return ConversationReadingAnchor(messageID: id, offsetFromViewportTop: frame.minY - viewport.minY)
        }
        readingAnchor = candidates.min { $0.offsetFromViewportTop < $1.offsetFromViewportTop }
        if let readingAnchor { lastVisibleReadingAnchor = readingAnchor }
    }

    #if DEBUG
    func initialPositionDiagnostic(requiredMessageID: String?) -> String {
        let row = requiredMessageID.flatMap { rows[$0]?.view }
        let mounted = scrollView.flatMap { scroll in row.map { $0.isDescendant(of: scroll) } } ?? false
        return "scroll=\(scrollView != nil) window=\(scrollView?.window != nil) rows=\(rows.count) required=\(row != nil) mounted=\(mounted) rowHeight=\(Int(row?.bounds.height ?? 0)) contentHeight=\(Int(scrollView?.contentSize.height ?? 0)) viewport=\(Int(scrollView?.bounds.height ?? 0)) offset=\(Int(scrollView?.contentOffset.y ?? 0))"
    }
    #endif

    var viewportFrameInWindow: CGRect = .zero

    func isMessageBottomVisible(_ messageID: String?) -> Bool {
        guard let messageID, let row = rows[messageID]?.view,
              let window = row.window, let scrollView, scrollView.window === window,
              row.isDescendant(of: scrollView), row.bounds.height > 0 else { return false }
        let frame = row.convert(row.bounds, to: window)
        let viewport = viewportFrameInWindow.isEmpty
            ? scrollView.convert(scrollView.bounds.inset(by: scrollView.adjustedContentInset), to: window)
            : viewportFrameInWindow
        return frame.intersects(viewport) && frame.maxY > viewport.minY && frame.maxY <= viewport.maxY + 1
    }

    /// The row's frame in the scroll view while the stack draws it. A native lazy
    /// stack can keep a hidden cell with a stale frame for a row it no longer draws.
    private func drawnFrame(of messageID: String?) -> CGRect? {
        guard let scrollView, let row = messageID.flatMap({ rows[$0]?.view }),
              row.window != nil, row.window === scrollView.window, row.bounds.height > 0 else { return nil }
        var view = row
        while view !== scrollView {
            guard !view.isHidden, let superview = view.superview else { return nil }
            view = superview
        }
        return row.convert(row.bounds, to: scrollView)
    }

    /// The row's end is drawn in the viewport.
    func isMessageDisplayedAtBottom(_ messageID: String?) -> Bool {
        isMessageBottomVisible(messageID) && drawnFrame(of: messageID) != nil
    }

    /// The offset that ends the viewport at a drawn row plus `trailingSpace`, the
    /// timeline content below it. A lazy stack estimates unmeasured rows from
    /// measured ones, so after a tall row its contentSize can run far past the
    /// latest row. Nil unless that estimate would leave more than half the viewport
    /// empty; the stack corrects a smaller one once the content end is in view.
    func latestRowOffsetY(_ messageID: String?, trailingSpace: CGFloat) -> CGFloat? {
        guard let scrollView, let frame = drawnFrame(of: messageID) else { return nil }
        let inset = scrollView.adjustedContentInset
        let offsetY = max(-inset.top, frame.maxY + trailingSpace - scrollView.bounds.height + inset.bottom)
        let visibleHeight = scrollView.bounds.height - inset.top - inset.bottom
        return ConversationTailScrollAnimator.targetOffset(in: scrollView) - offsetY > visibleHeight / 2 ? offsetY : nil
    }

    /// The offset that shows the latest message: the content end, or the drawn
    /// latest row's end plus `trailingSpace` when the stack's estimate runs past it.
    func latestFollowOffsetY(_ messageID: String?, trailingSpace: CGFloat) -> CGFloat? {
        guard let scrollView, scrollView.window != nil, scrollView.bounds.height > 0 else { return nil }
        let end = ConversationTailScrollAnimator.targetOffset(in: scrollView)
        guard let frame = drawnFrame(of: messageID) else { return end }
        let inset = scrollView.adjustedContentInset
        let rowEnd = max(-inset.top, frame.maxY + trailingSpace - scrollView.bounds.height + inset.bottom)
        return end - rowEnd > 1 ? rowEnd : end
    }

    /// The drawn row's end while it is in the viewport.
    func displayedBottom(of messageID: String?) -> CGFloat? {
        guard isMessageDisplayedAtBottom(messageID) else { return nil }
        return drawnFrame(of: messageID)?.maxY
    }

    /// The latest row can be missing while earlier rows fill the viewport, for
    /// example after the keyboard shrank the viewport during the opening and the
    /// stack dropped the rows below it. Look one viewport further toward the end
    /// so the stack creates them again. False when no row is drawn in view.
    @discardableResult
    func revealRowsBelowViewport() -> Bool {
        guard let scrollView, scrollView.window != nil else { return false }
        let viewport = scrollView.bounds.inset(by: scrollView.adjustedContentInset)
        guard rows.keys.contains(where: { drawnFrame(of: $0)?.intersects(viewport) == true }) else { return false }
        let offsetY = min(ConversationTailScrollAnimator.targetOffset(in: scrollView),
                          scrollView.contentOffset.y + viewport.height)
        if offsetY > scrollView.contentOffset.y + 0.5 {
            scrollView.setContentOffset(CGPoint(x: scrollView.contentOffset.x, y: offsetY), animated: false)
        }
        return true
    }

    /// A lazy stack can settle at an estimated end where it draws no rows and never
    /// creates the latest one. Bring rows into that empty viewport so the stack
    /// creates and measures the rows after them: center the last drawn row when it
    /// lies above, or look `step` viewports higher when no row is drawn at all.
    func revealRowsInEmptyViewport(step: Int) {
        guard let scrollView, scrollView.window != nil else { return }
        let inset = scrollView.adjustedContentInset
        let viewport = scrollView.bounds.inset(by: inset)
        let frames = rows.keys.compactMap { drawnFrame(of: $0) }
        guard !frames.contains(where: { $0.intersects(viewport) }) else { return }
        let offsetY: CGFloat
        if let last = frames.max(by: { $0.maxY < $1.maxY }) {
            guard last.maxY < viewport.minY else { return }
            offsetY = last.maxY - inset.top - viewport.height / 2
        } else {
            offsetY = scrollView.contentOffset.y - viewport.height * CGFloat(step)
        }
        scrollView.setContentOffset(CGPoint(x: scrollView.contentOffset.x, y: max(-inset.top, offsetY)), animated: false)
    }

    /// `trailingSpace` is the timeline content below the required row.
    func positionAtLatest(requiredMessageID: String? = nil, trailingSpace: CGFloat = 0) -> Bool {
        guard let scrollView, scrollView.window != nil,
              !scrollView.isTracking, !scrollView.isDragging,
              scrollView.bounds.height > 0, scrollView.contentSize.height > 0 else { return false }
        scrollView.layoutIfNeeded()
        var target = ConversationTailScrollAnimator.targetOffset(in: scrollView)
        if let requiredMessageID {
            guard let row = rows[requiredMessageID]?.view,
                  row.window === scrollView.window, row.isDescendant(of: scrollView),
                  row.bounds.height > 0 else {
                if !revealRowsBelowViewport() { revealRowsInEmptyViewport(step: 1) }
                return false
            }
            if let rowTarget = latestRowOffsetY(requiredMessageID, trailingSpace: trailingSpace) {
                target = min(target, rowTarget)
            }
        }
        guard abs(scrollView.contentOffset.y - target) > 1 else { return true }
        scrollView.setContentOffset(CGPoint(x: scrollView.contentOffset.x, y: target), animated: false)
        return false
    }

    /// Return true only when a subsequent layout already has the saved position.
    /// The caller materializes the identity first, then waits for settled layout.
    func restore(_ anchor: ConversationReadingAnchor) -> Bool {
        guard let scrollView, scrollView.window != nil,
              !scrollView.isTracking, !scrollView.isDragging,
              let row = rows[anchor.messageID]?.view, row.window === scrollView.window,
              row.isDescendant(of: scrollView), row.bounds.height > 0 else { return false }
        let frame = row.convert(row.bounds, to: scrollView)
        let target = ConversationTimelineScrollBehavior.clampedContentOffsetY(
            frame.minY - scrollView.adjustedContentInset.top - anchor.offsetFromViewportTop,
            contentHeight: scrollView.contentSize.height, containerHeight: scrollView.bounds.height,
            topInset: scrollView.adjustedContentInset.top, bottomInset: scrollView.adjustedContentInset.bottom
        )
        guard abs(scrollView.contentOffset.y - target) > 1 else { return true }
        scrollView.setContentOffset(CGPoint(x: scrollView.contentOffset.x, y: target), animated: false)
        return false
    }
}

/// Position on display frames, with no timer-based quiet period. Cancellation
/// belongs to the opening task so a dismissed chat cannot finish revealing later.
@MainActor
final class ConversationInitialPositioner: NSObject {
    private let position: () -> Bool
    private var displayLink: CADisplayLink?
    private var completion: ((Bool) -> Void)?
    private var deadline: CFTimeInterval = 0
    private var stableFrames = 0
    private var frames = 0

    init(position: @escaping () -> Bool) {
        self.position = position
    }

    func waitUntilPositioned() async -> Bool {
        await withTaskCancellationHandler {
            await withCheckedContinuation { continuation in
                guard !Task.isCancelled else { continuation.resume(returning: false); return }
                completion = { continuation.resume(returning: $0) }
                deadline = CACurrentMediaTime() + 2
                let link = CADisplayLink(target: self, selector: #selector(beforeDisplay))
                displayLink = link
                link.add(to: .main, forMode: .common)
            }
        } onCancel: {
            Task { @MainActor in self.finish(false) }
        }
    }

    func cancel() { finish(false) }

    @objc private func beforeDisplay() {
        frames += 1
        stableFrames = position() ? stableFrames + 1 : 0
        if stableFrames >= 2 { finish(true) }
        // A stalled main thread can deliver only a frame or two before the
        // deadline. Give up only after layout has had several frames to settle.
        else if CACurrentMediaTime() >= deadline, frames >= 30 { finish(false) }
    }

    private func finish(_ positioned: Bool) {
        displayLink?.invalidate()
        displayLink = nil
        let completion = completion
        self.completion = nil
        completion?(positioned)
    }
}

/// Capture bottom affinity before content-size mutation. By the next SwiftUI
/// update the viewport can already look scrolled away because the reply grew.
@MainActor
final class ConversationContentResizeFollower: NSObject {
    var isEnabled = false {
        didSet { if !isEnabled { cancelPendingFollow() } }
    }
    /// A chat that follows its latest message keeps following when a resize has
    /// already moved its content end out of view.
    var isFollowingLatest: () -> Bool = { false }
    private weak var scrollView: UIScrollView?
    private weak var contentView: UIView?
    private var observation: NSKeyValueObservation?
    private var offsetObservation: NSKeyValueObservation?
    private var isChangingContentSize = false
    private var onFollow: (() -> Void)?
    private var wasAtLatest = false
    private var wasFollowingLatest = false
    private var followScheduled = false
    private var generation = 0

    func connect(to scrollView: UIScrollView, contentView: UIView? = nil, onFollow: @escaping () -> Void) {
        self.contentView = contentView
        self.onFollow = onFollow
        guard self.scrollView !== scrollView else { return }
        disconnect()
        self.onFollow = onFollow
        self.contentView = contentView
        self.scrollView = scrollView
        scrollView.panGestureRecognizer.addTarget(self, action: #selector(userDidPan))
        observation = scrollView.observe(\.contentSize, options: [.old, .new, .prior]) { [weak self, weak scrollView] _, change in
            MainActor.assumeIsolated {
                guard let self, let scrollView, self.isEnabled else { return }
                if change.isPrior {
                    self.isChangingContentSize = true
                    self.wasAtLatest = scrollView.contentOffset.y >= ConversationTailScrollAnimator.targetOffset(in: scrollView) - 12
                    self.wasFollowingLatest = self.isFollowingLatest()
                    return
                }
                self.isChangingContentSize = false
                guard let old = change.oldValue, let new = change.newValue,
                      abs(new.height - old.height) > 0.5, self.wasAtLatest || self.wasFollowingLatest,
                      !self.followScheduled else { return }
                self.followScheduled = true
                let generation = self.generation
                let wasAtLatest = self.wasAtLatest
                DispatchQueue.main.async { [weak self, weak scrollView] in
                    guard let self, let scrollView, self.generation == generation else { return }
                    self.followScheduled = false
                    // A move into history can end following before this runs.
                    guard wasAtLatest || self.isFollowingLatest() else { return }
                    guard self.isEnabled, scrollView.window != nil,
                          !scrollView.isTracking, !scrollView.isDragging, !scrollView.isDecelerating else { return }
                    let visibleHeight = scrollView.bounds.height - scrollView.adjustedContentInset.top - scrollView.adjustedContentInset.bottom
                    let contentHeight = self.contentView?.bounds.height ?? scrollView.contentSize.height
                    // Check after layout: short stacks align their own origin,
                    // but a new reply can make previously short content overflow.
                    guard contentHeight > visibleHeight + 1 else { return }
                    self.onFollow?()
                }
            }
        }
        offsetObservation = scrollView.observe(\.contentOffset, options: [.old, .new]) { [weak self, weak scrollView] _, change in
            MainActor.assumeIsolated {
                guard let self, let scrollView, self.followScheduled, !self.isChangingContentSize,
                      let old = change.oldValue, let new = change.newValue,
                      new.y < old.y - 1,
                      new.y < ConversationTailScrollAnimator.targetOffset(in: scrollView) - 12 else { return }
                // Quote and mention navigation have no pan gesture. A newer
                // move into history takes precedence over a queued tail follow.
                self.cancelPendingFollow()
            }
        }
    }

    @objc private func userDidPan(_ gesture: UIPanGestureRecognizer) {
        if gesture.state == .began { cancelPendingFollow() }
    }

    private func cancelPendingFollow() {
        generation &+= 1
        followScheduled = false
        wasAtLatest = false
        wasFollowingLatest = false
        isChangingContentSize = false
    }

    func disconnect() {
        cancelPendingFollow()
        observation = nil
        offsetObservation = nil
        scrollView?.panGestureRecognizer.removeTarget(self, action: #selector(userDidPan))
        scrollView = nil
        contentView = nil
        onFollow = nil
    }
}

/// Keep the reading position while the keyboard or another input surface
/// resizes the transcript. A chat that follows its latest message stays there;
/// otherwise the visible bottom stays in place. The follow state decides, not
/// geometry: SwiftUI resizes the transcript before UIKit reports the keyboard,
/// and the stack re-estimates rows the smaller viewport leaves, so the content
/// end can already lie far below the viewport when the notification arrives.
@MainActor
final class ConversationViewportFollower: NSObject {
    weak var scrollPosition: ConversationScrollPosition?
    var latestMessageID: String?
    /// The timeline content below the latest row.
    var trailingSpace: CGFloat = 0
    /// Another motion, such as Go to latest or a send, owns the offset.
    var isViewportControlled: () -> Bool = { false }
    var onKeyboardWillAnimate: ((CFTimeInterval) -> Void)?
    var preservesReadingPosition = false {
        didSet {
            guard preservesReadingPosition != oldValue else { return }
            if preservesReadingPosition {
                // A chat can be revealed a point above its end. Pin it, so
                // SwiftUI's own bottom anchor also follows the next resize.
                settleAtLatest()
            } else {
                pendingVisibleBottom = nil
                stopSettling()
            }
        }
    }
    var isSettling: Bool { settleLink != nil }

    private weak var observedScrollView: UIScrollView?
    private var boundsObservation: NSKeyValueObservation?
    private var offsetObservation: NSKeyValueObservation?
    private var keyboardObserver: NSObjectProtocol?
    private var keyboardAnimationDeadline: CFTimeInterval = 0
    private var keyboardResizeDeadline: CFTimeInterval = 0
    private var keyboardWasAtLatest = false
    private var keyboardAnimationOptions: UIView.AnimationOptions = []
    private var pendingVisibleBottom: CGFloat?
    private var resizeGeneration = 0
    private var isMovingOffset = false
    private var isHistoryMoveCheckScheduled = false
    private var historyMoveDistance: CGFloat = 0
    private var historyMoveViewportHeight: CGFloat = 0
    private var settleLink: CADisplayLink?
    private var settleDeadline: CFTimeInterval = 0
    private var settleSample: SettleSample?
    private var settledFrames = 0
    private var restLink: CADisplayLink?
    private var restDeadline: CFTimeInterval = 0

    private struct SettleSample: Equatable {
        let contentHeight: CGFloat
        let viewportHeight: CGFloat
        let latestBottom: CGFloat?
    }

    /// The opening's positioner owns the offset until the reveal, but a resize
    /// during positioning still follows the latest message.
    private var followsLatest: Bool {
        guard let scrollPosition, scrollPosition.isFollowingLatest, !isViewportControlled() else { return false }
        return preservesReadingPosition || scrollPosition.isPositioningInitialTimeline
    }

    func observe(_ scrollView: UIScrollView) {
        guard observedScrollView !== scrollView else { return }
        stop()
        observedScrollView = scrollView
        scrollView.panGestureRecognizer.addTarget(self, action: #selector(userDidPan))
        keyboardObserver = NotificationCenter.default.addObserver(
            forName: UIResponder.keyboardWillChangeFrameNotification, object: nil, queue: .main
        ) { [weak self, weak scrollView] notification in
            guard let self, let scrollView else { return }
            let now = CACurrentMediaTime()
            if now >= self.keyboardResizeDeadline {
                self.keyboardWasAtLatest = scrollView.bounds.maxY + 12
                    >= scrollView.contentSize.height + scrollView.adjustedContentInset.bottom
            }
            let duration = notification.userInfo?[UIResponder.keyboardAnimationDurationUserInfoKey] as? Double ?? 0
            let curve = notification.userInfo?[UIResponder.keyboardAnimationCurveUserInfoKey] as? UInt ?? 0
            self.keyboardAnimationDeadline = now + duration
            self.onKeyboardWillAnimate?(self.keyboardAnimationDeadline)
            self.keyboardResizeDeadline = now + max(duration, 0.1) + 0.1
            self.keyboardAnimationOptions = [.beginFromCurrentState, .allowUserInteraction,
                UIView.AnimationOptions(rawValue: curve << 16)]
            // The transcript can already have its new size. Follow through the
            // keyboard animation and the measurements after it.
            self.settleAtLatest()
        }
        // Observe the layer: UIKit does not publish every frame-driven bounds
        // resize through UIView KVO. Content offset changes alone are ignored.
        boundsObservation = scrollView.layer.observe(\.bounds, options: [.old, .new]) { [weak self, weak scrollView] _, change in
            guard let self, let scrollView, let old = change.oldValue, let new = change.newValue,
                  old.size.height != new.size.height else { return }
            self.resizeGeneration &+= 1
            let generation = self.resizeGeneration
            guard self.preservesReadingPosition || self.followsLatest, old.height > 0,
                  abs(old.width - new.width) < 1,
                  !scrollView.isTracking, !scrollView.isDragging, !scrollView.isDecelerating else {
                self.pendingVisibleBottom = nil
                return
            }
            // Capture the reading position before the input surface changes.
            // At latest, follow the latest message; in history, keep the same
            // visible bottom instead of covering those messages.
            let bottom = self.pendingVisibleBottom ?? old.maxY
            self.pendingVisibleBottom = bottom
            DispatchQueue.main.async { [weak self, weak scrollView] in
                guard let self, let scrollView, self.resizeGeneration == generation,
                      self.observedScrollView === scrollView else { return }
                self.pendingVisibleBottom = nil
                guard !scrollView.isTracking, !scrollView.isDragging, !scrollView.isDecelerating else { return }
                if self.followsLatest {
                    // A slow device can lay out the new size outside the keyboard's
                    // own timing, so a following chat follows any resize.
                    if let targetY = self.scrollPosition?.latestFollowOffsetY(self.latestMessageID, trailingSpace: self.trailingSpace) {
                        self.move(scrollView, to: targetY)
                    }
                    self.settleAtLatest()
                    return
                }
                guard self.preservesReadingPosition, !self.isViewportControlled() else { return }
                // A reader keeps its visible bottom through every resize, not only
                // inside the keyboard's timing: the composer grows and shrinks with
                // focus on its own animation, which a slow device lays out after the
                // keyboard. A chat at its content end stays there: SwiftUI's bottom
                // anchor moves its offset before publishing the resize, and can
                // deliver the keyboard notification in the same layout.
                let contentEnd = scrollView.contentSize.height + scrollView.adjustedContentInset.bottom
                let keepsEnd = abs(scrollView.bounds.maxY - contentEnd) <= 0.5
                    || (self.keyboardWasAtLatest && CACurrentMediaTime() < self.keyboardResizeDeadline)
                let targetY = ConversationTimelineScrollBehavior.clampedContentOffsetY(
                    keepsEnd ? contentEnd - scrollView.bounds.height : bottom - scrollView.bounds.height,
                    contentHeight: scrollView.contentSize.height,
                    containerHeight: scrollView.bounds.height,
                    topInset: scrollView.adjustedContentInset.top,
                    bottomInset: scrollView.adjustedContentInset.bottom
                )
                self.move(scrollView, to: targetY)
            }
        }
        offsetObservation = scrollView.observe(\.contentOffset, options: [.old, .new]) { [weak self, weak scrollView] _, change in
            MainActor.assumeIsolated {
                guard let self, let scrollView, !self.isMovingOffset, let old = change.oldValue, let new = change.newValue,
                      new.y < old.y - 1, self.scrollPosition?.isFollowingLatest == true else { return }
                self.scheduleHistoryMoveCheck(in: scrollView, distance: old.y - new.y)
            }
        }
    }

    /// A move into history without a drag, such as a tap on the status bar, an
    /// accessibility scroll or a programmatic offset, also ends following once it
    /// leaves the 12 pt latest rule. Check after layout: SwiftUI moves the offset
    /// up before it grows the viewport, as when the keyboard closes, and the lazy
    /// stack can re-estimate the end in the same layout. A viewport that changed
    /// meanwhile explains the distance itself, and following continues.
    private func scheduleHistoryMoveCheck(in scrollView: UIScrollView, distance: CGFloat) {
        if !isHistoryMoveCheckScheduled {
            historyMoveDistance = 0
            historyMoveViewportHeight = scrollView.bounds.height
        }
        historyMoveDistance += distance
        guard !isHistoryMoveCheckScheduled else { return }
        isHistoryMoveCheckScheduled = true
        DispatchQueue.main.async { [weak self] in
            guard let self else { return }
            self.isHistoryMoveCheckScheduled = false
            guard self.historyMoveDistance > 12,
                  let scrollView = self.observedScrollView, let scrollPosition = self.scrollPosition,
                  scrollPosition.isFollowingLatest, !scrollPosition.isPositioningInitialTimeline,
                  !self.isViewportControlled(),
                  abs(scrollView.bounds.height - self.historyMoveViewportHeight) < 0.5,
                  let targetY = scrollPosition.latestFollowOffsetY(self.latestMessageID, trailingSpace: self.trailingSpace),
                  targetY - scrollView.contentOffset.y > 12 else { return }
            scrollPosition.stopFollowingLatest()
        }
    }

    func cancelAdjustment() {
        resizeGeneration &+= 1
        pendingVisibleBottom = nil
    }

    func stop() {
        cancelAdjustment()
        stopSettling()
        stopWatchingForRest()
        boundsObservation?.invalidate()
        boundsObservation = nil
        offsetObservation = nil
        observedScrollView?.panGestureRecognizer.removeTarget(self, action: #selector(userDidPan))
        observedScrollView = nil
        if let keyboardObserver { NotificationCenter.default.removeObserver(keyboardObserver) }
        keyboardObserver = nil
    }

    /// Pin a following chat to its latest message on display frames until the
    /// latest row's measured end stops moving. A lazy stack keeps correcting its
    /// estimates for a few frames after a resize.
    func settleAtLatest() {
        guard followsLatest, scrollPosition?.isPositioningInitialTimeline != true,
              let scrollView = observedScrollView, scrollView.window != nil else { return }
        settleDeadline = CACurrentMediaTime() + 2
        settleSample = nil
        settledFrames = 0
        guard settleLink == nil else { return }
        let link = CADisplayLink(target: self, selector: #selector(settleBeforeDisplay))
        settleLink = link
        link.add(to: .main, forMode: .common)
    }

    @objc private func settleBeforeDisplay() {
        let now = CACurrentMediaTime()
        guard let scrollView = observedScrollView, scrollView.window != nil, now < settleDeadline,
              let scrollPosition, scrollPosition.isFollowingLatest, preservesReadingPosition,
              !scrollView.isTracking, !scrollView.isDragging, !scrollView.isDecelerating else {
            stopSettling()
            return
        }
        // Another motion owns the offset, or a move into history is pending its check.
        guard !isViewportControlled(), !isHistoryMoveCheckScheduled,
              let targetY = scrollPosition.latestFollowOffsetY(latestMessageID, trailingSpace: trailingSpace) else {
            settleSample = nil; settledFrames = 0
            return
        }
        if abs(scrollView.contentOffset.y - targetY) > 0.5 {
            move(scrollView, to: targetY)
            settleSample = nil; settledFrames = 0
            return
        }
        guard now >= keyboardAnimationDeadline else {
            settleSample = nil; settledFrames = 0
            return
        }
        let sample = SettleSample(
            contentHeight: scrollView.contentSize.height,
            viewportHeight: scrollView.bounds.height,
            latestBottom: scrollPosition.displayedBottom(of: latestMessageID)
        )
        let isLatestShown = latestMessageID == nil || sample.latestBottom != nil
        settledFrames = sample == settleSample && isLatestShown ? settledFrames + 1 : 0
        settleSample = sample
        if settledFrames >= 4 { stopSettling() }
    }

    private func stopSettling() {
        settleLink?.invalidate()
        settleLink = nil
        settleSample = nil
        settledFrames = 0
    }

    /// Ride the keyboard's curve while it animates; otherwise move before display.
    private func move(_ scrollView: UIScrollView, to targetY: CGFloat) {
        let update = {
            self.isMovingOffset = true
            scrollView.contentOffset = CGPoint(x: scrollView.contentOffset.x, y: targetY)
            self.isMovingOffset = false
        }
        let remaining = keyboardAnimationDeadline - CACurrentMediaTime()
        if remaining > 0 {
            UIView.animate(withDuration: remaining, delay: 0, options: keyboardAnimationOptions, animations: update)
        } else {
            UIView.performWithoutAnimation(update)
        }
    }

    @objc private func userDidPan(_ gesture: UIPanGestureRecognizer) {
        switch gesture.state {
        case .began: userBeganScrolling()
        case .ended, .cancelled, .failed: watchForRest()
        default: break
        }
    }

    /// The user's own scroll decides again whether the chat follows its latest message.
    func userBeganScrolling() {
        scrollPosition?.stopFollowingLatest()
        stopSettling()
        stopWatchingForRest()
    }

    /// A scroll that comes to rest at the latest message follows it again.
    func userScrollDidComeToRest() {
        guard preservesReadingPosition, let scrollView = observedScrollView, let scrollPosition,
              let targetY = scrollPosition.latestFollowOffsetY(latestMessageID, trailingSpace: trailingSpace),
              scrollView.contentOffset.y >= targetY - 12 else { return }
        scrollPosition.followLatest()
    }

    private func watchForRest() {
        restDeadline = CACurrentMediaTime() + 5
        guard restLink == nil else { return }
        let link = CADisplayLink(target: self, selector: #selector(restBeforeDisplay))
        restLink = link
        link.add(to: .main, forMode: .common)
    }

    @objc private func restBeforeDisplay() {
        guard let scrollView = observedScrollView else {
            stopWatchingForRest()
            return
        }
        let isMoving = scrollView.isTracking || scrollView.isDragging || scrollView.isDecelerating
        guard !isMoving || CACurrentMediaTime() >= restDeadline else { return }
        stopWatchingForRest()
        if !isMoving { userScrollDidComeToRest() }
    }

    private func stopWatchingForRest() {
        restLink?.invalidate()
        restLink = nil
    }
}

/// SwiftUI can update a representable before inserting it below its scroll view.
/// Resolve again when UIKit attaches or lays out that hierarchy, without needing
/// another model update to make the scroll bridge live.
@MainActor
final class ConversationScrollAttachmentView: UIView {
    var onResolveScrollView: ((UIScrollView) -> Void)?
    private weak var resolvedScrollView: UIScrollView?
    private var resolutionScheduled = false
    private var needsUpdate = false

    func scheduleScrollViewResolution(updating: Bool = false) {
        needsUpdate = needsUpdate || updating
        guard !resolutionScheduled else { return }
        resolutionScheduled = true
        DispatchQueue.main.async { [weak self] in
            guard let self else { return }
            self.resolutionScheduled = false
            guard self.window != nil, let scrollView = self.enclosingScrollView,
                  scrollView.bounds.width > 0, scrollView.bounds.height > 0 else { return }
            guard self.needsUpdate || self.resolvedScrollView !== scrollView else { return }
            self.needsUpdate = false
            self.resolvedScrollView = scrollView
            self.onResolveScrollView?(scrollView)
        }
    }

    private var enclosingScrollView: UIScrollView? {
        var ancestor = superview
        while let view = ancestor {
            if let scrollView = view as? UIScrollView { return scrollView }
            ancestor = view.superview
        }
        return nil
    }

    override func didMoveToSuperview() {
        super.didMoveToSuperview()
        scheduleScrollViewResolution()
    }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        if window == nil { resolvedScrollView = nil }
        scheduleScrollViewResolution()
    }

    override func layoutSubviews() {
        super.layoutSubviews()
        scheduleScrollViewResolution()
    }
}

/// Weak row references allow capture after native layout without a geometry
/// preference or a scroll observer on every message.
struct ConversationReadingAnchorProbe: UIViewRepresentable {
    let messageID: String
    let position: ConversationScrollPosition

    func makeUIView(context: Context) -> ProbeView {
        let view = ProbeView()
        view.isUserInteractionEnabled = false
        return view
    }

    func makeCoordinator() -> Coordinator { Coordinator() }

    func updateUIView(_ view: ProbeView, context: Context) {
        if let previous = context.coordinator.messageID, previous != messageID {
            position.unregister(view, messageID: previous)
        }
        context.coordinator.messageID = messageID
        context.coordinator.position = position
        view.position = position
        position.register(view, messageID: messageID)
        position.scheduleReadingAnchorCapture()
    }

    static func dismantleUIView(_ view: ProbeView, coordinator: Coordinator) {
        if let id = coordinator.messageID { coordinator.position?.unregister(view, messageID: id) }
        view.position = nil
    }

    final class ProbeView: UIView {
        weak var position: ConversationScrollPosition?

        override func didMoveToWindow() {
            super.didMoveToWindow()
            if window != nil { position?.scheduleReadingAnchorCapture() }
        }

        override func layoutSubviews() {
            super.layoutSubviews()
            if window != nil { position?.scheduleReadingAnchorCapture() }
        }
    }

    final class Coordinator {
        var messageID: String?
        weak var position: ConversationScrollPosition?
    }
}

struct ConversationScrollGeometrySnapshot: Equatable {
    let isAtLatest: Bool
    let contentOffsetY: CGFloat
    let minimumOffsetY: CGFloat
    let maximumOffsetY: CGFloat
    let isValid: Bool
    var latestMessageBottomVisible: Bool = false
}


extension ConversationInitialViewport {
    var readAnchorID: String? {
        guard case let .resumed(id) = self else { return nil }
        return id
    }
}

struct InitialReadAnchorModifier: ViewModifier {
    let messageID: String
    let isAnchor: Bool
    let positioned: () -> Void

    func body(content: Content) -> some View {
        content.background {
            if isAnchor {
                ConversationReadVisibilityProbe(messageID: messageID, mode: .initialAnchor) { restored in
                    if restored { positioned() }
                }
            }
        }
    }
}

/// Sample UIKit after layout, outside SwiftUI's preference evaluation. Reading
/// global geometry for every row can create a layout cycle during keyboard moves.
/// Only the latest message and the initial restore anchor install these probes.
struct ConversationReadVisibilityProbe: UIViewRepresentable {
    enum Mode { case latest, initialAnchor }
    let messageID: String
    let mode: Mode
    let update: (Bool) -> Void

    func makeUIView(context: Context) -> ProbeView {
        let view = ProbeView()
        view.isUserInteractionEnabled = false
        return view
    }

    func updateUIView(_ view: ProbeView, context: Context) {
        view.configure(messageID: messageID, mode: mode, update: update)
    }

    static func dismantleUIView(_ view: ProbeView, coordinator: ()) {
        view.disconnect()
    }

    @MainActor
    final class ProbeView: UIView {
        private weak var scrollView: UIScrollView?
        private var observations: [NSKeyValueObservation] = []
        private var messageID: String?
        private var mode: Mode = .latest
        private var update: ((Bool) -> Void)?
        private var lastVisible: Bool?
        private var sampleScheduled = false

        func configure(messageID: String, mode: Mode, update: @escaping (Bool) -> Void) {
            if self.messageID != messageID || self.mode != mode {
                invalidateVisibility()
                self.messageID = messageID
                self.mode = mode
            }
            self.update = update
            scheduleSample()
        }

        override func didMoveToWindow() {
            super.didMoveToWindow()
            scheduleSample()
        }

        override func didMoveToSuperview() {
            super.didMoveToSuperview()
            scheduleSample()
        }

        override func layoutSubviews() {
            super.layoutSubviews()
            scheduleSample()
        }

        nonisolated private func scheduleObservedSample() {
            DispatchQueue.main.async { [weak self] in self?.scheduleSample() }
        }

        private func scheduleSample() {
            guard !sampleScheduled else { return }
            sampleScheduled = true
            DispatchQueue.main.async { [weak self] in
                guard let self else { return }
                self.sampleScheduled = false
                guard self.update != nil else { return }
                self.sample()
            }
        }

        private func sample() {
            var ancestor = superview
            while let current = ancestor, !(current is UIScrollView) {
                ancestor = current.superview
            }
            let enclosing = ancestor as? UIScrollView
            if scrollView !== enclosing {
                observations = []
                scrollView = enclosing
                if let enclosing {
                    observations = [
                        enclosing.observe(\.contentOffset) { [weak self] _, _ in self?.scheduleObservedSample() },
                        enclosing.observe(\.contentSize) { [weak self] _, _ in self?.scheduleObservedSample() },
                        enclosing.observe(\.bounds) { [weak self] _, _ in self?.scheduleObservedSample() },
                        enclosing.observe(\.adjustedContentInset) { [weak self] _, _ in self?.scheduleObservedSample() }
                    ]
                }
            }
            let visible = isVisible()
            guard lastVisible != visible else { return }
            lastVisible = visible
            update?(visible)
        }

        private func isVisible() -> Bool {
            guard window != nil, let scrollView, scrollView.window === window,
                  bounds.height > 0 else { return false }
            let frame = convert(bounds, to: scrollView)
            let viewport = scrollView.bounds.inset(by: scrollView.adjustedContentInset)
            let intersection = frame.intersection(viewport)
            guard !intersection.isNull, intersection.height > 0 else { return false }
            switch mode {
            case .latest:
                return intersection.height >= frame.height * 0.5
            case .initialAnchor:
                let delta = frame.midY - viewport.midY
                let minimum = -scrollView.adjustedContentInset.top
                let maximum = max(minimum, scrollView.contentSize.height - scrollView.bounds.height
                    + scrollView.adjustedContentInset.bottom)
                return abs(delta) <= 16
                    || (delta < 0 && scrollView.contentOffset.y <= minimum + 2)
                    || (delta > 0 && scrollView.contentOffset.y >= maximum - 2)
            }
        }

        private func invalidateVisibility() {
            if lastVisible == true, let update {
                DispatchQueue.main.async { update(false) }
            }
            lastVisible = nil
        }

        func disconnect() {
            observations = []
            scrollView = nil
            invalidateVisibility()
            update = nil
        }
    }
}
