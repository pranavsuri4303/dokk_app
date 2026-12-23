import DokkShared
import SwiftUI

/// Window-ready macOS root. A later `@main` App target wraps this in a
/// WindowGroup; it needs no App scaffolding to compile or preview.
public struct DokkRootView: View {
    @StateObject private var model: ChatListModel

    public init(bridge: any DokkBridgeProtocol = MockDokkBridge()) {
        _model = StateObject(wrappedValue: ChatListModel(bridge: bridge))
    }

    public var body: some View {
        NavigationStack {
            ChatListView(model: model)
        }
        .tint(DokkTheme.Palette.accent)
        .frame(minWidth: 420, idealWidth: 520, minHeight: 560, idealHeight: 720)
    }
}

#Preview {
    DokkRootView()
}
