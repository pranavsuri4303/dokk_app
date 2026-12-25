import DokkCore
import SwiftUI

/// Native split-view shell. `NavigationSplitView` owns sidebar collapse
/// (columnVisibility, system-animated) and the toolbar sidebar toggle; the
/// sidebar is a native `List(.sidebar)`. Design tokens apply through `.tint`
/// and `.preferredColorScheme`, never by overriding native sidebar material.
public struct DokkAppShell<Detail: View>: View {
    @Bindable private var model: ChatListModel
    private let serverUrl: Binding<String>
    private let onSignOut: () -> Void
    private let detailContent: (DokkChat) -> Detail

    @State private var selectedChatId: String?
    @State private var searchQuery: String = ""
    @State private var columnVisibility: NavigationSplitViewVisibility = .all

    public init(
        model: ChatListModel,
        serverUrl: Binding<String>,
        onSignOut: @escaping () -> Void,
        detail: @escaping (DokkChat) -> Detail
    ) {
        self.model = model
        self.serverUrl = serverUrl
        self.onSignOut = onSignOut
        self.detailContent = detail
    }

    public var body: some View {
        NavigationSplitView(columnVisibility: $columnVisibility) {
            sidebarColumn
        } detail: {
            detailArea
        }
        .navigationSplitViewStyle(.balanced)
        .tint(DokkTheme.Palette.accent)
        .preferredColorScheme(.dark)
    }

    private var sidebarColumn: some View {
        DokkSidebar(
            chats: sidebarChats,
            selectedChatId: $selectedChatId,
            searchQuery: $searchQuery,
            userInitials: "DK",
            userName: "Dokk User",
            onNewChat: { selectedChatId = nil },
            onSignOut: {
                Task { await model.signOut() }
                onSignOut()
            }
        )
        .navigationSplitViewColumnWidth(
            min: DokkTheme.Layout.Sidebar.minWidth,
            ideal: DokkTheme.Layout.Sidebar.defaultWidth,
            max: DokkTheme.Layout.Sidebar.maxWidth
        )
        .task {
            if model.state != .loaded { await model.load() }
        }
        .onDisappear { model.cancelLoad() }
    }

    private var sidebarChats: [SidebarChatData] {
        model.chats.map { chat in
            SidebarChatData(
                id: chat.id,
                title: chat.title,
                updatedAt: Date(
                    timeIntervalSince1970: TimeInterval(chat.updatedAtUnixMs) / 1000.0
                )
            )
        }
    }

    @ViewBuilder
    private var detailArea: some View {
        if let chatId = selectedChatId,
            let chat = model.chats.first(where: { $0.id == chatId })
        {
            detailContent(chat)
        } else {
            ContentUnavailableView {
                Label {
                    Text("Select a conversation")
                } icon: {
                    DokkIcon(.chat, size: DokkTheme.IconSize.lg)
                }
            } description: {
                Text("Choose a chat from the sidebar or start a new one.")
            }
        }
    }
}
