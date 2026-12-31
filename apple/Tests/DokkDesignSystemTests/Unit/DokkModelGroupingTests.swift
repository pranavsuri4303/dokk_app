import Testing

@testable import DokkDesignSystem

@Suite("DokkModelGrouping")
struct DokkModelGroupingTests {
    private let models = [
        DokkModelOption(id: "ollama:llama3", name: "Llama 3"),
        DokkModelOption(id: "ollama:mistral", name: "Mistral 7B"),
        DokkModelOption(id: "demo:assistant", name: "Demo Assistant"),
        DokkModelOption(id: "standalone", name: "Standalone Model"),
    ]

    @Test
    func groupsByPrefixAndLeavesUngroupedLast() {
        let providers = DokkModelGrouping.providers(from: models)
        #expect(providers.map(\.key) == ["ollama", "demo", ""])
        #expect(providers[0].label == "ollama")
        #expect(providers[2].label == "Other")
        #expect(
            DokkModelGrouping.models(models, providerKey: "ollama").map(\.id)
                == ["ollama:llama3", "ollama:mistral"]
        )
    }

    @Test
    func filtersByNameOrId() {
        let byName = DokkModelGrouping.filtered(models, query: "mistral")
        #expect(byName.map(\.id) == ["ollama:mistral"])
        let byId = DokkModelGrouping.filtered(models, query: "DEMO:")
        #expect(byId.map(\.id) == ["demo:assistant"])
    }
}
