import DokkDesignSystem
import SwiftUI

@main
struct DokkGalleryMacApp: App {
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
