import Foundation

#if DEBUG && canImport(DokkCoreFFI)
    import DokkCoreFFI
    import DokkCore
    /// DEBUG-simulator session store: the sim keychain rejects ad-hoc signed
    /// apps (-34018) and fake-team entitlements make SpringBoard deny launch,
    /// so the demo/tests persist the blob in the app container instead.
    /// macOS and release builds use KeychainSessionStore.
    public final class FileSessionStore: DokkSessionStore, Sendable {
        private let url: URL

        public init() {
            let dir = FileManager.default.urls(
                for: .applicationSupportDirectory, in: .userDomainMask)[0]
            try? FileManager.default.createDirectory(
                at: dir, withIntermediateDirectories: true)
            url = dir.appendingPathComponent("dokk-session.json")
        }

        public func load() -> String? {
            guard let data = try? Data(contentsOf: url) else { return nil }
            return String(data: data, encoding: .utf8)
        }

        public func save(blob: String) {
            try? Data(blob.utf8).write(to: url, options: .atomic)
            try? FileManager.default.setAttributes(
                [.posixPermissions: 0o600], ofItemAtPath: url.path)
        }

        public func clear() {
            try? FileManager.default.removeItem(at: url)
        }
    }
#endif
