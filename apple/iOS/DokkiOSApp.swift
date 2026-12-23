import DokkShared
import SwiftUI

/// The iOS application entry point. Wraps `DokkiOSRootView` in a `WindowGroup`
/// scene. Stored in the `DokkiOS` executable target (iOS/).
@main
struct DokkiOSApp: App {
    var body: some Scene {
        WindowGroup {
            DokkiOSRootView()
        }
    }
}
