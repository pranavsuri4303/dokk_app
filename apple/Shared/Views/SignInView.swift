import DokkCore
import SwiftUI

/// Full-screen sign-in / re-login view shown when no PKCE session exists or
/// when the stored session has expired. P4 bar: distinct loading / empty /
/// error states, keyboard navigation, a11y labels, tokens-only styling.
public struct SignInView: View {
    @Bindable private var model: ChatListModel
    @Binding private var serverUrl: String

    public init(model: ChatListModel, serverUrl: Binding<String>) {
        self.model = model
        self._serverUrl = serverUrl
    }

    public var body: some View {
        VStack(spacing: DokkTheme.Spacing.lg) {
            Spacer()

            Image(systemName: "bubble.left.and.bubble.right.fill")
                .font(.system(size: DokkTheme.IconSize.display))
                .foregroundStyle(DokkTheme.Palette.accent)
                .accessibilityHidden(true)

            Text("Dokk")
                .font(.dokkDisplay)
                .foregroundStyle(DokkTheme.Palette.text)

            Text("Sign in to your Open WebUI server")
                .font(.dokkBody)
                .foregroundStyle(DokkTheme.Palette.textSecondary)

            VStack(alignment: .leading, spacing: DokkTheme.Spacing.sm) {
                Text("Server URL")
                    .font(.dokkCaption)
                    .foregroundStyle(DokkTheme.Palette.textMuted)
                TextField("https://rocket-server.example.com:8443", text: $serverUrl)
                    .textFieldStyle(.plain)
                    .font(.dokkBody)
                    .foregroundStyle(DokkTheme.Palette.text)
                    .padding(DokkTheme.Spacing.md)
                    .background(DokkTheme.Palette.codeBackground)
                    .clipShape(
                        RoundedRectangle(
                            cornerRadius: DokkTheme.Radius.md, style: .continuous
                        )
                    )
                    .overlay {
                        RoundedRectangle(
                            cornerRadius: DokkTheme.Radius.md, style: .continuous
                        )
                        .strokeBorder(DokkTheme.Palette.border, lineWidth: DokkTheme.BorderWidth.thin)
                    }
                    .disabled(isBusy)
                    .accessibilityLabel("Open WebUI server URL")
            }
            .frame(maxWidth: DokkTheme.Layout.SignIn.fieldMaxWidth)

            VStack(spacing: DokkTheme.Spacing.md) {
                switch model.authState {
                case .signedOut, .expired:
                    Button {
                        Task { await model.startLogin() }
                    } label: {
                        HStack(spacing: DokkTheme.Spacing.xs) {
                            Image(systemName: "person.badge.key.fill")
                            Text("Sign In with Browser")
                        }
                        .frame(maxWidth: DokkTheme.Layout.SignIn.buttonMaxWidth)
                    }
                    .buttonStyle(.borderedProminent)
                    .tint(DokkTheme.Palette.accent)
                    .disabled(isBusy)
                    .keyboardShortcut(.return, modifiers: [.command])
                    .accessibilityLabel("Sign in with browser")

                    if case .expired = model.authState {
                        Text("Your session has expired. Please sign in again.")
                            .font(.dokkCaption)
                            .foregroundStyle(DokkTheme.Palette.textMuted)
                    }

                case .signingIn:
                    ProgressView("Waiting for browser approval…")
                        .controlSize(.regular)
                    Text("A browser window should have opened.")
                        .font(.dokkCaption)
                        .foregroundStyle(DokkTheme.Palette.textMuted)
                    Button("Open Again") {
                        if case .signingIn(let url) = model.authState,
                            let approveUrl = URL(string: url)
                        {
                            #if os(macOS)
                                NSWorkspace.shared.open(approveUrl)
                            #else
                                UIApplication.shared.open(approveUrl)
                            #endif
                        }
                    }
                    .buttonStyle(.borderless)
                    .accessibilityLabel("Open approval URL again")

                case .signedIn:
                    EmptyView()  // handled by parent — never renders here

                case .loginError(let msg):
                    VStack(spacing: DokkTheme.Spacing.sm) {
                        Label {
                            Text("Could not sign in")
                                .font(.dokkHeadline)
                                .foregroundStyle(DokkTheme.Palette.text)
                        } icon: {
                            Image(systemName: "exclamationmark.triangle.fill")
                                .foregroundStyle(DokkTheme.Palette.accent)
                        }
                        Text(msg)
                            .font(.dokkCaption)
                            .foregroundStyle(DokkTheme.Palette.textSecondary)
                        Button("Try Again") {
                            model.authState = .signedOut
                            Task { await model.startLogin() }
                        }
                        .buttonStyle(.borderedProminent)
                        .tint(DokkTheme.Palette.accent)
                    }
                }
            }

            Spacer()
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(DokkTheme.Palette.background)
        .onChange(of: model.authState) { _, newState in
            if case .signingIn(let url) = newState,
                let approveUrl = URL(string: url)
            {
                #if os(macOS)
                    NSWorkspace.shared.open(approveUrl)
                #else
                    UIApplication.shared.open(approveUrl)
                #endif
            }
        }
    }

    private var isBusy: Bool {
        if case .signingIn = model.authState { true } else { false }
    }
}
