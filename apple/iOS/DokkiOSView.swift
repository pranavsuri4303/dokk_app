import DokkBridge
import DokkCore
import DokkShared
import SwiftUI

/// iOS root: a NavigationStack-hosted chat list with an inline navigation bar
/// treatment. Shows the sign-in view when no PKCE session exists.
public struct DokkiOSRootView: View {
    @State private var model: ChatListModel
    @State private var streamingController: DokkController?
    @AppStorage("serverUrl") private var serverUrl: String =
        "https://rocket-server.falcon-lydian.ts.net:8443"

    public init(
        serverUrl: String = "https://rocket-server.falcon-lydian.ts.net:8443"
    ) {
        let bridge = DokkCoreBridge(serverUrl: serverUrl)
        let controller = bridge.liveController as? DokkController
        let chatModel = ChatListModel(bridge: bridge, controller: controller)
        _model = State(wrappedValue: chatModel)
        _streamingController = State(wrappedValue: controller)
    }

    public var body: some View {
        switch model.authState {
        case .signedOut, .expired, .signingIn, .loginError:
            SignInView(model: model, serverUrl: $serverUrl)

        case .signedIn:
            NavigationStack {
                chatListView
                    #if os(iOS)
                        .listStyle(.insetGrouped)
                        .navigationBarTitleDisplayMode(.large)
                    #endif
                    .toolbar {
                        ToolbarItem(placement: .automatic) {
                            Button {
                                Task { await model.signOut() }
                            } label: {
                                Label(
                                    "Sign Out",
                                    systemImage:
                                        "rectangle.portrait.and.arrow.right")
                            }
                            .accessibilityLabel("Sign out")
                        }
                    }
            }
            .tint(DokkTheme.Palette.accent)
        }
    }

    @ViewBuilder
    private var chatListView: some View {
        if let c = streamingController {
            ChatListView(model: model) { chat in
                StreamingChatView(
                    controller: c, activeModelId: model.activeModelId,
                    models: model.models, chat: chat)
            }
        } else {
            ChatListView(model: model)
        }
    }
}

#Preview {
    DokkiOSRootView()
}
