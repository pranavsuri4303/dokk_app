import DokkCore
import DokkShared
import SwiftUI

/// Thin wrapper that creates and hosts a ChatStreamModel + ChatStreamView for
/// a single chat. Lives in DokkBridge so it can use the Bridge-side convenience
/// init that wires the real ControllerStreamSource adapter.
public struct StreamingChatView: View {
    @State private var streamModel: ChatStreamModel
    let models: [DokkModel]
    let chat: DokkChat

    public init(
        controller: DokkController, activeModelId: String,
        models: [DokkModel], chat: DokkChat
    ) {
        let model = ChatStreamModel(controller: controller)
        model.activeModelId = activeModelId
        _streamModel = State(wrappedValue: model)
        self.models = models
        self.chat = chat
    }

    public var body: some View {
        ChatStreamView(model: streamModel, availableModels: models)
            .task {
                await streamModel.open(chatId: chat.id, title: chat.title)
            }
    }
}
