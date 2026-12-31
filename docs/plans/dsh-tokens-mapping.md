# DSH → Dokk design-token mapping

> **Status:** Wave-0 research artifact. **2026-12-31:** treated as a proposal, not landed truth. Wave 1 applied an in-scope subset (status roles, overlay/code/diff component colors, settings layout, radius 20/28, hairline, component anatomy) and kept the original Dokk theme identities. Named theme `harbor` remaps the DSH dark canvas/layers/accent onto the same Dokk token keys; it does not import DSH CSS variables. Unused terminal/CUA/onboarding/illustration/chart/macOS-glass keys and a wholesale DSH palette rewrite were not imported.
>
> **T0 (2026-12-31):** Plan §2 spacing/type/layout/control/component-anatomy keys landed in `design/tokens.json` and regenerated CSS/Swift. Schema now allows `layout.sidebar.collapsedWidth`, `layout.content.minWidth`/`widthRatio`, `layout.frame`/`rightbar`/`composer`, expanded component anatomy, and root `cornerShape`. New semantic roles `onSurfaceTertiary`, `userBubbleHighlight`, `statusSuccessPrimary`, `statusWarnPrimary`, and `statusDangerPrimary` are filled for light, dark, and every named theme. `color.alpha` is still unlanded; Wave 1 opaque stand-ins remain. Light status primaries and light `onSurfaceTertiary` use contrast-safe values rather than the DSH 2–3.7:1 inks.
>
> **DSH authority:** `@deepseek-ai/dsh-client-ui-theme` v0.4.0-rc.1 (`/tmp/deepseek-harness/packages/client/ui-theme/src/styles/`). DSH has no token JSON; the CSS sheets are the authority.
>
> **Dokk authority:** `design/tokens.json` (v0.5.0), `design/tokens.schema.json`, `scripts/gen-tokens.py`, `scripts/check-contrast.py`, `docs/plans/dsh-port-research-2026-12-28.md` §2.2–2.3.

## Sources read

| Area | DSH source |
|---|---|
| Static palette, `--dsw-alias-*`, `--dsw-specific-*`, macOS overrides | `packages/client/ui-theme/src/styles/design-platform.css:1-517` |
| Radius, font stacks, motion/variant durations | `packages/client/ui-theme/src/styles/base.css:1-39` |
| Shadows, elevation trio, type ramp, think gradients | `packages/client/ui-theme/src/styles/gradient-shadow-text.css:1-275` |
| Corner curve, focus ring | `corner-shape.css:1-26`, `focus.css:1-21` |
| Syntax palette | `shiki.css:1-31` |
| Onboarding colours/gradients | `onboarding.css:1-16` |
| Scrollbar skin/rebinding | `scrollbar.css:1-112` |
| Rules | `docs/web-styling.md`, `docs/ui-radius.md`, `packages/client/ui-theme/README.md` |
| Component anatomy | `ui-primitives` `Menu`/`MenuSurface`/`Modal`/`Tooltip`/`Toast`/`Switch`/`Pill`/`Tag`/`SegmentedControl`/`SegmentedTabs`/`DiffBlock`/`TerminalBlock`/`Button`/`Input`/`CodeBlock`/`CodeCard`/`ShortcutKeys`/`StateDot`; `ui-approval/ApprovalPanel`; `ui-deliverables/FileDiff`; `ui-tool/ToolRow`+`ToolDetails`+`ToolCallTree`+`AskQuestionCard`; `ui-settings-general/SettingsRoot`+`GeneralSection`; `ui-theme/FontSizeRow`; `ui-sidebar-terminal/terminal.module.css` |

**Reading the tables.** `L` = light, `D` = dark. Values are resolved through every `var()` chain and `color-mix(in srgb, …)` with sRGB rounding (exactly what the browser computes; colour-mix results are rounded to the nearest 8-bit channel, so ±1 per channel vs. a browser can occur on `label-deep-diving*`, `tooltip-key-bg` and `onboarding-*`). **EXISTS** = the Dokk destination path already exists (the proposed value changes); **NEW** = the key does not exist yet. `rgba()`/alpha values cannot enter `color.semantic` or `color.component` today — they go to a new `color.alpha` section (see §2 and §4). All destination paths are written in full (`color.semantic.*`, `color.component.*`, `color.alpha.*`, `color.code.*`, `radius.*`, …).

## 1. Material formula recap (the values that make DSH look clean)

- **Ink, not colour.** Canvas `#ffffff` light / `#151517` dark (`--dsw-alias-bg-base`); three lifted layers are all white in light and `#232324` / `#2c2c2e` / `#353638` in dark (`--dsw-alias-bg-layer-1/2/3`); secondary ink `#61666b` / `#cfd3d6`, tertiary `#81858c` / `#adb2b8`, caption `#adb2b8` / `#81858c`; modules/tracks use `#f5f6f7` / `#353638` (`--dsw-alias-bg-module-platform`).
- **One blue accent, reserved.** `--dsw-alias-state-business-primary` = **`#4176E6` light / `#7AAAFF` dark** drives focus ring, links, `statusInfo*`, and `--dsw-alias-button-info-fill` (send). Primary buttons and switch tracks are monochrome ink (`brand-primary` `#0f1115` / `#f9fafb`); the only other blue is the brand accent `--dsw-alias-brand-primary-new-colorprimary-new-color` (`#4176E6` / `#5686FE`).
- **Hairlines, not borders.** Neutral borders are **0.5 px** and alpha-driven: `border-l1` 4% / 6%, `border-l2` 10% / 12%, `border-l3` 12% / 16%, `border-l4` 16% / 20% (light / dark). The web publishes `--dsh-hairline-width = max(1, floor(0.5 × dpr)) / dpr` on the root (`ui-theme/src/client/styles.ts:5-35`); dashed/state borders stay 1 px; settings cards draw a real `0.5px solid border-l4`.
- **Elevation = baked-in hairline + two faint soft layers.** `--dsw-elevation-stroke` is `0 0 0 0.5px <stroke-color>`; `panel` / `prominent` / `soft` prepend it to two low-alpha shadows (e.g. prominent: `0 3px 8px rgba(0,0,0,.04), 0 0 20px rgba(0,0,0,.05)`); stroke colour is `border-l4` by default. Elevated surfaces set `border: 0` and never pair an `alias-border-*` with an elevation shadow. Menus add `backdrop-filter: blur(40px) saturate(150%)` over a translucent fill (70% light / 64% dark; macOS overlays 94%), and modal masks keep `--dsw-mask-blur: none`.
- **Radius 4 / 8 / 12 / 16 / 20 / 28 + superellipse.** `--dsw-radius-xs/sm/md/lg/xl/panel` = 4/8/12/16/20/28; every rounded surface inherits global `corner-shape: superellipse(1.5)` inside `@supports` (`corner-shape.css`), while circles/capsules pair `corner-shape: round`; menus 16 outer / 4 pad / 12 items (compact 12/4/8), settings card R20, panel/composer/dialog R28.
- **System-first type, ≤ 500 in feature UI.** Base **14/22**, rows **13/20**, small **12/18**, captions **11/14**; 400/500 only in feature UI (600/700 appear in markdown headings/strong and the 24/32 heading). UI stack starts `-apple-system, BlinkMacSystemFont`; code `'SF Mono', 'JetBrains Mono', …`; Montserrat (300/400/500) only for brand text. Line heights are px-derived from the 10–22 px content-size axis (`--dsh-content-font-size`, default 14) and the code axis (`--dsh-code-font-size`, default 11).
- **Status owns its own tokens.** `state-success-*` (`#22c55e` / `#4ed17e` / `#e6faed`·`#233c2c`), `state-warn-*` (`#f59e0b` / `#f7ad31` / `#dd8629` / `#fef5e7`·`#27241f`), `state-error-*` (`#ec1313` L / `#f25a5a` D, secondary `#f25a5a`), `state-business-*` (`#4176E6`/`#7AAAFF`, tertiary `#e4edfd`·`#34415b`), `state-done-primary` violet, `state-idle-primary` neutral. Components never borrow accent/border roles for state.
- **Code / diff / selection have their own material.** Code blocks R16 on `#f9fafb` / `#1b1b1c` (`markdown-code-block`), inline code `#fafafa` / `#292929`, diff fills `rgba(green,8%/12%)` and `rgba(red,8%/12%)`, file-diff bg/gutter/marker trio (e.g. light added `#e6f4e7` / `#edf7ed` / `#01a241`), shiki syntax palette, document selection `rgba(blue-500, 40%)`; focus ring 2 px in the one blue, offsets component-owned.

## 2. Dokk's surface today, and what has to change to host this

Current `design/tokens.json` (v0.5.0) has: 8 primitive families, **28 `color.semantic` roles** (light/dark/contrastPairs), **33 `color.component` roles**, **5 dark themes** (`graphite`, `zinc`, `slate`, `ember`, `tide`; each mirrors the semantic+component key set in the same order), `spacing`, `radius` (5 keys), `borderWidth`, `iconSize`, `motion`, `opacity`, `lineHeight` (7 unitless multipliers), `elevation.shadow` (3 CSS strings), `zIndex`, `density`, `hitTarget`, `controlSize`, `layout`, `font` (family/size/weight/style), and 6 `component` anatomy entries.

Schema + generator constraints found (all verified against `design/tokens.schema.json` and `scripts/gen-tokens.py`):

1. `color.semantic.light`/`.dark` and `color.component.light`/`.dark` accept **`#rrggbb` only** (schema pattern; `check_hex` also allows `"transparent"`); Swift's `dynamicColor(light:dark:)` is alpha-free. → translucent DSH tokens need a new `color.alpha` section (light/dark, `rgba()`/`transparent`), emitted as `--dokk-alpha-*` + alpha-aware Swift colours.
2. `color.semantic.light`, `.dark`, every theme's `semantic` and every theme's `component` must have **identical key names in identical order** (`gen-tokens.py:313, 343, 366-368`). Every new semantic/component role therefore multiplies by 6 (light + dark + 5 themes). Recommendation in §5: relax themes to sparse overrides, or script-fill.
3. `color.primitive` stops must match `^[0-9]{1,4}$` → DSH's `deepseek-700-delete`, `blue-50p`, `green-500-a08/a12`, `red-400-a12`, `red-600-a08` cannot be primitive stops. DSH `neutral-*` **collides** with Dokk's live `neutral` family (different values).
4. `color.themes` requires ≥ 5 entries; `color.themes.<id>.component` values are free strings in schema but `check_hex` restricts to hex/transparent in the generator.
5. `elevation` is `{ "shadow": { key: "css string" } }` only (`additionalProperties: false`); the generator emits only `--dokk-elevation-shadow-*` in `:root`, and Swift only `Elevation.Shadow: String`. → no native shadow spec, no per-mode stroke colour, no material/backdrop tokens.
6. `component` is a **closed** list of 6 components with fixed property sets; the generator itself accepts any key/value object. → 15 new anatomy entries require a schema change.
7. `font.style` has no italic flag; `lineHeight` is a unitless multiplier while DSH leading is px. → approximate with new ratio keys (below) or add a `lineHeightPx`/`italic` field.
8. The root object is closed (`additionalProperties: false`); `radius`, `borderWidth`, `iconSize`, `opacity`, `lineHeight`, `font.size`, `font.weight`, `font.style`, `font.family`, `motion.duration`, `motion.easing`, `zIndex` are open maps → additive keys need no schema change.
9. The generator emits `color.semantic` and `color.component` only for light/dark/themes; new sections (`color.alpha`, `color.code`, `cornerShape`, `gradient`, `elevation.native/stroke/material`) need emitter support in **both** `render_swift` and `render_css`.
10. `make tokens` is byte-stable/idempotent; `make tokens-check` fails on drift; `make contrast-check` checks the `contrastPairs` arrays in both modes for every theme. Evidence that this mapping keeps existing pairs green is in §5.


## 3. Mapping tables

### 3.1 (a) Core colour — DSH alias / specific → Dokk colour surface

#### 3.1.1 `color.semantic` — existing roles (EXISTS, value changes)

| Dokk role | DSH token | Value (L / D) | Status | Note |
|---|---|---|---|---|
| `background` | `--dsw-alias-bg-base` | L `#ffffff` · D `#151517` | EXISTS | page canvas; value change #f4f6f8 → #ffffff in light |
| `surface` | `--dsw-alias-bg-layer-1` | L `#ffffff` · D `#232324` | EXISTS | first lifted layer (primary content surface) |
| `surfaceRaised` | `--dsw-alias-bg-layer-2` | L `#ffffff` · D `#2c2c2e` | EXISTS | cards, dialogs, menus, settings cards |
| `surfaceDim` | `--dsw-specific-sidebar-fill` | L `#f9fafb` · D `#1b1b1c` | EXISTS | recessed sidebar / code surface |
| `surfaceContainerLowest` | `--dsw-alias-bg-base` | L `#ffffff` · D `#151517` | EXISTS | M3 container ramp collapses to bg-base in light (DSH has one white canvas) |
| `surfaceContainerLow` | `--dsw-alias-bg-layer-1` | L `#ffffff` · D `#232324` | EXISTS |  |
| `surfaceContainer` | `--dsw-alias-bg-layer-2` | L `#ffffff` · D `#2c2c2e` | EXISTS |  |
| `surfaceContainerHigh` | `--dsw-alias-bg-layer-3` | L `#ffffff` · D `#353638` | EXISTS | nested surface (segmented indicator, solid-tag ink bg) |
| `surfaceContainerHighest` | `--dsw-alias-bg-module-platform` | L `#f5f6f7` · D `#353638` | EXISTS | chip/track/stepper fill; in dark == layer-3 (#353638) |
| `onBackground` | `--dsw-alias-label-primary` | L `#0f1115` · D `#f9fafb` | EXISTS |  |
| `onSurface` | `--dsw-alias-label-primary` | L `#0f1115` · D `#f9fafb` | EXISTS |  |
| `onSurfaceSecondary` | `--dsw-alias-label-secondary` | L `#61666b` · D `#cfd3d6` | EXISTS | AA 5.80:1 light / 12.11:1 dark |
| `onSurfaceMuted` | `--dsw-alias-label-secondary` | L `#61666b` · D `#cfd3d6` | EXISTS | mapped to DSH secondary ink to keep the 4.5:1 muted pairs green; DSH tertiary is 3.71:1 — see onSurfaceTertiary |
| `accent` | `--dsw-alias-brand-primary` | L `#0f1115` · D `#f9fafb` | EXISTS | monochrome ink primary (DSH has no indigo); value change |
| `onAccent` | `--dsw-alias-label-primary-foreground` | L `#ffffff` · D `#0f1115` | EXISTS | ink on primary fill |
| `outline` | `--dsw-alias-label-tertiary` | L `#81858c` · D `#adb2b8` | EXISTS | opaque solid stand-in for DSH hairline borders; 3.71:1 light / 8.54:1 dark (pair 3.0) |
| `outlineVariant` | `--dsw-alias-label-tertiary` | L `#81858c` · D `#adb2b8` | EXISTS | same ink as outline; keeps the 3.0 pair green where DSH border-l3/l4 alpha cannot |
| `focusRing` | `--dsw-alias-state-business-primary` | L `#4176e6` · D `#7aaaff` | EXISTS | one blue accent: focus; 4.23:1 light / 7.83:1 dark (pair 3.0) |
| `userBubble` | `--dsw-specific-bubble` | L `#edf3fe` · D `#2c2c2e` | EXISTS |  |
| `onUserBubble` | `--dsw-alias-label-primary` | L `#0f1115` · D `#f9fafb` | EXISTS |  |
| `assistantBubble` | `--dsw-alias-bg-base` | L `#ffffff` · D `#151517` | EXISTS | DSH assistant output sits directly on bg-base |
| `onAssistantBubble` | `--dsw-alias-label-primary` | L `#0f1115` · D `#f9fafb` | EXISTS |  |
| `codeSurface` | `--dsw-alias-markdown-code-block` | L `#f9fafb` · D `#1b1b1c` | EXISTS | see (c) |
| `onCodeSurface` | `--dsw-alias-label-primary` | L `#0f1115` · D `#f9fafb` | EXISTS |  |
| `toolEventSurface` | `--dsw-alias-markdown-code-block` | L `#f9fafb` · D `#1b1b1c` | EXISTS | tool cards reuse code surface; teal placeholder removed |
| `onToolEventSurface` | `--dsw-alias-label-primary` | L `#0f1115` · D `#f9fafb` | EXISTS |  |
| `citationSurface` | `--dsw-alias-markdown-citation` | L `#ebeef2` · D `#353638` | EXISTS | see (c) |
| `onCitationSurface` | `--dsw-alias-label-primary` | L `#0f1115` · D `#f9fafb` | EXISTS |  |

#### 3.1.2 `color.semantic` — new roles (NEW)

The 13 status roles are listed in §3.2; the two markdown-code roles (`codeBanner`, `inlineCode`) are listed in §3.3.1. This table shows the remaining 18.

| DSH token | Value (L / D) | Dokk destination | Status | Note |
|---|---|---|---|---|
| `--dsw-alias-border-selected` | L `#adb2b8` · D `#adb2b8` | `color.semantic.borderSelected` | NEW | selected choice-card border (#adb2b8 both) |
| `--dsw-alias-brand-primary-new-colorprimary-new-color` | L `#4176e6` · D `#5686fe` | `color.semantic.brandAccent` | NEW | the blue brand accent (#4176E6 / #5686FE); distinct from link/focus dark value |
| `--dsw-alias-bg-document-preview` | L `#ebeef2` · D `#151517` | `color.semantic.documentPreview` | NEW |  |
| `--dsw-alias-interactive-bg-hover-solid` | L `#f1f3f5` · D `#353638` | `color.semantic.hoverSolid` | NEW | opaque hover stand-in; translucent pair lives in color.alpha |
| `--dsw-alias-link` | L `#4176e6` · D `#7aaaff` | `color.semantic.link` | NEW | one blue accent: links |
| `--dsw-alias-bg-multi-select` | L `#f5f6f7` · D `#212123` | `color.semantic.multiSelect` | NEW |  |
| `--dsw-alias-label-on-color` | L `#ffffff` · D `#ffffff` | `color.semantic.onColor` | NEW | white ink on saturated fills (#ffffff both modes) |
| `--dsw-alias-label-document-preview` | L `#61666b` · D `#cfd3d6` | `color.semantic.onDocumentPreview` | NEW |  |
| `--dsw-alias-label-primary-bluish` | L `#0e3074` · D `#f9fafb` | `color.semantic.onSurfaceAccent` | NEW | hero/welcome blue ink |
| `--dsw-alias-label-caption` | L `#adb2b8` · D `#81858c` | `color.semantic.onSurfaceCaption` | NEW | caption/placeholder ink; 2.13:1 on white — not a text pair |
| `--dsw-alias-label-dimmed` | L `#e1e5ee` · D `#43454a` | `color.semantic.onSurfaceDimmed` | NEW | low-emphasis / disabled ink (below AA by design) |
| `--dsw-alias-label-primary-inverted` | L `#ffffff` · D `#353638` | `color.semantic.onSurfaceInverted` | NEW |  |
| `--dsw-alias-label-primary-dimmed` | L `#151517` · D `#ebeef2` | `color.semantic.onSurfaceSoft` | NEW | dark menu-icon / queue text ink |
| `--dsw-alias-label-tertiary` | L `#81858c` · D `#adb2b8` | `color.semantic.onSurfaceTertiary` | NEW | DSH tertiary ink; 3.71:1 on white — NOT added to contrastPairs |
| `--dsw-alias-bg-overlay` | L `#e9ecf2` · D `#61666b` | `color.semantic.overlayFill` | NEW |  |
| `--dsw-alias-bg-presentation-stage` | L `#000000` · D `#000000` | `color.semantic.presentationStage` | NEW | #000000 both modes |
| `--dsw-specific-sidebar-fill` | L `#f9fafb` · D `#1b1b1c` | `color.semantic.sidebar` | NEW | explicit sidebar role; same value as surfaceDim and markdown-code-block |
| `--dsw-specific-bubble-highlight` | L `#d3e2ff` · D `#43454a` | `color.semantic.userBubbleHighlight` | NEW |  |

#### 3.1.3 `color.component` — existing roles (EXISTS, value changes or retained)

| DSH token | Value (L / D) | Dokk destination | Status | Note |
|---|---|---|---|---|
| `--dsw-alias-button-primary-fill` | L `#0f1115` · D `#f9fafb` | `color.component.buttonPrimaryBg` | EXISTS | value change from indigo #4f46e5 to ink |
| `--dsw-alias-label-primary-foreground` | L `#ffffff` · D `#0f1115` | `color.component.buttonPrimaryFg` | EXISTS |  |
| `--dsw-alias-button-primary-hover` | L `#43454a` · D `#ebeef2` | `color.component.buttonPrimaryHoverBg` | EXISTS |  |
| `--dsw-alias-button-primary-hover` | L `#43454a` · D `#ebeef2` | `color.component.buttonPrimaryActiveBg` | EXISTS | DSH has no active-step token; pressed uses the hover value |
| `--dsw-alias-button-primary-dimmed` | L `#ebeef2` · D `#43454a` | `color.component.buttonPrimaryDisabledBg` | EXISTS |  |
| `--dsw-alias-label-caption` | L `#adb2b8` · D `#81858c` | `color.component.buttonPrimaryDisabledFg` | EXISTS | DSH disables by opacity .4; opaque stand-in |
| `--dsw-alias-button-floating-fill` | L `#ffffff` · D `#2c2c2e` | `color.component.buttonSecondaryBg` | EXISTS | floating fill is the closest DSH secondary surface |
| `--dsw-alias-label-primary` | L `#0f1115` · D `#f9fafb` | `color.component.buttonSecondaryFg` | EXISTS |  |
| `--dsw-alias-label-tertiary` | L `#81858c` · D `#adb2b8` | `color.component.buttonSecondaryBorder` | EXISTS | AA stand-in for 0.5px border-l3/l4 outline; 3.71:1 / 8.54:1 |
| `--dsw-alias-button-floating-hover` | L `#f1f3f5` · D `#353638` | `color.component.buttonSecondaryHoverBg` | EXISTS |  |
| `--dsw-alias-button-ghost-active-fill` | L `#ebeef2` · D `#43454a` | `color.component.buttonSecondaryActiveBg` | EXISTS |  |
| `--dsw-alias-button-primary-dimmed` | L `#ebeef2` · D `#43454a` | `color.component.buttonSecondaryDisabledBg` | EXISTS |  |
| `--dsw-alias-label-caption` | L `#adb2b8` · D `#81858c` | `color.component.buttonSecondaryDisabledFg` | EXISTS |  |
| — | `transparent` (both) | `color.component.buttonGhostBg` | EXISTS | no DSH source — transparent |
| `--dsw-alias-label-primary` | L `#0f1115` · D `#f9fafb` | `color.component.buttonGhostFg` | EXISTS |  |
| `--dsw-alias-interactive-bg-hover-solid` | L `#f1f3f5` · D `#353638` | `color.component.buttonGhostHoverBg` | EXISTS | opaque stand-in; DSH interactive-bg-hover is alpha (color.alpha.interactiveBgHover) |
| `--dsw-alias-button-ghost-active-fill` | L `#ebeef2` · D `#43454a` | `color.component.buttonGhostActiveBg` | EXISTS |  |
| `--dsw-alias-label-caption` | L `#adb2b8` · D `#81858c` | `color.component.buttonGhostDisabledFg` | EXISTS |  |
| `--dsw-alias-state-error-primary` | L `#ec1313` · D `#ec1313` | `color.component.buttonDestructiveBg` | EXISTS | light #ec1313 = state-error-primary; dark overridden to DSH static red-600 #ec1313 because #f25a5a fails 4.5:1 with white fg |
| `--dsw-alias-label-on-color` | L `#ffffff` · D `#ffffff` | `color.component.buttonDestructiveFg` | EXISTS | #ffffff both |
| — | L `#da1e1e` · D `#da1e1e` | `color.component.buttonDestructiveHoverBg` | EXISTS | no DSH destructive-button fill — retain Dokk #da1e1e (white fg 5.02:1) |
| — | L `#b91c1c` · D `#b91c1c` | `color.component.buttonDestructiveActiveBg` | EXISTS | no DSH destructive-button fill — retain Dokk #b91c1c (white fg 6.47:1) |
| `--dsw-specific-input-major` | L `#ffffff` · D `#2c2c2e` | `color.component.inputBg` | EXISTS |  |
| `--dsw-alias-label-primary` | L `#0f1115` · D `#f9fafb` | `color.component.inputFg` | EXISTS |  |
| `--dsw-alias-label-secondary` | L `#61666b` · D `#cfd3d6` | `color.component.inputPlaceholderFg` | EXISTS | DSH placeholder uses label-tertiary (3.71:1, fails 4.5 pair); mapped to secondary to keep gate green |
| `--dsw-alias-label-tertiary` | L `#81858c` · D `#adb2b8` | `color.component.inputBorder` | EXISTS | AA stand-in for 0.5px border-l4; 3.71:1 / 8.54:1 |
| `--dsw-alias-state-business-primary` | L `#4176e6` · D `#7aaaff` | `color.component.inputFocusBorder` | EXISTS |  |
| `--dsw-alias-card-fill` | L `#fafafa` · D `#212123` | `color.component.cardBg` | EXISTS | plan/schedule/deliverable card material (not the settings card) |
| `--dsw-alias-settings-card-stroke` | L `#d6d6d6` · D `#565658` | `color.component.cardBorder` | EXISTS | DSH value is alpha rgba(0,0,0,0.16) / rgba(255,255,255,0.2); hex-only component map uses the opaque composite of 0.5px border-l4 over bg-layer-2 (#d6d6d6 / #565658). Use color.alpha.borderL4 for the true hairline |
| `--dsw-alias-label-primary` | L `#0f1115` · D `#f9fafb` | `color.component.sidebarItemFg` | EXISTS |  |
| `--dsw-alias-label-tertiary` | L `#81858c` · D `#adb2b8` | `color.component.sidebarItemFgMuted` | EXISTS |  |
| `--dsw-alias-interactive-bg-hover-solid` | L `#f1f3f5` · D `#353638` | `color.component.sidebarItemHoverBg` | EXISTS |  |
| `--dsw-specific-sidebar-nav-item-active` | L `#ebeef2` · D `#43454a` | `color.component.sidebarItemActiveBg` | EXISTS |  |

#### 3.1.4 `color.component` — new roles (NEW)

The four markdown-code component roles (`codeSegmentSelectedBg`, `codeSegmentBg`, `markdownPlaceholderBg`, `markdownTagBg`) are listed in §3.3.1; this table shows the remaining 48.

| DSH token | Value (L / D) | Dokk destination | Status | Note |
|---|---|---|---|---|
| `--dsw-alias-appearance-selected-border` | L `#61666b` · D `#979da6` | `color.component.appearanceSelectedBorder` | NEW |  |
| `--dsw-alias-appearance-selected-fill` | L `#ebeef2` · D `#43454a` | `color.component.appearanceSelectedFill` | NEW | = button-ghost-active-fill |
| `--dsw-alias-button-contrast-fill` | L `#61666b` · D `#f9fafb` | `color.component.buttonContrastBg` | NEW |  |
| `--dsw-alias-button-elevated-fill` | L `#ffffff` · D `#43454a` | `color.component.buttonElevatedBg` | NEW |  |
| `--dsw-alias-button-ghost-active-border` | L `#979da6` · D `#81858c` | `color.component.buttonGhostActiveBorder` | NEW |  |
| `--dsw-alias-button-ghost-active-hover` | L `#e9ecf2` · D `#61666b` | `color.component.buttonGhostActiveHoverBg` | NEW |  |
| `--dsw-alias-button-info-fill` | L `#4176e6` · D `#7aaaff` | `color.component.buttonInfoBg` | NEW | the one blue: info/send fill — #4176E6 light / #7AAAFF dark |
| `--dsw-alias-button-info-hover` | L `#7aaaff` · D `#4176e6` | `color.component.buttonInfoHoverBg` | NEW |  |
| `--dsw-alias-card-fill-hover` | L `#f5f5f5` · D `#292929` | `color.component.cardBgHover` | NEW |  |
| `--dsw-alias-chart-messages` | L `#4d93f8` · D `#4d93f8` | `color.component.chartMessages` | NEW |  |
| `--dsw-alias-chart-system` | L `#adb2b8` · D `#adb2b8` | `color.component.chartSystem` | NEW |  |
| `--dsw-alias-chart-tools` | L `#a78bfa` · D `#a78bfa` | `color.component.chartTools` | NEW |  |
| `--dsw-alias-label-deep-diving` | L `#345eba` · D `#7d9adf` | `color.component.deepDivingFg` | NEW |  |
| `--dsw-alias-label-deep-diving-shimmer` | L `#243d80` · D `#8abcfe` | `color.component.deepDivingShimmer` | NEW |  |
| `--dsw-specific-guide-hero` | L `#e5e5e5` · D `#3c3c3d` | `color.component.guideHero` | NEW |  |
| `--dsw-alias-hovercard-bg` | L `#2c2c2e` · D `#2c2c2e` | `color.component.hovercardBg` | NEW | dark surface in both palettes |
| `--dsw-alias-hovercard-label-primary` | L `#ffffff` · D `#ffffff` | `color.component.hovercardFg` | NEW | #ffffff both |
| `--dsw-alias-hovercard-label-secondary` | L `#cfd3d6` · D `#cfd3d6` | `color.component.hovercardFgSecondary` | NEW | #cfd3d6 both |
| `--dsw-alias-hovercard-label-tertiary` | L `#adb2b8` · D `#adb2b8` | `color.component.hovercardFgTertiary` | NEW | #adb2b8 both |
| `--dsw-alias-hovercard-state-done` | L `#a78bfa` · D `#a78bfa` | `color.component.hovercardStateDone` | NEW | #a78bfa both |
| `--dsw-alias-hovercard-state-error` | L `#f25a5a` · D `#f25a5a` | `color.component.hovercardStateError` | NEW | #f25a5a both |
| `--dsw-alias-illustration-background` | L `#f5f7fa` · D `#2c2c2e` | `color.component.illustrationBackground` | NEW |  |
| `--dsw-alias-illustration-backing` | L `#cad2db` · D `#43454a` | `color.component.illustrationBacking` | NEW |  |
| `--dsw-alias-illustration-detail` | L `#cad2db` · D `#81858c` | `color.component.illustrationDetail` | NEW |  |
| `--dsw-alias-illustration-inset` | L `#edf0f4` · D `#43454a` | `color.component.illustrationInset` | NEW |  |
| `--dsw-alias-illustration-shadow` | L `#edf0f4` · D `#43454a` | `color.component.illustrationShadow` | NEW |  |
| `--dsw-alias-illustration-surface` | L `#edf0f4` · D `#61666b` | `color.component.illustrationSurface` | NEW |  |
| `--dsw-specific-login-input` | L `#f9fafb` · D `#1b1b1c` | `color.component.loginInputBg` | NEW |  |
| `--dsw-alias-menu-icon` | L `#353638` · D `#ebeef2` | `color.component.menuIcon` | NEW |  |
| `--dsw-alias-onboarding-accent` | L `#3964fe` · D `#3964fe` | `color.component.onboardingAccent` | NEW | #3964fe both |
| `--dsw-alias-onboarding-secondary-fill` | L `#ffffff` · D `#48494c` | `color.component.onboardingSecondaryBg` | NEW |  |
| `--dsw-alias-scrollbar-hover-l1` | L `#d4d4d4` · D `#545557` | `color.component.scrollbarThumbHoverL1` | NEW |  |
| `--dsw-alias-scrollbar-hover-l2` | L `#d4d4d4` · D `#65676b` | `color.component.scrollbarThumbHoverL2` | NEW |  |
| `--dsw-alias-scrollbar-bg-l1` | L `#e5e5e5` · D `#3c3c3d` | `color.component.scrollbarThumbL1` | NEW | base-surface scrollbar; see (c) |
| `--dsw-alias-scrollbar-bg-l2` | L `#e5e5e5` · D `#545557` | `color.component.scrollbarThumbL2` | NEW | elevated-surface scrollbar; see (c) |
| `--dsw-specific-selector` | L `#f5f6f7` · D `#353638` | `color.component.selectorBg` | NEW |  |
| `--dsw-alias-settings-card-fill` | L `#ffffff` · D `#2c2c2e` | `color.component.settingsCardBg` | NEW | = bg-layer-2; signature settings card fill |
| `--dsw-specific-sidebar-right-flash` | L `#4176e6` · D `#ffffff` | `color.component.sidebarFlash` | NEW |  |
| `--dsw-specific-sidebar-nav-item-active-accent` | L `#e4edfd` · D `#353638` | `color.component.sidebarItemActiveAccentBg` | NEW |  |
| `--dsw-alias-switch-thumb` | L `#ffffff` · D `#adb2b8` | `color.component.switchThumb` | NEW | off-thumb ink |
| `--dsw-specific-tip` | L `#f5f6f7` · D `#353638` | `color.component.tipBg` | NEW |  |
| `--dsw-alias-toast-action` | L `#7aaaff` · D `#7aaaff` | `color.component.toastAction` | NEW | #7aaaff both |
| `--dsw-alias-toast-bg` | L `#353638` · D `#43454a` | `color.component.toastBg` | NEW | always dark in both modes |
| `--dsw-alias-toast-label` | L `#ffffff` · D `#ffffff` | `color.component.toastFg` | NEW | #ffffff both |
| `--dsw-alias-tooltip-bg` | L `#2c2c2e` · D `#43454a` | `color.component.tooltipBg` | NEW |  |
| `--dsw-alias-tooltip-label` | L `#ffffff` · D `#ffffff` | `color.component.tooltipFg` | NEW | #ffffff both |
| `--dsw-alias-tooltip-key-bg` | L `#525254` · D `#65666b` | `color.component.tooltipKeyBg` | NEW | resolved color-mix(tooltip-bg, white 18%) |
| `--dsw-alias-trajectory-accent` | L `#3b82f6` · D `#3b82f6` | `color.component.trajectoryAccent` | NEW |  |

#### 3.1.5 `color.alpha` — new section for translucent DSH tokens (NEW, schema change)

The four code/diff/selection alpha keys (`codeDiffAdded`, `codeDiffDeleted`, `jsonTreeHover`, `documentSelection`) are listed in §3.3.1; this table shows the remaining 39 of 43.

All values are alpha CSS colours; emitted as `--dokk-alpha-<kebab>` in light/dark blocks and as alpha-aware Swift dynamic colours. Alpha tokens are theme-invariant (fixed neutral black/white alphas + macOS glass); only `sidebarTint` derives from a palette colour (`sidebar-fill`), and `menuSurfaceMac` is a fixed 94% rgba fill.

| DSH token | Value (L / D) | Dokk destination | Status | Note |
|---|---|---|---|---|
| `--dsw-alias-border-inverted` | L `transparent` · D `rgba(255, 255, 255, 0.06)` | `color.alpha.borderInverted` | NEW | light is transparent [alpha channel; needs schema+generator] |
| `--dsw-alias-border-inverted2` | L `transparent` · D `rgba(255, 255, 255, 0.08)` | `color.alpha.borderInverted2` | NEW | light is transparent [alpha channel; needs schema+generator] |
| `--dsw-alias-border-l1` | L `rgba(0, 0, 0, 0.04)` · D `rgba(255, 255, 255, 0.06)` | `color.alpha.borderL1` | NEW |  [alpha channel; needs schema+generator] |
| `--dsw-alias-border-l2` | L `rgba(0, 0, 0, 0.1)` · D `rgba(255, 255, 255, 0.12)` | `color.alpha.borderL2` | NEW | default hairline / divider [alpha channel; needs schema+generator] |
| `--dsw-alias-border-l2-darkmode-thin` | L `rgba(0, 0, 0, 0.1)` · D `rgba(255, 255, 255, 0.06)` | `color.alpha.borderL2DarkmodeThin` | NEW |  [alpha channel; needs schema+generator] |
| `--dsw-alias-border-l3` | L `rgba(0, 0, 0, 0.12)` · D `rgba(255, 255, 255, 0.16)` | `color.alpha.borderL3` | NEW | input / outline-button stroke [alpha channel; needs schema+generator] |
| `--dsw-alias-border-l4` | L `rgba(0, 0, 0, 0.16)` · D `rgba(255, 255, 255, 0.2)` | `color.alpha.borderL4` | NEW | settings-card stroke / control border [alpha channel; needs schema+generator] |
| `--dsw-alias-button-tool-bar-fill` | L `rgba(84, 85, 87, 0.5)` · D `rgba(84, 85, 87, 0.5)` | `color.alpha.buttonToolBarFill` | NEW |  [alpha channel; needs schema+generator] |
| `--dsw-alias-button-tool-bar-fill-invisible` | L `rgba(31, 31, 31, 0.36)` · D `rgba(31, 31, 31, 0.36)` | `color.alpha.buttonToolBarFillInvisible` | NEW |  [alpha channel; needs schema+generator] |
| `--dsw-alias-button-tool-bar-hover` | L `rgba(84, 85, 87, 0.6)` · D `rgba(84, 85, 87, 0.6)` | `color.alpha.buttonToolBarHover` | NEW |  [alpha channel; needs schema+generator] |
| `--dsw-alias-card-tile-fill` | L `rgba(255, 255, 255, 0.5)` · D `rgba(255, 255, 255, 0.05)` | `color.alpha.cardTileFill` | NEW |  [alpha channel; needs schema+generator] |
| `--dsw-specific-file-upload-track` | L `rgba(0, 0, 0, 0.08)` · D `rgba(0, 0, 0, 0.08)` | `color.alpha.fileUploadTrack` | NEW |  [alpha channel; needs schema+generator] |
| `--dsw-alias-interactive-bg-active` | L `rgba(38, 49, 72, 0.1)` · D `rgba(255, 255, 255, 0.14)` | `color.alpha.interactiveBgActive` | NEW |  [alpha channel; needs schema+generator] |
| `--dsw-alias-interactive-bg-hover` | L `rgba(38, 49, 72, 0.06)` · D `rgba(255, 255, 255, 0.08)` | `color.alpha.interactiveBgHover` | NEW | default hover fill [alpha channel; needs schema+generator] |
| `--dsw-alias-interactive-bg-hover-accent` | L `rgba(38, 49, 72, 0.14)` · D `rgba(255, 255, 255, 0.24)` | `color.alpha.interactiveBgHoverAccent` | NEW |  [alpha channel; needs schema+generator] |
| `--dsw-alias-interactive-bg-hover-danger` | L `rgba(236, 19, 19, 0.05)` · D `rgba(242, 90, 90, 0.15)` | `color.alpha.interactiveBgHoverDanger` | NEW |  [alpha channel; needs schema+generator] |
| `--dsw-alias-label-shimmer` | L `rgba(0, 0, 0, 0.3)` · D `rgba(255, 255, 255, 0.45)` | `color.alpha.labelShimmer` | NEW |  [alpha channel; needs schema+generator] |
| `--dsw-alias-bg-mask-1` | L `rgba(0, 0, 0, 0.24)` · D `rgba(0, 0, 0, 0.5)` | `color.alpha.mask1` | NEW | modal scrim [alpha channel; needs schema+generator] |
| `--dsw-alias-bg-mask-2` | L `rgba(0, 0, 0, 0.12)` · D `rgba(0, 0, 0, 0.2)` | `color.alpha.mask2` | NEW |  [alpha channel; needs schema+generator] |
| `--dsw-alias-bg-mask-3` | L `rgba(0, 0, 0, 0.48)` · D `rgba(0, 0, 0, 0.48)` | `color.alpha.mask3` | NEW |  [alpha channel; needs schema+generator] |
| `--dsw-alias-bg-mask-drop` | L `rgba(255, 255, 255, 0.7)` · D `rgba(39, 39, 48, 0.7)` | `color.alpha.maskDrop` | NEW |  [alpha channel; needs schema+generator] |
| `--dsw-alias-bg-mask-photo` | L `rgba(0, 0, 0, 0.88)` · D `rgba(0, 0, 0, 0.88)` | `color.alpha.maskPhoto` | NEW |  [alpha channel; needs schema+generator] |
| `--dsw-alias-menu-group-header-fill` | L `rgba(248, 249, 250, 0.94)` · D `rgba(48, 49, 54, 0.94)` | `color.alpha.menuGroupHeaderFill` | NEW |  [alpha channel; needs schema+generator] |
| `--dsw-menu-surface-fill` | L `rgba(252, 253, 254, 0.7)` · D `rgba(48, 49, 54, 0.64)` | `color.alpha.menuSurface` | NEW | Menu material fill [alpha channel; needs schema+generator] |
| `--dsw-specific-menu` | L `rgba(252, 253, 254, 0.7)` · D `rgba(48, 49, 54, 0.64)`<br>macOS: L `rgba(248, 249, 250, 0.94)` · D `rgba(48, 49, 54, 0.94)` | `color.alpha.menuSurfaceMac` | NEW | macOS 94% fill; default = menuSurface [alpha channel; needs schema+generator] |
| `--dsw-alias-onboarding-card-fill` | L `rgba(255, 255, 255, 0.8)` · D `rgba(44, 44, 46, 0.8)` | `color.alpha.onboardingCardFill` | NEW |  [alpha channel; needs schema+generator] |
| `--dsw-alias-onboarding-checkbox-border` | L `rgba(15, 17, 21, 0.2)` · D `rgba(255, 255, 255, 0.12)` | `color.alpha.onboardingCheckboxBorder` | NEW |  [alpha channel; needs schema+generator] |
| `--dsw-specific-sidebar-glass-collapsed-fill` | macOS L `transparent` · D `rgba(255, 255, 255, 0.15)` | `color.alpha.sidebarGlassCollapsedFill` | NEW | macOS only [alpha channel; needs schema+generator] |
| `--dsw-specific-sidebar-glass-collapsed-hover` | macOS L `rgba(38, 49, 72, 0.06)` · D `rgba(255, 255, 255, 0.2)` | `color.alpha.sidebarGlassCollapsedHover` | NEW | macOS only [alpha channel; needs schema+generator] |
| `--dsw-specific-sidebar-glass-fill` | macOS L `rgba(255, 255, 255, 0.55)` · D `rgba(255, 255, 255, 0.15)` | `color.alpha.sidebarGlassFill` | NEW | macOS only [alpha channel; needs schema+generator] |
| `--dsw-specific-sidebar-glass-hover` | macOS L `rgba(255, 255, 255, 0.3)` · D `rgba(255, 255, 255, 0.2)` | `color.alpha.sidebarGlassHover` | NEW | macOS only [alpha channel; needs schema+generator] |
| `--dsw-specific-sidebar-tint` | macOS L `rgba(245, 247, 251, 0.4)` · D `rgba(27, 27, 28, 0.5)` | `color.alpha.sidebarTint` | NEW | macOS only [alpha channel; needs schema+generator] |
| `--dsw-specific-sidebar-wash-bottom` | macOS L `rgba(143, 137, 184, 0.09)` · D `rgba(143, 137, 184, 0.07)` | `color.alpha.sidebarWashBottom` | NEW | macOS only [alpha channel; needs schema+generator] |
| `--dsw-specific-sidebar-wash-bottom-clear` | macOS L `transparent` · D `transparent` | `color.alpha.sidebarWashBottomClear` | NEW | macOS only [alpha channel; needs schema+generator] |
| `--dsw-specific-sidebar-wash-top` | macOS L `rgba(122, 155, 240, 0.1)` · D `rgba(122, 155, 240, 0.08)` | `color.alpha.sidebarWashTop` | NEW | macOS only [alpha channel; needs schema+generator] |
| `--dsw-specific-sidebar-wash-top-clear` | macOS L `transparent` · D `transparent` | `color.alpha.sidebarWashTopClear` | NEW | macOS only [alpha channel; needs schema+generator] |
| `--dsw-alias-bg-skeleton` | L `rgba(0, 0, 0, 0.04)` · D `rgba(255, 255, 255, 0.08)` | `color.alpha.skeleton` | NEW |  [alpha channel; needs schema+generator] |
| `--dsw-alias-turn-trigger-bg` | L `#f9fafb` · D `rgba(255, 255, 255, 0.08)` | `color.alpha.turnTriggerBg` | NEW |  [alpha channel; needs schema+generator] |
| `--dsw-alias-turn-trigger-bg-hover` | L `rgba(38, 49, 72, 0.06)` · D `rgba(255, 255, 255, 0.14)` | `color.alpha.turnTriggerBgHover` | NEW |  [alpha channel; needs schema+generator] |

#### 3.1.6 DSH static palette → `color.primitive` (60 NEW stops; 22 not added)

DSH static stops are identical in both palettes except `--dsw-static-neutral-bluish-60` (dark override `rgb(249, 250, 251)` at `design-platform.css:154`; the table lists light values). Families that do not collide are proposed as new primitive families (`bluish` ← DSH `neutral-bluish`); aliases' resolved values are already given in the tables above, so primitives are optional parity. DSH `neutral` is **not** promoted because it collides with Dokk's live `neutral` family (different values and stops); resolved hexes are inlined in the alias rows. Non-numeric stops (alpha stops, `blue-50p`, `deepseek-700-delete`) cannot be primitive keys; the alpha values are carried by `color.alpha.codeDiffAdded/Deleted`.

| DSH static token | Hex | Dokk destination | Status |
|---|---|---|---|
| `--dsw-static-amber-100` | `#fef5e7` | `color.primitive.amber.100` | NEW |
| `--dsw-static-amber-400` | `#f7ad31` | `color.primitive.amber.400` | NEW |
| `--dsw-static-amber-500` | `#f59e0b` | `color.primitive.amber.500` | NEW |
| `--dsw-static-amber-600` | `#dd8629` | `color.primitive.amber.600` | NEW |
| `--dsw-static-amber-900` | `#27241f` | `color.primitive.amber.900` | NEW |
| `--dsw-static-blue-100` | `#dbeafe` | `color.primitive.blue.100` | NEW |
| `--dsw-static-blue-300` | `#93c5fd` | `color.primitive.blue.300` | NEW |
| `--dsw-static-blue-400` | `#60a5fa` | `color.primitive.blue.400` | NEW |
| `--dsw-static-blue-450` | `#4d93f8` | `color.primitive.blue.450` | NEW |
| `--dsw-static-blue-50` | `#eff6ff` | `color.primitive.blue.50` | NEW |
| `--dsw-static-blue-500` | `#3b82f6` | `color.primitive.blue.500` | NEW |
| `--dsw-static-blue-600` | `#2563eb` | `color.primitive.blue.600` | NEW |
| `--dsw-static-blue-75` | `#e5f0ff` | `color.primitive.blue.75` | NEW |
| `--dsw-static-blue-800` | `#1e40af` | `color.primitive.blue.800` | NEW |
| `--dsw-static-blue-900` | `#0e3074` | `color.primitive.blue.900` | NEW |
| `--dsw-static-blue-950` | `#172554` | `color.primitive.blue.950` | NEW |
| `--dsw-static-deepseek-100` | `#e4edfd` | `color.primitive.deepseek.100` | NEW |
| `--dsw-static-deepseek-200` | `#d3e2ff` | `color.primitive.deepseek.200` | NEW |
| `--dsw-static-deepseek-300` | `#b7c8fe` | `color.primitive.deepseek.300` | NEW |
| `--dsw-static-deepseek-400` | `#7aaaff` | `color.primitive.deepseek.400` | NEW |
| `--dsw-static-deepseek-450` | `#5686fe` | `color.primitive.deepseek.450` | NEW |
| `--dsw-static-deepseek-50` | `#edf3fe` | `color.primitive.deepseek.50` | NEW |
| `--dsw-static-deepseek-500` | `#4176e6` | `color.primitive.deepseek.500` | NEW |
| `--dsw-static-deepseek-600` | `#4868b2` | `color.primitive.deepseek.600` | NEW |
| `--dsw-static-deepseek-800` | `#34415b` | `color.primitive.deepseek.800` | NEW |
| `--dsw-static-deepseek-900` | `#283142` | `color.primitive.deepseek.900` | NEW |
| `--dsw-static-green-100` | `#e6faed` | `color.primitive.green.100` | NEW |
| `--dsw-static-green-400` | `#4ed17e` | `color.primitive.green.400` | NEW |
| `--dsw-static-green-500` | `#22c55e` | `color.primitive.green.500` | NEW |
| `--dsw-static-green-900` | `#233c2c` | `color.primitive.green.900` | NEW |
| `--dsw-static-neutral-bluish-00` | `#ffffff` | `color.primitive.bluish.00` | NEW |
| `--dsw-static-neutral-bluish-100` | `#ebeef2` | `color.primitive.bluish.100` | NEW |
| `--dsw-static-neutral-bluish-1000` | `#0f1115` | `color.primitive.bluish.1000` | NEW |
| `--dsw-static-neutral-bluish-150` | `#e9ecf2` | `color.primitive.bluish.150` | NEW |
| `--dsw-static-neutral-bluish-200` | `#e1e5ee` | `color.primitive.bluish.200` | NEW |
| `--dsw-static-neutral-bluish-300` | `#cfd3d6` | `color.primitive.bluish.300` | NEW |
| `--dsw-static-neutral-bluish-310` | `#cad2db` | `color.primitive.bluish.310` | NEW |
| `--dsw-static-neutral-bluish-400` | `#adb2b8` | `color.primitive.bluish.400` | NEW |
| `--dsw-static-neutral-bluish-50` | `#f9fafb` | `color.primitive.bluish.50` | NEW |
| `--dsw-static-neutral-bluish-500` | `#979da6` | `color.primitive.bluish.500` | NEW |
| `--dsw-static-neutral-bluish-55` | `#f5f7fa` | `color.primitive.bluish.55` | NEW |
| `--dsw-static-neutral-bluish-60` | `#f5f6f7` | `color.primitive.bluish.60` | NEW |
| `--dsw-static-neutral-bluish-600` | `#81858c` | `color.primitive.bluish.600` | NEW |
| `--dsw-static-neutral-bluish-700` | `#61666b` | `color.primitive.bluish.700` | NEW |
| `--dsw-static-neutral-bluish-75` | `#f1f3f5` | `color.primitive.bluish.75` | NEW |
| `--dsw-static-neutral-bluish-750` | `#43454a` | `color.primitive.bluish.750` | NEW |
| `--dsw-static-neutral-bluish-800` | `#353638` | `color.primitive.bluish.800` | NEW |
| `--dsw-static-neutral-bluish-850` | `#2c2c2e` | `color.primitive.bluish.850` | NEW |
| `--dsw-static-neutral-bluish-875` | `#232324` | `color.primitive.bluish.875` | NEW |
| `--dsw-static-neutral-bluish-90` | `#edf0f4` | `color.primitive.bluish.90` | NEW |
| `--dsw-static-neutral-bluish-900` | `#1b1b1c` | `color.primitive.bluish.900` | NEW |
| `--dsw-static-neutral-bluish-950` | `#151517` | `color.primitive.bluish.950` | NEW |
| `--dsw-static-red-100` | `#fee2e2` | `color.primitive.red.100` | NEW |
| `--dsw-static-red-400` | `#f25a5a` | `color.primitive.red.400` | NEW |
| `--dsw-static-red-50` | `#fef2f2` | `color.primitive.red.50` | NEW |
| `--dsw-static-red-500` | `#ef4444` | `color.primitive.red.500` | NEW |
| `--dsw-static-red-600` | `#ec1313` | `color.primitive.red.600` | NEW |
| `--dsw-static-red-900` | `#570c0c` | `color.primitive.red.900` | NEW |
| `--dsw-static-violet-400` | `#a78bfa` | `color.primitive.violet.400` | NEW |
| `--dsw-static-violet-600` | `#7c3aed` | `color.primitive.violet.600` | NEW |
| `--dsw-static-blue-50p` | `#eaf3ff` | — | not added — non-numeric stop (not a valid `color.primitive` key) |
| `--dsw-static-deepseek-700-delete` | `#2f4c8f` | — | not added — non-numeric stop (not a valid `color.primitive` key) |
| `--dsw-static-green-500-a08` | `rgba(34, 197, 94, 0.08)` | — | not added — non-numeric stop (not a valid `color.primitive` key) |
| `--dsw-static-green-500-a12` | `rgba(34, 197, 94, 0.12)` | — | not added — non-numeric stop (not a valid `color.primitive` key) |
| `--dsw-static-neutral-00` | `#ffffff` | — | not added — collides with live Dokk `neutral` family (different values) |
| `--dsw-static-neutral-100` | `#f5f5f5` | — | not added — collides with live Dokk `neutral` family (different values) |
| `--dsw-static-neutral-1000` | `#000000` | — | not added — collides with live Dokk `neutral` family (different values) |
| `--dsw-static-neutral-150` | `#ededed` | — | not added — collides with live Dokk `neutral` family (different values) |
| `--dsw-static-neutral-200` | `#e5e5e5` | — | not added — collides with live Dokk `neutral` family (different values) |
| `--dsw-static-neutral-250` | `#dcdcdc` | — | not added — collides with live Dokk `neutral` family (different values) |
| `--dsw-static-neutral-300` | `#d4d4d4` | — | not added — collides with live Dokk `neutral` family (different values) |
| `--dsw-static-neutral-400` | `#a2a4a6` | — | not added — collides with live Dokk `neutral` family (different values) |
| `--dsw-static-neutral-50` | `#fafafa` | — | not added — collides with live Dokk `neutral` family (different values) |
| `--dsw-static-neutral-500` | `#7f8287` | — | not added — collides with live Dokk `neutral` family (different values) |
| `--dsw-static-neutral-550` | `#65676b` | — | not added — collides with live Dokk `neutral` family (different values) |
| `--dsw-static-neutral-600` | `#545557` | — | not added — collides with live Dokk `neutral` family (different values) |
| `--dsw-static-neutral-700` | `#3c3c3d` | — | not added — collides with live Dokk `neutral` family (different values) |
| `--dsw-static-neutral-800` | `#292929` | — | not added — collides with live Dokk `neutral` family (different values) |
| `--dsw-static-neutral-850` | `#212123` | — | not added — collides with live Dokk `neutral` family (different values) |
| `--dsw-static-neutral-900` | `#0f0f0f` | — | not added — collides with live Dokk `neutral` family (different values) |
| `--dsw-static-red-400-a12` | `rgba(242, 90, 90, 0.12)` | — | not added — non-numeric stop (not a valid `color.primitive` key) |
| `--dsw-static-red-600-a08` | `rgba(236, 19, 19, 0.08)` | — | not added — non-numeric stop (not a valid `color.primitive` key) |

### 3.2 (b) Status roles — semantic aliases (NEW)

Dokk today has only `color.primitive.success/warning/danger/info` (Tailwind-ish) and no status roles; components borrow `toolEventSurface`/`citationSurface`/`buttonDestructiveBg`. DSH defines dedicated `--dsw-alias-state-*` aliases. They are added to `color.semantic.light`/`.dark` (all 13 keys; **every one of the 5 themes must also define them** — fill with the same DSH values). Naming: DSH `state-error-*` → Dokk `statusDanger*` (matches Dokk's `danger` primitive family); DSH `state-business-*` → `statusInfo*`; `state-warn-*` → `statusWarn*`.


| Dokk semantic role | DSH token | Value (L / D) | Status | Note |
|---|---|---|---|---|
| `statusDangerPrimary` | `--dsw-alias-state-error-primary` | L `#ec1313` · D `#f25a5a` | NEW | DSH calls this error; danger slot |
| `statusDangerSecondary` | `--dsw-alias-state-error-secondary` | L `#f25a5a` · D `#f25a5a` | NEW |  |
| `statusDonePrimary` | `--dsw-alias-state-done-primary` | L `#7c3aed` · D `#a78bfa` | NEW | violet done mark |
| `statusIdlePrimary` | `--dsw-alias-state-idle-primary` | L `#d4d4d4` · D `#545557` | NEW |  |
| `statusInfoPrimary` | `--dsw-alias-state-business-primary` | L `#4176e6` · D `#7aaaff` | NEW | the one blue: info/business; same as focusRing/link |
| `statusInfoTertiary` | `--dsw-alias-state-business-tertiary` | L `#e4edfd` · D `#34415b` | NEW |  |
| `statusSuccessPrimary` | `--dsw-alias-state-success-primary` | L `#22c55e` · D `#22c55e` | NEW | success ink / icon / diff marker |
| `statusSuccessSecondary` | `--dsw-alias-state-success-secondary` | L `#4ed17e` · D `#4ed17e` | NEW |  |
| `statusSuccessTertiary` | `--dsw-alias-state-success-tertiary` | L `#e6faed` · D `#233c2c` | NEW | tinted surface |
| `statusWarnLabel` | `--dsw-alias-state-warn-label` | L `#dd8629` · D `#dd8629` | NEW |  |
| `statusWarnPrimary` | `--dsw-alias-state-warn-primary` | L `#f59e0b` · D `#f59e0b` | NEW |  |
| `statusWarnSecondary` | `--dsw-alias-state-warn-secondary` | L `#f7ad31` · D `#f7ad31` | NEW | approval card border |
| `statusWarnTertiary` | `--dsw-alias-state-warn-tertiary` | L `#fef5e7` · D `#27241f` | NEW | approval strip / warn panel fill |

Dokk's existing `color.primitive.success/warning/danger/info/...` families stay untouched (they are referenced by name only from the generator's primitive emission; no live semantic role consumes them).

**Contrast consequences (measured with `scripts/check-contrast.py`'s formula).** DSH status colours are icon/fill tones, not guaranteed AA text colours. Recommended `color.semantic.contrastPairs` additions (all pass in both modes):

| Pair | Threshold | Light | Dark |
|---|---|---|---|
| `background` / `statusDangerPrimary` | 4.5 | 4.50 | 5.55 |
| `background` / `statusDonePrimary` | 4.5 | 5.70 | 6.70 |
| `background` / `statusInfoPrimary` | 3.0 | 4.23 | 7.83 |
| `background` / `link` | 3.0 | 4.23 | 7.83 |
| `statusInfoTertiary` / `statusInfoPrimary` | 3.0 | 3.60 | 4.39 |
| `background` / `statusDangerSecondary` | 3.0 | 3.29 | 5.55 |

Do **not** add 4.5 text pairs for `statusSuccessPrimary` (2.28 light), `statusWarnLabel` (2.79 light), `statusWarnPrimary` (2.15 light), or `statusWarnPrimary`/`statusWarnTertiary` (1.99 light); they are dot/icon/strip tones in DSH. `--dsw-alias-label-on-color` (`#ffffff`) on `statusDangerPrimary` is 4.50 light but only 3.29 dark — use `buttonDestructiveBg` (red-600 in both modes) when a white-on-red pair is needed.

**Gaps.** DSH has no `state-*-tertiary` for error or business-label variants and no `onStatus*` ink roles; the list above is the complete DSH state surface (13 tokens).


### 3.3 (c) Code, diff, terminal, selection and syntax

#### 3.3.1 Markdown/code/diff/JSON/scrollbar tokens

`color.code` is a proposed new section (light/dark, no theme overrides; schema addition under `color`). Opaque hex tokens that fit existing sections stay there (`codeSurface` → `color.semantic`); alpha fills go to `color.alpha`. Syntax (`--shiki-*`) lives in `shiki.css`, not `design-platform.css`, but is part of the same DSH code material.


| Dokk destination | DSH token | Value (L / D) | Status | Note |
|---|---|---|---|---|
| `color.semantic.codeSurface` | `--dsw-alias-markdown-code-block` | L `#f9fafb` · D `#1b1b1c` | EXISTS | code block + terminal + tool-card surface (also in (a)) |
| `color.semantic.codeBanner` | `--dsw-alias-markdown-code-block-banner` | L `#f9fafb` · D `#2c2c2e` | NEW |  |
| `color.semantic.inlineCode` | `--dsw-alias-markdown-inline-code` | L `#fafafa` · D `#292929` | NEW |  |
| `color.semantic.citationSurface` | `--dsw-alias-markdown-citation` | L `#ebeef2` · D `#353638` | EXISTS | markdown citation chip (also in (a)) |
| `color.component.codeSegmentSelectedBg` | `--dsw-alias-markdown-code-segment-selected` | L `#ffffff` · D `#353638` | NEW |  |
| `color.component.codeSegmentBg` | `--dsw-alias-markdown-code-segment-unselected` | L `#f1f3f5` · D `#1b1b1c` | NEW |  |
| `color.component.markdownPlaceholderBg` | `--dsw-alias-markdown-placeholder` | L `#f5f6f7` · D `#2c2c2e` | NEW |  |
| `color.component.markdownTagBg` | `--dsw-alias-markdown-tag` | L `#f1f3f5` · D `#2c2c2e` | NEW |  |
| `color.alpha.codeDiffAdded` | `--dsw-alias-code-diff-added` | L `rgba(34, 197, 94, 0.08)` · D `rgba(34, 197, 94, 0.12)` | NEW | inline diff add fill (alpha 8% light / 12% dark) |
| `color.alpha.codeDiffDeleted` | `--dsw-alias-code-diff-deleted` | L `rgba(236, 19, 19, 0.08)` · D `rgba(242, 90, 90, 0.12)` | NEW | inline diff delete fill (alpha 8% / 12%) |
| `color.code.fileDiffAddedBg` | `--dsw-alias-file-diff-added-bg` | L `#e6f4e7` · D `#1f3124` | NEW |  |
| `color.code.fileDiffAddedGutter` | `--dsw-alias-file-diff-added-gutter` | L `#edf7ed` · D `#132016` | NEW |  |
| `color.code.fileDiffAddedMarker` | `--dsw-alias-file-diff-added-marker` | L `#01a241` · D `#41c977` | NEW |  |
| `color.code.fileDiffDeletedBg` | `--dsw-alias-file-diff-deleted-bg` | L `#fce6e2` · D `#3c1f1b` | NEW |  |
| `color.code.fileDiffDeletedGutter` | `--dsw-alias-file-diff-deleted-gutter` | L `#fdece9` · D `#28130e` | NEW |  |
| `color.code.fileDiffDeletedMarker` | `--dsw-alias-file-diff-deleted-marker` | L `#ba2723` · D `#fa423e` | NEW |  |
| `color.alpha.documentSelection` | `--dsw-alias-bg-document-selection` | L `rgba(59, 130, 246, 0.4)` · D `rgba(59, 130, 246, 0.4)` | NEW | selection over original document colors (blue-500 40% both) |
| `color.alpha.jsonTreeHover` | `--dsw-alias-json-tree-hover` | L `rgba(60, 64, 67, 0.04)` · D `rgba(232, 234, 237, 0.05)` | NEW |  |
| `color.code.jsonTreeIcon` | `--dsw-alias-json-tree-icon` | L `#5f6368` · D `#9aa0a6` | NEW |  |
| `color.code.jsonTreeKeyword` | `--dsw-alias-json-tree-keyword` | L `#1c00cf` · D `#99c8ff` | NEW |  |
| `color.code.jsonTreeNumber` | `--dsw-alias-json-tree-number` | L `#1c00cf` · D `#99c8ff` | NEW |  |
| `color.code.jsonTreeProperty` | `--dsw-alias-json-tree-property` | L `#881391` · D `#5db0d7` | NEW |  |
| `color.code.jsonTreePunctuation` | `--dsw-alias-json-tree-punctuation` | L `#202124` · D `#e8eaed` | NEW |  |
| `color.code.jsonTreeString` | `--dsw-alias-json-tree-string` | L `#c41a16` · D `#f28b82` | NEW |  |
| `color.component.scrollbarThumbL1` | `--dsw-alias-scrollbar-bg-l1` | L `#e5e5e5` · D `#3c3c3d` | NEW | terminal + base scroll surface (also in (a)) |
| `color.component.scrollbarThumbL2` | `--dsw-alias-scrollbar-bg-l2` | L `#e5e5e5` · D `#545557` | NEW | elevated surface (also in (a)) |
| `color.component.scrollbarThumbHoverL1` | `--dsw-alias-scrollbar-hover-l1` | L `#d4d4d4` · D `#545557` | NEW |  |
| `color.component.scrollbarThumbHoverL2` | `--dsw-alias-scrollbar-hover-l2` | L `#d4d4d4` · D `#65676b` | NEW |  |

#### 3.3.2 Syntax highlighting (`shiki.css`) → `color.code` (NEW, 11 keys)

| DSH token | `color.code` key | Light | Dark | Note |
|---|---|---|---|---|
| `--shiki-foreground` | `color.code.syntaxForeground` | `#0f1115` | `#f9fafb` | alias of label-primary |
| `--shiki-background` | `color.code.syntaxBackground` | `#f9fafb` | `#1b1b1c` | alias of markdown-code-block |
| `--shiki-token-constant` | `color.code.syntaxConstant` | `#1c7ed6` | `#4dabf7` |  |
| `--shiki-token-string` | `color.code.syntaxString` | `#2f9e44` | `#69db7c` |  |
| `--shiki-token-comment` | `color.code.syntaxComment` | `#868e96` | `#adb5bd` |  |
| `--shiki-token-keyword` | `color.code.syntaxKeyword` | `#d6336c` | `#faa2c1` |  |
| `--shiki-token-parameter` | `color.code.syntaxParameter` | `#e8590c` | `#ffa94d` |  |
| `--shiki-token-function` | `color.code.syntaxFunction` | `#6741d9` | `#b197fc` |  |
| `--shiki-token-string-expression` | `color.code.syntaxStringExpression` | `#2b8a3e` | `#8ce99a` |  |
| `--shiki-token-punctuation` | `color.code.syntaxPunctuation` | `#495057` | `#ced4da` |  |
| `--shiki-token-link` | `color.code.syntaxLink` | `#1971c2` | `#74c0fc` |  |

DSH emits these as shiki CSS variables (`--shiki-*`); the code-block foreground/background alias `label-primary` / `markdown-code-block`, so `syntaxForeground` = `onCodeSurface` and `syntaxBackground` = `codeSurface` (values duplicated above for completeness). JSON tree colours (`--dsw-alias-json-tree-*`) are also opaque hex and are grouped in `color.code` above.

#### 3.3.3 Terminal material (no dedicated DSH colour tokens)

DSH's `TerminalBlock` and sidebar terminal consume existing aliases; there is **no** `--dsw-alias-terminal-*` family in v0.4.0-rc.1:

| Terminal property | Value | DSH source |
|---|---|---|
| block surface | `codeSurface` (`markdown-code-block`, `#f9fafb` / `#1b1b1c`) | `TerminalBlock.module.css:29` |
| block text | `onCodeSurface` (`label-primary`) | `TerminalBlock.module.css:30` |
| block radius | `radius.xl` (16) | `TerminalBlock.module.css:2` |
| font | `codeBlock` style (11/19 mono) | `TerminalBlock.module.css:8, 163` |
| command line-height | 22 px (consumer-rebindable) | `TerminalBlock.module.css:3, 84` |
| block margin | 16 px vertical | `TerminalBlock.module.css:17` |
| left gutter (run-state dot) | 30 px | `TerminalBlock.module.css:10, 19` |
| command banner padding | 9px 14px 9px 30px | `TerminalBlock.module.css:39` |
| banner/body divider | 0.5 px `alpha.borderL2` | `TerminalBlock.module.css:56` |
| sidebar terminal screen | `background` (`bg-base`) | `ui-sidebar-terminal/src/client/terminal.module.css:2` |
| sidebar terminal status/error strip | `surfaceRaised` — DSH references `--dsw-alias-bg-l2`, **undefined** in the theme sheets (see §4.3) | `terminal.module.css:5, 14` |
| terminal scrollbar | `scrollbarThumbL1`/`L2` (+ hover pair) per surface; 5 px WebKit bar, 4 px radius | `scrollbar.css:1-112` |

#### 3.3.4 Selection

| DSH token | Value (L / D) | Dokk destination | Status | Note |
|---|---|---|---|---|
| `--dsw-alias-bg-document-selection` | `rgba(59, 130, 246, 0.4)` both | `color.alpha.documentSelection` | NEW | document/PDF text-layer selection over original colours (`PdfBody.module.css:142`); the only selection token DSH has |
| — | — | — | — | DSH has **no** general `::selection` token; if Dokk wants app-wide selection, add `color.alpha.textSelection` (proposed value: same `rgba(59,130,246,0.4)` or `rgba(65,118,230,0.24)`) |

#### 3.3.5 Code material (for reference; no anatomy entry requested)

Code blocks/cards share R16, `markdown-code-block` surface, R16 banner `markdown-code-block-banner` (`#f9fafb` / `#2c2c2e`) with 9px 14px padding, 11/18 banner font, `codeBlock` 11/19 content font (`CodeBlock.module.css:1-70`, `CodeCard.module.css:1-45`).


### 3.4 (d) Elevation — `--dsw-elevation-*` + `--dsw-shadow-lv*` → CSS strings + a native Swift shadow abstraction

DSH values (resolved):

| DSH token | Value | Role |
|---|---|---|
| `--dsw-shadow-lv1` | `0 2px 4px 0 rgba(0, 0, 0, 0.05)` | small control shadow |
| `--dsw-shadow-lv1-blur` | `0 4px 12px 0 rgba(0, 0, 0, 0.02)` | softer sibling |
| `--dsw-shadow-lv2` | `0 4px 12px 0 rgba(0, 0, 0, 0.02), 0 2px 8px 0 rgba(0, 0, 0, 0.04)` | approval card (`ApprovalPanel.module.css:17`) |
| `--dsw-shadow-lv3` | `0 0 1px 0 rgba(0, 0, 0, 0.2), 0 0 4px 0 rgba(0, 0, 0, 0.02), 0 12px 32px 0 rgba(0, 0, 0, 0.08)` | toast (`Toast.module.css:31`) |
| `--dsw-elevation-stroke-color` | default L `rgba(0,0,0,0.16)` / D `rgba(255,255,255,0.20)`; dark `[data-menu-material]` rebinds to `border-l3` `rgba(255,255,255,0.16)`; light menus rebind to `border-l1` `rgba(0,0,0,0.04)` | hairline colour indirection |
| `--dsw-elevation-stroke` | `0 0 0 0.5px <stroke-color>` | baked-in hairline |
| `--dsw-elevation-panel` | stroke + `0 3px 8px 0 rgba(0,0,0,0.03)` + `0 0 16px 0 rgba(0,0,0,0.02)` | popovers, hover cards, turn navigator, session panel |
| `--dsw-elevation-prominent` | stroke + `0 3px 8px 0 rgba(0,0,0,0.04)` + `0 0 20px 0 rgba(0,0,0,0.05)` | dialogs, menus, settings panel, floating panels |
| `--dsw-elevation-soft` | stroke + `0 4px 16px 0 rgba(0,0,0,0.03)` + `0 0 24px 0 rgba(0,0,0,0.03)` | segmented-control indicator, composer, floating button |
| `--dsw-menu-backdrop-filter` | `blur(40px) saturate(150%)` | menu material |
| `--dsw-mask-blur` | `none` | modal masks keep the translucent dark mask without blur |
| `--dsw-linear-gradient-think` | L `linear-gradient(180deg, #fff 20.19%, rgba(255,255,255,0) 100%)` / D `linear-gradient(180deg, #151517 20.19%, rgba(21,21,23,0) 100%)` | thinking fade |
| `--dsw-linear-think-select` | L `linear-gradient(180deg, #f5f6f7 20.19%, rgba(245,246,247,0) 100%)` / D `linear-gradient(180deg, #232325 20.19%, rgba(35,35,37,0) 100%)` | selected thinking fade |

Dokk destination (CSS; `elevation.shadow` is an open string map → no schema change for the strings):

| DSH token | Dokk destination | Status | Note |
|---|---|---|---|
| `--dsw-shadow-lv1` | `elevation.shadow.lv1` | NEW | add |
| `--dsw-shadow-lv1-blur` | `elevation.shadow.lv1Blur` | NEW | add |
| `--dsw-shadow-lv2` | `elevation.shadow.lv2` | NEW | approval card |
| `--dsw-shadow-lv3` | `elevation.shadow.lv3` | NEW | toast |
| (existing `elevation.shadow.level1/2/3`) | `elevation.shadow.level1/2/3` | EXISTS | re-point to `lv1` / `lv2` / `lv3` values; keeps `component.card.elevation: "level1"` live |
| `--dsw-elevation-stroke` | `elevation.shadow.stroke` | NEW | `0 0 0 0.5px var(--dokk-elevation-stroke-color)` |
| `--dsw-elevation-panel` | `elevation.shadow.panel` | NEW | string in the JSON uses `var(--dokk-elevation-stroke-color)` so light/dark resolve; generator emits `--dokk-elevation-stroke-color` in `:root` + dark blocks |
| `--dsw-elevation-prominent` | `elevation.shadow.prominent` | NEW | ditto |
| `--dsw-elevation-soft` | `elevation.shadow.soft` | NEW | ditto |
| `--dsw-menu-backdrop-filter` | `elevation.material.menuBackdropFilter` | NEW | schema: add `elevation.material` |
| `--dsw-mask-blur` | `elevation.material.maskBackdropFilter` | NEW | `"none"` |
| `--dsw-linear-gradient-think` | `gradient.thinkFade` | NEW | new `gradient` section (L/D strings) |
| `--dsw-linear-think-select` | `gradient.thinkFadeSelected` | NEW | ditto |

Proposed elevation block (schema additions: `stroke`, `material`, `native`; `elevation.additionalProperties` must allow them):

```json
"elevation": {
  "shadow": {
    "level1": "0 2px 4px 0 rgba(0, 0, 0, 0.05)",
    "level2": "0 4px 12px 0 rgba(0, 0, 0, 0.02), 0 2px 8px 0 rgba(0, 0, 0, 0.04)",
    "level3": "0 0 1px 0 rgba(0, 0, 0, 0.2), 0 0 4px 0 rgba(0, 0, 0, 0.02), 0 12px 32px 0 rgba(0, 0, 0, 0.08)",
    "lv1": "0 2px 4px 0 rgba(0, 0, 0, 0.05)",
    "lv1Blur": "0 4px 12px 0 rgba(0, 0, 0, 0.02)",
    "lv2": "0 4px 12px 0 rgba(0, 0, 0, 0.02), 0 2px 8px 0 rgba(0, 0, 0, 0.04)",
    "lv3": "0 0 1px 0 rgba(0, 0, 0, 0.2), 0 0 4px 0 rgba(0, 0, 0, 0.02), 0 12px 32px 0 rgba(0, 0, 0, 0.08)",
    "stroke": "0 0 0 0.5px var(--dokk-elevation-stroke-color)",
    "panel": "0 0 0 0.5px var(--dokk-elevation-stroke-color), 0 3px 8px 0 rgba(0, 0, 0, 0.03), 0 0 16px 0 rgba(0, 0, 0, 0.02)",
    "prominent": "0 0 0 0.5px var(--dokk-elevation-stroke-color), 0 3px 8px 0 rgba(0, 0, 0, 0.04), 0 0 20px 0 rgba(0, 0, 0, 0.05)",
    "soft": "0 0 0 0.5px var(--dokk-elevation-stroke-color), 0 4px 16px 0 rgba(0, 0, 0, 0.03), 0 0 24px 0 rgba(0, 0, 0, 0.03)"
  },
  "stroke": {
    "width": 0.5,
    "colorLight": "rgba(0, 0, 0, 0.16)",
    "colorDark": "rgba(255, 255, 255, 0.20)"
  },
  "material": {
    "menuBackdropFilter": "blur(40px) saturate(150%)",
    "maskBackdropFilter": "none"
  },
  "native": {
    "lv1": {
      "light": [{ "x": 0, "y": 2, "blur": 4, "spread": 0, "color": "#000000", "alpha": 0.05 }],
      "dark":  [{ "x": 0, "y": 2, "blur": 4, "spread": 0, "color": "#000000", "alpha": 0.05 }]
    },
    "lv1Blur": {
      "light": [{ "x": 0, "y": 4, "blur": 12, "spread": 0, "color": "#000000", "alpha": 0.02 }],
      "dark":  [{ "x": 0, "y": 4, "blur": 12, "spread": 0, "color": "#000000", "alpha": 0.02 }]
    },
    "lv2": {
      "light": [
        { "x": 0, "y": 4, "blur": 12, "spread": 0, "color": "#000000", "alpha": 0.02 },
        { "x": 0, "y": 2, "blur": 8, "spread": 0, "color": "#000000", "alpha": 0.04 }
      ],
      "dark": [
        { "x": 0, "y": 4, "blur": 12, "spread": 0, "color": "#000000", "alpha": 0.02 },
        { "x": 0, "y": 2, "blur": 8, "spread": 0, "color": "#000000", "alpha": 0.04 }
      ]
    },
    "lv3": {
      "light": [
        { "x": 0, "y": 0, "blur": 1, "spread": 0, "color": "#000000", "alpha": 0.20 },
        { "x": 0, "y": 0, "blur": 4, "spread": 0, "color": "#000000", "alpha": 0.02 },
        { "x": 0, "y": 12, "blur": 32, "spread": 0, "color": "#000000", "alpha": 0.08 }
      ],
      "dark": [
        { "x": 0, "y": 0, "blur": 1, "spread": 0, "color": "#000000", "alpha": 0.20 },
        { "x": 0, "y": 0, "blur": 4, "spread": 0, "color": "#000000", "alpha": 0.02 },
        { "x": 0, "y": 12, "blur": 32, "spread": 0, "color": "#000000", "alpha": 0.08 }
      ]
    },
    "panel": {
      "light": [
        { "x": 0, "y": 0, "blur": 0, "spread": 0.5, "color": "#000000", "alpha": 0.16 },
        { "x": 0, "y": 3, "blur": 8, "spread": 0, "color": "#000000", "alpha": 0.03 },
        { "x": 0, "y": 0, "blur": 16, "spread": 0, "color": "#000000", "alpha": 0.02 }
      ],
      "dark": [
        { "x": 0, "y": 0, "blur": 0, "spread": 0.5, "color": "#ffffff", "alpha": 0.20 },
        { "x": 0, "y": 3, "blur": 8, "spread": 0, "color": "#000000", "alpha": 0.03 },
        { "x": 0, "y": 0, "blur": 16, "spread": 0, "color": "#000000", "alpha": 0.02 }
      ]
    },
    "prominent": {
      "light": [
        { "x": 0, "y": 0, "blur": 0, "spread": 0.5, "color": "#000000", "alpha": 0.16 },
        { "x": 0, "y": 3, "blur": 8, "spread": 0, "color": "#000000", "alpha": 0.04 },
        { "x": 0, "y": 0, "blur": 20, "spread": 0, "color": "#000000", "alpha": 0.05 }
      ],
      "dark": [
        { "x": 0, "y": 0, "blur": 0, "spread": 0.5, "color": "#ffffff", "alpha": 0.20 },
        { "x": 0, "y": 3, "blur": 8, "spread": 0, "color": "#000000", "alpha": 0.04 },
        { "x": 0, "y": 0, "blur": 20, "spread": 0, "color": "#000000", "alpha": 0.05 }
      ]
    },
    "soft": {
      "light": [
        { "x": 0, "y": 0, "blur": 0, "spread": 0.5, "color": "#000000", "alpha": 0.16 },
        { "x": 0, "y": 4, "blur": 16, "spread": 0, "color": "#000000", "alpha": 0.03 },
        { "x": 0, "y": 0, "blur": 24, "spread": 0, "color": "#000000", "alpha": 0.03 }
      ],
      "dark": [
        { "x": 0, "y": 0, "blur": 0, "spread": 0.5, "color": "#ffffff", "alpha": 0.20 },
        { "x": 0, "y": 4, "blur": 16, "spread": 0, "color": "#000000", "alpha": 0.03 },
        { "x": 0, "y": 0, "blur": 24, "spread": 0, "color": "#000000", "alpha": 0.03 }
      ]
    }
  }
}
```

**Native Swift abstraction.** Generator emits `DokkElevation` with `DokkShadow { x, y, blur, spread, color, alpha }` and `shadow(_ name:) -> [DokkShadow]` resolved per colour scheme, plus `strokeColor` / `strokeWidth`. SwiftUI mapping: keep the surface's rounded shape (`RoundedRectangle(cornerRadius: DokkTheme.Radius.<r>, style: .continuous)`), apply `.shadow(color: Color(...).opacity(alpha), radius: blur / 2, x: x, y: y)` for each soft layer (start `radius ≈ CSS blur / 2`; calibrate against the snapshot baseline — SwiftUI's radius is not CSS's blur), and draw the hairline layer (`blur == 0 && spread > 0`) as a separate `strokeBorder` at `stroke.width` (SwiftUI `.shadow` has no spread; the DSH hairline is an outer 0.5px stroke, so use `.overlay`/`.background` `stroke` or `strokeBorder` at 0.5pt and accept a half-pixel inset difference). A surface that rebinds the stroke (menus: `borderL1` light / `borderL3` dark) overrides `strokeColor` from the component anatomy's `elevationStroke` ref. `lv1/lv1Blur/lv2/lv3` have no stroke layer. This is new generated API; no existing Swift caller uses shadows today (`DokkCard` uses overlay borders), so it is additive.

**CSS.** Generator emits 11 shadow strings (3 re-pointed + 8 new) as `--dokk-elevation-shadow-*` in `:root`; it must additionally emit `--dokk-elevation-stroke-color` (`rgba(0,0,0,0.16)`) in `:root` and `rgba(255,255,255,0.20)` in the dark blocks (and per theme), plus `--dokk-elevation-material-menuBackdropFilter` / `-maskBackdropFilter`, `--dokk-elevation-stroke-width: 0.5px`. Add a DSH-style elevation gate to web tests: reject pairing `--dokk-semantic-outline*` (or a hairline border) with an `--dokk-elevation-shadow-*`; elevated surfaces set `border: 0`.


### 3.5 (e) Radius + `cornerShape`

Dokk's live `radius` keys stay (no rename — `radius.sm/md/lg/xl/pill` are consumed by Swift `ComponentTokenResolver` and web atoms); the DSH tiers land on the next keys. DSH `xs/sm/md/lg/xl/panel` names do **not** match Dokk's `sm/md/lg/xl` names, so the table is the source of truth for the off-by-one naming.

| DSH token | Value | Dokk destination | Status | Note |
|---|---|---|---|---|
| `--dsw-radius-xs` | 4 | `radius.sm` | EXISTS | value already 4 (DSH name xs → Dokk sm) |
| `--dsw-radius-sm` | 8 | `radius.md` | EXISTS | 8 (DSH sm → Dokk md) |
| `--dsw-radius-md` | 12 | `radius.lg` | EXISTS | 12 |
| `--dsw-radius-lg` | 16 | `radius.xl` | EXISTS | 16 |
| `--dsw-radius-xl` | 20 | `radius.xxl` | NEW | settings cards, approval card, guide entries |
| `--dsw-radius-panel` | 28 | `radius.panel` | NEW | dialogs, settings panel, composer, main/floating panels |
| (DSH `999px` pills/capsules) | 999 | `radius.pill` | EXISTS | unchanged; full-round shapes pair `cornerShape.round` |
| (component exception) | 10 | — (not tokenized) | — | 40px icon tiles inside file/delivery/task cards use a local R10 (`docs/ui-radius.md:43`) |
| `--dsw-corner-shape` | `superellipse(1.5)` | `cornerShape.surface` | NEW | inside `@supports (corner-shape: superellipse(1.5))`; schema addition (root is closed) |
| (full-round opt-out) | `round` | `cornerShape.round` | NEW | pairs with every `radius.pill` / `50%` circle/capsule |

Proposed `cornerShape` block (new top-level section; schema `additionalProperties: false` → add `"cornerShape"`):

```json
"cornerShape": {
  "surface": "superellipse(1.5)",
  "round": "round"
}
```

- **Web:** generator emits `--dokk-corner-shape: superellipse(1.5)` and, inside `@supports (corner-shape: superellipse(1.5))`, applies it to `*, *::before, *::after` (DSH `corner-shape.css:20-26`). `corner-shape` is not inherited — the universal selector is required, as in DSH. Every full-round radius (`radius.pill`, `50%`, `100%`) pairs `corner-shape: var(--dokk-corner-shape-round)` / `round` in the owning component sheet; add the same stylesheet guard DSH has (`corner-shape` stylesheet spec) so a pill can't be deformed.
- **Swift:** `.continuous` corner style is already used by Dokk atoms (`RoundedRectangle(cornerRadius:style:.continuous)`). Generate `DokkTheme.CornerShape { static let surface = ... }` as the canonical `RoundedRectangle(cornerRadius:style:.continuous)` factory (Apple continuous curvature is the closest native approximation to `superellipse(1.5)`; it is not pixel-identical to CSS). Full-round shapes use `Circle()` / `Capsule()`, never a rounded rectangle. `DokkTheme.CornerShape.round` has no direct SwiftUI analogue — the existing `Radius.pill` + `Capsule` path stays.
- **Unsupported without schema change:** `cornerShape` (root closed), and CSS's `corner-shape` does not exist on older WebKit — the `@supports` fallback keeps circular corners (DSH does the same).


### 3.6 (f) Typography — DSH families, roles and markdown styles → Dokk `font`

**Families**

| DSH token | Value | Dokk destination | Status | Note |
|---|---|---|---|---|
| `--dsh-font-family-text-default` | `-apple-system, BlinkMacSystemFont, 'Segoe UI', 'PingFang SC', 'Hiragino Sans GB', 'Microsoft YaHei', 'Helvetica Neue', Helvetica, Arial, sans-serif` | `font.family.system` | EXISTS | value change; DSH adds BlinkMacSystemFont + CJK fallbacks and drops Roboto |
| `--dsh-font-family-code-default` | `'SF Mono', 'JetBrains Mono', 'Fira Code', Consolas, 'Liberation Mono', Menlo, Courier, 'PingFang SC', 'Microsoft YaHei'` | `font.family.mono` | EXISTS | value change; **recommended deviation:** keep bundled `'JetBrains Mono'` first (`'JetBrains Mono', 'SF Mono', ui-monospace, 'Fira Code', Menlo, Consolas, 'Liberation Mono', 'PingFang SC', 'Microsoft YaHei'`) because Dokk ships JetBrains Mono and web has no SF Mono |
| `--dsw-font-family-brand` | `'Montserrat', <system stack>` | `font.family.brand` | NEW | DSH ships `montserrat-light/regular/medium.woff2` (300/400/500) + OFL; Dokk `design/fonts/` has only Inter + JetBrains Mono → vendor the three woff2 + OFL before using brand text |
| `--dsw-font-family` | composed (`--dsh-font-family-text` list + fallback) | — (no Dokk key) | — | runtime user-font override in DSH; Dokk's `font.family.*` are the stack; composed CSS vars already reference families |

**Sizes** — existing `font.size` keys stay (`caption` 11, `body` 14, `headline` 17, `title` 22, `display` 28, `largeTitle` 34); DSH adds the following (all NEW, open map → no schema change):


| Dokk `font.size` key | Value (px) | DSH source | Status |
|---|---|---|---|
| `small` | 12 | `xxs-12`, `markdown-small`, inline code `markdown-code` | NEW |
| `subhead` | 13 | `xs-13`, `markdown-table` | NEW |
| `callout` | 15 | ApprovalPanel headline / warning title 15/24 | NEW |
| `bodyLarge` | 16 | `m-18` (size 16), `base-16` | NEW |
| `heading` | 20 | `l-20` | NEW |
| `headingLarge` | 24 | `xl-24` | NEW |
| `markdownH1` | 21 | `--dsw-font-markdown-h1` 21/30 | NEW |
| `markdownH2` | 19 | `--dsw-font-markdown-h2` 19/28 | NEW |
| `markdownH3` | 18 | `--dsw-font-markdown-h3` 18/26 | NEW |

**Line heights** — Dokk's `lineHeight` map is unitless multipliers (Swift `CGFloat`, CSS unitless). DSH leading is px-derived; the new keys below are exact ratios to 3 decimals (≤ 0.1 px drift at the referenced size). Existing `lineHeight.body` (1.5) is **kept** and reused for 12/18 and 16/24; `lineHeight.caption` (1.3), `headline`, `title`, `display`, `largeTitle`, `code` (1.5) stay live for legacy Apple styles.


| Dokk `lineHeight` key | Ratio | px pair | Status |
|---|---|---|---|
| `captionTight` | 1.273 | 11/14 | NEW |
| `captionWide` | 1.364 | 11/15 (menu group heading) | NEW |
| `badge` | 1.545 | 11/17 (Tag) | NEW |
| `codeWide` | 1.727 | 11/19 (code block) | NEW |
| `codeTight` | 1.455 | 11/16 (code block small) | NEW |
| `codeInline` | 1.583 | 12/19 (inline code) | NEW |
| `smallWide` | 1.667 | 12/20 (markdown small) | NEW |
| `subhead` | 1.538 | 13/20 | NEW |
| `subheadTight` | 1.385 | 13/18 (approval strip) | NEW |
| `subheadWide` | 1.692 | 13/22 (settings group title, markdown table) | NEW |
| `bodyRelaxed` | 1.571 | 14/22 (DSH base; `body`/`bodyStrong` point here) | NEW |
| `bodyWide` | 1.714 | 14/24 (markdown base/H4) | NEW |
| `callout` | 1.6 | 15/24 | NEW |
| `titleSmall` | 1.75 | 16/28 (`m-18`) | NEW |
| `heading` | 1.4 | 20/28 | NEW |
| `headingLarge` | 1.333 | 24/32 | NEW |
| `markdownH1` | 1.429 | 21/30 | NEW |
| `markdownH2` | 1.474 | 19/28 | NEW |
| `markdownH3` | 1.444 | 18/26 | NEW |

**Role shorthands** (`font.style`; size/weight/lineHeight refs are existing token keys)

| DSH shorthand | Value | Dokk `font.style` key | Status | Note |
|---|---|---|---|---|
| `--dsw-font-xxxs-11` | 400 11/14 | `caption` | EXISTS | update `lineHeight` → `captionTight` |
| `--dsw-font-xxxs-strong-11` | 500 11/14 | `captionStrong` | NEW | 500 ink for buttons sm / captions |
| `--dsw-font-xxs-12` | 400 12/18 | `small` | NEW | size `small`, lineHeight `body` |
| `--dsw-font-xxs-strong-12` | 500 12/18 | `smallStrong` | NEW | |
| `--dsw-font-xs-13` | 400 13/20 | `subhead` | NEW | menu item, tooltip, toast |
| `--dsw-font-xs-strong-13` | 500 13/20 | `subheadStrong` | NEW | |
| `--dsw-font-s-14` | 400 14/22 | `body` | EXISTS | update `lineHeight` → `bodyRelaxed` |
| `--dsw-font-s-strong-14` | 500 14/22 | `bodyStrong` | EXISTS | update `lineHeight` → `bodyRelaxed` |
| `--dsw-font-m-18` | 500 16/28 | `titleSmall` | NEW | DSH name says 18; size is **16** |
| `--dsw-font-base-16` | 400 16/24 | `bodyLarge` | NEW | |
| `--dsw-font-base-strong-16` | 500 16/24 | `bodyLargeStrong` | NEW | dialog title, settings panel title |
| `--dsw-font-l-20` | 500 20/28 | `heading` | NEW | |
| `--dsw-font-xl-24` | 600 24/32 | `headingLarge` | NEW | only feature-UI weight > 500 besides markdown |
| `--dsw-font-markdown-h1` | 700 21/30 | `markdownH1` | NEW | |
| `--dsw-font-markdown-h2` | 700 19/28 | `markdownH2` | NEW | |
| `--dsw-font-markdown-h3` | 700 18/26 | `markdownH3` | NEW | |
| `--dsw-font-markdown-h4` | 600 14/24 | `markdownH4` | NEW | |
| `--dsw-font-markdown-base` | 400 14/24 | `markdownBase` | NEW | |
| `--dsw-font-markdown-base-strong` | 600 14/24 | `markdownBaseStrong` | NEW | |
| `--dsw-font-markdown-base-italic` | italic 400 14/24 | — | **unsupported** | `font.style` has no italic flag (§4.2) |
| `--dsw-font-markdown-base-strong-italic` | italic 600 14/24 | — | **unsupported** | ditto |
| `--dsw-font-markdown-table` | 400 13/22 | `markdownTable` | NEW | size `subhead`, lineHeight `subheadWide` |
| `--dsw-font-markdown-table-head` | 500 13/22 | `markdownTableHead` | NEW | |
| `--dsw-font-markdown-small` | 400 12/20 | `markdownSmall` | NEW | size `small`, lineHeight `smallWide` |
| `--dsw-font-markdown-small-strong` | 600 12/20 | `markdownSmallStrong` | NEW | |
| `--dsw-font-markdown-small-italic` | italic 400 12/20 | — | **unsupported** | no italic flag |
| `--dsw-font-markdown-small-strong-italic` | italic 600 12/20 | — | **unsupported** | no italic flag |
| `--dsw-font-markdown-code` | 400 12/19 mono | `code` | EXISTS | remap from 14/1.5 to size `small`, weight `regular`, family `mono`, lineHeight `codeInline` |
| `--dsw-font-markdown-code-block` | 400 11/19 mono | `codeBlock` | NEW | size `caption`, weight `regular`, family `mono`, lineHeight `codeWide` |
| `--dsw-font-markdown-code-block-small` | 400 11/16 mono | `codeBlockSmall` | NEW | lineHeight `codeTight` |

Additional new `font.style` entries derived from component CSS (all NEW; sizes/weights reference existing keys):

| Dokk `font.style` key | size / weight / lineHeight / family | DSH use |
|---|---|---|
| `captionWide` | `caption` / `regular` / `captionWide` / system | menu group label 11/15 |
| `badge` | `caption` / `medium` / `badge` / system | Tag 11/17 500 |
| `subheadTight` | `subhead` / `regular` / `subheadTight` / system | approval strip 13/18 |
| `callout` | `callout` / `medium` / `callout` / system | approval headline 15/24 500 |

**Existing styles left untouched:** `headline` (17/600), `title` (22/700), `display` (28/700), `largeTitle` (34/700) have no DSH equivalent (DSH tops out at 24/32 and markdown 21/30); they remain for Apple surfaces/empty states. New DSH styles omit `appleTextStyle` so the generator emits `.system(size:weight:)` with the exact px size — `appleTextStyle` resolves to semantic `Font.body/.caption/...` which would discard the DSH size and line height. Existing styles that keep `appleTextStyle` (`caption`, `body`, `bodyStrong`, `headline`, `title`, `display`, `largeTitle`) still emit semantic Apple fonts; `code` stays mono with `Font.custom("JetBrains Mono", size:)` — the generator hard-codes that name and its size comes from `font.size.small` after the remap.

**Weights** — existing `font.weight.regular/medium/semibold/bold` = 400/500/600/700 cover DSH. DSH's Figma weight 510 renders as 500 (see `design-platform.css:1-3`); feature UI stays ≤ 500. `font.weight` unchanged.


### 3.7 (g) Component anatomy — new `component` entries (NEW; schema change)

`component` is currently a closed schema object with 6 fixed components; the generator accepts any `component.<name>` object of number|string values. Proposed schema: either list the 15 entries below or replace the closed block with `"additionalProperties": { "type": "object", "additionalProperties": { "type": ["number","string"] } }`. String values name token keys (`"radius": "xl"` → `DokkTheme.Radius.xl`, CSS `--dokk-component-dialog-radius: xl`); numbers are pt/px. `cornerShape: "round"`, `borderWidth: "hairline"` and alpha/colour refs are resolved by the consuming component (the generator emits them as `String`, unchanged).

Required 11 + 4 extras (settings shell/card, segmented control, pill) because they carry the DSH chrome. Source lines are DSH v0.4.0-rc.1.


#### `component.dialog` — Modal dialog

Source: `ui-primitives/src/client/Modal.module.css:12-110`

| Key | Value | Note |
|---|---|---|
| `width` | `380` | max-width min(380px, 100%) |
| `widthWide` | `440` | RiskConfirmation width min(440px, 100%) |
| `radius` | `panel` | R28 |
| `paddingX` | `24` | header/body/footer 24px side pads |
| `paddingTop` | `22` | header padding-top |
| `paddingBottom` | `24` | dialog padding-bottom |
| `gap` | `20` | dialog flex gap |
| `headerGap` | `8` |  |
| `bodyGap` | `20` | header+body margin-top 8 when header present |
| `titleFont` | `bodyLargeStrong` | 16/24 500 |
| `bodyFont` | `body` | 14/22 |
| `footerGap` | `8` |  |
| `closeSize` | `28` |  |
| `closeRadius` | `sm` | R8 |
| `elevation` | `prominent` |  |
| `scrim` | `mask1` | modal mask alpha |
| `scrimBlur` | `none` | `--dsw-mask-blur: none` |
| `border` | `0` | elevation stroke is baked into shadow |

#### `component.settingsPanel` — Settings shell (extra)

Source: `ui-settings-general/src/client/SettingsRoot.module.css:98-160`

| Key | Value | Note |
|---|---|---|
| `width` | `824` |  |
| `height` | `800` | min(800px, 100vh - 48px) |
| `navRailWidth` | `212` | grid 212px + 1fr |
| `radius` | `panel` | R28 |
| `headerHeight` | `54` |  |
| `navPaddingTop` | `10` |  |
| `navPaddingX` | `12` |  |
| `navGap` | `4` |  |
| `navCellHeight` | `40` |  |
| `navCellPaddingLeft` | `12` |  |
| `navCellPaddingRight` | `16` |  |
| `navCellGap` | `8` |  |
| `navCellRadius` | `md` | R12 |
| `navCellFont` | `body` | 14/22 400 |
| `titleFont` | `bodyLargeStrong` | 16/24 500 |
| `titlePaddingTop` | `22` |  |
| `titlePaddingBottom` | `8` |  |
| `titlePaddingLeft` | `24` |  |
| `elevation` | `prominent` |  |
| `fill` | `surfaceRaised` | bg-layer-2 |

#### `component.settingsCard` — Settings card (extra)

Source: `docs/ui-radius.md:98-108`; `GeneralSection.module.css:27-34`, `FontSizeRow.module.css:9-30`

| Key | Value | Note |
|---|---|---|
| `radius` | `xl` | R20 |
| `borderWidth` | `hairline` | 0.5px |
| `borderColor` | `borderL4` | --dsw-alias-settings-card-stroke |
| `fill` | `settingsCardBg` | bg-layer-2 |
| `paddingX` | `16` | card padding 0 16px |
| `rowPaddingY` | `16` |  |
| `rowGap` | `4` | title→desc |
| `rowFont` | `body` | 14/22 400 |
| `rowDescFont` | `small` | 12/18 400 |
| `groupGap` | `10` |  |
| `sectionGap` | `28` |  |
| `dividerWidth` | `hairline` | 0.5px |
| `dividerColor` | `borderL2` |  |
| `groupTitleFont` | `subheadStrong` | DSH 13/22 500 (2px leading delta accepted) |

#### `component.tabs` — SegmentedTabs

Source: `ui-primitives/src/client/SegmentedTabs.module.css:1-58`

| Key | Value | Note |
|---|---|---|
| `trackRadius` | `lg` | R16 |
| `tabRadius` | `md` | R12 |
| `inset` | `4` |  |
| `height` | `34` |  |
| `paddingX` | `12` |  |
| `font` | `body` | DSH 14/20 |
| `activeWeight` | `medium` | 500 |
| `trackFill` | `surfaceContainerHighest` | bg-module-platform |
| `indicatorFill` | `surfaceContainerHigh` | bg-layer-3 |
| `indicatorStroke` | `borderL3` | 0.5px |
| `indicatorStrokeWidth` | `hairline` |  |
| `heightSmall` | `30` | data-size=sm |
| `insetSmall` | `2` |  |
| `trackRadiusSmall` | `14` | calc(R12 + inset 2) — off-scale exception |
| `transitionMs` | `180` |  |

#### `component.segmentedControl` — SegmentedControl (extra)

Source: `ui-primitives/src/client/SegmentedControl.module.css:1-70`

| Key | Value | Note |
|---|---|---|
| `trackRadius` | `md` | R12 |
| `segmentRadius` | `sm` | R8 |
| `inset` | `4` |  |
| `gap` | `2` |  |
| `height` | `28` |  |
| `paddingX` | `16` |  |
| `font` | `subhead` | 13/20 500 |
| `trackFill` | `interactiveBgHover` | translucent alpha |
| `indicatorFill` | `surface` | bg-layer-1 |
| `indicatorElevation` | `soft` |  |
| `transitionMs` | `160` |  |

#### `component.menu` — Menu + MenuSurface

Source: `ui-primitives/src/client/Menu.module.css:1-360`, `MenuSurface.module.css:1-55`, `docs/ui-radius.md:71`

| Key | Value | Note |
|---|---|---|
| `radius` | `lg` | R16 |
| `compactRadius` | `md` | R12 |
| `padding` | `4` |  |
| `itemRadius` | `md` | R12 |
| `compactItemRadius` | `sm` | R8 |
| `itemHeight` | `34` | --dsh-menu-row-height |
| `denseItemHeight` | `30` |  |
| `compactItemHeight` | `24` |  |
| `itemPaddingX` | `8` |  |
| `itemPaddingY` | `6` |  |
| `compactItemPaddingX` | `6` |  |
| `compactItemPaddingY` | `2` |  |
| `itemGap` | `6` |  |
| `compactItemGap` | `5` |  |
| `itemFont` | `subhead` | 13/20 |
| `compactItemFont` | `caption` | DSH 11/17 |
| `labelFont` | `captionWide` | 11/15 |
| `labelPaddingX` | `8` |  |
| `labelPaddingY` | `6` |  |
| `iconSize` | `14` |  |
| `compactIconSize` | `12` |  |
| `shortcutFont` | `caption` | DSH 11/16 |
| `separatorWidth` | `hairline` | 0.5px |
| `separatorMarginX` | `8` |  |
| `separatorMarginY` | `3` |  |
| `footerGap` | `3` |  |
| `minWidth` | `144` |  |
| `maxWidth` | `360` |  |
| `compactMinWidth` | `156` |  |
| `submenuMinWidth` | `163` |  |
| `anchorOffset` | `4` |  |
| `viewportMargin` | `12` |  |
| `elevation` | `prominent` |  |
| `elevationStroke` | `borderL1` | light menus rebind stroke to l1; dark menu material to l3 |
| `surface` | `menuSurface` | translucent fill |
| `surfaceMac` | `menuSurfaceMac` | macOS 94% fill |
| `backdropFilter` | `menuBackdrop` | blur(40px) saturate(150%) |
| `rowHover` | `interactiveBgHover` | alpha |
| `rowDangerHover` | `interactiveBgHoverDanger` |  |
| `disabledOpacity` | `0.4` |  |

#### `component.tooltip` — Tooltip

Source: `ui-primitives/src/client/Tooltip.module.css:1-90`, `ShortcutKeys.module.css:1-30`

| Key | Value | Note |
|---|---|---|
| `radius` | `sm` | R8 |
| `paddingX` | `7` |  |
| `paddingY` | `3` |  |
| `gap` | `8` |  |
| `font` | `subhead` | 13/20 |
| `maxWidthRatio` | `0.5` | min(50vw, 100vw - 24px) |
| `viewportInset` | `24` |  |
| `enterMs` | `150` |  |
| `keycapHeight` | `16` |  |
| `keycapMinWidth` | `16` |  |
| `keycapPaddingX` | `2` |  |
| `keycapRadius` | `sm` | R4 |
| `keycapFont` | `caption` | DSH 11/14 |
| `keycapGap` | `2` |  |
| `keycapBg` | `tooltipKeyBg` |  |
| `bg` | `tooltipBg` |  |
| `fg` | `tooltipFg` |  |
| `zIndex` | `1100` | portaled |

#### `component.toast` — Toast

Source: `ui-primitives/src/client/Toast.module.css:1-95`

| Key | Value | Note |
|---|---|---|
| `radius` | `lg` | R16 |
| `paddingY` | `12` |  |
| `paddingX` | `16` |  |
| `gap` | `10` |  |
| `font` | `body` | 14/22 |
| `maxWidth` | `640` |  |
| `topOffset` | `40` |  |
| `elevation` | `lv3` | --dsw-shadow-lv3 |
| `enterMs` | `160` |  |
| `fadeMs` | `1000` |  |
| `holdMs` | `3000` | default --dsh-toast-hold |
| `bg` | `toastBg` | dark in both themes |
| `fg` | `toastFg` | #ffffff both |
| `actionFg` | `toastAction` | #7aaaff both |
| `iconTone` | `statusWarnLabel` |  |
| `successIconTone` | `statusSuccessPrimary` |  |
| `zIndex` | `1100` |  |

#### `component.badge` — Tag badge

Source: `ui-primitives/src/client/Tag.module.css:1-70`

| Key | Value | Note |
|---|---|---|
| `radius` | `pill` | 999px |
| `cornerShape` | `round` | capsule opt-out |
| `paddingX` | `8` |  |
| `paddingY` | `1` |  |
| `font` | `badge` | 11/17 500 |
| `weight` | `medium` | 500 |
| `tintAlpha` | `0.1` | success/info/danger tone tint |
| `warningTintAlpha` | `0.12` | warning tone tint |
| `borderWidth` | `hairline` | outline tone 0.5px border-l4 |

#### `component.pill` — Pill (extra)

Source: `ui-primitives/src/client/Pill.module.css:1-55`

| Key | Value | Note |
|---|---|---|
| `radius` | `pill` | 999px |
| `cornerShape` | `round` |  |
| `height` | `24` |  |
| `paddingX` | `8` |  |
| `gap` | `4` |  |
| `font` | `small` | 12/18 |
| `activeFill` | `buttonGhostActiveBg` |  |
| `activeStroke` | `buttonGhostActiveBorder` | inset 1px |
| `hoverFill` | `interactiveBgHover` |  |
| `disabledOpacity` | `0.4` |  |
| `focusRingWidth` | `focusRing` | 2px |
| `focusRingOffset` | `2` |  |

#### `component.switch` — Switch

Source: `ui-primitives/src/client/Switch.module.css:1-60`

| Key | Value | Note |
|---|---|---|
| `width` | `36` |  |
| `height` | `20` |  |
| `padding` | `2` |  |
| `radius` | `pill` | 999px |
| `cornerShape` | `round` |  |
| `thumbSize` | `16` |  |
| `thumbRadius` | `pill` | 50% |
| `travel` | `16` | translateX(16px) |
| `offTrack` | `borderL3` | alpha |
| `onTrack` | `accent` | monochrome ink track |
| `thumbOn` | `onAccent` |  |
| `thumbOff` | `switchThumb` |  |
| `disabledOpacity` | `0.5` |  |
| `transitionMs` | `120` |  |
| `focusRingWidth` | `focusRing` | 2px |
| `focusRingOffset` | `2` |  |

#### `component.slider` — Slider (NOT IN DSH)

Source: no DSH source in v0.4.0-rc.1 — composed from Switch + border/brand tokens

| Key | Value | Note |
|---|---|---|
| `trackHeight` | `4` | synthesized |
| `trackRadius` | `pill` | 999px |
| `cornerShape` | `round` |  |
| `trackOff` | `borderL3` |  |
| `trackOn` | `accent` |  |
| `thumbSize` | `16` |  |
| `thumbRadius` | `pill` |  |
| `thumbFill` | `onAccent` |  |
| `thumbOffFill` | `switchThumb` |  |
| `disabledOpacity` | `0.5` |  |
| `focusRingWidth` | `focusRing` | 2px |
| `focusRingOffset` | `2` |  |
| `transitionMs` | `120` |  |
| `NOTE` | `SYNTHESIZED` | DSH has no range input / Slider token or component; this is a Dokk proposal. |

#### `component.approvalCard` — Approval card

Source: `ui-approval/src/client/ApprovalPanel.module.css:1-220`

| Key | Value | Note |
|---|---|---|
| `radius` | `xl` | R20 |
| `borderWidth` | `1` | real 1px state-colored border (NOT hairline) |
| `borderColor` | `statusWarnSecondary` |  |
| `fill` | `inputBg` | --dsw-specific-input-major |
| `elevation` | `lv2` | --dsw-shadow-lv2 |
| `stripPaddingX` | `16` |  |
| `stripPaddingY` | `10` |  |
| `stripGap` | `8` |  |
| `stripFill` | `statusWarnTertiary` |  |
| `stripFg` | `statusWarnPrimary` | contrast 1.99:1 — decorative strip with StateDot |
| `stripFont` | `subheadTight` | 13/18 |
| `bodyPaddingX` | `16` |  |
| `bodyPaddingTop` | `12` |  |
| `bodyGap` | `6` |  |
| `headlineFont` | `callout` | 15/24 500 |
| `descriptionFont` | `subhead` | 13/20 |
| `actionPaddingX` | `16` |  |
| `actionPaddingY` | `14` |  |
| `actionGap` | `8` |  |
| `actionColumnGap` | `16` |  |
| `rejectHover` | `interactiveBgHoverDanger` |  |
| `rejectHoverFg` | `statusDangerPrimary` |  |
| `warningPopoverWidth` | `420` |  |
| `warningPopoverPadding` | `24` |  |
| `warningPopoverElevation` | `panel` |  |

#### `component.toolCallCard` — Tool call card

Source: `ui-tool/src/client/tool/components/ToolRow.module.css:1-120`, `ToolDetails.module.css:1-70`, `ToolCallTree.module.css:1-25`, `AskQuestionCard.module.css:1-40`

| Key | Value | Note |
|---|---|---|
| `rowHeight` | `24` | single-line summary row |
| `rowFont` | `subhead` | 13/24 |
| `rowTitleWeight` | `regular` | 400; cordis_ tools 500 |
| `connectorSize` | `2` | 2×2 dot |
| `nestedIndent` | `22` |  |
| `nestedPaddingLeft` | `8` |  |
| `nestedGap` | `4` |  |
| `detailMarginLeft` | `4` |  |
| `detailMarginY` | `4` |  |
| `detailRadius` | `xl` | R16 |
| `detailBorderWidth` | `hairline` | 0.5px |
| `detailBorderColor` | `borderL1` |  |
| `detailFill` | `codeSurface` | --dsw-alias-markdown-code-block |
| `detailPaddingX` | `14` |  |
| `detailPaddingY` | `10` |  |
| `detailFont` | `subhead` | 13/20 |
| `detailDividerWidth` | `hairline` | 0.5px |
| `detailDividerColor` | `borderL2` |  |
| `detailMaxHeight` | `320` |  |
| `askCardRadius` | `xl` | R16 |
| `askCardPaddingX` | `20` |  |
| `askCardPaddingY` | `16` |  |
| `askCardGap` | `16` |  |
| `askCardFill` | `background` | bg-base |
| `askCardBorder` | `borderL1` | 0.5px |
| `diffAddedTone` | `statusSuccessPrimary` |  |
| `diffRemovedTone` | `statusDangerPrimary` |  |

#### `component.diff` — Diff (DiffBlock + FileDiff)

Source: `ui-primitives/src/client/DiffBlock.module.css:1-80`, `ui-deliverables/src/client/FileDiff.module.css:1-30`, `docs/ui-radius.md:43`

| Key | Value | Note |
|---|---|---|
| `radius` | `xl` | shared code/diff/preview-card radius R16 |
| `headerHeight` | `38` |  |
| `headerPaddingLeft` | `8` |  |
| `headerPaddingRight` | `6` |  |
| `headerBorder` | `borderL3` | 0.5px |
| `font` | `codeBlock` | 11/19 |
| `lineHeight` | `22` | FileDiff line-height/min-height 22px |
| `addedBg` | `fileDiffAddedBg` |  |
| `addedGutter` | `fileDiffAddedGutter` |  |
| `addedMarker` | `fileDiffAddedMarker` |  |
| `deletedBg` | `fileDiffDeletedBg` |  |
| `deletedGutter` | `fileDiffDeletedGutter` |  |
| `deletedMarker` | `fileDiffDeletedMarker` |  |
| `inlineAddedFill` | `codeDiffAdded` | alpha 8%/12% |
| `inlineDeletedFill` | `codeDiffDeleted` | alpha 8%/12% |
| `markerWidth` | `3` | inset 3px 0 bar |
| `hunkHeaderPaddingX` | `16` |  |
| `hunkHeaderPaddingY` | `4` |  |
| `hunkGap` | `8` |  |
| `bodyPaddingTop` | `8` |  |
| `bodyPaddingBottom` | `16` |  |
| `emptyFill` | `diffEmptyFill` | alpha |
| `splitDivider` | `borderL3` | 0.5px |
| `emptyLineMinHeight` | `22` |  |
| `numberColumn` | `3.5em` |  |

Every existing `component` entry stays valid (`button`, `input`, `card`, `sidebarItem`, `chatBubble`, `emptyState`): `button.radius` refs `md` (Dokk md = R8 = DSH sm button R8); `sidebarItem.radius` refs `sm` (R8); `card.elevation: "level1"` keeps pointing at the re-pointed DSH `lv1` value; `component.card.padding` 16 is unchanged. **Existing anatomy values vs DSH defaults (design-owner decision, not required for validity):** `component.button.height` 26 vs DSH sm 28 / md 36; `component.input.height` 28 + `radius` "md" (R8) vs DSH input 32 / R12; `component.card.radius` "lg" (R12) vs DSH content cards R16 and settings cards R20. Re-point `card.radius` to "xl" (R16) for content cards or use the new `settingsCard` entry (R20) for settings; existing Swift atoms also stroke `DokkCard` with `BorderWidth.thin` (1pt) — DSH neutral card borders are `hairline` (0.5pt), so switch bordered cards/dividers to `borderWidth.hairline` during the component port.


### 3.8 Auxiliary scales (motion, borderWidth, opacity, zIndex, gradients)

| DSH token / value | Value | Dokk destination | Status | Note |
|---|---|---|---|---|
| `--dsh-hairline-width` (runtime) | `max(1, floor(0.5 × dpr)) / dpr`; CSS fallback `0.5px` | `borderWidth.hairline` | NEW | open map; web adds the DPR listener that publishes `--dokk-hairline-width` (DSH `ui-theme/src/client/styles.ts:5-35`) and uses it as the CSS fallback; Swift uses `BorderWidth.hairline` (0.5) |
| `--dsw-focus-ring-width` | `2px` | `borderWidth.focusRing` | NEW | open map; colour is `color.semantic.focusRing`; offsets component-owned; dense tables may keep 1px |
| `--ds-transition-duration-fast` | `0.1s` (100 ms) | `motion.duration.fast` | NEW | |
| `--ds-transition-duration` | `0.2s` (200 ms) | `motion.duration.base` | NEW | |
| `--ds-transition-duration-slow` | `0.3s` (300 ms) | `motion.duration.slow` | NEW | existing `short` 150 / `medium` 300 / `long` 500 / `extended` 700 stay |
| `--ds-ease-in-out` | `cubic-bezier(0.4, 0, 0.2, 1)` | `motion.easing.inOut` | NEW | existing `standard` is `cubic-bezier(0.2, 0, 0, 1)`; keep both, DSH CSS uses `inOut` |
| DSH disabled opacity (Button/Switch/Menu/Pill/Segmented) | `0.4` (switch `0.5`) | `opacity.disabled` | EXISTS | value change 0.38 → 0.4 (DSH); add `opacity.disabledStrong` = 0.5 (NEW) for switches |
| DSH menu card z | 100 | `zIndex.dropdown` | EXISTS | value 100 already matches |
| DSH modal root z | 1000 | `zIndex.modal` | EXISTS | Dokk ladder (modal 400, popover 500, tooltip 600) is relative ordering; keep ladder, do not import literal 1000/1100 |
| DSH toast z | 1100 (above modal 1000) | `zIndex.toast` | NEW | `700` (above tooltip 600) keeps the DSH "toast above modal" relation in Dokk's ladder |
| DSH menu/tooltip portal z | 1100 / 1100 | `zIndex.popover` / `zIndex.tooltip` | EXISTS | existing 500 / 600; keep |
| `--dsw-gradient-onboarding-violet-stops` | `#2a2fb6 33.102%, #8b76f6 50.954%, #c5c0ff 85.326%, #2a2fb6` | `gradient.onboardingViolet` | NEW | new `gradient` section (schema) |
| `--dsw-gradient-onboarding-blue-stops` | `#3964fe 18.75%, #398efe 51.78%, #6dccff 86.252%, #3964fe` | `gradient.onboardingBlue` | NEW | |
| `--dsw-gradient-onboarding-cyan-stops` | `#0293b4 21.154%, #2dc8eb 50.954%, #aff0ff 85.326%, #0293b4` | `gradient.onboardingCyan` | NEW | |
| `--dsw-mask-blur` / `--dsw-menu-backdrop-filter` | `none` / `blur(40px) saturate(150%)` | `elevation.material.*` | NEW | see §3.4 |
| `--dsw-linear-gradient-think` / `--dsw-linear-think-select` | see §3.4 | `gradient.thinkFade` / `gradient.thinkFadeSelected` | NEW | |

`spacing`, `iconSize`, `density`, `hitTarget`, `controlSize`, `layout` have no DSH token counterparts (DSH sizes are component-local, e.g. Button 28/36, Input 32, nav cell 40, menu row 34); the component anatomy entries carry those dimensions. Dokk's existing scales stay.


## 4. Missing / unsupported — what the Dokk schema cannot represent without a change

### 4.1 Schema/generator changes this mapping needs

| # | Need | Why | Proposed change |
|---|---|---|---|
| 1 | **Alpha colour channel** | ~43 DSH tokens are `rgba()` / `transparent` (`border-l1..l4`, masks, hover fills, menu surface, code-diff fills, glass/washes, document selection); `color.semantic`/`color.component` values must be `#rrggbb` (schema pattern + `check_hex` + Swift `dynamicColor`) | add `color.alpha` (`light`/`dark` maps of CSS colour strings, no contrastPairs) to `color`; generator emits `--dokk-alpha-*` + alpha-aware Swift colours (`DokkAlpha`). `color.themes` optional/omitted (alpha values are neutral & theme-invariant; `sidebarTint` derives from `sidebar-fill`) |
| 2 | **`color.code` section** | 23 opaque code/syntax tokens have no semantic role equivalent | add `color.code` (`light`/`dark`) to `color`; emit `--dokk-code-*` + Swift `CodeColors` dynamic colours; no theme overrides |
| 3 | **Native Swift elevation** | `elevation` only supports `shadow` CSS strings; Swift emits `Elevation.Shadow: String` and no view uses shadows | add `elevation.stroke`, `elevation.material`, `elevation.native` (per-surface `light`/`dark` array of `{x,y,blur,spread,color,alpha}`); emit `DokkElevation` (`DokkShadow` + stroke); SwiftUI maps soft layers to `.shadow(...)`, hairline (`blur 0, spread 0.5`) to an overlay `strokeBorder` because `.shadow` has no spread |
| 4 | **`cornerShape`** | root object is closed (`additionalProperties: false`) | add top-level `cornerShape: { surface, round }`; web emits `--dokk-corner-shape` + `@supports` universal rule; Swift exposes `.continuous` factory |
| 5 | **`gradient` section** | 5 DSH gradient strings (`think` ×2, onboarding ×3) are L/D mode-dependent CSS strings; `elevation.shadow` is mode-agnostic and in the wrong category | add top-level `gradient` (`thinkFade`, `thinkFadeSelected`, `onboardingViolet/Blue/Cyan`, light/dark); `gradient` is a new root key too |
| 6 | **Component anatomy** | `component` is a closed set of 6 components with fixed keys | allow the 15 entries in §3.7 (list them or open `additionalProperties: {type: object, additionalProperties: {type: [number,string]}}`) |
| 7 | **Theme key parity** | generator requires every theme's `semantic`/`component` key list to equal dark's, **in order**; this mapping adds 33 semantic + 52 component keys → 85 × 5 themes = 425 more values | preferred: let `color.themes.<id>` be **sparse overrides** merged over `color.semantic.dark`/`color.component.dark`; fallback: script-fill all 5 themes with the DSH dark values (themes keep only their accent overrides) |
| 8 | **`font.style` italic flag** | 4 DSH markdown italic roles cannot be expressed (`size`/`weight`/`family`/`lineHeight`/`appleTextStyle` only) | add optional `"italic": true` to `font.style` items (CSS `font-style: italic`; Swift `.italic()`), or accept dropping the 4 italic roles |
| 9 | **Line-height units** | DSH leading is px; Dokk `lineHeight` is unitless ratio. The 19 ratio keys above are exact to 3 decimals (≤0.1px), but not px-exact at every size | optional: add `lineHeightPx` or allow `font.style.lineHeight` to be a number/px string; not required for the DSH look |
| 10 | **`color.primitive` stop grammar** | stops must match `^[0-9]{1,4}$`; DSH has `deepseek-700-delete`, `blue-50p`, `green-500-a08/a12`, `red-400-a12`, `red-600-a08` | do not promote these (alpha values live in `color.alpha.codeDiffAdded/Deleted`); `neutral` family collision stays unpromoted |

### 4.2 Things DSH has that cannot become a Dokk token as-is

- **DPR-aware hairline runtime** (`--dsh-hairline-width`): the value is computed in JS per device pixel ratio (`max(1, floor(0.5*dpr))/dpr`). `borderWidth.hairline = 0.5` is only the CSS fallback; web must port the `installThemeStyles` listener (`ui-theme/src/client/styles.ts:12-35`). Swift uses 0.5pt (native hairline is 1 device px at 2x; `1 / displayScale` is the analogue if exactness matters).
- **Menu material composite** (`fill + blur + saturate` + macOS 94% opaque backing + isolated layer): needs three tokens plus a CSS backing rule; the `menuSurfaceMac` value is darwin-only. DSH's `MenuSurface` adds an opaque backing behind page content over macOS vibrancy; Dokk's AppKit sidebar uses native material, so the glass/tint/wash tokens are only meaningful on web macOS — map them as alpha tokens and do not apply them to native AppKit chrome.
- **State-coloured real borders**: DSH uses 1px `state-warn-secondary` on approval cards and `state-error` danger hovers; these are *not* hairlines and stay real borders (1px). Keep them as semantic colour refs, not `borderWidth.hairline`.
- **`corner-shape: superellipse(1.5)`**: CSS-only; no SwiftUI equivalent. `.continuous` is the closest native curve; do not claim pixel parity. `corner-shape` also does not inherit, so CSS needs the universal selector like DSH (`corner-shape.css:20-26`), and every full-round radius needs `corner-shape: round`.
- **`color-mix(in srgb, …)` tokens**: `label-deep-diving`, `label-deep-diving-shimmer`, `tooltip-key-bg`, `onboarding-card-fill`, `onboarding-checkbox-border`, `bg-document-selection`, `code-diff-*`, `card-tile-fill`, `label-shimmer`, `diffEmptyFill` are computed colours. This mapping resolves them to hex/rgba in the tables (browser-accurate ±1/channel). Dokk has no `color-mix` concept; if DSH re-tunes a base, the derived Dokk value must be recomputed (note this in the generator or a comment).
- **DSH `color.themes`** don't exist (DSH has one light + one dark + third-party alias overrides); Dokk's 5 dark themes are Dokk-only. New DSH roles are theme-invariant by default; theme-specific accents (`buttonPrimaryBg` etc.) are a design-owner decision.
- **Onboarding gradients / illustrations** (`illustration-*` + 3 gradient stop lists): map to component/gradient tokens; artwork itself is out of token scope.

### 4.3 DSH values I could not locate (or that are internally inconsistent)

1. **`--dsw-alias-bg-l2` is undefined.** `ui-sidebar-terminal/src/client/terminal.module.css:5` (status strip) and `:14` (error strip) reference `var(--dsw-alias-bg-l2)`, but no sheet defines it (`design-platform.css` defines `bg-layer-2`, not `bg-l2`). I found no value; the mapping uses `surfaceRaised` (`bg-layer-2`) as the substitute and flags this as a DSH bug.
2. **Slider**: no `Slider`/range primitive, CSS, or tokens exist in DSH v0.4.0-rc.1 (only `IconSlidersTwoOutline`). The `component.slider` entry is a Dokk synthesis from Switch + border/brand tokens, **not** a DSH value.
3. **Filled destructive button fills**: DSH has no filled destructive button; destructive affordances are error-coloured ghost/menu rows with `interactive-bg-hover-danger`. `buttonDestructiveHoverBg`/`buttonDestructiveActiveBg` retain Dokk's `#da1e1e`/`#b91c1c` (both AA with white); `buttonDestructiveBg` is re-anchored to DSH red-600 `#ec1313` in both modes.
4. **Active/pressed tokens**: DSH has no `button-primary-active` / `button-secondary-active` / input-pressed tokens; `buttonPrimaryActiveBg` reuses `button-primary-hover`, `buttonSecondaryActiveBg` uses `button-ghost-active-fill`.
5. **Disabled colour tokens**: DSH disables by `opacity: 0.4` (switch 0.5); disabled fill/foreground hexes are opaque stand-ins (`button-primary-dimmed` / `label-caption`).
6. **`--dsh-button-outline-color`** is a component-local custom property (default `border-l3`) not a theme token; mapped to `color.alpha.borderL3`.
7. **General text selection token**: only `bg-document-selection` exists (PDF text layer); no app-wide `::selection` token.
8. **Terminal colours**: no dedicated `--dsw-alias-terminal-*` tokens; the recipe in §3.3.3 is the whole surface. Terminal font size is a DSH setting (`--dsh-terminal-font-size`, 10–20 px, default 13) with no token in the theme sheets.
9. **`--dsw-static-neutral-bluish-60` in dark** is overridden to `rgb(249, 250, 251)` (same as `-50`) at `design-platform.css:154`; the dark aliases that would consume it are themselves overridden (`bg-module-platform` → `bluish-800`), so it has no effect on mapped aliases — recorded as-is and not promoted (see §3.1.6).
10. **`--dsw-static-deepseek-700-delete`** is a one-off stop with a non-numeric name; no alias uses it in v0.4.0-rc.1 (grep), value `rgb(47, 76, 143)` — not promoted.
11. **DSH `zIndex` tokens**: none — 100/1000/1100 are literals in component CSS (`Menu`, `Modal`, `Toast`, `Tooltip`); see §3.8 for the Dokk ladder mapping.
12. **Montserrat font files**: DSH ships `montserrat-light/regular/medium.woff2` + `Montserrat-OFL.txt` under `ui-theme/src/styles/`; Dokk `design/fonts/` has only Inter + JetBrains Mono. The brand family token is proposed, but the assets are not present in Dokk yet.

### 4.4 Contrast findings (must be handled with the mapping)

Measured with `scripts/check-contrast.py`'s WCAG formula; all 70 existing pairs stay green under the proposed values (verified by simulation — see §5). DSH's own palette contains values below Dokk's gate, so the mapping deliberately guards them:

| DSH value | Ratio(s) | Handling |
|---|---|---|
| `label-tertiary` `#81858c` on `#ffffff` | 3.71:1 | cannot back `onSurfaceMuted` (4.5 pair) → `onSurfaceMuted` maps to `label-secondary` `#61666b` (5.80:1 / 12.11:1); DSH tertiary becomes new unpaired `onSurfaceTertiary`. Same choice for `inputPlaceholderFg` (DSH placeholder is tertiary) → `label-secondary` |
| `label-caption` `#adb2b8` on `#ffffff` | 2.13:1 | new unpaired `onSurfaceCaption`; not paired |
| `label-tertiary` used as `outline`/`outlineVariant` | 3.71:1 light / 8.54:1 dark | meets the 3.0 non-text pairs; true hairline alpha lives in `color.alpha.borderL1..L4` |
| `link` / `statusInfoPrimary` `#4176e6` on white | 4.23:1 | below 4.5 for link text; pairs only at 3.0 (focus ring, info). Either accept DSH's blue or tune the light value to ≥4.5 (e.g. darken `#4176E6` ≈ `#3d6de0`) — design-owner decision |
| `statusSuccessPrimary` `#22c55e` on white | 2.28:1 | icon/fill only; no text pair |
| `statusWarnPrimary` `#f59e0b` / `statusWarnLabel` `#dd8629` on white | 2.15 / 2.79 | icon/fill/strip only; no text pair; approval strip `warnPrimary` on `warnTertiary` is 1.99:1 (DSH decorative strip) |
| `toastAction` `#7aaaff` on dark `toastBg` `#43454a` | 4.12:1 | no pair; DSH toast is dark in both modes |
| `fileDiffAddedMarker` `#01a241` on `#e6f4e7` | 2.96:1 (light) | decorative gutter marker + 3px bar; no pair |
| `buttonDestructiveFg` white on `state-error-primary` dark `#f25a5a` | 3.29:1 | dark `buttonDestructiveBg` uses DSH red-600 `#ec1313` (4.50:1 both modes) |
| `onSurfaceDimmed` `#e1e5ee` / `#43454a` | very low | disabled/low-emphasis ink by design; unpaired |


## 5. Integration notes (for the integrator applying this)

**Suggested apply order (one integrator change, then regenerate):**

1. **Schema** (`design/tokens.schema.json`): add `color.alpha`, `color.code`, `cornerShape`, `gradient`, `elevation.stroke/material/native`, the 15 `component` entries (or open `component`), and optional `font.style.items.italic`.
2. **`design/tokens.json`**:
   - extend `color.semantic.light`/`.dark` with 33 new roles (including the 13 `status*`), then re-point the 28 existing roles per §3.1.1;
   - extend `color.component.light`/`.dark` with 52 new roles, re-point the 30 existing ones per §3.1.3, keep `buttonGhostBg`, `buttonDestructiveHoverBg`, `buttonDestructiveActiveBg` as retained (or update `buttonDestructiveBg` as shown);
   - add `color.alpha` (43 keys) and `color.code` (23 keys) verbatim from the tables;
   - add the 60 promoted DSH primitives (`bluish`, `deepseek`, `amber`, `blue`, `green`, `red`, `violet`); leave DSH `neutral` unpromoted;
   - add `radius.xxl` 20 / `radius.panel` 28; `borderWidth.hairline` 0.5 / `focusRing` 2; `cornerShape`; the 19 `lineHeight`, 9 `font.size`, 26 `font.style`, `font.family.brand`; re-point `font.family.system/mono` and `font.style.caption/body/bodyStrong/code`; update `opacity.disabled` to 0.4 and add `opacity.disabledStrong` 0.5; add `zIndex.toast` 700; add `motion.duration.fast/base/slow` + `motion.easing.inOut`; add `gradient`; update `elevation.shadow.level1/2/3` to `lv1/lv2/lv3`, add the 8 shadow strings + `elevation.stroke/material/native`; add the 15 `component` anatomy entries.
   - **Themes:** either (preferred) relax `gen-tokens.py` to merge sparse `color.themes.<id>` overrides over `color.semantic.dark`/`color.component.dark`, or add the 33 semantic + 52 component keys to all five themes with the DSH dark values (keep each theme's existing accent overrides). If not done, `make tokens` fails on key/order mismatch.
   - **contrastPairs:** keep existing pairs (all pass, see below); add the six rows recommended in §3.2; do not add the failing pairs listed in §4.4.
3. **Generator** (`scripts/gen-tokens.py`): emit the new sections in `render_css` (light/dark + themes; `--dokk-alpha-*`, `--dokk-code-*`, `--dokk-corner-shape` + `@supports` universal rule, `--dokk-gradient-*`, `--dokk-elevation-stroke-color`, material vars) and `render_swift` (`DokkAlpha`, `CodeColors`, `DokkElevation`/`DokkShadow`, `DokkTheme.CornerShape`, `DokkTheme.Gradient`). Keep it stdlib-only and byte-stable; run `make tokens` twice.
4. **Web runtime:** port `installThemeStyles`'s DPR listener to publish `--dokk-hairline-width` on the document root (`ui-theme/src/client/styles.ts:12-35`); add a `corner-shape: round` pairing rule for `radius.pill`/`50%`; add the elevation guard (no `border` + elevation pair; elevated surfaces `border: 0`); port the menu `backdrop-filter` + translucent fill (`elevation.material.menuBackdropFilter` + `alpha.menuSurface`), and the macOS 94% overlay fill where applicable.
5. **SwiftUI:** add the `DokkElevation` shadow modifier (soft `.shadow` layers + hairline `strokeBorder`) and use `RoundedRectangle(..., style: .continuous)` everywhere tokens carry radius; no existing Swift view uses shadows, so this is additive. `scripts/check-ui-tokens.py` baseline stays at its current 1-file count only if new views use tokens.
6. **Docs:** update `design/AGENTS.md` (new sections + `cornerShape` + role mapping), and the AGENTS cards if a seam changes (this mapping adds no new seam).

**Gate evidence from this research (read-only; nothing executed against the repo):**

- **All 70 existing `contrastPairs` checks stay green** with the proposed values (simulated with `scripts/check-contrast.py`'s formula, light + dark). The only DSH value that would have failed an existing pair — dark `state-error-primary` `#f25a5a` as a filled destructive button (3.29:1 with white) — is handled by the dark `#ec1313` override. Existing pair count: 18 semantic × 2 modes + 17 component × 2 = 70 (themes multiply this in `check-contrast.py`).
- **DSH `label-tertiary` / `label-caption` / blue accent / status tones** are below Dokk's text thresholds; §4.4 lists the guard mapping and the six safe additions. This is the main design-owner decision (DSH fidelity vs. AA). Recommended default: keep the gate green via the guard roles as mapped; revisit `onSurfaceMuted` if DSH fidelity is preferred (drop the three `onSurfaceMuted` 4.5 pairs and map it to `label-tertiary`).
- **Existing keys are not renamed** (only values change), so no live token breaks by name; `OLD_NAME_ALIASES` (`text`→`onBackground`, `border`→`outline`, …) keep working. `radius.sm/md/lg/xl/pill` values are already 4/8/12/16/999 (unchanged); `elevation.shadow.level1/2/3` are re-pointed to DSH `lv1/lv2/lv3`.
- **Theme parity is the largest mechanical cost:** 33 semantic + 52 component new keys × 5 themes = 425 values if the generator stays strict. Prefer sparse theme overrides.
- **Breaking visual change (intended):** primary/accent surfaces move from indigo/teal/etc. to monochrome ink + one blue; light canvas becomes white (`#ffffff`) and dark `#151517`; existing themes' component colours (buttonPrimaryBg etc.) will be overwritten unless the team decides themes keep their accent hues. Report this as a visual, not key, breaking change.

**What was NOT changed:** `design/tokens.json`, `design/tokens.schema.json`, `design/generated/tokens.css`, `apple/Shared/Theme/DokkTheme.swift`, `scripts/*`. Only this research file was written.

## 6. Counts

| Bucket | DSH tokens mapped | New Dokk keys | Existing Dokk keys mapped (value change) |
|---|---|---|---|
| Core colour: alias + specific + menu-surface → `color.semantic` | 164 DSH colour names (141 alias + 22 specific + `menu-surface-fill`) | 33 new semantic roles (18 in §3.1.2 + 13 status in §3.2 + `codeBanner`/`inlineCode` in §3.3) | 28 semantic roles re-pointed |
| Core colour → `color.component` | (same 164 names) | 52 new component roles (48 in §3.1.4 + 4 in §3.3) | 30 component roles re-pointed (+3 retained: `buttonGhostBg`, `buttonDestructiveHoverBg`, `buttonDestructiveActiveBg`) |
| Translucent → `color.alpha` | (same names) | 43 new alpha keys (39 in §3.1.5 + 4 in §3.3) | — |
| Code/diff/JSON/syntax → `color.code` | 11 shiki + 12 opaque (6 file-diff + 6 json-tree) | 23 new code keys (12 opaque + 11 syntax) | 2 shared with semantic (`codeSurface`, `citationSurface`) |
| DSH static palette → `color.primitive` | 82 static tokens | 60 new primitive stops | — (22 not added: 16 `neutral` collision + 6 non-numeric stops) |
| Status roles → `color.semantic.status*` | 13 state aliases (already inside the 164) | 13 (already counted in semantic) | — |
| Radius + `cornerShape` | 6 radius + `--dsw-corner-shape` | 2 radius + 2 cornerShape | 5 existing radius keys (values already match DSH 4/8/12/16/999; renames documented, not renamed) |
| Elevation / material / gradients | 4 `shadow-lv*` + 5 `elevation-*` + 2 material + 5 gradients | 8 shadow strings + 3 stroke + 7 native + 2 material + 5 gradient | 3 `elevation.shadow.level1/2/3` |
| Typography | 36 (4 families/composed + 13 role shorthands + 17 markdown roles + 2 axes) | 9 sizes + 19 lineHeights + 26 styles + 1 family = 55 | 2 families (`system`, `mono`) + 4 styles (`caption`, `body`, `bodyStrong`, `code`) |
| Motion / widths / opacity / zIndex | 4 motion + `--dsh-hairline-width` + `--dsw-focus-ring-width` | 4 motion + 2 borderWidth + 1 opacity + 1 zIndex | 1 (`opacity.disabled` 0.38→0.4); `zIndex.dropdown` 100 already matches |
| **Component anatomy** | 15 specs from DSH component CSS + `docs/ui-radius.md` | **15 new entries (281 properties)** | 0 (6 existing entries keep valid keys/refs) |
| **Total** | **322 DSH token names + 15 anatomy specs** | **318 new Dokk keys** (584 leaf values including the 281 anatomy properties) | **57 colour keys change value** (of 58 mapped; 1 mapped colour key already matches) + 10 non-colour values (3 shadows, 2 families, 4 styles, 1 opacity) |

Breakdown of the 322 DSH tokens: 257 colour (164 alias/specific/menu + 82 static + 11 shiki), 7 radius/corner, 11 elevation/material, 5 gradient, 36 typography, 4 motion, 2 stroke widths. Not located / not representable items are listed in §4.3 and §4.2.

*Author: W0-C token lane. Values resolved mechanically from DSH v0.4.0-rc.1 CSS on 2026-12-29; no repo file other than this document was modified.*

