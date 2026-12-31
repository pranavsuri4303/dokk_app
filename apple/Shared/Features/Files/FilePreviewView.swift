import DokkCore
import DokkDesignSystem
import SwiftUI

#if canImport(UIKit)
    import UIKit
#elseif canImport(AppKit)
    import AppKit
#endif

/// Preview for a single workspace file. Renders Markdown, source code (monospaced
/// with paging/load-more), images, and PDFs; shows a distinct error/retry state.
public struct FilePreviewView: View {
    @State private var model: WorkspaceFilePreviewModel
    private let path: String

    public init(workspaceId: String, path: String, bridge: any DokkBridgeProtocol) {
        self.path = path
        _model = State(
            wrappedValue: WorkspaceFilePreviewModel(
                workspaceId: workspaceId, path: path, bridge: bridge))
    }

    public var body: some View {
        content
            .navigationTitle(path)
            .task { await model.load() }
            .preferredColorScheme(.dark)
    }

    @ViewBuilder
    private var content: some View {
        switch model.state {
        case .idle, .loading:
            ProgressView("Loading file\u{2026}")
                .frame(maxWidth: .infinity, maxHeight: .infinity)
        case .error(let message):
            DokkEmptyState(
                icon: .alertTriangle, title: "Could not load file", message: message,
                actionLabel: "Retry", action: { Task { await model.load() } })
        case .ready:
            preview
        }
    }

    @ViewBuilder
    private var preview: some View {
        switch model.contentKind {
        case .image: imageView
        case .pdf: pdfView
        case .markdown: markdownView
        case .code, .text: textView
        case .binary: binaryView
        }
    }

    private var imageView: some View {
        Group {
            if let image = decodedImage {
                image
                    .resizable()
                    .scaledToFit()
                    .frame(maxWidth: .infinity, maxHeight: .infinity)
            } else {
                DokkEmptyState(
                    icon: .image, title: "Image unavailable",
                    message: "Could not decode the image bytes.")
            }
        }
    }

    private var pdfView: some View {
        Group {
            if let data = model.rawBytes {
                PDFPreview(data: data)
            } else {
                DokkEmptyState(
                    icon: .file, title: "PDF unavailable",
                    message: "Could not load the PDF bytes.")
            }
        }
    }

    private var markdownView: some View {
        ScrollView {
            Text(markdownText)
                .font(.dokkBody)
                .foregroundStyle(DokkTheme.Palette.text)
                .textSelection(.enabled)
                .frame(maxWidth: .infinity, alignment: .leading)
                .padding(DokkTheme.Spacing.lg)
        }
        .background(DokkTheme.Palette.background)
    }

    private var textView: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: DokkTheme.Spacing.none) {
                Text(model.text.isEmpty ? "Empty file" : model.text)
                    .font(.dokkCode)
                    .foregroundStyle(DokkTheme.Palette.text)
                    .textSelection(.enabled)
                    .frame(maxWidth: .infinity, alignment: .leading)
                if !model.eof {
                    DokkButton("Load more", variant: .secondary) {
                        Task { await model.loadMore() }
                    }
                    .frame(maxWidth: .infinity)
                    .padding(.top, DokkTheme.Spacing.md)
                }
            }
            .padding(DokkTheme.Spacing.lg)
        }
        .background(DokkTheme.Palette.background)
    }

    private var binaryView: some View {
        DokkEmptyState(
            icon: .file, title: "Binary file",
            message: "Preview is not available for this file type.")
    }

    private var markdownText: AttributedString {
        (try? AttributedString(markdown: model.text)) ?? AttributedString(model.text)
    }

    private var decodedImage: Image? {
        guard let data = model.rawBytes else { return nil }
        #if canImport(UIKit)
            guard let image = UIImage(data: data) else { return nil }
            return Image(uiImage: image)
        #elseif canImport(AppKit)
            guard let image = NSImage(data: data) else { return nil }
            return Image(nsImage: image)
        #endif
    }
}
