---
name: dokk-ui
description: Dokk visual language for web and Apple UI. Use when changing layout, chrome, chat surfaces, dark theme, or when the UI should feel like a dense IDE (Grok Build / Cursor), not a marketing page.
paths:
  - "web/**"
  - "apple/**"
  - "design/**"
---

# Dokk UI

Dark is the default. Tokens own color, type, spacing, radius. Shared values, native widgets.

## Direction

- Dense IDE chrome: quiet sidebar, one main surface, composer pinned to the bottom.
- Low-contrast separators, not heavy cards everywhere.
- Muted secondary text. Accent only for focus, selection, and primary actions.
- No decorative gradients, oversized empty padding, or light-theme leftovers.
- Hit targets stay at platform minima.
- Default control size is compact `sm`. Use `xs`/`sm`/`md`/`lg` from tokens.

## Tokens

- Source: `design/tokens.json`. Generate with `make tokens`.
- Web: `design/generated/tokens.css` and `html.dark`.
- Apple: `DokkTheme` and `.preferredColorScheme(.dark)`.
- Missing token → design-system owner. Never hardcode hex, padding, or font size.
- Icons: Lucide via `Icon.svelte` / `DokkIcon`. Add glyphs in `design/icons/catalog.json`, then `make icons`.

## Platform

- Web: Svelte 5 runes, tokens-only CSS, `make web-check`.
- Apple: native `NavigationSplitView` / `List(.sidebar)`. Do not paint over sidebar material.

## Sidebar & control-plane chrome

- Quiet sidebar: brand row (icon mark + wordmark + ghost collapse), a subdued
  "New chat" row (never a bright primary button), a filled low-contrast search
  (no bright outline), an 11px uppercase "Chats" label, 32px rows with 2px gaps.
- Rows: inactive ink = `onSurfaceSecondary`; hover/active =
  `color-mix(in srgb, var(--dokk-semantic-onSurface) 6%/12%, transparent)`;
  no per-row icons in expanded mode; active row = onSurface + semibold.
- Collapsed rail = 48px with 32px centered icon rows; labels stay in the a11y
  tree (visually hidden) and every row carries `aria-label`; keep brand,
  expand, and New chat on the rail.
- Separators: `surfaceContainerHigh` hairlines only — never `outlineVariant`
  for interior dividers. No bordered cards in the sidebar.
- Mobile: opening the drawer always expands it; the overlay is hidden by
  default and shown only while the drawer is open.

## Screenshot + cheap-subagent UI review loop

1. Run the app (`make db-reset && make demo`), then capture from `web/`:
   `SHOT_OUT=../docs/screenshots SHOT_PREFIX=sidebar-after- node scripts/ui-screenshots.mjs`
   (needs `npm ci` + `npx playwright install chromium`; set
   `PLAYWRIGHT_BROWSERS_PATH` if browsers live outside the sandbox dir).
2. Spawn a cheap subagent (e.g. `deepseek-flash`) with `read_image` on the PNGs
   plus the owning `.svelte` files and `design/generated/tokens.css`; ask for
   ranked issues and token-only fixes. Critique first, then implement.
3. Re-shoot and keep before/after PNGs under `docs/screenshots/`. Record
   borrowed patterns + attribution in `docs/plans/t3-code-port-map.md`.

## Done

Loading, empty, and error states exist. Keyboard and a11y labels exist. Contrast gate stays green.
