import DokkCore
import DokkShared
import Foundation

// MARK: - Convenience init

extension ChatStreamModel {
    /// Convenience init for app/bridge wiring. Constructs the real
    /// ControllerStreamSource adapter and injects both dependencies.
    public convenience init(controller: DokkController) {
        self.init(
            controller: controller,
            streamSource: ControllerStreamSource(controller: controller))
    }
}

// MARK: - Real controller stream source

/// Adapts the real DokkController + streaming bridge into the model's
/// StreamSource seam. Lives in DokkBridge so Shared stays infrastructure-free.
final class ControllerStreamSource: ChatStreamModel.StreamSource,
    @unchecked Sendable
{
    private let controller: DokkController
    private let lock = NSLock()
    private var activeSubscription: DokkSubscription?
    private var activeListeners: [ObjectIdentifier: InternalStreamListener] = [:]

    init(controller: DokkController) {
        self.controller = controller
    }

    func fetchMessages(chatId: String) async -> [DokkMessage] {
        (try? await controller.chatMessages(chatId: chatId)) ?? []
    }

    func streamEvents(chatId: String) -> AsyncStream<DokkCore.DokkStreamEvent> {
        let (stream, continuation) = AsyncStream<
            DokkCore.DokkStreamEvent
        >.makeStream()
        let listenerId = ObjectIdentifier(continuation as AnyObject)
        let listener = InternalStreamListener(continuation: continuation) {
            [weak self] in
            self?.removeListener(id: listenerId)
        }

        lock.withLock { activeListeners[listenerId] = listener }

        let task = Task { [weak self] in
            guard let self else { return }
            do {
                let subscription = try await self.controller.subscribe(
                    chatId: chatId, listener: listener)
                self.lock.withLock { self.activeSubscription = subscription }
            } catch {
                continuation.finish()
            }
        }

        continuation.onTermination = { [weak self] _ in
            task.cancel()
            self?.cancelSubscription()
        }

        return stream
    }

    private func removeListener(id: ObjectIdentifier) {
        _ = lock.withLock { activeListeners.removeValue(forKey: id) }
    }

    private func cancelSubscription() {
        let sub = lock.withLock {
            defer { activeSubscription = nil }
            return activeSubscription
        }
        sub?.cancel()
    }
}

// MARK: - Internal stream listener

/// Listener owned by ControllerStreamSource; yields events into the
/// continuation. Conforms to DokkCore.DokkEventListener.
private final class InternalStreamListener: DokkCore.DokkEventListener,
    @unchecked Sendable
{
    private let continuation: AsyncStream<DokkCore.DokkStreamEvent>.Continuation
    private let onDeinit: () -> Void

    init(
        continuation: AsyncStream<DokkCore.DokkStreamEvent>.Continuation,
        onDeinit: @escaping () -> Void
    ) {
        self.continuation = continuation
        self.onDeinit = onDeinit
    }

    deinit { onDeinit() }

    func onEvent(event: DokkCore.DokkStreamEvent) {
        continuation.yield(event)
        if case .done = event {
            continuation.finish()
        }
    }
}
