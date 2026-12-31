import Foundation

public struct DokkMenuItem: Identifiable, Equatable, Sendable {
    public let id: String
    public let label: String
    public let icon: DokkIconName?
    public let isDisabled: Bool
    public let isDestructive: Bool

    public init(
        id: String,
        label: String,
        icon: DokkIconName? = nil,
        isDisabled: Bool = false,
        isDestructive: Bool = false
    ) {
        self.id = id
        self.label = label
        self.icon = icon
        self.isDisabled = isDisabled
        self.isDestructive = isDestructive
    }
}
