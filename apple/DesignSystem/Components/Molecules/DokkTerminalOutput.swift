import SwiftUI

struct DokkTerminalOutput: View {
    let lines: [[DokkTerminalAnsiSpan]]
    let empty: Bool
    let variant: DokkTerminalBlockVariant
    let cap: Int
    @Binding var expanded: Bool

    var body: some View {
        if empty {
            Text("No output")
                .font(codeFont)
                .foregroundStyle(DokkTheme.Palette.onSurfaceTertiary)
                .padding(.vertical, Component.TerminalBlock.outputPadY)
                .padding(.trailing, Component.TerminalBlock.outputPadX)
                .frame(maxWidth: .infinity, alignment: .leading)
        } else {
            ScrollView {
                VStack(alignment: .leading, spacing: DokkTheme.Spacing.none) {
                    ForEach(Array(visible.head.enumerated()), id: \.offset) { _, line in
                        ansiLine(line)
                    }
                    if visible.hidden > 0 {
                        Button(action: { expanded.toggle() }) {
                            Text(expanded ? "Collapse" : "… \(visible.hidden) more lines")
                                .font(codeFont)
                                .foregroundStyle(DokkTheme.Palette.onSurfaceTertiary)
                                .frame(maxWidth: .infinity, alignment: .leading)
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel(
                            expanded
                                ? "Collapse output" : "Expand \(visible.hidden) hidden lines"
                        )
                    }
                    ForEach(Array(visible.tail.enumerated()), id: \.offset) { _, line in
                        ansiLine(line)
                    }
                }
                .padding(.vertical, Component.TerminalBlock.outputPadY)
                .padding(.trailing, Component.TerminalBlock.outputPadX)
            }
            .frame(maxHeight: outputCap, alignment: .top)
        }
    }

    private var visible:
        (
            head: [[DokkTerminalAnsiSpan]], tail: [[DokkTerminalAnsiSpan]], hidden: Int
        )
    {
        let hidden = lines.count - cap
        let headCount = (cap + 1) / 2
        let capped = hidden > 0 && !expanded
        if !capped { return (lines, [], max(hidden, 0)) }
        return (Array(lines.prefix(headCount)), Array(lines.suffix(cap - headCount)), hidden)
    }

    private func ansiLine(_ spans: [DokkTerminalAnsiSpan]) -> some View {
        Text(attributed(spans))
            .font(codeFont)
            .foregroundStyle(DokkTheme.Palette.onCodeSurface)
            .opacity(spans.contains(where: \.dim) ? DokkTheme.Opacity.disabledStrong : 1)
            .frame(maxWidth: .infinity, minHeight: lineHeight, alignment: .leading)
            .modifier(DokkTerminalWrap(wrap: variant == .tool))
    }

    private func attributed(_ spans: [DokkTerminalAnsiSpan]) -> AttributedString {
        var result = AttributedString()
        for span in spans {
            var piece = AttributedString(span.text)
            var intent: InlinePresentationIntent = []
            if span.bold { intent.insert(.stronglyEmphasized) }
            if span.italic { intent.insert(.emphasized) }
            if !intent.isEmpty { piece.inlinePresentationIntent = intent }
            if span.underline { piece.underlineStyle = .single }
            if span.strike { piece.strikethroughStyle = .single }
            if let color = span.color { piece.foregroundColor = color }
            result.append(piece)
        }
        return result
    }

    private var codeFont: Font {
        variant == .tool ? .dokkCodeBlockSmall : .dokkCodeBlock
    }

    private var lineHeight: CGFloat {
        variant == .tool ? Component.TerminalCard.lineHeight : Component.TerminalBlock.lineHeight
    }

    private var outputCap: CGFloat? {
        variant == .tool ? Component.TerminalCard.outputMaxHeight : nil
    }
}
