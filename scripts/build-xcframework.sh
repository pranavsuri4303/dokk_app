#!/usr/bin/env bash
#
# build-xcframework.sh — Build DokkCore.xcframework from crates/dokk-core for
# macOS (arm64), iOS device (arm64) and iOS simulator (arm64), and generate the
# UniFFI Swift bindings into apple/Shared/Bindings/.
#
# Invoked by `make ffi`. Requires: rustup, cargo, xcodebuild.
# Static-library model: dokk-core builds as crate-type ["staticlib"] per target
# (libdokk_core.a); the xcframework carries the .a slices plus the UniFFI C header.
#
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

# --- Configuration -----------------------------------------------------------
CRATE="dokk-core"                  # workspace member producing the FFI boundary
LIB_NAME="dokk_core"               # Rust static lib -> libdokk_core.a
MODULE_NAME="DokkCore"             # Swift module name for generated bindings
BUILD_DIR="$REPO_ROOT/build"
XCFW="$BUILD_DIR/DokkCore.xcframework"
INTERMEDIATES="$BUILD_DIR/xcframework"
BINDINGS_DIR="$REPO_ROOT/apple/Shared/Bindings"

TARGETS=(
    aarch64-apple-darwin       # macOS (Apple Silicon)
    aarch64-apple-ios          # iOS device (Apple Silicon)
    aarch64-apple-ios-sim      # iOS simulator (Apple Silicon)
)

log() { printf '==> %s\n' "$*"; }
die() { printf 'error: %s\n' "$*" >&2; exit 1; }

command -v cargo  >/dev/null 2>&1 || die "cargo not found on PATH (see rust-toolchain.toml)"
command -v rustup >/dev/null 2>&1 || die "rustup not found on PATH"
command -v xcodebuild >/dev/null 2>&1 || die "xcodebuild not found — install the Xcode command line tools"

# --- Stage 1: ensure Rust targets are installed -------------------------------
# Adds only the Apple targets that are missing; harmless on a fresh checkout.
for target in "${TARGETS[@]}"; do
    if ! rustup target list --installed | grep -q "^${target}\$"; then
        log "rustup target add ${target}"
        rustup target add "${target}"
    fi
done

# --- Stage 2: build a static library per target -------------------------------
for target in "${TARGETS[@]}"; do
    log "cargo build -p ${CRATE} --release --target ${target}"
    cargo build -p "${CRATE}" --release --target "${target}"
    [[ -f "target/${target}/release/lib${LIB_NAME}.a" ]] \
        || die "expected static lib target/${target}/release/lib${LIB_NAME}.a was not produced"
done

# --- Stage 3: UniFFI Swift bindings + C header --------------------------------
# TODO(m2): this stage assumes dokk-core wires up the standard UniFFI
# bindgen binary. crates/dokk-core already has uniffi = "0.33" with the "cli"
# feature, so only the bin target remains:
#
#   # Cargo.toml (crates/dokk-core)
#   [[bin]]
#   name = "uniffi-bindgen"
#   path = "src/bin/uniffi-bindgen.rs"   # fn main() { uniffi::cli::run() }
#
# If that bin target does not exist yet, fail with a pointer instead of
# silently skipping bindings generation (a silent no-op ships a broken app).
log "checking for uniffi-bindgen bin target in ${CRATE}"
if ! cargo run -p "${CRATE}" --bin uniffi-bindgen -- --version >/dev/null 2>&1; then
    die "uniffi-bindgen is not wired into ${CRATE} yet.
       Add a bin target named 'uniffi-bindgen' (plus the UniFFI scaffolding /
       UDL) as described in the TODO above and the UniFFI Swift tutorial:
       https://mozilla.github.io/uniffi-rs/latest/tutorial/swift_project.html,
       then re-run 'make ffi'."
fi

rm -rf "$INTERMEDIATES"
mkdir -p "$INTERMEDIATES"
HEADERS_DIR="$INTERMEDIATES/Headers"

# Bindings are generated from one slice's static lib; the Swift sources and the
# C header are identical across targets (arm64 only here).
log "generating UniFFI Swift bindings from ${TARGETS[2]} build"
cargo run -p "${CRATE}" --bin uniffi-bindgen -- generate \
    --library "target/${TARGETS[2]}/release/lib${LIB_NAME}.a" \
    --language swift \
    --module-name "${MODULE_NAME}" \
    --out-dir "$INTERMEDIATES/bindings"

mkdir -p "$HEADERS_DIR"
# uniffi-bindgen emits <Module>.swift plus one or more .h files (FFI header).
find "$INTERMEDIATES/bindings" -name '*.h' -exec cp {} "$HEADERS_DIR/" \;
[[ -n "$(ls -A "$HEADERS_DIR" 2>/dev/null)" ]] || die "no C headers were generated in $INTERMEDIATES/bindings"

# Drop the Swift bindings where Package.swift's DokkShared target will pick them
# up (apple/Shared/Bindings/, gitignored).
mkdir -p "$BINDINGS_DIR/${MODULE_NAME}"
find "$INTERMEDIATES/bindings" -name '*.swift' -exec cp {} "$BINDINGS_DIR/${MODULE_NAME}/" \;
log "Swift bindings -> ${BINDINGS_DIR#${REPO_ROOT}/}/${MODULE_NAME}"

# --- Stage 4: assemble the XCFramework ----------------------------------------
# One -library/-headers pair per target slice; xcodebuild infers platform from
# each archive's build version load command (os vs. simulator).
log "creating ${XCFW#${REPO_ROOT}/}"
rm -rf "$XCFW"
XCF_ARGS=()
for target in "${TARGETS[@]}"; do
    XCF_ARGS+=(-library "target/${target}/release/lib${LIB_NAME}.a" -headers "$HEADERS_DIR")
done
xcodebuild -create-xcframework "${XCF_ARGS[@]}" -output "$XCFW"

log "done: ${XCFW#${REPO_ROOT}/}"
log "next: link DokkCore.xcframework into the app targets and swap MockDokkBridge"
log "      for a DokkCoreBridge in apple/Shared/DokkBridge.swift (Milestone 2)"
