import DokkBridge
import DokkShared
import SwiftUI

/// The iOS application entry point. Wraps `DokkiOSRootView` in a `WindowGroup`
/// scene. Stored in the `DokkiOS` executable target (iOS/).
@main
struct DokkiOSApp: App {
    var body: some Scene {
        WindowGroup {
            DokkiOSRootView(
                coreBridge: DokkCoreBridge(
                    serverUrl: "https://rocket-server.falcon-lydian.ts.net:8443"))
        }
    }
}
