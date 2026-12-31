import SwiftUI

public struct ChatProcessRowMolecule<Expanded: View>: View {
    private let icon: DokkIconName
    private let title: String
    private let summary: String
    private let running: Bool
    private let expandable: Bool
    private let accessibilityLabelText: String
    private let expanded: Expanded
    @State private var isExpanded = false
    @State private var isHovering = false

    public init(
        icon: DokkIconName,
        title: String,
        summary: String = "",
        running: Bool = false,
        expandable: Bool = true,
        accessibilityLabel: String,
        @ViewBuilder expanded: () -> Expanded
    ) {
        self.icon = icon
        self.title = title
        self.summary = summary
        self.running = running
        self.expandable = expandable
        self.accessibilityLabelText = accessibilityLabel
        self.expanded = expanded()
    }

    public var body: some View {
        VStack(alignment: .leading, spacing: DokkTheme.Spacing.none) {
            header
            if isExpanded && expandable {
                expanded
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
            HStack(spacing: Component.ChatProcess.leadingGap) {
                leading
                Text(title)
                    .font(.dokkRow)
                    .lineSpacing(
                        ChatFlowMetrics.extraLeading(
                            size: ChatFlowMetrics.secondarySize,
                            multiplier: DokkTheme.LineHeight.row
                        )
                    )
                if !summary.isEmpty {
                    summaryLabel
                }
                Spacer(minLength: DokkTheme.Spacing.none)
                if running {
                    ProgressView()
                        .controlSize(.small)
                }
            }
            .foregroundStyle(rowInk)
            .frame(height: Component.ChatProcess.rowHeight)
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
                size: Component.ChatProcess.glyph,
                color: rowInk
            )
            .opacity(isHovering && expandable ? 0 : 1)
            if expandable {
                DokkIcon(
                    isExpanded ? .chevronDown : .chevronRight,
                    size: Component.ChatProcess.glyph,
                    color: rowInk
                )
                .opacity(isHovering ? 1 : 0)
            }
        }
        .frame(
            width: Component.ChatProcess.leading,
            height: Component.ChatProcess.leading
        )
    }

    private var summaryLabel: some View {
        Text(summary)
            .font(.dokkSubhead)
            .lineSpacing(
                ChatFlowMetrics.extraLeading(
                    size: ChatFlowMetrics.secondarySize,
                    multiplier: DokkTheme.LineHeight.subhead
                )
            )
            .lineLimit(1)
            .mask(alignment: .leading) {
                if running {
                    HStack(spacing: DokkTheme.Spacing.none) {
                        Rectangle()
                        LinearGradient(
                            colors: [
                                DokkTheme.Palette.onSurface,
                                DokkTheme.Palette.onSurface.opacity(0),
                            ],
                            startPoint: .leading,
                            endPoint: .trailing
                        )
                        .frame(width: Component.ChatProcess.streamFade)
                    }
                } else {
                    Rectangle()
                }
            }
    }

    private var rowInk: Color {
        isHovering ? DokkTheme.Palette.onSurfaceSecondary : DokkTheme.Palette.onSurfaceTertiary
    }

    private func toggle() {
        guard expandable else { return }
        isExpanded.toggle()
    }
}

extension ChatProcessRowMolecule where Expanded == EmptyView {
    public init(
        icon: DokkIconName,
        title: String,
        summary: String = "",
        running: Bool = false,
        accessibilityLabel: String
    ) {
        self.init(
            icon: icon,
            title: title,
            summary: summary,
            running: running,
            expandable: false,
            accessibilityLabel: accessibilityLabel
        ) {
            EmptyView()
        }
    }
}
