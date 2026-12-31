import DokkCore
import DokkDesignSystem
import SwiftUI

/// Native split-view shell. `NavigationSplitView` owns sidebar collapse
/// (columnVisibility, system-animated) and the toolbar sidebar toggle; the
/// sidebar is a native `List(.sidebar)`. Design tokens apply through `.tint`
/// and `.preferredColorScheme`, never by overriding native sidebar material.
public struct DokkAppShell<Detail: View, Inspector: View>: View {
    @Bindable private var model: ChatListModel
    private let serverUrl: Binding<String>
    private let onSignOut: () -> Void
    private let onSettings: (() -> Void)?
    private let detailContent: (DokkChat) -> Detail
    private let inspectorContent: () -> Inspector
    @Binding private var inspectorPresented: Bool

    @State private var selectedChatId: String?
    @State private var searchQuery: String = ""
    @State private var columnVisibility: NavigationSplitViewVisibility = .all

    public init(
        model: ChatListModel,
        serverUrl: Binding<String>,
        onSignOut: @escaping () -> Void,
        onSettings: (() -> Void)? = nil,
        inspectorPresented: Binding<Bool>,
        detail: @escaping (DokkChat) -> Detail,
        @ViewBuilder inspector: @escaping () -> Inspector
    ) {
        self.model = model
        self.serverUrl = serverUrl
        self.onSignOut = onSignOut
        self.onSettings = onSettings
        self._inspectorPresented = inspectorPresented
        self.detailContent = detail
        self.inspectorContent = inspector
    }

    public var body: some View {
        NavigationSplitView(columnVisibility: $columnVisibility) {
            sidebarColumn
        } detail: {
            detailArea
        }
        .navigationSplitViewStyle(.balanced)
        .modifier(MacInspectorColumn(isPresented: $inspectorPresented, content: inspectorContent))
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
            },
            onSettings: onSettings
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

extension DokkAppShell where Inspector == EmptyView {
    public init(
        model: ChatListModel,
        serverUrl: Binding<String>,
        onSignOut: @escaping () -> Void,
        onSettings: (() -> Void)? = nil,
        detail: @escaping (DokkChat) -> Detail
    ) {
        self.init(
            model: model,
            serverUrl: serverUrl,
            onSignOut: onSignOut,
            onSettings: onSettings,
            inspectorPresented: .constant(false),
            detail: detail,
            inspector: { EmptyView() }
        )
    }
}

private struct MacInspectorColumn<Inspector: View>: ViewModifier {
    @Binding var isPresented: Bool
    let content: () -> Inspector

    func body(content: Content) -> some View {
        #if os(macOS)
            content.inspector(isPresented: $isPresented) {
                self.content()
                    .inspectorColumnWidth(
                        min: DokkTheme.Layout.Rightbar.minWidth,
                        ideal: inspectorIdealWidth,
                        max: inspectorMaxWidth
                    )
                    .overlay(alignment: .leading) {
                        Rectangle()
                            .fill(DokkTheme.Palette.surfaceContainerHigh)
                            .frame(width: DokkTheme.BorderWidth.hairline)
                    }
            }
        #else
            content
        #endif
    }

    private var inspectorIdealWidth: CGFloat {
        max(
            DokkTheme.Layout.Rightbar.minWidth,
            (DokkTheme.Layout.Content.maxWidth + DokkTheme.Layout.Sidebar.defaultWidth)
                * DokkTheme.Layout.Rightbar.defaultRatio
        )
    }

    private var inspectorMaxWidth: CGFloat {
        max(
            inspectorIdealWidth,
            (DokkTheme.Layout.Content.maxWidth + DokkTheme.Layout.Sidebar.maxWidth)
                * DokkTheme.Layout.Rightbar.maxRatio
        )
    }
}
