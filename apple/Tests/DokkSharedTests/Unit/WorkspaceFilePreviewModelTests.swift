import DokkCore
import Foundation
import Testing

@testable import DokkShared

@Suite("WorkspaceFilePreviewModel", .tags(.unit))
struct WorkspaceFilePreviewModelTests {
    @Test
    func classify_usesExtension() {
        #expect(
            WorkspaceFilePreviewModel.classify(path: "a.md", kind: "file") == .markdown)
        #expect(WorkspaceFilePreviewModel.classify(path: "a.rs", kind: "file") == .code)
        #expect(WorkspaceFilePreviewModel.classify(path: "a.png", kind: "file") == .image)
        #expect(WorkspaceFilePreviewModel.classify(path: "a.pdf", kind: "file") == .pdf)
        #expect(WorkspaceFilePreviewModel.classify(path: "a.txt", kind: "file") == .text)
        #expect(WorkspaceFilePreviewModel.classify(path: "src", kind: "directory") == .text)
    }

    @Test
    @MainActor
    func load_markdown_readsText() async {
        let model = WorkspaceFilePreviewModel(
            workspaceId: "ws-1", path: "README.md", bridge: MockDokkBridge())

        await model.load()

        #expect(model.state == .ready)
        #expect(model.contentKind == .markdown)
        #expect(model.eof)
    }

    @Test
    @MainActor
    func load_image_readsRawBytes() async {
        let model = WorkspaceFilePreviewModel(
            workspaceId: "ws-1", path: "logo.png", bridge: MockDokkBridge())

        await model.load()

        #expect(model.state == .ready)
        #expect(model.contentKind == .image)
        #expect(model.rawBytes != nil)
    }

    @Test
    @MainActor
    func load_error_setsErrorState() async {
        let model = WorkspaceFilePreviewModel(
            workspaceId: "ws-1", path: "README.md", bridge: EmptyBridge())

        await model.load()

        guard case .error = model.state else {
            Issue.record("expected .error, got \(model.state)")
            return
        }
    }
}
