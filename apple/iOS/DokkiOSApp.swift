import DokkBridge
import DokkShared
import SwiftUI

/// The iOS application entry point. Wraps `DokkiOSRootView` in a `WindowGroup`
/// scene. Stored in the `DokkiOS` executable target (iOS/).
@main
struct DokkiOSApp: App {
    @AppStorage("serverUrl") private var serverUrl: String =
        "https://rocket-server.falcon-lydian.ts.net:8443"

    var body: some Scene {
        WindowGroup {
            DokkiOSRootView(serverUrl: serverUrl)
        }
    }
}
