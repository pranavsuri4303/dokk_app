import SwiftUI

struct DokkTerminalBanner: View {
    let commandLines: [String]
    let cwd: String?
    let home: String?
    let statusText: String?
    let showsCopy: Bool
    let showsDot: Bool
    let runState: DokkStateDotState
    let runStateLabel: String
    let showsBody: Bool
    let variant: DokkTerminalBlockVariant
    let copied: Bool
    let onCopy: () -> Void

    var body: some View {
        HStack(alignment: .top, spacing: Component.TerminalBlock.bannerGap) {
            promptColumn
            if let statusText {
                DokkPill(
                    statusText,
                    foreground: DokkTheme.Palette.statusDangerPrimary,
                    height: lineHeight
                )
            }
            if showsCopy {
                Button(copied ? "Copied" : "Copy", action: onCopy)
                    .buttonStyle(.plain)
                    .font(.dokkSubhead)
                    .foregroundStyle(DokkTheme.Palette.onSurfaceSecondary)
                    .accessibilityLabel(copied ? "Copied" : "Copy output")
            }
        }
        .padding(.vertical, Component.TerminalBlock.bannerPadY)
        .padding(.trailing, Component.TerminalBlock.bannerPadX)
        .padding(.leading, Component.TerminalBlock.gutter)
        .frame(maxHeight: Component.TerminalBlock.bannerMaxHeight, alignment: .top)
        .padding(.leading, -Component.TerminalBlock.gutter)
        .overlay(alignment: .bottom) {
            if showsBody {
                Rectangle()
                    .fill(DokkTheme.Palette.surfaceContainerHigh)
                    .frame(height: DokkTheme.BorderWidth.hairline)
            }
        }
    }

    private var promptColumn: some View {
        VStack(alignment: .leading, spacing: DokkTheme.Spacing.none) {
            ForEach(Array(commandLines.enumerated()), id: \.offset) { index, line in
                HStack(alignment: .firstTextBaseline, spacing: Component.TerminalBlock.promptGap) {
                    Text(promptLabel(for: index))
                        .font(codeFont)
                        .foregroundStyle(DokkTheme.Palette.onSurfaceTertiary)
                    Text(line)
                        .font(codeFont)
                        .foregroundStyle(DokkTheme.Palette.onCodeSurface)
                        .frame(maxWidth: .infinity, alignment: .leading)
                        .modifier(DokkTerminalWrap(wrap: variant == .tool))
                }
                .frame(minHeight: lineHeight, alignment: .leading)
                .overlay(alignment: .leading) {
                    if index == 0 && showsDot {
                        DokkStateDot(runState)
                            .offset(x: dotOffset)
                            .accessibilityLabel(runStateLabel)
                    }
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private var codeFont: Font {
        variant == .tool ? .dokkCodeBlockSmall : .dokkCodeBlock
    }

    private var lineHeight: CGFloat {
        variant == .tool ? Component.TerminalCard.lineHeight : Component.TerminalBlock.lineHeight
    }

    private var dotOffset: CGFloat {
        -(Component.TerminalBlock.gutter - Component.TerminalBlock.dotInset)
    }

    private func promptLabel(for index: Int) -> String {
        if index > 0 || cwd == nil { return "$" }
        return Self.label(cwd: cwd ?? "", home: home)
    }

    private static func label(cwd: String, home: String?) -> String {
        let trimmed = cwd.trimmingCharacters(in: CharacterSet(charactersIn: "/\\"))
        if let home {
            let homeTrim = home.trimmingCharacters(in: CharacterSet(charactersIn: "/\\"))
            if trimmed == homeTrim { return "~" }
        }
        let segment = trimmed.split(whereSeparator: { $0 == "/" || $0 == "\\" }).last
        if let segment, !segment.isEmpty { return String(segment) }
        return cwd.isEmpty ? "$" : cwd
    }
}

struct DokkTerminalWrap: ViewModifier {
    let wrap: Bool

    func body(content: Content) -> some View {
        if wrap {
            content.fixedSize(horizontal: false, vertical: true)
        } else {
            content.lineLimit(1)
        }
    }
}
