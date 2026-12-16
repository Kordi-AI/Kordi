import Foundation

extension AppModel {
    /// Reads every saved account's models and remaining usage that are missing
    /// or older than 15 minutes; a failed read is not repeated for 30 seconds.
    /// The picker renders what it has at once and calls this when it opens.
    @MainActor
    func refreshHostedAccountModels(now: Date = Date()) async {
        guard let token = sessionToken, !isPreviewMode else { return }
        let due = providerAuthProfiles.filter { profile in
            guard let readAt = hostedAccountModelsReadAt[profile.snapshotId] else { return true }
            let age = now.timeIntervalSince(readAt)
            return hostedAccountModels[profile.snapshotId] == nil ? age >= 30 : age >= 15 * 60
        }
        guard !due.isEmpty else { return }
        for profile in due { hostedAccountModelsReadAt[profile.snapshotId] = now }
        let api = self.api
        let results = await withTaskGroup(of: (String, HostedAccountModels?).self) { group in
            for profile in due {
                group.addTask { (profile.snapshotId, try? await api.accountModels(token: token, snapshotID: profile.snapshotId)) }
            }
            var results: [(String, HostedAccountModels?)] = []
            for await result in group { results.append(result) }
            return results
        }
        guard sessionToken == token else { return }
        let active = Set(providerAuthProfiles.map(\.snapshotId))
        for (snapshotID, models) in results where active.contains(snapshotID) {
            guard let models else { continue }
            hostedAccountModels[snapshotID] = models
        }
    }

    /// The server's rows for a saved account, once read.
    func hostedAccountModels(provider: String, authChoice: String) -> HostedAccountModels? {
        authenticationSnapshots(for: provider)
            .first { $0.authChoice == authChoice }
            .flatMap { hostedAccountModels[$0.snapshotId] }
    }
}
