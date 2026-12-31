# design — single-source tokens

Authority: root [`AGENTS.md`](../AGENTS.md) > this file.

`tokens.json` is the source. Generated outputs are never hand-edited.

## Read first

- `tokens.json`
- `tokens.schema.json`
- `scripts/gen-tokens.py`
- `icons/catalog.json`
- `scripts/gen-icons.py`
- `apple/DesignSystem/Theme/DokkTheme.swift`
- `design/generated/tokens.css`

## Own

`design/tokens.json`, `design/icons/`, `scripts/gen-tokens.py`, `scripts/gen-icons.py`, generated token and icon outputs.

## Never touch

App UI, Rust crates. Do not rename a live token without reporting it as breaking.

## Seams

- Generator is stdlib-only and byte-stable.
- Semantic names (`surface.secondary`), not literal color names, where the scheme allows.
- Control sizes live in `controlSize` (`xs`/`sm`/`md`/`lg`). Default is compact `sm`.
- Dark themes live in `color.themes` (`graphite`, `zinc`, `slate`, `ember`, `tide`, `forge`, `plum`, `harbor`, `ink`, `oled`). Each theme fills the same semantic and component keys. Optional `font.ui` / `font.mono` name `font.family` keys. `semantic.dark` stays the Graphite palette. Web applies Zinc by default via `data-theme`. Theme identities stay; new roles are filled for every theme in the same key order.
- Status roles (`statusSuccess`/`Warn`/`Danger`/`Info` + `onStatus*`) live in `color.semantic`. Overlay/code roles (`dialog*`, `menu*`, `tooltip*`, `switch*`, `codeDiff*`, `codeFindMark*`, `settingsCard*`) live in `color.component`.
- Settings modal metrics live in `layout.settings`. Radius adds `xxl` (20) and `panel` (28). `borderWidth.hairline` is 0.5.
- Icons are Lucide. Add a name to `icons/catalog.json`, vendor the SVG, run `make icons`.

## Gates

```sh
make tokens
make tokens-check
make icons
make icons-check
make contrast-check
```

Run the generator twice; the second `--check` must be clean.

## Stop

- Need a new token from an app lane → add it here, then regenerate.
- Non-stdlib import in the generator → reject.

## Security

No secrets or machine paths in tokens.
