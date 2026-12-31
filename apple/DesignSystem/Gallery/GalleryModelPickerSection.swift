import SwiftUI

struct GalleryModelPickerSection: View {
    @State private var selectedId = "ollama:llama3"

    private let models: [DokkModelOption] = [
        DokkModelOption(id: "ollama:llama3", name: "Llama 3"),
        DokkModelOption(id: "ollama:mistral", name: "Mistral 7B"),
        DokkModelOption(id: "ollama:qwen3.8-flash", name: "Qwen 3.8 Flash"),
        DokkModelOption(id: "openai:gpt-4o", name: "GPT-4o"),
        DokkModelOption(id: "openai:gpt-4o-mini", name: "GPT-4o mini"),
        DokkModelOption(id: "anthropic:claude-opus", name: "Claude Opus"),
        DokkModelOption(id: "anthropic:claude-sonnet", name: "Claude Sonnet"),
        DokkModelOption(id: "demo:assistant", name: "Demo Assistant"),
        DokkModelOption(id: "standalone", name: "Standalone Model"),
    ]

    var body: some View {
        GallerySection("Model picker") {
            VStack(alignment: .leading, spacing: DokkTheme.Spacing.md) {
                HStack(spacing: DokkTheme.Spacing.lg) {
                    DokkModelPicker(
                        models: models,
                        selectedId: selectedId,
                        onSelect: { selectedId = $0 }
                    )
                    DokkModelPicker(
                        models: models,
                        selectedId: selectedId,
                        isDisabled: true,
                        onSelect: { _ in }
                    )
                }
                HStack(spacing: DokkTheme.Spacing.lg) {
                    DokkModelPicker(
                        models: models.filter { $0.id.hasPrefix("ollama:") },
                        selectedId: selectedId,
                        onSelect: { selectedId = $0 }
                    )
                    DokkModelPicker(
                        models: [],
                        selectedId: "",
                        onSelect: { _ in }
                    )
                }
            }
        }
    }
}
