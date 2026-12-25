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

    public init(
        chats: [SidebarChatData],
        selectedChatId: Binding<String?>,
        searchQuery: Binding<String>,
        userInitials: String,
        userName: String,
        onNewChat: @escaping () -> Void,
        onSignOut: @escaping () -> Void
    ) {
        self.chats = chats
        self._selectedChatId = selectedChatId
        self._searchQuery = searchQuery
        self.userInitials = userInitials
        self.userName = userName
        self.onNewChat = onNewChat
        self.onSignOut = onSignOut
    }

    public var body: some View {
        chatList
            .listStyle(.sidebar)
            .searchable(text: $searchQuery, prompt: "Search chats")
            .safeAreaInset(edge: .bottom, spacing: 0) { footer }
            .overlay { emptyOverlay }
            .toolbar { newChatToolbar }
    }

    private var chatList: some View {
        List(selection: $selectedChatId) {
            Section("Recents") {
                ForEach(filteredChats) { chat in
                    Label(chat.title, systemImage: "bubble.left")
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
                Label(
                    chats.isEmpty ? "No chats yet" : "No matching chats",
                    systemImage: "bubble.left.and.bubble.right"
                )
            } description: {
                Text(chats.isEmpty ? "Start a new conversation." : "Try a different search.")
            }
        }
    }

    private var newChatToolbar: some ToolbarContent {
        ToolbarItem(placement: .primaryAction) {
            Button(action: onNewChat) {
                Label("New Chat", systemImage: "plus")
            }
            .accessibilityLabel("New chat")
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
            Button(action: onSignOut) {
                Image(systemName: "rectangle.portrait.and.arrow.right")
                    .foregroundStyle(DokkTheme.Palette.textSecondary)
            }
            .buttonStyle(.plain)
            .accessibilityLabel("Sign out")
        }
        .padding(.horizontal, DokkTheme.Spacing.md)
        .padding(.vertical, DokkTheme.Spacing.sm)
        .background(.bar)
    }

    private var filteredChats: [SidebarChatData] {
        let q = searchQuery.trimmingCharacters(in: .whitespaces)
        guard !q.isEmpty else { return chats }
        return chats.filter { $0.title.localizedCaseInsensitiveContains(q) }
    }
}
