# Dokk file viewers + naming conventions (DSH/T3-inspired)

Status: **S13/S14/U15–U18 landed; U17 polish remains this wave** (reconciled 2026-12-31). Companion to
`port-swarm-2026-12-30.md`, `t3-code-port-map.md`, `docs/tech-debt.md` (TD-8).
References: installed DeepSeek Harness desktop sources (packages read from
`app.asar`: `dsh-api-workspace-files`, `dsh-client-ui-sidebar-files`,
`dsh-client-ui-sidebar-documentpreview`, `dsh-client-ui-code-viewer`,
`dsh-workspace-changes`, `dsh-file-reference`, `dsh-util-workspace-path`) and
T3 Code's Files/Diff right panel. Concepts adapted, no code copied.

## 1. What DSH does (naming + shape)

- **Package pattern**: `dsh-<layer>-<concern>[-<role>]` — `api-workspace-files`,
  `client-ui-sidebar-files`, `client-ui-code-viewer`,
  `client-ui-sidebar-documentpreview`, `workspace-changes`, `file-reference`,
  `util-workspace-path`, `sdk-protocol`. Layer words: `api-*` (host services),
  `client-*` (client core), `client-ui-*` (UI), `util-*` (shared helpers),
  `tool-*` (model tools), `sdk-*` (protocol). 395 packages — too granular for
  Dokk; borrow the **vocabulary and separation**, not the plugin sprawl.
- **Two different "file" concerns are kept apart**: uploads/attachments
  (`client-file-upload`, `dsh-files`) vs browsing a workspace filesystem
  (`api-workspace-files`, `sidebar-files`). Dokk currently has `files` =
  uploads/attachments, so the browser gets a new `workspace-files` name.
- **Boundaries**: `api-workspace-files` is read-only and session/workspace
  authorized; `code-viewer` is a reusable read-only view; `documentpreview`
  picks renderers (Markdown, code, image, PDF, Office, HTML, spreadsheets);
  `workspace-changes` is git status/diff/numstat for the diff panel;
  `file-reference` links paths in chat/deliverables to the viewer;
  `util-workspace-path` owns the file-address grammar.

## 2. Dokk naming decision (TD-8)

| Today | Target | Notes |
|---|---|---|
| `crates/dokk-owui` | `crates/dokk-client` | Rust client SDK (transport, PKCE auth, DAG flatten, SSE, socket.io realtime, resource clients, mocks) used by `dokk-core` + `dokk-cli`; server does not depend on it. Keep wire-compat contract/tests. |
| `OwuiClient` / `OwuiError` | `DokkClient` / `DokkError` | mechanical behavior-preserving rename |
| `dokk-domain` | keep (or later `dokk-protocol`) | neutral name; not OWUI-branded. Optional rename with DSH `sdk-protocol` alignment. |
| `dokk-core` (UniFFI), `dokk-server`, `dokk-cli`, `dokk-local` | keep | already Dokk-native |
| Apple targets `DokkMac` / `DokkiOS`, `app.dokk.mac` / `app.dokk.ios` | targets `dokk-macos` / `dokk-ios` (bundle ids may stay) | separate TD-8 lane; don't churn Xcode now |
| `dokk-owui-check` skill | `dokk-wire-check` | same rules, neutral name |
| README / architecture diagrams | no OWUI mention; show `dokk-client` (client SDK) and `dokk-server` | keep OWUI only in `vendor/open-webui`, contract `x-source`, `docs/legal.md`, historical plans |
| new server domain | `workspace-files` (`src/workspace_files/**`, `workspace-files.json`, `docs/agents/workspace-files.md`) | not `files` (that is uploads) |
| new server domain | `workspace-changes` (later, git/diff) | mirrors `dsh-workspace-changes` |
| new web components | `WorkspaceFilesPanel.svelte`, `FileTree.svelte`, `DocumentPreview.svelte`, `CodeViewer.svelte`, `FilePathLink.svelte` | components/files under `web/src/lib/components/files/**` |
| new FFI records | `DokkWorkspaceFileListing`, `DokkWorkspaceFileEntry`, `DokkWorkspaceFileStat`, `DokkWorkspaceFileText`, `DokkWorkspaceFileBytes` | flat, per `_records.md`; Apple adds `WorkspaceFilesView` + `FilePreviewView` |

**Inherited rule** (scope 2026-12-24): vendor `x-source` citations and
OWUI-shaped wire paths stay — provenance and contract, not branding. Everything
user-facing says Dokk.

## 3. Server: `workspace-files` domain (slice S13)

Read-only browser over a workspace's filesystem, modeled on
`dsh-api-workspace-files` and adapted to Dokk's auth/contract rules.

- **Authorization**: `AuthUser`; workspace owned by the user; roots =
  `workspace_resources` (ordered dirs, `is_main` first). Session/chat scope via
  `chats.workspace_id` (W-A S3) when addressed through a chat. `list`, `search`
  and directory watches are confined to the authorized roots; `..`, absolute
  outside-root, and symlink escapes are rejected.
- **Read-only**: no write/rename/delete in v1. Never mutates files.
- **Endpoints** (contract slice `docs/api/domains/workspace-files.json`, mount
  under `/api/v1/workspaces/{id}`):
  - `GET  /files?path=&hidden=&respectIgnore=` → `{path, entries:[{name,path,kind,hidden,size?}], truncated}` (direct children only, one level)
  - `GET  /file/stat?path=` → `{absolutePath, kind, bytes?, version}` (version = mtime+size signature)
  - `GET  /file/text?path=&offset=&limit=` → stat + `{offset, text, lines, eof}` (1-based line pages; default/max 5000 lines, 2 MiB)
  - `GET  /file/raw?path=&offset=&length=` → raw bytes (0-based byte window default 2 MiB; complete file ≤ 32 MiB; images/PDF use this)
  - `POST /files/search` → `{query, excludedPaths?, includeHidden?, respectGitignore?}` → `{matches:[{path,name,kind}], truncated, incomplete}` (simple bounded walk first; gitignore via `ignore`/rg later, no new dep added blindly)
- **Safety checks**: `lstat` + reject missing / wrong kind; regular file for
  read; reject a final symlink (even pointing inside); UTF-8 + NUL check for
  text; directory listing follows a directory link only if it resolves inside
  the root; caps fail closed (`too-large`) instead of truncating complete reads;
  no logging of contents; no secrets.
- **Error codes**: `not-found`, `outside-workspace`, `too-large`, `not-text`,
  `not-regular-file`, `not-directory`, `bad-request` (mirrors DSH codes; mapped
  to Dokk `ServerError` shapes).
- **Tests**: path-containment (`..`, absolute outside, symlink escape, final
  symlink), caps, line pagination (`eof`, empty page past end), UTF-8/NUL,
  binary raw reads, ownership negatives, hidden/ignore options; temp-dir
  fixtures in flow tests. No new DB tables (filesystem + existing workspaces).

## 4. Web UI (slices U15–U18)

T3-style right-panel "Files" tab inside the chat shell; read-only preview.

| Slice | Scope | Key states / notes |
|---|---|---|
| **U15 Files panel + tree** | Right sidebar/inspector panel: header path, reload, hidden toggle, search bar, lazy directory tree (one level per request), open file; current-row `aria-current`; keyboard ↑/↓/Enter/Escape; responsive (sheet below 768px) | loading/empty/error/truncated; `.` hidden; no content search in tree; tokens only |
| **U16 Document preview** | Renderer registry by extension: Markdown (approved renderer), plain text fallback, code (U17), images (PNG/JPEG/GIF/WebP/SVG via blob URL), PDF (pdf.js pending dep), CSV/TSV table (light); HTML/Office deferred | paged text (load more / scroll end); bytes for binary; error + retry; version/reload |
| **U17 Code viewer** | Reusable read-only viewer: line numbers, wrap toggle, copy, file-local find, diff line styling for `.diff`/`.patch`; lazy-loaded; fallback to plain text | DSH uses CodeMirror 6; dependency decision pending (CodeMirror or highlight-only first cut) |
| **U18 File links** | Clickable file paths in chat/tool cards/deliverables (`path` or `path:line`) open the preview at that line; "Open in Files" action | no client-side orchestration; paths from server events only |

Search/hidden/gitignore preferences are per workspace root (browser storage),
matching DSH's per-root behavior; exclude `.git`, `node_modules`, `dist`,
`build`, etc. by default. Files panel reuses the existing tokens + T3/DSH dark
chrome; screenshot + cheap critic pass per slice.

## 5. Apple (slice A-FILES, after web)

- Flat FFI records + `DokkClient` methods for list/stat/text/raw/search; the
  existing `files` upload domain stays separate.
- SwiftUI: `WorkspaceFilesView` (macOS right inspector / iOS sheet; lazy tree,
  path header, reload, hidden toggle, search) + `FilePreviewView`
  (Markdown via AttributedString, source via monospaced `ScrollView`, images,
  PDF via PDFKit; `QuickLook` optional; line reveal for `path:line`).
- Read-only v1; server enforces confinement/caps. Works with the existing
  browser PKCE login (tailnet server URL default). Snapshot/gallery coverage
  for the new views; `make ffi`, `swift build/test`.

## 6. Diffs (S14/U10, later)

`workspace-changes` mirrors `dsh-workspace-changes`: git status, diff, numstat
for the workspace/thread; feeds the Diff tab (unified/split, add/del tokens) and
PR surfaces. Git stays in `dokk-local`/`forge` for Mac workspaces (or a server
git domain when workspaces live on rocket-server) — decide at that slice.

## 7. Slices & waves to add

| New slice | Tier | Wave | Depends |
|---|---|---|---|
| S13 `workspace-files` server API | strong | W-B/W-C (after S3) | workspace↔session (S3) |
| U15 Files panel + tree | fast | W-C batch 1 | S13 |
| U16 Document preview (markdown/text/image/pdf) | fast | W-C batch 2 (or 1 with markdown/text) | S13, markdown dep |
| U17 Code viewer | fast | W-C batch 2 | deps decision |
| U18 File links in chat | fast | W-C batch 2 | S13 |
| A-FILES Apple viewer + FFI | fast/strong | W-D | S13, FFI |
| S14/U10 workspace-changes + Diff tab | strong/fast | W-D | forge/git lane |

Contract/card/gates follow the existing rules: workspace-files contract slice
first, card + coverage, `cargo test -p dokk-server` + `make test-db` +
`make server-smoke`; web `make web-check` + screenshots + axe.

## 8. Decisions

| # | Decision | Recommendation |
|---|---|---|
| F1 | Code viewer dep: CodeMirror 6 (DSH) vs highlight-only | CodeMirror 6 behind a lazy chunk if approved; fallback plain text |
| F2 | PDF/CSV preview deps | PDF.js (lazy) for PDF; lightweight CSV table first; Office/HTML deferred |
| F3 | Files panel placement | Right-side T3/DSH inspector tab (Files / Preview), sheet on mobile |
| F4 | Roots | All workspace resources (main first), confined; session/chat resolves its workspace root |
| F5 | Search first cut | Bounded name/path walk (ignore `.git`/hidden); gitignore via ignore/rg later |
| F6 | Watch/auto-refresh | Manual refresh v1; changes/watch later with realtime |
| F7 | Naming | `dokk-client` + `workspace-files`/`workspace-changes`/`WorkspaceFilesPanel`/`CodeViewer`/`DokkWorkspaceFile*` as above |
