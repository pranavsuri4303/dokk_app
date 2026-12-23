import DokkBridge
import DokkShared
import SwiftUI

/// iOS root: a NavigationStack-hosted chat list with an inline navigation bar
/// treatment. Accepts an optional `DokkCoreBridge` for live streaming.
public struct DokkiOSRootView: View {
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
