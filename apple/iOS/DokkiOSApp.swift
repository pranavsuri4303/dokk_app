import DokkBridge
import DokkShared
import SwiftUI

@main
struct DokkiOSApp: App {
    @AppStorage("serverUrl") private var serverUrl: String =
        "https://rocket-server.falcon-lydian.ts.net:8443"

    init() {
        DokkFontRegistration.registerBundledFonts()
    }

    var body: some Scene {
        WindowGroup {
            DokkiOSRootView(serverUrl: serverUrl)
        }
    }
}
