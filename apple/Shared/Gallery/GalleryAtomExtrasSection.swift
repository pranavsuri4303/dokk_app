#if DEBUG
    import SwiftUI

    struct GalleryAtomExtrasSection: View {
        @State private var radioValue = "b"
        @State private var sliderValue: Double = 0.4

        var body: some View {
            GallerySection("Radio, slider, kbd, code, link") {
                VStack(alignment: .leading, spacing: DokkTheme.Spacing.md) {
                    labeled("Radio") {
                        HStack(spacing: DokkTheme.Spacing.lg) {
                            ForEach(["a", "b", "c"], id: \.self) { opt in
                                DokkRadio(
                                    opt.uppercased(),
                                    isSelected: radioValue == opt
                                ) { radioValue = opt }
                            }
                            DokkRadio("Disabled", isSelected: false, isDisabled: true) {}
                        }
                    }
                    labeled("Slider") {
                        VStack(spacing: DokkTheme.Spacing.xs) {
                            DokkSlider(
                                value: $sliderValue,
                                in: 0...1,
                                step: 0.05,
                                accessibilityLabel: "Demo slider"
                            )
                            DokkSlider(
                                value: .constant(0.6),
                                in: 0...1,
                                isDisabled: true,
                                accessibilityLabel: "Disabled slider"
                            )
                        }
                    }
                    labeled("Kbd") {
                        HStack(spacing: DokkTheme.Spacing.sm) {
                            DokkKbd("⌘K")
                            DokkKbd("⌘⇧P")
                            DokkKbd("Esc")
                            DokkKbd("↵")
                        }
                    }
                    labeled("Code") {
                        HStack(spacing: DokkTheme.Spacing.sm) {
                            DokkCode("let x = 42")
                            DokkCode("print(_:)")
                            DokkCode("@Observable")
                        }
                    }
                    labeled("Link") {
                        HStack(spacing: DokkTheme.Spacing.md) {
                            DokkLink("Open docs", href: "https://lucide.dev")
                            DokkLink("Action link") {}
                        }
                    }
                    labeled("Divider") {
                        VStack(spacing: DokkTheme.Spacing.sm) {
                            DokkDivider()
                            DokkDivider(spaced: false)
                            HStack(spacing: DokkTheme.Spacing.sm) {
                                Text("A")
                                    .foregroundStyle(DokkTheme.Palette.onSurfaceMuted)
                                DokkDivider(axis: .vertical)
                                    .frame(height: DokkTheme.Spacing.xl)
                                Text("B")
                                    .foregroundStyle(DokkTheme.Palette.onSurfaceMuted)
                            }
                        }
                    }
                }
            }
        }

        @ViewBuilder
        private func labeled<Content: View>(
            _ title: String,
            @ViewBuilder content: () -> Content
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
