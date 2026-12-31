---
name: dokk-code-architecture
description: Shape Dokk changes into modular, protocol-oriented, testable code behind existing seams. Use for feature design, cross-module work, or refactors.
---

# Dokk code architecture

Read `AGENTS.md`, `docs/agents/_invariants.md`, the nearest ownership card, and
`docs/architecture.md` when work crosses crates or apps. These sources define
the architecture; this skill applies them to a concrete change.

## Design

- Give each module and type one clear responsibility. Keep composition and
  wiring at the existing composition roots; keep domain logic independent of
  database, HTTP, UI, and framework details where the current architecture
  already provides that boundary.
- Depend on existing Rust traits, Swift protocols, or UI-facing typed
  interfaces at real boundaries: I/O, platform services, replaceable adapters,
  and meaningful test seams. Prefer the existing seam over adding another.
- Keep ports narrow and behavior-focused. Use concrete types inside a module
  when polymorphism adds no useful boundary. Don’t add a trait, protocol,
  generic layer, dependency-injection framework, or wrapper only to satisfy a
  SOLID label.
- Apply SOLID as practical checks: one responsibility per module/type; extend
  through the existing seam; keep implementations substitutable under the
  port’s contract; keep interfaces narrow; and make inner code depend on
  abstractions already owned by the architecture. Don’t create abstractions
  just to satisfy the acronym.
- Keep dependencies pointing inward. Application/domain code owns decisions;
  infrastructure implements storage and transport; the composition root wires
  implementations. Preserve the repo’s established layering and public API.
- Treat a new seam, shared-file ownership change, architecture change, or
  uncontracted API field as an integrator decision. Stop and report options
  instead of building around it.

## Testability

- Make meaningful decisions testable without a live network, database, or UI
  process by using existing ports and fakes. Test observable behavior at the
  boundary, including relevant failure and empty states, rather than private
  implementation details.
- Keep pure transformations pure where practical. Keep state transitions
  explicit and avoid hidden global state or stale async results.
- Use the project’s existing test tools and gate commands. Don’t add a test
  framework or dependency without approval. Every new endpoint or persistence
  flow follows the contract and test requirements in `_invariants.md` and the
  nearest domain card.
- For UI work, meet P4: loading, empty, error, cancellation where relevant,
  keyboard behavior, accessibility labels, token-only styling, and responsive
  states.

## Comment cleanup

Use the [dokk-comment-killer](../dokk-comment-killer/SKILL.md) skill for a
deliberate comment pass. Keep comments that explain a real constraint or
contract; remove narration and restated signatures.

