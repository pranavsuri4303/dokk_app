import Foundation

public struct DokkModelOption: Identifiable, Equatable, Sendable {
    public let id: String
    public let name: String

    public init(id: String, name: String) {
        self.id = id
        self.name = name
    }

    public var displayName: String {
        name.isEmpty ? id : name
    }
}

public struct DokkModelProvider: Equatable, Sendable, Identifiable {
    public let key: String
    public var id: String { key }
    public let label: String

    public init(key: String, label: String) {
        self.key = key
        self.label = label
    }
}

public enum DokkModelGrouping {
    public static func providerKey(for id: String) -> String {
        guard let colon = id.firstIndex(of: ":"), colon != id.startIndex else {
            return ""
        }
        return String(id[..<colon])
    }

    public static func providerLabel(for key: String) -> String {
        key.isEmpty ? "Other" : key
    }

    public static func providers(from models: [DokkModelOption]) -> [DokkModelProvider] {
        var seen = Set<String>()
        var providers: [DokkModelProvider] = []
        for model in models {
            let key = providerKey(for: model.id)
            if seen.insert(key).inserted {
                providers.append(
                    DokkModelProvider(key: key, label: providerLabel(for: key))
                )
            }
        }
        return providers
    }

    public static func models(
        _ models: [DokkModelOption],
        providerKey: String
    ) -> [DokkModelOption] {
        models.filter { Self.providerKey(for: $0.id) == providerKey }
    }

    public static func ranked(
        _ models: [DokkModelOption],
        query: String
    ) -> [DokkModelOption] {
        DokkModelPickerSearch.rank(models, query: query) { model in
            let key = providerKey(for: model.id)
            let label = providerLabel(for: key)
            return DokkModelPickerSearchable(
                driverKind: key.isEmpty ? label : key,
                providerDisplayName: label,
                name: model.displayName,
                slug: model.id
            )
        }
    }

    public static func filtered(
        _ models: [DokkModelOption],
        query: String
    ) -> [DokkModelOption] {
        ranked(models, query: query)
    }
}
