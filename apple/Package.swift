// swift-tools-version: 5.9
// DokkApple: shared SwiftUI theme + bridge + per-platform app executables.
//
// Dependency chain (Lane 1.5 spike-verified layout):
//   DokkCoreFFI (binaryTarget, Binaries/DokkCore.xcframework)
//   -> DokkCore (generated UniFFI bindings, Bindings/)
//   -> DokkShared (protocol, theme, view models, views, Shared/)
//   -> DokkBridge (DokkCoreBridge, Keychain, stream bridges, Bridge/)
//   -> DokkMac / DokkiOS (executable @main App targets, macOS/, iOS/)
//
// Tools 5.9 compiles every target in Swift-5 language mode by default, which
// keeps strict-concurrency rules from breaking the build while generated
// UniFFI bindings settle. @Observable is available in Swift 5.9 (iOS 17+ /
// macOS 14+).
import PackageDescription

let package = Package(
    name: "DokkApple",
    platforms: [
        .macOS(.v14),
        .iOS(.v17),
    ],
    products: [
        .library(name: "DokkCore", targets: ["DokkCore"]),
        .library(name: "DokkShared", targets: ["DokkShared"]),
        .library(name: "DokkBridge", targets: ["DokkBridge"]),
        .executable(name: "DokkMac", targets: ["DokkMac"]),
        .executable(name: "DokkiOS", targets: ["DokkiOS"]),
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
            name: "DokkShared",
            dependencies: ["DokkCore"],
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
