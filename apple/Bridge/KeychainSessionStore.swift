import Foundation
import Security

#if canImport(DokkCoreFFI)
    import DokkCore

    /// Swift-owned Keychain persistence for the Rust session blob (Lane 1.4,
    /// packaging spike §2.2). Rust never touches the Keychain: ad-hoc signing
    /// pins ACLs to a per-build cdhash, and the Data Protection keychain needs
    /// entitlements ad-hoc builds cannot carry. One versioned JSON blob,
    /// written atomically; the blob is never logged (R9).
    public final class KeychainSessionStore: DokkSessionStore, Sendable {
        private let service: String
        private let account: String

        /// Stable service/account across rebuilds so Keychain ACLs keep matching.
        public init(service: String = "app.dokk.session", account: String = "session-v1") {
            self.service = service
            self.account = account
        }

        public func load() -> String? {
            var query = baseQuery()
            query[kSecReturnData as String] = true
            query[kSecMatchLimit as String] = kSecMatchLimitOne
            var item: CFTypeRef?
            guard SecItemCopyMatching(query as CFDictionary, &item) == errSecSuccess,
                let data = item as? Data
            else { return nil }
            return String(data: data, encoding: .utf8)
        }

        public func save(blob: String) {
            let data = Data(blob.utf8)
            let query = baseQuery()
            let update: [String: Any] = [kSecValueData as String: data]
            var status = SecItemUpdate(query as CFDictionary, update as CFDictionary)
            if status == errSecItemNotFound {
                var add = query
                add[kSecValueData as String] = data
                // After-first-unlock: background refresh works post-reboot;
                // ThisDeviceOnly: never syncs/restores to another device.
                add[kSecAttrAccessible as String] = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly
                status = SecItemAdd(add as CFDictionary, nil)
            }
            // The seam is fallible-by-design (spike §2.2); surface nothing that
            // could echo the blob.
            _ = status
        }

        public func clear() {
            SecItemDelete(baseQuery() as CFDictionary)
        }

        private func baseQuery() -> [String: Any] {
            [
                kSecClass as String: kSecClassGenericPassword,
                kSecAttrService as String: service,
                kSecAttrAccount as String: account,
            ]
        }
    }
#endif
