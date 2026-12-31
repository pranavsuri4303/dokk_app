import Foundation

struct DokkModelPickerSearchable {
    var driverKind: String
    var providerDisplayName: String
    var name: String
    var slug: String?
    var shortName: String?
    var subProvider: String?
    var isFavorite: Bool = false
}

enum DokkModelPickerSearch {
    private static let favoriteScoreBoost = 24
    private static let exactNameScore = -1000
    private static let boundaryMarkers = [" ", "-", "_", "/"]

    static func fold(_ value: String) -> String {
        let folded = value.folding(
            options: [.diacriticInsensitive, .caseInsensitive],
            locale: Locale(identifier: "en_US_POSIX")
        )
        .replacingOccurrences(of: "ς", with: "σ")
        .replacingOccurrences(of: "\u{2018}", with: "'")
        .replacingOccurrences(of: "\u{2019}", with: "'")
        let collapsed = folded.split(whereSeparator: \.isWhitespace).joined(separator: " ")
        return collapsed.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    static func rank<T>(
        _ items: [T],
        query: String,
        toSearchable: (T) -> DokkModelPickerSearchable
    ) -> [T] {
        guard let parsed = parse(query) else { return items }
        var ranked: [(item: T, score: Int, isFavorite: Bool, order: Int)] = []
        for (order, item) in items.enumerated() {
            let searchable = toSearchable(item)
            if let score = score(searchable, parsed: parsed) {
                ranked.append(
                    (
                        item: item,
                        score: score,
                        isFavorite: searchable.isFavorite,
                        order: order
                    )
                )
            }
        }
        ranked.sort { lhs, rhs in
            if lhs.score != rhs.score { return lhs.score < rhs.score }
            if lhs.isFavorite != rhs.isFavorite { return lhs.isFavorite && !rhs.isFavorite }
            return lhs.order < rhs.order
        }
        return ranked.map(\.item)
    }

    private static func parse(_ query: String) -> (tokens: [String], normalized: String)? {
        let tokens = fold(query).split(separator: " ").map(String.init).filter { !$0.isEmpty }
        guard !tokens.isEmpty else { return nil }
        return (tokens, tokens.joined(separator: " "))
    }

    private static func score(
        _ model: DokkModelPickerSearchable,
        parsed: (tokens: [String], normalized: String)
    ) -> Int? {
        let name = optional(model.name)
        let shortName = optional(model.shortName)
        let slug = optional(model.slug)
        if parsed.normalized == collapse(name)
            || parsed.normalized == collapse(shortName)
            || parsed.normalized == collapse(slug)
        {
            return exactNameScore
        }

        let fields = [
            name,
            shortName,
            optional(model.subProvider),
            optional(model.driverKind),
            optional(model.providerDisplayName),
            searchText(model),
            slug,
        ]
        var total = 0
        for token in parsed.tokens {
            var best = Int.max
            for (slot, field) in fields.enumerated() where !field.isEmpty {
                if let hit = nonFuzzy(field, token: token, fieldBase: slot * 10) {
                    best = hit
                    break
                }
            }
            if best == Int.max, token.count >= 3 {
                for (slot, field) in fields.enumerated() where !field.isEmpty {
                    if slot * 10 + 100 >= best { break }
                    if let fuzzy = subsequence(field, query: token) {
                        best = min(best, slot * 10 + 100 + fuzzy)
                    }
                }
            }
            if best == Int.max { return nil }
            total += best
        }
        return model.isFavorite ? total - favoriteScoreBoost : total
    }

    private static func optional(_ value: String?) -> String {
        guard let value, !value.isEmpty else { return "" }
        return fold(value)
    }

    private static func collapse(_ value: String) -> String {
        value.split(whereSeparator: \.isWhitespace).joined(separator: " ")
    }

    private static func searchText(_ model: DokkModelPickerSearchable) -> String {
        fold(
            [model.name, model.shortName, model.subProvider, model.driverKind, model.providerDisplayName]
                .compactMap { $0 }
                .filter { !$0.isEmpty }
                .joined(separator: " ")
        )
    }

    private static func nonFuzzy(_ field: String, token: String, fieldBase: Int) -> Int? {
        if field.isEmpty || token.isEmpty { return nil }
        if field == token { return fieldBase }
        if field.hasPrefix(token) { return fieldBase + 2 }
        guard field.contains(token) else { return nil }
        if boundaryIndex(field, token: token) != nil { return fieldBase + 4 }
        return fieldBase + 6
    }

    private static func boundaryIndex(_ value: String, token: String) -> String.Index? {
        var search = value.startIndex
        while let range = value.range(of: token, range: search..<value.endIndex) {
            for marker in boundaryMarkers {
                if range.lowerBound > value.startIndex {
                    let markerStart = value.index(
                        range.lowerBound,
                        offsetBy: -marker.count,
                        limitedBy: value.startIndex
                    )
                    if let markerStart, value[markerStart..<range.lowerBound] == marker {
                        return range.lowerBound
                    }
                }
            }
            search = value.index(after: range.lowerBound)
        }
        return nil
    }

    private static func subsequence(_ value: String, query: String) -> Int? {
        if query.isEmpty { return 0 }
        var queryIndex = query.startIndex
        var searchFrom = value.startIndex
        var first: String.Index?
        var previous: String.Index?
        var gapPenalty = 0
        while queryIndex < query.endIndex {
            guard let found = value[searchFrom...].firstIndex(of: query[queryIndex]) else {
                return nil
            }
            if first == nil { first = found }
            if let previous {
                gapPenalty += value.distance(from: previous, to: found) - 1
            }
            previous = found
            searchFrom = value.index(after: found)
            queryIndex = query.index(after: queryIndex)
        }
        guard let first, let previous else { return nil }
        let spanPenalty = value.distance(from: first, to: previous) + 1 - query.count
        return gapPenalty * 3 + spanPenalty
    }
}
