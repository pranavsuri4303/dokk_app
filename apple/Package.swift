// swift-tools-version: 5.9
// DokkApple: shared SwiftUI theme + bridge protocol + per-platform roots.
// Tools 5.9 compiles every target in Swift-5 language mode by default, which
// keeps strict-concurrency rules from breaking the build while the Milestone-2
// UniFFI bindings are still unwired.
import PackageDescription

let package = Package(
    name: "DokkApple",
    platforms: [
        .macOS(.v14),
        .iOS(.v17),
    ],
    products: [
        .library(name: "DokkShared", targets: ["DokkShared"]),
        .library(name: "DokkMacOS", targets: ["DokkMacOS"]),
        .library(name: "DokkiOS", targets: ["DokkiOS"]),
    ],
    targets: [
        .target(
            name: "DokkShared",
            path: "Shared"
        ),
        .target(
            name: "DokkMacOS",
            dependencies: ["DokkShared"],
            path: "macOS"
        ),
        // DokkiOS is the iOS-only entry point in practice; SPM's manifest API
        // has no per-target platform gate, so it is simply platform-neutral
        // Swift here (its iOS-specific styling is behind #if os(iOS)) and is
        // built for iOS via the app target / xcodebuild.
        .target(
            name: "DokkiOS",
            dependencies: ["DokkShared"],
            path: "iOS"
        ),
        .testTarget(
            name: "DokkSharedTests",
            dependencies: ["DokkShared"],
            path: "Tests/DokkSharedTests"
        ),
    ]
)
