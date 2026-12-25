#if DEBUG
    import SwiftUI

    struct GallerySection<Content: View>: View {
        private let title: String
        private let content: Content

        init(_ title: String, @ViewBuilder content: () -> Content) {
            self.title = title
            self.content = content()
        }

        var body: some View {
            VStack(alignment: .leading, spacing: DokkTheme.Spacing.md) {
                Text(title)
                    .font(.dokkHeadline)
                    .foregroundStyle(DokkTheme.Palette.text)
                DokkDivider()
                content
            }
        }
    }
#endif
