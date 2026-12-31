import SwiftUI

/// Native sidebar: `List(selection:)` with `.sidebar` style gives the system
/// material, rounded accent selection, sections, and keyboard navigation.
/// Collapse is owned by the parent `NavigationSplitView` (columnVisibility),
/// not a manual width animation. Tokens apply via tint/appearance upstream.
public struct DokkSidebar: View {
    private let chats: [SidebarChatData]
    @Binding private var selectedChatId: String?
    @Binding private var searchQuery: String
    private let userInitials: String
    private let userName: String
    private let onNewChat: () -> Void
    private let onSignOut: () -> Void
    private let onSettings: (() -> Void)?

    public init(
        chats: [SidebarChatData],
        selectedChatId: Binding<String?>,
        searchQuery: Binding<String>,
        userInitials: String,
        userName: String,
        onNewChat: @escaping () -> Void,
        onSignOut: @escaping () -> Void,
        onSettings: (() -> Void)? = nil
    ) {
        self.chats = chats
        self._selectedChatId = selectedChatId
        self._searchQuery = searchQuery
        self.userInitials = userInitials
        self.userName = userName
        self.onNewChat = onNewChat
        self.onSignOut = onSignOut
        self.onSettings = onSettings
    }

    public var body: some View {
        chatList
            .listStyle(.sidebar)
            .searchable(text: $searchQuery, prompt: "Search chats")
            .safeAreaInset(edge: .bottom, spacing: 0) { footerChrome }
            .overlay { emptyOverlay }
            .toolbar { newChatToolbar }
    }

    private var chatList: some View {
        List(selection: $selectedChatId) {
            Section("Recents") {
                ForEach(filteredChats) { chat in
                    Label {
                        Text(chat.title)
                    } icon: {
                        DokkIcon(.chat, size: DokkTheme.IconSize.sm)
                    }
                    .tag(chat.id)
                    .lineLimit(1)
                    .accessibilityLabel(chat.title)
                }
            }
        }
    }

    @ViewBuilder
    private var emptyOverlay: some View {
        if filteredChats.isEmpty {
            ContentUnavailableView {
                Label {
                    Text(chats.isEmpty ? "No chats yet" : "No matching chats")
                } icon: {
                    DokkIcon(.chat, size: DokkTheme.IconSize.lg)
                }
            } description: {
                Text(chats.isEmpty ? "Start a new conversation." : "Try a different search.")
            }
        }
    }

    private var newChatToolbar: some ToolbarContent {
        ToolbarItem(placement: .primaryAction) {
            Button(action: onNewChat) {
                Label {
                    Text("New Chat")
                } icon: {
                    DokkIcon(.plus, size: DokkTheme.IconSize.sm)
                }
            }
            .accessibilityLabel("New chat")
        }
    }

    private var footerChrome: some View {
        VStack(spacing: DokkTheme.Spacing.none) {
            DokkDivider(spaced: false)
            footer
        }
    }

    private var footer: some View {
        HStack(spacing: DokkTheme.Spacing.sm) {
            DokkAvatar(initials: userInitials, size: DokkTheme.IconSize.md)
            Text(userName)
                .font(.dokkBodyStrong)
                .foregroundStyle(DokkTheme.Palette.text)
                .lineLimit(1)
            Spacer()
            if let onSettings {
                Button(action: onSettings) {
                    DokkIcon(
                        .settings,
                        size: DokkTheme.IconSize.sm,
                        color: DokkTheme.Palette.textSecondary
                    )
                }
                .buttonStyle(.plain)
                .frame(width: footerHitTarget, height: footerHitTarget)
                .accessibilityLabel("Settings")
            }
            Button(action: onSignOut) {
                DokkIcon(
                    .logOut,
                    size: DokkTheme.IconSize.sm,
                    color: DokkTheme.Palette.textSecondary
                )
            }
            .buttonStyle(.plain)
            .frame(width: footerHitTarget, height: footerHitTarget)
            .accessibilityLabel("Sign out")
        }
        .padding(.horizontal, DokkTheme.Spacing.md)
        .padding(.vertical, DokkTheme.Spacing.sm)
        .background(.bar)
    }

    private var footerHitTarget: CGFloat {
        #if os(iOS)
            DokkTheme.HitTarget.apple
        #else
            DokkTheme.HitTarget.mac
        #endif
    }

    private var filteredChats: [SidebarChatData] {
        let q = searchQuery.trimmingCharacters(in: .whitespaces)
        guard !q.isEmpty else { return chats }
        return chats.filter { $0.title.localizedCaseInsensitiveContains(q) }
    }
}
