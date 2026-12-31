import DokkDesignSystem
import SwiftUI

@main
struct DokkGalleryiOSApp: App {
    init() {
        DokkFontRegistration.registerBundledFonts()
    }

    var body: some Scene {
        WindowGroup {
            GalleryView()
                .preferredColorScheme(.dark)
        }
    }
}
