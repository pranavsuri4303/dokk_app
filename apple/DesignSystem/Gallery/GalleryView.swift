import SwiftUI

public struct GalleryView: View {
    private let scrolls: Bool

    public init(scrolls: Bool = true) {
        self.scrolls = scrolls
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
            GalleryThinkProcessSection()
            GalleryToolActivitySection()
            GalleryTerminalSection()
            GalleryFeedbackSection()
            GalleryAtomExtrasSection()
            GalleryThemeSection()
            GallerySettingsSection()
            GalleryModelPickerSection()
            GalleryApprovalSection()
            GalleryCodeViewerSection()
        }
    }
}
