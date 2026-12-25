#if DEBUG
    import SwiftUI

    /// DEBUG-only forced visual states for the component gallery and snapshot
    /// tests (hover/pressed/focus need a live pointer or window otherwise).
    enum DokkButtonGalleryState: Sendable {
        case hover
        case pressed
    }

    private struct DokkButtonGalleryStateKey: EnvironmentKey {
        static let defaultValue: DokkButtonGalleryState? = nil
    }

    private struct DokkInputGalleryFocusKey: EnvironmentKey {
        static let defaultValue: Bool? = nil
    }

    private struct DokkSidebarItemGalleryHoverKey: EnvironmentKey {
        static let defaultValue = false
    }

    extension EnvironmentValues {
        var dokkButtonGalleryState: DokkButtonGalleryState? {
            get { self[DokkButtonGalleryStateKey.self] }
            set { self[DokkButtonGalleryStateKey.self] = newValue }
        }

        var dokkInputGalleryFocus: Bool? {
            get { self[DokkInputGalleryFocusKey.self] }
            set { self[DokkInputGalleryFocusKey.self] = newValue }
        }

        var dokkSidebarItemGalleryHovering: Bool {
            get { self[DokkSidebarItemGalleryHoverKey.self] }
            set { self[DokkSidebarItemGalleryHoverKey.self] = newValue }
        }
    }
#endif
