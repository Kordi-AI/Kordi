import Foundation
import Testing
@testable import Kordi

@Suite("Hosted account models")
struct HostedAccountModelsTests {
    private func decode(_ json: String) throws -> HostedAccountModels {
        try JSONDecoder().decode(HostedAccountModels.self, from: Data(json.utf8))
    }

    @Test func rowsKeepTheServerOrderAndMarkNewModels() throws {
        let models = try decode(#"""
        {"catalogVersion":"v1","provider":"openai-codex","defaultModel":"gpt-6.2-sol",
         "models":[{"id":"gpt-6.2-sol","name":"GPT-6.2 Sol","efforts":["low","max"],"new":false},
                   {"id":"gpt-9.9-sol","efforts":["low"],"new":true}],
         "unavailable":["gpt-5.6-terra"],
         "listing":{"state":"fresh","fetchedAt":null},
         "usage":{"state":"fresh","fetchedAt":null,"kind":"usage_based"}}
        """#)
        #expect(models.models.map(\.id) == ["gpt-6.2-sol", "gpt-9.9-sol"])
        #expect(models.models.map(\.isNew) == [false, true])
        #expect(models.unavailable == ["gpt-5.6-terra"])
        #expect(models.usage.summary() == "Usage-based")
    }

    @Test func switchingAccountsDropsAnUnavailableChoiceAndNeverDefaultsToANewModel() throws {
        let models = try decode(#"""
        {"catalogVersion":"v","defaultModel":"gpt-6.3-astra","models":[
          {"id":"gpt-6.3-astra","new":false},{"id":"gpt-9.9-sol","new":true}]}
        """#)
        #expect(models.selection(for: "openai", current: "openai/gpt-6.2-sol") == "openai/gpt-6.3-astra")
        #expect(models.selection(for: "openai", current: "openai/gpt-9.9-sol") == "openai/gpt-9.9-sol")
        let onlyNew = try decode(#"{"catalogVersion":"v","models":[{"id":"gpt-9.9-sol","new":true}]}"#)
        #expect(onlyNew.selection(for: "openai", current: "openai/gpt-6.2-sol") == nil)
    }

    @Test func usageShowsOnlyWhatTheProviderReported() {
        let calendar = Calendar(identifier: .gregorian)
        let locale = Locale(identifier: "en_US_POSIX")
        let now = Date(timeIntervalSince1970: 1_800_000_000)
        let later = (now.timeIntervalSince1970 + 3600) * 1000
        let windows = HostedAccountModels.Usage(kind: "windows", windows: [
            .init(label: "5-hour", usedPercent: 28, resetsAt: later),
            .init(label: "Weekly", usedPercent: 59.4, resetsAt: nil),
        ])
        #expect(windows.summary(now: now, calendar: calendar, locale: locale) == "5-hour 72% left · Weekly 41% left")

        let reached = HostedAccountModels.Usage(kind: "windows", windows: [.init(label: "Weekly", usedPercent: 100, resetsAt: later)])
        #expect(reached.summary(now: now, calendar: calendar, locale: locale)?.hasPrefix("Weekly limit reached · resets ") == true)

        // A window whose reset has passed no longer holds, so nothing is shown for it.
        let past = HostedAccountModels.Usage(kind: "windows", windows: [.init(label: "5-hour", usedPercent: 90, resetsAt: 1000)])
        #expect(past.summary(now: now, calendar: calendar, locale: locale) == nil)
        #expect(HostedAccountModels.Usage(kind: "none").summary(now: now) == nil)
    }

    @Test func implausibleUsageIsNotShown() throws {
        let models = try decode(#"""
        {"catalogVersion":"v1","defaultModel":null,"models":[],
         "usage":{"state":"fresh","kind":"windows","windows":[{"label":"Weekly","usedPercent":140,"resetsAt":null}]}}
        """#)
        #expect(models.usage.kind == "none")
        #expect(models.usage.summary() == nil)
    }

    @Test func onlyAReadableSavedCatalogIsUsed() throws {
        let directory = FileManager.default.temporaryDirectory.appendingPathComponent(UUID().uuidString)
        try FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        defer { try? FileManager.default.removeItem(at: directory) }
        let file = directory.appendingPathComponent("model-catalog.json")

        let newer = Data(#"{"schema":3,"version":"v9","providers":[{"id":"openai","models":["gpt-9"]}]}"#.utf8)
        ModelCatalogCache.save(newer, to: file)
        #expect(ModelCatalogCache.load(from: file) == nil)
        try Data("{".utf8).write(to: file)
        #expect(ModelCatalogCache.savedProviders(from: file) == nil)

        let current = Data(#"{"schema":2,"version":"v2","providers":[{"id":"openai","models":["gpt-6.2-sol"],"order":["gpt-6.2-sol"]}]}"#.utf8)
        ModelCatalogCache.save(current, to: file)
        for invalid in [
            #"{"schema":2,"version":"broken","providers":[]}"#,
            #"{"schema":2,"version":"broken","providers":[{"id":"openai","models":[" "]}]}"#,
            #"{"schema":2,"version":"broken","providers":[{}]}"#,
        ] {
            ModelCatalogCache.save(Data(invalid.utf8), to: file)
            #expect(ModelCatalogCache.load(from: file) == current)
        }
        #expect(ModelCatalogCache.version(of: current) == "v2")
        #expect(ModelCatalogCache.savedProviders(from: file)?.first?.order == ["gpt-6.2-sol"])
    }

    @Test func aServerFromBeforeTheModelCatalogKeepsTheCuratedSet() {
        let pinned = OMPProviderCatalogEntry(id: "anthropic", defaultModel: "claude-sonnet-5-5",
                                             models: ["claude-sonnet-5-5", "claude-opus-5-5"], order: ["claude-sonnet-5-5", "claude-opus-5-5"])
        let served = OMPProviderCatalogEntry(id: "anthropic", defaultModel: "claude-opus-4-8",
                                             models: ["claude-opus-4-8", "claude-mythos-5", "claude-sonnet-5-5"])
        let kept = served.keepingCuratedModels(from: pinned)
        #expect(kept.models == pinned.models)
        #expect(kept.defaultModel == "claude-sonnet-5-5")
        let open = OMPProviderCatalogEntry(id: "groq", models: ["llama-a"])
        #expect(served.keepingCuratedModels(from: open).models == served.models)
    }
}
