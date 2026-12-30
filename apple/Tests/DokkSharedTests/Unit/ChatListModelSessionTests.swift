import DokkCore
import Foundation
import Testing

@testable import DokkShared

@Suite("ChatListModel session", .tags(.unit))
struct ChatListModelSessionTests {
    @Test
    @MainActor
    func load_storedSessionPresent_restoresSignedInState() async throws {
        let store = MemorySessionStore()
        store.blob = """
            {"version":1,"tokens":{"session_id":"s1","access_token":"t1",\
            "expires_at_unix_ms":4102444800000,\
            "refresh_expires_at_unix_ms":4102444800000}}
            """
        let controller = try DokkController.withSession(
            serverUrl: "https://example.invalid", store: store)
        let model = ChatListModel(bridge: EmptyBridge(), controller: controller)
        await model.load()
        // The init probe is a separate MainActor task; give it time to land.
        await waitUntilAuthState(of: model, is: .signedIn)
        #expect(model.authState == .signedIn)

        let empty = ChatListModel(
            bridge: EmptyBridge(),
            controller: try DokkController.withSession(
                serverUrl: "https://example.invalid", store: MemorySessionStore()))
        await empty.load()
        #expect(empty.authState == .signedOut)
    }
}

@MainActor
private func waitUntilAuthState(
    of model: ChatListModel, is expected: ChatListModel.AuthState
) async {
    for _ in 0..<40 where model.authState != expected {
        try? await Task.sleep(nanoseconds: 25_000_000)
    }
}

@Suite("MockDokkBridge", .tags(.unit))
struct MockDokkBridgeTests {
    @Test
    func fetchModels_mockBridge_matchesRocketServerIds() async {
        let models = await MockDokkBridge().fetchModels()
        #expect(
            models.map(\.id)
                == ["qwen3.8-max", "qwen3.8-flash", "deepseek-v4.1-flash"])
    }
}

@Suite("ChatListModel sign-in", .tags(.unit))
struct ChatListModelSignInTests {
    @Test
    @MainActor
    func signIn_success_setsSignedInAndLoads() async {
        let model = ChatListModel(bridge: MockDokkBridge())
        await model.signIn(email: "pranav@gmail.com", password: "hunter2")
        #expect(model.authState == .signedIn)
        #expect(model.state == .loaded)
    }

    @Test
    @MainActor
    func signIn_failure_setsLoginError() async {
        let model = ChatListModel(bridge: FailingSignInBridge())
        await model.signIn(email: "pranav@gmail.com", password: "wrong")
        guard case .loginError = model.authState else {
            Issue.record("expected loginError, got \(model.authState)")
            return
        }
    }
}

/// Bridge whose `signIn` always fails, exercising the error path.
struct FailingSignInBridge: DokkBridgeProtocol {
    func fetchModels() async -> [DokkModel] { [] }
    func fetchChats() async -> [DokkChat] { [] }
    func fetchMessages(chatId: String) async -> [DokkMessage] { [] }
    func send(
        prompt: String, chatId: String, modelId: String
    ) async -> AsyncStream<DokkShared.DokkStreamEvent> {
        AsyncStream { $0.finish() }
    }
    func signIn(email: String, password: String) async throws -> DokkSession {
        throw DokkError.Auth
    }
}
