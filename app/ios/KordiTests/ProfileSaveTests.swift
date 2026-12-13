import Foundation
import XCTest
@testable import Kordi

@MainActor
final class ProfileSaveTests: XCTestCase {
    private let updatedName = "Updated Profile"
    private let photo = "data:image/png;base64,AA=="

    func testCancelledProfilePatchCanBeRetriedWithoutAnError() async throws {
        let (model, session) = try await makeModel()
        defer { session.invalidateAndCancel() }
        let original = try XCTUnwrap(model.account)
        let updated = updatedAccount(from: original, avatar: original.avatar)
        ProfileSaveURLProtocol.configure([
            .init(path: "/v1/cloud/auth/me", result: .failure(URLError(.cancelled))),
            .init(path: "/v1/cloud/auth/me", result: .success((200, try JSONEncoder().encode(updated)))),
        ])

        model.errorMessage = "Previous save failed."
        model.profileFieldError = ProfileFieldError(field: .website, message: "Check the website.")
        let cancelled = await model.updateProfile(displayName: updatedName, avatarMutation: nil)
        XCTAssertFalse(cancelled)
        XCTAssertNil(model.errorMessage)
        XCTAssertNil(model.profileFieldError)
        XCTAssertEqual(model.account, original)

        let saved = await model.updateProfile(displayName: updatedName, avatarMutation: nil)
        XCTAssertTrue(saved)
        XCTAssertEqual(model.account?.displayName, updatedName)
        XCTAssertNil(model.errorMessage)
    }

    func testCancelledAvatarUploadLeavesTheSamePhotoRetryable() async throws {
        let (model, session) = try await makeModel()
        defer { session.invalidateAndCancel() }
        let original = try XCTUnwrap(model.account)
        let uploaded = CanonicalAvatarDescriptor(
            entityType: original.avatar.entityType, entityId: original.avatar.entityId,
            source: "uploaded", style: original.avatar.style, seed: original.avatar.seed,
            rendererVersion: original.avatar.rendererVersion, uploadedAsset: "avatar-reference",
            version: original.avatar.version + 1, updatedAt: original.avatar.updatedAt
        )
        let updated = updatedAccount(from: original, avatar: uploaded)
        let mutation = CanonicalAvatarMutation.upload(photo, expectedVersion: original.avatar.version)
        ProfileSaveURLProtocol.configure([
            .init(path: "/v1/cloud/avatar-assets", result: .failure(NSError(domain: NSURLErrorDomain, code: NSURLErrorCancelled))),
            .init(path: "/v1/cloud/avatar-assets", result: .success((201, Data(#"{"uploadedAsset":"avatar-reference"}"#.utf8)))),
            .init(path: "/v1/cloud/auth/me", result: .success((200, try JSONEncoder().encode(updated)))),
        ])

        let cancelled = await model.updateProfile(displayName: updatedName, avatarMutation: mutation)
        XCTAssertFalse(cancelled)
        XCTAssertNil(model.errorMessage)
        XCTAssertNil(model.profileFieldError)
        XCTAssertEqual(model.account, original)

        let saved = await model.updateProfile(displayName: updatedName, avatarMutation: mutation)
        XCTAssertTrue(saved)
        XCTAssertEqual(model.account?.avatar, uploaded)
        XCTAssertNil(model.errorMessage)
    }

    func testNetworkFailureKeepsTheExistingFriendlyMessage() async throws {
        let (model, session) = try await makeModel()
        defer { session.invalidateAndCancel() }
        ProfileSaveURLProtocol.configure([
            .init(path: "/v1/cloud/auth/me", result: .failure(URLError(.notConnectedToInternet))),
        ])

        let saved = await model.updateProfile(displayName: updatedName, avatarMutation: nil)
        XCTAssertFalse(saved)
        XCTAssertEqual(model.errorMessage, "Kordi Cloud is unavailable. Check your connection and try again.")
        XCTAssertNil(model.profileFieldError)
    }

    func testValidationErrorIsAssignedToTheMatchingEditorRow() async throws {
        let (model, session) = try await makeModel()
        defer { session.invalidateAndCancel() }
        ProfileSaveURLProtocol.configure([
            .init(path: "/v1/cloud/auth/me", result: .success((400, Data(#"{"errorCode":"invalid_website","message":"Enter a valid website."}"#.utf8)))),
        ])

        let saved = await model.updateProfile(
            displayName: updatedName, avatarMutation: nil, details: CloudProfileDetailsUpdate(website: "invalid")
        )
        XCTAssertFalse(saved)
        XCTAssertEqual(model.profileFieldError, ProfileFieldError(field: .website, message: "Enter a valid website."))
        XCTAssertNil(model.errorMessage)
    }

    func testUnexpectedAvatarResponseUsesFriendlyFallback() async throws {
        let (model, session) = try await makeModel()
        defer { session.invalidateAndCancel() }
        ProfileSaveURLProtocol.configure([
            .init(path: "/v1/cloud/avatar-assets", result: .success((200, Data("{}".utf8)))),
        ])

        let saved = await model.updateProfile(displayName: updatedName, avatarMutation: .upload(photo, expectedVersion: nil))
        XCTAssertFalse(saved)
        XCTAssertEqual(model.errorMessage, "Could not update your profile.")
        XCTAssertNil(model.profileFieldError)
    }

    private func makeModel() async throws -> (AppModel, URLSession) {
        let configuration = URLSessionConfiguration.ephemeral
        configuration.protocolClasses = [ProfileSaveURLProtocol.self]
        let session = URLSession(configuration: configuration)
        let api = CloudAPIClient(baseURL: URL(string: "http://127.0.0.1:9")!, session: session, directSession: session)
        let model = AppModel(api: api, previewMode: true, previewLaunchFlow: false)
        await api.activateAccount(try XCTUnwrap(model.account?.accountId))
        return (model, session)
    }

    private func updatedAccount(from original: CloudAccount, avatar: CanonicalAvatarDescriptor) -> CloudAccount {
        CloudAccount(
            accountId: original.accountId, kordiId: original.kordiId, displayName: updatedName,
            primaryEmail: original.primaryEmail, avatarUrl: original.avatarUrl, avatar: avatar,
            nodeId: original.nodeId, passwordSet: original.passwordSet
        )
    }
}

private final class ProfileSaveURLProtocol: URLProtocol {
    struct Step {
        let path: String
        let result: Result<(Int, Data), Error>
    }

    private static let lock = NSLock()
    private static var steps: [Step] = []

    static func configure(_ steps: [Step]) {
        lock.withLock { self.steps = steps }
    }

    override class func canInit(with request: URLRequest) -> Bool { true }
    override class func canonicalRequest(for request: URLRequest) -> URLRequest { request }

    override func startLoading() {
        let step = Self.lock.withLock { Self.steps.isEmpty ? nil : Self.steps.removeFirst() }
        guard let url = request.url, let step, step.path == url.path else {
            XCTFail("Unexpected profile request: \(request.url?.path ?? "missing URL")")
            client?.urlProtocol(self, didFailWithError: URLError(.unsupportedURL))
            return
        }
        switch step.result {
        case let .failure(error):
            client?.urlProtocol(self, didFailWithError: error)
        case let .success((status, body)):
            let response = HTTPURLResponse(url: url, statusCode: status, httpVersion: nil, headerFields: nil)!
            client?.urlProtocol(self, didReceive: response, cacheStoragePolicy: .notAllowed)
            client?.urlProtocol(self, didLoad: body)
            client?.urlProtocolDidFinishLoading(self)
        }
    }

    override func stopLoading() {}
}
