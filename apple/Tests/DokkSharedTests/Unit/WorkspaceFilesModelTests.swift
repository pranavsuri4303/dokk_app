import DokkCore
import Foundation
import Testing

@testable import DokkShared

@Suite("WorkspaceFilesModel", .tags(.unit))
struct WorkspaceFilesModelTests {
    @Test
    @MainActor
    func load_populatesEntries() async {
        let model = WorkspaceFilesModel(workspaceId: "ws-1", bridge: MockDokkBridge())

        await model.load()

        #expect(model.state == .ready)
        #expect(model.entries.count == 3)
        #expect(model.entries[0].name == "README.md")
        #expect(model.entries[1].kind == "directory")
    }

    @Test
    @MainActor
    func load_error_setsErrorState() async {
        let model = WorkspaceFilesModel(workspaceId: "ws-1", bridge: EmptyBridge())

        await model.load()

        guard case .error(let message) = model.state else {
            Issue.record("expected .error, got \(model.state)")
            return
        }
        #expect(!message.isEmpty)
    }

    @Test
    @MainActor
    func search_populatesMatches() async {
        let model = WorkspaceFilesModel(workspaceId: "ws-1", bridge: MockDokkBridge())
        model.searchText = "App"

        await model.search()

        #expect(model.searchMatches.count == 1)
        #expect(model.searchMatches[0].name == "App.swift")
    }

    @Test
    @MainActor
    func toggleHidden_flipsFlagAndReloads() async {
        let model = WorkspaceFilesModel(workspaceId: "ws-1", bridge: MockDokkBridge())
        await model.load()
        #expect(!model.showHidden)

        await model.toggleHidden()

        #expect(model.showHidden)
        #expect(model.state == .ready)
    }

    @Test
    @MainActor
    func clearSearch_resetsQueryAndMatches() async {
        let model = WorkspaceFilesModel(workspaceId: "ws-1", bridge: MockDokkBridge())
        model.searchText = "App"
        await model.search()
        #expect(!model.searchMatches.isEmpty)

        model.clearSearch()

        #expect(model.searchText.isEmpty)
        #expect(model.searchMatches.isEmpty)
    }
}
