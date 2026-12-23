import DokkShared
import SwiftUI

/// The macOS application entry point. Wraps `DokkRootView` in a `WindowGroup`
/// scene. Strored in the `DokkMac` executable target (macOS/).
@main
struct DokkMacApp: App {
    var body: some Scene {
        WindowGroup {
            DokkRootView()
        }
    }
}