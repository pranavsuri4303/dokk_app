import Foundation

public enum StreamItemRole: Equatable, Sendable {
    case user
    case assistant
    case tool
    case citation
    case status
    case error
}
