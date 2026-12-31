import SwiftUI

public struct DokkSearchField: View {
    @Binding private var query: String
    private let placeholder: String
    private let isDisabled: Bool

    @FocusState private var isFocused: Bool

    public init(
        query: Binding<String>,
        placeholder: String = "Search\u{2026}",
        isDisabled: Bool = false
    ) {
        self._query = query
        self.placeholder = placeholder
        self.isDisabled = isDisabled
    }

    private var cornerRadius: CGFloat {
        ComponentTokenResolver.radius(Component.Input.radius)
    }

    public var body: some View {
        HStack(spacing: DokkTheme.Spacing.tight) {
            DokkIcon(
                .search,
                size: DokkTheme.IconSize.sm,
                color: isFocused
                    ? ComponentColors.inputFocusBorder
                    : ComponentColors.inputPlaceholderFg
            )

            TextField(placeholder, text: $query)
                .textFieldStyle(.plain)
                .font(ComponentTokenResolver.font(Component.Input.font))
                .foregroundStyle(ComponentColors.inputFg)
                .focused($isFocused)
                .disabled(isDisabled)
                .accessibilityLabel("Search chats")

            if !query.isEmpty {
                Button {
                    query = ""
                } label: {
                    DokkIcon(
                        .circleX,
                        size: DokkTheme.IconSize.sm,
                        color: ComponentColors.inputPlaceholderFg
                    )
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Clear search")
                #if os(iOS)
                    .frame(minWidth: DokkTheme.HitTarget.apple, minHeight: DokkTheme.HitTarget.apple)
                #else
                    .frame(minWidth: DokkTheme.HitTarget.mac, minHeight: DokkTheme.HitTarget.mac)
                #endif
            }
        }
        .padding(.horizontal, Component.Input.paddingX)
        .frame(minHeight: Component.Input.height)
        .opacity(isDisabled ? DokkTheme.Opacity.disabled : 1)
        .background(ComponentColors.inputBg)
        .clipShape(
            RoundedRectangle(
                cornerRadius: cornerRadius,
                style: ComponentTokenResolver.surfaceCornerStyle
            )
        )
        .overlay {
            RoundedRectangle(
                cornerRadius: cornerRadius,
                style: ComponentTokenResolver.surfaceCornerStyle
            )
            .strokeBorder(
                isFocused
                    ? ComponentColors.inputFocusBorder
                    : ComponentColors.inputBorder,
                lineWidth: ComponentTokenResolver.borderWidth(Component.Input.border)
            )
        }
        .dokkFocusRing(isFocused, cornerRadius: cornerRadius)
        .animation(.dokkGentle, value: isFocused)
    }
}
