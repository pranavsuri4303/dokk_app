import DokkBridge
import DokkShared
import SwiftUI

@main
struct DokkMacApp: App {
    var body: some Scene {
        WindowGroup {
            DokkRootView(
                coreBridge: DokkCoreBridge(
                    serverUrl: "https://rocket-server.falcon-lydian.ts.net:8443"))
        }
    }
}
