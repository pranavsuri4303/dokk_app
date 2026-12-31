import DokkCore
import SwiftUI

/// Full-screen sign-in / re-login: email + password and PKCE browser flows.
public struct SignInView: View {
    @Bindable private var model: ChatListModel
    @Binding private var serverUrl: String
    @State private var email = ""
    @State private var password = ""
    @State private var isAuthenticating = false

    public init(model: ChatListModel, serverUrl: Binding<String>) {
        self.model = model
        self._serverUrl = serverUrl
    }

    public var body: some View {
        VStack(spacing: DokkTheme.Spacing.lg) {
            Spacer()
            header
            field(
                "Server URL", "https://rocket-server.example.com:8443", .globe, "Dokk server URL", $serverUrl)
            switch model.authState {
            case .signedIn: EmptyView()
            case .signingIn(let url): browserApproval(url)
            case .signedOut, .expired, .loginError: credentials
            }
            Spacer()
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(DokkTheme.Palette.background)
        .onChange(of: model.authState) { _, newState in
            if case .signingIn(let url) = newState, let approveUrl = URL(string: url) {
                openBrowser(approveUrl)
            }
        }
    }

    private var header: some View {
        VStack(spacing: DokkTheme.Spacing.sm) {
            DokkIcon(.chat, size: DokkTheme.IconSize.display, color: DokkTheme.Palette.accent)
            Text("Dokk").font(.dokkDisplay).foregroundStyle(DokkTheme.Palette.text)
            Text("Sign in to your Dokk server")
                .font(.dokkBody)
                .foregroundStyle(DokkTheme.Palette.textSecondary)
        }
    }

    private var credentials: some View {
        VStack(spacing: DokkTheme.Spacing.md) {
            field("Email", "you@example.com", .mail, "Email", $email)
            field("Password", "Password", .lock, "Password", $password, secure: true)

            if case .expired = model.authState {
                Text("Your session has expired. Please sign in again.")
                    .font(.dokkCaption)
                    .foregroundStyle(DokkTheme.Palette.textMuted)
                    .frame(maxWidth: .infinity, alignment: .leading)
            }
            if case .loginError(let message) = model.authState {
                errorBanner(message)
            }

            Button {
                Task { await submitPassword() }
            } label: {
                HStack(spacing: DokkTheme.Spacing.xs) {
                    if isAuthenticating { ProgressView().controlSize(.small) }
                    Text(isAuthenticating ? "Signing In…" : "Sign In")
                }
                .frame(maxWidth: DokkTheme.Layout.SignIn.buttonMaxWidth)
            }
            .buttonStyle(.borderedProminent)
            .tint(DokkTheme.Palette.accent)
            .disabled(!canSubmitPassword)
            .keyboardShortcut(.defaultAction)
            .accessibilityLabel("Sign in")

            HStack(spacing: DokkTheme.Spacing.sm) {
                Divider()
                Text("or").font(.dokkCaption).foregroundStyle(DokkTheme.Palette.textMuted)
                Divider()
            }
            .accessibilityHidden(true)

            Button {
                Task { await model.startLogin() }
            } label: {
                HStack(spacing: DokkTheme.Spacing.xs) {
                    DokkIcon(.key, size: DokkTheme.IconSize.sm)
                    Text("Sign In with Browser")
                }
                .frame(maxWidth: DokkTheme.Layout.SignIn.buttonMaxWidth)
            }
            .buttonStyle(.bordered)
            .tint(DokkTheme.Palette.accent)
            .disabled(isBusy || isAuthenticating)
            .accessibilityLabel("Sign in with browser")
        }
        .frame(maxWidth: DokkTheme.Layout.SignIn.fieldMaxWidth)
        .onSubmit { Task { await submitPassword() } }
    }

    private func browserApproval(_ url: String) -> some View {
        VStack(spacing: DokkTheme.Spacing.md) {
            ProgressView("Waiting for browser approval…").controlSize(.regular)
            Text("A browser window should have opened.")
                .font(.dokkCaption)
                .foregroundStyle(DokkTheme.Palette.textMuted)
            Button("Open browser again") {
                if let url = URL(string: url) { openBrowser(url) }
            }
            .buttonStyle(.borderless)
            .accessibilityLabel("Open approval URL again")
        }
    }

    private func errorBanner(_ message: String) -> some View {
        HStack(spacing: DokkTheme.Spacing.sm) {
            DokkIcon(.alertTriangle, size: DokkTheme.IconSize.sm, color: ComponentColors.buttonDestructiveBg)
            Text(message)
                .font(.dokkCaption)
                .foregroundStyle(DokkTheme.Palette.textSecondary)
                .fixedSize(horizontal: false, vertical: true)
        }
        .padding(DokkTheme.Spacing.md)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(DokkTheme.Palette.surface)
        .clipShape(RoundedRectangle(cornerRadius: DokkTheme.Radius.md, style: .continuous))
        .overlay {
            RoundedRectangle(cornerRadius: DokkTheme.Radius.md, style: .continuous)
                .strokeBorder(DokkTheme.Palette.border, lineWidth: DokkTheme.BorderWidth.thin)
        }
        .accessibilityLabel("Sign-in error")
    }

    private func field(
        _ label: String, _ placeholder: String, _ icon: DokkIconName, _ accessibility: String,
        _ text: Binding<String>, secure: Bool = false
    ) -> some View {
        VStack(alignment: .leading, spacing: DokkTheme.Spacing.sm) {
            Text(label).font(.dokkCaption).foregroundStyle(DokkTheme.Palette.textMuted)
            HStack(spacing: DokkTheme.Spacing.sm) {
                DokkIcon(icon, size: DokkTheme.IconSize.sm, color: DokkTheme.Palette.textMuted)
                Group {
                    if secure {
                        SecureField(placeholder, text: text)
                    } else {
                        TextField(placeholder, text: text)
                            #if os(iOS)
                                .textInputAutocapitalization(.never)
                            #endif
                            .autocorrectionDisabled()
                    }
                }
                .textFieldStyle(.plain)
                .font(.dokkBody)
                .foregroundStyle(DokkTheme.Palette.text)
                .accessibilityLabel(accessibility)
            }
            .padding(DokkTheme.Spacing.md)
            .background(DokkTheme.Palette.codeBackground)
            .clipShape(RoundedRectangle(cornerRadius: DokkTheme.Radius.md, style: .continuous))
            .overlay {
                RoundedRectangle(cornerRadius: DokkTheme.Radius.md, style: .continuous)
                    .strokeBorder(DokkTheme.Palette.border, lineWidth: DokkTheme.BorderWidth.thin)
            }
            .disabled(isBusy || isAuthenticating)
        }
    }

    private func submitPassword() async {
        let trimmed = email.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty, !password.isEmpty, !isAuthenticating else { return }
        isAuthenticating = true
        defer { isAuthenticating = false }
        await model.signIn(email: trimmed, password: password)
    }

    private func openBrowser(_ url: URL) {
        #if os(macOS)
            NSWorkspace.shared.open(url)
        #else
            UIApplication.shared.open(url)
        #endif
    }

    private var canSubmitPassword: Bool {
        !email.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
            && !password.isEmpty && !isBusy && !isAuthenticating
    }

    private var isBusy: Bool {
        if case .signingIn = model.authState { true } else { false }
    }
}
