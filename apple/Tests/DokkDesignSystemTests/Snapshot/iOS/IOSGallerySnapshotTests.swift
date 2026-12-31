#if os(iOS) && canImport(SnapshotTesting)
    import SwiftUI
    import Testing

    @testable import DokkDesignSystem

    @Suite("IOSGallerySnapshotTests", .tags(.snapshot))
    struct GallerySnapshotTests {
        private static let gallerySize = CGSize(
            width: DokkTheme.Layout.Content.maxWidth,
            height: DokkTheme.Spacing.xxl * 240)

        @Test @MainActor
        func gallery_allComponents() {
            assertViewSnapshot(
                GalleryView(scrolls: false),
                size: Self.gallerySize,
                named: "all")
        }
    }
#endif
