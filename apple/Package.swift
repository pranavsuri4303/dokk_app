// swift-tools-version: 5.9
// DokkApple: design system + shared SwiftUI + bridge + per-platform app executables.
//
// Dependency chain:
//   DokkCoreFFI (binaryTarget, Binaries/DokkCore.xcframework)
//   -> DokkCore (generated UniFFI bindings, Bindings/)
//   -> DokkDesignSystem (theme, components, gallery, DesignSystem/)
//   -> DokkShared (protocol, view models, app views, Shared/)
//   -> DokkBridge (DokkCoreBridge, Keychain, stream bridges, Bridge/)
//   -> DokkMac / DokkiOS (signed-in executable @main App targets)
//   -> DokkGalleryMac / DokkGalleryiOS (gallery executable @main App targets)
//
// Tools 5.9 compiles every target in Swift-5 language mode by default, which
// keeps strict-concurrency rules from breaking the build while generated
// UniFFI bindings settle. Floors are macOS 26.0 and iOS 26.0.
import PackageDescription

let package = Package(
    name: "DokkApple",
    platforms: [
        .macOS("26.0"),
        .iOS("26.0"),
    ],
    products: [
        .library(name: "DokkCore", targets: ["DokkCore"]),
        .library(name: "DokkDesignSystem", targets: ["DokkDesignSystem"]),
        .library(name: "DokkShared", targets: ["DokkShared"]),
        .library(name: "DokkBridge", targets: ["DokkBridge"]),
        .executable(name: "DokkMac", targets: ["DokkMac"]),
        .executable(name: "DokkiOS", targets: ["DokkiOS"]),
        .executable(name: "DokkGalleryMac", targets: ["DokkGalleryMac"]),
        .executable(name: "DokkGalleryiOS", targets: ["DokkGalleryiOS"]),
    ],
    dependencies: [
        .package(
            url: "https://github.com/pointfreeco/swift-snapshot-testing.git",
            from: "1.19.7"
        ),
    ],
    targets: [
        .binaryTarget(
            name: "DokkCoreFFI",
            path: "Binaries/DokkCore.xcframework"
        ),
        .target(
            name: "DokkCore",
            dependencies: ["DokkCoreFFI"],
            path: "Bindings"
        ),
        .target(
            name: "DokkDesignSystem",
            path: "DesignSystem"
        ),
        .target(
            name: "DokkShared",
            dependencies: ["DokkDesignSystem", "DokkCore"],
            path: "Shared"
        ),
        .target(
            name: "DokkBridge",
            dependencies: ["DokkShared", "DokkCore"],
            path: "Bridge"
        ),
        .executableTarget(
            name: "DokkMac",
            dependencies: ["DokkShared", "DokkBridge"],
            path: "macOS",
            resources: [.copy("Resources/Fonts")]
        ),
        .executableTarget(
            name: "DokkiOS",
            dependencies: ["DokkShared", "DokkBridge"],
            path: "iOS",
            resources: [.copy("Resources/Fonts")]
        ),
        .executableTarget(
            name: "DokkGalleryMac",
            dependencies: ["DokkDesignSystem"],
            path: "GalleryMac",
            resources: [.copy("Resources/Fonts")]
        ),
        .executableTarget(
            name: "DokkGalleryiOS",
            dependencies: ["DokkDesignSystem"],
            path: "GalleryiOS",
            resources: [.copy("Resources/Fonts")]
        ),
        .testTarget(
            name: "DokkDesignSystemTests",
            dependencies: [
                "DokkDesignSystem",
                .product(name: "SnapshotTesting", package: "swift-snapshot-testing"),
            ],
            path: "Tests/DokkDesignSystemTests"
        ),
        .testTarget(
            name: "DokkSharedTests",
            dependencies: [
                "DokkShared",
                .product(name: "SnapshotTesting", package: "swift-snapshot-testing"),
            ],
            path: "Tests/DokkSharedTests"
        ),
    ]
)
