# Infra inventory — live observation 2026-12-23

Migration source of truth for the owned-stack rewrite. Collected 2026-12-23
~21:26–21:30 CET from the Mac and from SSH sessions. Secrets, tokens, password
hashes, and API key values are omitted. Re-observe before staging or cutover;
WAL size and session rows move while the live service runs.

Observer: Grok Build session on Mac `pranav` (macOS 26.5.2, Tailscale
`100.126.109.23`). Production was **not** stopped, copied, or modified.

## Live owned-server cutover (2026-12-30)

The owned Dokk server replaced Open WebUI on the tailnet URL. Observed from the
Mac and over SSH after deploy (secrets omitted):

| Piece | Live state |
|---|---|
| `dokk-server.service` | active + enabled; `/opt/dokk/current` → `/opt/dokk/releases/72e3a98` (built on-host from `main`); `127.0.0.1:18080` |
| Tailnet exposure | `tailscale serve --https=8443` → `http://127.0.0.1:18080`; `https://rocket-server.falcon-lydian.ts.net:8443/health` → `{"status":"ok"}` |
| Open WebUI | `open-webui.service` disabled + stopped (code/data kept at `/home/pranav/open-webui` for rollback) |
| Secrets | 1Password `Dokk/rocket-server-dokk-server` (`DOKK_DATABASE_URL`, `DOKK_JWT_SECRET`, `DOKK_BIND`) is the source of truth; `/etc/dokk` is `0711 root:root`, `/etc/dokk/dokk.env` `0600 root:root` seeded from that item; `/etc/dokk/ci.env` is absent (CI loads its DB/JWT from 1Password `rocket-server-ci-runner`) |
| Postgres | 18.7 on `127.0.0.1:5432`; roles/dbs `dokk`, `dokk_ci`, `dokk_smoke`, `dokk_drill` (+ `vector`); `crates/dokk-server/deployed-migration` = `0009` |
| Deploy service account | Linux user `dokk-deploy` + runner `dokk-deploy` (online, label `dokk-deploy`); sudoers: `dokk-deploy ALL=(root) NOPASSWD: /usr/local/sbin/dokk-deploy` only; `/usr/local/sbin/dokk-deploy` + `/usr/local/sbin/dokk-backup`; `dokk-backup.timer` enabled; pre-deploy dump `/var/backups/dokk/pre-deploy-20261230T225830Z.dump` |
| CI runner | `github-actions-runner-dokk.service` running as `gha-dokk` (labels `self-hosted, linux, dokk`); CI jobs load secrets from 1Password via `OP_SERVICE_ACCOUNT_TOKEN` |
| Web UI | not yet published on `:8443` (server is API-only; `GET /` → 404) — Caddy + `/srv/dokk/web/current` static deploy is the remaining R4-tailnet piece |
| GitHub environment | `production` exists but required-reviewer protection was rejected by GitHub ("billing plan does not support") — deploy runs on stable tags without a GitHub approval gate until the plan changes |
| First admin | fresh `dokk` DB has no users; signup is open until the first account (operator signs up in the app, then signup closes) |

## Access verification

| Path | Result |
|---|---|
| Tailscale ping `rocket-server` (`100.76.171.30`) | pong, direct `192.168.1.10:41641`, ~1 ms |
| SSH `rocket-server` as `pranav` (BatchMode) | OK — hostname `rocket-server`, user `pranav` |
| SSH `pranav@rocket-server.falcon-lydian.ts.net` | OK |
| Tailscale ping `rocket-pi` (`100.70.185.97`) | pong, direct LAN, ~4 ms |
| SSH `rocket-pi` as default user | OK — hostname `rocket-pi` |
| `sudo -n` on rocket-server | **fails** — interactive password required |
| HTTPS `https://rocket-server.falcon-lydian.ts.net:8443/health` | 200 `{"status":true}` in ~35 ms |
| HTTPS `/api/config` | 200, `name=Open WebUI`, `version=0.14.3` |
| HTTPS `/openapi.json` | **200** (schema served; see ENV finding) |
| Mac Tailscale serve | no serve config |

SSH as `pranav` is enough for inventory, file copies of user-owned data, and
staging under `/home/pranav`. systemd unit installs, `ufw`, root crontab, and
`ss -p` process names need an interactive sudo TTY from the user.

## Baseline vs live (handoff checklist)

| Claim | Live |
|---|---|
| Bare-metal systemd `open-webui.service` | **Confirmed.** enabled, active since 2026-12-23 02:29:15 UTC |
| `/home/pranav/open-webui` + `.venv` | **Confirmed.** Python 3.11.18 venv; package `open_webui` 0.14.3 |
| SQLite WAL `…/data/webui.db` | **Confirmed.** journal_mode=wal |
| `127.0.0.1:8080` → `https://rocket-server.falcon-lydian.ts.net:8443` via tailscale serve | **Confirmed.** tailnet only |
| Admin `pranasuri@icloud.com` | **Confirmed.** sole `user` row, role `admin`, name `Pranav Suri` |
| bcrypt hashes; argon2 config-supported | **Confirmed.** 1/1 auth hash is bcrypt (`$2…`). Installed `PASSWORD_HASH_ALGORITHM` default `bcrypt`; verify path accepts `$argon2` (`utils/auth.py:200-221`) |
| `ENV=prod` disables `/openapi.json` | **Diverges.** process `ENV` unset → vendor default `dev` (`env.py:133`); `/openapi.json` returns 200 on the tailnet URL |

## rocket-server host

- Ubuntu 26.04.1 LTS, kernel `7.0.0-44-generic`, x86_64
- 4 CPU, 18 GiB RAM, rootfs 98 G (18 G used, 19%)
- Uptime at observation: 17 days
- LAN `192.168.1.10`; Tailscale IPv4 `100.76.171.30`; Tailscale 1.106.6
- User `pranav` uid 1003, groups include `sudo`, `adm`, `lxd`
- Home `/home/pranav` mode `750`
- Docker: not installed / not on PATH
- `sqlite3` CLI: not installed (Python sqlite 3.46.1 used, read-only URI)
- `crontab` binary: not installed
- Passwordless sudo: no

### Tailscale serve / funnel / certs

Funnel is **not** public. `tailscale funnel status` reports the same tailnet-only
serve config:

```
https://rocket-server.falcon-lydian.ts.net (tailnet only)
|-- /drive  proxy http://127.0.0.1:8767
|-- /study  proxy http://127.0.0.1:8766/study

https://rocket-server.falcon-lydian.ts.net:8443 (tailnet only)
|-- /       proxy http://127.0.0.1:8080
```

TLS on both `:443` and `:8443`: Let's Encrypt (`CN=YE1`), SAN
`rocket-server.falcon-lydian.ts.net`, notBefore 2026-12-15, notAfter
2027-03-15. Renewal is Tailscale-managed.

Mac probes: `:8443/health` 200; `:443/` 404; `:443/drive` **502** (backend
`:8767` not listening); `:443/study` 301.

### Listening TCP (rocket-server)

| Bind | Port | Owner / role |
|---|---|---|
| `127.0.0.1` | 8080 | `open-webui` pid 66599 — production UI/API |
| Tailscale IPs | 8443 | tailscale serve → 8080 |
| Tailscale IPs | 443 | tailscale serve → `/drive`, `/study` |
| `127.0.0.1` | 8766 | `miniapps.service` (study frontend) |
| `127.0.0.1` | 8767 | **not listening** (`/drive` 502) |
| `0.0.0.0` / `::` | 22 | sshd |
| `0.0.0.0` / `::` | 445 | smbd (active) |
| `0.0.0.0` / `::` | 139 | listed; nmbd inactive |
| `0.0.0.0` / `::` | 7000 | HTTP/0.9 response; AirPlay-family likely (`nqptp` + `shairport-sync` active). Process name hidden without sudo |
| `*` | 24879 | HTTP 404 empty body; process name hidden without sudo |
| — | 11434 | **nothing listening** (Ollama configured but absent) |

UDP of note: Tailscale `41641`, mDNS `5353`, chrony, PTP `319/320`.

### systemd — Open WebUI

Unit file `/etc/systemd/system/open-webui.service` (root:root 0644):

- After=`network-online.target tailscaled.service`; Wants=`network-online.target`
- User/Group `pranav`; WorkingDirectory `/home/pranav/open-webui`
- EnvironmentFile `/home/pranav/open-webui/open-webui.env` (mode 0600, 1834 bytes)
- ExecStart=`…/.venv/bin/open-webui serve --host 127.0.0.1 --port 8080`
- Restart=`on-failure`; RestartSec=5; TimeoutStopSec=30
- WantedBy=`multi-user.target`
- Runtime: active, NRestarts=0, Memory ~1.2 G (peak 1.4 G), 81 tasks
- journalctl `-p err`: no entries
- Install helper on disk: `/home/pranav/open-webui/install-system-service.sh`

Related enabled units (not OWUI): `tailscaled`, `miniapps`, `smbd`,
`shairport-sync`, `nqptp`, `librespot`, `linein-passthrough`, plus Ubuntu
baseline. No `ollama.service`, `mcpo.service`, `open-terminal.service`,
`oikb.service`.

`miniapps.service`: DynamicUser, loopback `:8766`, `MINIAPPS_BASE=/srv/miniapps`,
Restart=on-failure. Study app is hosted here; `/home/pranav/staging/study-*`
holds older study builds. Drive backend `:8767` is configured in Tailscale but
down.

### Open WebUI tree and config (values redacted)

```
/home/pranav/open-webui/          2.8 G total
  .venv/                          2.7 G  (uv-created; `python -m pip` missing)
  data/                           147 M
  install-system-service.sh
  open-webui.env                  0600
/home/pranav/.open-webui/         empty dir
```

Env keys present (non-secret values shown):

- Bind: `HOST=127.0.0.1` `PORT=8080` `DATA_DIR=/home/pranav/open-webui/data`
- `WEBUI_URL=https://rocket-server.falcon-lydian.ts.net:8443`
- `WEBUI_SECRET_KEY` set (len 64) — not recorded
- `ENABLE_SIGNUP=true` in env; persistent config `ui.enable_signup=false`
- Feature flags all true: websocket, Ollama API, OpenAI API, artifacts, canvas,
  notes, channels, folders, calendar, notifications, automations, tasks,
  subagents, API keys, memories, hybrid search, web search, code execution /
  interpreter, tools / tool servers, title/tags/follow-up generation
- `VECTOR_DB=chroma`
- `EMBEDDING_MODEL=sentence-transformers/all-MiniLM-L6-v2` (env)
- Persistent `rag.embedding_model=BAAI/bge-small-en-v1.5` (DB wins at runtime
  when persistent config is enabled)
- `WEB_SEARCH_ENGINE=duckduckgo`; code engines `pyodide`
- `ENV` unset; `PASSWORD_HASH_ALGORITHM` unset → bcrypt
- `ACCESS_TOKEN_MAX_AGE` unset → vendor default `15m` (`config.py:2726`)

### Database

| File | Size | mtime (UTC) |
|---|---|---|
| `webui.db` | 1 626 112 | 2026-12-23 04:40 |
| `webui.db-wal` | 4 152 992 | observation time (live) |
| `webui.db-shm` | 32 768 | observation time |

WAL is larger than the main DB. Any copy for staging **must** take
`webui.db` + `-wal` + `-shm` together, or checkpoint a **copy**, never the
live files. `wal_autocheckpoint=1000`. 65 tables, 179 indexes, alembic
`version_num=a8c3e5f2d917`.

Row counts (live, read-only):

| Table | Rows | Table | Rows |
|---|---|---|---|
| user / auth | 1 / 1 | chat | 13 |
| auth_session | 6 | chat_message | 19 |
| chat_view_state | 11 | model / model_history | 25 / 29 |
| config | 434 | tag / resource_tag | 6 / 8 |
| file | 1 | knowledge* | 0 |
| folder, pin, prompt, memory, note, tool, function, channel, api_key | 0 | alembic_version | 1 |

Active models (9): `deepseek-v4.1-flash`, `deepseek-flash`, `deepseek-v4-pro`,
`qwen3.8-max`, `qwen3.8-flash`, `qwen4-max`, `qwen3.7-plus`, `glm-5.4`,
`smart-auto`. Chat titles are personal scratch threads (OrcaSlicer, printer,
schema drafts, several “New Chat”). Knowledge bases: **none**. Files: one
`profile.svg+xml`. Uploads: one 2936-byte profile SVG. Vector DB: Chroma
`chroma.sqlite3` 184 KiB. Cache dominated by whisper 142 MiB.

Provider config (secrets redacted):

- `openai.enable=true`
- `openai.api_base_urls=["https://token-plan.ap-southeast-1.maas.aliyuncs.com/compatible-mode/v1"]`
- `openai.api_keys` **present** (not recorded)
- `ollama.enable=true`, `ollama.base_urls=["http://localhost:11434"]`,
  `ollama.api_configs.0.enable=false` — **Ollama is not running on this host**
- `tool_server.connections=[]`, `machines.connections=[]`
- `web.search.enable=true`, engine duckduckgo
- `auth.jwt_expiry="4w"`, `auth.session_expiry="90d"`, MFA off
- A second OpenAI-compatible decisions route exists on workspace model
  `smart-auto` (`https://token-plan.maas.qwencloudapi.com/compatible-mode/v1`);
  key redacted

### Adjacent services the rewrite must not break

These share the host and Tailscale node. Cutover of `:8443` must leave `:443`
study/drive, Samba, AirPlay, and SSH alone.

- `miniapps` / study on `:443/study`
- `/drive` currently 502
- Samba `:445`
- shairport-sync / nqptp / librespot / line-in
- `/home/pranav/apps/orcaslicer`

### Backups / cron

No Open WebUI backup job observed. No `~/backups` or `open-webui/backups`.
User crontab binary missing. System timers are OS maintenance only
(`dpkg-db-backup`, apt, fstrim, …). `/home/pranav/staging` is study-app
staging, not OWUI DB backups. **There is currently no automated webui.db
backup.** Staging and cutover must create copies first.

### Sidecars named in Path A but absent on rocket-server

| Component | Live |
|---|---|
| mcpo | not installed, not running, `tool_server.connections=[]` |
| open-terminal | not installed, not running, `machines.connections=[]` |
| ollama (server) | configured to localhost:11434, **connection refused** |
| oikb | not installed, not running; knowledge tables empty |
| Postgres / Redis | not present |

Model traffic is the Aliyun-compatible OpenAI endpoint, not local Ollama.

## rocket-pi

Debian 13 (trixie), aarch64, 1.8 GiB RAM, 29 G disk. SSH works. Listening:
SSH `:22` and Tailscale only. No Ollama, Docker, mcpo, or OWUI. Not part of
the current AI serving path.

## Mac clients

| Artifact | Live |
|---|---|
| `build/DokkMac.app` | present, `app.dokk.mac` 0.1.0 (1), binary 18 219 952 bytes, built 2026-12-23 21:14 |
| `build/DokkiOS-sim.app` | present, `app.dokk.ios` 0.1.0 (1); simulator **iPhone 17 Pro iOS 26.5 booted** |
| `dokk` on PATH | **not installed** |
| debug CLI | `target/debug/dokk` present (2026-12-23 20:02); `--help` works |
| `~/.dokk/credentials.json` | present, mode 0600; keys `api_key`, `server_url`, `session`; `api_key` empty; `server_url` host `rocket-server.falcon-lydian.ts.net:8443`; session keys `access_token`, `refresh_token`, `session_id`, expiry fields (values not read into docs) |
| CLI live `dokk models` | **HTTP 401** `Session expired or revoked` — stored PKCE session is stale |
| Local Ollama | **up** `localhost:11434`, version 0.40.25, 4 models: `huihui_ai/qwen2.5-coder-abliterate:14b`, `huihui_ai/gemma-4-abliterated:E4b-qat`, `huihui_ai/qwen3.5-abliterated:4B`, `huihui_ai/qwen3.5-abliterated:9b` |
| Toolchain | rustc/cargo 1.100.1, Xcode 26.6 (17F113) |
| Vendor submodule | `dd63cdd5ee1124ca10ac73bdea8fae7744dc5be5` (v0.14.3), matches pin. Working tree currently shows `-` prefix (submodule HEAD detached/uninitialized in this worktree — re-init before vendor reads) |

## Repo monolith baseline (re-measured 2026-12-23)

Matches the handoff `wc -l` figures:

Rust: `auth.rs` 1961, `socketio.rs` 1624, `resources/folders.rs` 1314,
`transport.rs` 1167, `resources/chats.rs` 1140, `completions.rs` 1047,
`ffi/session.rs` 766, `dokk-client/src/lib.rs` 732, `mock.rs` 689,
`realtime.rs` 618, `dokk-local/src/git.rs` 584, `ffi/realtime.rs` 572,
`resources/models.rs` 570.

Swift: `ChatStreamModel.swift` 505, `ChatStreamView.swift` 343,
`ChatListModel.swift` 296, `DokkCoreBridge.swift` 275, `ChatListView.swift`
262, `SignInView.swift` 149.

## Findings that change migration / rewrite assumptions

1. **No DB backups.** First operational act after scope approval: copy
   `webui.db`+WAL+SHM + `data/` to a dated directory. Do not checkpoint live.
2. **Ollama on rocket-server is configured but down.** Completions today are
   remote OpenAI-compatible models. Mac Ollama is a separate local fallback.
3. **mcpo, open-terminal, oikb are not deployed.** oikb integration is a
   greenfield sidecar plus server sync API, not a migration of a running unit.
4. **`ENV` is not `prod`.** `/openapi.json` is reachable on the tailnet.
5. **CLI session expired.** Native/CLI live checks need `dokk login` again.
6. **sudo is interactive.** Unit-file and firewall changes need the user at a TTY.
7. **WAL-heavy SQLite.** Copy procedure must include WAL/SHM.
8. **`/drive` is already broken** (502). Unrelated to OWUI, but inventory it
   so cutover does not get blamed for it.
9. Persistent config and env disagree on signup and embedding model; runtime
   follows persistent config when `ENABLE_PERSISTENT_CONFIG=true`.

## What was not done

- No live DB copy (needs explicit OK; copies stay on the server, not in git)
- No service restarts, no Tailscale edits, no secret rotation
- Root-only process names for ports 7000 and 24879
- `ufw` status (root)
- Contents of tokens, hashes, or provider keys
