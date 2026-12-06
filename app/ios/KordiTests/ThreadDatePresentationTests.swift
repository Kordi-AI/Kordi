import XCTest
@testable import Kordi

final class ThreadDatePresentationTests: XCTestCase {
    func testDailyBoundariesIgnoreGapsAndSystemEventsButPreserveGrouping() {
        let calendar = calendar("UTC")
        let messages = [
            message("first", date: "2026-10-02T09:00:00Z"),
            message("later", date: "2026-10-02T18:00:00Z"),
            message("join", date: "2026-10-02T18:01:00Z", kind: ChatMessage.groupMemberJoinMessageKind),
            message("tomorrow", date: "2026-10-03T00:01:00Z"),
            message("reply", date: "2026-10-03T00:02:00Z"),
        ]
        let presentation = ConversationTimelinePresentation.make(messages: messages, selfAccountId: nil, participants: [], calendar: calendar)
        XCTAssertEqual(presentation.map(\.showsDateDivider), [true, false, false, true, false])
        XCTAssertEqual(presentation.map(\.showsTimestamp), [true, true, false, true, false])
        XCTAssertFalse(presentation[1].groupedWithPrevious)
        XCTAssertFalse(presentation[3].groupedWithPrevious)
        XCTAssertTrue(presentation[4].groupedWithPrevious)
    }

    func testEventsAndMessagesShareOneTimestampPerThirtyMinutePeriod() {
        let pin = "session_pin_activity"
        let messages = [
            message("first", date: "2026-11-08T18:10:00Z"),
            message("reply", date: "2026-11-08T18:12:00Z"),
            message("pin", date: "2026-11-08T18:50:00Z", kind: pin),
            message("unpin", date: "2026-11-08T18:50:00Z", kind: pin),
            message("join", date: "2026-11-08T18:50:15Z", kind: ChatMessage.groupMemberJoinMessageKind),
            message("few-minutes-later", date: "2026-11-08T18:53:00Z", kind: pin),
            message("new-period", date: "2026-11-08T19:40:00Z", kind: pin),
            message("question", date: "2026-11-08T19:41:00Z"),
            message("between-messages", date: "2026-11-08T19:44:00Z", kind: pin),
            message("thanks", date: "2026-11-08T19:46:00Z"),
            message("opens-day", date: "2026-11-10T08:30:00Z", kind: pin),
            message("next-day", date: "2026-11-10T08:32:00Z"),
        ]
        let presentation = ConversationTimelinePresentation.make(messages: messages, selfAccountId: nil, participants: [], calendar: calendar("UTC"))
        // A run in the same minute, events minutes apart, and messages after an event
        // that opened the period share its time; a 30-minute gap or a new day starts another.
        XCTAssertEqual(zip(messages, presentation).filter { $1.showsTimestamp }.map { $0.0.id }, ["first", "pin", "new-period", "opens-day"])
        XCTAssertEqual(zip(messages, presentation).filter { $1.showsDateDivider }.map { $0.0.id }, ["first", "opens-day"])
        XCTAssertEqual(ConversationTimelinePresentation.timestampGap, 30 * 60)
    }

    @MainActor
    func testClockOnlyTimestampDropsTheDayForThreadEvents() {
        let date = ISO8601DateFormatter().date(from: "2026-11-08T18:50:00Z")!
        let later = ISO8601DateFormatter().date(from: "2026-12-05T12:00:00Z")!
        let locale = Locale(identifier: "en_US")
        let sameDay = ConversationTimestampFormatter.label(for: date, now: date, calendar: calendar("UTC"), locale: locale)
        XCTAssertEqual(ConversationTimestampFormatter.label(for: date, now: later, calendar: calendar("UTC"), locale: locale, clockOnly: true), sameDay)
        XCTAssertNotEqual(ConversationTimestampFormatter.label(for: date, now: later, calendar: calendar("UTC"), locale: locale), sameDay)
    }

    func testDayBoundariesFollowTheViewerTimeZoneAndPrependingHistory() {
        let messages = [message("first", date: "2026-10-03T06:59:00Z"), message("next", date: "2026-10-03T07:01:00Z")]
        func boundaries(_ messages: [ChatMessage], zone: String) -> [Bool] {
            ConversationTimelinePresentation.make(messages: messages, selfAccountId: nil, participants: [], calendar: calendar(zone)).map(\.showsDateDivider)
        }
        XCTAssertEqual(boundaries(messages, zone: "UTC"), [true, false])
        XCTAssertEqual(boundaries(messages, zone: "America/Los_Angeles"), [true, true])
        let prepended = [message("earlier", date: "2026-10-03T06:30:00Z")] + messages
        XCTAssertEqual(boundaries(prepended, zone: "America/Los_Angeles"), [true, false, true])
        XCTAssertTrue(ConversationTimelinePresentation.make(messages: [], selfAccountId: nil, participants: []).isEmpty)
    }

    func testDateLabelHasNoClockTimeAndIncludesTheYear() {
        let date = ISO8601DateFormatter().date(from: "2026-10-03T06:59:00Z")!
        let locale = Locale(identifier: "en_US")
        XCTAssertEqual(ThreadDateFormatter.label(for: date, calendar: calendar("UTC"), locale: locale), "October 3, 2026")
        XCTAssertEqual(ThreadDateFormatter.label(for: date, calendar: calendar("America/Los_Angeles"), locale: locale), "October 2, 2026")
    }

    private func calendar(_ zone: String) -> Calendar {
        var result = Calendar(identifier: .gregorian)
        result.timeZone = TimeZone(identifier: zone)!
        return result
    }

    private func message(_ id: String, date: String, kind: String? = nil) -> ChatMessage {
        ChatMessage(id: id, conversationId: "synthetic-date-test", author: .person, authorName: "Maya Chen",
                    text: id, createdAt: ISO8601DateFormatter().date(from: date)!, deliveryState: .sent,
                    errorMessage: nil, requestMessageId: nil, messageKind: kind)
    }
}
