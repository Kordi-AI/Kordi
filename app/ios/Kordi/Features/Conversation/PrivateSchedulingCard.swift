import SwiftUI

struct PrivateSchedule: Decodable, Identifiable, Equatable {
    struct Event: Decodable, Equatable { let description: String; let at: String }
    let id: String
    let sourceIds: [String]
    let organizer: Bool
    let recipientName, ownerName, groupTitle: String
    let duration: Int
    let stage, expiresAt: String
    let candidates: [String]
    let chosen: String?
    let history: [Event]
}

private struct SchedulingDecision: Encodable {
    var action: String
    var zone: String?
    var time: String?
    var times: [String]?
}
private struct SchedulingResult: Decodable { let preferences: [String]? }

@MainActor
final class ConversationScheduling: ObservableObject {
    @Published private var bySource: [String: [ContextCard]] = [:]
    private var scope: String?
    private var readRevision = 0
    func cards(_ message: ChatMessage, scope: String) -> [ContextCard] {
        guard self.scope == scope else { return [] }
        return bySource[message.id] ?? message.clientMessageId.flatMap { bySource[$0] } ?? []
    }
    func refresh(_ model: AppModel, session: String, scope: String) async {
        guard let token = model.sessionToken, self.scope == scope else { return }
        readRevision += 1
        let revision = readRevision
        do {
            let cards: [ContextCard] = try await model.api.send(
                path: model.memoryCapabilities?.contextSharingVersion == 1 ? "/v1/cloud/context-sharing" : "/v1/cloud/private-scheduling", method: "GET", token: token,
                query: [URLQueryItem(name: "sessionId", value: session)], fallback: "Could not load private requests.")
            guard !Task.isCancelled, revision == readRevision, self.scope == scope, model.sessionToken == token else { return }
            var next: [String: [ContextCard]] = [:]
            for card in cards { for id in Set(card.sourceIds) { next[id, default: []].append(card) } }
            if next != bySource { bySource = next }
        } catch {
            if !Task.isCancelled, revision == readRevision, self.scope == scope { bySource = [:] }
        }
    }
    func follow(_ model: AppModel, session: String, scope: String, enabled: Bool) async {
        self.scope = scope
        bySource = [:]
        guard enabled, !model.isPreviewMode else { return }
        while !Task.isCancelled {
            await refresh(model, session: session, scope: scope)
            do { try await Task.sleep(for: .seconds(5)) } catch { return }
        }
    }
}

struct PrivateSchedulingCard: View {
    @EnvironmentObject private var model: AppModel
    let card: PrivateSchedule
    let refresh: () async -> Void
    @State private var expanded = false
    @State private var preferences: [String]?
    @State private var manual = false
    @State private var first = Date().addingTimeInterval(86400)
    @State private var second = Date().addingTimeInterval(172800)
    @State private var selected: String?
    @State private var busy = false
    @State private var error: String?
    private func display(_ value: String) -> String {
        let format = Date.ISO8601FormatStyle(includingFractionalSeconds: true)
        let date = (try? format.parse(value)) ?? (try? Date.ISO8601FormatStyle().parse(value))
        return date?.formatted(date: .abbreviated, time: .shortened) ?? value
    }
    private var title: String {
        switch card.stage {
        case "request": return "Use your scheduling preferences?"
        case "review": return "Share these two times?"
        case "waiting": return card.organizer ? "Waiting for \(card.recipientName)" : "Which time works for you?"
        case "ready": return card.organizer ? "Share the agreed time?" : "Time approved"
        case "sent": return "Agreed time sent"
        case "expired": return "Permission expired"
        case "declined": return "Request declined"
        default: return "Request stopped"
        }
    }
    private func act(_ action: String) async {
        guard !busy, let token = model.sessionToken else { return }
        busy = true; error = nil
        defer { busy = false }
        do {
            let input = SchedulingDecision(action: action, zone: action == "allow" ? TimeZone.current.identifier : nil,
                time: action == "choose" ? selected : nil, times: action == "manual" ? [first.ISO8601Format(), second.ISO8601Format()] : nil)
            let result: SchedulingResult = try await model.api.send(path: "/v1/cloud/private-scheduling/\(card.id)",
                method: "POST", token: token, body: input, fallback: "Could not update this request.")
            guard model.sessionToken == token else { return }
            if action == "inspect" { preferences = result.preferences ?? [] } else { manual = false }
        } catch { self.error = error.localizedDescription }
        await refresh()
    }
    private func action(_ label: String, _ name: String) -> some View {
        Button(label) { Task { await act(name) } }.buttonStyle(.bordered)
    }
    var body: some View {
        VStack(alignment: .leading, spacing: 9) {
            Label("Only visible to you · Your Kordi", systemImage: "lock").font(.caption).foregroundStyle(.secondary)
            Text(title).font(.headline)
            if card.organizer, card.stage == "request" {
                Text("Your Kordi can use your saved preferences to suggest two times for a \(card.duration)-minute meeting with \(card.recipientName).")
            } else {
                Text("\(card.duration)-minute meeting · \(card.organizer ? card.recipientName : card.ownerName)")
            }
            if card.organizer, card.stage == "request" {
                DisclosureGroup("Private to your Kordi · Scheduling preferences", isExpanded: $expanded) {
                    if let preferences {
                        Text(preferences.isEmpty ? "No eligible saved preferences. Enter times yourself." : preferences.joined(separator: "\n"))
                    } else { ProgressView() }
                }.onChange(of: expanded) { _, open in if open, preferences == nil { Task { await act("inspect") } } }
                Text("\(card.recipientName) receives two times. \(card.groupTitle) receives only the time you both approve.")
                Text("Permission ends \(display(card.expiresAt)).").font(.caption)
            }
            if card.organizer, ["request", "review"].contains(card.stage) {
                if manual {
                    DatePicker("First time", selection: $first, in: Date()...)
                    DatePicker("Second time", selection: $second, in: Date()...)
                    action("Review times", "manual").disabled(first == second)
                } else if card.stage == "request" {
                    action("Allow once", "allow")
                } else {
                    ForEach(card.candidates, id: \.self) { Text(display($0)) }
                    action("Share with \(card.recipientName)", "share")
                }
                Button(manual ? "Back" : "Enter times myself") { manual.toggle() }
            }
            if !card.organizer, card.stage == "waiting" {
                ForEach(card.candidates, id: \.self) { time in
                    Button { selected = time } label: {
                        Label(display(time), systemImage: selected == time ? "checkmark.circle.fill" : "circle")
                    }
                }
                action("Approve for \(card.groupTitle)", "choose").disabled(selected == nil)
                action("Decline", "decline")
            }
            if let chosen = card.chosen, ["ready","sent"].contains(card.stage) { Text(display(chosen)) }
            if card.organizer, card.stage == "ready" { action("Send to \(card.groupTitle)", "publish") }
            if card.organizer, ["request","review","waiting","ready"].contains(card.stage) {
                action(card.stage == "request" ? "Decline" : "Stop request", "stop")
            }
            if let error { Text(error).font(.caption).foregroundStyle(.red) }
            if card.organizer, !card.history.isEmpty {
                DisclosureGroup("Access history") {
                    ForEach(card.history.indices, id: \.self) { i in Text("\(display(card.history[i].at)) · \(card.history[i].description)") }
                }
            }
        }.font(.subheadline).padding(12).frame(maxWidth: 440, alignment: .leading)
        .background(Color(uiColor: .secondarySystemBackground), in: RoundedRectangle(cornerRadius: 14))
        .padding(.horizontal).disabled(busy)
    }
}
