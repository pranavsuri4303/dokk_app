import SwiftUI

public struct DokkToolActivityRow<Expanded: View>: View {
    private let icon: DokkIconName
    private let title: String
    private let summary: String
    private let running: Bool
    private let failed: Bool
    private let stopped: Bool
    private let expandable: Bool
    private let accessibilityLabelText: String
    private let expanded: Expanded
    @State private var isExpanded = false
    @State private var isHovering = false

    public init(
        icon: DokkIconName = .wrench,
        title: String,
        summary: String = "",
        running: Bool = false,
        failed: Bool = false,
        stopped: Bool = false,
        expandable: Bool = true,
        accessibilityLabel: String,
        @ViewBuilder expanded: () -> Expanded
    ) {
        self.icon = icon
        self.title = title
        self.summary = summary
        self.running = running
        self.failed = failed
        self.stopped = stopped
        self.expandable = expandable
        self.accessibilityLabelText = accessibilityLabel
        self.expanded = expanded()
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: DokkTheme.Spacing.none) {
            header
            if isExpanded && expandable {
                expanded
                    .padding(.top, Component.ToolCallCard.detailMargin)
                    .padding(.leading, Component.ToolCallCard.detailMargin)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .accessibilityElement(children: .combine)
        .accessibilityLabel(accessibilityLabelText)
        .accessibilityAddTraits(expandable ? .isButton : [])
        .accessibilityValue(isExpanded ? "Expanded" : "Collapsed")
    }

    private var header: some View {
        Button(action: toggle) {
            HStack(spacing: DokkTheme.Spacing.none) {
                leading
                Text(title)
                    .font(.dokkRow)
                    .lineLimit(1)
                if !summary.isEmpty {
                    separator
                    Text(summary)
                        .font(.dokkRow)
                        .lineLimit(1)
                        .foregroundStyle(summaryInk)
                }
                Spacer(minLength: DokkTheme.Spacing.none)
                if running {
                    DokkStateDot(.ongoing)
                }
            }
            .foregroundStyle(rowInk)
            .frame(height: Component.ToolCallCard.rowHeight)
            .contentShape(Rectangle())
        }
        .buttonStyle(.plain)
        .disabled(!expandable)
        .onHover { isHovering = $0 }
    }

    private var leading: some View {
        ZStack {
            DokkIcon(
                isHovering && expandable ? .chevronRight : icon,
                size: Component.ToolCallCard.glyphSize,
                color: rowInk
            )
            .opacity(isHovering && expandable ? 0 : 1)
            if expandable {
                DokkIcon(
                    isExpanded ? .chevronDown : .chevronRight,
                    size: Component.ToolCallCard.glyphSize,
                    color: rowInk
                )
                .opacity(isHovering ? 1 : 0)
            }
        }
        .frame(
            width: Component.ChatProcess.leading,
            height: Component.ChatProcess.leading
        )
        .padding(.trailing, Component.ToolCallCard.leadingGap)
    }

    private var separator: some View {
        Circle()
            .fill(DokkTheme.Palette.onSurfaceMuted)
            .frame(
                width: Component.ToolCallCard.connectorSize,
                height: Component.ToolCallCard.connectorSize
            )
            .padding(.horizontal, Component.ToolCallCard.sepGap)
    }

    private var rowInk: Color {
        isHovering ? DokkTheme.Palette.onSurfaceSecondary : DokkTheme.Palette.onSurfaceTertiary
    }

    private var summaryInk: Color {
        if failed { return DokkTheme.Palette.statusDangerPrimary }
        if stopped { return DokkTheme.Palette.statusWarnPrimary }
        return rowInk
    }

    private func toggle() {
        guard expandable else { return }
        isExpanded.toggle()
    }
}

extension DokkToolActivityRow where Expanded == EmptyView {
    public init(
        icon: DokkIconName = .wrench,
        title: String,
        summary: String = "",
        running: Bool = false,
        failed: Bool = false,
        stopped: Bool = false,
        accessibilityLabel: String
    ) {
        self.init(
            icon: icon,
            title: title,
            summary: summary,
            running: running,
            failed: failed,
            stopped: stopped,
            expandable: false,
            accessibilityLabel: accessibilityLabel
        ) {
            EmptyView()
        }
    }
}
