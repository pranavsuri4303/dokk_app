# Changelog

All notable changes to Dokk. Format: [Keep a Changelog](https://keepachangelog.com/en/1.1.0/);
versioning: [SemVer](https://semver.org/) (0.x during the full-client port;
1.0 at M4 exit). Single version source: `[workspace.package]` in `Cargo.toml`.

## [Unreleased]

### Added
- Per-domain API contract slices with vendor citations + `make contract` aggregator
- Release machinery: parallel platform builds, manifest + checksums (`make release`)
- CI: wasm32 readiness, Swift build/test, secret scan, branch policy, token grep
- Worker kit: invariants pack, per-crate AGENTS.md, coverage matrix, lane skills
- `socketio-next =0.2.1` pinned behind native-only `realtime` feature (MSRV 1.85)

## [0.1.0] - unreleased

### Added
- Shared Rust core: `dokk-owui` (PKCE auth primitives, chats list/get with DAG
  flattening, models list, SSE completions), `dokk-core` UniFFI boundary,
  `dokk-cli` (`dokk` binary), `dokk-local` macOS tools scaffold
- SwiftUI macOS/iOS skeletons with single-source design tokens
- XCFramework packaging (`make ffi`)