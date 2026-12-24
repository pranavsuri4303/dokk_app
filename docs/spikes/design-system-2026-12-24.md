# Spike: cross-platform design system (TD-9)

Date: 2026-12-24. Method: four parallel agents — repo design-system
inventory, web research (5 sub-searches + 14 primary-source verification
fetches; confidence flags below), OWUI theme extraction (vendor,
read-only), vendor DB inventory (fed the server plan instead).
Operator direction (binding): **denser than OWUI**, no dead whitespace,
purposeful empty states, feature-rich surfaces, one design system across
web/macOS/iOS (later Android/Linux/Windows), **native fast feel** —
shared values, not shared widgets. Verdicts are proposals; implementation
starts only after operator approval. Precedent:
`docs/spikes/determinism-and-workflow-speed.md`,
`docs/spikes/swift-ui-stack.md` (component-library verdicts stand).

Confidence: **[V]** verified against primary source · **[R]** reported,
not primary-verified · practitioner consensus where noted.

## Verdicts

### V1 — Token architecture: three layers + paired roles
Material 3's reference → system → component layering [R, CSS forms V],
with **paired surface/`on-*` roles** (M3 naming; shadcn's `-foreground`
pairing is the same idea, MIT). Pairing makes contrast a *structural*
property — the contrast gate (V6) enumerates pairs automatically.
Layers in `tokens.json`: `primitive` (raw scales) → `semantic`
(role pairs, light/dark) → `component` (button/input/row/card/bubble
metrics referencing semantic). Components never consume primitives.

### V2 — Generator: keep stdlib-only Python; DTCG shape later
Style Dictionary **rejected**: Node toolchain in a Rust+Python gate repo,
and **no XAML format anyway** (issue #977) — the deciding target is the
one it doesn't solve [V]. At Dokk's scale one generator owner is viable;
Swift/CSS/Compose/XAML are all string templating over a resolved dict.
W3C DTCG reached first stable **2025.10** (Final Community Group Report —
never a W3C Standard; don't wait for ratification) [V]. Dokk has no
Figma interchange need, so: **add `design/tokens.schema.json` validation
now** (immediate gate value), migrate to DTCG `$value`/`$type`/alias shape
as a separate step **before** Compose/XAML emitters. Gotcha: DTCG
`dimension` requires value+unit even for 0 [V].

### V3 — Palette: keep primitives, add step-role discipline
Keep the existing slate/indigo/teal + status families (already tokenized,
>95% adoption). Adopt Radix's 12-step role mapping (1–2 backgrounds,
3–5 interactive, 6–8 borders, 9–10 solid, 11–12 accessible text) [R] as
the discipline for accent scales. OWUI's two-seed `color-mix` palette
architecture (bg+fg → base-0…1000, inverted dark curve) is
reference-worthy for **user theming later** — not v1 machinery. Dark
mode stays token-override (class-based web / dynamicColor Swift), never
component-override [V shadcn]. Radius: single base + multipliers
(shadcn ×0.6/×0.8/×1.0/×1.4…) [V] — current 5-stop scale maps cleanly.

### V4 — Typography: share scale + weight, resolve family per platform
SF Pro on Apple (native feel is a stated goal; bundling Inter there
fights it), **Inter (OFL 1.1) on web/Linux/Windows**, system-stack
fallback; **JetBrains Mono (OFL) bundled for code everywhere — SF Mono
cannot be redistributed** [R, license decisive]. Apple text styles differ
per platform (macOS body 13pt vs iOS 17pt) [R] — semantic roles resolve
to platform text styles on Apple, px scale on web; same hierarchy,
native metrics. Add **line-height tokens** (missing today). Discrete
6-step scale (current 11/14/17/22/28 is a sane base; web resolves px
equivalents). No ad-hoc sizes — OWUI's scattered 12/13/14/14.5/15/16/18px
is the anti-pattern (extraction confirmed no structured scale).

### V5 — Density: compact default, spacing-only, hit-target floor
Operator wants denser-than-OWUI as the **baseline** — invert the usual
default (Cloudscape/MUI ship comfortable-default [V]), but keep their
carve-outs: never compact alerts/validation/constrained targets; provide
a comfortable escape hatch in settings. Mechanism (both sources agree):
**scale spacing, never type size**. Density multiplier layer:
`compact ×0.75` default, `comfortable ×1.0`; row heights dense 28–32px
(practitioner consensus, not research-backed). **Linear precedent**:
density also comes from de-emphasis — mute secondary chrome, keep type
legible. OWUI's measured waste to beat: 72px message-list top/bottom
padding, 96px home padding, 928px home cap.
**Trap 1 [V]: MDC density mixins silently disable 48dp touch targets.**
Dokk rule: hit targets never below platform minimums (Apple 44pt,
web/Material 48px) in ANY density; explicit minimum-interactive-size on
compact rows.
**Trap 2 [R]: SwiftUI `spacing: nil` is dynamic, not 8pt** — implicit
spacing is un-tokenized spacing. Always pass explicit token spacing
(add `spacing.none = 0` for intentional zero).

### V6 — Guardrails: deterministic gates first (P7)
1. **`check-contrast.py`** — highest-value first gate. WCAG relative
   luminance + ratio, ~20 lines stdlib [V formula]. **Pin threshold
   0.04045** (not legacy 0.03928) + rounding rule (`round(ratio, 2)`) —
   Trap 3: unpinned, results vary across implementations. Thresholds:
   AA 4.5:1 normal / 3:1 large (≥18pt or ≥14pt bold) / **3:1 non-text
   (SC 1.4.11 — borders/icons count)**. Enumerate surface/on-* pairs
   automatically. Golden fixtures: black/white 21:1; #767676/white 4.54
   pass; #777777/white 4.48 fail. (`wcag-contrast-ratio` lib archived
   Oct 2025 [R] — hand-roll.)
2. **`check-ui-tokens.py`** — graduate the inline CI grep (catches 1 of
   ~13 real hardcodes today) to a proper script + baseline ratchet
   (ui-atomicity pattern): cornerRadius, directional padding, frame
   dimensions, stack spacing, Color.clear, lineWidth, hex literals.
   Fix the ~13 known violations (SignInView icon 48, ChatListView
   Color.clear ×3, divider frame(height:1) ×2, spacing:0 ×3,
   lineWidth:1 ×6, window-frame magic numbers) via new tokens
   (borderWidth, iconSize, layout widths, spacing.none).
3. **Schema + drift** — `tokens.schema.json` validation joins
   `tokens-check` (drift gate exists).
4. **Web (with the web lane)** — axe-core via Playwright (~30–50% of
   issues deterministically [R]) + **computed-style token audit**
   (`page.evaluate` → compare against tokens.json): the gap no
   off-the-shelf tool fills, and it reports *which token drifted*.
5. **Swift a11y (later)** — `performAccessibilityAudit()` in XCUITest
   (UI-test target only, simulator CI) [V API, R availability floor].
6. **Visual regression (later)** — swift-snapshot-testing (MIT) +
   Playwright `toHaveScreenshot` (Apache-2.0); per-platform own
   baselines, **never cross-renderer pixel diff**. CI: pin simulator +
   runtime, `record: .never` in CI, web baselines generated inside the
   pinned Playwright Docker image, stabilize clock/fonts/animations.
   Lost Pixel is archived (Apr 2026) [V] — avoid; Percy OSS lifetime
   free tier is an option if a review UI is ever wanted [V].
7. **P4 extension** — density + empty-state checklist (V7) joins the
   UI-lane review bar.

### V7 — Empty states: purposeful, five types, whole-component
Consensus structure: subtle visual → headline (what this space is) →
explanation (<15 words) → **one verb-led CTA**. Five types with distinct
tone: first-use (teach + create), cleared (celebrate + next), no-results
(reset filters), error (reassure + retry), permission/offline (explain +
way forward). Replace the entire component — no orphaned column headers.
OWUI's chat placeholders are interactive (greeting + composer + widgets)
— reference, not ceiling; Dokk applies this to **every** surface.
References: Carbon, PatternFly, NN/g.

### V8 — Missing categories to add
motion (durations/easing), elevation (prefer M3 surface-container color
hierarchy over shadows for dense UI [R]; minimal shadow tokens),
opacity (disabled/overlay/pressed), borderWidth (thin/normal/thick),
iconSize scale, lineHeight, layout (breakpoints, window min/ideal,
sidebar width range, content max-width), z-index ordering, density
multipliers (V5), component layer (V1).

### V9 — Native feel: cohesion over consistency
Share the top (principles, brand, semantic names) and bottom (token
values, component anatomy/states); let the middle diverge deliberately
(navigation, input, motion physics) — document divergence so it isn't
accidental drift (Banks; Salesforce/Shopify precedent [R]). Native
idioms preserved: NavigationSplitView/TabView per size class, system
toolbar placement, per-platform hit targets. Component anatomy specs
(same states/structure, native rendering) are the cross-platform
contract; pixels are not.

## What we take from whom (all MIT/Apache/OFL — safe for MIT Dokk)

| Source | License | Take |
|---|---|---|
| shadcn/ui | MIT | surface+foreground pairing, single radius base, class dark mode |
| Radix Themes | MIT | 12-step scale, role-per-step discipline |
| Material 3 | Apache-2.0 | three layers, `on-*`, surface-container hierarchy, density rules + carve-outs |
| OWUI (vendor) | OWUI License | two-seed palette idea, text-scale, FOUC-free theme script, Inter choice — values/patterns; any code copy with notices (`docs/legal.md`) |
| Apple HIG | guidelines | text styles, native idioms, 44pt floor |
| Cloudscape / Carbon / Blueprint / Primer | Apache/MIT | density model, row heights, empty-state patterns, system stack |
| Linear | precedent | density via de-emphasis |
| Inter / JetBrains Mono | OFL 1.1 | web UI font / universal code font (notices when bundled) |

Rejected: Style Dictionary (Node, no XAML), Lost Pixel (archived),
cross-renderer pixel diffing, Inter-on-Apple, MUI-style per-component
density props (global scale + carve-outs instead).

## Rollout (proposed — each phase gated, frozen diffs need OK)

- **D1 (gates first):** `tokens.schema.json` + `check-contrast.py` +
  `check-ui-tokens.py` (ratchet) + borderWidth/spacing.none/iconSize
  tokens; fix the ~13 known violations. Frozen batch: scripts/**,
  Makefile, ci.yml, tokens.json.
- **D2 (schema v2):** three layers + on-* pairing + new categories;
  generator extensions (Swift + CSS); per-platform type resolution.
- **D3 (components):** component tokens + anatomy specs (button, input,
  row, card, bubble, empty-state); P4 checklist extension; apple lanes
  consume.
- **D4 (web):** tokens.css consumption + axe + computed-style audit +
  Playwright snapshots — rides scope step 5.
- **D5 (later platforms):** DTCG shape migration + Compose/XAML emitters
  — rides Android/Windows lanes.

## Open questions for the operator

1. Accent: keep indigo-primary/teal-secondary (already tokenized) for
   v1, or commission a brand refresh now? Proposal: keep for v1.
2. Approve D1 to start immediately after this spike (gate-first), in
   parallel with server S1?

## Verification caveats

M3 site is JS-rendered (density facts via search snippets, not page
text); `performAccessibilityAudit` availability floor reported, not
primary-verified (API shape verified via writeup); row-height/type
numbers in V5 are practitioner consensus, not studies; Radix step roles
[R]. Re-verify at implementation time where flagged.
