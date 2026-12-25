#!/usr/bin/env bash
#
# build-xcframework.sh — Build DokkCore.xcframework from crates/dokk-core for
# macOS (arm64), iOS device (arm64) and iOS simulator (arm64), and generate the
# UniFFI Swift bindings into apple/Bindings/.
#
# Invoked by `make ffi`. Requires: rustup, cargo, xcodebuild.
# Static-library model: dokk-core builds as crate-type ["staticlib"] per target
# (libdokk_core.a); each xcframework slice carries the .a plus the UniFFI C
# header and module.modulemap in its Headers/ directory.
#
# Packaging details are binding per docs/spikes/apple-packaging.md:
#   - bindgen uses the dedicated Swift CLI (uniffi::uniffi_bindgen_swift via
#     the dokk-core `uniffi-bindgen` bin); the generic `generate` subcommand
#     has no --module-name and emits no modulemap in uniffi 0.33.
#   - --xcframework is OMITTED: `xcodebuild -create-xcframework -library …
#     -headers …` slices need the plain `module …` modulemap form.
#   - outputs live inside the SwiftPM package root (apple/) so Lane 1.5's
#     .binaryTarget(path:) can reference them; both outputs are gitignored.
#
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

# --- Configuration -----------------------------------------------------------
CRATE="dokk-core"                  # workspace member producing the FFI boundary
LIB_NAME="dokk_core"               # Rust static lib -> libdokk_core.a
FFI_MODULE_NAME="DokkCoreFFI"      # = uniffi.toml ffi_module_name = modulemap module = binaryTarget name
BINDINGS_DIR="$REPO_ROOT/apple/Bindings"                    # generated Swift (target DokkCore, Lane 1.5)
XCFW_DIR="$REPO_ROOT/apple/Binaries/DokkCore.xcframework"   # local binaryTarget path
INTERMEDIATES="$REPO_ROOT/build/xcframework"
# Honor CARGO_TARGET_DIR (gate.sh shares one target dir across worktrees).
TARGET_DIR="$(cargo metadata --no-deps --format-version 1 \
    | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')"

TARGETS=(
    aarch64-apple-darwin       # macOS (Apple Silicon)
    aarch64-apple-ios          # iOS device (Apple Silicon)
    aarch64-apple-ios-sim      # iOS simulator (Apple Silicon)
)

# Match apple/Package.swift platforms (.macOS("26.0") / .iOS("26.0")) so the
# static libs' min-OS load commands agree with the Swift package (spike §7.12).
export MACOSX_DEPLOYMENT_TARGET=26.0
export IPHONEOS_DEPLOYMENT_TARGET=26.0

log() { printf '==> %s\n' "$*"; }
die() { printf 'error: %s\n' "$*" >&2; exit 1; }

command -v cargo  >/dev/null 2>&1 || die "cargo not found on PATH (see rust-toolchain.toml)"
command -v rustup >/dev/null 2>&1 || die "rustup not found on PATH"
command -v xcodebuild >/dev/null 2>&1 || die "xcodebuild not found — install the Xcode command line tools"

# --- Stage 1: ensure Rust targets are installed -------------------------------
# Adds only the Apple targets that are missing; harmless on a fresh checkout.
for target in "${TARGETS[@]}"; do
    if ! grep -q "^${target}\$" < <(rustup target list --installed); then
        log "rustup target add ${target}"
        rustup target add "${target}"
    fi
done

# --- Stage 2: build a static library per target -------------------------------
# --lib keeps the host-only uniffi-bindgen bin out of the cross builds.
for target in "${TARGETS[@]}"; do
    log "cargo build -p ${CRATE} --lib --release --target ${target}"
    cargo build -p "${CRATE}" --lib --release --target "${target}"
    [[ -f "${TARGET_DIR}/${target}/release/lib${LIB_NAME}.a" ]] \
        || die "expected static lib ${TARGET_DIR}/${target}/release/lib${LIB_NAME}.a was not produced"
done

# --- Stage 3: UniFFI Swift bindings + C header + modulemap --------------------
# Bindings are generated from one slice's static lib; the Swift sources, the
# C header and the modulemap are identical across targets (arm64 only here).
rm -rf "$INTERMEDIATES"
mkdir -p "$INTERMEDIATES/bindings" "$INTERMEDIATES/headers"

log "generating UniFFI Swift bindings from ${TARGETS[2]} build"
cargo run -p "${CRATE}" --bin uniffi-bindgen -- \
    "${TARGET_DIR}/${TARGETS[2]}/release/lib${LIB_NAME}.a" \
    "$INTERMEDIATES/bindings" \
    --swift-sources --headers --modulemap \
    --module-name "${FFI_MODULE_NAME}" \
    --modulemap-filename module.modulemap

# Swift sources -> apple/Bindings/ (the DokkCore target's sources, Lane 1.5).
mkdir -p "$BINDINGS_DIR"
cp "$INTERMEDIATES"/bindings/*.swift "$BINDINGS_DIR"/
# Header + modulemap -> one staging dir copied flat into every slice's Headers/.
cp "$INTERMEDIATES"/bindings/*.h "$INTERMEDIATES/headers"/
cp "$INTERMEDIATES/bindings/module.modulemap" "$INTERMEDIATES/headers"/
[[ -f "$INTERMEDIATES/headers/${FFI_MODULE_NAME}.h" ]] \
    || die "no ${FFI_MODULE_NAME}.h was generated in $INTERMEDIATES/bindings"
[[ -f "$INTERMEDIATES/headers/module.modulemap" ]] \
    || die "no module.modulemap was generated in $INTERMEDIATES/bindings"
log "Swift bindings -> ${BINDINGS_DIR#"${REPO_ROOT}/"}"

# --- Stage 4: assemble the XCFramework ----------------------------------------
# One -library/-headers pair per target slice; xcodebuild infers platform from
# each archive's build version load command (os vs. simulator). -headers copies
# the staging dir flat into each slice, so module.modulemap rides along.
log "creating ${XCFW_DIR#"${REPO_ROOT}/"}"
rm -rf "$XCFW_DIR"
mkdir -p "$(dirname "$XCFW_DIR")"
XCF_ARGS=()
for target in "${TARGETS[@]}"; do
    XCF_ARGS+=(-library "${TARGET_DIR}/${target}/release/lib${LIB_NAME}.a" -headers "$INTERMEDIATES/headers")
done
xcodebuild -create-xcframework "${XCF_ARGS[@]}" -output "$XCFW_DIR"

log "done: ${XCFW_DIR#"${REPO_ROOT}/"}"
log "next: Lane 1.5 wires binaryTarget ${FFI_MODULE_NAME} + the DokkCore bindings target in apple/Package.swift"
