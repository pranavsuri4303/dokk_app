# web files UI

Authority: root [`AGENTS.md`](../../AGENTS.md) > [`docs/agents/_invariants.md`](_invariants.md) > this card.

Client-side read-only workspace file browser (U15–U18): a right-side inspector that lists a workspace's files, previews documents, and turns file references in chat messages into links that open the file at a line.

## Components

- `web/src/lib/components/files/WorkspaceFilesPanel.svelte` — inspector shell: workspace picker, hidden/ignore toggles, search, tree + preview split. Desktop is a ~380px column beside ChatView; under 768px it is an overlay sheet with `role="dialog"` `aria-modal` and Escape/backdrop close.
- `FileTree.svelte` — lazy one-level-per-request tree (`role="tree"`/`treeitem`, ↑/↓/Home/End move focus, Enter opens, `aria-current` on the open file).
- `DocumentPreview.svelte` — renderer registry keyed by file extension.
- `CodeViewer.svelte` — read-only code viewer: line numbers, wrap toggle, copy, in-file find, `.diff`/`.patch` add/remove styling. No CodeMirror this cut.
- `FilePathLink.svelte` / `FilePathText.svelte` — conservative file-path token parser (U18) rendering `path`/`path:line` chips in assistant/tool text.

## Renderers

- Markdown via `marked` + `dompurify` (both dynamically imported, sanitized before `{@html}`).
- Code/diff and plain text via paged `GET /file/text` with load-more (scrolled/button, `eof` flag).
- Images PNG/JPEG/GIF/WebP/SVG and PDF via `GET /file/raw` blob URLs. SVG is only ever placed in an `<img>` blob URL, never inlined. Raw bytes are re-typed by extension before `URL.createObjectURL`.
- CSV/TSV → light table. HTML/Office/archives deferred: plain text or an unsupported notice.

## State & API

- `web/src/lib/stores/workspaceFiles.svelte.ts` — workspace selection (default = the active chat's workspace, else first; dropdown if several), per-workspace hidden/ignore prefs in localStorage, one-level tree, preview state, search.
- `web/src/lib/api/workspaceFilesApi.ts` — the S13 endpoints under `/api/v1/workspaces/{id}` (`GET /files`, `/file/stat`, `/file/text`, `/file/raw`, `POST /files/search`) plus `GET /api/v1/workspaces`.

## Keyboard / a11y

Loading, empty, and error states exist (previews show a Retry action). The panel has `aria-label="Workspace files"`; tree rows are `treeitem`s; the mobile sheet traps focus via `aria-modal` and closes on Escape.

## Tests

`web/tests/files.spec.ts` mocks the REST surface with `page.route` (no server): panel open/toggle, tree expand, markdown/code/image/error preview, search, file-link jump, and the mobile sheet. No tokens in fixtures (R9).
