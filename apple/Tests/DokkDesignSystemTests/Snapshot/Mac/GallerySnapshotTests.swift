#if os(macOS) && canImport(SnapshotTesting)
    import SwiftUI
    import Testing

    @testable import DokkDesignSystem

    @Suite("Gallery snapshots", .tags(.snapshot))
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
