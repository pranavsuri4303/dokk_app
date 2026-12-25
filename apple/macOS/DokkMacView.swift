import DokkBridge
import DokkCore
import DokkShared
import SwiftUI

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
        #if DEBUG
            if GalleryView.isRequestedByLaunchArgument {
                GalleryView()
            } else {
                signedInRoot
            }
        #else
            signedInRoot
        #endif
    }

    @ViewBuilder
    private var signedInRoot: some View {
        switch model.authState {
        case .signedOut, .expired, .signingIn, .loginError:
            SignInView(model: model, serverUrl: $serverUrl)

        case .signedIn:
            DokkAppShell(
                model: model,
                serverUrl: $serverUrl,
                onSignOut: {},
                detail: { chat in
                    AnyView(
                        detailView(for: chat)
                    )
                }
            )
            .frame(
                minWidth: DokkTheme.Layout.Window.minWidth,
                idealWidth: DokkTheme.Layout.Window.idealWidth,
                minHeight: DokkTheme.Layout.Window.minHeight,
                idealHeight: DokkTheme.Layout.Window.idealHeight
            )
        }
    }

    @ViewBuilder
    private func detailView(for chat: DokkChat) -> some View {
        if let controller = streamingController {
            StreamingChatView(
                controller: controller,
                activeModelId: model.activeModelId,
                models: model.models,
                chat: chat
            )
        } else {
            MessageListView(chat: chat, model: model)
        }
    }
}

#Preview {
    DokkRootView()
}
