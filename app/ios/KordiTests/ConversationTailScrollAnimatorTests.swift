import XCTest
import UIKit
@testable import Kordi

@MainActor
final class ConversationTailScrollAnimatorTests: XCTestCase {
    private func scrollView(contentHeight: CGFloat = 1000) -> UIScrollView {
        let view = UIScrollView(frame: CGRect(x: 0, y: 0, width: 320, height: 600))
        view.contentInsetAdjustmentBehavior = .never
        view.contentSize = CGSize(width: 320, height: contentHeight)
        view.contentOffset.y = max(0, contentHeight - 600)
        return view
    }

    private func mount(_ scroll: UIScrollView) throws -> UIWindow {
        let scene = try XCTUnwrap(UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first)
        let window = UIWindow(windowScene: scene)
        window.frame = CGRect(x: 0, y: 0, width: 320, height: 600)
        let controller = UIViewController()
        controller.view.addSubview(scroll)
        window.rootViewController = controller
        window.makeKeyAndVisible()
        controller.view.layoutIfNeeded()
        CATransaction.flush()
        return window
    }

    private func settle() async {
        await Task.yield()
        try? await Task.sleep(for: .milliseconds(20))
    }

    private func waitForAnimation(_ animator: ConversationTailScrollAnimator) async {
        for _ in 0..<150 {
            try? await Task.sleep(for: .milliseconds(10))
            if !animator.isAnimating && !animator.hasPendingRequest { return }
        }
        XCTFail("Native scrolling did not finish within the bounded settling interval")
    }

    func testMessageBottomVisibilityRejectsContentClippedByTheComposer() async throws {
        let scroll = scrollView()
        let window = try mount(scroll)
        defer { window.isHidden = true; window.rootViewController = nil }
        let row = UIView(frame: CGRect(x: 0, y: 850, width: 320, height: 200))
        scroll.addSubview(row)
        let position = ConversationScrollPosition()
        position.attach(to: scroll)
        position.register(row, messageID: "synthetic-tail")
        XCTAssertFalse(position.isMessageBottomVisible("synthetic-tail"),
            "Seeing most of a reply is not the same as seeing its end")
        row.frame.origin.y = 700
        XCTAssertTrue(position.isMessageBottomVisible("synthetic-tail"))
        position.viewportFrameInWindow = CGRect(x: 0, y: 0, width: 320, height: 480)
        XCTAssertFalse(position.isMessageBottomVisible("synthetic-tail"),
            "The actual conversation viewport must exclude the composer")
    }

    func testLatestRowDisplayRejectsAHiddenLazyCell() async throws {
        let scroll = scrollView()
        let window = try mount(scroll)
        defer { window.isHidden = true; window.rootViewController = nil }
        let cell = UIView(frame: CGRect(x: 0, y: 700, width: 320, height: 200))
        let row = UIView(frame: cell.bounds)
        cell.addSubview(row)
        scroll.addSubview(cell)
        let position = ConversationScrollPosition()
        position.attach(to: scroll)
        position.register(row, messageID: "synthetic-tail")
        XCTAssertTrue(position.isMessageDisplayedAtBottom("synthetic-tail"))
        cell.isHidden = true
        XCTAssertFalse(position.isMessageDisplayedAtBottom("synthetic-tail"),
            "A lazy stack can keep a hidden cell for a row it no longer draws")
        cell.isHidden = false
        cell.frame.origin.y = -4_000
        XCTAssertFalse(position.isMessageDisplayedAtBottom("synthetic-tail"),
            "A stale cell far from the viewport does not show the tail")
        XCTAssertFalse(position.isMessageDisplayedAtBottom("missing-row"))
        XCTAssertFalse(position.isMessageDisplayedAtBottom(nil))
    }

    func testLatestRowOffsetEndsAtTheDrawnRowNotTheEstimatedEnd() async throws {
        let scroll = scrollView(contentHeight: 2_000)
        let window = try mount(scroll)
        defer { window.isHidden = true; window.rootViewController = nil }
        // A lazy stack's estimated content runs 485 pt past the latest row.
        let cell = UIView(frame: CGRect(x: 0, y: 1_300, width: 320, height: 200))
        let row = UIView(frame: cell.bounds)
        cell.addSubview(row)
        scroll.addSubview(cell)
        let position = ConversationScrollPosition()
        position.attach(to: scroll)
        position.register(row, messageID: "synthetic-tail")
        XCTAssertEqual(position.latestRowOffsetY("synthetic-tail", trailingSpace: 15) ?? 0, 915, accuracy: 0.5)
        XCTAssertFalse(position.positionAtLatest(requiredMessageID: "synthetic-tail", trailingSpace: 15))
        XCTAssertEqual(scroll.contentOffset.y, 915, accuracy: 0.5, "First open ends at the latest row, not the estimated end")
        XCTAssertTrue(position.positionAtLatest(requiredMessageID: "synthetic-tail", trailingSpace: 15))
        cell.isHidden = true
        XCTAssertNil(position.latestRowOffsetY("synthetic-tail", trailingSpace: 15), "A hidden cell's frame can be stale")
        // A small estimate below the row keeps the native end, which the stack corrects in view.
        cell.isHidden = false
        cell.frame.origin.y = 1_700
        XCTAssertNil(position.latestRowOffsetY("synthetic-tail", trailingSpace: 15))
    }

    func testEmptyViewportBringsTheLastDrawnRowIntoView() async throws {
        let scroll = scrollView(contentHeight: 3_000)
        let window = try mount(scroll)
        defer { window.isHidden = true; window.rootViewController = nil }
        let cell = UIView(frame: CGRect(x: 0, y: 1_000, width: 320, height: 400))
        let row = UIView(frame: cell.bounds)
        cell.addSubview(row)
        scroll.addSubview(cell)
        let position = ConversationScrollPosition()
        position.attach(to: scroll)
        position.register(row, messageID: "synthetic-row")
        position.revealRowsInEmptyViewport(step: 1)
        XCTAssertEqual(scroll.contentOffset.y, 1_100, accuracy: 0.5, "The last drawn row ends mid-viewport")
        position.revealRowsInEmptyViewport(step: 1)
        XCTAssertEqual(scroll.contentOffset.y, 1_100, accuracy: 0.5, "A drawn row in view needs no move")
        // A lazy stack can hide every cell and keep their stale frames.
        cell.isHidden = true
        scroll.contentOffset.y = 2_400
        position.revealRowsInEmptyViewport(step: 2)
        XCTAssertEqual(scroll.contentOffset.y, 1_200, accuracy: 0.5, "With nothing drawn, look further above the end")
    }

    func testLatestArrowDependsOnTheVisibleMessageBottom() {
        XCTAssertFalse(ConversationTimelineScrollBehavior.shouldShowLatestButton(
            isAtBottom: false, messageCount: 20, latestMessageBottomVisible: true))
        XCTAssertTrue(ConversationTimelineScrollBehavior.shouldShowLatestButton(
            isAtBottom: false, messageCount: 20, latestMessageBottomVisible: false))
    }

    func testContentGrowthFollowsThePreviouslyVisibleBottomOncePerLayout() async throws {
        let scroll = scrollView()
        let window = try mount(scroll)
        let follower = ConversationContentResizeFollower()
        defer { follower.disconnect(); window.isHidden = true; window.rootViewController = nil }
        var follows = 0
        follower.isEnabled = true
        follower.connect(to: scroll) {
            follows += 1
            scroll.contentOffset.y = ConversationTailScrollAnimator.targetOffset(in: scroll)
        }
        scroll.contentSize.height = 1200
        scroll.contentSize.height = 1500
        await settle()
        XCTAssertEqual(follows, 1, "Several measurements must coalesce into one correction")
        XCTAssertEqual(scroll.contentOffset.y, 900, accuracy: 1)
        scroll.contentSize.height = 1200
        await settle()
        XCTAssertEqual(follows, 2, "Height corrections in either direction must keep the bottom aligned")
        XCTAssertEqual(scroll.contentOffset.y, 600, accuracy: 1)
    }

    func testShortBottomAlignedContentDoesNotReceiveAnExtraCorrection() async throws {
        let scroll = scrollView()
        let content = UIView(frame: CGRect(x: 0, y: 0, width: 320, height: 200))
        scroll.addSubview(content)
        let window = try mount(scroll)
        let follower = ConversationContentResizeFollower()
        defer { follower.disconnect(); window.isHidden = true; window.rootViewController = nil }
        var follows = 0
        follower.isEnabled = true
        follower.connect(to: scroll, contentView: content) { follows += 1 }
        scroll.contentSize.height = 1200
        await settle()
        XCTAssertEqual(follows, 0, "An undersized stack already handles its bottom-aligned origin")
        scroll.contentOffset.y = ConversationTailScrollAnimator.targetOffset(in: scroll)
        scroll.contentSize.height = 1500
        content.frame.size.height = 800
        await settle()
        XCTAssertEqual(follows, 1, "Check final layout when a formerly short reply fills the viewport")
    }

    func testContentGrowthDoesNotFollowWhileReadingOlderMessages() async throws {
        let scroll = scrollView()
        let window = try mount(scroll)
        scroll.contentOffset.y = 100
        let follower = ConversationContentResizeFollower()
        defer { follower.disconnect(); window.isHidden = true; window.rootViewController = nil }
        var follows = 0
        follower.isEnabled = true
        follower.connect(to: scroll) { follows += 1 }
        scroll.contentSize.height = 1500
        await settle()
        XCTAssertEqual(follows, 0)
        XCTAssertEqual(scroll.contentOffset.y, 100, accuracy: 1)
    }

    func testHistoryNavigationCancelsAQueuedContentCorrection() async throws {
        let scroll = scrollView()
        let window = try mount(scroll)
        let follower = ConversationContentResizeFollower()
        defer { follower.disconnect(); window.isHidden = true; window.rootViewController = nil }
        follower.isEnabled = true
        follower.connect(to: scroll) {
            scroll.contentOffset.y = ConversationTailScrollAnimator.targetOffset(in: scroll)
        }
        scroll.contentSize.height = 1500
        // A quote/mention jump changes the offset without a pan gesture.
        scroll.contentOffset.y = 100
        await settle()
        XCTAssertEqual(scroll.contentOffset.y, 100, accuracy: 1,
            "A queued tail correction must not override a later history-navigation intent")
    }

    func testSuspendingContentFollowingCancelsPendingCorrection() async throws {
        let scroll = scrollView()
        let window = try mount(scroll)
        let follower = ConversationContentResizeFollower()
        defer { follower.disconnect(); window.isHidden = true; window.rootViewController = nil }
        var follows = 0
        follower.isEnabled = true
        follower.connect(to: scroll) { follows += 1 }
        scroll.contentSize.height = 1500
        follower.isEnabled = false
        await settle()
        XCTAssertEqual(follows, 0)
        follower.isEnabled = true
        scroll.contentOffset.y = 900
        scroll.contentSize.height = 1800
        follower.disconnect()
        await settle()
        XCTAssertEqual(follows, 0, "A departing conversation must not complete old work")
    }

    /// A 285 pt latest row ends 15 pt above a 2,000 pt content end, as in a chat.
    private func followLatestRow(in scroll: UIScrollView) -> (ConversationScrollPosition, ConversationViewportFollower) {
        let cell = UIView(frame: CGRect(x: 0, y: 1_700, width: 320, height: 285))
        let row = UIView(frame: cell.bounds)
        cell.addSubview(row)
        scroll.addSubview(cell)
        let position = ConversationScrollPosition()
        position.attach(to: scroll)
        position.register(row, messageID: "latest")
        let follower = ConversationViewportFollower()
        follower.scrollPosition = position
        follower.latestMessageID = "latest"
        follower.trailingSpace = 15
        follower.observe(scroll)
        follower.preservesReadingPosition = true
        return (position, follower)
    }

    private func postKeyboardChange(duration: Double) {
        NotificationCenter.default.post(name: UIResponder.keyboardWillChangeFrameNotification, object: nil, userInfo: [
            UIResponder.keyboardAnimationDurationUserInfoKey: duration,
            UIResponder.keyboardAnimationCurveUserInfoKey: UInt(7)
        ])
    }

    private func waitUntilSettled(_ follower: ConversationViewportFollower) async {
        for _ in 0..<150 {
            try? await Task.sleep(for: .milliseconds(20))
            if !follower.isSettling { return }
        }
        XCTFail("Following did not settle within its bound")
    }

    func testFollowingChatStaysAtTheLatestMessageWhenAResizeLeavesItBehind() async throws {
        let scroll = scrollView(contentHeight: 2_000)
        let window = try mount(scroll)
        let (position, follower) = followLatestRow(in: scroll)
        defer { follower.stop(); window.isHidden = true; window.rootViewController = nil }
        // The chat follows its latest message six points above the content end,
        // inside the 12 pt rule but outside SwiftUI's own bottom anchor.
        position.followLatest()
        scroll.contentOffset.y = 1_394
        // As traced on iOS 27: the transcript shrinks under an unchanged offset,
        // the stack re-estimates the rows the viewport left, then the keyboard
        // is reported. The geometry now reads as history.
        scroll.frame.size.height = 306
        scroll.contentSize.height = 2_110
        postKeyboardChange(duration: 0.05)
        await waitUntilSettled(follower)
        XCTAssertEqual(scroll.contentOffset.y, 1_985 + 15 - 306, accuracy: 0.5,
            "The latest row ends above the keyboard, not the estimated content end")
        // A slow device can lay out a later step after the keyboard's own timing.
        try await Task.sleep(for: .milliseconds(300))
        scroll.frame.size.height = 254
        await waitUntilSettled(follower)
        XCTAssertEqual(scroll.contentOffset.y, 1_985 + 15 - 254, accuracy: 0.5)
        XCTAssertTrue(position.isFollowingLatest, "Resizes never end following")
    }

    func testKeyboardKeepsTheVisibleBottomForAReaderOfOlderMessages() async throws {
        let scroll = scrollView(contentHeight: 2_000)
        let window = try mount(scroll)
        let (position, follower) = followLatestRow(in: scroll)
        defer { follower.stop(); window.isHidden = true; window.rootViewController = nil }
        scroll.contentOffset.y = 1_000
        scroll.frame.size.height = 306
        postKeyboardChange(duration: 0.05)
        try await Task.sleep(for: .milliseconds(100))
        XCTAssertEqual(scroll.contentOffset.y, 1_000 + 600 - 306, accuracy: 0.5,
            "The bottom visible history moves above the keyboard")
        XCTAssertFalse(position.isFollowingLatest)
        XCTAssertFalse(follower.isSettling)
    }

    func testLateKeyboardStepsKeepTheVisibleBottomForAReaderOfOlderMessages() async throws {
        let scroll = scrollView(contentHeight: 2_000)
        let window = try mount(scroll)
        let (position, follower) = followLatestRow(in: scroll)
        defer { follower.stop(); window.isHidden = true; window.rootViewController = nil }
        scroll.contentOffset.y = 1_000
        // As traced on a slow simulator: the keyboard is reported once, and the
        // composer's focus expansion lands after its timing in two more steps.
        scroll.frame.size.height = 306
        postKeyboardChange(duration: 0.05)
        await settle()
        XCTAssertEqual(scroll.bounds.maxY, 1_600, accuracy: 0.5)
        try await Task.sleep(for: .milliseconds(300))
        scroll.frame.size.height = 291
        await settle()
        XCTAssertEqual(scroll.bounds.maxY, 1_600, accuracy: 0.5, "A late step keeps the visible bottom")
        scroll.frame.size.height = 254
        await settle()
        XCTAssertEqual(scroll.bounds.maxY, 1_600, accuracy: 0.5)
        // The composer collapses after the keyboard closes.
        scroll.frame.size.height = 548
        postKeyboardChange(duration: 0.05)
        await settle()
        try await Task.sleep(for: .milliseconds(300))
        scroll.frame.size.height = 563
        await settle()
        scroll.frame.size.height = 600
        await settle()
        XCTAssertEqual(scroll.contentOffset.y, 1_000, accuracy: 0.5, "The reader returns to the same rows")
        XCTAssertFalse(position.isFollowingLatest, "A reader is never pulled to the latest message")
    }

    func testAResizeOutsideTheKeyboardKeepsAChatAtItsEnd() async throws {
        let scroll = scrollView(contentHeight: 2_000)
        let window = try mount(scroll)
        let (position, follower) = followLatestRow(in: scroll)
        defer { follower.stop(); window.isHidden = true; window.rootViewController = nil }
        XCTAssertFalse(position.isFollowingLatest)
        // SwiftUI's bottom anchor moves the offset of a chat at its end before
        // it publishes the larger viewport.
        scroll.contentOffset.y = 1_300
        scroll.frame.size.height = 700
        await settle()
        XCTAssertEqual(scroll.contentOffset.y, 1_300, accuracy: 0.5, "The anchored end is not adjusted twice")
    }

    func testAResizeDuringAnotherMotionLeavesTheOffsetToIt() async throws {
        let scroll = scrollView(contentHeight: 2_000)
        let window = try mount(scroll)
        let (_, follower) = followLatestRow(in: scroll)
        defer { follower.stop(); window.isHidden = true; window.rootViewController = nil }
        // A send owns the offset while the composer shrinks after it.
        follower.isViewportControlled = { true }
        scroll.contentOffset.y = 1_000
        scroll.frame.size.height = 650
        await settle()
        XCTAssertEqual(scroll.contentOffset.y, 1_000, accuracy: 0.5)
    }

    func testOnlyTheUserOrNavigationEndsFollowingTheLatestMessage() async throws {
        let scroll = scrollView(contentHeight: 2_000)
        let window = try mount(scroll)
        let (position, follower) = followLatestRow(in: scroll)
        defer { follower.stop(); window.isHidden = true; window.rootViewController = nil }
        position.followLatest()
        scroll.contentSize.height = 2_400
        scroll.frame.size.height = 300
        await waitUntilSettled(follower)
        XCTAssertTrue(position.isFollowingLatest, "Content and viewport changes do not end following")
        follower.userBeganScrolling()
        XCTAssertFalse(position.isFollowingLatest, "A user scroll ends following")
        scroll.contentSize.height = 2_000
        scroll.contentOffset.y = 1_000
        follower.userScrollDidComeToRest()
        XCTAssertFalse(position.isFollowingLatest, "Coming to rest in history does not follow")
        scroll.contentOffset.y = 1_700 - 8
        follower.userScrollDidComeToRest()
        XCTAssertTrue(position.isFollowingLatest, "Coming to rest within 12 pt of the latest message follows it again")
        position.stopFollowingLatest()
        XCTAssertFalse(position.isFollowingLatest, "Navigation ends following")
    }

    func testAJumpIntoHistoryWithoutADragEndsFollowing() async throws {
        let scroll = scrollView(contentHeight: 2_000)
        let window = try mount(scroll)
        let (position, follower) = followLatestRow(in: scroll)
        defer { follower.stop(); window.isHidden = true; window.rootViewController = nil }
        position.followLatest()
        scroll.contentOffset.y = 1_392
        await settle()
        XCTAssertTrue(position.isFollowingLatest, "A correction inside the 12 pt latest rule keeps following")
        // A tap on the status bar or an accessibility scroll moves without a drag.
        scroll.contentOffset.y = 1_150
        await settle()
        XCTAssertFalse(position.isFollowingLatest)
    }

    func testTheBottomAnchorMovingUpForALargerViewportKeepsFollowing() async throws {
        let scroll = scrollView(contentHeight: 2_000)
        let window = try mount(scroll)
        let (position, follower) = followLatestRow(in: scroll)
        defer { follower.stop(); window.isHidden = true; window.rootViewController = nil }
        position.followLatest()
        // As traced right after a reveal: SwiftUI moves the offset up before it
        // grows the viewport, and the stack re-estimates the end of a row it has
        // not drawn yet in the same layout.
        scroll.contentOffset.y = 1_300
        scroll.frame.size.height = 700
        scroll.contentSize.height = 2_112
        scroll.subviews.forEach { $0.isHidden = true }
        await settle()
        XCTAssertTrue(position.isFollowingLatest, "A viewport change explains the move")
    }

    func testContentGrowthQueuedBeforeAMoveIntoHistoryDoesNotFollow() async throws {
        let scroll = scrollView()
        let window = try mount(scroll)
        scroll.contentOffset.y = 100
        let follower = ConversationContentResizeFollower()
        defer { follower.disconnect(); window.isHidden = true; window.rootViewController = nil }
        var follows = 0
        var isFollowing = true
        follower.isEnabled = true
        follower.isFollowingLatest = { isFollowing }
        follower.connect(to: scroll) { follows += 1 }
        scroll.contentSize.height = 1500
        // The move's own check ends following before the queued follow runs.
        isFollowing = false
        await settle()
        XCTAssertEqual(follows, 0, "Reading history must not be pulled back to latest")
    }

    func testRevealedChatAPointAboveItsEndIsPinnedToTheEnd() async throws {
        let scroll = scrollView(contentHeight: 2_000)
        let window = try mount(scroll)
        let (position, follower) = followLatestRow(in: scroll)
        defer { follower.stop(); window.isHidden = true; window.rootViewController = nil }
        follower.preservesReadingPosition = false
        position.followLatest()
        // Opening accepts a position within a point of the end.
        scroll.contentOffset.y = 1_399.2
        follower.preservesReadingPosition = true
        await waitUntilSettled(follower)
        XCTAssertEqual(scroll.contentOffset.y, 1_400, accuracy: 0.01,
            "An exact end lets SwiftUI's own bottom anchor follow the next resize too")
    }

    func testContentGrowthFollowsWhileTheChatFollowsItsLatestMessage() async throws {
        let scroll = scrollView()
        let window = try mount(scroll)
        // A resize has already moved the content end far below the viewport.
        scroll.contentOffset.y = 100
        let follower = ConversationContentResizeFollower()
        defer { follower.disconnect(); window.isHidden = true; window.rootViewController = nil }
        var follows = 0
        follower.isEnabled = true
        follower.isFollowingLatest = { true }
        follower.connect(to: scroll) { follows += 1 }
        scroll.contentSize.height = 1500
        await settle()
        XCTAssertEqual(follows, 1)
    }

    func testOpeningLooksTowardTheEndWhenEarlierRowsFillTheViewport() async throws {
        let scroll = scrollView(contentHeight: 3_000)
        let window = try mount(scroll)
        defer { window.isHidden = true; window.rootViewController = nil }
        let earlier = UIView(frame: CGRect(x: 0, y: 1_200, width: 320, height: 200))
        scroll.addSubview(earlier)
        let position = ConversationScrollPosition()
        position.attach(to: scroll)
        position.register(earlier, messageID: "earlier")
        scroll.contentOffset.y = 1_000
        XCTAssertFalse(position.positionAtLatest(requiredMessageID: "latest", trailingSpace: 15))
        XCTAssertEqual(scroll.contentOffset.y, 1_600, accuracy: 0.5,
            "The stack must create the rows after the drawn ones")
        earlier.frame.origin.y = 2_300
        scroll.contentOffset.y = 2_200
        XCTAssertFalse(position.positionAtLatest(requiredMessageID: "latest", trailingSpace: 15))
        XCTAssertEqual(scroll.contentOffset.y, 2_400, accuracy: 0.5, "Never past the content end")
    }

    func testStableIntermediateGeometryCannotRevealDuringKeyboardTransition() async throws {
        let scroll = scrollView()
        let window = try mount(scroll)
        let animator = ConversationTailScrollAnimator()
        defer {
            animator.disconnect()
            window.isHidden = true
            window.rootViewController = nil
        }
        await settle()
        var revealed = false
        // Keep the transition active while several identical frames are sampled.
        animator.keyboardWillAnimate(until: CACurrentMediaTime() + 30)
        animator.request(in: scroll, animated: false, reduceMotion: false) { revealed = true }
        try await Task.sleep(for: .milliseconds(100))
        XCTAssertFalse(revealed, "Stable bounds alone do not mean the keyboard has finished moving")
        animator.keyboardWillAnimate(until: CACurrentMediaTime())
        for _ in 0..<50 {
            if revealed { break }
            try await Task.sleep(for: .milliseconds(20))
        }
        XCTAssertTrue(revealed, "The row should reveal once the transition and geometry have settled")
    }

    func testSendMovesTheNativeOffsetToTheMeasuredTail() async throws {
        let scroll = scrollView()
        let window = try mount(scroll)
        defer { window.isHidden = true; window.rootViewController = nil }
        await settle()
        let animator = ConversationTailScrollAnimator()
        animator.request(in: scroll, animated: true, reduceMotion: false)
        scroll.contentSize.height = 1070
        animator.request(in: scroll, animated: false, reduceMotion: false)
        await settle()
        XCTAssertTrue(animator.isAnimating)
        XCTAssertLessThan(scroll.contentOffset.y, 470)
        await waitForAnimation(animator)
        XCTAssertEqual(scroll.contentOffset.y, 470, accuracy: 1)
        animator.disconnect()
    }

    func testReceiptDoesNotReplaceAnInFlightAnimation() async throws {
        let scroll = scrollView()
        let window = try mount(scroll)
        defer { window.isHidden = true; window.rootViewController = nil }
        await settle()
        let animator = ConversationTailScrollAnimator()
        animator.request(in: scroll, animated: true, reduceMotion: false)
        scroll.contentSize.height += 70
        await settle()
        let before = animator.visibleOffset(in: scroll)
        animator.request(in: scroll, animated: false, reduceMotion: false)
        await settle()
        XCTAssertGreaterThanOrEqual(animator.visibleOffset(in: scroll), before - 1)
        XCTAssertTrue(animator.isAnimating)
        await waitForAnimation(animator)
        XCTAssertEqual(scroll.contentOffset.y, 470, accuracy: 1)
        animator.disconnect()
    }

    func testShortHistoryUsesItsActualOriginMovement() async throws {
        let scroll = scrollView(contentHeight: 600)
        let content = UIView(frame: CGRect(x: 0, y: 450, width: 320, height: 150))
        scroll.addSubview(content)
        let window = try mount(scroll)
        defer { window.isHidden = true; window.rootViewController = nil }
        await settle()
        let animator = ConversationTailScrollAnimator()
        animator.request(in: scroll, contentView: content, animated: true, reduceMotion: false)
        content.frame = CGRect(x: 0, y: 380, width: 320, height: 220)
        await settle()
        XCTAssertLessThan(scroll.contentOffset.y, 0)
        XCTAssertGreaterThanOrEqual(scroll.contentOffset.y, -70)
        await waitForAnimation(animator)
        XCTAssertEqual(scroll.contentOffset.y, 0, accuracy: 1)
        animator.disconnect()
    }

    func testReduceMotionAndCancellationDoNotLeaveADeferredJump() async {
        let scroll = scrollView()
        let animator = ConversationTailScrollAnimator()
        animator.request(in: scroll, animated: true, reduceMotion: true)
        scroll.contentSize.height += 70
        await settle()
        XCTAssertEqual(scroll.contentOffset.y, 470)
        XCTAssertFalse(animator.isAnimating)
        animator.request(in: scroll, animated: true, reduceMotion: false)
        animator.cancel()
        scroll.contentSize.height += 70
        await settle()
        XCTAssertEqual(scroll.contentOffset.y, 470)
        XCTAssertFalse(animator.isAnimating)
        animator.disconnect()
    }

    func testInsetsAndComposerResizeUseFinalGeometry() async {
        let scroll = scrollView()
        let animator = ConversationTailScrollAnimator()
        animator.request(in: scroll, animated: true, reduceMotion: false)
        scroll.bounds.size.height = 700
        scroll.contentInset.bottom = 20
        scroll.contentSize.height = 1100
        await settle()
        await waitForAnimation(animator)
        XCTAssertEqual(scroll.contentOffset.y, 420, accuracy: 1)
        animator.disconnect()
    }

    func testLeavingTheConversationRemovesItsJumpCover() async throws {
        let scroll = scrollView(contentHeight: 2_000)
        scroll.contentOffset.y = 100
        let content = UIView(frame: CGRect(x: 0, y: 0, width: 320, height: 2_000))
        scroll.addSubview(content)
        let window = try mount(scroll)
        let animator = ConversationTailScrollAnimator()
        let position = ConversationScrollPosition()
        position.attachNavigationAnimator(animator)
        defer { animator.disconnect(); window.isHidden = true; window.rootViewController = nil }
        await settle()
        animator.request(in: scroll, contentView: content, animated: true, reduceMotion: false)
        try await Task.sleep(for: .milliseconds(40))
        XCTAssertTrue(animator.isTransitionCoveringContent)
        position.cancelScrolling()
        XCTAssertFalse(animator.isAnimating)
        XCTAssertFalse(animator.isTransitionCoveringContent)
        XCTAssertFalse(window.subviews.contains { $0.accessibilityIdentifier == "conversation-jump-cover" })
    }

    func testVirtualizedJumpRevealsOnlyAfterMeasuredDestinationSettles() async throws {
        let scroll = scrollView(contentHeight: 2_000)
        scroll.contentOffset.y = 100
        let content = UIView(frame: CGRect(x: 0, y: 0, width: 320, height: 2_000))
        scroll.addSubview(content)
        let window = try mount(scroll)
        let animator = ConversationTailScrollAnimator()
        defer { animator.disconnect(); window.isHidden = true; window.rootViewController = nil }
        var coverage: [Bool] = []
        animator.onTransitionVisibilityChange = { [weak animator] in
            coverage.append(animator?.isTransitionCoveringContent == true)
        }
        await settle()
        animator.request(in: scroll, contentView: content, animated: true, reduceMotion: false)
        try await Task.sleep(for: .milliseconds(40))
        XCTAssertTrue(animator.isTransitionCoveringContent)
        await waitForAnimation(animator)
        XCTAssertEqual(scroll.contentOffset.y, ConversationTailScrollAnimator.targetOffset(in: scroll), accuracy: 1)
        XCTAssertFalse(animator.isTransitionCoveringContent)
        XCTAssertEqual(coverage, [true, false])
        scroll.contentOffset.y = 100
        animator.request(in: scroll, contentView: content, animated: true, reduceMotion: true)
        await settle()
        XCTAssertFalse(animator.isTransitionCoveringContent)
        XCTAssertFalse(animator.isAnimating)
        XCTAssertEqual(scroll.contentOffset.y, ConversationTailScrollAnimator.targetOffset(in: scroll), accuracy: 1)
    }

    /// Stands in for the conversation's rows and records each recovery.
    private final class FakeTailRows: ConversationTailRows {
        let scroll: UIScrollView
        weak var animator: ConversationTailScrollAnimator?
        var displayed: () -> Bool = { true }
        var latestRowOffsetY: CGFloat?
        var steps: [Int] = []
        var coveredSteps: [Bool] = []

        init(scroll: UIScrollView, animator: ConversationTailScrollAnimator) {
            self.scroll = scroll
            self.animator = animator
        }

        var isLatestRowDisplayed: Bool { displayed() }

        func revealRowsInEmptyViewport(step: Int) {
            steps.append(step)
            coveredSteps.append(animator?.isTransitionCoveringContent == true)
            scroll.setContentOffset(CGPoint(x: 0, y: max(0, scroll.contentOffset.y - 600 * CGFloat(step))), animated: false)
        }
    }

    private func longHistory() throws -> (scroll: UIScrollView, content: UIView, window: UIWindow) {
        let scroll = scrollView(contentHeight: 2_000)
        scroll.contentOffset.y = 100
        let content = UIView(frame: CGRect(x: 0, y: 0, width: 320, height: 2_000))
        scroll.addSubview(content)
        return (scroll, content, try mount(scroll))
    }

    func testTailJumpHoldsTheCoverUntilTheLatestRowIsDisplayed() async throws {
        let (scroll, content, window) = try longHistory()
        let animator = ConversationTailScrollAnimator()
        defer { animator.disconnect(); window.isHidden = true; window.rootViewController = nil }
        // The stack draws the latest row only after rows were brought into view.
        let rows = FakeTailRows(scroll: scroll, animator: animator)
        rows.displayed = { [unowned rows] in !rows.steps.isEmpty }
        animator.tailRows = rows
        var coverage: [(covering: Bool, steps: Int)] = []
        animator.onTransitionVisibilityChange = { [weak animator] in
            coverage.append((animator?.isTransitionCoveringContent == true, rows.steps.count))
        }
        await settle()
        animator.request(in: scroll, contentView: content, animated: true, reduceMotion: false)
        await waitForAnimation(animator)
        XCTAssertEqual(rows.steps, [1], "A settled jump that draws no latest row brings rows into view once")
        XCTAssertEqual(rows.coveredSteps, [true], "The recovery must stay under the cover")
        XCTAssertEqual(coverage.map { $0.covering }, [true, false])
        XCTAssertEqual(coverage.last?.steps, 1, "The cover must stay until the latest row is drawn")
        XCTAssertEqual(scroll.contentOffset.y, ConversationTailScrollAnimator.targetOffset(in: scroll), accuracy: 1)
    }

    func testTailJumpRevealsWithinItsBoundWhenTheLatestRowNeverDisplays() async throws {
        let (scroll, content, window) = try longHistory()
        let animator = ConversationTailScrollAnimator()
        defer { animator.disconnect(); window.isHidden = true; window.rootViewController = nil }
        let rows = FakeTailRows(scroll: scroll, animator: animator)
        rows.displayed = { false }
        animator.tailRows = rows
        await settle()
        animator.request(in: scroll, contentView: content, animated: true, reduceMotion: false)
        try await Task.sleep(for: .milliseconds(800))
        XCTAssertTrue(animator.isTransitionCoveringContent, "An undrawn tail keeps the previous viewport covered")
        for _ in 0..<300 {
            if !animator.isAnimating { break }
            try await Task.sleep(for: .milliseconds(10))
        }
        XCTAssertFalse(animator.isAnimating, "The two-second bound must end the jump")
        XCTAssertFalse(animator.isTransitionCoveringContent, "A touch-blocking cover must never stay")
        XCTAssertFalse(rows.steps.isEmpty)
        XCTAssertEqual(rows.steps, Array(1...max(1, rows.steps.count)), "Each attempt looks further above the end")
        XCTAssertLessThanOrEqual(rows.steps.count, 6)
        XCTAssertFalse(rows.coveredSteps.contains(false))
        XCTAssertEqual(scroll.contentOffset.y, ConversationTailScrollAnimator.targetOffset(in: scroll), accuracy: 1)
    }

    func testDisplayedTailRevealsWithoutRecovery() async throws {
        let (scroll, content, window) = try longHistory()
        let animator = ConversationTailScrollAnimator()
        defer { animator.disconnect(); window.isHidden = true; window.rootViewController = nil }
        let rows = FakeTailRows(scroll: scroll, animator: animator)
        animator.tailRows = rows
        var coverage: [Bool] = []
        animator.onTransitionVisibilityChange = { [weak animator] in
            coverage.append(animator?.isTransitionCoveringContent == true)
        }
        await settle()
        let start = CACurrentMediaTime()
        animator.request(in: scroll, contentView: content, animated: true, reduceMotion: false)
        await waitForAnimation(animator)
        XCTAssertEqual(rows.steps, [], "A drawn tail reveals on the usual settled frames")
        XCTAssertEqual(coverage, [true, false])
        XCTAssertLessThan(CACurrentMediaTime() - start, 1.5, "A drawn tail must not wait for the bound")
        XCTAssertEqual(scroll.contentOffset.y, ConversationTailScrollAnimator.targetOffset(in: scroll), accuracy: 1)
    }

    func testTailJumpEndsAtTheDrawnLatestRowWhenEstimatedContentRunsPast() async throws {
        let (scroll, content, window) = try longHistory()
        let animator = ConversationTailScrollAnimator()
        defer { animator.disconnect(); window.isHidden = true; window.rootViewController = nil }
        let rows = FakeTailRows(scroll: scroll, animator: animator)
        let rowEnd = ConversationTailScrollAnimator.targetOffset(in: scroll) - 300
        rows.latestRowOffsetY = rowEnd
        animator.tailRows = rows
        await settle()
        animator.request(in: scroll, contentView: content, animated: true, reduceMotion: false)
        await waitForAnimation(animator)
        XCTAssertEqual(scroll.contentOffset.y, rowEnd, accuracy: 1,
            "Estimated rows below the latest one must not become an empty viewport")
        XCTAssertEqual(rows.steps, [])
    }

    func testReduceMotionJumpRecoversAMissingTail() async throws {
        let (scroll, content, window) = try longHistory()
        let animator = ConversationTailScrollAnimator()
        defer { animator.disconnect(); window.isHidden = true; window.rootViewController = nil }
        let rows = FakeTailRows(scroll: scroll, animator: animator)
        rows.displayed = { [unowned rows] in !rows.steps.isEmpty }
        animator.tailRows = rows
        var coverage: [Bool] = []
        animator.onTransitionVisibilityChange = { [weak animator] in
            coverage.append(animator?.isTransitionCoveringContent == true)
        }
        await settle()
        let end = ConversationTailScrollAnimator.targetOffset(in: scroll)
        animator.request(in: scroll, contentView: content, animated: false, reduceMotion: true)
        await settle()
        XCTAssertEqual(scroll.contentOffset.y, end, accuracy: 1, "Reduce Motion still jumps at once")
        await waitForAnimation(animator)
        XCTAssertEqual(rows.steps, [1], "An instant far jump that draws no latest row recovers the same way")
        XCTAssertEqual(coverage, [], "Reduce Motion never shows the cover")
        XCTAssertEqual(scroll.contentOffset.y, end, accuracy: 1)

        // A follow shorter than a viewport is not a far jump and is not verified.
        scroll.contentOffset.y = end - 200
        rows.displayed = { false }
        animator.request(in: scroll, contentView: content, animated: false, reduceMotion: true)
        await settle()
        XCTAssertFalse(animator.isAnimating)
        XCTAssertEqual(rows.steps, [1])
    }

    func testCancellingFreezesNativeScrollingAtTheCurrentPosition() async throws {
        let scroll = scrollView(contentHeight: 2_000)
        scroll.contentOffset.y = 100
        let window = try mount(scroll)
        let animator = ConversationTailScrollAnimator()
        defer { animator.disconnect(); window.isHidden = true; window.rootViewController = nil }
        await settle()
        animator.request(in: scroll, animated: true, reduceMotion: false)
        try await Task.sleep(for: .milliseconds(60))
        let current = scroll.contentOffset.y
        XCTAssertLessThan(current, ConversationTailScrollAnimator.targetOffset(in: scroll))
        animator.cancel()
        try await Task.sleep(for: .milliseconds(350))
        XCTAssertFalse(animator.isAnimating)
        XCTAssertEqual(scroll.contentOffset.y, current, accuracy: 1)
    }

    func testAnimatedJumpDoesNotReportLatestBeforeItArrives() async throws {
        let scroll = scrollView(contentHeight: 2_000)
        scroll.contentOffset.y = 100
        let window = try mount(scroll)
        let animator = ConversationTailScrollAnimator()
        defer { animator.disconnect(); window.isHidden = true; window.rootViewController = nil }
        await settle()
        animator.request(in: scroll, animated: true, reduceMotion: false)
        try await Task.sleep(for: .milliseconds(40))
        XCTAssertGreaterThan(scroll.contentOffset.y, 100)
        XCTAssertLessThan(scroll.contentOffset.y, ConversationTailScrollAnimator.targetOffset(in: scroll) - 1,
            "Read and latest-button state must follow the visible scroll, not jump to the endpoint before the animation")
    }

    func testRetargetUsesThePositionReachedWhileLayoutWasBusy() async throws {
        let scroll = scrollView()
        let window = try mount(scroll)
        let animator = ConversationTailScrollAnimator()
        defer { animator.disconnect(); window.isHidden = true; window.rootViewController = nil }
        await settle()
        animator.request(in: scroll, animated: true, reduceMotion: false)
        scroll.contentSize.height += 4_000
        try await Task.sleep(for: .milliseconds(40))
        animator.request(in: scroll, animated: true, reduceMotion: false)
        scroll.contentSize.height += 70
        // The compositor continues the old animation while main-thread layout
        // delays the queued retarget. It must not restart from the earlier sample.
        simulateBusyLayout()
        let reached = animator.visibleOffset(in: scroll)
        await settle()
        XCTAssertGreaterThanOrEqual(animator.visibleOffset(in: scroll), reached - 1,
            "Retargeting must continue from the reached position")
        await waitForAnimation(animator)
        XCTAssertEqual(scroll.contentOffset.y, 4_470, accuracy: 1)
    }

    func testLateResizeCannotReverseVisibleDestinationDuringFade() async throws {
        try await checkLateResize(delta: -80)
    }

    func testLateGrowthFollowsTheNewTailAfterFading() async throws {
        try await checkLateResize(delta: 80)
    }

    func testCancellingRetargetedRevealRemovesItsCover() async throws {
        try await checkLateResize(delta: -80, cancels: true)
    }

    private func checkLateResize(delta: CGFloat, cancels: Bool = false) async throws {
        let scroll = scrollView(contentHeight: 2_000)
        scroll.contentOffset.y = 100
        scroll.contentInset.bottom = 17
        let content = UIView(frame: CGRect(x: 0, y: 0, width: 320, height: 2_000))
        let marker = UIView(frame: CGRect(x: 0, y: 1_700, width: 320, height: 40))
        marker.backgroundColor = .systemBlue
        content.addSubview(marker); scroll.addSubview(content)
        let window = try mount(scroll)
        let animator = ConversationTailScrollAnimator()
        defer { animator.disconnect(); window.isHidden = true; window.rootViewController = nil }
        await settle()
        animator.request(in: scroll, contentView: content, animated: true, reduceMotion: false)
        var fadingCover: UIView?
        for _ in 0..<150 {
            try await Task.sleep(for: .milliseconds(5))
            if let cover = window.subviews.first(where: { $0.accessibilityIdentifier == "conversation-jump-cover" }),
               let opacity = cover.layer.presentation()?.opacity, opacity > 0.2, opacity < 0.8 {
                fadingCover = cover; break
            }
        }
        let cover = try XCTUnwrap(fadingCover)
        let visibleMarkerY = marker.convert(marker.bounds, to: window).minY
        // Resize after destination pixels are visible. Both UIKit's own clamp
        // and a follow request must remain behind a fresh, opaque snapshot.
        content.frame.size.height += delta
        scroll.contentSize.height += delta
        animator.request(in: scroll, contentView: content, animated: false, reduceMotion: false)
        let replacement = try XCTUnwrap(window.subviews.first {
            $0.accessibilityIdentifier == "conversation-jump-cover"
        })
        XCTAssertFalse(replacement === cover)
        XCTAssertNil(cover.superview)
        XCTAssertEqual(replacement.alpha, 1)
        XCTAssertEqual(scroll.contentInset.bottom, 17)
        if cancels {
            animator.cancel()
            XCTAssertFalse(animator.isAnimating)
            XCTAssertFalse(animator.isTransitionCoveringContent)
            XCTAssertNil(replacement.superview)
            let stoppedOffset = scroll.contentOffset.y
            try await Task.sleep(for: .milliseconds(350))
            XCTAssertEqual(scroll.contentOffset.y, stoppedOffset, accuracy: 1)
            return
        }
        var previousVisibleY: CGFloat? = visibleMarkerY
        var comparedFrames = 0
        var sawCrossfade = false
        for _ in 0..<150 {
            try await Task.sleep(for: .milliseconds(5))
            let opacity = replacement.layer.presentation()?.opacity ?? Float(replacement.alpha)
            if replacement.superview != nil, opacity >= 0.99 {
                previousVisibleY = nil
                continue
            }
            sawCrossfade = sawCrossfade || (opacity > 0.01 && opacity < 0.99)
            let y = marker.convert(marker.bounds, to: window).minY
            if let previousVisibleY {
                comparedFrames += 1
                XCTAssertEqual(y, previousVisibleY, accuracy: 1,
                    "The destination must remain stationary whenever it is visible through the cover")
            }
            previousVisibleY = y
            if !animator.isAnimating, !animator.hasPendingRequest { break }
        }
        XCTAssertTrue(sawCrossfade)
        XCTAssertGreaterThan(comparedFrames, 2)
        XCTAssertEqual(scroll.contentOffset.y, ConversationTailScrollAnimator.targetOffset(in: scroll), accuracy: 1)
        XCTAssertFalse(animator.isAnimating)
        XCTAssertFalse(animator.isTransitionCoveringContent)
        XCTAssertEqual(scroll.contentInset.bottom, 17, "Retargeting must preserve the original inset")
    }

    private func simulateBusyLayout() { Thread.sleep(forTimeInterval: 0.08) }

    func testRapidSendsMoveContinuouslyOnTheCompositedScrollLayer() async throws {
        let scene = try XCTUnwrap(UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first)
        let window = UIWindow(windowScene: scene)
        window.frame = CGRect(x: 0, y: 0, width: 320, height: 600)
        let controller = UIViewController()
        let scroll = scrollView()
        controller.view.addSubview(scroll)
        window.rootViewController = controller
        window.makeKeyAndVisible()
        controller.view.layoutIfNeeded()
        let animator = ConversationTailScrollAnimator()
        defer { animator.disconnect(); window.isHidden = true; window.rootViewController = nil }
        try await Task.sleep(for: .milliseconds(40))
        animator.request(in: scroll, animated: true, reduceMotion: false)
        scroll.contentSize.height += 70
        var offsets: [CGFloat] = []
        for frame in 0..<120 {
            if frame == 5 {
                animator.request(in: scroll, animated: true, reduceMotion: false)
                scroll.contentSize.height += 70
            }
            if frame == 8 { animator.request(in: scroll, animated: false, reduceMotion: false) }
            try await Task.sleep(for: .milliseconds(10))
            offsets.append(animator.visibleOffset(in: scroll))
            if frame > 8, !animator.isAnimating, !animator.hasPendingRequest { break }
        }
        XCTAssertTrue(offsets.contains { $0 > 400.5 && $0 < 539.5 }, "The transition must present intermediate frames")
        for (before, after) in zip(offsets, offsets.dropFirst()) {
            XCTAssertGreaterThanOrEqual(after - before, -1, "Sending must not reverse its displayed scroll direction")
        }
        XCTAssertEqual(scroll.contentOffset.y, 540, accuracy: 1)
        XCTAssertEqual(offsets.last ?? 0, 540, accuracy: 1)
    }

    func testEmptyComposerUsesFinalHeightBeforeItsMeasurementCallback() {
        XCTAssertEqual(ComposerTextViewLayout.resolvedHeight(isEmpty: true, measuredHeight: 160, lineHeight: 20, insets: 22), 44)
        XCTAssertEqual(ComposerTextViewLayout.resolvedHeight(isEmpty: false, measuredHeight: 160, lineHeight: 20, insets: 22), 160)
        XCTAssertEqual(ComposerTextViewLayout.resolvedHeight(isEmpty: true, measuredHeight: 160, lineHeight: 40, insets: 22), 62)
    }

    func testInsertedMessageIsRevealedOnlyAfterMeasuredTailSettles() async throws {
        let scroll = scrollView()
        let window = try mount(scroll)
        defer { window.isHidden = true; window.rootViewController = nil }
        let animator = ConversationTailScrollAnimator()
        defer { animator.disconnect() }
        var revealed = false
        animator.request(in: scroll, animated: false, reduceMotion: false, onPositioned: { revealed = true })
        scroll.contentSize.height = 1070
        XCTAssertFalse(revealed)
        try await Task.sleep(for: .milliseconds(100))
        XCTAssertTrue(revealed)
        XCTAssertEqual(scroll.contentOffset.y, 470, accuracy: 0.5)
        XCTAssertFalse(animator.isAnimating)
    }

}
