import DokkShared

#if canImport(DokkCoreFFI)
    import DokkCoreFFI
    import DokkCore

    /// Real bridge over the generated UniFFI bindings (Lane 1.5b wires the
    /// streaming path and controller lifecycle).
    public struct DokkCoreBridge: DokkBridgeProtocol {
        // TODO(Lane 1.5b): hold a DokkController reference, wire session/auth, and
        // map generated DokkChat/DokkModel types to the protocol types.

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
