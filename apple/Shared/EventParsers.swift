import DokkDesignSystem
import Foundation

/// Canonical implementations for parsing tool/citation/status JSON snippets
/// from the server event stream. DokkCoreBridge and ChatStreamModel both call
/// these so there is exactly one copy of the vendor-nesting semantics.
public enum DokkEventParsers {

    /// Extract a display name from tool_calls / function item JSON.
    /// Shapes handled: `{name}`, `{type:"function_call", function:{name}}`,
    /// `{type:"web_search_call"}`, or any `type` string as fallback.
    /// Returns "tool" when nothing is parseable.
    public static func parseToolName(json: String) -> String {
        guard let data = json.data(using: .utf8),
            let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any]
        else { return "tool" }
        if let name = obj["name"] as? String { return name }
        if let type = obj["type"] as? String {
            if type == "function_call",
                let fc = obj["function"] as? [String: Any],
                let fcName = fc["name"] as? String
            {
                return fcName
            }
            if type == "web_search_call" { return "web search" }
            return type
        }
        return "tool"
    }

    /// Parse a citation from the vendor wire shape:
    /// `{source: {name, url?}, document: [...], metadata: [{source, name}]}`.
    /// Title always comes from `source.name`. URL is `source.url` with a
    /// fallback to `metadata[0].source` for `view_file` / `fetch_url` variants
    /// that carry the locator in metadata instead of inside `source`.
    /// Returns nil when the required `source` key is missing or unparseable.
    public static func parseCitation(
        json: String
    ) -> (
        title: String, url: String
    )? {
        guard let data = json.data(using: .utf8),
            let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any],
            let source = obj["source"] as? [String: Any]
        else { return nil }
        let title = source["name"] as? String ?? "source"
        let url =
            source["url"] as? String
            ?? (obj["metadata"] as? [[String: Any]])?.first?["source"] as? String
            ?? ""
        return (title: title, url: url)
    }

    /// Extract a human-readable status string from `{description, action, status}`.
    /// Returns the raw JSON string when nothing is parseable.
    public static func parseStatusText(json: String) -> String {
        guard let data = json.data(using: .utf8),
            let obj = try? JSONSerialization.jsonObject(with: data) as? [String: Any]
        else { return json }
        if let description = obj["description"] as? String { return description }
        if let action = obj["action"] as? String { return action }
        if let status = obj["status"] as? String { return status }
        return json
    }
}
