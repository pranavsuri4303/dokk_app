import DokkBridge
import DokkShared
import SwiftUI

@main
struct DokkMacApp: App {
    @AppStorage("serverUrl") private var serverUrl: String =
        "https://rocket-server.falcon-lydian.ts.net:8443"

    init() {
        DokkFontRegistration.registerBundledFonts()
    }

    var body: some Scene {
        WindowGroup {
            DokkRootView(serverUrl: serverUrl)
        }
    }
}
