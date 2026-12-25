#if os(macOS) && canImport(SnapshotTesting)
    import DokkCore
    import SwiftUI
    import Testing

    @testable import DokkShared

    @Suite("Shell snapshots", .tags(.snapshot))
    struct ShellSnapshotTests {
        private static let sidebarSize = CGSize(
            width: DokkTheme.Layout.Sidebar.defaultWidth,
            height: DokkTheme.Spacing.xxl * 12)
        private static let shellSize = CGSize(
            width: DokkTheme.Layout.Content.maxWidth + DokkTheme.Layout.Sidebar.defaultWidth,
            height: DokkTheme.Spacing.xxl * 18)

        private var chats: [SidebarChatData] {
            [
                SidebarChatData(
                    id: "chat-1",
                    title: "Quarterly planning",
                    updatedAt: Date(timeIntervalSince1970: 1_734_000_000)),
                SidebarChatData(
                    id: "chat-2",
                    title: "Rust UniFFI questions",
                    updatedAt: Date(timeIntervalSince1970: 1_733_900_000)),
                SidebarChatData(
                    id: "chat-3",
                    title: "Inbox triage rules",
                    updatedAt: Date(timeIntervalSince1970: 1_733_800_000)),
            ]
        }

        @Test @MainActor
        func sidebar_populated() {
            let view = DokkSidebar(
                chats: chats,
                selectedChatId: .constant("chat-1"),
                searchQuery: .constant(""),
                userInitials: "DK",
                userName: "Dokk User",
                onNewChat: {},
                onSignOut: {}
            )
            .frame(width: Self.sidebarSize.width, height: Self.sidebarSize.height)

            assertViewSnapshot(view, size: Self.sidebarSize, named: "populated")
        }

        @Test @MainActor
        func sidebar_empty() {
            let view = DokkSidebar(
                chats: [],
                selectedChatId: .constant(nil),
                searchQuery: .constant(""),
                userInitials: "DK",
                userName: "Dokk User",
                onNewChat: {},
                onSignOut: {}
            )
            .frame(width: Self.sidebarSize.width, height: Self.sidebarSize.height)

            assertViewSnapshot(view, size: Self.sidebarSize, named: "empty")
        }

        @Test @MainActor
        func appShell_splitView() async {
            let model = ChatListModel(bridge: MockDokkBridge())
            await model.load()

            let view = DokkAppShell(
                model: model,
                serverUrl: .constant("https://example.invalid"),
                onSignOut: {},
                detail: { chat in Text(chat.title) }
            )
            .frame(width: Self.shellSize.width, height: Self.shellSize.height)

            assertViewSnapshot(view, size: Self.shellSize, named: "split")
        }
    }
#endif
