import SwiftUI

enum ComponentTokenResolver {
    static func radius(_ name: String) -> CGFloat {
        switch name {
        case "sm": return DokkTheme.Radius.sm
        case "md": return DokkTheme.Radius.md
        case "lg": return DokkTheme.Radius.lg
        case "xl": return DokkTheme.Radius.xl
        case "xxl": return DokkTheme.Radius.xxl
        case "panel": return DokkTheme.Radius.panel
        case "pill": return DokkTheme.Radius.pill
        default: return DokkTheme.Radius.md
        }
    }

    static func borderWidth(_ name: String) -> CGFloat {
        switch name {
        case "hairline": return DokkTheme.BorderWidth.hairline
        case "thin": return DokkTheme.BorderWidth.thin
        case "normal": return DokkTheme.BorderWidth.normal
        case "thick": return DokkTheme.BorderWidth.thick
        case "focusRing": return DokkTheme.BorderWidth.focusRing
        default: return DokkTheme.BorderWidth.hairline
        }
    }

    static func font(_ name: String) -> Font {
        switch name {
        case "body": return .dokkBody
        case "bodyStrong": return .dokkBodyStrong
        case "caption": return .dokkCaption
        case "small": return .dokkSmall
        case "headline": return .dokkHeadline
        case "title": return .dokkTitle
        case "display": return .dokkDisplay
        case "largeTitle": return .dokkLargeTitle
        case "code": return .dokkCode
        case "markdownBase": return .dokkMarkdownBase
        case "subhead": return .dokkSubhead
        case "row": return .dokkRow
        case "codeBlock": return .dokkCodeBlock
        case "codeBlockSmall": return .dokkCodeBlockSmall
        case "badge": return .dokkBadge
        case "callout": return .dokkCallout
        default: return .dokkBody
        }
    }

    static func cornerStyle(_ name: String) -> RoundedCornerStyle {
        name == DokkTheme.CornerShape.round ? .circular : .continuous
    }

    static var surfaceCornerStyle: RoundedCornerStyle { .continuous }
}
