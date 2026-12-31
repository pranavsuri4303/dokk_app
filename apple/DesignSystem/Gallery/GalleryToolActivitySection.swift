import SwiftUI

struct GalleryToolActivitySection: View {
    var body: some View {
        GallerySection("Tool activity & IN/OUT") {
            VStack(alignment: .leading, spacing: DokkTheme.Spacing.md) {
                rows
                DokkToolIoCard(
                    input: "{\"query\":\"design tokens\"}",
                    output: "design/tokens.json\ndesign/generated/tokens.css"
                )
            }
            .frame(maxWidth: DokkTheme.Layout.Content.maxWidth, alignment: .leading)
        }
    }

    private var rows: some View {
        VStack(alignment: .leading, spacing: DokkTheme.Spacing.xs) {
            DokkToolActivityRow(
                title: "search_docs",
                summary: "3 hits",
                accessibilityLabel: "Tool search_docs"
            )
            DokkToolActivityRow(
                title: "search_docs",
                summary: "running",
                running: true,
                accessibilityLabel: "Tool search_docs running"
            )
            DokkToolActivityRow(
                title: "write_file",
                summary: "permission denied",
                failed: true,
                accessibilityLabel: "Tool write_file failed"
            )
            DokkToolActivityRow(
                title: "shell",
                summary: "stopped",
                stopped: true,
                accessibilityLabel: "Tool shell stopped"
            )
            DokkToolActivityRow(
                title: "search_docs",
                summary: "3 hits",
                accessibilityLabel: "Tool search_docs with IN/OUT"
            ) {
                DokkToolIoCard(
                    input: "{\"query\":\"design tokens\"}",
                    output: "design/tokens.json"
                )
            }
        }
    }
}
