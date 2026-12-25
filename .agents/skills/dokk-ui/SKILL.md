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

## Done

Loading, empty, and error states exist. Keyboard and a11y labels exist. Contrast gate stays green.
