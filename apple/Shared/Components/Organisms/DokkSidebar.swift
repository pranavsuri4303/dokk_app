import SwiftUI

public struct DokkSidebar: View {
    private let chats: [SidebarChatData]
    private let selectedChatId: Binding<String?>
    private let searchQuery: Binding<String>
    private let isExpanded: Binding<Bool>
    private let userInitials: String
    private let userName: String
    private let onNewChat: () -> Void
    private let onSignOut: () -> Void

    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Namespace private var sidebarNamespace

    public init(
        chats: [SidebarChatData],
        selectedChatId: Binding<String?>,
        searchQuery: Binding<String>,
        isExpanded: Binding<Bool>,
        userInitials: String,
        userName: String,
        onNewChat: @escaping () -> Void,
        onSignOut: @escaping () -> Void
    ) {
        self.chats = chats
        self.selectedChatId = selectedChatId
        self.searchQuery = searchQuery
        self.isExpanded = isExpanded
        self.userInitials = userInitials
        self.userName = userName
        self.onNewChat = onNewChat
        self.onSignOut = onSignOut
    }

    public var body: some View {
        VStack(spacing: DokkTheme.Spacing.none) {
            headerSection
            chatListSection
            Spacer(minLength: DokkTheme.Spacing.none)
            footerSection
        }
        .frame(width: isExpanded.wrappedValue ? expandedWidth : collapsedWidth)
        .background(DokkTheme.Palette.background)
        .animation(
            reduceMotion
                ? .easeInOut(duration: DokkTheme.Motion.Duration.medium / 1000)
                : .dokkSmooth,
            value: isExpanded.wrappedValue
        )
    }

    private var expandedWidth: CGFloat { DokkTheme.Layout.Sidebar.minWidth }
    private var collapsedWidth: CGFloat { collapsedRailWidth }
    private var collapsedRailWidth: CGFloat {
        Component.SidebarItem.paddingX * 2 + DokkTheme.IconSize.md
    }

    // MARK: - Header

    private var headerSection: some View {
        VStack(spacing: DokkTheme.Spacing.sm) {
            HStack {
                if isExpanded.wrappedValue {
                    Text("Dokk")
                        .font(.dokkHeadline)
                        .foregroundStyle(DokkTheme.Palette.text)
                        .matchedGeometryEffect(id: "sidebar-title", in: sidebarNamespace)
                }

                Spacer()

                Button {
                    withAnimation(
                        reduceMotion
                            ? .easeInOut(duration: DokkTheme.Motion.Duration.medium / 1000)
                            : .dokkSnappy
                    ) {
                        isExpanded.wrappedValue.toggle()
                    }
                } label: {
                    Image(
                        systemName: isExpanded.wrappedValue
                            ? "sidebar.left"
                            : "sidebar.right"
                    )
                    .font(.dokkBody)
                    .foregroundStyle(ComponentColors.sidebarItemFgMuted)
                    .frame(
                        width: DokkTheme.HitTarget.apple,
                        height: DokkTheme.HitTarget.apple
                    )
                }
                .buttonStyle(.plain)
                .accessibilityLabel(
                    isExpanded.wrappedValue ? "Collapse sidebar" : "Expand sidebar"
                )
            }

            if isExpanded.wrappedValue {
                DokkSearchField(query: searchQuery)
                    .matchedGeometryEffect(id: "sidebar-search", in: sidebarNamespace)
            }

            DokkButton(
                isExpanded.wrappedValue ? "New Chat" : "",
                systemImage: "plus",
                variant: .primary,
                action: onNewChat
            )
            .matchedGeometryEffect(id: "sidebar-new-chat", in: sidebarNamespace)
        }
        .padding(.horizontal, DokkTheme.Spacing.md)
        .padding(.vertical, DokkTheme.Spacing.md)
    }

    // MARK: - Chat list

    private var chatListSection: some View {
        ScrollView {
            LazyVStack(spacing: DokkTheme.Spacing.xs) {
                if isExpanded.wrappedValue, !chats.isEmpty {
                    Text("Recents")
                        .font(.dokkCaption)
                        .foregroundStyle(ComponentColors.sidebarItemFgMuted)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .padding(.horizontal, Component.SidebarItem.paddingX + DokkTheme.Spacing.md)
                        .padding(.top, DokkTheme.Spacing.sm)
                }

                if filteredChats.isEmpty {
                    if isExpanded.wrappedValue {
                        Text(chats.isEmpty ? "No chats yet" : "No matching chats")
                            .font(.dokkCaption)
                            .foregroundStyle(ComponentColors.sidebarItemFgMuted)
                            .frame(maxWidth: .infinity, alignment: .center)
                            .padding(.vertical, DokkTheme.Spacing.lg)
                    }
                } else {
                    ForEach(filteredChats) { chat in
                        DokkSidebarItem(
                            chat.title,
                            systemImage: "bubble.left",
                            isSelected: selectedChatId.wrappedValue == chat.id,
                            isCompact: !isExpanded.wrappedValue,
                            action: {
                                selectedChatId.wrappedValue = chat.id
                            }
                        )
                        .padding(.horizontal, DokkTheme.Spacing.xs)
                    }
                }
            }
            .padding(.vertical, DokkTheme.Spacing.xs)
        }
    }

    private var filteredChats: [SidebarChatData] {
        let q = searchQuery.wrappedValue.trimmingCharacters(in: .whitespaces)
        guard !q.isEmpty else { return chats }
        return chats.filter { $0.title.localizedCaseInsensitiveContains(q) }
    }

    // MARK: - Footer

    private var footerSection: some View {
        VStack(spacing: DokkTheme.Spacing.sm) {
            DokkDivider()

            HStack(spacing: DokkTheme.Spacing.sm) {
                DokkAvatar(initials: userInitials, size: DokkTheme.IconSize.lg)

                if isExpanded.wrappedValue {
                    VStack(alignment: .leading, spacing: DokkTheme.Spacing.none) {
                        Text(userName)
                            .font(.dokkBodyStrong)
                            .foregroundStyle(DokkTheme.Palette.text)
                            .lineLimit(1)
                    }

                    Spacer()

                    Button(action: onSignOut) {
                        Image(systemName: "rectangle.portrait.and.arrow.right")
                            .font(.dokkBody)
                            .foregroundStyle(ComponentColors.sidebarItemFgMuted)
                    }
                    .buttonStyle(.plain)
                    .accessibilityLabel("Sign out")
                    .frame(
                        minWidth: DokkTheme.HitTarget.apple,
                        minHeight: DokkTheme.HitTarget.apple
                    )
                }
            }
            .padding(.horizontal, DokkTheme.Spacing.md)
            .padding(.vertical, DokkTheme.Spacing.sm)
        }
    }
}
