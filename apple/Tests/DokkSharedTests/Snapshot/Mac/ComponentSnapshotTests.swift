#if os(macOS) && canImport(SnapshotTesting)
    import SwiftUI
    import Testing

    @testable import DokkShared

    @Suite("Component snapshots", .tags(.snapshot))
    struct ComponentSnapshotTests {
        private static let canvasWidth = DokkTheme.Layout.Content.maxWidth
        private static let rowHeight = DokkTheme.Spacing.xxl * 7

        @Test @MainActor
        func button_allVariantsAndStates() {
            let view = VStack(alignment: .leading, spacing: DokkTheme.Spacing.sm) {
                ForEach(DokkButtonVariant.allCases, id: \.self) { variant in
                    HStack(spacing: DokkTheme.Spacing.sm) {
                        DokkButton("Default", variant: variant) {}
                        DokkButton("Hover", variant: variant) {}
                            .environment(\.dokkButtonGalleryState, .hover)
                        DokkButton("Pressed", variant: variant) {}
                            .environment(\.dokkButtonGalleryState, .pressed)
                        DokkButton("Loading", variant: variant, isLoading: true) {}
                        DokkButton("Disabled", variant: variant, isDisabled: true) {}
                    }
                }
            }
            .padding(DokkTheme.Spacing.lg)
            .background(DokkTheme.Palette.background)

            assertViewSnapshot(
                view,
                size: CGSize(width: Self.canvasWidth, height: Self.rowHeight),
                named: "matrix")
        }

        @Test @MainActor
        func input_allStates() {
            let view = VStack(alignment: .leading, spacing: DokkTheme.Spacing.md) {
                DokkInput("Placeholder", text: .constant(""))
                DokkInput("Focused input", text: .constant("Focused input"))
                    .environment(\.dokkInputGalleryFocus, true)
                DokkInput("Invalid input", text: .constant("Invalid value"), isInvalid: true)
                DokkInput("Disabled input", text: .constant("Disabled"), isDisabled: true)
            }
            .padding(DokkTheme.Spacing.lg)
            .background(DokkTheme.Palette.background)

            assertViewSnapshot(
                view,
                size: CGSize(width: Self.canvasWidth, height: Self.rowHeight),
                named: "states")
        }

        @Test @MainActor
        func badge_allVariants() {
            let view = HStack(spacing: DokkTheme.Spacing.sm) {
                DokkBadge("Neutral", variant: .neutral)
                DokkBadge("Accent", variant: .accent)
                DokkBadge("Success", variant: .success)
                DokkBadge("Warning", variant: .warning)
                DokkBadge("Error", variant: .error)
            }
            .padding(DokkTheme.Spacing.lg)
            .background(DokkTheme.Palette.background)
            .frame(maxWidth: .infinity, alignment: .leading)

            assertViewSnapshot(
                view,
                size: CGSize(
                    width: Self.canvasWidth,
                    height: DokkTheme.Spacing.xxl * 3),
                named: "variants")
        }

        @Test @MainActor
        func avatar_defaultAndOnline() {
            let view = HStack(spacing: DokkTheme.Spacing.sm) {
                DokkAvatar(initials: "DK")
                DokkAvatar(initials: "DK", isOnline: true)
                DokkAvatar(initials: "AB", size: DokkTheme.IconSize.xl)
                DokkAvatar(initials: "CD", size: DokkTheme.IconSize.xl, isOnline: true)
            }
            .padding(DokkTheme.Spacing.lg)
            .background(DokkTheme.Palette.background)
            .frame(maxWidth: .infinity, alignment: .leading)

            assertViewSnapshot(
                view,
                size: CGSize(
                    width: Self.canvasWidth,
                    height: DokkTheme.Spacing.xxl * 4),
                named: "variants")
        }

        @Test @MainActor
        func card_default() {
            let view = DokkCard {
                VStack(alignment: .leading, spacing: DokkTheme.Spacing.xs) {
                    Text("Card title")
                        .font(.dokkHeadline)
                        .foregroundStyle(DokkTheme.Palette.text)
                    Text("Supporting copy inside a token-styled card container.")
                        .font(.dokkBody)
                        .foregroundStyle(DokkTheme.Palette.textSecondary)
                }
                .frame(maxWidth: .infinity, alignment: .leading)
            }
            .padding(DokkTheme.Spacing.lg)
            .background(DokkTheme.Palette.background)

            assertViewSnapshot(
                view,
                size: CGSize(
                    width: Self.canvasWidth,
                    height: DokkTheme.Spacing.xxl * 6),
                named: "default")
        }

        @Test @MainActor
        func sidebarItem_allStates() {
            let view = VStack(alignment: .leading, spacing: DokkTheme.Spacing.xs) {
                DokkSidebarItem("Default", systemImage: "bubble.left") {}
                DokkSidebarItem("Hover", systemImage: "bubble.left") {}
                    .environment(\.dokkSidebarItemGalleryHovering, true)
                DokkSidebarItem("Selected", systemImage: "bubble.left", isSelected: true) {}
                DokkSidebarItem("With badge", systemImage: "bubble.left", badge: "3") {}
                DokkSidebarItem("Compact", systemImage: "bubble.left", isCompact: true) {}
            }
            .padding(DokkTheme.Spacing.lg)
            .background(DokkTheme.Palette.background)
            .frame(width: DokkTheme.Layout.Sidebar.defaultWidth + DokkTheme.Spacing.xxl)

            assertViewSnapshot(
                view,
                size: CGSize(
                    width: DokkTheme.Layout.Sidebar.defaultWidth + DokkTheme.Spacing.xxl,
                    height: DokkTheme.Spacing.xxl * 10),
                named: "states")
        }

        @Test @MainActor
        func chatBubble_userAssistantStreaming() {
            let view = VStack(alignment: .leading, spacing: DokkTheme.Spacing.sm) {
                ChatBubbleMolecule(role: .user, content: "How does the design gallery look?")
                ChatBubbleMolecule(
                    role: .assistant,
                    content: "Every component renders from DokkTheme tokens.")
                ChatBubbleMolecule(
                    role: .assistant,
                    content: "Streaming reply\u{2026}",
                    isComplete: false)
            }
            .padding(DokkTheme.Spacing.lg)
            .background(DokkTheme.Palette.background)

            assertViewSnapshot(
                view,
                size: CGSize(width: Self.canvasWidth, height: Self.rowHeight),
                named: "states")
        }

        @Test @MainActor
        func emptyState_withAndWithoutAction() {
            let view = HStack(alignment: .top, spacing: DokkTheme.Spacing.lg) {
                DokkEmptyState(
                    systemImage: "bubble.left.and.bubble.right",
                    title: "No chats yet",
                    message: "Start a conversation and it will appear here.",
                    actionLabel: "New Chat",
                    action: {})
                DokkEmptyState(
                    systemImage: "magnifyingglass",
                    title: "No matching chats",
                    message: "Try a different search.")
            }
            .padding(DokkTheme.Spacing.lg)
            .background(DokkTheme.Palette.background)

            assertViewSnapshot(
                view,
                size: CGSize(width: Self.canvasWidth, height: Self.rowHeight),
                named: "variants")
        }

        @Test @MainActor
        func spinner_plainAndLabeled() {
            let view = HStack(spacing: DokkTheme.Spacing.xl) {
                DokkSpinner()
                DokkSpinner("Loading\u{2026}")
            }
            .padding(DokkTheme.Spacing.lg)
            .background(DokkTheme.Palette.background)
            .frame(maxWidth: .infinity, alignment: .leading)

            assertViewSnapshot(
                view,
                size: CGSize(
                    width: Self.canvasWidth,
                    height: DokkTheme.Spacing.xxl * 4),
                named: "variants")
        }

        @Test @MainActor
        func divider_horizontalAndVertical() {
            let view = VStack(alignment: .leading, spacing: DokkTheme.Spacing.sm) {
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
            .padding(DokkTheme.Spacing.lg)
            .background(DokkTheme.Palette.background)

            assertViewSnapshot(
                view,
                size: CGSize(
                    width: DokkTheme.Layout.Sidebar.defaultWidth * 2,
                    height: DokkTheme.Spacing.xxl * 4),
                named: "axes")
        }
    }
#endif
