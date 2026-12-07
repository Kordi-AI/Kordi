import SwiftUI

extension View {
    /// Handles in-app links: Connectors settings links, shared document
    /// links (`kordi://document/<token>`, `https://kordi.ai/d/<token>`),
    /// group invite links (`kordi://group-invite/<token>`, `/g/<token>` on
    /// the public origin) and Grounding pairing links
    /// (`kordi://common-ground/pair/<code>`), from tapped links, from
    /// `onOpenURL` and from universal links.
    func kordiLinkHandling(openConnectors: @escaping (ConnectorsSettingsLink) -> Void) -> some View {
        modifier(KordiLinkHandling(openConnectors: openConnectors))
    }
}

/// A link the app opens itself, whichever way it arrived.
enum KordiIncomingLink: Equatable {
    case document(SharedDocumentLink)
    case groupInvite(GroupInviteLink)
    case connectors(ConnectorsSettingsLink)
    case commonGroundPair(CommonGroundPairLink)

    /// Nil for any URL the app leaves to the system.
    init?(url: URL) {
        if let link = SharedDocumentLink.parse(url) {
            self = .document(link)
        } else if let link = GroupInviteLink.parse(url) {
            self = .groupInvite(link)
        } else if let link = ConnectorsSettingsLink.parse(url) {
            self = .connectors(link)
        } else if let link = CommonGroundPairLink.parse(url) {
            self = .commonGroundPair(link)
        } else {
            return nil
        }
    }

    /// A universal link: a `/g/<token>` or `/d/<token>` page on the public
    /// origin that iOS opened in the app instead of Safari. The site's
    /// apple-app-site-association lists those paths for the production app.
    init?(userActivity: NSUserActivity) {
        guard userActivity.activityType == NSUserActivityTypeBrowsingWeb,
              let url = userActivity.webpageURL,
              let link = KordiIncomingLink(url: url) else { return nil }
        self = link
    }
}

private struct KordiLinkHandling: ViewModifier {
    let openConnectors: (ConnectorsSettingsLink) -> Void
    @State private var documentLink: SharedDocumentLink?

    func body(content: Content) -> some View {
        content
            .environment(\.openURL, OpenURLAction { url in
                handle(url) ? .handled : .systemAction
            })
            .onOpenURL { url in _ = handle(url) }
            // Universal links, including the one that launched the app. The
            // scene hands them to this handler, not to `onOpenURL`.
            .onContinueUserActivity(NSUserActivityTypeBrowsingWeb) { activity in
                if let link = KordiIncomingLink(userActivity: activity) { open(link) }
            }
            .fullScreenCover(item: $documentLink) { link in
                SharedDocumentLinkReader(link: link)
            }
    }

    private func handle(_ url: URL) -> Bool {
        guard let link = KordiIncomingLink(url: url) else { return false }
        open(link)
        return true
    }

    private func open(_ link: KordiIncomingLink) {
        switch link {
        case let .document(link):
            documentLink = link
        case let .groupInvite(link):
            GroupInviteCenter.shared.receive(link)
        case let .connectors(link):
            openConnectors(link)
        case let .commonGroundPair(link):
            CommonGroundPairLinkInbox.shared.code = link.code
        }
    }
}

/// Opens Grounding on the main stack when a pairing link or a tapped
/// Nearby alert arrives; Home takes the code and pairs, Grounding opens the
/// nearby person.
struct CommonGroundPairLinkRouting: ViewModifier {
    @EnvironmentObject private var model: AppModel
    @ObservedObject private var inbox = CommonGroundPairLinkInbox.shared
    @ObservedObject private var nearbyAlerts = CommonGroundNearbyAlertInbox.shared
    @Binding var path: [MainNavigationRoute]

    func body(content: Content) -> some View {
        // Also runs at launch and once Grounding becomes available.
        content
            .task(id: model.isCommonGroundAvailable ? inbox.code : nil) {
                if inbox.code != nil { openGrounding() }
            }
            .task(id: model.isCommonGroundAvailable ? nearbyAlerts.accountId : nil) {
                if nearbyAlerts.accountId != nil { openGrounding() }
            }
    }

    private func openGrounding() {
        guard model.isCommonGroundAvailable else { return }
        if let index = path.lastIndex(of: .commonGround) {
            path.removeSubrange((index + 1)...)
        } else {
            path.append(.commonGround)
        }
    }
}

/// The reader for an opened link, loaded through the public route.
private struct SharedDocumentLinkReader: View {
    @Environment(\.dismiss) private var dismiss
    let link: SharedDocumentLink

    var body: some View {
        NavigationStack {
            DocumentReaderScreen(request: DocumentReaderRequest(link: link))
                .toolbar {
                    ToolbarItem(placement: .cancellationAction) {
                        Button("Close") { dismiss() }
                    }
                }
        }
    }
}
