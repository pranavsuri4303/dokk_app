import SwiftUI

struct DokkCodeViewerLine: View {
    let number: Int
    let text: String
    let kind: DokkCodeLineKind
    let wrap: Bool
    let findQuery: String
    let isFindActive: Bool
    let isHighlighted: Bool

    var body: some View {
        HStack(alignment: .top, spacing: DokkTheme.Spacing.sm) {
            Text("\(number)")
                .font(.dokkCode)
                .foregroundStyle(DokkTheme.Palette.onSurfaceMuted)
                .frame(
                    width: Component.CodeViewer.lineNumberWidth,
                    alignment: .trailing
                )
                .accessibilityHidden(true)
            highlightedText
                .font(.dokkCode)
                .foregroundStyle(foreground)
                .italic(kind == .meta)
                .textSelection(.enabled)
                .frame(maxWidth: .infinity, alignment: .leading)
                .lineLimit(wrap ? nil : 1)
        }
        .padding(.horizontal, DokkTheme.Spacing.sm)
        .padding(.vertical, DokkTheme.Spacing.xs)
        .background(background)
        .overlay {
            if isFindActive {
                Rectangle()
                    .strokeBorder(
                        ComponentColors.codeFindMarkFg,
                        lineWidth: DokkTheme.BorderWidth.hairline
                    )
            } else if isHighlighted {
                Rectangle()
                    .fill(DokkTheme.Palette.accent)
                    .frame(width: DokkTheme.BorderWidth.thick)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
        }
        .accessibilityElement(children: .combine)
        .accessibilityLabel("Line \(number)")
        .accessibilityValue(text)
    }

    private var foreground: Color {
        kind == .meta
            ? DokkTheme.Palette.onSurfaceMuted
            : DokkTheme.Palette.onCodeSurface
    }

    private var background: Color {
        if isHighlighted { return ComponentColors.sidebarItemActiveBg }
        switch kind {
        case .add: return ComponentColors.codeDiffAddBg
        case .del: return ComponentColors.codeDiffDelBg
        case .plain, .meta: return DokkTheme.Palette.codeSurface
        }
    }

    private var highlightedText: Text {
        let needle = findQuery.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !needle.isEmpty else { return Text(text) }
        var attributed = AttributedString()
        for part in parts {
            var run = AttributedString(part.text)
            if part.match {
                run.foregroundColor = ComponentColors.codeFindMarkFg
                run.backgroundColor = ComponentColors.codeFindMarkBg
            }
            attributed.append(run)
        }
        return Text(attributed)
    }

    private var parts: [(text: String, match: Bool)] {
        let needle = findQuery.lowercased()
        let haystack = text.lowercased()
        var result: [(String, Bool)] = []
        var cursor = text.startIndex
        var search = haystack.startIndex
        while let range = haystack.range(of: needle, range: search..<haystack.endIndex) {
            let start = text.index(
                text.startIndex,
                offsetBy: haystack.distance(from: haystack.startIndex, to: range.lowerBound)
            )
            let end = text.index(
                text.startIndex,
                offsetBy: haystack.distance(from: haystack.startIndex, to: range.upperBound)
            )
            if cursor < start {
                result.append((String(text[cursor..<start]), false))
            }
            result.append((String(text[start..<end]), true))
            cursor = end
            search = range.upperBound
        }
        if cursor < text.endIndex {
            result.append((String(text[cursor...]), false))
        }
        return result.isEmpty ? [(text, false)] : result
    }
}
