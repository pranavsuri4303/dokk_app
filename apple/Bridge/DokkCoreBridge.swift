import DokkShared
import Foundation

#if canImport(DokkCoreFFI)
    import DokkCoreFFI
    import DokkCore

    /// Real bridge over the generated UniFFI bindings. Lane 1.4 wires the
    /// session controller + Keychain store + event-listener stream; Lane 1.5b
    /// maps the protocol surface onto it.
    public struct DokkCoreBridge: DokkBridgeProtocol {
        private let controller: DokkController?

        public init() {
            controller = nil
        }

        /// Session-aware controller: Swift owns the Keychain blob (rule 2).
        public init(serverUrl: String) {
            let store = Self.sessionStore()
            #if DEBUG
                Self.seedFromCLISession(store: store)
            #endif
            controller = try? DokkController.withSession(
                serverUrl: serverUrl, store: store)
        }

        private static func sessionStore() -> any DokkSessionStore {
            #if DEBUG && targetEnvironment(simulator)
                return FileSessionStore()
            #else
                return KeychainSessionStore()
            #endif
        }

        /// TD-3 demo convenience (DEBUG only): seed an empty Keychain from the
        /// CLI's live PKCE session so first launch streams without a login UI.
        /// Release builds never read the CLI store; in-app login replaces this.
        private static func seedFromCLISession(store: any DokkSessionStore) {
            if let stored = store.load(),
                let sobj = try? JSONSerialization.jsonObject(with: Data(stored.utf8))
                    as? [String: Any],
                let st = sobj["tokens"] as? [String: Any],
                let sexp = st["expires_at_unix_ms"] as? Int64
            {
                // Adopt the CLI session only when it is newer than the stored
                // one (re-login after expiry); never clobber a fresher blob.
                guard let cexp = cliSession()?["expires_at_unix_ms"] as? Int64,
                    cexp > sexp
                else { return }
            }
            guard let session = cliSession(),
                let blob = try? JSONSerialization.data(
                    withJSONObject: [
                        "version": 1, "tokens": session,
                    ] as [String: Any])
            else { return }
            store.save(blob: String(data: blob, encoding: .utf8) ?? "")
        }

        private static func cliSession() -> [String: Any]? {
            // Sim processes home into the device data dir; the runtime exports
            // the host home for exactly this kind of demo convenience.
            #if targetEnvironment(simulator)
                let home =
                    ProcessInfo.processInfo.environment["SIMULATOR_HOST_HOME"]
                    ?? NSHomeDirectory()
            #else
                let home = NSHomeDirectory()
            #endif
            let url = URL(fileURLWithPath: home)
                .appendingPathComponent(".dokk/credentials.json")
            guard let data = try? Data(contentsOf: url),
                let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
                let session = obj["session"] as? [String: Any],
                session["access_token"] != nil
            else { return nil }
            return session
        }

        /// Expose the controller for direct access by streaming consumers that
        /// need the full event surface (Lane 1.5b). Type-erased to avoid
        /// a DokkCore import in app targets.
        public var liveController: AnyObject? { controller }

        public func fetchModels() async -> [DokkModel] {
            guard let c = controller else { return [] }
            return (try? await c.listModels()) ?? []
        }

        public func fetchChats() async -> [DokkChat] {
            guard let c = controller else { return [] }
            return (try? await c.listChats()) ?? []
        }

        public func fetchMessages(chatId: String) async -> [DokkMessage] {
            guard let c = controller else { return [] }
            return (try? await c.chatMessages(chatId: chatId)) ?? []
        }

        /// Protocol path: kicks off the server completion then streams mapped
        /// events. The real-time subscription runs in parallel so deltas,
        /// tools, citations, and done arrive through the same stream.
        public func send(
            prompt: String, chatId: String, modelId: String
        ) async -> AsyncStream<DokkShared.DokkStreamEvent> {
            guard let controller else {
                return AsyncStream { $0.finish() }
            }

            // Kick off the server completion; if it fails we surface the error
            // as a delta + done, not as a thrown error (the stream is already
            // the return value, so the caller can't catch).
            let restText: String
            do {
                restText = try await controller.sendMessage(
                    chatId: chatId, modelId: modelId, content: prompt)
            } catch {
                return AsyncStream { continuation in
                    continuation.yield(.delta("Error: \(error.localizedDescription)"))
                    continuation.yield(.done)
                    continuation.finish()
                }
            }

            // Fallback: when no socket stream is available, emit the assembled
            // REST text as a single delta and finish.
            let coreStream = streamEvents(chatId: chatId)
            return AsyncStream { continuation in
                let task = Task {
                    var gotDelta = false
                    for await event in coreStream {
                        switch event {
                        case .delta(_, _, let text, _):
                            gotDelta = true
                            continuation.yield(.delta(text))
                        case .reasoningDelta:
                            break
                        case .snapshot, .toolArgsDelta, .status,
                            .title, .unrecognized:
                            break
                        case .toolItem(_, _, let itemJson, _):
                            if let name = Self.parseToolName(from: itemJson) {
                                continuation.yield(.tool(name: name))
                            }
                        case .source(_, _, let sourceJson):
                            if let citation = Self.parseCitation(from: sourceJson) {
                                continuation.yield(
                                    .citation(title: citation.title, url: citation.url))
                            }
                        case .done:
                            if !gotDelta, !restText.isEmpty {
                                continuation.yield(.delta(restText))
                            }
                            continuation.yield(.done)
                            continuation.finish()
                            return
                        case .error(_, _, let message):
                            continuation.yield(.delta(message))
                            continuation.yield(.done)
                            continuation.finish()
                            return
                        case .resync:
                            // Re-fetch over REST — not surfaced on protocol path.
                            break
                        }
                    }
                    // Stream ended without .done — use REST text if available.
                    if !gotDelta, !restText.isEmpty {
                        continuation.yield(.delta(restText))
                    }
                    continuation.yield(.done)
                    continuation.finish()
                }
                continuation.onTermination = { _ in task.cancel() }
            }
        }

        /// Chat events as a full-surface AsyncStream. The listener yields from
        /// a Rust tokio thread; consumers hop to the main actor. Cancelling
        /// consumption cancels the Rust subscription (idempotent).
        public func streamEvents(chatId: String) -> AsyncStream<DokkCore.DokkStreamEvent> {
            guard let controller else {
                return AsyncStream { $0.finish() }
            }
            let (stream, continuation) =
                AsyncStream<DokkCore.DokkStreamEvent>.makeStream()
            let listener = StreamListener(continuation: continuation)
            let task = Task {
                do {
                    let subscription = try await controller.subscribe(
                        chatId: chatId, listener: listener)
                    listener.attach(subscription)
                } catch {
                    continuation.finish()
                }
            }
            continuation.onTermination = { _ in
                task.cancel()
                listener.cancel()
            }
            return stream
        }
    }

    // MARK: - Event mapping helpers

    extension DokkCoreBridge {
        /// Extract a display name from tool_calls / function item JSON.
        fileprivate static func parseToolName(from json: String) -> String? {
            guard let data = json.data(using: .utf8),
                let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any]
            else { return nil }
            // output_item shape: { type, ... } with possible name fields
            if let name = obj["name"] as? String { return name }
            if let type = obj["type"] as? String {
                if type == "function_call",
                    let fc = obj["function"] as? [String: Any],
                    let fcName = fc["name"] as? String
                {
                    return fcName
                }
                if type == "web_search_call" { return "web search" }
                return type
            }
            return nil
        }

        /// Parse a citation from the vendor wire shape:
        /// `{source: {name, url?}, document: [...], metadata: [{source, name}]}`.
        /// Title always comes from `source.name`. URL is `source.url` with a
        /// fallback to `metadata[0].source` for `view_file` / `fetch_url` variants
        /// that carry the locator in metadata instead of inside `source`.
        fileprivate static func parseCitation(
            from json: String
        ) -> (
            title: String, url: String
        )? {
            guard let data = json.data(using: .utf8),
                let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
                let source = obj["source"] as? [String: Any]
            else { return nil }
            let title = source["name"] as? String ?? "source"
            let url =
                source["url"] as? String
                ?? (obj["metadata"] as? [[String: Any]])?.first?["source"] as? String
                ?? ""
            return (title: title, url: url)
        }
    }

    /// One listener per subscription: immutable continuation (Sendable),
    /// subscription guarded by a lock; cancel never runs under the lock.
    private final class StreamListener: DokkEventListener, @unchecked Sendable {
        private let continuation: AsyncStream<DokkCore.DokkStreamEvent>.Continuation
        private let lock = NSLock()
        private var subscription: DokkSubscription?

        init(continuation: AsyncStream<DokkCore.DokkStreamEvent>.Continuation) {
            self.continuation = continuation
        }

        func attach(_ subscription: DokkSubscription) {
            lock.withLock { self.subscription = subscription }
        }

        func cancel() {
            let subscription = lock.withLock {
                defer { self.subscription = nil }
                return self.subscription
            }
            subscription?.cancel()
        }

        func onEvent(event: DokkCore.DokkStreamEvent) {
            continuation.yield(event)
            if case .done = event {
                continuation.finish()
            }
        }
    }

#else
    /// Stub bridge used when the XCFramework and generated bindings are not yet
    /// available. Produced by `make ffi` and wired in Lane 1.5b.
    public struct DokkCoreBridge: DokkBridgeProtocol {
        public init() {}
        public var liveController: AnyObject? { nil }
        public func fetchModels() async -> [DokkModel] { [] }
        public func fetchChats() async -> [DokkChat] { [] }
        public func fetchMessages(chatId: String) async -> [DokkMessage] { [] }
        public func send(
            prompt: String, chatId: String, modelId: String
        ) async -> AsyncStream<DokkStreamEvent> {
            AsyncStream { $0.finish() }
        }
    }
#endif
