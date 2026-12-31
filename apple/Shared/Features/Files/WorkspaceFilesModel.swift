import DokkCore
import DokkDesignSystem
import Foundation
import Observation

/// View model for the read-only workspace file browser: one-level listing,
/// hidden-file toggle, and bounded name/path search. Protocol-injected so it
/// tests against [`MockDokkBridge`] without any live server.
@MainActor
@Observable
public final class WorkspaceFilesModel {
    public enum LoadState: Equatable {
        case idle
        case loading
        case ready
        case error(String)
    }

    public private(set) var state: LoadState = .idle
    public private(set) var entries: [DokkWorkspaceFileEntry] = []
    public private(set) var currentPath: String = ""
    public private(set) var truncated: Bool = false
    public private(set) var searchMatches: [DokkWorkspaceFileSearchMatch] = []
    public var showHidden: Bool = false
    public var searchText: String = ""

    private let workspaceId: String
    private let bridge: any DokkBridgeProtocol
    private var loadGeneration = 0

    public init(workspaceId: String, bridge: any DokkBridgeProtocol) {
        self.workspaceId = workspaceId
        self.bridge = bridge
    }

    public var isSearchActive: Bool {
        !searchText.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }

    /// Load one directory level. `path` defaults to the main root (`""`).
    public func load(path: String = "") async {
        loadGeneration &+= 1
        let generation = loadGeneration
        state = .loading
        searchMatches = []
        do {
            let listing = try await bridge.listWorkspaceFiles(
                workspaceId: workspaceId, path: path.isEmpty ? nil : path,
                hidden: showHidden, respectIgnore: false)
            guard loadGeneration == generation else { return }
            currentPath = listing.path
            entries = listing.entries
            truncated = listing.truncated
            state = .ready
        } catch {
            guard loadGeneration == generation else { return }
            state = .error(error.localizedDescription)
        }
    }

    public func reload() async {
        await load(path: currentPath)
    }

    public func toggleHidden() async {
        showHidden.toggle()
        await load(path: currentPath)
    }

    /// Navigate into a directory entry, or search when the query is active.
    public func select(_ entry: DokkWorkspaceFileEntry) async {
        if entry.kind == "directory" {
            await load(path: entry.path)
        }
    }

    public func search() async {
        let query = searchText.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !query.isEmpty else {
            searchMatches = []
            return
        }
        do {
            let result = try await bridge.searchWorkspaceFiles(
                workspaceId: workspaceId, query: query, excludedPaths: [],
                includeHidden: showHidden, respectGitignore: false)
            searchMatches = result.matches
        } catch {
            searchMatches = []
        }
    }

    public func clearSearch() {
        searchText = ""
        searchMatches = []
    }
}
