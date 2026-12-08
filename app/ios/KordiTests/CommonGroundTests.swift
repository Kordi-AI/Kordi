import XCTest
@testable import Kordi

@MainActor
final class CommonGroundTests: XCTestCase {
    private static let baseURL = URL(string: "http://127.0.0.1:17082")!

    // Wire shapes from bridges/cloud-server/src/common_ground.
    static let ownerJSON = #"""
    {
      "card": {
        "workingOn": ["Agent memory"],
        "interests": ["Evaluation"],
        "canHelp": ["Rust"],
        "lookingFor": [],
        "hidden": ["Evaluation"],
        "revision": 3,
        "builtAt": "2026-10-19T10:00:00.123456Z",
        "profile": {
          "latest": ["Agent memory"],
          "earlier": ["Compilers"],
          "timeline": [{"period": "Q3 2026", "topics": ["Agent memory"]}],
          "topics": {"Agent memory": {"refs": ["e1"], "firstSeen": "2026-08-01", "lastSeen": "2026-10-01", "score": 0.8}},
          "evidence": {"e1": {"source": "iPhone Calendar", "title": "Memory sync", "date": "2026-10-01", "url": null, "snippet": ""}}
        }
      },
      "sharing": true,
      "build": {"status": "idle", "errorCode": null},
      "used": ["notes"]
    }
    """#

    static let buildingJSON = #"{"card":null,"sharing":true,"build":{"status":"building","errorCode":null}}"#
    static let idleJSON = #"{"card":null,"sharing":true,"build":{"status":"idle","errorCode":null}}"#

    static let resultsJSON = #"""
    {
      "status": "matching",
      "people": [{
        "person": {"accountId": "acct_b", "name": "Priya", "avatarUrl": null},
        "score": 82,
        "headline": "Both work on agent memory",
        "relationship": {"contact": false, "request": "incoming", "requestId": "req_1", "conversationId": null}
      }],
      "topics": [{"label": "Agent memory", "people": [{"accountId": "acct_a", "name": "Alex", "avatarUrl": null}]}],
      "suggestion": null,
      "groups": [{"groupSpaceId": "gs_1", "conversationId": "c_1", "name": "Memory", "memberCount": 3,
                  "createdBy": {"accountId": "acct_b", "name": "Priya", "avatarUrl": null}, "joined": false}],
      "invitations": [{"invitationRef": "inv_1", "groupSpaceId": "gs_1", "name": "Memory",
                       "from": {"accountId": "acct_b", "name": "Priya", "avatarUrl": null}, "createdAt": "2026-10-20T09:00:00Z"}]
    }
    """#

    static let matchJSON = #"""
    {
      "status": "ready",
      "person": {"accountId": "acct_b", "name": "Priya", "avatarUrl": null},
      "score": 82,
      "headline": "Both work on agent memory",
      "shared": [{"topic": "Agent memory", "theirTopic": "Memory for agents", "why": "Same problem"}],
      "youBring": [{"topic": "Rust", "for": "Fast sync", "why": "You ship Rust"}],
      "theyBring": [],
      "nextStep": "Compare notes",
      "relationship": {"contact": true, "request": null, "requestId": null, "conversationId": "c_9"}
    }
    """#

    private func decode<T: Decodable>(_ type: T.Type, _ json: String) throws -> T {
        try JSONDecoder().decode(type, from: Data(json.utf8))
    }

    // MARK: Decoding

    func testOwnerViewDecodesCardProfileAndBuild() throws {
        let view = try decode(CommonGroundOwnerView.self, Self.ownerJSON)
        let card = try XCTUnwrap(view.card)
        XCTAssertEqual(card.topics.workingOn, ["Agent memory"])
        XCTAssertEqual(card.hidden, ["Evaluation"])
        XCTAssertEqual(card.revision, 3)
        XCTAssertEqual(card.profile?.latest, ["Agent memory"])
        XCTAssertEqual(card.profile?.evidence(for: "Agent memory").first?.item.title, "Memory sync")
        XCTAssertEqual(view.build.status, "idle")

        let building = try decode(CommonGroundOwnerView.self, Self.buildingJSON)
        XCTAssertNil(building.card)
        XCTAssertEqual(building.build.status, "building")
    }

    func testResultsDecodeRelationshipsGroupsAndInvitations() throws {
        let results = try decode(CommonGroundResults.self, Self.resultsJSON)
        XCTAssertTrue(results.isMatching)
        XCTAssertEqual(results.people.first?.score, 82)
        XCTAssertEqual(results.people.first?.relationship?.request, "incoming")
        XCTAssertEqual(results.groups.first?.joined, false)
        XCTAssertEqual(results.invitations.first?.from.displayName, "Priya")
        XCTAssertNil(results.suggestion)
    }

    func testMatchDecodesReadyAndPending() throws {
        let match = try decode(CommonGroundMatch.self, Self.matchJSON)
        XCTAssertTrue(match.isReady)
        XCTAssertEqual(match.youBring.first?.target, "Fast sync")
        XCTAssertEqual(match.relationship?.conversationId, "c_9")

        let pending = try decode(CommonGroundMatch.self, #"{"status":"matching","person":{"accountId":"acct_b","name":"Priya","avatarUrl":null},"relationship":{"contact":false,"request":null,"requestId":null,"conversationId":null}}"#)
        XCTAssertTrue(pending.isMatching)
        XCTAssertNil(pending.score)
        XCTAssertTrue(pending.shared.isEmpty)
    }

    func testResultsKeepEstimatedPeopleAndDefaultTheFlag() throws {
        let results = try decode(CommonGroundResults.self, #"""
        {
          "status": "matching", "topics": [], "suggestion": null,
          "people": [
            {"person": {"accountId": "acct_a", "name": "Hana", "avatarUrl": null}, "score": 82, "headline": "Agent memory"},
            {"person": {"accountId": "acct_b", "name": "Priya", "avatarUrl": null}, "score": 41, "headline": "Evaluation", "estimated": true},
            {"person": {"accountId": "acct_c", "name": "Maya", "avatarUrl": null}, "score": 12, "estimated": false}
          ]
        }
        """#)
        XCTAssertTrue(results.isMatching)
        XCTAssertEqual(results.people.map(\.id), ["acct_a", "acct_b", "acct_c"])
        XCTAssertEqual(results.people.map(\.estimated), [false, true, false])
        XCTAssertEqual(results.people[1].score, 41)
        XCTAssertEqual(results.people[2].headline, "")
    }

    func testPendingMatchKeepsEstimateTopicsWithEmptyReasons() throws {
        let match = try decode(CommonGroundMatch.self, #"""
        {
          "status": "matching", "profileId": "prof_1",
          "person": {"accountId": "acct_b", "name": "Priya", "avatarUrl": null},
          "score": 41, "headline": "Agent memory",
          "shared": [{"topic": "Agent memory", "theirTopic": "Memory for agents", "why": ""}, {"topic": "Rust"}, {"why": "no topic"}],
          "youBring": [{"topic": "Evaluation", "for": "Benchmarks", "why": ""}],
          "theyBring": [],
          "nextStep": "",
          "estimated": true
        }
        """#)
        XCTAssertTrue(match.isMatching)
        XCTAssertFalse(match.isReady)
        XCTAssertTrue(match.estimated)
        XCTAssertTrue(match.hasEstimateTopics)
        XCTAssertEqual(match.score, 41)
        XCTAssertEqual(match.shared.map(\.topic), ["Agent memory", "Rust"])
        XCTAssertEqual(match.shared.map(\.why), ["", ""])
        XCTAssertEqual(match.shared[1].theirTopic, "")
        XCTAssertEqual(match.youBring.first?.target, "Benchmarks")
        XCTAssertEqual(match.nextStep, "")

        let older = try decode(CommonGroundMatch.self, #"{"status":"matching","person":{"accountId":"acct_b","name":"Priya","avatarUrl":null}}"#)
        XCTAssertFalse(older.estimated)
        XCTAssertFalse(older.hasEstimateTopics)

        let ready = try decode(CommonGroundMatch.self, Self.matchJSON)
        XCTAssertFalse(ready.estimated)
        XCTAssertFalse(ready.hasEstimateTopics)
    }

    func testReadyMatchCanBeOnlyAnEstimate() throws {
        let match = try decode(CommonGroundMatch.self, #"""
        {
          "status": "ready",
          "person": {"accountId": "acct_b", "name": "Priya", "avatarUrl": null},
          "score": 41, "headline": "Agent memory",
          "shared": [{"topic": "Agent memory", "theirTopic": "Memory for agents", "why": ""}],
          "youBring": [], "theyBring": [], "nextStep": "",
          "estimated": true
        }
        """#)
        XCTAssertTrue(match.isReady)
        XCTAssertFalse(match.isMatching, "ready stops polling even when estimated")
        XCTAssertTrue(match.estimated)
        XCTAssertFalse(match.hasEstimateTopics)
        XCTAssertEqual(match.shared.first?.why, "")
        XCTAssertEqual(match.nextStep, "")
    }

    func testRoomDecodesMembersWithRelationship() throws {
        let room = try decode(CommonGroundRoom.self, #"""
        {"roomId":"r","code":"4821","name":"","openedByYou":true,"expiresAt":"2026-10-21T09:00:00Z",
         "members":[{"accountId":"acct_b","name":"Priya","avatarUrl":null,"hasCard":true,
                     "relationship":{"contact":true,"request":null,"requestId":null,"conversationId":null}}]}
        """#)
        XCTAssertEqual(room.title, "Room 4821")
        XCTAssertEqual(room.members.first?.relationship?.contact, true)
        XCTAssertTrue(room.groups.isEmpty)
    }

    func testRoomListDecodesAndDefaultsOpen() throws {
        let list = try decode(CommonGroundRoomList.self, #"""
        {"rooms":[{"code":"4821","name":"","open":false,"memberCount":3,"joinedAt":"2026-10-20T09:00:00Z",
                   "lastActivityAt":"2026-10-20T10:00:00Z","themeCount":1},
                  {"code":"1234","name":"Agents meetup","memberCount":1,"themeCount":4}]}
        """#)
        XCTAssertEqual(list.rooms.map(\.code), ["4821", "1234"])
        XCTAssertEqual(list.rooms[0].title, "Room 4821")
        XCTAssertEqual(list.rooms[0].subtitle, "3 people · 1 topic · Closed")
        XCTAssertTrue(list.rooms[1].open)
        XCTAssertEqual(list.rooms[1].subtitle, "1 person · 4 topics")
        XCTAssertTrue(try decode(CommonGroundRoomList.self, "{}").rooms.isEmpty)

        let room = try decode(CommonGroundRoom.self, #"{"code":"4821","open":false}"#)
        XCTAssertFalse(room.open)
        XCTAssertTrue(try decode(CommonGroundRoom.self, #"{"code":"4821"}"#).open)
        let group = try decode(CommonGroundGroup.self, #"{"groupSpaceId":"gs_1","name":"Memory agents","topic":"Agent memory"}"#)
        XCTAssertEqual(group.topic, "Agent memory")
        XCTAssertNil(try decode(CommonGroundGroup.self, #"{"groupSpaceId":"gs_1"}"#).topic)
    }

    func testGroupMembersDecodeAndFallBack() throws {
        let with = try decode(CommonGroundGroup.self, #"{"groupSpaceId":"gs_1","memberCount":3,"members":[{"accountId":"a","name":"Ana","avatarUrl":"https://x/a.png"},{"accountId":"b","name":"Bo"}]}"#)
        XCTAssertEqual(with.members.map(\.accountId), ["a", "b"])
        XCTAssertEqual(with.members.first?.avatarUrl, "https://x/a.png")
        XCTAssertNil(with.members.last?.avatarUrl)
        XCTAssertTrue(try decode(CommonGroundGroup.self, #"{"groupSpaceId":"gs_1"}"#).members.isEmpty)
    }

    func testGroupDetailLine() throws {
        func line(_ json: String) throws -> String? { try decode(CommonGroundGroup.self, json).detailLine }
        XCTAssertEqual(try line(#"{"groupSpaceId":"g","topic":"Agent memory","memberCount":3}"#), "From Agent memory · 3 members")
        XCTAssertEqual(try line(#"{"groupSpaceId":"g","memberCount":1}"#), "1 member")
        XCTAssertEqual(try line(#"{"groupSpaceId":"g","memberCount":2}"#), "2 members")
        XCTAssertEqual(try line(#"{"groupSpaceId":"g","topic":"Agent memory"}"#), "From Agent memory")
        XCTAssertNil(try line(#"{"groupSpaceId":"g"}"#))
    }

    /// A room group has only its root channel's shared title; Chats names the group by it.
    func testServerStartedGroupIsNamedByItsSharedTitle() {
        let account = PreviewData.make(now: Date(timeIntervalSince1970: 1_800_000_000)).account
        func canonical(_ sessionId: String, title: String) -> CloudChatConversation {
            CloudChatConversation(id: "c-\(sessionId)", kind: "group", sharedTitle: title, version: 1,
                createdByAccountId: "acct_b", legacySessionId: sessionId, forkedFromSessionId: nil,
                forkedFromMessageId: nil, latestMessageSequence: 0, createdAt: "2026-10-20T09:00:00Z",
                updatedAt: "2026-10-20T09:00:00Z", members: [],
                preferences: CloudChatPreferences(conversationId: "c-\(sessionId)", accountId: account.accountId, personalTitle: nil, version: 1))
        }
        let conversations = CloudConversationCatalog.build(
            account: account, contacts: [], ownedAgents: [], sharedAgents: [], messagesByPeer: [:],
            canonicalConversations: [canonical("session:group:room", title: "Memory agents"), canonical("session:group:plain", title: "Channel 1")]
        )
        let spaces = GroupSpaceCatalog.build(conversations: conversations, ownAccountId: account.accountId)
        XCTAssertEqual(spaces.first { $0.id == "group:session:group:room" }?.displayName, "Memory agents")
        XCTAssertNotEqual(spaces.first { $0.id == "group:session:group:plain" }?.displayName, "Channel 1")
    }

    // MARK: Relationship

    func testContactActionFollowsRelationship() {
        XCTAssertEqual(CommonGroundContactAction(nil), .hidden)
        XCTAssertEqual(CommonGroundContactAction(.init()), .add)
        XCTAssertEqual(CommonGroundContactAction(.init(request: "outgoing", requestId: "r")), .requested)
        XCTAssertEqual(CommonGroundContactAction(.init(request: "incoming", requestId: "r")), .accept)
        XCTAssertEqual(CommonGroundContactAction(.init(request: "incoming")), .requested)
        XCTAssertEqual(CommonGroundContactAction(.init(contact: true)), .message)
        XCTAssertTrue(CommonGroundContactAction.canMeet(.init(contact: true)))
        XCTAssertFalse(CommonGroundContactAction.canMeet(.init(request: "outgoing")))
    }

    func testPersonCommunicationActionsWaitForAcceptedContact() {
        for relationship in [
            CommonGroundRelationship(),
            .init(request: "outgoing", requestId: "r"),
            .init(request: "incoming", requestId: "r"),
            .init(request: "incoming"),
        ] {
            let state = CommonGroundPersonActionAvailability(relationship: relationship, busy: false)
            XCTAssertTrue(state.showsActions)
            XCTAssertTrue(state.showsContactAction)
            XCTAssertFalse(state.communicationEnabled, "A pending request must not unlock Message or Meet")
            XCTAssertEqual(state.contactActionEnabled, state.contactAction == .add || state.contactAction == .accept)
        }
        let accepted = CommonGroundPersonActionAvailability(relationship: .init(contact: true), busy: false)
        XCTAssertTrue(accepted.showsActions)
        XCTAssertFalse(accepted.showsContactAction, "Contacts should not gain a duplicate Message action")
        XCTAssertTrue(accepted.communicationEnabled)
    }

    func testPersonInviteIsOfferedToContactsAndNonContacts() {
        let stranger = CommonGroundPersonActionAvailability(relationship: CommonGroundRelationship(), busy: false)
        XCTAssertTrue(stranger.inviteEnabled)
        XCTAssertEqual(stranger.columns, 4)
        let contact = CommonGroundPersonActionAvailability(relationship: .init(contact: true), busy: false)
        XCTAssertTrue(contact.inviteEnabled)
        XCTAssertEqual(contact.columns, 3)
        XCTAssertFalse(CommonGroundPersonActionAvailability(relationship: nil, busy: false).inviteEnabled)
        XCTAssertFalse(CommonGroundPersonActionAvailability(relationship: .init(contact: true), busy: true).inviteEnabled)
    }

    // MARK: Group invitations

    func testInviteGroupsDecodeStatesAndSkipBadEntries() throws {
        let list = try decode(CommonGroundInviteGroups.self, #"""
        {"contact": true, "groups": [
          {"groupSpaceId": "session:group:a", "conversationId": "c_1", "name": "Infrastructure and CI", "memberCount": 3,
           "members": [{"accountId": "acct_a", "name": "Alex", "handle": "alex", "avatarUrl": null}], "state": null},
          {"groupSpaceId": "session:group:b", "name": " ", "memberCount": 2, "members": [], "state": "member"},
          {"groupSpaceId": "session:group:c", "name": "Reading", "memberCount": 4, "state": "invited"},
          {"groupSpaceId": "session:group:d", "name": "Later", "memberCount": 1, "state": "something-new"},
          {"name": "No id"}
        ]}
        """#)
        XCTAssertTrue(list.contact)
        XCTAssertEqual(list.groups.map(\.groupSpaceId), ["session:group:a", "session:group:b", "session:group:c", "session:group:d"])
        XCTAssertNil(list.groups[0].state)
        XCTAssertNil(list.groups[0].stateTitle)
        XCTAssertEqual(list.groups[0].participants.map(\.accountId), ["acct_a"])
        XCTAssertEqual(list.groups[1].title, "Group")
        XCTAssertEqual(list.groups[1].stateTitle, "Member")
        XCTAssertEqual(list.groups[2].stateTitle, "Invited")
        XCTAssertEqual(list.groups[3].state, .invited, "An unknown state cannot be picked")
    }

    func testGroupCandidatesShowTheirRoomOrMatch() throws {
        let list = try decode(CommonGroundGroupCandidates.self, #"""
        {"people": [
          {"person": {"accountId": "acct_c", "name": "Chen Wei", "handle": "chenwei", "avatarUrl": null}, "source": "Build night", "invited": false},
          {"person": {"accountId": "acct_i", "name": "Ines"}, "source": null, "invited": true},
          {"person": {"accountId": "acct_c", "name": "Chen Wei"}, "source": "Build night", "invited": false},
          {"source": "No person"}
        ]}
        """#)
        XCTAssertEqual(list.people.map(\.id), ["acct_c", "acct_i"])
        XCTAssertEqual(list.people[0].detail, "Build night")
        XCTAssertEqual(list.people[1].detail, "Match")
        XCTAssertTrue(list.people[1].invited)
    }

    func testInviteResultNamesOnlyUnsettledSkips() throws {
        let settled = try decode(CommonGroundGroupInviteResult.self, #"""
        {"invited": [{"accountId": "acct_c", "name": "Chen"}], "added": [],
         "skipped": [{"accountId": "acct_s", "reason": "member"}, {"accountId": "acct_i", "reason": "invited"}]}
        """#)
        XCTAssertNil(settled.problem)
        let declined = try decode(CommonGroundGroupInviteResult.self, #"{"invited": [], "added": [], "skipped": [{"accountId": "acct_d", "reason": "declined"}]}"#)
        XCTAssertEqual(declined.problem, "Could not invite one person.", "Declining stays quiet")
        let limited = try decode(CommonGroundGroupInviteResult.self, #"{"skipped": [{"accountId": "a", "reason": "unavailable"}, {"accountId": "b", "reason": "limit"}]}"#)
        XCTAssertTrue(limited.limitReached)
        XCTAssertEqual(limited.problem, CommonGroundGroupInviteResult.limitMessage)
    }

    func testRoomAndPersonInvitationsDecodeAndDeduplicate() throws {
        let room = try decode(RoomGroupInvitation.self, #"""
        {"invitationRef": "r_1", "code": "4821", "roomName": "Build night", "groupSpaceId": "session:group:a",
         "name": "Hackathon", "members": [], "memberCount": 2, "from": {"accountId": "acct_a", "name": "Alex Rivera"}}
        """#)
        XCTAssertEqual(room.kind, .room)
        XCTAssertEqual(room.code, "4821")
        XCTAssertEqual(room.fromLine, "Alex Rivera · from Build night")

        let person = try decode(RoomGroupInvitation.self, #"""
        {"kind": "group", "invitationRef": "p_1", "code": null, "roomName": null, "groupSpaceId": "session:group:b",
         "conversationId": "c_2", "name": "Infra", "members": [], "memberCount": 3, "from": {"accountId": "acct_a", "name": "Alex Rivera"}}
        """#)
        XCTAssertEqual(person.kind, .group)
        XCTAssertNil(person.code)
        XCTAssertEqual(person.fromLine, "Alex Rivera · from Grounding")

        let fromRoom = try decode(RoomGroupInvitation.self, #"""
        {"kind": "group", "invitationRef": "p_2", "code": null, "roomName": "Build night", "groupSpaceId": "session:group:a",
         "name": "Hackathon", "from": {"accountId": "acct_a", "name": "Alex Rivera"}}
        """#)
        XCTAssertEqual(fromRoom.fromLine, "Alex Rivera · from Build night")

        XCTAssertThrowsError(try decode(RoomGroupInvitation.self, #"""
        {"kind": "room", "invitationRef": "r_2", "code": null, "groupSpaceId": "g", "from": {"accountId": "a", "name": "A"}}
        """#), "A room invitation needs its code")
        XCTAssertThrowsError(try decode(RoomGroupInvitation.self, #"""
        {"kind": "other", "invitationRef": "x", "code": "1", "groupSpaceId": "g", "from": {"accountId": "a", "name": "A"}}
        """#))

        let deduplicated = RoomGroupInvitation.deduplicated([fromRoom, room, person, person])
        XCTAssertEqual(deduplicated.map(\.invitationRef), ["r_1", "p_1"], "The room invitation wins for the same group")
    }

    func testInviteGroupsReadAMissingRouteAsNoGroupsAndSendOnePerson() async throws {
        let model = stubbedModel()
        guard case .success(let none) = await model.inviteGroups(for: "acct_c") else { return XCTFail("A 404 reads as no groups") }
        XCTAssertTrue(none.groups.isEmpty)
        XCTAssertNil(model.notice)

        CommonGroundURLProtocol.stub("POST", "/v1/cloud/common-ground/group-invitations", [
            (200, #"{"invited": [{"accountId": "acct_c", "name": "Chen"}], "added": [], "skipped": []}"#),
            (200, #"{"invited": [], "added": [], "skipped": [{"accountId": "acct_c", "reason": "limit"}]}"#),
        ])
        let sent = await model.invite("acct_c", toGroup: "session:group:a")
        XCTAssertNil(sent)
        let body = try XCTUnwrap(CommonGroundURLProtocol.requests.last?.body)
        let json = try XCTUnwrap(JSONSerialization.jsonObject(with: body) as? [String: Any])
        XCTAssertEqual(json["groupSpaceId"] as? String, "session:group:a")
        XCTAssertEqual(json["accountIds"] as? [String], ["acct_c"])
        let limited = await model.invite("acct_c", toGroup: "session:group:a")
        XCTAssertEqual(limited?.message, CommonGroundGroupInviteResult.limitMessage)
        XCTAssertNil(model.busy)
    }

    func testPersonActionsRemainUnavailableWhileBusyOrRelationshipUnknown() {
        let unknown = CommonGroundPersonActionAvailability(relationship: nil, busy: false)
        XCTAssertFalse(unknown.showsActions)
        XCTAssertFalse(unknown.contactActionEnabled)
        XCTAssertFalse(unknown.communicationEnabled)
        for relationship in [CommonGroundRelationship(), .init(request: "incoming", requestId: "r"), .init(contact: true)] {
            let busy = CommonGroundPersonActionAvailability(relationship: relationship, busy: true)
            XCTAssertTrue(busy.showsActions)
            XCTAssertFalse(busy.contactActionEnabled)
            XCTAssertFalse(busy.communicationEnabled)
        }
    }

    // MARK: Capability

    func testAvailabilityNeedsSignInAndCapability() throws {
        let caps = try decode(CloudAuthCapabilities.self, #"{"password":true,"oauthProviders":[],"commonGroundVersion":1}"#)
        XCTAssertEqual(caps.commonGroundVersion, 1)
        XCTAssertTrue(CommonGroundAvailability.isEnabled(signedIn: true, capabilities: caps))
        XCTAssertFalse(CommonGroundAvailability.isEnabled(signedIn: false, capabilities: caps))
        XCTAssertFalse(CommonGroundAvailability.isEnabled(signedIn: true, capabilities: CloudAuthCapabilities(password: true)))
        XCTAssertFalse(CommonGroundAvailability.isEnabled(signedIn: true, capabilities: nil))
    }

    func testRateLimitNamesTheWaitInMinutes() {
        let limited = CloudAPIError(code: "rate_limited", message: "Try again in a minute.", statusCode: 429, retryAfterSeconds: 90)
        XCTAssertEqual(CommonGroundModel.message(for: limited), "Try again in 2 min.")
        let server = CloudAPIError(code: "common_ground_not_contacts", message: "Add them first.", statusCode: 409)
        XCTAssertEqual(CommonGroundModel.message(for: server), "Add them first.")
        XCTAssertNil(CommonGroundModel.message(for: CancellationError()))
    }

    func testMeetInputUsesLengthAndTrimmedTitle() throws {
        let start = try XCTUnwrap(ISO8601DateFormatter().date(from: "2026-10-20T10:00:00Z"))
        let input = CommonGroundMeetSheet.input(title: "  Meet Priya ", start: start, minutes: 90)
        XCTAssertEqual(input.title, "Meet Priya")
        XCTAssertEqual(input.startAt, "2026-10-20T10:00:00Z")
        XCTAssertEqual(input.endAt, "2026-10-20T11:30:00Z")
    }

    // MARK: Model

    private func stubbedModel() -> CommonGroundModel {
        CommonGroundURLProtocol.reset()
        let configuration = URLSessionConfiguration.ephemeral
        configuration.protocolClasses = [CommonGroundURLProtocol.self]
        let api = CloudAPIClient(baseURL: Self.baseURL, session: URLSession(configuration: configuration))
        return CommonGroundModel(me: CommonGroundPerson(accountId: "acct_a", name: "Alex")) { (api, "session-value") }
    }

    func testClosedRoomResultsDoNotPollAndRemoveLeaves() async throws {
        let model = stubbedModel()
        CommonGroundURLProtocol.stub("GET", "/v1/cloud/common-ground/rooms", [(200, #"{"rooms":[{"code":"4821","name":"","open":false,"memberCount":3,"themeCount":1}]}"#)])
        CommonGroundURLProtocol.stub("POST", "/v1/cloud/common-ground/rooms/4821/results", [(200, Self.resultsJSON)])
        CommonGroundURLProtocol.stub("POST", "/v1/cloud/common-ground/rooms/4821/leave", [(204, "")])

        await model.loadRooms()
        XCTAssertTrue(model.isClosed("4821"))
        XCTAssertEqual(model.roomTitle("4821"), "Room 4821")
        await model.loadResults("4821", quiet: true)
        await model.waitForResults("4821", every: .milliseconds(1))
        XCTAssertEqual(CommonGroundURLProtocol.paths.filter { $0.hasSuffix("/results") }.count, 1)

        await model.leaveRoom("4821")
        XCTAssertEqual(model.roomList?.isEmpty, true)
        XCTAssertTrue(CommonGroundURLProtocol.paths.contains("POST /v1/cloud/common-ground/rooms/4821/leave"))
    }

    func testRoomListHiddenWhenServerHasNoRoute() async {
        let model = stubbedModel()
        await model.loadRooms()
        XCTAssertNil(model.roomList)
        XCTAssertNil(model.notice)
    }

    func testCompletedRoomContinuesSyncingWhenAnotherPersonJoins() async throws {
        let model = stubbedModel()
        let empty = #"{"code":"4821","open":true,"members":[]}"#
        let joined = #"{"code":"4821","open":true,"members":[{"accountId":"acct_n","name":"Nadia"}]}"#
        let ready = #"{"status":"ready","people":[]}"#
        let updated = #"{"status":"ready","people":[{"person":{"accountId":"acct_n","name":"Nadia"},"score":82,"headline":"Shared interests"}]}"#
        model.setRoom(try JSONDecoder().decode(CommonGroundRoom.self, from: Data(empty.utf8)), code: "4821")
        CommonGroundURLProtocol.stub("GET", "/v1/cloud/common-ground/rooms/4821", [(200, empty), (200, joined)])
        CommonGroundURLProtocol.stub("POST", "/v1/cloud/common-ground/rooms/4821/results", [(200, ready), (200, updated)])

        let polling = Task { await model.followRoomResults("4821", every: .milliseconds(1)) }
        for _ in 0..<100 {
            if model.results["4821"]?.people.count == 1 { break }
            try await Task.sleep(for: .milliseconds(5))
        }
        polling.cancel()
        await polling.value
        XCTAssertTrue(model.hintWakes.isEmpty)
        XCTAssertEqual(model.rooms["4821"]?.members.count, 1)
        XCTAssertEqual(model.results["4821"]?.people.first?.person.accountId, "acct_n")
        let requestCount = CommonGroundURLProtocol.requests.count
        try await Task.sleep(for: .milliseconds(10))
        XCTAssertEqual(CommonGroundURLProtocol.requests.count, requestCount, "Leaving the page stops polling")
    }

    func testCancelledTaskDoesNotDispatchCommonGroundRequests() async {
        let model = stubbedModel()
        let configuration = URLSessionConfiguration.ephemeral
        configuration.protocolClasses = [CommonGroundURLProtocol.self]
        let api = CloudAPIClient(baseURL: Self.baseURL, session: URLSession(configuration: configuration))
        CommonGroundURLProtocol.stub("GET", "/v1/cloud/common-ground/rooms/4821", [(200, #"{"code":"4821","open":true,"members":[]}"#)])

        let cancelledClientCall = Task { () -> Bool in
            withUnsafeCurrentTask { $0?.cancel() }
            do {
                _ = try await api.commonGroundRoom(token: "session-value", code: "4821")
                return false
            } catch is CancellationError {
                return true
            } catch {
                return false
            }
        }
        let threwCancellation = await cancelledClientCall.value
        XCTAssertTrue(threwCancellation)

        let cancelledModelRefresh = Task { () -> Bool in
            withUnsafeCurrentTask { $0?.cancel() }
            return await model.refreshRoom("4821")
        }
        let refreshed = await cancelledModelRefresh.value
        XCTAssertFalse(refreshed)
        XCTAssertTrue(CommonGroundURLProtocol.requests.isEmpty)
    }

    func testClosedRoomRefreshesOnceThenStopsFollowing() async {
        let model = stubbedModel()
        CommonGroundURLProtocol.stub("GET", "/v1/cloud/common-ground/rooms/4821", [(200, #"{"code":"4821","open":false,"members":[]}"#)])
        CommonGroundURLProtocol.stub("POST", "/v1/cloud/common-ground/rooms/4821/results", [(200, #"{"status":"ready","people":[]}"#)])
        await model.followRoomResults("4821", every: .milliseconds(1))
        XCTAssertEqual(CommonGroundURLProtocol.paths.filter { $0.hasSuffix("/4821") }.count, 1)
        XCTAssertEqual(CommonGroundURLProtocol.paths.filter { $0.hasSuffix("/results") }.count, 1)
    }

    func testTopicGroupRequestCarriesTopic() async throws {
        let model = stubbedModel()
        CommonGroundURLProtocol.stub("POST", "/v1/cloud/common-ground/rooms/4821/group", [(201, #"""
        {"group":{"groupSpaceId":"gs_2","conversationId":"c_2","name":"Agent memory","memberCount":3,"joined":true},
         "added":[],"invited":[]}
        """#)])
        let theme = CommonGroundTheme(label: "Agent memory", people: [
            CommonGroundPerson(accountId: "acct_a", name: "Alex"), CommonGroundPerson(accountId: "acct_b", name: "Priya"),
        ])
        let draft = CommonGroundGroupDraft(theme: theme, me: "acct_a")
        XCTAssertEqual(draft.name, "Agent memory")
        XCTAssertEqual(draft.selected, ["acct_b"])

        let created = await model.createGroup(code: "4821", name: draft.name, memberIds: Array(draft.selected), topic: draft.topic)
        XCTAssertEqual(created?.group.groupSpaceId, "gs_2")
        let post = try XCTUnwrap(CommonGroundURLProtocol.requests.first)
        let body = try XCTUnwrap(JSONSerialization.jsonObject(with: XCTUnwrap(post.body)) as? [String: Any])
        XCTAssertEqual(body["topic"] as? String, "Agent memory")
        XCTAssertEqual(body["name"] as? String, "Agent memory")
        XCTAssertEqual(body["memberIds"] as? [String], ["acct_b"])
    }

    func testBuildPollsUntilTheCardIsReady() async throws {
        let model = stubbedModel()

        CommonGroundURLProtocol.stub("POST", "/v1/cloud/common-ground/card/build", [(202, Self.buildingJSON)])
        CommonGroundURLProtocol.stub("GET", "/v1/cloud/common-ground/card", [(200, Self.buildingJSON), (200, Self.ownerJSON)])

        let device = [CommonGroundDeviceItems(source: "iPhone Calendar", items: [.init(title: "Memory sync", date: "2026-10-01")])]
        await model.build(CommonGroundBuildRequest(memory: false, connectors: true, device: device, links: "", notes: "Agents"))
        XCTAssertTrue(model.isBuilding)
        XCTAssertFalse(model.hasCard)

        await model.waitForBuild(every: .milliseconds(1))
        XCTAssertFalse(model.isBuilding)
        XCTAssertEqual(model.card?.topics.workingOn, ["Agent memory"])
        XCTAssertEqual(model.myTopics, ["Agent memory", "Rust"])
        XCTAssertNil(model.notice)

        XCTAssertEqual(CommonGroundURLProtocol.paths.filter { $0 == "GET /v1/cloud/common-ground/card" }.count, 2)
        let post = try XCTUnwrap(CommonGroundURLProtocol.requests.first { $0.request.httpMethod == "POST" })
        XCTAssertEqual(post.request.value(forHTTPHeaderField: "Authorization"), "Bearer session-value")
        let body = try XCTUnwrap(JSONSerialization.jsonObject(with: XCTUnwrap(post.body)) as? [String: Any])
        XCTAssertEqual(body["connectors"] as? Bool, true)
        XCTAssertEqual((body["device"] as? [[String: Any]])?.first?["source"] as? String, "iPhone Calendar")
    }

    func testABuildStartThatFailedFollowsTheBuildTheServerStarted() async throws {
        let model = stubbedModel()
        // A gateway error after the server saved the build: the card shows it running.
        CommonGroundURLProtocol.stub("POST", "/v1/cloud/common-ground/card/build", [(502, "")])
        CommonGroundURLProtocol.stub("GET", "/v1/cloud/common-ground/card", [(200, Self.idleJSON), (200, Self.buildingJSON)])

        await model.build(CommonGroundBuildRequest(memory: false, connectors: false, device: [], links: "", notes: "Agents"), checkEvery: .milliseconds(1))
        XCTAssertTrue(model.isBuilding)
        XCTAssertNil(model.notice)
        XCTAssertNil(model.busy)
    }

    func testABuildStartWithNoBuildOnTheCardSaysItDidNotStart() async throws {
        let model = stubbedModel()
        CommonGroundURLProtocol.stub("POST", "/v1/cloud/common-ground/card/build", [(504, "")])
        CommonGroundURLProtocol.stub("GET", "/v1/cloud/common-ground/card", [(200, Self.idleJSON)])

        await model.build(CommonGroundBuildRequest(memory: false, connectors: false, device: [], links: "", notes: "Agents"), checkEvery: .milliseconds(1))
        XCTAssertFalse(model.isBuilding)
        XCTAssertEqual(model.notice, CommonGroundModel.buildNotStarted)
        XCTAssertEqual(CommonGroundURLProtocol.paths.filter { $0 == "GET /v1/cloud/common-ground/card" }.count, CommonGroundModel.buildStartChecks)
    }

    func testARunThatEndedWithoutACardSaysWhyAndNamesUnreadLinks() throws {
        let json = #"{"card":null,"sharing":true,"build":{"status":"failed","errorCode":"build_timed_out","unreadLinks":[{"url":"https://scholar.google.com/citations?user=abc","reason":"blocked"}]}}"#
        let view = try decode(CommonGroundOwnerView.self, json)
        XCTAssertEqual(view.build.unreadLinks?.map(\.line), ["scholar.google.com blocked Kordi from reading it."])
        let model = stubbedModel()
        model.apply(view)
        XCTAssertEqual(model.buildFailureMessage, "Building took too long. Try again.")
        // Older servers send no list.
        XCTAssertNil(try decode(CommonGroundOwnerView.self, Self.buildingJSON).build.unreadLinks)
    }

    func testABuildWithOnlyUnreadableLinksNamesTheLink() throws {
        let json = #"{"card":null,"sharing":true,"build":{"status":"failed","errorCode":"links_unread","unreadLinks":[{"url":"https://www.linkedin.com/in/your-name/","reason":"sign_in"}]}}"#
        let model = stubbedModel()
        model.apply(try decode(CommonGroundOwnerView.self, json))
        XCTAssertEqual(model.buildFailureMessage, "Kordi couldn't read your link, so there's nothing to build from.")
        XCTAssertEqual(model.owner?.build.unreadLinks?.map(\.line), ["LinkedIn needs sign-in, so Kordi can't read it."])
    }

    func testUnreadLinksSayWhyAndSignInSitesAreFlaggedBeforeBuild() {
        let scholar = "https://scholar.google.com/citations?user=abc"
        XCTAssertEqual(CommonGroundLinks.line(url: scholar, reason: "not_found"), "Nothing found at scholar.google.com.")
        XCTAssertEqual(CommonGroundLinks.line(url: scholar, reason: "unreachable"), "Couldn't reach scholar.google.com.")
        XCTAssertEqual(CommonGroundLinks.line(url: scholar, reason: "unreadable"), "scholar.google.com has no text Kordi can read.")
        // An older server reports LinkedIn's sign-in wall as unreadable.
        XCTAssertEqual(CommonGroundLinks.line(url: "https://www.linkedin.com/in/your-name/", reason: "unreadable"), "LinkedIn needs sign-in, so Kordi can't read it.")
        XCTAssertEqual(CommonGroundLinks.entries("linkedin.com/in/your-name; https://example.test/~jane\nworking on evals"), ["https://linkedin.com/in/your-name", "https://example.test/~jane"])
        XCTAssertEqual(CommonGroundLinks.signInLinks("https://www.linkedin.com/in/your-name/; https://example.test", unread: []), ["https://www.linkedin.com/in/your-name/"])
        let unread = [CommonGroundUnreadLink(url: "https://www.linkedin.com/in/your-name", reason: "sign_in")]
        XCTAssertEqual(CommonGroundLinks.signInLinks("https://www.linkedin.com/in/your-name/", unread: unread), [])
        XCTAssertEqual(CommonGroundLinks.current(unread, in: "https://www.linkedin.com/in/your-name/"), unread)
        XCTAssertEqual(CommonGroundLinks.current(unread, in: "https://example.test"), [])
    }

    func testTheSameLinkCitedTwiceIsOneReference() throws {
        let json = #"""
        {"latest":[],"earlier":[],"timeline":[],
         "topics":{"Agents":{"refs":["e1","e2","e3"]}},
         "evidence":{
           "e1":{"source":"Link","title":"Scholar","date":null,"url":"https://scholar.google.com/citations?user=abc","snippet":"x"},
           "e2":{"source":"Link","title":"Scholar","date":null,"url":"https://scholar.google.com/citations?user=abc/","snippet":"x"},
           "e3":{"source":"Notes","title":"Your notes","date":null,"url":null,"snippet":"Agents"}}}
        """#
        let profile = try decode(CommonGroundProfile.self, json)
        XCTAssertEqual(profile.evidence(for: "Agents").map(\.id), ["e1", "e3"])
    }

    func testCanBuildWithSavedFocusOrSelectedSources() {
        var choices = CommonGroundBuildChoices(memoryOn: true, memoryCount: 0)
        XCTAssertFalse(choices.canBuild, "memory on with no memories sends nothing")
        choices.memoryCount = nil
        XCTAssertFalse(choices.canBuild)
        choices.memoryCount = 12
        XCTAssertTrue(choices.canBuild)

        choices = CommonGroundBuildChoices(device: [CommonGroundDeviceItems(source: "iPhone Calendar", items: [])])
        XCTAssertFalse(choices.canBuild, "a device source without items sends nothing")
        choices.device = [CommonGroundDeviceItems(source: "iPhone Calendar", items: [.init(title: "Memory sync", date: "2026-10-01")])]
        XCTAssertTrue(choices.canBuild)

        XCTAssertFalse(CommonGroundBuildChoices(links: "  ", notes: "\n").canBuild)
        XCTAssertTrue(CommonGroundBuildChoices(notes: "Agent memory").canBuild)
        XCTAssertTrue(CommonGroundBuildChoices(links: "https://example.com").canBuild)
        XCTAssertTrue(CommonGroundBuildChoices(connectedCount: 1).canBuild)
        XCTAssertFalse(CommonGroundBuildChoices().canBuild)
        XCTAssertFalse(CommonGroundBuildChoices(profileFocus: "  \n ").canBuild)
        XCTAssertTrue(CommonGroundBuildChoices(profileFocus: "Field interviews").canBuild)
    }

    func testBuildRequestSendsConnectorsOnlyWhenConnected() throws {
        let none = CommonGroundBuildChoices(memoryOn: true, memoryCount: 0, connectedCount: 0, notes: " Agents ").request
        XCTAssertFalse(none.connectors)
        XCTAssertFalse(none.memory)
        XCTAssertEqual(none.notes, "Agents")

        let connected = CommonGroundBuildChoices(memoryOn: false, memoryCount: 3, connectedCount: 2).request
        XCTAssertTrue(connected.connectors)
        XCTAssertFalse(connected.memory)
        let body = try XCTUnwrap(JSONSerialization.jsonObject(with: JSONEncoder().encode(connected)) as? [String: Any])
        XCTAssertEqual(body["connectors"] as? Bool, true)
        XCTAssertEqual(body["memory"] as? Bool, false)
    }

    func testBuildCopy() {
        XCTAssertEqual(CommonGroundBuildCopy.memoryLine(12), "12 memories")
        XCTAssertEqual(CommonGroundBuildCopy.memoryLine(1), "1 memory")
        XCTAssertEqual(CommonGroundBuildCopy.memoryLine(0), "No memories yet")
        XCTAssertEqual(CommonGroundBuildCopy.connectorLine(.gmail, status: nil), "Paper, review and conference threads")
        XCTAssertEqual(CommonGroundBuildCopy.connectorLine(.github, status: .connected), "Connected")
        XCTAssertEqual(CommonGroundBuildCopy.connectorLine(.slack, status: .needsReauth), "Sign in again")
        XCTAssertEqual(CommonGroundModel.messages["common_ground_no_card"], "Build your profile first.")
        XCTAssertEqual(CommonGroundModel.messages["no_topics"], "Nothing here fits this profile. Add a note or choose other sources.")
        XCTAssertEqual(CommonGroundProfileKind.work.notesHint, "What are you working on?")
        XCTAssertEqual(CommonGroundProfileKind.health.notesHint, "How do you stay active?")
        XCTAssertEqual(CommonGroundProfileKind.daily.notesHint, "What do you enjoy doing?")
        XCTAssertEqual(CommonGroundProfileKind.custom.notesHint, "What should this profile show?")
    }
}

/// Serves queued responses per "METHOD /path"; the last one repeats.
/// Shared with CommonGroundProfileTests.
final class CommonGroundURLProtocol: URLProtocol {
    struct Recorded {
        let request: URLRequest
        let body: Data?
    }

    private static let lock = NSLock()
    private static var _responses: [String: [(status: Int, body: String)]] = [:]
    private static var _requests: [Recorded] = []
    private static var _heldPaths: Set<String> = []
    private static var _pending: [String: [() -> Void]] = [:]

    private var stopped = false

    static var requests: [Recorded] {
        lock.withLock { _requests }
    }

    static func hold(_ path: String) {
        lock.withLock { _ = _heldPaths.insert(path) }
    }

    static func hasHeldResponse(_ path: String) -> Bool {
        lock.withLock { !(_pending[path] ?? []).isEmpty }
    }

    static func release(_ path: String) {
        let callbacks = lock.withLock {
            _heldPaths.remove(path)
            return _pending.removeValue(forKey: path) ?? []
        }
        callbacks.forEach { $0() }
    }

    static var paths: [String] {
        requests.map { "\($0.request.httpMethod ?? "GET") \($0.request.url?.path ?? "")" }
    }

    static func reset() {
        lock.withLock {
            _responses = [:]
            _requests = []
            _heldPaths = []
            _pending = [:]
        }
    }

    static func stub(_ method: String, _ path: String, _ queue: [(Int, String)]) {
        lock.withLock {
            _responses["\(method) \(path)"] = queue.map { (status: $0.0, body: $0.1) }
        }
    }

    override class func canInit(with request: URLRequest) -> Bool { true }

    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }

    private func isCancelledOrStoppedLocked() -> Bool {
        stopped || task?.state == .canceling || task?.state == .completed
    }

    override func startLoading() {
        if Self.lock.withLock({ isCancelledOrStoppedLocked() }) { return }
        let body = request.httpBody ?? Self.read(request.httpBodyStream)
        let key = "\(request.httpMethod ?? "GET") \(request.url?.path ?? "")"
        let path = request.url?.path ?? ""
        let deliver: (() -> Void)? = Self.lock.withLock {
            guard !isCancelledOrStoppedLocked() else { return nil }
            Self._requests.append(Recorded(request: request, body: body))
            var queue = Self._responses[key] ?? []
            let stubbed = queue.first ?? (404, #"{"errorCode":"not_found","message":"Not found."}"#)
            if queue.count > 1 { queue.removeFirst() }
            Self._responses[key] = queue
            let response = HTTPURLResponse(
                url: request.url!,
                statusCode: stubbed.status,
                httpVersion: "HTTP/1.1",
                headerFields: ["Content-Type": "application/json"]
            )!
            let send = { [weak self] in
                guard let self else { return }
                if Self.lock.withLock({ self.isCancelledOrStoppedLocked() }) { return }
                self.client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
                self.client?.urlProtocol(self, didLoad: Data(stubbed.body.utf8))
                self.client?.urlProtocolDidFinishLoading(self)
            }
            if Self._heldPaths.contains(path) {
                Self._pending[path, default: []].append(send)
                return nil
            }
            return send
        }
        deliver?()
    }

    override func stopLoading() {
        Self.lock.withLock { stopped = true }
    }

    private static func read(_ stream: InputStream?) -> Data? {
        guard let stream else { return nil }
        stream.open()
        defer { stream.close() }
        var data = Data()
        var buffer = [UInt8](repeating: 0, count: 4096)
        while stream.hasBytesAvailable {
            let count = stream.read(&buffer, maxLength: buffer.count)
            guard count > 0 else { break }
            data.append(buffer, count: count)
        }
        return data
    }
}
