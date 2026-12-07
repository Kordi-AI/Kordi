import SwiftUI
import UIKit
import XCTest
@testable import Kordi

@MainActor
final class ConversationScrollNavigationTests: XCTestCase {
    func testLatestNotificationInShortChatOpensAboveComposer() async throws {
        try await checkNotificationOpening(extraMessages: 0, distanceFromLatest: 0)
    }

    func testEarlierNotificationInShortChatKeepsTranscriptAtBottom() async throws {
        try await checkNotificationOpening(extraMessages: 0, distanceFromLatest: 2)
    }

    func testLatestNotificationInLongChatOpensAtLatest() async throws {
        try await checkNotificationOpening(extraMessages: 40, distanceFromLatest: 0)
    }

    func testOlderNotificationInLongChatStillCentersItsMessage() async throws {
        try await checkNotificationOpening(extraMessages: 40, distanceFromLatest: 20)
    }

    private func checkNotificationOpening(extraMessages: Int, distanceFromLatest: Int) async throws {
        ConversationMotionProbeRegistry.enabled = true
        ConversationMotionProbeRegistry.views = [:]
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        let model = AppModel(cache: try LocalMessageStore(inMemory: true),
            wireCache: CloudWireCache(directory: directory), previewMode: true)
        model.installNotificationCleanupPreviewMessages()
        let conversation = try XCTUnwrap(model.conversations.first { $0.id == "person:acct_maya" })
        for index in 0..<extraMessages {
            model.upsertPreviewMessage(ChatMessage(
                id: "notification-preview-history-\(index)", conversationId: conversation.id,
                conversationSequence: Int64(index + 4), author: .person, authorName: "Sender",
                text: "Earlier conversation message \(index).", createdAt: Date().addingTimeInterval(Double(index + 10)),
                deliveryState: .sent, errorMessage: nil, requestMessageId: nil
            ))
        }
        let messages = model.messages(for: conversation)
        let target = messages[messages.count - 1 - distanceFromLatest]
        let targetID = model.timelineIdentity(for: target)
        let latestID = model.timelineIdentity(for: try XCTUnwrap(messages.last))
        let scene = try XCTUnwrap(UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first)
        let previous = scene.windows.first(where: \.isKeyWindow)
        let window = UIWindow(windowScene: scene)
        defer {
            window.isHidden = true
            window.rootViewController = nil
            previous?.makeKeyAndVisible()
            ConversationMotionProbeRegistry.enabled = false
            ConversationMotionProbeRegistry.views = [:]
            try? FileManager.default.removeItem(at: directory)
        }
        let navigation = SendMotionNavigation()
        let controller = UIHostingController(rootView: SendMotionHost(
            navigation: navigation, model: model, calls: KordiCallCoordinator(),
            notifications: KordiNotificationCoordinator()
        ))
        window.rootViewController = controller
        window.makeKeyAndVisible()
        navigation.path = [.message(KordiMessageNotificationRoute(conversation: conversation, messageID: target.id))]
        func editor(in view: UIView) -> UITextView? {
            if let textView = view as? UITextView { return textView }
            // Polled below: a lazy compactMap(...).first evaluates the match twice per level.
            for subview in view.subviews {
                if let textView = editor(in: subview) { return textView }
            }
            return nil
        }
        var transcript: UIScrollView?
        for _ in 0..<200 {
            if let frame = ConversationMotionProbeRegistry.frame(for: targetID, in: window),
               frame.intersects(window.bounds), let row = ConversationMotionProbeRegistry.views[targetID]?.value {
                var ancestor = row.superview
                while let view = ancestor, !(view is UIScrollView) { ancestor = view.superview }
                transcript = ancestor as? UIScrollView
                if transcript != nil, editor(in: controller.view) != nil { break }
            }
            try await Task.sleep(for: .milliseconds(20))
        }
        let scroll = try XCTUnwrap(transcript, "The referenced message must be visible on entry")
        let input = try XCTUnwrap(editor(in: controller.view))
        // Observe beyond the first paint so the deferred reference jump cannot
        // silently undo the initial alignment after the chat becomes visible.
        for _ in 0..<75 {
            if extraMessages == 0 || distanceFromLatest == 0 {
                XCTAssertEqual(scroll.contentOffset.y, ConversationTailScrollAnimator.targetOffset(in: scroll), accuracy: 2)
                let frame = try XCTUnwrap(ConversationMotionProbeRegistry.frame(for: latestID, in: window))
                let gap = input.convert(input.bounds, to: window).minY - frame.maxY
                XCTAssertGreaterThanOrEqual(gap, 0)
                XCTAssertLessThan(gap, 90, "Latest messages must sit above the composer, not in the middle")
            } else {
                let frame = try XCTUnwrap(ConversationMotionProbeRegistry.frame(for: targetID, in: window))
                let viewport = scroll.convert(scroll.bounds.inset(by: scroll.adjustedContentInset), to: window)
                XCTAssertEqual(frame.midY, viewport.midY, accuracy: 60)
            }
            try await Task.sleep(for: .milliseconds(10))
        }
        let image = UIGraphicsImageRenderer(bounds: window.bounds).image { _ in
            window.drawHierarchy(in: window.bounds, afterScreenUpdates: true)
        }
        let attachment = XCTAttachment(image: image)
        attachment.name = "Notification entry: \(messages.count) messages, \(distanceFromLatest) from latest"
        attachment.lifetime = .keepAlways
        add(attachment)
    }

    func testReceiptFilteringStillFollowsVisibleContentUpdates() {
        let original = ChatMessage(id: "fixture", conversationId: "fixture", author: .me,
            authorName: "Tester", text: "Hello", createdAt: Date(), deliveryState: .sent,
            errorMessage: nil, requestMessageId: nil)
        var receipt = original
        receipt.deliveryState = .read; receipt.readByCount = 2; receipt.readByAccountIds = ["reader-a", "reader-b"]
        XCTAssertFalse(ConversationTimelineScrollBehavior.hasContentChange(original, receipt))
        var streamed = receipt; streamed.text += " world"
        XCTAssertTrue(ConversationTimelineScrollBehavior.hasContentChange(receipt, streamed))
        var failed = original; failed.deliveryState = .failed
        XCTAssertTrue(ConversationTimelineScrollBehavior.hasContentChange(original, failed))
    }

    func testReadReceiptDoesNotSnapTheNativeBottomOffset() async throws {
        let fixture = try await makeFixture()
        defer { fixture.close() }
        let target = ConversationTailScrollAnimator.targetOffset(in: fixture.scroll)
        fixture.scroll.setContentOffset(CGPoint(x: 0, y: target + 28), animated: false)
        try await Task.sleep(for: .milliseconds(40))
        XCTAssertEqual(fixture.scroll.contentOffset.y, target + 28, accuracy: 1)
        _ = await fixture.model.applyConversationHistoryPage(CloudConversationMessagePage(
            messages: fixture.wires(read: true), nextBeforeSequence: nil, hasMore: false),
            to: fixture.conversation, account: fixture.account,
            knownMessageIDs: fixture.model.knownHistoryMessageIDs(conversationID: fixture.conversation.id))
        try await Task.sleep(for: .milliseconds(150))
        XCTAssertEqual(ConversationTailScrollAnimator.targetOffset(in: fixture.scroll), target, accuracy: 1)
        XCTAssertEqual(fixture.scroll.contentOffset.y, target + 28, accuracy: 1,
            "A receipt must not interrupt a native bottom bounce with another tail command")
    }

    func testArrowNavigatesToLatestWithoutReversing() async throws {
        let fixture = try await makeFixture()
        defer { fixture.close() }
        fixture.scroll.setContentOffset(CGPoint(x: 0,
            y: ConversationTailScrollAnimator.targetOffset(in: fixture.scroll) / 3), animated: false)
        try await Task.sleep(for: .milliseconds(200))
        let start = fixture.scroll.contentOffset.y
        let jump = try XCTUnwrap(ConversationMotionProbeRegistry.goToLatest)
        jump()
        var intermediate = false
        var previousRows: [String: CGFloat] = [:]
        var visualReversal: CGFloat = 0
        var comparedRows = 0
        var previousCoverY: CGFloat?
        func cover(in view: UIView) -> UIView? {
            if view.accessibilityIdentifier == "conversation-jump-cover" { return view }
            return view.subviews.lazy.compactMap { cover(in: $0) }.first
        }
        for _ in 0..<120 {
            try await Task.sleep(for: .milliseconds(10))
            let displayed = fixture.scroll.layer.presentation()?.bounds.minY ?? fixture.scroll.contentOffset.y
            let target = ConversationTailScrollAnimator.targetOffset(in: fixture.scroll)
            intermediate = intermediate || (displayed > start + 1 && displayed < target - 1)
            if let snapshot = cover(in: fixture.window) {
                let opacity = snapshot.layer.presentation()?.opacity ?? Float(snapshot.alpha)
                intermediate = intermediate || (opacity > 0.01 && opacity < 0.99)
                if let image = snapshot.subviews.first, let layer = image.layer.presentation(),
                   let root = fixture.window.layer.presentation() {
                    let y = layer.convert(layer.bounds, to: root).minY
                    if let previousCoverY { visualReversal = max(visualReversal, y - previousCoverY) }
                    previousCoverY = y
                }
                // The opaque viewport intentionally covers destination measurement.
                // Compare destination rows only once they are actually revealed.
                if opacity >= 0.99 { previousRows = [:]; continue }
            }
            let viewport = fixture.scroll.convert(fixture.scroll.bounds, to: fixture.window)
                .inset(by: fixture.scroll.adjustedContentInset)
            var rows: [String: CGFloat] = [:]
            for message in fixture.model.messages(for: fixture.conversation) {
                let id = fixture.model.timelineIdentity(for: message)
                guard let frame = ConversationMotionProbeRegistry.frame(for: id, in: fixture.window),
                      frame.intersection(viewport).height > 10 else { continue }
                rows[id] = frame.minY
                if let before = previousRows[id] {
                    comparedRows += 1
                    visualReversal = max(visualReversal, frame.minY - before)
                }
            }
            previousRows = rows
        }
        XCTAssertTrue(intermediate, "The arrow should show a real transition")
        XCTAssertGreaterThan(comparedRows, 20)
        XCTAssertLessThanOrEqual(visualReversal, 1, "Visible content must not move backward")
        XCTAssertNil(cover(in: fixture.window), "Navigation must remove its temporary viewport cover")
        XCTAssertEqual(fixture.scroll.contentOffset.y,
            ConversationTailScrollAnimator.targetOffset(in: fixture.scroll), accuracy: 1)
    }

    func testLateMessageEditDuringArrowRevealPreservesTheViewport() async throws {
        let fixture = try await makeFixture()
        defer { fixture.close() }
        fixture.scroll.setContentOffset(CGPoint(x: 0,
            y: ConversationTailScrollAnimator.targetOffset(in: fixture.scroll) / 3), animated: false)
        try await Task.sleep(for: .milliseconds(200))
        let originalInset = fixture.scroll.contentInset
        let jump = try XCTUnwrap(ConversationMotionProbeRegistry.goToLatest)
        jump()
        var fadingCover: UIView?
        for _ in 0..<150 {
            try await Task.sleep(for: .milliseconds(5))
            if let cover = fixture.window.subviews.first(where: { $0.accessibilityIdentifier == "conversation-jump-cover" }),
               let opacity = cover.layer.presentation()?.opacity, opacity > 0.5, opacity < 0.9 {
                fadingCover = cover; break
            }
        }
        let cover = try XCTUnwrap(fadingCover)
        let coveredFrame = cover.frame
        let originalHeight = fixture.scroll.contentSize.height
        let visibleOffset = fixture.scroll.contentOffset.y
        let latest = try XCTUnwrap(fixture.model.messages(for: fixture.conversation).last)
        let edited = await fixture.model.editMessage(latest, text: "Shorter synthetic message", in: fixture.conversation)
        XCTAssertTrue(edited)
        var sampledResizeDuringFade = false
        var previousVisibleOffset: CGFloat? = visibleOffset
        for _ in 0..<150 {
            try await Task.sleep(for: .milliseconds(5))
            let currentCover = fixture.window.subviews.first {
                $0.accessibilityIdentifier == "conversation-jump-cover"
            }
            let opacity = currentCover?.layer.presentation()?.opacity ?? Float(currentCover?.alpha ?? 0)
            if opacity >= 0.99 { previousVisibleOffset = nil; continue }
            if let currentCover, opacity > 0.1,
               fixture.scroll.contentSize.height < originalHeight - 1 {
                sampledResizeDuringFade = true
                if let previousVisibleOffset {
                    XCTAssertEqual(fixture.scroll.contentOffset.y, previousVisibleOffset, accuracy: 1)
                }
                previousVisibleOffset = fixture.scroll.contentOffset.y
                XCTAssertEqual(currentCover.frame.height, coveredFrame.height, accuracy: 1)
            }
        }
        XCTAssertTrue(sampledResizeDuringFade, "The fixture must resize while the destination is visible through the cover")
        XCTAssertEqual(fixture.scroll.contentInset, originalInset)
        XCTAssertEqual(fixture.scroll.contentOffset.y,
            ConversationTailScrollAnimator.targetOffset(in: fixture.scroll), accuracy: 1)
        XCTAssertFalse(fixture.window.subviews.contains { $0.accessibilityIdentifier == "conversation-jump-cover" })
    }

    func testGoToLatestAfterFarHistoryJumpsShowsTheLatestRows() async throws {
        ConversationMotionProbeRegistry.enabled = true
        ConversationMotionProbeRegistry.views = [:]
        let store = try LocalMessageStore(inMemory: true)
        let model = AppModel(cache: store, previewMode: true)
        let accountID = try XCTUnwrap(model.account?.accountId)
        let conversation = ConversationSummary(id: "group:far-jump-latest", kind: .group,
            peerAccountId: "fixture-peer", agentId: nil, ownerDisplayName: nil,
            displayName: "Far jump fixture", lastMessage: "Ready", lastActivityAt: Date(),
            unreadCount: 0, avatarSource: nil, agentActivity: .ready, sessionId: "far-jump-latest")
        // Mixed row heights keep the lazy stack's estimates for unmeasured rows wrong.
        let messages = (0..<48).map { index in
            let isQuestion = index % 3 == 0
            return ChatMessage(id: "far-jump-\(index)", conversationId: conversation.id,
                author: isQuestion ? .person : .agent,
                authorName: isQuestion ? "Fixture person" : "Fixture agent",
                text: isQuestion ? "@Kordi What is on my calendar?" : Array(repeating:
                    "A synthetic calendar response with a proposed meeting and more details.",
                    count: 1 + index % 9).joined(separator: "\n\n"),
                createdAt: Date().addingTimeInterval(Double(index - 48) * 60),
                deliveryState: .sent, errorMessage: nil,
                requestMessageId: isQuestion ? nil : "far-jump-\(index - index % 3)")
        }
        store.saveMessages(messages, conversationId: conversation.id, accountId: accountID, hasEarlier: false)
        let scene = try XCTUnwrap(UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first)
        let previous = scene.windows.first(where: \.isKeyWindow)
        let window = UIWindow(windowScene: scene)
        window.frame = scene.coordinateSpace.bounds
        let navigation = SendMotionNavigation()
        let controller = UIHostingController(rootView: SendMotionHost(navigation: navigation, model: model,
            calls: KordiCallCoordinator(), notifications: KordiNotificationCoordinator()))
        window.rootViewController = controller
        window.makeKeyAndVisible()
        defer {
            window.isHidden = true; window.rootViewController = nil; previous?.makeKeyAndVisible()
            ConversationMotionProbeRegistry.enabled = false
            ConversationMotionProbeRegistry.views = [:]
            ConversationMotionProbeRegistry.setDraft = nil; ConversationMotionProbeRegistry.send = nil
            ConversationMotionProbeRegistry.goToLatest = nil
        }
        controller.view.layoutIfNeeded()
        navigation.path = [.conversation(conversation)]
        let ids = messages.map(model.timelineIdentity(for:))
        for _ in 0..<250 {
            if ConversationMotionProbeRegistry.frame(for: ids[47], in: window) != nil { break }
            try await Task.sleep(for: .milliseconds(20))
        }
        func transcript(in view: UIView) -> UIScrollView? {
            if let scroll = view as? UIScrollView, !(scroll is UITextView),
               scroll.contentSize.height > scroll.bounds.height + 100 { return scroll }
            return view.subviews.lazy.compactMap { transcript(in: $0) }.first
        }
        let scroll = try XCTUnwrap(transcript(in: controller.view))
        let jump = try XCTUnwrap(ConversationMotionProbeRegistry.goToLatest)
        func viewport() -> CGRect { scroll.convert(scroll.bounds.inset(by: scroll.adjustedContentInset), to: window) }
        func drawsRows() -> Bool {
            ids.contains { ConversationMotionProbeRegistry.frame(for: $0, in: window).map {
                $0.intersection(viewport()).height > 1 } ?? false }
        }
        // Raw jumps over rows that were never laid out can leave the iOS 27 lazy
        // stack with an estimated end where it draws no rows.
        for fraction in [0.75, 0.5, 0.25, 0, 0.25, 0.5, 0.75, 1.0] {
            let target = max(0, ConversationTailScrollAnimator.targetOffset(in: scroll)) * fraction
            scroll.setContentOffset(CGPoint(x: 0, y: target), animated: false)
            try await Task.sleep(for: .milliseconds(400))
        }
        for round in 0..<6 {
            scroll.setContentOffset(CGPoint(x: 0,
                y: ConversationTailScrollAnimator.targetOffset(in: scroll) * 0.75), animated: false)
            try await Task.sleep(for: .milliseconds(600))
            jump()
            var covered = false
            var blankFrames = 0
            var uncoveredFrames = 0
            for _ in 0..<300 {
                try await Task.sleep(for: .milliseconds(16))
                let cover = fixtureCover(in: window)
                let opacity = cover.map { $0.layer.presentation()?.opacity ?? Float($0.alpha) }
                if cover != nil { covered = true }
                // Check every frame on which the destination shows through the cover.
                guard covered, (opacity ?? 0) < 0.99 else { continue }
                if !drawsRows() { blankFrames += 1 }
                if cover == nil { uncoveredFrames += 1 }
                if uncoveredFrames >= 20 { break }
            }
            let image = UIGraphicsImageRenderer(bounds: window.bounds).image { _ in
                window.drawHierarchy(in: window.bounds, afterScreenUpdates: false)
            }
            let attachment = XCTAttachment(image: image)
            attachment.name = "Go to latest after far history jumps, round \(round)"
            attachment.lifetime = .keepAlways
            add(attachment)
            XCTAssertTrue(covered, "Round \(round) must use the long-jump transition")
            XCTAssertEqual(blankFrames, 0, "Go to latest revealed a viewport without rows in round \(round)")
            XCTAssertEqual(scroll.contentOffset.y, ConversationTailScrollAnimator.targetOffset(in: scroll), accuracy: 1)
            let latest = ConversationMotionProbeRegistry.frame(for: ids[47], in: window)
            XCTAssertNotNil(latest, "The latest row must be drawn after round \(round)")
            if let latest {
                XCTAssertGreaterThan(latest.maxY, viewport().minY)
                XCTAssertLessThanOrEqual(latest.maxY, viewport().maxY + 1, "The latest row's end must be visible")
            }
        }
    }

    private func fixtureCover(in window: UIWindow) -> UIView? {
        window.subviews.first { $0.accessibilityIdentifier == "conversation-jump-cover" }
    }

    @MainActor
    private struct Fixture {
        let model: AppModel
        let account: CloudAccount
        let conversation: ConversationSummary
        let window: UIWindow
        let previousWindow: UIWindow?
        let scroll: UIScrollView
        let directory: URL

        func wires(read: Bool) -> [CloudMessageDTO] {
            (0..<48).map { index in
                let date = Date(timeIntervalSince1970: Double(1_000 + index)).ISO8601Format()
                return CloudMessageDTO(messageId: "navigation-\(index)", clientMessageId: "navigation-client-\(index)",
                    fromAccountId: account.accountId, toAccountId: "fixture-peer",
                    body: String(repeating: "Synthetic message \(index) for scroll navigation.\n", count: 1 + index % 6),
                    createdAt: date, deliveredAt: date, readAt: read ? date : nil, direction: "outgoing",
                    sessionId: conversation.sessionId, conversationId: "canonical-navigation",
                    conversationSequence: Int64(index + 1), version: 1)
            }
        }

        func close() {
            window.isHidden = true; window.rootViewController = nil; previousWindow?.makeKeyAndVisible()
            ConversationMotionProbeRegistry.enabled = false
            ConversationMotionProbeRegistry.views = [:]
            ConversationMotionProbeRegistry.setDraft = nil; ConversationMotionProbeRegistry.send = nil
            ConversationMotionProbeRegistry.goToLatest = nil
            try? FileManager.default.removeItem(at: directory)
        }
    }

    private func makeFixture() async throws -> Fixture {
        ConversationMotionProbeRegistry.enabled = true
        ConversationMotionProbeRegistry.views = [:]
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        let model = AppModel(cache: try LocalMessageStore(inMemory: true),
            wireCache: CloudWireCache(directory: directory), previewMode: true)
        let account = try XCTUnwrap(model.account)
        let conversation = ConversationSummary(id: "person:navigation-fixture", kind: .person,
            peerAccountId: "fixture-peer", agentId: nil, ownerDisplayName: nil, displayName: "Navigation fixture",
            lastMessage: "Latest", lastActivityAt: Date(), unreadCount: 0, avatarSource: nil,
            agentActivity: .ready, sessionId: "navigation-fixture")
        let scene = try XCTUnwrap(UIApplication.shared.connectedScenes.compactMap { $0 as? UIWindowScene }.first)
        let previous = scene.windows.first(where: \.isKeyWindow)
        let window = UIWindow(windowScene: scene)
        let temporary = Fixture(model: model, account: account, conversation: conversation,
            window: window, previousWindow: previous, scroll: UIScrollView(), directory: directory)
        _ = await model.applyConversationHistoryPage(CloudConversationMessagePage(
            messages: temporary.wires(read: false), nextBeforeSequence: nil, hasMore: false),
            to: conversation, account: account)
        let navigation = SendMotionNavigation()
        let controller = UIHostingController(rootView: SendMotionHost(navigation: navigation, model: model,
            calls: KordiCallCoordinator(), notifications: KordiNotificationCoordinator()))
        window.rootViewController = controller
        window.makeKeyAndVisible()
        navigation.path = [.conversation(conversation)]
        let latest = model.timelineIdentity(for: try XCTUnwrap(model.messages(for: conversation).last))
        // These cases start in an already opened chat. Cold-entry positioning
        // is covered separately; establish this fixture's native start position.
        try await Task.sleep(for: .milliseconds(500))
        func transcript(in view: UIView) -> UIScrollView? {
            if let scroll = view as? UIScrollView, !(scroll is UITextView), scroll.contentSize.height > scroll.bounds.height { return scroll }
            return view.subviews.lazy.compactMap { transcript(in: $0) }.first
        }
        for _ in 0..<200 {
            if let scroll = transcript(in: controller.view) {
                scroll.setContentOffset(CGPoint(x: 0, y: ConversationTailScrollAnimator.targetOffset(in: scroll)), animated: false)
            }
            if let frame = ConversationMotionProbeRegistry.frame(for: latest, in: window),
               frame.intersects(window.bounds), let row = ConversationMotionProbeRegistry.views[latest]?.value {
                var ancestor = row.superview
                while let view = ancestor, !(view is UIScrollView) { ancestor = view.superview }
                if let scroll = ancestor as? UIScrollView,
                   abs(scroll.contentOffset.y - ConversationTailScrollAnimator.targetOffset(in: scroll)) < 1 {
                    try await Task.sleep(for: .milliseconds(400))
                    return Fixture(model: model, account: account, conversation: conversation,
                        window: window, previousWindow: previous, scroll: scroll, directory: directory)
                }
            }
            try await Task.sleep(for: .milliseconds(20))
        }
        temporary.close()
        XCTFail("The synthetic navigation fixture did not become visible")
        throw NSError(domain: "ScrollNavigationFixture", code: 1)
    }
}
