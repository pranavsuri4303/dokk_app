import SwiftUI

struct GalleryApprovalSection: View {
    var body: some View {
        GallerySection("Approval") {
            VStack(alignment: .leading, spacing: DokkTheme.Spacing.md) {
                DokkApprovalCard(
                    toolName: "shell",
                    subject: "git status --short",
                    onAllow: {},
                    onReject: {}
                )
                DokkApprovalCard(
                    toolName: "write_file",
                    subject: "docs/notes.md",
                    isBusy: true,
                    onAllow: {},
                    onReject: {}
                )
                DokkApprovalCard(
                    toolName: "shell",
                    onAllow: {},
                    onReject: {}
                )
            }
            .frame(maxWidth: DokkTheme.Layout.Content.maxWidth, alignment: .leading)
        }
    }
}
