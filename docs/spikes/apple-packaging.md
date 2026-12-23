# Spike: Apple packaging for Dokk (Lane 1.5) — 2026-12-23

Timeboxed research. Repo untouched (read-only); scratch clones in
`/tmp/spike-packaging/{application-services,ferrostar,smoke}`.

References studied:

- `mozilla/application-services` (shallow clone; `megazords/ios-rust/`, per-component
  `uniffi.toml`, `tools/uniffi-bindgen-library-mode/`, docs/ADRs)
- `stadiamaps/ferrostar` (shallow clone; root `Package.swift`, `common/build-ios.sh`,
  `common/uniffi-bindgen-swift`, `apple/Sources/**`, `apple/DemoApp`, `.github/workflows/ios.yml`)
- Local toolchain actually used to validate: **Xcode 26.6 (17F113), Swift 6.3.3**.
- Local `uniffi` 0.33.0 source in `~/.cargo/registry/src/.../uniffi_bindgen-0.33.0`
  and `uniffi-0.33.0/src/cli/*` (the authoritative answer for CLI flags).

Baseline context read first: `docs/plans/audit-2026-12-23.md` §3 (library verdicts),
`scripts/build-xcframework.sh`, `apple/Package.swift`, `docs/plans/full-client-port.md`
Lane 1.5, and `docs/plans/full-client-port.md` §8 (runnable artifacts).

---

## 1. SwiftPM layout, binaryTarget, modulemap, `ffi_module_name`

### 1.1 What application-services does

`application-services/megazords/ios-rust/Package.swift`:

```swift
let package = Package(
    name: "MozillaRustComponents",
    platforms: [.iOS(.v15)],
    products: [
        .library(name: "MozillaRustComponents", targets: ["MozillaRustComponentsWrapper"]),
    ],
    targets: [
        .binaryTarget(
            name: "MozillaRustComponents",
            path: "MozillaRustComponents.xcframework"      // inside package root
        ),
        .target(
            name: "MozillaRustComponentsWrapper",
            dependencies: ["MozillaRustComponents", .product(name: "Glean", package: "glean-swift")],
            path: "Sources/MozillaRustComponentsWrapper"
        ),
        .testTarget(name: "MozillaRustComponentsTests",
                    dependencies: ["MozillaRustComponentsWrapper"]),
    ]
)
```

Key points:

- **One `binaryTarget` = the Rust xcframework.** Its name (`MozillaRustComponents`)
  is also the **C module name** (`import MozillaRustComponents`), so the modulemap's
  `module` name must match it. The path (`MozillaRustComponents.xcframework`) sits
  inside the SwiftPM package root (local binary targets must be inside the package).
- **Thin Swift wrapper target** (`MozillaRustComponentsWrapper`) depends on the
  binary target and is the only exported target. Generated UniFFI Swift bindings
  are copied into `Sources/MozillaRustComponentsWrapper/Generated/` (gitignored;
  see `.gitignore`: `sources/MozillaRustComponentsWrapper/generated*`) and compiled
  by that wrapper target.
- **They hand-build `.framework` bundles inside the xcframework** (not
  `xcodebuild -create-xcframework -library`). `build-xcframework.sh` creates
  `common/MozillaRustComponents.framework/{Headers,Modules}`:
  - headers (`*FFI.h`, umbrella `MozillaRustComponents.h`) → `Headers/`
  - `module.modulemap` → `Modules/module.modulemap` (framework convention)
  - binary → `MozillaRustComponents.framework/MozillaRustComponents`
  - simulator arm64 + x86_64 are `lipo`-merged into `ios-arm64_x86_64-simulator`
    (device stays separate).
- **`uniffi.toml` per component** sets both the FFI module name and header stem:

  ```toml
  [bindings.swift]
  ffi_module_name = "MozillaRustComponents"   # must equal modulemap module + binaryTarget/product name
  ffi_module_filename = "loginsFFI"            # header filename stem: loginsFFI.h
  ```

  Their custom `tools/uniffi-bindgen-library-mode` calls
  `uniffi_bindgen::bindings::generate_swift_bindings` with
  `generate_swift_sources | generate_headers | generate_modulemap`,
  `xcframework: true`, `module_name: Some("MozillaRustComponents")`,
  `modulemap_filename: Some("module.modulemap")`. **`--xcframework` emits
  `framework module …`**, which is only correct for a framework-bundle slice.

### 1.2 What Ferrostar does

`ferrostar/Package.swift`:

```swift
let binaryTarget: Target
let useLocalFramework = false
if useLocalFramework {
    binaryTarget = .binaryTarget(
        name: "ferrostarFFI",
        // local path: relative to package root, inside package
        path: "./common/target/ios/libferrostar-rs.xcframework"
    )
} else {
    binaryTarget = .binaryTarget(
        name: "ferrostarFFI",
        url: "https://github.com/.../libferrostar-rs.xcframework.zip",
        checksum: "8e0448..."
    )
}

let package = Package(
    name: "FerrostarCore",
    platforms: [.iOS(.v16)],
    products: [
        .library(name: "FerrostarCore", targets: ["FerrostarCore", "FerrostarCoreFFI"]),
        ...
    ],
    targets: [
        binaryTarget,
        .target(name: "FerrostarCoreFFI",
                dependencies: [.target(name: "ferrostarFFI")],
                path: "apple/Sources/UniFFI"),            // generated ferrostar.swift lives here
        .target(name: "FerrostarCore",
                dependencies: [.target(name: "FerrostarCoreFFI")],
                path: "apple/Sources/FerrostarCore"),
        ...
    ]
)
```

Key points:

- **Two Swift targets**: `ferrostarFFI` (binary) → `FerrostarCoreFFI` (generated
  Swift bindings only, path `apple/Sources/UniFFI`) → `FerrostarCore` (hand-written
  wrapper). The product re-exports both `FerrostarCore` and `FerrostarCoreFFI`
  so consumers can name the generated types.
- Generated file is checked in (`apple/Sources/UniFFI/ferrostar.swift`) and begins:

  ```swift
  #if canImport(ferrostarFFI)
  import ferrostarFFI
  #endif
  ```

  The **binaryTarget name = modulemap module name = `ffi_module_name` = `ferrostarFFI`**.
  (`ffi_module_name` is not set in their `uniffi.toml`; the default is
  `<namespace>FFI` = `ferrostarFFI`, and they pass the same name explicitly to
  `--module-name`.)
- Their build (`common/build-ios.sh`) uses a **second CLI entry point**,
  `uniffi::uniffi_bindgen_swift()` (bin `uniffi-bindgen`, package
  `common/uniffi-bindgen-swift`):

  ```sh
  cargo run -p uniffi-bindgen-swift -- \
    target/aarch64-apple-ios/release/libferrostar.a \
    target/uniffi-xcframework-staging/ferrostarFFI \
    --swift-sources --headers --modulemap \
    --module-name ferrostarFFI \
    --modulemap-filename module.modulemap
  ```

  then copies `*.swift` to `../apple/Sources/UniFFI/` and builds the xcframework:

  ```sh
  xcodebuild -create-xcframework \
    -library target/aarch64-apple-ios/release/libferrostar.a -headers target/uniffi-xcframework-staging \
    -library target/ios-simulator-fat/release/libferrostar.a -headers target/uniffi-xcframework-staging \
    -output target/ios/libferrostar-rs.xcframework
  ```

  **No `--xcframework` flag here** (they use `-library -headers`, not hand-built
  framework bundles), so the modulemap is `module ferrostarFFI { header "ferrostarFFI.h" export * use "Darwin" ... }`.
  The comment in the script: `# NOTE: Convention requires the modulemap be named module.modulemap`.

### 1.3 uniffi 0.33 CLI facts (verified in registry source)

`uniffi-0.33.0/src/cli/` exposes **two** entry points:

1. `uniffi::uniffi_bindgen_main()` — `uniffi-bindgen generate --language swift …`
   (no modulemap support, **no `--module-name` flag on `generate`**; the bindgen
   header/modulemap defaults still come from `[bindings.swift]` config).
2. `uniffi::uniffi_bindgen_swift()` — dedicated Swift CLI:

   ```
   uniffi-bindgen-swift <PATH_TO_LIBRARY> <OUT_DIR>
       --swift-sources --headers --modulemap
       [--xcframework] [--module-name NAME]
       [--modulemap-filename NAME] [--link-frameworks FRAMEWORK]…
   ```

   `Kinds` requires at least one of `--swift-sources`, `--headers`, `--modulemap`.
   Flags come **after** the two positional args.

Config defaults (from `uniffi_bindgen::bindings::swift::gen_swift::Config`):

- `ffi_module_name` default = `<module_name>FFI`.
- `ffi_module_filename` default = `ffi_module_name` → header is `<ffi_module_filename>.h`.
- Generated Swift file is `<module_name()>.swift`, where `module_name` comes from
  `[bindings.swift].module_name` or the component namespace.
- `--module-name` only names the **modulemap module**, not the Swift file.
- `--xcframework` renders `framework module …` (for `.framework` bundles).
  With `xcodebuild -create-xcframework -library … -headers …` use the plain
  `module …` form (omit `--xcframework`).
- Modulemap template (`ModuleMapTemplate.modulemap`) includes
  `header "<ffi_module_filename>.h"`, `export *`, `use "Darwin"`, `use "_Builtin_stdbool"`,
  `use "_Builtin_stdint"`, optional `link framework "…"`.

**Verified slice layout** (smoke test in `/tmp/spike-packaging/smoke`):

```
Binaries/SmokeCore.xcframework/
  Info.plist
  macos-arm64/Headers/core.h
  macos-arm64/Headers/module.modulemap
  macos-arm64/libcore.a
  ios-arm64-simulator/Headers/{core.h,module.modulemap}
  ios-arm64-simulator/libcore-sim.a
```

`-headers <dir>` copies the directory flat into each slice's `Headers/`, so
`module.modulemap` must live in that directory.

### 1.4 Bugs/gaps in Dokk's current script & what to change

`scripts/build-xcframework.sh` today:

1. `MODULE_NAME="DokkCore"` and output `apple/Shared/Bindings/DokkCore/` — wrong for
   the planned layout (`apple/Bindings/`, target `DokkCore`; C module/binary target
   must be `DokkCoreFFI`).
2. Calls `uniffi-bindgen -- generate --library … --language swift --module-name DokkCore --out-dir …`.
   In uniffi 0.33 `generate` **does not accept `--module-name`** and never emits a
   modulemap. This will fail or ship a header without a modulemap.
3. Only copies `*.h` to `$HEADERS_DIR`; `module.modulemap` is never generated/copied,
   so SwiftPM cannot `import DokkCoreFFI` from the binary target's Headers dir.
4. Outputs xcframework to `build/DokkCore.xcframework`; a local SwiftPM
   `.binaryTarget(path:)` must be **inside the package root** → build into
   `apple/Binaries/DokkCore.xcframework`.
5. Does not set `IPHONEOS_DEPLOYMENT_TARGET=17.0` / `MACOSX_DEPLOYMENT_TARGET=14.0`
   for Rust builds (mismatch warnings / min-OS mismatch against `.macOS(.v14)` / `.iOS(.v17)`).
   app-services passes `IPHONEOS_DEPLOYMENT_TARGET=15.0` for the same reason.

Concrete script changes:

- `BINDINGS_TARGET_DIR="$REPO_ROOT/apple/Bindings"` (generated Swift target,
  gitignored) — copy `*.swift` here.
- `XCFW_DIR="$REPO_ROOT/apple/Binaries/DokkCore.xcframework"` (gitignored).
- Add bin `crates/dokk-core/src/bin/uniffi-bindgen-swift.rs`:
  `fn main() { uniffi::uniffi_bindgen_swift(); }`
  (keep `uniffi-bindgen.rs` for the existing `generate` command / Phase 0.4).
- Add `crates/dokk-core/uniffi.toml`:

  ```toml
  [bindings.swift]
  module_name = "DokkCore"          # optional: generated file becomes DokkCore.swift
  ffi_module_name = "DokkCoreFFI"   # = binaryTarget name = modulemap module = import name
  ```

- Replace Stage 3 invocation with:

  ```sh
  rm -rf "$INTERMEDIATES"
  mkdir -p "$INTERMEDIATES/bindings" "$INTERMEDIATES/headers"
  cargo run -p dokk-core --bin uniffi-bindgen-swift -- \
      "target/${TARGETS[2]}/release/lib${LIB_NAME}.a" \
      "$INTERMEDIATES/bindings" \
      --swift-sources --headers --modulemap \
      --module-name DokkCoreFFI \
      --modulemap-filename module.modulemap
  mkdir -p "$BINDINGS_TARGET_DIR"
  cp "$INTERMEDIATES"/bindings/*.swift "$BINDINGS_TARGET_DIR"/
  cp "$INTERMEDIATES"/bindings/*.h "$INTERMEDIATES/headers"/
  cp "$INTERMEDIATES"/bindings/module.modulemap "$INTERMEDIATES/headers"/
  ```

  (If you use `--out-dir` colliding with the Swift copy, filter `*.h` +
  `module.modulemap` into `$INTERMEDIATES/headers` first.)
- `xcodebuild -create-xcframework -library … -headers "$INTERMEDIATES/headers"` per
  target, `-output "$XCFW_DIR"`; do **not** pass `--xcframework`.
- Set env for cargo builds: `MACOSX_DEPLOYMENT_TARGET=14.0`,
  `IPHONEOS_DEPLOYMENT_TARGET=17.0`.
- `.gitignore`: `apple/**/*.xcframework/` already covers `apple/Binaries/`;
  change `apple/.gitignore` `/Shared/Bindings/` → `/Bindings/` (and add `/Binaries/`
  for tidiness).
- Use `--module-name DokkCoreFFI` and `ffi_module_name = "DokkCoreFFI"`; the
  generated Swift `import` is then `#if canImport(DokkCoreFFI) import DokkCoreFFI`,
  matching the binaryTarget and modulemap.

---

## 2. Keychain / secure storage for session tokens

### 2.1 What application-services does

- **No keychain crate/helper today.** The Rust core deliberately does **not** touch
  the OS keychain. `components/fxa-client/src/storage.rs` exposes
  `FirefoxAccount::to_json() -> String` / `from_json(&str) -> FirefoxAccount`;
  docs say: *"the serialized state may contain encryption keys and access tokens
  … Applications should take care to store the resulting data in a secure fashion,
  as appropriate for their target platform."* State is versioned and migrated in
  `state_persistence.rs` (`StateV1` → `StateV2`, tagged enum).
- The `sync15` engine similarly documents that the local storage encryption key is
  *"maintained by the embedding application in some secure way … e.g. the OS
  keychain"* (`components/sync15/src/engine/sync_engine.rs:148`).
- **Historical keychain code:** application-services used to vendor
  `jrendel/SwiftKeychainWrapper` as an SPM dependency for FxA. It was **removed**:
  `CHANGELOG.md:786` — *"Removed SwiftKeychainWrapper logic (#7150)"*; PR #7150
  deleted the remaining license/bundled traces after firefox-ios removed the
  obsolete library. Consumers (firefox-ios) own a Swift `KeychainWrapper` built on
  Apple's Security framework (`SecItemAdd` / `SecItemCopyMatching` /
  `SecItemUpdate` / `SecItemDelete`, `kSecClassGenericPassword`).
- Persistence callback alternative used for other components:
  `components/fxcontainers/src/store.rs` — `#[uniffi::export(callback_interface)]
  pub trait ContainersCallback: Send + Sync { fn persist(&self); }`, with a
  documented re-entrancy warning: *"The callback may call `serialize`, but mutating
  the store from it deadlocks on the callback lock. Mutate on a later turn."*
  Same pattern in `context_id/src/callback.rs` (`persist`/`rotated`).

### 2.2 Recommendation for Dokk

Use **Swift as the Keychain owner; Rust as the session-state machine.** Two
interchangeable shapes:

1. **JSON round-trip (application-services style):** `dokk-core` exposes
   `SessionTokens` (already has redacted `Debug`) as a versioned JSON blob
   (`session_to_json` / `session_from_json`), and Swift saves/loads that one blob.
2. **Callback interface:** `#[uniffi::export(callback_interface)] pub trait SessionStore: Send + Sync { fn load(&self) -> Option<String>; fn save(&self, json: String); fn clear(&self); }`
   passed to the controller constructor. Swift implements it with Keychain. This
   keeps the refresh/single-flight logic and session id in Rust (Lane 1.4) while
   persistence remains native.

Why not Rust-side Keychain: `security-framework` is macOS-oriented, `keyring`
doesn't cover iOS/simulator well, and both pull `unsafe` code into a crate whose
policy is `#![forbid(unsafe_code)]`/`unsafe_code = "deny"`; also app-access-group
and entitlement behavior differs between macOS and iOS. A `#[cfg(target_os = "ios")]`
path adds build complexity for no benefit. The pinned design should be a
callback/JSON seam (changing the wording "Keychain-backed session store in
dokk-core" to "session store backed by Swift Keychain").

Swift `KeychainStore` sketch (place under `apple/Bridge/` or `apple/Shared/`):

- Query: `kSecClass = kSecClassGenericPassword`, `kSecAttrService = com.dokk.session`
  (stable bundle-id-derived), `kSecAttrAccount = "session-v1"` (or per-server host
  + account); value = JSON `Data` of the whole session snapshot.
- Save: `SecItemCopyMatching` → `SecItemUpdate` or `SecItemAdd`; delete on logout
  (`SecItemDelete`). Treat `errSecItemNotFound` as `nil`.
- Accessibility (iOS / macOS Data Protection keychain):
  `kSecAttrAccessible = kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly`
  (works after reboot for background refresh, never syncs/restores to another
  device). Do **not** set `kSecAttrSynchronizable = true`.
- Atomic whole-blob writes; version prefix in JSON so schema changes migrate
  (app-services `StateV2` model).
- CLI (crates/dokk-cli) remains file-based `0600` atomic temp+rename; never reuse
  Keychain helpers in the CLI.

**macOS dev-build Keychain pitfall (important for `make app`):**

- `scripts/bundle-mac-app.sh` will ad-hoc sign (`codesign --sign -`). Ad-hoc
  signatures produce a designated requirement pinned to the **cdhash**, which
  changes on **every rebuild**. With the file-based macOS keychain, the item ACL
  no longer matches → macOS prompts *"DokkMac wants to use your confidential
  information stored in … in your keychain"* after every `make app`; "Always Allow"
  only helps for that exact build. Same class of bug breaks TCC grants.
- `kSecUseDataProtectionKeychain = true` avoids the per-build ACL prompts, but on
  macOS it requires `application-identifier` / `keychain-access-groups`
  entitlements from a provisioning profile; **ad-hoc builds cannot carry those**
  (`errSecMissingEntitlement`, -34018). Do not add a restricted entitlement to an
  ad-hoc-signed dev build.
- Mitigations: (a) accept the prompt in dev / document it; (b) let
  `DOKK_CODESIGN_IDENTITY` select a stable **self-signed code-signing cert**
  (login keychain) for dev builds — the designated requirement then anchors to the
  cert + bundle identifier and survives rebuilds; (c) use Developer ID + proper
  entitlements for distribution. Default `-` (ad-hoc) for zero-config; never block
  `make app` on a cert.
- Keep the Keychain service name and bundle identifier **stable** across rebuilds
  (`CFBundleIdentifier = app.dokk.mac`), or ACL matching breaks even with a stable
  signature.

---

## 3. Callback interface → Swift `AsyncStream` bridging

### 3.1 What the reference repos actually contain

- **Grep for `AsyncStream|AsyncThrowingStream|AsyncSequence|withCheckedContinuation|Continuation`
  across both repos: zero hits.** Neither project wraps UniFFI callbacks into
  `AsyncStream`.
- **application-services** uses synchronous `#[uniffi::export(callback_interface)]`
  traits implemented in Swift:
  - `AppServicesLogger: Sync + Send { fn log(&self, record: Record); }` stored once
    in `OnceLock<Box<dyn AppServicesLogger>>` (`components/support/rust-log-forwarder/src/lib.rs`),
  - `EventSink: Send + Sync { fn on_event(&self, event: Event); }`
    (`components/support/tracing/src/lib.rs`),
  - `MozAdsTelemetry: Send + Sync` (`components/ads-client/src/ffi/telemetry.rs`),
  - `ContainersCallback: Send + Sync { fn persist(&self); }` (re-entrancy warning
    above), `ContextIdCallback: Sync + Send` (`persist`, `rotated`).
- **Ferrostar** uses `#[cfg_attr(feature = "uniffi", uniffi::export(with_foreign))]`
  traits (`RouteDeviationDetector`, `LocationProvider` etc.). Its Swift side wraps
  a closure in a private final class:

  ```swift
  private final class DetectorImpl: RouteDeviationDetector {
      let detectorFunc: @Sendable (Route, TripState) -> RouteDeviation
      init(detectorFunc: @escaping @Sendable (Route, TripState) -> RouteDeviation) { … }
      func checkRouteDeviation(route: Route, tripState: TripState) -> RouteDeviation {
          detectorFunc(route, tripState)
      }
  }
  ```

  (`apple/Sources/FerrostarCore/FFIWrappers/RouteDeviationWrapper.swift`)
  Generated protocol is `public protocol RouteDeviationDetector: AnyObject, Sendable`
  (uniffi 0.31.1); local uniffi 0.33 template `Protocol.swift` is the same:
  `public protocol <Name>: AnyObject, Sendable`.

### 3.2 Recommended bridging pattern (for Lane 1.4/1.5)

Keep the pinned sync `callback_interface` design from audit §3 (it avoids the
Swift 6 async foreign-trait codegen bug #2929). Rust side:

```rust
#[uniffi::export(callback_interface)]
pub trait DokkEventListener: Send + Sync {
    fn on_event(&self, subscription_id: String, event: DokkStreamEvent);
}
```

Swift side (one listener instance + one `AsyncStream.Continuation` per
subscription; no shared registry lock needed):

```swift
final class StreamBridge: DokkEventListener, @unchecked Sendable {
    private let id: String
    private let controller: DokkController          // or a cancel closure
    private let continuation: AsyncStream<DokkStreamEvent>.Continuation

    init(controller: DokkController, chatId: String) {
        var cont: AsyncStream<DokkStreamEvent>.Continuation!
        let stream = AsyncStream<DokkStreamEvent> { cont = $0 }
        self.continuation = cont
        self.id = UUID().uuidString
        self.controller = controller
        // sync subscribe: returns after listener is registered with Rust
        let handle = controller.subscribe(chatId: chatId, id: id, listener: self)
        // on consumption cancel or deinit -> unsubscribe + drop Rust handle
        cont.onTermination = { [weak controller] _ in
            controller?.unsubscribe(id: id)     // Rust cancel(); idempotent
        }
    }

    func onEvent(subscriptionId: String, event: DokkStreamEvent) {
        // Called on a Rust tokio worker thread — DO NOT touch UI here.
        continuation.yield(event)
        if case .done = event { continuation.finish() }
        // error event => continuation.finish(); (or surface via AsyncThrowingStream)
    }
}
```

Thread-safety notes:

- `AsyncStream.Continuation` is `Sendable` and thread-safe; `yield` can be called
  from any thread. Buffer default is unbounded — appropriate for token deltas
  (do **not** use `.bufferingNewest(n)` for deltas; dropping deltas corrupts text).
- `onTermination` fires on task cancellation and on stream deallocation; it is
  the cancellation hook to `cancel()` the Rust subscription (no built-in
  cancellation in UniFFI). Make Rust `unsubscribe`/`cancel` idempotent and
  non-blocking.
- Callback arrives off-main. Consume on the UI side with
  `for await event in stream { @MainActor in model.apply(event) }` (or
  `Task { @MainActor in … }`), never assume main-thread dispatch from Rust.
- **Never invoke a Swift callback while holding a Rust lock/mutex**: copy events
  out under the lock, then call the listener (the `fxcontainers` doc comment is
  the warning). Holding a std/parking_lot lock across `on_event` risks re-entrant
  deadlock if Swift calls back into the controller (e.g. `cancel()` from
  `onTermination`).
- Prefer one listener/subscription so state is immutable (`let continuation`) and
  `Sendable` cleanly; if multiple streams share one listener, guard an ID →
  continuation map with `NSLock` (result type `@unchecked Sendable`), like
  `UniffiHandleMap` in generated code (`HandleMap.swift`: "All mutation happens
  with this lock held, which is why we implement @unchecked Sendable").
- Finish the continuation exactly once on terminal events (`.done`, error) or
  cancellation; guard double-finish (yield after finish is a no-op, but avoid
  retaining handle forever). Keep the Rust `SubscriptionHandle` alive in the
  consuming model until stream end so `deinit` doesn't unsubscribe early.
- If errors need to propagate, use `AsyncThrowingStream` and
  `continuation.finish(throwing:)`; current `DokkBridgeProtocol` returns
  `AsyncStream<DokkStreamEvent>` with an error case — keep that and finish after
  error, or switch to throwing stream and update the model.

---

## 4. Runnable macOS `.app` from SwiftPM output (no Xcode project)

### 4.1 What the reference repos do

- **application-services**: libraries only; consumed by firefox-ios's Xcode project
  / local Swift package. No `.app` bundling.
- **Ferrostar**: `apple/DemoApp/Ferrostar Demo.xcodeproj` (Xcode project with
  `Info.plist`, entitlements, assets). CI builds it with `xcodebuild -scheme "iOS Demo"`
  and tests the package with `xcodebuild -scheme FerrostarCore-Package test`.
  No `.app` assembly from SwiftPM.
- External option: **swift-bundler** (`moreSwift/swift-bundler`, formerly
  `stackotter/swift-bundler`; CLI `sbun`, `Bundler.toml` with `product`, `identifier`,
  `version`, `plist.*` keys, resources; supports macOS `.app` and iOS). It is a
  separate tool (`sbun.dev/install.sh`) and is oriented toward GUI apps. Using it
  adds an untracked external binary/toolchain dependency for `make app`, and the
  repo plan already specifies a custom `scripts/bundle-mac-app.sh`. **Recommendation:
  custom bash script** (≈60 lines, validated below), no external tool.

### 4.2 Validated script (`scripts/bundle-mac-app.sh`)

This exact flow was executed against a throwaway SwiftPM package
(`/tmp/spike-packaging/smoke`) with a local `.binaryTarget` xcframework, SwiftUI
`@main` executable, and a `Bundle.module` resource; `swift build -c release`
produced `.build/arm64-apple-macosx/release/SmokeApp` and the assembled `.app`
ran (bundle id / resource / FFI call all resolved).

```bash
#!/usr/bin/env bash
# bundle-mac-app.sh — assemble build/DokkMac.app from a SwiftPM release build.
# No Xcode project required. Invoked by `make app`.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

APP_NAME="DokkMac"
BUNDLE_ID="app.dokk.mac"          # keep stable: Keychain ACLs bind to this bundle id
EXECUTABLE="DokkMac"              # must match Package.swift executable product/target
VERSION="${DOKK_VERSION:-0.1.0}"
BUILD_NUMBER="${DOKK_BUILD:-1}"
MIN_MACOS="14.0"
CODESIGN_IDENTITY="${DOKK_CODESIGN_IDENTITY:--}"   # "-" = ad-hoc; set a stable cert to avoid Keychain re-prompts
OUT="build/${APP_NAME}.app"

command -v swift >/dev/null 2>&1 || { echo "error: swift not found (install Xcode CLT)" >&2; exit 1; }
if [[ ! -d apple/Binaries/DokkCore.xcframework ]] || ! compgen -G 'apple/Bindings/*.swift' >/dev/null; then
    echo "error: FFI artifacts missing; run 'make ffi' first (apple/Binaries/DokkCore.xcframework + apple/Bindings/*.swift)" >&2
    exit 1
fi

echo "==> swift build -c release --product ${EXECUTABLE} (apple/)"
(
    cd apple
    swift build -c release --product "${EXECUTABLE}"
)
BIN_DIR="$(cd apple && swift build -c release --show-bin-path)"
BIN="${BIN_DIR}/${EXECUTABLE}"
[[ -x "$BIN" ]] || { echo "error: missing release binary at $BIN" >&2; exit 1; }

rm -rf "$OUT"
mkdir -p "$OUT/Contents/MacOS" "$OUT/Contents/Resources"

# 1. Executable
cp "$BIN" "$OUT/Contents/MacOS/${EXECUTABLE}"
chmod +x "$OUT/Contents/MacOS/${EXECUTABLE}"

# 2. SwiftPM resource bundles. VERIFIED with Swift 6.3.3: the generated
#    resource_bundle_accessor looks in Bundle.main.bundleURL/<Pkg>_<Target>.bundle
#    == the .app ROOT (NOT Contents/Resources). Copy to the root.
shopt -s nullglob
for bundle in "$BIN_DIR"/*.bundle; do
    cp -R "$bundle" "$OUT/"
done
shopt -u nullglob

# 3. Optional icon placeholder (skip if assets/AppIcon.icns absent)
ICON_KEY=""
if [[ -f assets/AppIcon.icns ]]; then
    cp assets/AppIcon.icns "$OUT/Contents/Resources/AppIcon.icns"
    ICON_KEY='<key>CFBundleIconFile</key><string>AppIcon</string>'
fi

# 4. Info.plist (hand-written; SwiftPM never creates one)
cat > "$OUT/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>CFBundleDevelopmentRegion</key><string>en</string>
    <key>CFBundleDisplayName</key><string>Dokk</string>
    <key>CFBundleExecutable</key><string>${EXECUTABLE}</string>
    <key>CFBundleIdentifier</key><string>${BUNDLE_ID}</string>
    <key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
    <key>CFBundleName</key><string>Dokk</string>
    <key>CFBundlePackageType</key><string>APPL</string>
    <key>CFBundleShortVersionString</key><string>${VERSION}</string>
    <key>CFBundleVersion</key><string>${BUILD_NUMBER}</string>
    ${ICON_KEY}
    <key>LSApplicationCategoryType</key><string>public.app-category.productivity</string>
    <key>LSMinimumSystemVersion</key><string>${MIN_MACOS}</string>
    <key>NSHighResolutionCapable</key><true/>
    <key>NSPrincipalClass</key><string>NSApplication</string>
</dict>
</plist>
EOF
plutil -lint "$OUT/Contents/Info.plist" >/dev/null

# 5. Sign (ad-hoc by default; Apple Silicon requires a signature). Sign nested
#    code first if any is ever added, then the app bundle.
codesign --force --sign "${CODESIGN_IDENTITY}" --timestamp=none "$OUT"
codesign --verify --deep --strict "$OUT"

echo "==> ${OUT}"
echo "    open ${OUT}"
```

Notes:

- Locate the binary with `swift build --show-bin-path`; it is
  `apple/.build/arm64-apple-macosx/release` (symlink `.build/release` also exists).
  Do not hardcode.
- `compgen -G` is bash-only (script is `#!/usr/bin/env bash`); guard missing
  `apple/Bindings/*.swift` / xcframework with a pointer to `make ffi` — SwiftPM
  errors with a confusing "Source files for target DokkCore should be located
  under …" when `apple/Bindings` is empty.
- Bundle ID / service name stable so Keychain ACL / Data Protection identity is
  stable; see §2.2 for the ad-hoc rebuild prompt issue.
- `make app` change:

  ```make
  app: ## Build build/DokkMac.app (runs make ffi if artifacts are missing)
  	@if [ ! -d apple/Binaries/DokkCore.xcframework ] || [ -z "$$(ls apple/Bindings/*.swift 2>/dev/null)" ]; then $(MAKE) ffi; fi
  	./scripts/bundle-mac-app.sh

  demo: ## Print the demo checklist
  	@cat scripts/demo.md
  ```

  Add `app ios-sim` to `.PHONY`; `clean` should also remove
  `apple/.build apple/Binaries apple/Bindings build`.
- UI smoke: `open build/DokkMac.app` (Launch Services registers it; the generated
  Info.plist makes it a regular foreground app).

---

## 5. iOS simulator build/run automation

### 5.1 What the reference repos do

- **Ferrostar** (`justfile`, `.github/workflows/ios.yml`):
  - Package tests via `xcodebuild -scheme FerrostarCore-Package test -destination 'platform=iOS Simulator,name=iPhone 17 Pro,OS=26.2'`
    (`<PackageName>-Package` is the SwiftPM-generated scheme when xcodebuild opens
    a package directory).
  - Demo app built with `xcodebuild -scheme "iOS Demo" build -configuration Debug … CODE_SIGNING_ALLOWED=NO`
    from the Xcode project.
  - They explicitly flip `useLocalFramework = false → true` in `Package.swift`
    (sed in `justfile`) because a **local** binaryTarget path only works when the
    package is consumed inside the repo; CI unzips the local xcframework and builds
    the demo with the local path.
- **application-services**: no simulator/app automation; megazord build + Swift
  wrapper tests through firefox-ios/Xcode.

### 5.2 Verified current-toolchain behavior (Swift 6.3.3 / Xcode 26.6)

Contrary to the common "swift build doesn't support iOS" folklore (pre-5.9),
**`swift build` can cross-compile an executable + local binaryTarget for the iOS
simulator** in this toolchain:

```sh
SDK="$(xcrun --sdk iphonesimulator --show-sdk-path)"
swift build -c Debug --product DokkiOS \
    --triple arm64-apple-ios17.0-simulator --sdk "$SDK"
# binary: apple/.build/arm64-apple-ios-simulator/debug/DokkiOS
```

Smoke test result: `file` = `Mach-O 64-bit executable arm64`; `otool -l` shows
`LC_BUILD_VERSION platform 7` (iOS Simulator), `minos 17.0`, `sdk 26.5`.
It also compiled/linked the SwiftUI `@main` App and the local xcframework
(`ios-arm64-simulator` slice). A benign warning appears:
`clang: warning: using sysroot for 'MacOSX' but targeting 'iPhone'` — it does not
affect the output (SwiftPM linking uses the default clang sysroot); do not treat
it as an error.

Then a **flat iOS `.app`** (not `Contents/` layout) can be hand-assembled and
launched without any Xcode project:

```
build/DokkiOS.app/
  DokkiOS                       # simulator slice binary
  Info.plist
  DokkApple_DokkiOS.bundle/     # any SwiftPM resource bundles at app root (same rule as macOS)
  _CodeSignature/               # after codesign -s -
```

Smoke test: `codesign --force --sign - build/SmokeApp-ios.app` →
`xcrun simctl boot <udid>` → `xcrun simctl bootstatus <udid> -b` →
`xcrun simctl install <udid> build/SmokeApp-ios.app` (rc 0) →
`xcrun simctl launch <udid> com.dokk.smokeapp` → printed a PID (launched).

Recommended `scripts/run-ios-sim.sh`:

```bash
#!/usr/bin/env bash
set -euo pipefail
REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

PRODUCT="DokkiOS"
BUNDLE_ID="app.dokk.ios"
TRIPLE="arm64-apple-ios17.0-simulator"
SDK="$(xcrun --sdk iphonesimulator --show-sdk-path)"
OUT="build/${PRODUCT}.app"

if [[ ! -d apple/Binaries/DokkCore.xcframework ]] || ! compgen -G 'apple/Bindings/*.swift' >/dev/null; then
    echo "error: FFI artifacts missing; run 'make ffi' first" >&2; exit 1
fi

echo "==> swift build -c Debug --product ${PRODUCT} (iOS simulator)"
(cd apple && swift build -c Debug --product "${PRODUCT}" --triple "${TRIPLE}" --sdk "${SDK}")
BIN_DIR="$(cd apple && swift build -c Debug --product "${PRODUCT}" --triple "${TRIPLE}" --sdk "${SDK}" --show-bin-path)"
BIN="${BIN_DIR}/${PRODUCT}"
[[ -x "$BIN" ]] || { echo "error: missing simulator binary at $BIN" >&2; exit 1; }

# Flat iOS bundle (binary + Info.plist + resource bundles at app root)
rm -rf "$OUT"; mkdir -p "$OUT"
cp "$BIN" "$OUT/${PRODUCT}"
shopt -s nullglob
for bundle in "$BIN_DIR"/*.bundle; do cp -R "$bundle" "$OUT/"; done
shopt -u nullglob
cat > "$OUT/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
<key>CFBundleDevelopmentRegion</key><string>en</string>
<key>CFBundleDisplayName</key><string>Dokk</string>
<key>CFBundleExecutable</key><string>${PRODUCT}</string>
<key>CFBundleIdentifier</key><string>${BUNDLE_ID}</string>
<key>CFBundleInfoDictionaryVersion</key><string>6.0</string>
<key>CFBundleName</key><string>Dokk</string>
<key>CFBundlePackageType</key><string>APPL</string>
<key>CFBundleShortVersionString</key><string>0.1.0</string>
<key>CFBundleVersion</key><string>1</string>
<key>LSRequiresIPhoneOS</key><true/>
<key>MinimumOSVersion</key><string>17.0</string>
<key>UILaunchScreen</key><dict/>
<key>UISupportedInterfaceOrientations</key><array>
  <string>UIInterfaceOrientationPortrait</string>
</array>
</dict></plist>
EOF
plutil -lint "$OUT/Info.plist" >/dev/null
codesign --force --sign - --timestamp=none "$OUT"

# Pick a booted simulator, else boot a default model by name
if ! xcrun simctl list devices booted | grep -q Booted; then
    DEVICE="${DOKK_SIM_DEVICE:-iPhone 17 Pro}"
    echo "==> booting simulator: ${DEVICE}"
    xcrun simctl boot "${DEVICE}" || true
    xcrun simctl bootstatus "${DEVICE}" -b
fi
TARGET="booted"
xcrun simctl install "$TARGET" "$OUT"
xcrun simctl launch "$TARGET" "$BUNDLE_ID"
echo "==> launched ${BUNDLE_ID}; open -a Simulator to view"
```

Makefile: `ios-sim: ## Build + run DokkiOS in the iOS simulator` → same ffi
guard then `./scripts/run-ios-sim.sh`.

### 5.3 Limitations / when xcodebuild is still needed

- `swift build --triple` supports **simulator** cleanly (arm64 on Apple Silicon;
  Intel needs `x86_64-apple-ios17.0-simulator` and an x86_64 sim slice in the
  xcframework — our xcframework currently has only `ios-arm64-simulator`, so
  Apple Silicon is required).
- **Device builds** (arm64 iOS, signing, provisioning profiles, entitlements,
  `actool` asset catalogs, `ibtool` storyboards, extensions/widgets) are not
  produced by `swift build`; use `xcodebuild` with an Xcode project generated by
  e.g. XcodeGen/Tuist (or Xcode itself). SwiftPM itself cannot emit an `.app`
  bundle for device distribution.
- **Package tests on simulator**: `swift test` is host-only on macOS. Run SwiftPM
  package tests with `xcodebuild -scheme DokkApple-Package test -destination 'platform=iOS Simulator,name=iPhone 17 Pro,OS=26.2'`
  (Ferrostar's proven pattern; xcodebuild opens the package directory directly, no
  project required). `-skipMacroValidation` is only needed for their macro deps.
- If assets/Info.plist grow (`.xcassets`, localization), either keep the hand
  bundle minimal (Dokk has no asset catalogs yet; theme is generated Swift) or move
  to XcodeGen. For the Phase 1–3 "runnable artifacts" requirement, hand bundling
  is enough and avoids a project file.
- `simctl` launch of a hand-built app is unsigned-safe on simulator (ad-hoc is
  fine); no provisioning needed. If the app uses Keychain on simulator, the
  simulator keychain behaves like iOS device; bundle id must stay stable.

---

## 6. Concrete Lane 1.5 checklist (files & targets)

### 6.1 Package layout (`apple/`)

```
apple/
  Package.swift                         # edit
  .gitignore                            # /Bindings/ /Binaries/ (replace /Shared/Bindings/)
  Binaries/
    DokkCore.xcframework/               # generated by make ffi; gitignored
  Bindings/                             # generated UniFFI Swift; gitignored
    DokkCore.swift                      # target DokkCore sources
  Bridge/                               # target DokkBridge (DokkCoreBridge, KeychainSessionStore, StreamBridge)
  Shared/                               # target DokkShared (protocol, theme, views, @Observable models)
  macOS/                                # executable target DokkMac (@main DokkMacApp.swift + DokkRootView.swift)
  iOS/                                  # executable target DokkiOS (@main DokkiOSApp.swift + DokkiOSRootView.swift)
scripts/
  build-xcframework.sh                  # edit (staging, uniffi-bindgen-swift, modulemap, apple/ outputs)
  bundle-mac-app.sh                     # new
  run-ios-sim.sh                        # new
```

`apple/Package.swift` recommended target/product sketch:

```swift
// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "DokkApple",
    platforms: [.macOS(.v14), .iOS(.v17)],
    products: [
        .library(name: "DokkShared", targets: ["DokkShared"]),
        .executable(name: "DokkMac", targets: ["DokkMac"]),
        .executable(name: "DokkiOS", targets: ["DokkiOS"]),
    ],
    targets: [
        .binaryTarget(name: "DokkCoreFFI", path: "Binaries/DokkCore.xcframework"),
        .target(name: "DokkCore", dependencies: ["DokkCoreFFI"], path: "Bindings"),
        .target(name: "DokkShared", dependencies: ["DokkCore"], path: "Shared"),
        .target(name: "DokkBridge", dependencies: ["DokkShared", "DokkCore"], path: "Bridge"),
        .executableTarget(name: "DokkMac", dependencies: ["DokkShared", "DokkBridge"], path: "macOS"),
        .executableTarget(name: "DokkiOS", dependencies: ["DokkShared", "DokkBridge"], path: "iOS"),
    ]
)
```

Target-name rules that matter:

- **`DokkCoreFFI`** = binaryTarget name = modulemap module name = `ffi_module_name`
  = generated Swift `import`. Never reuse `DokkCore` for the binaryTarget; keep
  `DokkCore` as the generated-Swift target (ferrostar's `ferrostarFFI` binary vs
  `FerrostarCoreFFI` bindings target is the same separation, with the names swapped).
- `DokkCore` target path `Bindings` has no hand-written sources; it exists only
  after `make ffi`. `DokkShared`/`DokkBridge`/executables depend on it so the
  product re-exports generated types (remove `DokkBridge.swift` mirror types and
  `MockDokkBridge` usage in the app per A24).
- `DokkMac` / `DokkiOS` executable product names should equal target names so
  `.build/.../release/<name>` is predictable (`swift build --product DokkMac`).
  Session 1.5 owns `apple/Bridge/`, `apple/macOS/`, `apple/iOS/`, `Features/Chat/`
  — `Features/Chat` can be folded into `Shared/Views` or a `DokkShared` subpath.
- If you keep `DokkMacOS`/`DokkiOS` as library targets for previews, add thin
  `DokkMacApp`/`DokkiOSApp` executable targets in `apple/Apps/`; either way, only
  executable products are bundled. Do not have two targets share one path.
- Platform gate: tools 5.9 defaults to Swift 5 language mode (as current comment
  says) — keep that until generated UniFFI + SwiftUI concurrency migration is
  clean; `@Observable` is fine in Swift 5.9.

### 6.2 Rust / bindgen changes

- `crates/dokk-core/uniffi.toml`:
  ```toml
  [bindings.swift]
  module_name = "DokkCore"
  ffi_module_name = "DokkCoreFFI"
  ```
- `crates/dokk-core/src/bin/uniffi-bindgen-swift.rs`: `fn main() { uniffi::uniffi_bindgen_swift(); }`
- `scripts/build-xcframework.sh`: new CLI + `--swift-sources --headers --modulemap
  --module-name DokkCoreFFI --modulemap-filename module.modulemap`; copy Swift to
  `apple/Bindings/`, header+modulemap to staging headers; output
  `apple/Binaries/DokkCore.xcframework`; `IPHONEOS_DEPLOYMENT_TARGET=17.0` /
  `MACOSX_DEPLOYMENT_TARGET=14.0`; no `--xcframework` flag with `-library -headers`.

### 6.3 Makefile / CI

- `Makefile`: add `app`, `ios-sim`, `demo`; `clean` remove `apple/.build`,
  `apple/Binaries`, `apple/Bindings`, `build/`; keep `ffi` as is.
- CI: `workspace → make ffi → swift build` (per plan §7.0), plus optional
  `xcodebuild -scheme DokkApple-Package test -destination …` for simulator tests.
  Cache `target/<apple-triple>/release`, `apple/.build`, rustup targets. Bindings
  and xcframework stay gitignored, generated in CI. Do not run `gh` non-interactively.

---

## 7. Top pitfalls (all verified or source-cited)

1. **Modulemap mismatch** — module name in `module.modulemap` must equal
   `[bindings.swift].ffi_module_name`, the generated Swift `import`, and the
   SwiftPM `binaryTarget` name. Set `ffi_module_name = "DokkCoreFFI"`; pass
   `--module-name DokkCoreFFI` to the Swift CLI; name the binaryTarget
   `DokkCoreFFI`. A silent mismatch yields `no such module 'DokkCoreFFI'`.
2. **uniffi 0.33 has two CLIs** — `uniffi_bindgen_main()` (`generate --language swift`)
   has no `--module-name` and no modulemap; use `uniffi::uniffi_bindgen_swift()` for
   `--swift-sources --headers --modulemap`. Current `build-xcframework.sh` will
   break/fail on `--module-name DokkCore`.
3. **`--xcframework` flag only for `.framework` slices** — our
   `xcodebuild -create-xcframework -library -headers` slices need plain
   `module DokkCoreFFI { header "DokkCoreFFI.h" … }` in `Headers/module.modulemap`;
   `--xcframework` emits `framework module` and is wrong here (copy Ferrostar,
   not application-services, for the static-lib model).
4. **Local binaryTarget path must be inside package root** — build to
   `apple/Binaries/DokkCore.xcframework`, not repo-root `build/`.
5. **SwiftPM target dirs must exist with sources** — `apple/Bindings/` empty before
   `make ffi` → confusing SwiftPM error; `make app`/`ios-sim` should auto-run
   `make ffi` or fail with a clear message. `apple/Bindings` is generated,
   gitignored; `swift build` from a clean checkout requires `make ffi` first.
6. **`Bundle.module` resource bundle location** — verified with Swift 6.3.3:
   generated accessor looks at `Bundle.main.bundleURL/<Pkg>_<Target>.bundle`
   (= `.app` **root**), **not** `Contents/Resources`. Copying `*.bundle` into
   `Contents/Resources` fails with a fatal "could not load resource bundle"
   (only masked if the absolute `.build` path still exists). Copy to the `.app`
   root (macOS and iOS flat bundles).
7. **`swift build` output path** — use `swift build -c release --show-bin-path`
   (`apple/.build/arm64-apple-macosx/release`); don't hardcode. Executable product
   name = binary name; use matching product/target names.
8. **Ad-hoc signing + Keychain prompts** — `codesign -s -` yields a cdhash-based
   designated requirement that changes every rebuild, so macOS file-keychain ACLs
   prompt after each `make app`. `kSecUseDataProtectionKeychain` needs
   `application-identifier`/`keychain-access-groups` entitlements unavailable to
   ad-hoc builds (`errSecMissingEntitlement -34018`). Use a stable self-signed
   identity for dev (`DOKK_CODESIGN_IDENTITY`) or document the prompt; keep
   `CFBundleIdentifier` and Keychain service name stable.
9. **Keychain vs Rust** — don't pull `security-framework`/`keyring` into
   `dokk-core` (unsafe policy, iOS/macOS differences, simulator). Keep Keychain in
   Swift via a callback/JSON session-store seam; store one versioned JSON blob
   under `kSecClassGenericPassword` with `kSecAttrAccessibleAfterFirstUnlockThisDeviceOnly`,
   not `kSecAttrSynchronizable`.
10. **Callback threading/re-entrancy** — UniFFI 0.33 callback protocols are
    `AnyObject, Sendable`; invoke off-main. Yield into a `Sendable`
    `AsyncStream.Continuation` (thread-safe), hop to `@MainActor` in consumer,
    call Rust `cancel()` from `onTermination`, make cancel idempotent, and never
    invoke Swift callbacks while holding a Rust lock (deadlock; cf. `ContainersCallback`
    doc and `RouteDeviationDetector` wrapper.
11. **`swift build` for iOS** — works for **simulator** with
    `--triple arm64-apple-ios17.0-simulator --sdk "$(xcrun --sdk iphonesimulator --show-sdk-path)"`
    (Swift 6.3.3 verified), but `swift test` is host-only; use
    `xcodebuild -scheme DokkApple-Package test -destination …` for package tests
    (Ferrostar pattern). Device builds / asset catalogs / signing still need
    `xcodebuild` + generated Xcode project. The `clang: warning: using sysroot for
    'MacOSX' but targeting 'iPhone'` during cross-build is benign.
12. **Rust deployment targets** — pass `MACOSX_DEPLOYMENT_TARGET=14.0` and
    `IPHONEOS_DEPLOYMENT_TARGET=17.0` when cargo-building slices so static libs
    match `.macOS(.v14)`/`.iOS(.v17)` and don't emit min-version linker warnings.
13. **iOS flat bundle Info.plist** — include `CFBundleIdentifier`/`CFBundleExecutable`,
    `LSRequiresIPhoneOS`, `MinimumOSVersion 17.0`, `UILaunchScreen` (empty dict),
    `UISupportedInterfaceOrientations`; ad-hoc codesign the `.app`; then
    `simctl boot` → `bootstatus -b` → `install` → `launch`. `simctl install`
    rejects a bare Mach-O; it requires a `.app` directory.
14. **Ferrostar's local-framework flag** — their `useLocalFramework` sed trick
    exists because a local binaryTarget path is only usable inside the package
    root; Dokk's layout (`apple/Binaries/…` inside `apple/` package) avoids the
    flag entirely. Do not copy their sed/CI check.
15. **Do not run `gh` non-interactively** (per CLAUDE.md); pause/push instructions
    printed for the user. No secrets in fixtures/plists; keep `DOKK_API_KEY` out
    of argv and Info.plist.

---

## 8. Verification evidence (smoke package `/tmp/spike-packaging/smoke`)

- Local xcframework + `.binaryTarget(name: "SmokeCoreFFI", path: "Binaries/SmokeCore.xcframework")`
  + Swift target `import SmokeCoreFFI` + SwiftUI `@main` executable:
  `swift build -c release` succeeded; FFI call returned `sum=5`.
- `swift build -c release --show-bin-path` → `/private/tmp/.../.build/arm64-apple-macosx/release`;
  resource bundle `Smoke_SmokeLib.bundle` appears there; generated accessor
  (`SmokeLib.build/DerivedSources/resource_bundle_accessor.swift`) checks
  `Bundle.main.bundleURL.appendingPathComponent("Smoke_SmokeLib.bundle")`.
- Assembled `build/SmokeCheck.app`: with bundle only in `Contents/Resources` →
  fatal "could not load resource bundle from …/SmokeCheck.app/Smoke_SmokeLib.bundle";
  with bundle at `SmokeCheck.app/Smoke_SmokeLib.bundle` → prints
  `resource=hello-from-resource`, `sum=5` (build-path copy hidden during test).
- Added `ios-arm64-simulator` slice to the xcframework; ran
  `swift build -c release --product SmokeApp --triple arm64-apple-ios17.0-simulator --sdk <iphonesimulator sdk>`
  → `Build of product 'SmokeApp' complete!`; binary `LC_BUILD_VERSION platform 7 minos 17.0`.
- Hand-built flat `build/SmokeApp-ios.app` + ad-hoc codesign →
  `xcrun simctl boot` + `bootstatus -b` + `install` (rc 0) + `launch` (PID 40931).
  Simulator terminated and shut down afterward.

## 9. Key references

- `application-services/megazords/ios-rust/Package.swift`, `build-xcframework.sh`,
  `generate-files.sh`, `Info.plist`, `README.md`, `docs/design/swift-package-manager.md`,
  `docs/adr/0003-swift-packaging.md`
- `application-services/components/fxa-client/src/storage.rs`,
  `src/internal/state_persistence.rs`, `components/sync15/src/engine/sync_engine.rs:148`,
  `components/fxcontainers/src/store.rs` (`ContainersCallback`),
  `components/support/rust-log-forwarder/src/lib.rs`,
  `components/support/tracing/src/lib.rs`, `components/context_id/src/callback.rs`,
  `CHANGELOG.md:786` (SwiftKeychainWrapper removal / PR #7150), per-component `uniffi.toml`
- `application-services/tools/uniffi-bindgen-library-mode/src/main.rs`
- `ferrostar/Package.swift`, `common/build-ios.sh`, `common/ferrostar/uniffi.toml`,
  `common/uniffi-bindgen-swift/src/main.rs`, `apple/Sources/UniFFI/ferrostar.swift`,
  `apple/Sources/FerrostarCore/FFIWrappers/RouteDeviationWrapper.swift`,
  `apple/Sources/FerrostarCore/Location.swift`,
  `apple/Sources/FerrostarCore/Speech/SpokenInstructionObserver.swift`,
  `apple/DemoApp/Ferrostar Demo-Info.plist`, `.github/workflows/ios.yml`,
  `justfile` (`test-ios`, `ios-sim-destination`)
- Local uniffi 0.33.0: `~/.../uniffi-0.33.0/src/cli/{mod,swift,uniffi_bindgen}.rs`;
  `~/.../uniffi_bindgen-0.33.0/src/bindings/swift/gen_swift/mod.rs`
  (`Config`, `ModuleMap`), `templates/{ModuleMapTemplate.modulemap,Protocol.swift,CallbackInterfaceImpl.swift}`
- External: swift-bundler (`https://github.com/moreSwift/swift-bundler`,
  `https://swiftbundler.dev/documentation/swift-bundler/creating-an-app/`),
  Apple `kSecUseDataProtectionKeychain` docs, `errSecMissingEntitlement`,
  TN3127 (code signing requirements).
