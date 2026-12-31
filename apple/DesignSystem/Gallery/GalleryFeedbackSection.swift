import SwiftUI

struct GalleryFeedbackSection: View {
    var body: some View {
        GallerySection("Feedback") {
            VStack(alignment: .leading, spacing: DokkTheme.Spacing.lg) {
                emptyStates
                spinners
                skeletons
                dividers
            }
        }
    }

    private var emptyStates: some View {
        HStack(alignment: .top, spacing: DokkTheme.Spacing.lg) {
            DokkEmptyState(
                icon: .chat,
                title: "No chats yet",
                message: "Start a conversation and it will appear here.",
                actionLabel: "New Chat",
                action: {}
            )
            .frame(maxWidth: DokkTheme.Layout.Content.maxWidth / 2, alignment: .leading)

            DokkEmptyState(
                icon: .search,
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

    private var skeletons: some View {
        VStack(alignment: .leading, spacing: DokkTheme.Spacing.sm) {
            DokkSkeleton()
            DokkSkeleton(
                width: DokkTheme.Layout.Sidebar.defaultWidth,
                height: DokkTheme.Spacing.lg
            )
            DokkSkeleton(height: DokkTheme.Density.RowHeight.comfortable)
        }
        .frame(maxWidth: DokkTheme.Layout.Content.maxWidth, alignment: .leading)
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
