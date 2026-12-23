import DokkShared
import SwiftUI

/// iOS root: a NavigationStack-hosted chat list with an inline navigation bar
/// treatment. A later app target embeds this in a WindowGroup scene.
public struct DokkiOSRootView: View {
    @State private var model: ChatListModel

    public init(bridge: any DokkBridgeProtocol = MockDokkBridge()) {
        _model = State(wrappedValue: ChatListModel(bridge: bridge))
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
