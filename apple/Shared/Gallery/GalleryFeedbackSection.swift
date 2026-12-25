#if DEBUG
    import SwiftUI

    struct GalleryFeedbackSection: View {
        var body: some View {
            GallerySection("Feedback") {
                VStack(alignment: .leading, spacing: DokkTheme.Spacing.lg) {
                    emptyStates
                    spinners
                    dividers
                }
            }
        }

        private var emptyStates: some View {
            HStack(alignment: .top, spacing: DokkTheme.Spacing.lg) {
                DokkEmptyState(
                    systemImage: "bubble.left.and.bubble.right",
                    title: "No chats yet",
                    message: "Start a conversation and it will appear here.",
                    actionLabel: "New Chat",
                    action: {}
                )
                .frame(maxWidth: DokkTheme.Layout.Content.maxWidth / 2, alignment: .leading)

                DokkEmptyState(
                    systemImage: "magnifyingglass",
                    title: "No matching chats",
                    message: "Try a different search."
                )
                .frame(maxWidth: DokkTheme.Layout.Content.maxWidth / 2, alignment: .leading)
            }
        }

        private var spinners: some View {
            HStack(spacing: DokkTheme.Spacing.xl) {
                DokkSpinner()
                DokkSpinner("Loading\u{2026}")
            }
        }

        private var dividers: some View {
            VStack(alignment: .leading, spacing: DokkTheme.Spacing.sm) {
                DokkDivider()
                HStack(spacing: DokkTheme.Spacing.sm) {
                    Text("Left")
                        .font(.dokkCaption)
                        .foregroundStyle(DokkTheme.Palette.textMuted)
                    DokkDivider(axis: .vertical)
                        .frame(height: DokkTheme.Spacing.xl)
                    Text("Right")
                        .font(.dokkCaption)
                        .foregroundStyle(DokkTheme.Palette.textMuted)
                }
            }
        }
    }
#endif
