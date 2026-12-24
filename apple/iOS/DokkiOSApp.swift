import CoreText
import DokkBridge
import DokkShared
import SwiftUI

@main
struct DokkiOSApp: App {
    @AppStorage("serverUrl") private var serverUrl: String =
        "https://rocket-server.falcon-lydian.ts.net:8443"

    init() {
        registerFonts()
    }

    var body: some Scene {
        WindowGroup {
            DokkiOSRootView(serverUrl: serverUrl)
        }
    }

    private func registerFonts() {
        guard
            let fontsURL = Bundle.main.url(
                forResource: "JetBrainsMono-Regular",
                withExtension: "ttf",
                subdirectory: "Resources/Fonts"
            )
        else { return }
        let fontURLs = [
            fontsURL,
            fontsURL.deletingLastPathComponent()
                .appendingPathComponent("JetBrainsMono-Bold.ttf"),
        ]
        for url in fontURLs {
            var error: Unmanaged<CFError>?
            CTFontManagerRegisterFontsForURL(url as CFURL, .process, &error)
            if let error {
                let msg = CFErrorCopyDescription(error.takeUnretainedValue()) as String
                print("[DokkiOSApp] font registration warning: \(msg)")
            }
        }
    }
}
