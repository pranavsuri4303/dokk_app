import DokkShared
import SwiftUI

/// iOS root: a NavigationStack-hosted chat list with an inline navigation bar
/// treatment. A later app target embeds this in a WindowGroup scene.
public struct DokkiOSRootView: View {
    @StateObject private var model: ChatListModel

    public init(bridge: any DokkBridgeProtocol = MockDokkBridge()) {
        _model = StateObject(wrappedValue: ChatListModel(bridge: bridge))
    }

    public var body: some View {
        NavigationStack {
            ChatListView(model: model)
                #if os(iOS)
                .listStyle(.insetGrouped)
                .navigationBarTitleDisplayMode(.large)
                #endif
        }
        .tint(DokkTheme.Palette.accent)
    }
}

#Preview {
    DokkiOSRootView()
}
