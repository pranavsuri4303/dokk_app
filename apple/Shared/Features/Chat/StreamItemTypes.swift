import Foundation

/// A single rendered item in the conversation stream, tagged by role so the
/// view can apply the correct bubble styling.
public enum StreamItemRole: Equatable, Sendable {
    case user
    case assistant
    case tool
    case citation
    case status
    case error
}

/// A rendered item in the conversation stream. Tool events, citations, and
/// status updates are interleaved with user and assistant messages.
public enum StreamItem: Identifiable, Equatable, Sendable {
    case message(
        id: String, role: StreamItemRole, content: String, isComplete: Bool)
    case tool(
        id: String, parentMessageId: String, name: String, detail: String,
        completed: Bool)
    case citation(
        id: String, parentMessageId: String, title: String, url: String)
    case status(id: String, parentMessageId: String, text: String)
    case streamError(id: String, parentMessageId: String, message: String)

    public var id: String {
        switch self {
        case .message(let id, _, _, _): return id
        case .tool(let id, _, _, _, _): return id
        case .citation(let id, _, _, _): return id
        case .status(let id, _, _): return id
        case .streamError(let id, _, _): return id
        }
    }
}
