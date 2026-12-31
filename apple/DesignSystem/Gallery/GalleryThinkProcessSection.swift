import SwiftUI

struct GalleryThinkProcessSection: View {
    var body: some View {
        GallerySection("Think & process rows") {
            VStack(alignment: .leading, spacing: DokkTheme.Spacing.xs) {
                ChatThinkRowMolecule(
                    reasoning: "Check the token map, then restyle the bubble.",
                    running: true
                )
                ChatThinkRowMolecule(
                    reasoning:
                        "The user asked for gallery specimens.\nKeep each section small."
                )
                ChatProcessRowMolecule(
                    icon: .wrench,
                    title: "search_docs",
                    summary: "3 hits",
                    accessibilityLabel: "Tool search_docs"
                )
                ChatProcessRowMolecule(
                    icon: .fileText,
                    title: "tokens.json",
                    summary: "semantic.dark",
                    accessibilityLabel: "Citation tokens.json"
                )
                ChatProcessRowMolecule(
                    icon: .alert,
                    title: "Stream error",
                    summary: "Connection lost",
                    accessibilityLabel: "Stream error"
                )
                ChatProcessRowMolecule(
                    icon: .wrench,
                    title: "read_file",
                    summary: "docs/notes.md",
                    accessibilityLabel: "Tool read_file"
                ) {
                    Text("Gallery fixtures stay presentational.")
                        .font(.dokkSubhead)
                        .foregroundStyle(DokkTheme.Palette.onSurfaceTertiary)
                        .padding(.leading, Component.ChatProcess.thinkIndent)
                        .padding(.vertical, Component.ChatProcess.thinkBodyPadY)
                }
            }
            .frame(maxWidth: DokkTheme.Layout.Content.maxWidth, alignment: .leading)
        }
    }
}
