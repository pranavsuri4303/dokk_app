#if canImport(SnapshotTesting)
    import SnapshotTesting
    import SwiftUI

    @testable import DokkDesignSystem

    #if os(macOS)
        import AppKit

        /// Renders a SwiftUI view to `NSImage` through an offscreen
        /// NSHostingView. ImageRenderer cannot draw AppKit-backed controls
        /// (TextField, ProgressView) or List/NavigationSplitView, so every
        /// native view goes through the hosting path.
        @MainActor
        enum DokkSnapshotRenderer {
            static func image<V: View>(
                of view: V,
                size: CGSize,
                colorScheme: ColorScheme = .dark
            ) -> NSImage {
                let app = NSApplication.shared
                app.setActivationPolicy(.accessory)
                app.appearance = NSAppearance(named: .darkAqua)

                let hosting = NSHostingView(
                    rootView:
                        view
                        .environment(\.colorScheme, colorScheme)
                        .frame(
                            width: size.width, height: size.height,
                            alignment: .topLeading
                        )
                        .background(DokkTheme.Palette.background))
                hosting.frame = NSRect(origin: .zero, size: size)

                let window = NSWindow(
                    contentRect: NSRect(origin: .zero, size: size),
                    styleMask: [.borderless],
                    backing: .buffered,
                    defer: false)
                window.isReleasedWhenClosed = false
                window.appearance = NSAppearance(named: .darkAqua)
                window.contentView = hosting
                window.orderFrontRegardless()
                window.layoutIfNeeded()
                hosting.layoutSubtreeIfNeeded()
                // Let SwiftUI settle async layout for List/split views.
                RunLoop.main.run(until: Date().addingTimeInterval(0.1))
                hosting.layoutSubtreeIfNeeded()
                hosting.displayIfNeeded()

                guard
                    let rep = hosting.bitmapImageRepForCachingDisplay(
                        in: hosting.bounds)
                else {
                    fatalError("NSHostingView could not create a bitmap rep")
                }
                hosting.cacheDisplay(in: hosting.bounds, to: rep)
                let image = NSImage(size: size)
                image.addRepresentation(rep)
                window.orderOut(nil)
                window.contentView = nil
                return image
            }
        }

        @MainActor
        func assertViewSnapshot<V: View>(
            _ view: V,
            size: CGSize,
            named name: String,
            testName: String = #function,
            file: StaticString = #filePath,
            line: UInt = #line
        ) {
            let image = DokkSnapshotRenderer.image(of: view, size: size)
            assertSnapshot(
                of: image, as: .image(precision: 0.99), named: name, file: file,
                testName: testName, line: line)
        }
    #elseif os(iOS)
        import UIKit

        @MainActor
        func assertViewSnapshot<V: View>(
            _ view: V,
            size: CGSize,
            named name: String,
            testName: String = #function,
            file: StaticString = #filePath,
            line: UInt = #line
        ) {
            let traits = UITraitCollection(mutations: { traits in
                traits.userInterfaceStyle = .dark
                traits.displayScale = 1
            })
            assertSnapshot(
                of: view.environment(\.colorScheme, .dark)
                    .frame(
                        width: size.width, height: size.height,
                        alignment: .topLeading
                    )
                    .background(DokkTheme.Palette.background),
                as: .image(
                    precision: 0.99,
                    layout: .fixed(width: size.width, height: size.height),
                    traits: traits),
                named: name, file: file, testName: testName, line: line)
        }
    #endif
#endif
