import Foundation

/// One hosted account's models and remaining usage, as the server reads them
/// with the account's own credential and merges them with the model catalog.
/// When the server cannot read the provider it still answers with the
/// catalog's curated set, so the reading state only says how current it is.
struct HostedAccountModels: Decodable, Hashable {
    struct Row: Decodable, Hashable {
        let id: String
        let name: String?
        let efforts: [String]
        let defaultEffort: String?
        /// Offered although Kordi has not curated it yet.
        let isNew: Bool

        private enum CodingKeys: String, CodingKey { case id, name, efforts, defaultEffort, isNew = "new" }

        init(from decoder: Decoder) throws {
            let values = try decoder.container(keyedBy: CodingKeys.self)
            id = try values.decode(String.self, forKey: .id)
            name = try values.decodeIfPresent(String.self, forKey: .name)
            efforts = (try? values.decodeIfPresent([String].self, forKey: .efforts)) ?? []
            defaultEffort = try values.decodeIfPresent(String.self, forKey: .defaultEffort)
            isNew = (try? values.decodeIfPresent(Bool.self, forKey: .isNew)) ?? false
        }
    }

    struct UsageWindow: Decodable, Hashable {
        let label: String
        let usedPercent: Double
        /// Epoch milliseconds.
        let resetsAt: Double?
    }

    struct Usage: Decodable, Hashable {
        /// `windows`, `usage_based` (an API key) or `none`.
        let kind: String
        let windows: [UsageWindow]
        let fetchedAt: String?

        private enum CodingKeys: String, CodingKey { case kind, windows, fetchedAt }

        init(kind: String, windows: [UsageWindow] = [], fetchedAt: String? = nil) {
            self.kind = kind
            self.windows = windows
            self.fetchedAt = fetchedAt
        }

        init(from decoder: Decoder) throws {
            let values = try decoder.container(keyedBy: CodingKeys.self)
            let windows = ((try? values.decodeIfPresent([UsageWindow].self, forKey: .windows)) ?? nil) ?? []
            let plausible = windows.allSatisfy { (0...100).contains($0.usedPercent) && !$0.label.isEmpty }
            let kind = (try? values.decodeIfPresent(String.self, forKey: .kind)) ?? nil
            self.kind = kind == "windows" && (windows.isEmpty || !plausible) ? "none" : kind ?? "none"
            self.windows = plausible ? windows : []
            fetchedAt = (try? values.decodeIfPresent(String.self, forKey: .fetchedAt)) ?? nil
        }

        /// How much is left, in one line: "5-hour 72% left · Weekly 41% left",
        /// "Weekly limit reached · resets Mon 9:00 AM", or "Usage-based" for an
        /// API key. Only what the provider reported is shown: a window whose
        /// reset has passed is dropped, and a reading older than an hour says
        /// when it was taken. Nil when there is nothing to show.
        func summary(now: Date = Date(), calendar: Calendar = .current, locale: Locale = .current) -> String? {
            if kind == "usage_based" { return "Usage-based" }
            guard kind == "windows" else { return nil }
            let current = windows.filter { window in
                window.resetsAt.map { Date(timeIntervalSince1970: $0 / 1000) > now } ?? true
            }
            guard !current.isEmpty else { return nil }
            var text: String
            if let reached = current.first(where: { $0.usedPercent >= 100 }) {
                text = "\(reached.label) limit reached"
                if let resetsAt = reached.resetsAt {
                    text += " · resets \(Self.time(Date(timeIntervalSince1970: resetsAt / 1000), now: now, calendar: calendar, locale: locale))"
                }
            } else {
                text = current.map { "\($0.label) \(max(0, Int((100 - $0.usedPercent).rounded())))% left" }
                    .joined(separator: " · ")
            }
            if let fetchedAt = fetchedAt.flatMap(Self.parseDate), now.timeIntervalSince(fetchedAt) > 3600 {
                text += " · as of \(Self.time(fetchedAt, now: now, calendar: calendar, locale: locale))"
            }
            return text
        }

        /// "4:20 PM" today, "Mon 9:00 AM" within a week, else "Dec 21".
        static func time(_ date: Date, now: Date, calendar: Calendar, locale: Locale) -> String {
            let formatter = DateFormatter()
            formatter.locale = locale
            formatter.calendar = calendar
            formatter.timeZone = calendar.timeZone
            if calendar.isDate(date, inSameDayAs: now) {
                formatter.setLocalizedDateFormatFromTemplate("jmm")
            } else if abs(date.timeIntervalSince(now)) < 7 * 24 * 3600 {
                formatter.setLocalizedDateFormatFromTemplate("EEEjmm")
            } else {
                formatter.setLocalizedDateFormatFromTemplate("MMMd")
            }
            return formatter.string(from: date)
        }

        private static func parseDate(_ value: String) -> Date? {
            let formatter = ISO8601DateFormatter()
            formatter.formatOptions = [.withInternetDateTime, .withFractionalSeconds]
            if let date = formatter.date(from: value) { return date }
            formatter.formatOptions = [.withInternetDateTime]
            return formatter.date(from: value)
        }
    }

    let catalogVersion: String
    let defaultModel: String?
    let models: [Row]
    /// Curated models the account's listing omitted.
    let unavailable: [String]
    let usage: Usage

    /// Retain an explicit choice only if the new account lists it. A new
    /// model without a curated default requires an explicit selection.
    func selection(for provider: String, current: String) -> String? {
        if models.contains(where: { "\(provider)/\($0.id)" == current }) { return current }
        guard let defaultModel, models.contains(where: { $0.id == defaultModel && !$0.isNew }) else { return nil }
        return "\(provider)/\(defaultModel)"
    }

    private enum CodingKeys: String, CodingKey { case catalogVersion, defaultModel, models, unavailable, usage }

    init(from decoder: Decoder) throws {
        let values = try decoder.container(keyedBy: CodingKeys.self)
        catalogVersion = try values.decode(String.self, forKey: .catalogVersion)
        defaultModel = try values.decodeIfPresent(String.self, forKey: .defaultModel)
        models = try values.decode([Row].self, forKey: .models)
        unavailable = (try? values.decodeIfPresent([String].self, forKey: .unavailable)) ?? []
        usage = (try? values.decodeIfPresent(Usage.self, forKey: .usage)) ?? Usage(kind: "none")
    }
}

extension CloudAPIClient {
    /// The served model catalog. With a saved copy, an unchanged catalog
    /// answers 304 and the saved copy is returned.
    func modelCatalogData(token: String, saved: Data?) async throws -> Data {
        var request = try makeRequest(path: "/v1/cloud/agent-provider-auth/catalog", method: "GET", token: token, query: [], body: nil)
        if let version = saved.flatMap(ModelCatalogCache.version(of:)) {
            request.setValue("\"\(version)\"", forHTTPHeaderField: "If-None-Match")
        }
        do {
            return try await validatedData(for: request, fallback: "Could not load providers.")
        } catch let error as CloudAPIError where error.statusCode == 304 {
            guard let saved else { throw error }
            return saved
        }
    }

    func accountModels(token: String, snapshotID: String) async throws -> HostedAccountModels {
        let component = snapshotID.addingPercentEncoding(withAllowedCharacters: .alphanumerics.union(CharacterSet(charactersIn: "-_."))) ?? snapshotID
        return try await send(
            path: "/v1/cloud/agent-provider-auth/accounts/\(component)/models",
            method: "GET",
            token: token,
            fallback: "Could not load this account's models."
        )
    }
}
