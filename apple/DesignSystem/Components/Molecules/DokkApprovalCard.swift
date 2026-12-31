import SwiftUI

public struct DokkApprovalCard: View {
    private let toolName: String
    private let subject: String?
    private let isBusy: Bool
    private let onAllow: () -> Void
    private let onReject: () -> Void

    public init(
        toolName: String,
        subject: String? = nil,
        isBusy: Bool = false,
        onAllow: @escaping () -> Void,
        onReject: @escaping () -> Void
    ) {
        self.toolName = toolName
        self.subject = subject
        self.isBusy = isBusy
        self.onAllow = onAllow
        self.onReject = onReject
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: DokkTheme.Spacing.none) {
            strip
            bodyContent
            actions
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(ComponentColors.inputBg)
        .clipShape(cardShape)
        .overlay {
            cardShape.strokeBorder(
                DokkTheme.Palette.statusWarnPrimary,
                lineWidth: Component.ApprovalCard.borderWidth
            )
        }
        .accessibilityElement(children: .contain)
        .accessibilityLabel("Approval required")
    }

    private var cardShape: RoundedRectangle {
        RoundedRectangle(
            cornerRadius: ComponentTokenResolver.radius(Component.ApprovalCard.radius),
            style: ComponentTokenResolver.surfaceCornerStyle
        )
    }

    private var strip: some View {
        HStack(spacing: DokkTheme.Spacing.sm) {
            DokkStateDot(.warning)
            Text("Approval needed")
                .font(.dokkSubhead)
                .lineSpacing(stripLeading)
                .foregroundStyle(DokkTheme.Palette.statusWarnPrimary)
        }
        .padding(.horizontal, Component.ApprovalCard.stripPaddingX)
        .padding(.vertical, Component.ApprovalCard.stripPaddingY)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(DokkTheme.Palette.statusWarn)
    }

    private var bodyContent: some View {
        VStack(alignment: .leading, spacing: DokkTheme.Spacing.tight) {
            Text(toolName)
                .font(.dokkCallout)
                .lineSpacing(headlineLeading)
                .foregroundStyle(DokkTheme.Palette.onSurface)
                .frame(minHeight: Component.ChatProcess.rowHeight, alignment: .leading)
            if let subject, !subject.isEmpty {
                Text(subject)
                    .font(.dokkCode)
                    .foregroundStyle(DokkTheme.Palette.onSurfaceTertiary)
                    .textSelection(.enabled)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
        .padding(.horizontal, Component.ApprovalCard.stripPaddingX)
        .padding(.top, DokkTheme.Spacing.md)
        .frame(
            maxWidth: .infinity,
            maxHeight: DokkTheme.Layout.Composer.textMaxHeight,
            alignment: .leading
        )
    }

    private var actions: some View {
        HStack(spacing: DokkTheme.Spacing.sm) {
            Spacer(minLength: DokkTheme.Spacing.none)
            DokkButton(
                "Reject",
                variant: .secondary,
                isDisabled: isBusy,
                shortcut: .escape,
                action: onReject
            )
            DokkButton(
                "Allow once",
                variant: .primary,
                isDisabled: isBusy,
                isLoading: isBusy,
                shortcut: .return,
                action: onAllow
            )
        }
        .padding(.horizontal, Component.ApprovalCard.stripPaddingX)
        .padding(.vertical, DokkTheme.Spacing.mdPlus)
    }

    private var stripLeading: CGFloat {
        ChatFlowMetrics.extraLeading(
            size: Component.SidebarTerminal.chromeFont,
            multiplier: DokkTheme.LineHeight.subheadTight
        )
    }

    private var headlineLeading: CGFloat {
        ChatFlowMetrics.extraLeading(
            size: Component.ChatProcess.rowHeight / DokkTheme.LineHeight.callout,
            multiplier: DokkTheme.LineHeight.callout
        )
    }
}
