#if DEBUG
    import SwiftUI

    struct GalleryCardSection: View {
        var body: some View {
            GallerySection("Card") {
                DokkCard {
                    VStack(alignment: .leading, spacing: DokkTheme.Spacing.xs) {
                        Text("Card title")
                            .font(.dokkHeadline)
                            .foregroundStyle(DokkTheme.Palette.text)
                        Text("Supporting copy inside a token-styled card container.")
                            .font(.dokkBody)
                            .foregroundStyle(DokkTheme.Palette.textSecondary)
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
                .frame(maxWidth: DokkTheme.Layout.Content.maxWidth, alignment: .leading)
            }
        }
    }
#endif
