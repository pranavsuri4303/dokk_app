import DokkBridge
import DokkCore
import DokkShared
import SwiftUI

public struct DokkRootView: View {
    @State private var model: ChatListModel
    @State private var streamingController: DokkController?
    @State private var showsFiles = false
    @State private var showsSettings = false
    @State private var settingsSectionId = "appearance"
    private let filesBridge: (any DokkBridgeProtocol)?
    @AppStorage("serverUrl") private var serverUrl: String =
        "https://rocket-server.falcon-lydian.ts.net:8443"
    @AppStorage("dokk.darkTheme") private var themeId: String = "zinc"
    @AppStorage("dokk.density") private var densityRaw: String = "comfortable"

    public init(
        serverUrl: String = "https://rocket-server.falcon-lydian.ts.net:8443"
    ) {
        let bridge = DokkCoreBridge(serverUrl: serverUrl)
        let controller = bridge.liveController as? DokkController
        let chatModel = ChatListModel(bridge: bridge, controller: controller)
        _model = State(wrappedValue: chatModel)
        _streamingController = State(wrappedValue: controller)
        filesBridge = bridge
    }

    public var body: some View {
        signedInRoot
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
                onSettings: { showsSettings = true },
                inspectorPresented: $showsFiles,
                detail: { chat in
                    AnyView(
                        detailView(for: chat)
                    )
                },
                inspector: {
                    if let bridge = filesBridge {
                        NavigationStack {
                            WorkspaceFilesView(workspaceId: "", bridge: bridge)
                        }
                    }
                }
            )
            .frame(
                minWidth: DokkTheme.Layout.Window.minWidth,
                idealWidth: DokkTheme.Layout.Window.idealWidth,
                minHeight: DokkTheme.Layout.Window.minHeight,
                idealHeight: DokkTheme.Layout.Window.idealHeight
            )
            .toolbar {
                ToolbarItem(placement: .automatic) {
                    Button {
                        showsFiles.toggle()
                    } label: {
                        DokkIcon(
                            .folder, size: DokkTheme.IconSize.sm,
                            color: DokkTheme.Palette.text)
                    }
                    .accessibilityLabel("Browse workspace files")
                }
            }
            .sheet(isPresented: $showsSettings) {
                DokkSettingsSheet(
                    selectedSectionId: $settingsSectionId,
                    themeId: $themeId,
                    densityRaw: $densityRaw,
                    onClose: { showsSettings = false }
                )
            }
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
