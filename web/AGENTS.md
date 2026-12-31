# web — SvelteKit app

Authority: root [`AGENTS.md`](../AGENTS.md) > [`docs/agents/_invariants.md`](../docs/agents/_invariants.md) > this file.

Browser client for the owned server. REST + `/ws/socket.io`. No client-side agent loop.

## Read first

- `src/lib/api/http.ts` — fetch wrapper
- `src/lib/api/socketio.ts` — realtime
- `src/lib/stores/{auth,chat,realtime}.svelte.ts`
- `src/lib/components/` — atoms / molecules / organisms. Design-system pieces take props and callbacks; they do not import `$stores/*`.
- `src/lib/components/organisms/` — `Sidebar` (`SidebarHeader` / `SidebarSearch` / `SidebarChatList` / `SidebarFooter`), `ChatView` (`ChatHeader` / `ChatTranscript` / `ChatComposerDock`), `SignInView` (`SignInBrand` / `SignInModeSwitch` / `SignInFields`). `AppShell` owns sidebar store wiring.
- `src/lib/components/files/` — Files inspector (`WorkspaceFilesPanel` chrome: header/tabs/toolbar/search results/preview; `FileTree` + `DocumentPreview` + `CodeViewer` (`CodeViewerToolbar` / `CodeViewerBody`) + file-link chips; see [`docs/agents/web-files-ui.md`](../docs/agents/web-files-ui.md))
- `src/lib/components/changes/` — Diff tab (`WorkspaceChangesPanel`) inside the Files inspector: changed-file list + unified diff via `CodeViewer`
- `src/lib/stores/workspaceFiles.svelte.ts` — Files panel state
- `src/lib/stores/workspaceChanges.svelte.ts` — Changes/Diff panel state
- `src/lib/api/workspaceFilesApi.ts` — S13 workspace-files REST client
- `src/lib/api/workspaceChangesApi.ts` — S14 workspace-changes REST client
- `src/lib/api/connectionsApi.ts` — per-user provider-connections REST client (keys write-only)
- `src/lib/stores/connections.svelte.ts` — Providers settings state (list, create/edit/delete, model discovery, add-to-models)
- `src/lib/components/settings/` — settings shell (`SettingsShell` + `SettingsNav` / `SettingsHeader` + Appearance + embedded `ProvidersPanel` + `ProviderConnectionRow` + `ConnectionForm` + `ModelPickerList`); opened from the sidebar/gear (`#settings`) and the empty-models hint (`#settings/providers`). Route `+page.svelte` wires stores into these presentational pieces.
- `src/lib/providers/catalog.ts` — `PROVIDER_PRESETS` (import only; do not delete)
- `src/routes/gallery/+page.svelte` — component and variant viewing page
- `src/lib/stores/theme.svelte.ts` — named dark themes via `data-theme`
- `src/lib/stores/preferences.svelte.ts` — settings hash, density, browser-local appearance prefs
- `design/generated/tokens.css`
- `src/lib/icons/catalog.ts` — generated Lucide catalog; do not hand-edit
- `src/lib/api/generated/contract.ts` — generated contract types from `docs/api/domains/`; do not hand-edit (see [`docs/api/codegen.md`](../docs/api/codegen.md))

## Own

`web/src/**`, `web/tests/**`.

## Never touch

`vendor/`, generated `tokens.css` or `src/lib/api/generated/contract.ts` by hand, server crates.

## Seams

- Same-origin proxy to the owned server. Do not log secrets.
- `session_id` on completions is the socket sid when a socket exists.
- Completion SSE frames carry `chat_id` (and `title` when set) so a brand-new chat is adopted deterministically from the terminal frame — never rely on a socket `done` event alone; socket deltas remain the content source when connected.
- Tokens from `tokens.css` only. Missing token → design-system.
- Icons from `Icon.svelte` and the generated Lucide catalog only.
- Dark is the default (`html.dark`). Theme ids: `zinc` (default), `graphite`, `slate`, `ember`, `tide`, `forge`, `plum`, `harbor`, `ink`, `oled`.
- Interactive overlays use Bits UI, styled with the same scoped `dokk-*` CSS as the other components.
- Follow `.agents/skills/dokk-ui/SKILL.md`.
- Chat history is a DAG; flatten before rendering a thread.
- Provider keys are write-only: sent once on create/rotate, `""` clears; only `has_key`/`key_hint` are ever returned and the key is never retained in the store.
- Added discovered models use `${prefix}:${discoveredId}` (OpenAI-compatible) or the discovered `ollama:<name>` id (Ollama) as both `id` and `base_model_id`, with `meta.connection_id` set to the connection id.
- Files panel Markdown preview uses the approved `marked` + `dompurify` deps only (dynamically imported, output sanitized). No CodeMirror/pdf.js/xterm this cut.

## Gates

```sh
make web-check
```

From `web/`: `npm run build`, `npm run check`, `npm run lint`, `npm run types:contract:check`, `npm test`.

## Stop

- New dependency → ask first.
- Contract field not in `docs/api/domains/` → do not invent it.
- P4: loading/empty/error, cancellation, keyboard, a11y.

## Security

Zero tokens in source, logs, or Playwright fixtures (R9).
