import SwiftUI

public enum DokkControlSize: String, Sendable, Hashable, CaseIterable {
    case xs
    case sm
    case md
    case lg

    public static var `default`: DokkControlSize {
        DokkControlSize(rawValue: DokkTheme.ControlSize.default) ?? .sm
    }

    var spec: DokkTheme.ControlSize.Spec {
        DokkTheme.ControlSize.spec(named: rawValue)
    }
}
