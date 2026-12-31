import SwiftUI

public enum ChatFlowMetrics {
    public static var transcriptPadX: CGFloat {
        DokkTheme.Layout.Composer.sideClearance + DokkTheme.Spacing.lg
    }

    public static var bodySize: CGFloat { DokkTheme.Spacing.mdPlus }

    public static var secondarySize: CGFloat { Component.SidebarTerminal.chromeFont }

    public static func extraLeading(size: CGFloat, multiplier: CGFloat) -> CGFloat {
        max(DokkTheme.Spacing.none, size * multiplier - size)
    }

    public static func contentWidth(column: CGFloat) -> CGFloat {
        let available = max(DokkTheme.Spacing.none, column - transcriptPadX * 2)
        let raw = column * DokkTheme.Layout.Content.widthRatio
        let clamped = min(
            DokkTheme.Layout.Content.maxWidth,
            max(DokkTheme.Layout.Content.minWidth, raw)
        )
        return min(clamped, available)
    }

    public static func composerWidth(column: CGFloat) -> CGFloat {
        let available = max(
            DokkTheme.Spacing.none,
            column - DokkTheme.Layout.Composer.sideClearance * 2
        )
        return min(contentWidth(column: column) + DokkTheme.Layout.Composer.cardExtra, available)
    }

    public static func bubbleMaxWidth(column: CGFloat) -> CGFloat {
        let ratio = Component.ChatBubble.maxWidthRatio
        let cap = Component.ChatBubble.maxWidthCap
        let ratioWidth = max(
            column * ratio,
            DokkTheme.Layout.Content.minWidth * ratio
        )
        return min(ratioWidth, column * cap)
    }
}
