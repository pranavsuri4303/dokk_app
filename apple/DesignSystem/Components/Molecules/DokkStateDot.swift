import SwiftUI

public enum DokkStateDotState: Sendable, Hashable {
    case done
    case warning
    case ongoing
    case error
    case idle
}

public struct DokkStateDot: View {
    private let state: DokkStateDotState

    public init(_ state: DokkStateDotState) {
        self.state = state
    }

    public var body: some View {
        Group {
            if state == .ongoing {
                ProgressView()
                    .controlSize(.small)
                    .tint(DokkTheme.Palette.onSurfaceTertiary)
                    .frame(
                        width: Component.StateDot.spinner,
                        height: Component.StateDot.spinner
                    )
            } else {
                Circle()
                    .fill(fill)
                    .frame(width: DokkTheme.Spacing.tight, height: DokkTheme.Spacing.tight)
                    .frame(width: Component.StateDot.dot, height: Component.StateDot.dot)
            }
        }
        .accessibilityHidden(true)
    }

    private var fill: Color {
        switch state {
        case .done: return DokkTheme.Palette.statusSuccessPrimary
        case .warning: return DokkTheme.Palette.statusWarnPrimary
        case .error: return DokkTheme.Palette.statusDangerPrimary
        case .idle, .ongoing: return DokkTheme.Palette.onSurfaceTertiary
        }
    }
}
