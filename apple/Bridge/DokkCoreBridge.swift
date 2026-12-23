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
            controller = try? DokkController.withSession(
                serverUrl: serverUrl, store: KeychainSessionStore())
        }

        public func fetchModels() async -> [DokkModel] { [] }
        public func fetchChats() async -> [DokkChat] { [] }
        public func fetchMessages(chatId: String) async -> [DokkMessage] { [] }
        // Qualified: DokkShared's protocol enum vs the generated DokkCore one.
        public func send(
            prompt: String, chatId: String, modelId: String
        ) async -> AsyncStream<DokkShared.DokkStreamEvent> {
            AsyncStream { $0.finish() }
        }

        /// Chat events as an AsyncStream (packaging spike §3.2). The listener
        /// yields from a Rust tokio thread; consumers hop to the main actor.
        /// Cancelling consumption cancels the Rust subscription (idempotent).
        public func streamEvents(chatId: String) -> AsyncStream<DokkCore.DokkStreamEvent> {
            guard let controller else {
                return AsyncStream { $0.finish() }
            }
            let (stream, continuation) = AsyncStream<DokkCore.DokkStreamEvent>.makeStream()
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
            lock.lock()
            self.subscription = subscription
            lock.unlock()
        }

        func cancel() {
            lock.lock()
            let subscription = self.subscription
            self.subscription = nil
            lock.unlock()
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
