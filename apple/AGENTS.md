# apple — SwiftUI macOS and iOS

Authority: root [`AGENTS.md`](../AGENTS.md) > [`docs/agents/_invariants.md`](../docs/agents/_invariants.md) > this file.

Native UI over generated UniFFI bindings and `DokkTheme` tokens. Floors: macOS 26, iOS 26.

## Read first

- `DesignSystem/` — theme, components, gallery (`DokkDesignSystem`; no DokkCore, no login)
- `Shared/DokkBridge.swift` — UI protocol + mock
- `Bridge/DokkCoreBridge.swift` — real bridge
- `Shared/Features/Chat/` — streaming exemplar
- `Shared/Features/Files/` — read-only workspace-files browser (`WorkspaceFilesView` / `FilePreviewView`)
- `Package.swift`, `project.yml`, `project-ios.yml`

## Own

`apple/Shared/Features/<Domain>/**`, related views/models/tests, lane-declared bridge edits.

## Never touch

`Package.swift`, generated `Bindings/` and `Binaries/`, `DesignSystem/Theme/DokkTheme.swift`, `design/tokens.json`.

## Seams

- Bindings live in `apple/Bindings/` after `make ffi`. Fresh worktrees must run `make ffi` first.
- `DokkDesignSystem` owns Theme, Components, Gallery, font registration, and gallery-only UI molecules. It must not import DokkCore.
- `DokkShared` owns Features, app Views, models, `DokkAppShell`, and `DokkBridgeProtocol`. It depends on `DokkDesignSystem` + `DokkCore`.
- `DokkGalleryMac` / `DokkGalleryiOS` depend only on `DokkDesignSystem` and show `GalleryView` with no login.
- View models are `@Observable`, protocol-injected, Swift Testing.
- Tokens only. Missing token → design-system, never a hardcoded color or spacing.
- Icons from `DokkIcon` and the generated Lucide catalog. Native `List`/`Label` chrome uses the same names.
- Dark is the default. Follow `.agents/skills/dokk-ui/SKILL.md` and `.agents/skills/dokk-swiftui/SKILL.md`.
- One public view/model per file.
- Workspace files ride `DokkBridgeProtocol` (`listWorkspaceFiles` / `statWorkspaceFile` / `readWorkspaceFileText` / `readWorkspaceFileRaw` / `searchWorkspaceFiles`); wire types stay behind the flat `DokkWorkspace*` records (P2).

## Gates

```sh
make ffi
swift build --package-path apple
swift build --package-path apple --product DokkGalleryMac
swift test --package-path apple
make swift-lint
make ui-tokens-check
make check
```

## Stop

- Missing FFI method → rust-core / integrator, no handwritten FFI.
- P4: distinct loading/empty/error, cancellation, keyboard, a11y.
- Wire types never reach SwiftUI (P2).

## Security

Zero tokens in Swift source or fixtures (R9). Keychain on device; DEBUG-sim may use `FileSessionStore`.
