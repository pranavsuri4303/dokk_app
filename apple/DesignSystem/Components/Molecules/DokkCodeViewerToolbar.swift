import SwiftUI

struct DokkCodeViewerToolbar: View {
    @Binding var findQuery: String
    let matchLabel: String
    let canStep: Bool
    let wrap: Bool
    let copied: Bool
    let onPrevious: () -> Void
    let onNext: () -> Void
    let onCopy: () -> Void
    let onToggleWrap: () -> Void

    var body: some View {
        HStack(spacing: DokkTheme.Spacing.sm) {
            HStack(spacing: DokkTheme.Spacing.xs) {
                DokkInput(
                    "Find in file",
                    text: $findQuery,
                    size: .xs,
                    accessibilityLabel: "Find in file"
                )
                .frame(maxWidth: DokkTheme.Layout.SignIn.buttonMaxWidth)
                Text(matchLabel)
                    .font(.dokkCaption)
                    .foregroundStyle(DokkTheme.Palette.onSurfaceMuted)
                    .monospacedDigit()
                    .accessibilityLabel(matchLabel.isEmpty ? "No find query" : matchLabel)
                iconButton(.chevronUp, label: "Previous match", disabled: !canStep, action: onPrevious)
                iconButton(.chevronDown, label: "Next match", disabled: !canStep, action: onNext)
            }
            Spacer(minLength: DokkTheme.Spacing.sm)
            HStack(spacing: DokkTheme.Spacing.xs) {
                iconButton(
                    .copy,
                    label: copied ? "Copied" : "Copy file",
                    disabled: false,
                    action: onCopy
                )
                iconButton(
                    .terminal,
                    label: "Toggle line wrap",
                    disabled: false,
                    action: onToggleWrap
                )
                .accessibilityAddTraits(wrap ? [.isSelected] : [])
            }
        }
        .padding(.horizontal, DokkTheme.Spacing.sm)
        .padding(.vertical, DokkTheme.Spacing.xs)
        .background(DokkTheme.Palette.codeSurface)
        .overlay(alignment: .bottom) {
            Rectangle()
                .fill(DokkTheme.Palette.surfaceContainerHigh)
                .frame(height: DokkTheme.BorderWidth.hairline)
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Code viewer tools")
    }

    private func iconButton(
        _ icon: DokkIconName,
        label: String,
        disabled: Bool,
        action: @escaping () -> Void
    ) -> some View {
        Button(action: action) {
            DokkIcon(
                icon,
                size: DokkTheme.IconSize.sm,
                color: DokkTheme.Palette.onCodeSurface
            )
            .frame(
                minWidth: DokkTheme.HitTarget.mac,
                minHeight: DokkTheme.HitTarget.mac
            )
        }
        .buttonStyle(.plain)
        .disabled(disabled)
        .opacity(disabled ? DokkTheme.Opacity.disabled : 1)
        .accessibilityLabel(label)
    }
}
