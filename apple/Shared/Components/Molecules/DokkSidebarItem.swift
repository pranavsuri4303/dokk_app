import SwiftUI

public struct DokkSidebarItem: View {
    private let title: String
    private let systemImage: String
    private let isSelected: Bool
    private let isCompact: Bool
    private let badge: String?
    private let action: () -> Void
    #if DEBUG
        @Environment(\.dokkSidebarItemGalleryHovering) private var galleryHovering
    #endif

    @State private var isHovering = false

    public init(
        _ title: String,
        systemImage: String,
        isSelected: Bool = false,
        isCompact: Bool = false,
        badge: String? = nil,
        action: @escaping () -> Void
    ) {
        self.title = title
        self.systemImage = systemImage
        self.isSelected = isSelected
        self.isCompact = isCompact
        self.badge = badge
        self.action = action
    }

    private var effectiveHovering: Bool {
        #if DEBUG
            if galleryHovering { return true }
        #endif
        return isHovering
    }

    public var body: some View {
        Button(action: action) {
            HStack(spacing: DokkTheme.Spacing.sm) {
                Image(systemName: systemImage)
                    .font(.dokkBody)
                    .frame(
                        width: DokkTheme.IconSize.md,
                        height: DokkTheme.IconSize.md
                    )

                if !isCompact {
                    Text(title)
                        .font(.dokkBody)
                        .lineLimit(1)

                    Spacer(minLength: DokkTheme.Spacing.xs)

                    if let badge {
                        DokkBadge(badge, variant: .neutral)
                    }
                }
            }
            .padding(.horizontal, Component.SidebarItem.paddingX)
            .frame(height: Component.SidebarItem.height)
            .frame(
                maxWidth: isCompact ? nil : .infinity,
                alignment: isCompact ? .center : .leading
            )
            .foregroundStyle(foregroundColor)
            .background(backgroundColor)
            .clipShape(
                RoundedRectangle(
                    cornerRadius: ComponentTokenResolver.radius(Component.SidebarItem.radius),
                    style: .continuous
                )
            )
        }
        .buttonStyle(.plain)
        .accessibilityLabel(isSelected ? "\(title), selected" : title)
        .accessibilityAddTraits(isSelected ? .isSelected : [])
        #if os(macOS)
            .onHover { hovering in isHovering = hovering }
        #endif
    }

    private var foregroundColor: Color {
        if isSelected {
            return ComponentColors.sidebarItemFg
        }
        return effectiveHovering
            ? ComponentColors.sidebarItemFg
            : ComponentColors.sidebarItemFgMuted
    }

    private var backgroundColor: Color {
        if isSelected { return ComponentColors.sidebarItemActiveBg }
        if effectiveHovering { return ComponentColors.sidebarItemHoverBg }
        return .clear
    }
}
