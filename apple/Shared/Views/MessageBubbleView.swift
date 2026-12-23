import DokkCore
import SwiftUI

/// A single chat message rendered as a role-colored bubble, parameterized by
/// a DokkMessage record. Delegates layout to the shared ChatBubbleMolecule.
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
