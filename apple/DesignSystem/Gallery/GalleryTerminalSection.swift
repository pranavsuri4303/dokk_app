import SwiftUI

struct GalleryTerminalSection: View {
    var body: some View {
        GallerySection("Terminal") {
            VStack(alignment: .leading, spacing: DokkTheme.Spacing.none) {
                DokkTerminalBlock(command: "sleep 2", running: true)
                DokkTerminalBlock(
                    command: "npm test",
                    output: "PASS src/gallery.test.ts\n",
                    running: true
                )
                DokkTerminalBlock(
                    command: "git status --short",
                    cwd: "/Users/demo/dokk",
                    home: "/Users/demo",
                    output: " M apple/DesignSystem/Gallery/GalleryView.swift\n",
                    exitCode: 0
                )
                DokkTerminalBlock(
                    command: "false",
                    output: "command failed\n",
                    exitCode: 1
                )
                DokkTerminalBlock(
                    command: "sleep 30",
                    output: "terminated\n",
                    signal: "SIGTERM"
                )
                DokkTerminalBlock(command: "true", exitCode: 0)
                DokkTerminalBlock(
                    command: "seq 1 20",
                    output: cappedOutput,
                    exitCode: 0
                )
                DokkTerminalBlock(
                    command:
                        "python3 -c \"print('wrap this long tool-card command across the banner')\"",
                    output: "wrap this long tool-card command across the banner\n",
                    exitCode: 0,
                    maxLines: 16,
                    variant: .tool
                )
            }
            .frame(maxWidth: DokkTheme.Layout.Content.maxWidth, alignment: .leading)
        }
    }

    private var cappedOutput: String {
        (1...20).map { "line \($0)" }.joined(separator: "\n")
    }
}
