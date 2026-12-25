import SwiftUI

public struct DokkLink: View {
    private let label: String
    private let destination: Destination

    @Environment(\.openURL) private var openURL

    private enum Destination {
        case url(String)
        case action(() -> Void)
    }

    public init(_ label: String, href: String) {
        self.label = label
        self.destination = .url(href)
    }

    public init(_ label: String, action: @escaping () -> Void) {
        self.label = label
        self.destination = .action(action)
    }

    public var body: some View {
        Button(action: performAction) {
            Text(label)
                .font(.dokkBody)
                .foregroundStyle(DokkTheme.Palette.accent)
        }
        .buttonStyle(.plain)
        .accessibilityLabel(label)
        .accessibilityAddTraits(.isLink)
    }

    private func performAction() {
        switch destination {
        case .url(let href):
            guard let url = URL(string: href) else { return }
            openURL(url)
        case .action(let closure):
            closure()
        }
    }
}
