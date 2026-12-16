import Foundation

func normalizedGroupSpaceId(_ value: String?) -> String? {
    guard var result = value?.nonEmpty else { return nil }
    while result.hasPrefix("group:") {
        result.removeFirst("group:".count)
    }
    return result.nonEmpty
}

struct GroupSpaceSummary: Identifiable, Hashable {
    let id: String
    let displayName: String
    let lastMessage: String
    let lastActivityAt: Date
    let unreadCount: Int
    let unreadMentionCount: Int
    let participants: [CloudGroupParticipant]
    let sessions: [ConversationSummary]
    /// Includes every canonical session used for group membership fanout.
    let membershipSessions: [ConversationSummary]
    /// The latest session's last attachment, so a lone document shows its title.
    var lastAttachment: ChatAttachment? = nil

    var soleChannel: ConversationSummary? {
        guard sessions.count == 1, sessions[0].forkedFromSessionId == nil else { return nil }
        return sessions[0]
    }

    var avatarSource: String? { membershipSessions.first?.avatarSource }
    var isGroundingGroup: Bool { membershipSessions.contains(where: \.isGroundingGroup) }

    var preferenceId: String {
        normalizedGroupSpaceId(id) ?? id
    }

    var fullyJoinedParticipantAccountIds: Set<String> {
        guard let first = membershipSessions.first else { return [] }
        return membershipSessions.dropFirst().reduce(
            into: Set(first.groupParticipants.map(\.accountId).filter { !$0.isEmpty })
        ) { accountIds, session in
            accountIds.formIntersection(
                session.groupParticipants.map(\.accountId).filter { !$0.isEmpty }
            )
        }
    }

    func canManage(accountId: String?) -> Bool {
        sessions.contains { $0.canManageGroup(accountId: accountId) }
    }

    /// The first channel, whose session id is the group space id: the group itself.
    var authoritySession: ConversationSummary? {
        membershipSessions.first { normalizedGroupSpaceId($0.sessionId) == preferenceId }
    }

    /// Closed when its first channel is closed, or, without one, when every channel is.
    func isClosed(closedSessionIds: Set<String>) -> Bool {
        if let authoritySession { return closedSessionIds.contains(authoritySession.sessionId) }
        return !membershipSessions.isEmpty
            && membershipSessions.allSatisfy { closedSessionIds.contains($0.sessionId) }
    }

    var accessibilitySummary: String {
        let sessionLabel = sessions.count == 1 ? "1 session" : "\(sessions.count) sessions"
        let unread = unreadCount > 0 ? ", \(unreadCount) unread" : ""
        let mentions = unreadMentionCount > 0
            ? ", \(unreadMentionCount) unread mention\(unreadMentionCount == 1 ? "" : "s")"
            : ""
        return "\(displayName), \(sessionLabel)\(unread)\(mentions). \(BlobEmojiComposerText.plainText(lastMessage))"
    }
}

/// Delete chat on a closed group or channel (docs/development/group-closed-state.md).
enum ClosedChatDeleteTarget: Identifiable, Hashable {
    case group(GroupSpaceSummary)
    case channel(ConversationSummary)

    var id: String {
        switch self {
        case .group(let space): return "group:\(space.id)"
        case .channel(let conversation): return conversation.sessionId
        }
    }

    var displayName: String {
        switch self {
        case .group(let space): return space.displayName
        case .channel(let conversation): return conversation.displayName
        }
    }
}

enum ChatListOrdering {
    static func precedes(
        id leftID: String,
        displayName leftDisplayName: String,
        lastActivityAt leftLastActivityAt: Date,
        before rightID: String,
        displayName rightDisplayName: String,
        lastActivityAt rightLastActivityAt: Date
    ) -> Bool {
        if leftLastActivityAt != rightLastActivityAt {
            return leftLastActivityAt > rightLastActivityAt
        }
        let nameOrder = leftDisplayName.localizedCaseInsensitiveCompare(rightDisplayName)
        if nameOrder != .orderedSame { return nameOrder == .orderedAscending }
        return leftID < rightID
    }
}

extension ConversationSummary {
    var channelLabel: String {
        let title = displayName.nonEmpty ?? "Untitled session"
        return title.hasPrefix("#") ? title : "# \(title)"
    }
}

struct GroupChatTitle {
    let group: String
    let channel: String?

    var text: String {
        channel.map { "\(group) / \($0)" } ?? group
    }
}

enum GroupSpaceCatalog {
    static func chatTitle(
        for conversation: ConversationSummary,
        in conversations: [ConversationSummary],
        ownAccountId: String
    ) -> GroupChatTitle? {
        guard conversation.kind == .group, conversation.subsessionId == nil else { return nil }
        let key = spaceKey(for: conversation)
        let members = conversations.filter { $0.kind == .group && spaceKey(for: $0) == key }
        guard let space = build(conversations: members, ownAccountId: ownAccountId).first else { return nil }
        return GroupChatTitle(group: space.displayName, channel: space.soleChannel == nil ? conversation.channelLabel : nil)
    }

    static func build(
        conversations: [ConversationSummary],
        ownAccountId: String,
        pinnedSessionIds: Set<String> = []
    ) -> [GroupSpaceSummary] {
        let candidates = conversations.filter { $0.kind == .group }
        let groups = Dictionary(grouping: candidates) { conversation in
            spaceKey(for: conversation)
        }

        return groups.map { key, conversations in
            let membershipSessions = conversations.sorted(by: conversationPrecedes)
            let sessions = membershipSessions.sorted {
                let leftPinned = pinnedSessionIds.contains($0.sessionId)
                let rightPinned = pinnedSessionIds.contains($1.sessionId)
                if leftPinned != rightPinned { return leftPinned }
                return conversationPrecedes($0, $1)
            }
            let latest = membershipSessions[0]
            let participants = mergedParticipants(from: membershipSessions)
            let titleSources = membershipSessions
                .sorted {
                    let leftPriority = groupTitlePriority($0)
                    let rightPriority = groupTitlePriority($1)
                    return leftPriority != rightPriority
                        ? leftPriority > rightPriority
                        : $0.id < $1.id
                }
            let groupTitle = titleSources.compactMap { $0.ownerDisplayName?.nonEmpty }.first
            let creator = titleSources.compactMap { $0.groupCreatorAccountId?.nonEmpty }.first
            let participantTitle = participantTitle(participants, creatorAccountId: creator)
            return GroupSpaceSummary(
                id: key,
                displayName: groupTitle ?? participantTitle.nonEmpty ?? "Group",
                lastMessage: latest.lastMessage,
                lastActivityAt: latest.lastActivityAt,
                unreadCount: sessions.reduce(0) { $0 + $1.unreadCount },
                unreadMentionCount: sessions.reduce(0) { $0 + $1.unreadMentionCount },
                participants: participants,
                sessions: sessions,
                membershipSessions: membershipSessions,
                lastAttachment: latest.lastAttachment
            )
        }
        .sorted {
            ChatListOrdering.precedes(
                id: $0.id,
                displayName: $0.displayName,
                lastActivityAt: $0.lastActivityAt,
                before: $1.id,
                displayName: $1.displayName,
                lastActivityAt: $1.lastActivityAt
            )
        }
    }

    /// Matches the desktop fallback: exclude the shared creator, never the
    /// current viewer, and use a stable account anchor for legacy groups.
    static func participantTitle(_ participants: [CloudGroupParticipant], creatorAccountId: String? = nil) -> String {
        let ordered = participants.sorted {
            $0.accountId.compare($1.accountId, options: [.caseInsensitive, .diacriticInsensitive, .numeric], locale: Locale(identifier: "en")) == .orderedAscending
        }
        // Once the creator's account is deleted the server names the stand-in
        // as creator, and the group's owner takes the creator's place.
        let creator = KordiDeletedAccount.isStandIn(creatorAccountId)
            ? ordered.first { $0.role?.lowercased() == "owner" }?.accountId
            : creatorAccountId?.nonEmpty
        let anchor = creator ?? ordered.first?.accountId
        let peers = ordered.filter { $0.accountId != anchor }
        let candidates = peers.isEmpty ? ordered : peers
        var seen = Set<String>()
        let names = candidates.compactMap { participant -> String? in
            guard let name = participant.displayName.nonEmpty,
                  seen.insert(participant.accountId).inserted else { return nil }
            return name
        }
        let title = names.prefix(2).joined(separator: ", ")
        return names.count > 2 ? "\(title) +\(names.count - 2) more" : title
    }

    private static func conversationPrecedes(
        _ left: ConversationSummary,
        _ right: ConversationSummary
    ) -> Bool {
        ChatListOrdering.precedes(
            id: left.id,
            displayName: left.displayName,
            lastActivityAt: left.lastActivityAt,
            before: right.id,
            displayName: right.displayName,
            lastActivityAt: right.lastActivityAt
        )
    }

    private static func spaceKey(for conversation: ConversationSummary) -> String {
        if let groupSpaceId = normalizedGroupSpaceId(conversation.groupSpaceId) {
            return "group:\(groupSpaceId)"
        }
        let participantKey = participantKey(for: conversation)
        if !participantKey.isEmpty { return "group:cloud:\(participantKey)" }
        return "group:\(conversation.sessionId)"
    }

    private static func participantKey(for conversation: ConversationSummary) -> String {
        conversation.groupParticipants
            .map(\.accountId)
            .filter { !$0.isEmpty }
            .sorted()
            .joined(separator: "+")
    }

    private static func mergedParticipants(from sessions: [ConversationSummary]) -> [CloudGroupParticipant] {
        var byAccountId: [String: CloudGroupParticipant] = [:]
        for participant in sessions.flatMap(\.groupParticipants) where !participant.accountId.isEmpty {
            guard let existing = byAccountId[participant.accountId] else {
                byAccountId[participant.accountId] = participant
                continue
            }
            byAccountId[participant.accountId] = CloudGroupParticipant(
                accountId: participant.accountId,
                displayName: existing.displayName.nonEmpty ?? participant.displayName,
                avatarUrl: existing.avatarUrl?.nonEmpty ?? participant.avatarUrl,
                agentId: existing.agentId?.nonEmpty ?? participant.agentId,
                agentDisplayName: existing.agentDisplayName?.nonEmpty ?? participant.agentDisplayName,
                agentAvatarUrl: existing.agentAvatarUrl?.nonEmpty ?? participant.agentAvatarUrl,
                role: existing.role?.nonEmpty ?? participant.role,
                joinedAt: existing.joinedAt?.nonEmpty ?? participant.joinedAt
            )
        }
        return byAccountId.values.sorted(by: CloudGroupParticipant.canonicalPrecedes)
    }

    private static func groupTitlePriority(_ conversation: ConversationSummary) -> Int {
        conversation.sessionId == conversation.groupSpaceId ? 2 : 1
    }
}
