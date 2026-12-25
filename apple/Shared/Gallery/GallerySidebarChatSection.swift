#if DEBUG
    import SwiftUI

    struct GallerySidebarChatSection: View {
        var body: some View {
            GallerySection("Sidebar items & chat bubbles") {
                VStack(alignment: .leading, spacing: DokkTheme.Spacing.lg) {
                    sidebarItems
                    chatBubbles
                }
            }
        }

        private var sidebarItems: some View {
            VStack(alignment: .leading, spacing: DokkTheme.Spacing.xs) {
                DokkSidebarItem("Default", icon: .chat) {}
                DokkSidebarItem("Hover", icon: .chat) {}
                    .environment(\.dokkSidebarItemGalleryHovering, true)
                DokkSidebarItem("Selected", icon: .chat, isSelected: true) {}
                DokkSidebarItem("With badge", icon: .chat, badge: "3") {}
                DokkSidebarItem("Compact", icon: .chat, isCompact: true) {}
            }
            .frame(maxWidth: DokkTheme.Layout.Sidebar.defaultWidth, alignment: .leading)
        }

        private var chatBubbles: some View {
            VStack(alignment: .leading, spacing: DokkTheme.Spacing.sm) {
                ChatBubbleMolecule(role: .user, content: "How does the design gallery look?")
                ChatBubbleMolecule(
                    role: .assistant,
                    content: "Every component renders from DokkTheme tokens.")
                ChatBubbleMolecule(
                    role: .assistant,
                    content: "Streaming reply\u{2026}",
                    isComplete: false)
            }
            .frame(maxWidth: DokkTheme.Layout.Content.maxWidth, alignment: .leading)
        }
    }
#endif
