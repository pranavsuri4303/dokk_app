import SwiftUI

public struct DokkToolIoCard: View {
    private let input: String
    private let output: String

    public init(input: String, output: String) {
        self.input = input
        self.output = output
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: DokkTheme.Spacing.none) {
            section(label: "IN", text: input)
            Rectangle()
                .fill(DokkTheme.Palette.surfaceContainerHigh)
                .frame(height: DokkTheme.BorderWidth.hairline)
            section(label: "OUT", text: output)
        }
        .background(DokkTheme.Palette.codeSurface)
        .clipShape(cardShape)
        .overlay {
            cardShape.strokeBorder(
                DokkTheme.Palette.outlineVariant,
                lineWidth: DokkTheme.BorderWidth.hairline
            )
        }
    }

    private var cardShape: RoundedRectangle {
        RoundedRectangle(
            cornerRadius: ComponentTokenResolver.radius(Component.ToolCallCard.detailRadius),
            style: ComponentTokenResolver.surfaceCornerStyle
        )
    }

    private func section(label: String, text: String) -> some View {
        HStack(alignment: .top, spacing: Component.ToolCallCard.ioColumnGap) {
            Text(label)
                .font(.dokkCodeBlockSmall)
                .foregroundStyle(DokkTheme.Palette.onSurfaceMuted)
            Text(text)
                .font(.dokkCodeBlockSmall)
                .foregroundStyle(DokkTheme.Palette.onCodeSurface)
                .frame(maxWidth: .infinity, alignment: .leading)
                .textSelection(.enabled)
        }
        .padding(.horizontal, Component.ToolCallCard.ioPaddingX)
        .padding(.vertical, Component.ToolCallCard.ioPaddingY)
        .frame(maxHeight: Component.ToolCallCard.ioSectionMaxHeight, alignment: .top)
    }
}
