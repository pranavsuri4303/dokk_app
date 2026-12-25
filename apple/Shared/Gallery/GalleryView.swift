#if DEBUG
    import Foundation
    import SwiftUI

    /// DEBUG-only component gallery: every design-system component in all
    /// variants and states. Snapshot-backed by the snapshot test suite; the
    /// hidden entry point is the `--gallery` launch argument.
    public struct GalleryView: View {
        private let scrolls: Bool

        public init(scrolls: Bool = true) {
            self.scrolls = scrolls
        }

        public static var isRequestedByLaunchArgument: Bool {
            ProcessInfo.processInfo.arguments.contains("--gallery")
        }

        public var body: some View {
            if scrolls {
                ScrollView {
                    content
                        .padding(DokkTheme.Spacing.xl)
                }
                .background(DokkTheme.Palette.background)
            } else {
                content
                    .padding(DokkTheme.Spacing.xl)
                    .background(DokkTheme.Palette.background)
            }
        }

        private var content: some View {
            VStack(alignment: .leading, spacing: DokkTheme.Spacing.xxl) {
                GalleryButtonSection()
                GalleryInputSection()
                GalleryBadgeAvatarSection()
                GalleryCardSection()
                GallerySidebarChatSection()
                GalleryFeedbackSection()
                GalleryAtomExtrasSection()
            }
        }
    }
#endif
