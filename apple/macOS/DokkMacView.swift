import DokkBridge
import DokkCore
import DokkShared
import SwiftUI

/// Window-ready macOS root. Creates a `DokkCoreBridge` in init from the
/// provided server URL. When no PKCE session exists, shows the sign-in view
/// instead of the chat list.
public struct DokkRootView: View {
    @State private var model: ChatListModel
    @State private var streamingController: AnyObject?
    @AppStorage("serverUrl") private var serverUrl: String =
        "https://rocket-server.falcon-lydian.ts.net:8443"

    public init(serverUrl: String = "https://rocket-server.falcon-lydian.ts.net:8443") {
        let bridge = DokkCoreBridge(serverUrl: serverUrl)
        let controller = bridge.liveController as? DokkController
        let chatModel = ChatListModel(bridge: bridge, controller: controller)
        _model = State(wrappedValue: chatModel)
        _streamingController = State(wrappedValue: bridge.liveController)
    }

    public var body: some View {
        switch model.authState {
        case .signedOut, .expired, .signingIn, .loginError:
            SignInView(model: model, serverUrl: $serverUrl)

        case .signedIn:
            NavigationStack {
                ChatListView(model: model, streamingController: streamingController)
                    .toolbar {
                        ToolbarItem(placement: .automatic) {
                            Button {
                                Task { await model.signOut() }
                            } label: {
                                Label("Sign Out", systemImage: "rectangle.portrait.and.arrow.right")
                            }
                            .accessibilityLabel("Sign out")
                        }
                    }
            }
            .tint(DokkTheme.Palette.accent)
            .frame(minWidth: 420, idealWidth: 520, minHeight: 560, idealHeight: 720)
        }
    }
}

#Preview {
    DokkRootView()
}
