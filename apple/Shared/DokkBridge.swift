import DokkCore
import DokkDesignSystem
import Foundation

/// The async surface the UI needs from the Rust core. Everything flows through
/// this protocol so views never depend on FFI specifics directly.
///
/// Model types (`DokkModel`, `DokkChat`, `DokkMessage`) are the generated
/// UniFFI records from `DokkCore`; they supersede the old hand-written mirrors
/// (removed in Lane 1.5a).
public protocol DokkBridgeProtocol: Sendable {
    func fetchModels() async -> [DokkModel]
    func fetchChats() async -> [DokkChat]
    func fetchMessages(chatId: String) async -> [DokkMessage]
    func send(prompt: String, chatId: String, modelId: String) async -> AsyncStream<DokkStreamEvent>

    /// Email + password sign-in over `POST /api/v1/auths/signin`. Returns the
    /// adopted session metadata (never tokens) so the caller can mark signed-in.
    func signIn(email: String, password: String) async throws -> DokkSession

    // Workspace files (read-only browser)
    func listWorkspaceFiles(
        workspaceId: String, path: String?, hidden: Bool?, respectIgnore: Bool?
    ) async throws -> DokkWorkspaceFileListing
    func statWorkspaceFile(workspaceId: String, path: String) async throws -> DokkWorkspaceFileStat
    func readWorkspaceFileText(
        workspaceId: String, path: String, offset: UInt64?, limit: UInt64?
    ) async throws -> DokkWorkspaceFileText
    func readWorkspaceFileRaw(
        workspaceId: String, path: String, offset: UInt64?, length: UInt64?
    ) async throws -> DokkWorkspaceFileBytes
    func searchWorkspaceFiles(
        workspaceId: String, query: String, excludedPaths: [String], includeHidden: Bool?,
        respectGitignore: Bool?
    ) async throws -> DokkWorkspaceFileSearchResult
}

/// Defaults so existing test doubles and the no-framework stub conform without
/// reimplementing the whole browser surface; real bridges override them.
extension DokkBridgeProtocol {
    public func signIn(email _: String, password _: String) async throws -> DokkSession {
        throw DokkError.NotConfigured
    }

    public func listWorkspaceFiles(
        workspaceId _: String, path _: String?, hidden _: Bool?, respectIgnore _: Bool?
    ) async throws -> DokkWorkspaceFileListing {
        throw DokkError.NotConfigured
    }

    public func statWorkspaceFile(
        workspaceId _: String, path _: String
    ) async throws -> DokkWorkspaceFileStat {
        throw DokkError.NotConfigured
    }

    public func readWorkspaceFileText(
        workspaceId _: String, path _: String, offset _: UInt64?, limit _: UInt64?
    ) async throws -> DokkWorkspaceFileText {
        throw DokkError.NotConfigured
    }

    public func readWorkspaceFileRaw(
        workspaceId _: String, path _: String, offset _: UInt64?, length _: UInt64?
    ) async throws -> DokkWorkspaceFileBytes {
        throw DokkError.NotConfigured
    }

    public func searchWorkspaceFiles(
        workspaceId _: String, query _: String, excludedPaths _: [String],
        includeHidden _: Bool?, respectGitignore _: Bool?
    ) async throws -> DokkWorkspaceFileSearchResult {
        throw DokkError.NotConfigured
    }
}

/// Stream events delivered during a completion. This stays hand-written until
/// Lane 1.4 exports the real-time event enum through UniFFI.
public enum DokkStreamEvent: Hashable, Sendable {
    case delta(String)
    case tool(name: String)
    case citation(title: String, url: String)
    case done
}

/// In-memory stand-in used until the UniFFI bindings are fully wired.
/// Constructs generated `DokkModel`, `DokkChat`, and `DokkMessage` types
/// so the UI stack compiles and tests run without the real bridge.
public struct MockDokkBridge: DokkBridgeProtocol {
    public init() {}

    public func fetchModels() async -> [DokkModel] {
        // Rocket-server Open WebUI workspace model ids (see docs/agents/_playbook.md).
        [
            DokkModel(id: "qwen3.8-max", name: "Qwen 3.8 Max"),
            DokkModel(id: "qwen3.8-flash", name: "Qwen 3.8 Flash"),
            DokkModel(id: "deepseek-v4.1-flash", name: "DeepSeek V4.1 Flash"),
        ]
    }

    public func fetchChats() async -> [DokkChat] {
        [
            DokkChat(id: "chat-1", title: "Quarterly planning", updatedAtUnixMs: 1_734_000_000_000),
            DokkChat(id: "chat-2", title: "Rust UniFFI questions", updatedAtUnixMs: 1_733_900_000_000),
            DokkChat(id: "chat-3", title: "Inbox triage rules", updatedAtUnixMs: 1_733_800_000_000),
        ]
    }

    public func fetchMessages(chatId: String) async -> [DokkMessage] {
        [
            DokkMessage(
                id: "\(chatId)-m1",
                role: "user",
                content: "Summarize where the Dokk project stands.",
                timestampUnixS: 1_734_000_000,
                model: nil
            ),
            DokkMessage(
                id: "\(chatId)-m2",
                role: "assistant",
                content: "Dokk is a native macOS + iOS AI workspace sharing one Rust core. "
                    + "This reply is canned data from MockDokkBridge.",
                timestampUnixS: 1_734_000_060,
                model: "deepseek-v4.1-flash"
            ),
        ]
    }

    public func signIn(email: String, password: String) async throws -> DokkSession {
        DokkSession(
            sessionId: "mock-session",
            expiresAtUnixMs: 4_102_444_800_000,
            refreshExpiresAtUnixMs: 4_102_444_800_000)
    }

    public func send(prompt: String, chatId: String, modelId: String) async -> AsyncStream<DokkStreamEvent> {
        AsyncStream { continuation in
            let reply =
                "Mock reply to \"\(prompt)\": real streaming responses arrive "
                + "through the UniFFI bridge in a future lane."
            let task = Task {
                for word in reply.split(separator: " ") {
                    guard !Task.isCancelled else {
                        continuation.finish()
                        return
                    }
                    continuation.yield(.delta("\(word) "))
                    do {
                        try await Task.sleep(nanoseconds: 40_000_000)
                    } catch {
                        continuation.finish()
                        return
                    }
                }
                // Cancellation via onTermination must stop all further yields,
                // including the trailing tool/citation/done events.
                guard !Task.isCancelled else {
                    continuation.finish()
                    return
                }
                continuation.yield(.tool(name: "web.search"))
                guard !Task.isCancelled else {
                    continuation.finish()
                    return
                }
                continuation.yield(.citation(title: "Dokk docs", url: "https://example.com/docs"))
                guard !Task.isCancelled else {
                    continuation.finish()
                    return
                }
                continuation.yield(.done)
                continuation.finish()
            }
            continuation.onTermination = { _ in task.cancel() }
        }
    }

    // MARK: - Workspace files (canned fixtures, no secrets)

    public func listWorkspaceFiles(
        workspaceId _: String, path: String?, hidden _: Bool?, respectIgnore _: Bool?
    ) async throws -> DokkWorkspaceFileListing {
        DokkWorkspaceFileListing(
            path: path ?? "",
            entries: [
                DokkWorkspaceFileEntry(
                    name: "README.md", path: "README.md", kind: "file", hidden: false,
                    size: 204),
                DokkWorkspaceFileEntry(
                    name: "Sources", path: "Sources", kind: "directory", hidden: false,
                    size: nil),
                DokkWorkspaceFileEntry(
                    name: ".gitignore", path: ".gitignore", kind: "file", hidden: true,
                    size: 12),
            ],
            truncated: false,
            incomplete: false
        )
    }

    public func statWorkspaceFile(
        workspaceId _: String, path: String
    ) async throws -> DokkWorkspaceFileStat {
        DokkWorkspaceFileStat(
            path: path, absolutePath: "/workspace/\(path)", kind: "file", bytes: 204,
            version: "1700000000000-204")
    }

    public func readWorkspaceFileText(
        workspaceId _: String, path: String, offset: UInt64?, limit _: UInt64?
    ) async throws -> DokkWorkspaceFileText {
        DokkWorkspaceFileText(
            path: path, absolutePath: "/workspace/\(path)", kind: "file", bytes: 34,
            version: "1700000000000-34", offset: Int64(offset ?? 1), lines: 2,
            text: "# Dokk\n\nA native AI workspace.", eof: true)
    }

    public func readWorkspaceFileRaw(
        workspaceId _: String, path _: String, offset _: UInt64?, length _: UInt64?
    ) async throws -> DokkWorkspaceFileBytes {
        DokkWorkspaceFileBytes(bytes: Data([0x89, 0x50, 0x4E, 0x47]))
    }

    public func searchWorkspaceFiles(
        workspaceId _: String, query: String, excludedPaths _: [String],
        includeHidden _: Bool?, respectGitignore _: Bool?
    ) async throws -> DokkWorkspaceFileSearchResult {
        DokkWorkspaceFileSearchResult(
            matches: [
                DokkWorkspaceFileSearchMatch(
                    path: "Sources/\(query).swift", name: "\(query).swift", kind: "file")
            ],
            truncated: false,
            incomplete: false
        )
    }
}
