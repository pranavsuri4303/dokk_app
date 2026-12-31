import SwiftUI

public struct DokkModelPicker: View {
    private let models: [DokkModelOption]
    private let selectedId: String
    private let placeholder: String
    private let isDisabled: Bool
    private let onSelect: (String) -> Void

    @State private var isOpen = false
    @State private var query = ""

    public init(
        models: [DokkModelOption],
        selectedId: String,
        placeholder: String = "Model",
        isDisabled: Bool = false,
        onSelect: @escaping (String) -> Void
    ) {
        self.models = models
        self.selectedId = selectedId
        self.placeholder = placeholder
        self.isDisabled = isDisabled
        self.onSelect = onSelect
    }

    public var body: some View {
        Button {
            isOpen = true
        } label: {
            trigger
        }
        .buttonStyle(.plain)
        .disabled(isDisabled)
        .opacity(isDisabled ? DokkTheme.Opacity.disabled : 1)
        .popover(isPresented: $isOpen) {
            DokkModelPickerPanel(
                models: models,
                selectedId: selectedId,
                query: $query
            ) { id in
                onSelect(id)
                isOpen = false
            }
        }
        .onChange(of: isOpen) { _, open in
            if !open { query = "" }
        }
        .accessibilityLabel("Model")
        .accessibilityValue(currentLabel)
    }

    private var currentLabel: String {
        models.first(where: { $0.id == selectedId })?.displayName ?? placeholder
    }

    private var trigger: some View {
        let spec = DokkControlSize.sm.spec
        return HStack(spacing: DokkTheme.Spacing.sm) {
            Text(currentLabel)
                .font(.dokkSubhead)
                .foregroundStyle(DokkTheme.Palette.onSurface)
                .lineLimit(1)
            DokkIcon(
                .chevronDown,
                size: Component.Menu.iconSize,
                color: DokkTheme.Palette.onSurfaceMuted
            )
        }
        .padding(.horizontal, spec.paddingX)
        .frame(minHeight: spec.height)
        .background(DokkTheme.Palette.surfaceContainer)
        .clipShape(
            RoundedRectangle(
                cornerRadius: DokkTheme.Radius.lg,
                style: ComponentTokenResolver.surfaceCornerStyle
            )
        )
        .overlay {
            RoundedRectangle(
                cornerRadius: DokkTheme.Radius.lg,
                style: ComponentTokenResolver.surfaceCornerStyle
            )
            .strokeBorder(
                ComponentColors.dialogBorder,
                lineWidth: DokkTheme.BorderWidth.hairline
            )
        }
    }
}
