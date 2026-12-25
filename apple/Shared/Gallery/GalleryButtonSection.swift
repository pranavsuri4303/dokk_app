#if DEBUG
    import SwiftUI

    struct GalleryButtonSection: View {
        var body: some View {
            GallerySection("Buttons") {
                VStack(alignment: .leading, spacing: DokkTheme.Spacing.sm) {
                    HStack(spacing: DokkTheme.Spacing.sm) {
                        ForEach(DokkControlSize.allCases, id: \.self) { size in
                            DokkButton(size.rawValue, variant: .secondary, size: size) {}
                        }
                    }
                    ForEach(DokkButtonVariant.allCases, id: \.self) { variant in
                        HStack(spacing: DokkTheme.Spacing.sm) {
                            DokkButton("Default", variant: variant) {}
                            DokkButton("Hover", variant: variant) {}
                                .environment(\.dokkButtonGalleryState, .hover)
                            DokkButton("Pressed", variant: variant) {}
                                .environment(\.dokkButtonGalleryState, .pressed)
                            DokkButton("Loading", variant: variant, isLoading: true) {}
                            DokkButton("Disabled", variant: variant, isDisabled: true) {}
                        }
                        .accessibilityElement(children: .contain)
                        .accessibilityLabel(buttonVariantName(variant))
                    }
                }
            }
        }

        private func buttonVariantName(_ variant: DokkButtonVariant) -> String {
            switch variant {
            case .primary: return "Primary buttons"
            case .secondary: return "Secondary buttons"
            case .ghost: return "Ghost buttons"
            case .destructive: return "Destructive buttons"
            }
        }
    }
#endif
