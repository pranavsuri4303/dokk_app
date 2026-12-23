import DokkBridge
import DokkShared
import SwiftUI

/// Window-ready macOS root. Accepts an optional `DokkCoreBridge` for live
/// server streaming; falls back to `MockDokkBridge` when none is provided.
public struct DokkRootView: View {
    @State private var model: ChatListModel
    private let streamingController: AnyObject?

    public init(
        bridge: any DokkBridgeProtocol = MockDokkBridge(),
        coreBridge: DokkCoreBridge? = nil
    ) {
        let effectiveBridge: any DokkBridgeProtocol = coreBridge ?? bridge
        _model = State(wrappedValue: ChatListModel(bridge: effectiveBridge))
        streamingController = coreBridge?.liveController
    }

    public var body: some View {
        NavigationStack {
            ChatListView(model: model, streamingController: streamingController)
        }
        .tint(DokkTheme.Palette.accent)
        .frame(minWidth: 420, idealWidth: 520, minHeight: 560, idealHeight: 720)
    }
}

#Preview {
    DokkRootView()
}
