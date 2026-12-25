#if DEBUG
    import SwiftUI

    struct GalleryInputSection: View {
        var body: some View {
            GallerySection("Inputs") {
                VStack(alignment: .leading, spacing: DokkTheme.Spacing.md) {
                    labeled("Default") {
                        DokkInput("Placeholder", text: .constant(""))
                    }
                    labeled("Focus") {
                        DokkInput("Focused input", text: .constant("Focused input"))
                            .environment(\.dokkInputGalleryFocus, true)
                    }
                    labeled("Error") {
                        DokkInput("Invalid input", text: .constant("Invalid value"), isInvalid: true)
                    }
                    labeled("Disabled") {
                        DokkInput("Disabled input", text: .constant("Disabled"), isDisabled: true)
                    }
                }
            }
        }

        @ViewBuilder
        private func labeled<Content: View>(
            _ title: String, @ViewBuilder content: () -> Content
        ) -> some View {
            VStack(alignment: .leading, spacing: DokkTheme.Spacing.xs) {
                Text(title)
                    .font(.dokkCaption)
                    .foregroundStyle(DokkTheme.Palette.textMuted)
                content()
            }
        }
    }
#endif
