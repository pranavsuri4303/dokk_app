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
