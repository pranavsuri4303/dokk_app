import DokkShared
import Foundation

#if canImport(DokkCoreFFI)
    import DokkCoreFFI
    import DokkCore

    /// Real bridge over the generated UniFFI bindings. Lane 1.4 wires the
    /// session controller + Keychain store + event-listener stream; Lane 1.5b
    /// maps the protocol surface onto it.
    public struct DokkCoreBridge: DokkBridgeProtocol {
        let controller: DokkController?

        public init() {
            controller = nil
        }

        /// Session-aware controller: Swift owns the Keychain blob (rule 2).
        /// No login state is required at construction time — the UI drives
        /// login/logout through the `login()` / `logout()` / `loginState()`
        /// methods on this bridge, which delegate to the controller.
        public init(serverUrl: String) {
            let store = Self.sessionStore()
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

        // MARK: - Auth surface (drive PKCE login/logout through the controller)

        /// Kick off the PKCE login flow (rule 2). Call `loginPrompt()` next to
        /// get the approval URL to open in the system browser.
        public func login() {
            try? controller?.login()
        }

        /// The approval URL the user must open in their browser. Blocks until
        /// the loopback flow produces a URL or fails.
        public func loginPrompt() async throws -> DokkLoginPrompt {
            guard let c = controller else {
                throw DokkError.NotConfigured
            }
            return try await c.loginPrompt()
        }

        /// Current login flow state (sync, lock-free read).
        public func loginState() -> DokkLoginState {
            controller?.loginState() ?? .notStarted
        }

        /// Block until login completes (approved) or fails. Used by the
        /// session state machine to await the loopback handshake.
        public func awaitLogin() async throws -> DokkSession {
            guard let c = controller else {
                throw DokkError.NotConfigured
            }
            return try await c.awaitLogin()
        }

        /// Clear stored credentials and reset the controller session.
        public func logout() async throws {
            guard let c = controller else { return }
            try await c.logout()
        }

        /// Email + password sign-in over the owned-server account endpoint.
        public func signIn(email: String, password: String) async throws -> DokkSession {
            guard let c = controller else {
                throw DokkError.NotConfigured
            }
            return try await c.signIn(email: email, password: password)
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
            let name = DokkEventParsers.parseToolName(json: json)
            return name == "tool" ? nil : name
        }

        /// Parse a citation from the vendor wire shape.
        fileprivate static func parseCitation(
            from json: String
        ) -> (
            title: String, url: String
        )? {
            DokkEventParsers.parseCitation(json: json)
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
        public init(serverUrl _: String) {}
        public var liveController: AnyObject? { nil }
        public func fetchModels() async -> [DokkModel] { [] }
        public func fetchChats() async -> [DokkChat] { [] }
        public func fetchMessages(chatId _: String) async -> [DokkMessage] { [] }
        public func send(
            prompt _: String, chatId _: String, modelId _: String
        ) async -> AsyncStream<DokkShared.DokkStreamEvent> {
            AsyncStream { $0.finish() }
        }

        // Auth stub — no controller, all states are notStarted.
        public func login() {}
        public func loginPrompt() async throws -> DokkLoginPrompt {
            throw DokkError.Generic(message: "No XCFramework")
        }
        public func loginState() -> DokkLoginState { .notStarted }
        public func awaitLogin() async throws -> DokkSession {
            throw DokkError.Generic(message: "No XCFramework")
        }
        public func logout() async throws {}
        public func signIn(email _: String, password _: String) async throws -> DokkSession {
            throw DokkError.Generic(message: "No XCFramework")
        }
    }
#endif
