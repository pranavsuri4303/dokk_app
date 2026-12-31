import DokkCore
import DokkDesignSystem
import SwiftUI

public struct MessageBubbleView: View {
    private let message: DokkMessage

    public init(message: DokkMessage) {
        self.message = message
    }

    public var body: some View {
        ChatBubbleMolecule(
            role: message.role == "user" ? .user : .assistant,
            content: message.content,
            isComplete: true)
    }
}
