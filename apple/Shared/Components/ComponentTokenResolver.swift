import SwiftUI

/// Resolves string-named tokens from Component anatomy specs into concrete values.
/// Not a public component — excluded from the atomicity gate.
enum ComponentTokenResolver {
    static func radius(_ name: String) -> CGFloat {
        switch name {
        case "sm": return DokkTheme.Radius.sm
        case "md": return DokkTheme.Radius.md
        case "lg": return DokkTheme.Radius.lg
        case "xl": return DokkTheme.Radius.xl
        case "pill": return DokkTheme.Radius.pill
        default: return DokkTheme.Radius.md
        }
    }

    static func borderWidth(_ name: String) -> CGFloat {
        switch name {
        case "thin": return DokkTheme.BorderWidth.thin
        case "normal": return DokkTheme.BorderWidth.normal
        case "thick": return DokkTheme.BorderWidth.thick
        default: return DokkTheme.BorderWidth.thin
        }
    }

    static func font(_ name: String) -> Font {
        switch name {
        case "body": return .dokkBody
        case "bodyStrong": return .dokkBodyStrong
        case "caption": return .dokkCaption
        case "headline": return .dokkHeadline
        case "title": return .dokkTitle
        case "display": return .dokkDisplay
        case "largeTitle": return .dokkLargeTitle
        case "code": return .dokkCode
        default: return .dokkBody
        }
    }
}
