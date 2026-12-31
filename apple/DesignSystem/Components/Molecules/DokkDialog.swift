import SwiftUI

public struct DokkDialog<Content: View>: View {
    private let title: String
    private let description: String?
    private let onClose: () -> Void
    private let content: Content

    public init(
        title: String,
        description: String? = nil,
        onClose: @escaping () -> Void,
        @ViewBuilder content: () -> Content
    ) {
        self.title = title
        self.description = description
        self.onClose = onClose
        self.content = content()
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: Component.Dialog.gap) {
            header
            if let description, !description.isEmpty {
                Text(description)
                    .font(.dokkBody)
                    .foregroundStyle(DokkTheme.Palette.onSurface)
                    .padding(.horizontal, Component.Dialog.paddingX)
            }
            content
                .padding(.horizontal, Component.Dialog.paddingX)
        }
        .padding(.bottom, Component.Dialog.paddingBottom)
        .frame(maxWidth: Component.Dialog.maxWidth)
        .background(ComponentColors.dialogBg)
        .clipShape(
            RoundedRectangle(
                cornerRadius: ComponentTokenResolver.radius(Component.Dialog.radius),
                style: ComponentTokenResolver.surfaceCornerStyle
            )
        )
        .overlay {
            RoundedRectangle(
                cornerRadius: ComponentTokenResolver.radius(Component.Dialog.radius),
                style: ComponentTokenResolver.surfaceCornerStyle
            )
            .strokeBorder(
                ComponentColors.dialogBorder,
                lineWidth: DokkTheme.BorderWidth.hairline
            )
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel(title)
    }

    private var header: some View {
        HStack(alignment: .center, spacing: DokkTheme.Spacing.sm) {
            Text(title)
                .font(.dokkHeadline)
                .foregroundStyle(DokkTheme.Palette.onSurface)
            Spacer(minLength: DokkTheme.Spacing.sm)
            Button(action: onClose) {
                DokkIcon(
                    .x,
                    size: DokkTheme.IconSize.sm,
                    color: DokkTheme.Palette.onSurfaceSecondary
                )
                .frame(
                    width: Component.Dialog.closeSize,
                    height: Component.Dialog.closeSize
                )
            }
            .buttonStyle(.plain)
            .accessibilityLabel("Close")
        }
        .padding(.top, Component.Dialog.paddingTop)
        .padding(.horizontal, Component.Dialog.paddingX)
    }
}
