---
name: dokk-build-ffi
description: Rebuild the UniFFI XCFramework and regenerate Swift bindings into apple/Shared/Bindings. Use when the dokk-core FFI surface changes and the Apple apps need fresh bindings.
---

# Build FFI

Rebuild the Dokk FFI artifact. Follow `scripts/build-xcframework.sh` as the source of
truth; the steps below are the expected shape.

1. **Preflight** (repo root):
   ```sh
   source "$HOME/.cargo/env"   # if cargo is missing
   rustup target add aarch64-apple-darwin aarch64-apple-ios aarch64-apple-ios-sim
   ```
2. **Sanity gate before building fat binaries:**
   ```sh
   cargo check -p dokk-core
   cargo clippy -p dokk-core --all-targets -- -D warnings
   ```
   If `dokk-core` exposes anything that is not a flat, Swift-friendly type (async
   traits, generics, macOS-only types outside cfg gates — `docs/agents/_playbook.md` /
   SPEC.md crate table), stop and report; do not paper over it.
3. **Build + package:** run `./scripts/build-xcframework.sh` (equivalently `make ffi`),
   appending any extra targets or flags supplied with the invocation. It builds
   staticlibs for `aarch64-apple-darwin`, `aarch64-apple-ios`, and
   `aarch64-apple-ios-sim` and produces the XCFramework. Use generous timeouts; these
   are cold Rust builds.
4. **Regenerate Swift UniFFI bindings into `apple/Shared/Bindings`** exactly as the
   script does (do not hand-edit generated bindings afterward).
5. **Verify consumption:** confirm the XCFramework and bindings exist
   (`ls` the build output and `apple/Shared/Bindings`), and that
   `swift build --package-path apple` or an `xcodebuild` build of the macOS target
   resolves the new bindings. Report failures verbatim.
6. **Report:** targets built, XCFramework path, bindings regenerated, and whether the
   Swift side compiles. Do not commit generated binaries (they are gitignored); commit
   only tracked binding changes if the repo tracks them and a checkpoint
   (`dokk-checkpoint`) is invoked.
