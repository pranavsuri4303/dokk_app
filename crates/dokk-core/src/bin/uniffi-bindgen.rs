//! `UniFFI` bindgen entry point for the Apple packaging pipeline (`make ffi`).
//!
//! Uses the dedicated Swift CLI of uniffi 0.33 (`uniffi_bindgen_swift`), the
//! only entry point that emits a modulemap and accepts `--module-name`
//! (the generic `generate` subcommand does neither). Invocation, per
//! `docs/spikes/apple-packaging.md`:
//!
//! ```text
//! cargo run -p dokk-core --bin uniffi-bindgen -- \
//!     <path-to-libdokk_core.a> <out-dir> \
//!     --swift-sources --headers --modulemap \
//!     --module-name DokkCoreFFI --modulemap-filename module.modulemap
//! ```
//!
//! `--xcframework` is deliberately NOT passed: the xcframework is assembled
//! with `xcodebuild -create-xcframework -library … -headers …`, which needs
//! the plain `module …` modulemap form, not `framework module …`.

fn main() {
    uniffi::uniffi_bindgen_swift();
}
