import DokkCore
import SwiftUI

public struct DokkAppShell<Detail: View>: View {
    @Bindable private var model: ChatListModel
    private let serverUrl: Binding<String>
    private let onSignOut: () -> Void
    private let detailContent: (DokkChat) -> Detail

    @State private var selectedChatId: String?
    @State private var searchQuery: String = ""
    @State private var isSidebarExpanded: Bool = true
    @State private var columnVisibility: NavigationSplitViewVisibility = .all

    @Environment(\.accessibilityReduceMotion) private var reduceMotion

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
            sidebar
                .navigationSplitViewColumnWidth(
                    min: collapsedRailWidth,
                    ideal: DokkTheme.Layout.Sidebar.defaultWidth,
                    max: DokkTheme.Layout.Sidebar.maxWidth
                )
        } detail: {
            detailArea
        }
        .navigationSplitViewStyle(.balanced)
        .tint(DokkTheme.Palette.accent)
        .background(DokkTheme.Palette.background)
        .onChange(of: columnVisibility) { _, newValue in
            withAnimation(
                reduceMotion
                    ? .easeInOut(duration: DokkTheme.Motion.Duration.medium / 1000)
                    : .dokkSmooth
            ) {
                isSidebarExpanded = newValue != .detailOnly
            }
        }
    }

    private var collapsedRailWidth: CGFloat {
        Component.SidebarItem.paddingX * 2 + DokkTheme.IconSize.md + DokkTheme.Spacing.md * 2
    }

    // MARK: - Sidebar

    private var sidebar: some View {
        DokkSidebar(
            chats: sidebarChats,
            selectedChatId: $selectedChatId,
            searchQuery: $searchQuery,
            isExpanded: $isSidebarExpanded,
            userInitials: "DK",
            userName: "Dokk User",
            onNewChat: {
                selectedChatId = nil
            },
            onSignOut: {
                Task { await model.signOut() }
                onSignOut()
            }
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

    // MARK: - Detail

    @ViewBuilder
    private var detailArea: some View {
        if let chatId = selectedChatId,
            let chat = model.chats.first(where: { $0.id == chatId })
        {
            detailContent(chat)
        } else {
            DokkEmptyState(
                systemImage: "bubble.left.and.bubble.right",
                title: "Select a conversation",
                message: "Choose a chat from the sidebar or start a new one.",
                actionLabel: "New Chat",
                action: { selectedChatId = nil }
            )
        }
    }
}
