import DokkCore
import DokkDesignSystem
import Foundation
import Observation

/// View model for a single workspace file preview: stat-driven content kind
/// (markdown / code / text / image / pdf / binary), paged text with load-more,
/// and raw bytes for image/PDF rendering. Protocol-injected.
@MainActor
@Observable
public final class WorkspaceFilePreviewModel {
    public enum ContentKind: Equatable {
        case markdown
        case code
        case text
        case image
        case pdf
        case binary
    }

    public enum LoadState: Equatable {
        case idle
        case loading
        case ready
        case error(String)
    }

    public private(set) var state: LoadState = .idle
    public private(set) var stat: DokkWorkspaceFileStat?
    public private(set) var contentKind: ContentKind = .text
    public private(set) var text: String = ""
    public private(set) var eof: Bool = false
    public private(set) var rawBytes: Data?

    private let workspaceId: String
    private let path: String
    private let bridge: any DokkBridgeProtocol
    private let pageLines: UInt64 = 5000
    private var nextOffset: Int64 = 1

    public init(workspaceId: String, path: String, bridge: any DokkBridgeProtocol) {
        self.workspaceId = workspaceId
        self.path = path
        self.bridge = bridge
    }

    public func load() async {
        state = .loading
        do {
            let stat = try await bridge.statWorkspaceFile(
                workspaceId: workspaceId, path: path)
            self.stat = stat
            contentKind = Self.classify(path: path, kind: stat.kind)
            if stat.kind == "directory" {
                state = .ready
                return
            }
            if contentKind == .image || contentKind == .pdf || contentKind == .binary {
                let raw = try await bridge.readWorkspaceFileRaw(
                    workspaceId: workspaceId, path: path, offset: 0, length: 2_097_152)
                rawBytes = raw.bytes
            } else {
                let page = try await bridge.readWorkspaceFileText(
                    workspaceId: workspaceId, path: path, offset: UInt64(nextOffset),
                    limit: pageLines)
                text = page.text
                eof = page.eof
                nextOffset = page.offset + page.lines
            }
            state = .ready
        } catch {
            state = .error(error.localizedDescription)
        }
    }

    /// Fetch the next text page and append it. No-op at EOF or for binary.
    public func loadMore() async {
        guard !eof, state == .ready, contentKind != .image, contentKind != .pdf,
            contentKind != .binary
        else { return }
        do {
            let page = try await bridge.readWorkspaceFileText(
                workspaceId: workspaceId, path: path, offset: UInt64(nextOffset),
                limit: pageLines)
            if !text.isEmpty && !page.text.isEmpty {
                text += "\n"
            }
            text += page.text
            eof = page.eof
            nextOffset = page.offset + page.lines
        } catch {
            // Load-more failures are non-fatal: keep the pages already shown.
        }
    }

    /// Classify a path extension into a preview kind.
    nonisolated public static func classify(path: String, kind: String) -> ContentKind {
        guard kind != "directory" else { return .text }
        let ext = (path as NSString).pathExtension.lowercased()
        switch ext {
        case "md", "markdown": return .markdown
        case "png", "jpg", "jpeg", "gif", "webp", "heic": return .image
        case "pdf": return .pdf
        case "swift", "rs", "py", "js", "ts", "tsx", "jsx", "go", "java", "c",
            "cpp", "h", "hpp", "sh", "toml", "json", "yaml", "yml", "css",
            "html", "sql", "rb":
            return .code
        default:
            return .text
        }
    }
}
