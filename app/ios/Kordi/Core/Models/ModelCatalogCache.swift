import Foundation

/// The last model catalog the server served, kept in Caches so a later launch
/// starts from it and revalidates with its version as the ETag. A copy of
/// another schema, or one that does not parse, is ignored and the bundled
/// catalog stands in.
enum ModelCatalogCache {
    static let schema = 2

    private struct Header: Decodable {
        let schema: Int?
        let version: String?
    }

    static var defaultFileURL: URL? {
        FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask).first?
            .appendingPathComponent("model-catalog.json")
    }

    /// The catalog version of a readable copy, or nil.
    static func version(of data: Data) -> String? {
        guard let header = try? JSONDecoder().decode(Header.self, from: data),
              header.schema == schema else { return nil }
        return header.version?.nonEmpty
    }

    private static func readable(_ data: Data) -> OMPProviderCatalog? {
        guard version(of: data) != nil,
              let catalog = try? JSONDecoder().decode(OMPProviderCatalog.self, from: data),
              catalog.hasUsableModels else { return nil }
        return catalog
    }

    static func load(from url: URL? = defaultFileURL) -> Data? {
        guard let url, let data = try? Data(contentsOf: url), readable(data) != nil else { return nil }
        return data
    }

    static func save(_ data: Data, to url: URL? = defaultFileURL) {
        guard let url, readable(data) != nil else { return }
        try? data.write(to: url, options: .atomic)
    }

    /// The providers of the saved copy when it is readable and lists models.
    static func savedProviders(from url: URL? = defaultFileURL) -> [OMPProviderCatalogEntry]? {
        guard let url, let data = try? Data(contentsOf: url) else { return nil }
        return readable(data)?.providers
    }
}

extension OMPProviderCatalogEntry {
    /// A server from before the model catalog lists OMP's whole set for a
    /// provider Kordi curates; keep the bundled curated models, order and default.
    func keepingCuratedModels(from pinned: OMPProviderCatalogEntry?) -> OMPProviderCatalogEntry {
        guard let pinned, pinned.order != nil else { return self }
        return OMPProviderCatalogEntry(
            id: id, name: name, defaultModel: pinned.defaultModel, auth: auth, login: login,
            models: pinned.models, modelThinking: modelThinking, order: pinned.order
        )
    }
}
