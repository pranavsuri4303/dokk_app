import SwiftUI

public struct ChatThinkRowMolecule: View {
    private let reasoning: String
    private let running: Bool

    public init(reasoning: String, running: Bool = false) {
        self.reasoning = reasoning
        self.running = running
    }

    public var body: some View {
        ChatProcessRowMolecule(
            icon: .sparkles,
            title: "Think",
            summary: summary,
            running: running,
            expandable: !reasoning.isEmpty,
            accessibilityLabel: "Think"
        ) {
            Text(reasoning)
                .font(.dokkSubhead)
                .lineSpacing(
                    ChatFlowMetrics.extraLeading(
                        size: ChatFlowMetrics.secondarySize,
                        multiplier: DokkTheme.LineHeight.subhead
                    )
                )
                .foregroundStyle(DokkTheme.Palette.onSurfaceTertiary)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(.leading, Component.ChatProcess.thinkIndent)
                .padding(.vertical, Component.ChatProcess.thinkBodyPadY)
        }
    }

    private var summary: String {
        let trimmed = reasoning.trimmingCharacters(in: .whitespacesAndNewlines)
        guard let line = trimmed.split(separator: "\n", omittingEmptySubsequences: true).first
        else { return "" }
        return String(line).replacingOccurrences(of: "**", with: "")
    }
}
