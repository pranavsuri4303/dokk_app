import DokkBridge
import DokkCore
import DokkShared
import SwiftUI

/// Window-ready macOS root. Creates a DokkCoreBridge in init from the
/// provided server URL. When no PKCE session exists, shows the sign-in view
/// instead of the chat list.
public struct DokkRootView: View {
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
            .frame(
                minWidth: DokkTheme.Layout.Window.minWidth,
                idealWidth: DokkTheme.Layout.Window.idealWidth,
                minHeight: DokkTheme.Layout.Window.minHeight,
                idealHeight: DokkTheme.Layout.Window.idealHeight)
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
    DokkRootView()
}
