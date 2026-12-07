import XCTest
@testable import Kordi

final class KordiIncomingLinkTests: XCTestCase {
    private let inviteToken = "kordi_gi_" + String(repeating: "a", count: 40) + "B-_"
    private let documentToken = "kordi_ds_" + String(repeating: "A", count: 21) + "-_" + String(repeating: "z", count: 20)

    private func url(_ value: String) throws -> URL {
        try XCTUnwrap(URL(string: value), value)
    }

    /// What iOS hands the scene when a universal link opens the app.
    private func universalLink(_ value: String, type: String = NSUserActivityTypeBrowsingWeb) throws -> KordiIncomingLink? {
        let activity = NSUserActivity(activityType: type)
        activity.webpageURL = try url(value)
        return KordiIncomingLink(userActivity: activity)
    }

    func testUniversalLinksOpenGroupInvitesAndDocuments() throws {
        XCTAssertEqual(
            try universalLink("https://kordi.ai/g/\(inviteToken)"),
            .groupInvite(GroupInviteLink(token: inviteToken))
        )
        XCTAssertEqual(
            try universalLink("https://kordi.ai/d/\(documentToken)"),
            .document(SharedDocumentLink(token: documentToken))
        )
    }

    func testUniversalAndAppSchemeLinksReachTheSameFlow() throws {
        XCTAssertEqual(
            try universalLink("https://kordi.ai/g/\(inviteToken)"),
            KordiIncomingLink(url: try url("kordi://group-invite/\(inviteToken)"))
        )
        XCTAssertEqual(
            try universalLink("https://kordi.ai/d/\(documentToken)"),
            KordiIncomingLink(url: try url("kordi://document/\(documentToken)"))
        )
    }

    func testIgnoresOtherActivitiesAndPages() throws {
        XCTAssertNil(try universalLink("https://kordi.ai/g/\(inviteToken)", type: "ai.kordi.conversation"))
        XCTAssertNil(KordiIncomingLink(userActivity: NSUserActivity(activityType: NSUserActivityTypeBrowsingWeb)))
        for value in [
            "https://kordi.ai/",
            "https://kordi.ai/download",
            "https://kordi.ai/g/",
            "https://kordi.ai/g/abc",
            "https://kordi.ai/g/\(inviteToken)/extra",
            "https://kordi.ai/g/\(documentToken)",
            "https://kordi.ai/i/\(inviteToken)",
            "https://kordi.ai.example.com/g/\(inviteToken)",
            "https://example.com/d/\(documentToken)",
        ] {
            XCTAssertNil(try universalLink(value), value)
        }
    }

    func testRoutesTheAppSchemeLinks() throws {
        XCTAssertEqual(
            KordiIncomingLink(url: try url("kordi://settings/connectors?provider=gmail")),
            .connectors(ConnectorsSettingsLink(providerID: "gmail"))
        )
        XCTAssertEqual(
            KordiIncomingLink(url: try url("kordi://common-ground/pair/K4M7-2QXA")),
            .commonGroundPair(CommonGroundPairLink(code: "K4M7-2QXA"))
        )
        XCTAssertNil(KordiIncomingLink(url: try url("https://example.com/")))
    }

    /// A link that launches the app before the account loads, or while
    /// signed out, waits for sign-in, also when the app is closed first.
    @MainActor
    func testAUniversalLinkOpenedBeforeSignInIsClaimedAfterSignIn() throws {
        let suiteName = "KordiIncomingLinkTests.\(UUID().uuidString)"
        let defaults = try XCTUnwrap(UserDefaults(suiteName: suiteName))
        defer { defaults.removePersistentDomain(forName: suiteName) }
        guard case let .groupInvite(link) = try universalLink("https://kordi.ai/g/\(inviteToken)") else {
            return XCTFail("not a group invite")
        }

        let center = GroupInviteCenter(defaults: defaults)
        center.receive(link)
        XCTAssertEqual(center.flow.queuedToken, inviteToken)

        var relaunched = GroupInviteCenter(defaults: defaults).flow
        XCTAssertEqual(relaunched.queuedToken, inviteToken)
        XCTAssertEqual(relaunched.signedIn(now: Date()), .claim(inviteToken))
    }
}
