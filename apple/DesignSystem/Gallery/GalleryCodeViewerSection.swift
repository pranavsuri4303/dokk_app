import SwiftUI

struct GalleryCodeViewerSection: View {
    var body: some View {
        GallerySection("Code viewer") {
            VStack(alignment: .leading, spacing: DokkTheme.Spacing.lg) {
                DokkCodeViewer(
                    lines: [
                        "func greet(_ name: String) {",
                        "    print(\"Hello, \\(name)\")",
                        "}",
                    ],
                    highlightLine: 2
                )
                .frame(minHeight: DokkTheme.Layout.Sidebar.minWidth)
                DokkCodeViewer(
                    lines: [
                        "diff --git a/README.md b/README.md",
                        "--- a/README.md",
                        "+++ b/README.md",
                        "@@ -1,2 +1,2 @@",
                        "-old line",
                        "+new line",
                    ],
                    diff: true,
                    eof: false,
                    onLoadMore: {}
                )
                .frame(minHeight: DokkTheme.Layout.Sidebar.minWidth)
            }
            .frame(maxWidth: DokkTheme.Layout.Content.maxWidth, alignment: .leading)
        }
    }
}
