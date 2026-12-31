import SwiftUI

struct DokkTerminalAnsiSpan: Equatable {
    var text: String
    var color: Color?
    var bold: Bool
    var italic: Bool
    var underline: Bool
    var strike: Bool
    var dim: Bool
}

enum DokkTerminalAnsi {
    static func lines(from text: String) -> [[DokkTerminalAnsiSpan]] {
        var rows: [[DokkTerminalAnsiSpan]] = [[]]
        var style = Style()
        var buffer = ""
        var index = text.startIndex
        while index < text.endIndex {
            let ch = text[index]
            if ch == "\u{1B}" {
                flush(&buffer, style: style, into: &rows)
                index = consumeEscape(text, from: index, style: &style)
                continue
            }
            if ch == "\n" {
                flush(&buffer, style: style, into: &rows)
                rows.append([])
                index = text.index(after: index)
                continue
            }
            if ch == "\r" {
                buffer = ""
                if !rows[rows.count - 1].isEmpty {
                    rows[rows.count - 1] = []
                }
                index = text.index(after: index)
                continue
            }
            buffer.append(ch)
            index = text.index(after: index)
        }
        flush(&buffer, style: style, into: &rows)
        if rows.count > 1, rows.last?.allSatisfy({ $0.text.isEmpty }) == true {
            rows.removeLast()
        }
        return rows
    }

    private struct Style {
        var color: Color?
        var bold = false
        var italic = false
        var underline = false
        var strike = false
        var dim = false
    }

    private static func flush(
        _ buffer: inout String,
        style: Style,
        into rows: inout [[DokkTerminalAnsiSpan]]
    ) {
        guard !buffer.isEmpty else { return }
        rows[rows.count - 1].append(
            DokkTerminalAnsiSpan(
                text: buffer,
                color: style.color,
                bold: style.bold,
                italic: style.italic,
                underline: style.underline,
                strike: style.strike,
                dim: style.dim
            )
        )
        buffer = ""
    }

    private static func consumeEscape(
        _ text: String,
        from start: String.Index,
        style: inout Style
    ) -> String.Index {
        var index = text.index(after: start)
        guard index < text.endIndex else { return index }
        if text[index] == "]" {
            index = text.index(after: index)
            while index < text.endIndex {
                let ch = text[index]
                index = text.index(after: index)
                if ch == "\u{07}" { break }
                if ch == "\u{1B}", index < text.endIndex, text[index] == "\\" {
                    index = text.index(after: index)
                    break
                }
            }
            return index
        }
        guard text[index] == "[" else {
            return text.index(after: index)
        }
        index = text.index(after: index)
        var params = ""
        while index < text.endIndex {
            let ch = text[index]
            index = text.index(after: index)
            if ch.isASCII, ch.isLetter || ch == "~" {
                if ch == "m" { applySGR(params, style: &style) }
                return index
            }
            params.append(ch)
        }
        return index
    }

    private static func applySGR(_ raw: String, style: inout Style) {
        let parts = raw.isEmpty ? ["0"] : raw.split(separator: ";", omittingEmptySubsequences: false)
        var i = 0
        let codes = parts.map { Int($0) ?? 0 }
        while i < codes.count {
            let code = codes[i]
            switch code {
            case 0:
                style = Style()
            case 1:
                style.bold = true
            case 2:
                style.dim = true
            case 3:
                style.italic = true
            case 4:
                style.underline = true
            case 9:
                style.strike = true
            case 22:
                style.bold = false
                style.dim = false
            case 23:
                style.italic = false
            case 24:
                style.underline = false
            case 29:
                style.strike = false
            case 39:
                style.color = nil
            case 30...37, 90...97:
                style.color = basicColor(code)
            case 38:
                i += skipExtended(codes, at: i)
            default:
                break
            }
            i += 1
        }
    }

    private static func skipExtended(_ codes: [Int], at index: Int) -> Int {
        guard index + 1 < codes.count else { return 0 }
        if codes[index + 1] == 5 { return 2 }
        if codes[index + 1] == 2 { return 4 }
        return 0
    }

    private static func basicColor(_ code: Int) -> Color {
        switch code {
        case 30, 97: return DokkTheme.Palette.onSurface
        case 31, 91: return DokkTheme.Palette.statusDangerPrimary
        case 32, 92: return DokkTheme.Palette.statusSuccessPrimary
        case 33, 93: return DokkTheme.Palette.statusWarnPrimary
        case 34, 35, 36, 94, 95, 96: return DokkTheme.Palette.accent
        case 37, 90: return DokkTheme.Palette.onSurfaceTertiary
        default: return DokkTheme.Palette.onCodeSurface
        }
    }
}
