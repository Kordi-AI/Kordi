import SwiftUI

struct DisclosureRequest: Decodable, Equatable {
    let id, stage, audience, expiresAt: String
    let purpose, requester, client: String?
    let sourceIds, categories: [String]
    let organizer: Bool
    let result: String?
    let history: [PrivateSchedule.Event]
    let dataSource: String?
    let handoff: Bool?
    let draft: String?
    let canStop: Bool?
}

enum ContextCard: Decodable, Equatable {
    case scheduling(PrivateSchedule)
    case disclosure(DisclosureRequest)

    private enum Keys: String, CodingKey { case kind }
    init(from decoder: Decoder) throws {
        let keys = try decoder.container(keyedBy: Keys.self)
        switch try keys.decodeIfPresent(String.self, forKey: .kind) {
        case "disclosure": self = .disclosure(try DisclosureRequest(from: decoder))
        default: self = .scheduling(try PrivateSchedule(from: decoder))
        }
    }
    var id: String {
        switch self { case .disclosure(let r): return r.id; case .scheduling(let r): return r.id }
    }
    var sourceIds: [String] {
        switch self { case .disclosure(let r): return r.sourceIds; case .scheduling(let r): return r.sourceIds }
    }
}

struct ContextCardView: View {
    let card: ContextCard
    let refresh: () async -> Void
    var body: some View {
        switch card {
        case .scheduling(let request): PrivateSchedulingCard(card: request, refresh: refresh)
        case .disclosure(let request): PrivateDisclosureCard(request: request, refresh: refresh)
        }
    }
}

private struct DisclosureDecision: Encodable { let action: String; let text: String? }
private struct DisclosureResult: Decodable { let entries: [String]? }

private struct PrivateDisclosureCard: View {
    @EnvironmentObject var model: AppModel
    let request: DisclosureRequest
    let refresh: () async -> Void
    @State private var draft = ""
    @State private var entries: [String]?
    @State private var busy = false
    @State private var error: String?

    func action(_ label: String, _ name: String) -> some View {
        Button(label) {
            Task {
                guard !busy, let token = model.sessionToken else { return }
                busy = true
                error = nil
                defer { busy = false }
                do {
                    let answer: DisclosureResult = try await model.api.send(
                        path: "/v1/cloud/context-sharing/\(request.id)", method: "POST", token: token,
                        body: DisclosureDecision(action: name, text: ["disclose","approveHandoff"].contains(name) ? draft : nil),
                        fallback: "Could not update this request.")
                    guard model.sessionToken == token else { return }
                    entries = answer.entries
                } catch { self.error = error.localizedDescription }
                await refresh()
            }
        }.buttonStyle(.bordered)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 9) {
            Label("Only visible to you", systemImage: "lock").font(.caption)
            Text(request.organizer ? "Personal context request" : "Information shared with you").font(.headline)
            if let purpose = request.purpose { Text(purpose) }
            if let who = request.requester { Text("\(request.client ?? "Your Kordi") · Requested by \(who) · For \(request.audience)") }
            if request.organizer, request.handoff != true {
                Text("Your Kordi may review \(request.dataSource == "profile" ? "profile fields" : "saved memories") for \(request.categories.map { $0.replacingOccurrences(of: "_", with: " ") }.joined(separator: ", ")).")
                Text("Permission ends \(request.expiresAt)").font(.caption)
            }
            if request.organizer, request.stage == "request" {
                action("Allow one private review", "allow")
                action("Write a response myself", "manual")
            }
            if request.organizer, request.stage == "review" {
                if let entries {
                    if entries.isEmpty { Text("No matching saved information. You can write a response below.") }
                    ForEach(entries.indices, id: \.self) { i in Button(entries[i]) { draft = entries[i] } }
                }
                Text("Exact text to share with \(request.audience)")
                TextField("Response", text: $draft, axis: .vertical).textFieldStyle(.roundedBorder)
                if request.handoff != true { action("Review saved context", "allow") }
                action("Share approved text", request.handoff == true ? "approveHandoff" : "disclose").disabled(draft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty || draft.count > 2000)
            }
            if let result = request.result { Text(result) }
            if ["stopped","expired","sent"].contains(request.stage) { Text(request.stage.capitalized).font(.caption) }
            if request.organizer, ["request","review"].contains(request.stage) { action("Decline", request.handoff == true ? "declineHandoff" : "stop") }
            if request.canStop == true { action("Stop access", "stop") }
            if let error { Text(error).foregroundStyle(.red) }
            if !request.history.isEmpty {
                DisclosureGroup("Access history") {
                    ForEach(request.history.indices, id: \.self) { i in Text("\(request.history[i].at) · \(request.history[i].description)") }
                }
            }
        }.font(.subheadline).padding(12).frame(maxWidth: 440, alignment: .leading)
        .background(Color(uiColor: .secondarySystemBackground), in: RoundedRectangle(cornerRadius: 14))
        .padding(.horizontal).disabled(busy)
        .onAppear { if let proposal = request.draft { draft = proposal } }
    }
}
