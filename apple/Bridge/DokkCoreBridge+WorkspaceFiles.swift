import DokkShared
import Foundation

#if canImport(DokkCoreFFI)
    import DokkCoreFFI
    import DokkCore

    extension DokkCoreBridge {
        public func listWorkspaceFiles(
            workspaceId: String, path: String?, hidden: Bool?, respectIgnore: Bool?
        ) async throws -> DokkWorkspaceFileListing {
            guard let c = controller else { throw DokkError.NotConfigured }
            return try await c.listWorkspaceFiles(
                workspaceId: workspaceId, path: path, hidden: hidden,
                respectIgnore: respectIgnore)
        }

        public func statWorkspaceFile(
            workspaceId: String, path: String
        ) async throws -> DokkWorkspaceFileStat {
            guard let c = controller else { throw DokkError.NotConfigured }
            return try await c.statWorkspaceFile(workspaceId: workspaceId, path: path)
        }

        public func readWorkspaceFileText(
            workspaceId: String, path: String, offset: UInt64?, limit: UInt64?
        ) async throws -> DokkWorkspaceFileText {
            guard let c = controller else { throw DokkError.NotConfigured }
            return try await c.readWorkspaceFileText(
                workspaceId: workspaceId, path: path, offset: offset, limit: limit)
        }

        public func readWorkspaceFileRaw(
            workspaceId: String, path: String, offset: UInt64?, length: UInt64?
        ) async throws -> DokkWorkspaceFileBytes {
            guard let c = controller else { throw DokkError.NotConfigured }
            return try await c.readWorkspaceFileRaw(
                workspaceId: workspaceId, path: path, offset: offset, length: length)
        }

        public func searchWorkspaceFiles(
            workspaceId: String, query: String, excludedPaths: [String],
            includeHidden: Bool?, respectGitignore: Bool?
        ) async throws -> DokkWorkspaceFileSearchResult {
            guard let c = controller else { throw DokkError.NotConfigured }
            return try await c.searchWorkspaceFiles(
                workspaceId: workspaceId, query: query, excludedPaths: excludedPaths,
                includeHidden: includeHidden, respectGitignore: respectGitignore)
        }
    }

#else
    extension DokkCoreBridge {
        public func listWorkspaceFiles(
            workspaceId _: String, path _: String?, hidden _: Bool?, respectIgnore _: Bool?
        ) async throws -> DokkWorkspaceFileListing {
            throw DokkError.Generic(message: "No XCFramework")
        }

        public func statWorkspaceFile(
            workspaceId _: String, path _: String
        ) async throws -> DokkWorkspaceFileStat {
            throw DokkError.Generic(message: "No XCFramework")
        }

        public func readWorkspaceFileText(
            workspaceId _: String, path _: String, offset _: UInt64?, limit _: UInt64?
        ) async throws -> DokkWorkspaceFileText {
            throw DokkError.Generic(message: "No XCFramework")
        }

        public func readWorkspaceFileRaw(
            workspaceId _: String, path _: String, offset _: UInt64?, length _: UInt64?
        ) async throws -> DokkWorkspaceFileBytes {
            throw DokkError.Generic(message: "No XCFramework")
        }

        public func searchWorkspaceFiles(
            workspaceId _: String, query _: String, excludedPaths _: [String],
            includeHidden _: Bool?, respectGitignore _: Bool?
        ) async throws -> DokkWorkspaceFileSearchResult {
            throw DokkError.Generic(message: "No XCFramework")
        }
    }
#endif
