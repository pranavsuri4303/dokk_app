import Foundation

public struct DokkSettingsSection: Identifiable, Equatable, Sendable {
    public let id: String
    public let label: String
    public let description: String

    public init(id: String, label: String, description: String) {
        self.id = id
        self.label = label
        self.description = description
    }
}
