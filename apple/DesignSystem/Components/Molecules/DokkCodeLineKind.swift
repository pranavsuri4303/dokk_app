import Foundation

public enum DokkCodeLineKind: Equatable, Sendable {
    case plain
    case add
    case del
    case meta

    public static func classify(_ line: String, diff: Bool) -> DokkCodeLineKind {
        guard diff else { return .plain }
        if line.hasPrefix("diff ")
            || line.hasPrefix("index ")
            || line.hasPrefix("@@")
            || line.hasPrefix("+++")
            || line.hasPrefix("---")
        {
            return .meta
        }
        if line.hasPrefix("+") { return .add }
        if line.hasPrefix("-") { return .del }
        return .plain
    }
}
