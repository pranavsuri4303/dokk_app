# Dokk release engineering: versioning, auto-deploy, secrets & pranav-suri.com

Status: **Proposed 2026-12-30** (grounded in `main` @ `2a9f005`). Extends
`docs/release.md`, `docs/ops-runbook.md`, `deploy/README.md`; those stay as the
manual fallback and first-time provisioning reference.

## 1. Goals & guardrails

- **One SemVer train** for server, web, CLI, macOS, iOS (+ XCFramework): one
  `vX.Y.Z` tag → all artifacts from the same commit.
- `main` always releasable; a `v*` tag builds, signs, publishes, and deploys
  automatically per channel. Releases are immutable.
- Public app at **`https://dokk.pranav-suri.com`** (linked from
  `pranav-suri.com`), TLS, no inbound ports (Cloudflare Tunnel → Caddy →
  `dokk-server`).
- **No human passwords** in CI, prompts, chat, or repo. Secrets live in
  1Password; CI uses 1Password **service accounts**; Apple uses **App Store
  Connect API keys**; Linux uses **service users** + a narrow deploy helper.
  Anything that needs a password stays an operator TTY step.
- Operator keeps only: one-time provisioning (sudo/TTY), App Store submission,
  DNS/account signups, and (optionally) approving production deploys.

## 2. Current state (facts @ `2a9f005`)

| Area | Today |
|---|---|
| Version source | `[workspace.package] version = "0.1.0"` in root `Cargo.toml`; `web/package.json` 0.1.0; `apple/project.yml` / `project-ios.yml` `MARKETING_VERSION: 0.1.0`, `CURRENT_PROJECT_VERSION: 1`; no `version-check` gate |
| Changelog | `CHANGELOG.md` Keep a Changelog; `[Unreleased]`; no release-tag validation |
| Tags | none yet (`git tag` empty); `docs/release.md` says annotated tag `v<X.Y.Z>` |
| Local release | `scripts/release.sh` → `build/release/v<version>/` (cli, swift, ffi, macapp, ios-sim; manifest + SHA256SUMS) — local only |
| CI | `.github/workflows/ci.yml` on self-hosted runner `[self-hosted, linux, dokk]` (rocket-server); 1Password service account already used (`op://Dokk/rocket-server-ci-runner/...`) |
| Server deploy | manual: `deploy/dokk-server.service` (DynamicUser, `/usr/local/bin/dokk-server`, `/etc/dokk/dokk.env` 0600), `deploy/README.md`, `docs/ops-runbook.md`; no automation |
| Web hosting | none: static `web/build`; same-origin `/api`, `/auth`, `/ws` expected |
| Apple | simulator/adhoc builds only; `app.dokk.mac` (manual `-`), `app.dokk.ios` (automatic, empty `DEVELOPMENT_TEAM`); no notarization, TestFlight, Sparkle |
| Linux host | rocket-server: Ubuntu 26.04 x86_64, 4 CPU/18 GiB, local Postgres 16+pgvector, no Docker, interactive sudo, no `crontab` binary; Tailscale + tailscale serve; runner test DBs `dokk_ci/smoke/drill`, product DB `dokk` |
| Domain | nothing for `pranav-suri.com` in repo |

## 3. Versioning model

- **Unified train** (`vMAJOR.MINOR.PATCH[-beta.N]`): server, web, CLI, macOS,
  iOS ship together; the apps and server share one protocol. 0.x until M4;
  minor per wave, patch for fixes; `1.0` at M4 exit.
- **Single source**: root `Cargo.toml` `[workspace.package] version`; derive the
  rest with `scripts/version.py`. Add `make version-check` to `make check-linux`.
- **Derived fields**: `web/package.json` version; `apple/project.yml` and
  `project-ios.yml` `MARKETING_VERSION` (+ `CURRENT_PROJECT_VERSION` for local
  builds). CI overrides `CURRENT_PROJECT_VERSION` with `github.run_number`
  (monotonic integer; TestFlight/App Store require strictly increasing builds).
- **Channels**: `vX.Y.Z-beta.N` = prerelease → GitHub prerelease + TestFlight
  internal/beta + Sparkle beta appcast; `vX.Y.Z` = stable → production web +
  server + public app release. Never move a published tag; never ship
  `--skip-gate`.
- **Changelog**: Keep a Changelog; `scripts/version.py release X.Y.Z` inserts
  `## [X.Y.Z] - YYYY-MM-DD` from `[Unreleased]` and resets it; CI fails if the
  tag has no changelog section.
- **Tag flow** (local, operator or agent-on-branch with TTY signing):
  `scripts/version.py set X.Y.Z` → commit `chore(release): vX.Y.Z` → merge to
  main via branch/train → `git tag -s vX.Y.Z -m …` → push tag. The tag push is
  the only release trigger.
- **Reproducibility**: tag must be an ancestor of `main`; workflow records
  `git_sha`, `version`, `build_number`, gate result, artifact hashes, run URL in
  `manifest.json` (same shape as `scripts/release.sh` today).

## 4. Release workflow (`.github/workflows/release.yml`)

Trigger: `push.tags: ['v*']`. Also `workflow_dispatch` with `version/channel`
for a dry-run (no deploy). `permissions: contents: write, id-token: write,
attestations: write`. Concurrency: one per tag; deploy jobs serialized per
environment.

| Job | Runner | Does | Gate |
|---|---|---|---|
| `verify` | linux | tag == version sources, tag on `main`, changelog section exists, `make check-linux` | fail fast |
| `server` | `[self-hosted, linux, dokk]` | `cargo build --release -p dokk-server -p dokk-cli`, `dokk --help` smoke, tar.gz | per-artifact |
| `web` | linux | `npm ci && npm run build` → tar.gz | `make web-check` |
| `apple-macos` | macOS (hosted `macos-26` or self-hosted Mac) | `make ffi`, archive, export Developer ID, notarize + staple, zip/DMG, Sparkle appcast entry | swift tests + `spctl`/`stapler` verify |
| `apple-ios` | macOS | archive, export App Store, upload TestFlight via App Store Connect API key | tests + upload; App Store submission manual |
| `publish` | linux | download artifacts, `SHA256SUMS`, provenance attestation, create GitHub Release (prerelease for `-beta.N`) | artifacts + manifest |
| `deploy-server` | `[self-hosted, linux, dokk-deploy]` | environment `production`; run deploy helper with the published `dokk-server` binary | health + smoke + auto-rollback |
| `deploy-web` | linux (ssh) or self-hosted | atomic `/srv/dokk/web/releases/<sha>` + symlink; Cloudflare DNS ensure; prod Playwright smoke | smoke |
| `deploy-apple` | linux/macos | publish Sparkle appcast + release assets; TestFlight upload already done; App Store submit = operator | verify appcast URL |
| `dns` | linux | idempotent Cloudflare record for `dokk.pranav-suri.com` → tunnel | `dig`/API read-back |

- Keep local `make release` (pre-push sanity). Factor `scripts/release.sh`
  jobs into reusable scripts (`scripts/release/{linux,web,macos,ios,appcast}.sh`)
  so workflow and local path don't drift.
- Artifacts: `dokk-server-linux-x86_64`, `dokk-cli-linux-x86_64`,
  `dokk-web-<version>.tar.gz`, `DokkMac-<version>.zip` (+ DMG), `DokkiOS-<version>.ipa`,
  `DokkCore-<version>.xcframework.zip`, `manifest.json`, `SHA256SUMS`,
  `appcast.xml`. GitHub Release notes = changelog section.
- Signing/provenance: minisign/cosign or `actions/attest-build-provenance`
  where the private-repo plan allows; always `SHA256SUMS` + signed manifest.
- Secrets: only `OP_SERVICE_ACCOUNT_TOKEN` is a GitHub secret; everything else
  is `op://Dokk/...` loaded per job (see §6).
- Beta/stable: beta tag deploys only staging/TestFlight beta; stable tag deploys
  production. Production environment may require the operator as reviewer until
  the pipeline is trusted (recommended first month; then remove for auto).

## 5. Per-artifact deploy

### 5.1 Server (Linux, systemd)

- **Release layout** (replaces `/usr/local/bin` single binary):
  `/opt/dokk/releases/<version>/dokk-server` + `/opt/dokk/current` symlink;
  unit `ExecStart=/opt/dokk/current/dokk-server`; keep `/usr/local/bin` as a
  symlink for rollback compatibility.
- **Service user**: `dokk` (system, no shell) runs the unit; `DynamicUser` can
  remain until the migration, but a fixed `dokk` user makes `/opt/dokk`
  ownership simple. `DOKK_ENV_FILE=/etc/dokk/dokk.env` (0600 root:root) stays.
- **Deploy helper** `/usr/local/sbin/dokk-deploy` (root-owned, 0755): validates
  the incoming artifact path + SHA256, takes a pre-deploy `pg_dump` backup,
  unpacks `/opt/dokk/releases/<version>`, swaps `current` atomically, restarts
  `dokk-server`, polls `/health` (and one authenticated `/api/v1/auths/me`),
  auto-rolls back to the previous release on failure, logs to
  `/var/log/dokk/deploy.log`, prunes old releases (keep 5).
- **Least privilege**: deploy account `dokk-deploy` gets a sudoers rule limited
  to `/usr/local/sbin/dokk-deploy`; CI runner user is separate; the product
  service account never deploys.
- **Backups**: daily `systemd` timer `dokk-backup.timer` → `pg_dump -Fc` to
  `/var/backups/dokk/` (keep 14 daily, 4 weekly) + pre-deploy backup; optional
  off-host via `rclone`/B2 or `rsync` over Tailscale (operator decision).
  `make restore-drill` proves the restore path on scratch DBs.
- **Migrations** run at boot; first deploy commits
  `crates/dokk-server/deployed-migration` (turns migration safety into hard gate).
- **Health/monitoring**: external uptime probe (Cloudflare/healthchecks.io) on
  `https://dokk.pranav-suri.com/health`; alert to operator; `journalctl -u
  dokk-server` + deploy log.

### 5.2 Web + `dokk.pranav-suri.com`

**Current (2026-12-30): tailnet-only.** Use Caddy on loopback +
`tailscale serve --bg --https=8443 http://127.0.0.1:8081`; Cloudflare DNS/
Tunnel + public `dokk.pranav-suri.com` are approved as the future public path
but deferred. Everything below stays the target for public launch.

Recommended single-origin topology:

```
browser → Cloudflare DNS/Tunnel (TLS, WAF)
        → cloudflared (rocket-server, loopback)
        → Caddy :8081
             /            → /srv/dokk/web/current (static build, SPA fallback)
             /api /auth /ws → reverse_proxy 127.0.0.1:18080 (dokk-server)
```

- Cloudflare Tunnel avoids inbound ports and handles public TLS; DNS record
  `dokk` CNAME → `<tunnel>.cfargotunnel.com` (proxied). Tunnel created once by
  the operator (`cloudflared tunnel login/create`) and stored in 1Password;
  CI only needs a scoped DNS API token for idempotent record checks.
- Caddy: immutable hashed assets, SPA fallback to `index.html`, security
  headers (HSTS, nosniff, frame-deny, referrer-policy), `/.well-known` for
  appcast/updates; keep `/health` proxied so uptime checks hit the server.
- Web deploy: upload `web/build` tar to `/srv/dokk/web/releases/<sha>` via the
  deploy account, atomically flip `/srv/dokk/web/current`, keep last 5; then
  Playwright smoke against `https://dokk.pranav-suri.com`.
- Link on `pranav-suri.com`: add a Dokk project card/CTA linking
  `https://dokk.pranav-suri.com`; do it in the personal-site repo (operator).
- Alternatives if no Cloudflare: Tailscale Funnel (public, TS TLS) or a VPS
  reverse proxy + Let's Encrypt. Cloudflare is still used for DNS automation
  and WAF.
- **Public access policy**: keep signup closed after the first admin (existing
  behavior); operator/admin creates accounts. Add rate limits/WAF rules;
  `/openapi.json` stays disabled.

### 5.3 macOS

- `xcodebuild archive` (generic macOS) → `exportArchive` with Developer ID
  Application + hardened runtime → `notarytool submit --wait` using the App
  Store Connect API key → `stapler staple` → `spctl --assess` +
  `stapler validate` gates → zip/DMG.
- Sparkle 2 auto-update (new SPM dependency — needs approval): `SUFeedURL =
  https://dokk.pranav-suri.com/updates/appcast.xml`, `SUPublicEDKey`, EdDSA
  `generate_appcast`; stable + beta appcasts; private key in 1Password.
- CI: `scripts/release/macos.sh`; certificates exported to a temporary keychain
  from 1Password, deleted after; no Apple ID password needed (API key +
  `-allowProvisioningUpdates`).

### 5.4 iOS

- Archive + `exportArchive` (App Store Connect method) with automatic signing
  via App Store Connect API key (team ID + key ID + issuer ID + `.p8`). Upload
  with `xcrun altool --upload-app` or `fastlane pilot`; build number =
  `github.run_number`.
- TestFlight internal group auto-distributed on beta and stable tags; external
  beta/App Store review = operator; App Store submission remains a manual
  operator step.
- Bundle IDs today: `app.dokk.mac`, `app.dokk.ios` (decide before first store
  submission whether to move under `com.pranavsuri.*`).

## 6. Secrets, service accounts & agent boundaries

### 6.1 Hard rules

- The agent never receives passwords, API keys, `OP_SERVICE_ACCOUNT_TOKEN`, or
  `.env` contents. It writes scripts/workflows; CI injects secrets at runtime.
- No secret in argv, logs, prompts, fixtures, or commit messages (R9 +
  `scripts/secret-scan.sh`). Never print `op` values; never `cat` `.env`.
- Passwords are **auto-generated** (`openssl rand -base64 32` / `generate_keys`),
  written directly to 1Password and/or `0600` files; humans never invent or
  share them. Operator performs account signups + sudo/TTY steps.
- Service accounts and short-lived tokens only: GitHub `GITHUB_TOKEN`,
  1Password service accounts, App Store Connect API keys, scoped Cloudflare
  tokens, narrow sudoers. No personal PATs, no root CI.

### 6.2 Inventory

| Principal | Kind | Where | Purpose | Secret store |
|---|---|---|---|---|
| `dokk` | Linux system user | rocket-server | runs `dokk-server` service | — |
| `dokk-deploy` | Linux user | rocket-server | deploy helper runner; limited sudoers | SSH key / runner token in 1Password |
| `dokk-ci` | Linux user (planned) | rocket-server | self-hosted CI runner (migrate from `pranav`) | runner token in GitHub/1P |
| `dokk-runner` (optional) | macOS user | dedicated Mac runner | Apple builds if self-hosted | runner token |
| `dokk-ci-reader` | 1Password service account | GitHub Actions CI env | read CI DB/JWT secrets | GitHub env secret `OP_SERVICE_ACCOUNT_TOKEN` |
| `dokk-release` | 1Password service account | GitHub `release`/`production` env | read Apple/Cloudflare/Sparkle/deploy secrets | GitHub env secret |
| App Store Connect key | Apple API key (App Manager) | 1Password `Dokk/release/apple` | signing, notarize, TestFlight upload | `.p8`, key id, issuer id, team id |
| Apple certs | Distribution p12 | 1Password | macOS/iOS signing | p12 + generated password |
| Sparkle key | EdDSA private key | 1Password | appcast signing | `generate_keys` output |
| Cloudflare token | scoped API token | 1Password | DNS record automation | token |
| Cloudflare Tunnel creds | tunnel credential file | rocket-server 0600 + 1P backup | tunnel | file |
| Postgres `dokk` / `dokk_ci` roles | DB roles | rocket-server | app / CI | `/etc/dokk/dokk.env` + 1Password |
| GitHub Actions | `GITHUB_TOKEN` | Actions | release upload, provenance | built-in |

### 6.3 1Password + GitHub wiring

- Vault `Dokk`; items: `release/apple`, `release/cloudflare`, `release/sparkle`,
  `release/deploy`, `linux/db`, `ci/db` (existing `rocket-server-ci-runner`
  pattern). Service accounts get **read-only** on the release vault; scopes
  documented in 1Password.
- GitHub: repository environments `release` (tag-only, secrets) and `production`
  (same + optional required reviewer = operator). Only
  `OP_SERVICE_ACCOUNT_TOKEN` is a GitHub secret (per environment); all other
  values are `op://` references loaded with `1password/load-secrets-action`
  inside jobs (`export-env: true`), never echoed.
- Tag ruleset: `v*` tags protected (no force/move); `main` protected
  (required checks + no direct pushes except integrator/bot).
- Rotation: rotate service-account tokens + Cloudflare/Apple keys on a 90-day
  cadence or on any leak; document last-rotated in the 1Password item.

### 6.4 Auto-generation

`scripts/bootstrap-secrets.sh` (operator-run, no args needed, idempotent):
generate JWT secret (`openssl rand -base64 32`), DB passwords (`openssl rand`),
Sparkle keys, ticket passwords for Apple p12; write to the right 1Password item
(`op item create`) and (on-host) `0600` env files; print only item names + key
IDs. `scripts/provision-linux-host.sh` (§7) does the host side and can call it.
The agent may write these scripts but never runs steps that read/echo secrets.

## 7. Linux host provisioning (one-time, operator)

`scripts/provision-linux-host.sh` — operator runs with sudo TTY on
rocket-server; idempotent; refuses to print secrets. It:

1. Creates system users `dokk`, `dokk-deploy`, `dokk-ci` (as needed),
   directories `/opt/dokk/{releases,current}`, `/srv/dokk/web`, `/etc/dokk`,
   `/var/backups/dokk`, `/var/log/dokk`, `/var/lib/dokk/incoming`.
2. Creates Postgres roles/databases `dokk` (product) + `dokk_staging` (optional)
   with auto-generated passwords; pre-creates the `vector` extension.
3. Installs `deploy/dokk-server.service` (pointing at `/opt/dokk/current`),
   `deploy/dokk-deploy.sh` → `/usr/local/sbin/dokk-deploy`, sudoers entry for
   `dokk-deploy`, backup timer, logrotate, Caddyfile + cloudflared service.
4. Writes `/etc/dokk/dokk.env` (0600 root) with generated `DOKK_JWT_SECRET` /
   DB URL / provider env; mirrors values to 1Password; prints safe status only.
5. Runs `systemctl daemon-reload`, `systemd-analyze verify`, starts services,
   probes `http://127.0.0.1:18080/health` and `https://dokk.pranav-suri.com/health`.
6. Registers the deploy runner (or installs the SSH deploy key) and prints the
   remaining operator steps (DNS, App Store key, GitHub env secrets).

## 8. Rollback & incident basics

| Artifact | Rollback |
|---|---|
| Server | helper restores previous `/opt/dokk/current` + restarts; failed health → automatic rollback; DB: restore pre-deploy dump only if a migration is implicated (old binary + old schema); keep releases 5 deep |
| Web | flip `/srv/dokk/web/current` back to previous sha |
| macOS | Sparkle appcast points at previous build; notarized previous zip stays on the release |
| iOS | previous TestFlight build; App Store versioning handled in ASC |
| DNS/TLS | Cloudflare tunnel route is declarative; revert record if needed |
| Backup | daily dumps + off-host copy (decision pending); `make restore-drill` is the proof |

## 9. Phases, owners, gates

| Phase | Deliverable | Agent-implementable | Operator action | Gate |
|---|---|---|---|---|
| **R0** | Decisions (§10) + this plan | plan docs | answer D1–D8 | plan merged |
| **R1** | `scripts/version.py`, `make version-check`, changelog automation, docs update | yes | — | `make check` |
| **R2** | `.github/workflows/release.yml` (verify/build/publish; no deploy) + release scripts; dry-run `workflow_dispatch` | yes | push tag, inspect Release | tag dry-run: all artifacts + `manifest.json` + `SHA256SUMS` |
| **R3** | Linux deploy helper + provisioning script + `deploy-server` job + backups timer | scripts yes | sudo provisioning, 1Password items, runner user, `deployed-migration` commit | staging deploy + health + rollback drill |
| **R4** | Caddyfile + cloudflared + `deploy-web` + DNS ensure + prod Playwright smoke + site link | files yes | Cloudflare tunnel, DNS, website link | `https://dokk.pranav-suri.com` smoke green |
| **R5** | macOS notarize/staple + Sparkle appcast; iOS TestFlight upload; `manifest.json` includes Apple builds | scripts yes | Apple team/API key/certs/TestFlight group; App Store submit | `spctl`/`stapler` pass; TestFlight build visible |
| **R6** | Staging instance (optional), monitoring/alerts, rotation runbook, SBOM/attestations, release notes polish | most yes | accounts/approvals | ops runbook updated; drills pass |

Parallelism: R1+R2 start immediately (no secrets). R3/R4/R5 are independent
tracks behind environment gates; one release workflow calls all deploy jobs.
Files to add: `scripts/version.py`, `scripts/bootstrap-secrets.sh`,
`scripts/provision-linux-host.sh`, `scripts/deploy/dokk-deploy.sh`,
`scripts/release/{linux,web,macos,ios,appcast}.sh`, `deploy/Caddyfile`,
`deploy/cloudflared.yml`, `deploy/dokk-backup.{service,timer}`,
`deploy/dokk-server.service` (update), `.github/workflows/release.yml`,
`docs/ops-runbook.md` (auto-deploy section), `docs/release.md` (pointer).

## 10. Operator decisions (blocking R1+)

| # | Decision | Recommendation |
|---|---|---|
| D1 | DNS/TLS path for `dokk.pranav-suri.com` | Cloudflare DNS + Tunnel → Caddy on rocket-server (single origin) |
| D2 | Subdomain + link target | `dokk.pranav-suri.com`; add link on `pranav-suri.com` (operator's site repo) |
| D3 | Apple team / API key / bundle IDs | existing `app.dokk.mac` + `app.dokk.ios`, team from developer portal, App Store Connect API key (App Manager); decide before first store submission if moving under `com.pranavsuri.*` |
| D4 | macOS distribution | Developer ID + notarized download + Sparkle auto-update (adds Sparkle SPM dep); App Store optional later |
| D5 | iOS distribution | TestFlight internal auto on tags; external beta + App Store review manual |
| D6 | Runner placement | Linux stays self-hosted on rocket-server; Apple on GitHub-hosted macOS runner (or dedicated Mac runner user) — decide by cost/Xcode 26 availability |
| D7 | Production deploy policy | beta auto; stable auto after trust, or required reviewer env initially (recommended) |
| D8 | Public signup + off-host backups | keep signup closed after first admin; backup to second location (rclone/Back2 or rsync over Tailscale) — pick one |

## 11. Decisions resolved (2026-12-30)

| # | Resolution |
|---|---|
| D1 | Cloudflare DNS + Tunnel approved as the **future** public path; **deferred** — access is **tailnet-only** now via `tailscale serve`. No public `dokk.pranav-suri.com` yet. |
| D2 | No `pranav-suri.com` link yet; add at public launch. |
| D3 | Keep `app.dokk.mac` / `app.dokk.ios`. Apple flow = **open Xcode on the MacBook and run**; browser PKCE login against the tailnet server (`https://rocket-server.falcon-lydian.ts.net:8443` is the app default). No TestFlight/App Store automation now. |
| D4 | No hosted/self-hosted macOS CI runner; Apple builds are local on the operator's MacBook. Sparkle approved for later; notarization/App Store signing deferred. |
| D5 | TestFlight / App Store submission deferred. |
| D6 | Linux stays on the existing self-hosted runner; Apple local. |
| D7 | Production deploy uses the `production` GitHub environment with required reviewer (operator) first; beta auto. Deploy jobs land with R3/R4 after host provisioning. |
| D8 | Signup stays closed after the first admin; tailnet-only; off-host backup target TBD (local daily + pre-deploy dumps now). |

**Landed now:** R1 (`scripts/version.py`, `make version-check`) + R2
(`.github/workflows/release.yml`, `scripts/release/{linux,web,manifest.py}`,
tag-driven build/publish, no deploy). **Next:** R3 server deploy helper +
provisioning + backups; R4-tailnet Caddy + `tailscale serve` + web deploy; Apple
stays local Xcode. Deps approved: Sparkle + markdown renderer; xterm.js later.

## 12. R3/R4-tailnet status (2026-12-30)

Implemented (agent-side, **unverified live** — no SSH access to rocket-server
from the dev box):

- `scripts/deploy/dokk-deploy.sh` — root deploy helper (verify SHA-256 →
  pre-deploy `pg_dump` → `/opt/dokk/releases/<id>` → atomic `current` swap →
  `systemctl restart` → `/health` poll → auto-rollback → prune keep 5 → log
  `/var/log/dokk/deploy.log`; `--dry-run`; never prints secrets).
- `scripts/provision-linux-host.sh` — idempotent host provisioning (users
  `dokk`/`dokk-deploy`/`dokk-ci`, dirs, Postgres roles/dbs + `vector`, systemd
  units, sudoers `dokk-deploy`, logrotate, `/etc/dokk/dokk.env` 0600, tailscale
  docs), `--dry-run`.
- `scripts/bootstrap-secrets.sh` — idempotent secret generation (JWT + DB
  passwords) → `/etc/dokk/dokk.env` + 1Password mirror when `op` is signed in;
  never echoes values.
- `deploy/dokk-backup.{service,timer,sh}` — daily `pg_dump`, 14 daily + 4 weekly.
- `deploy/tailscale-serve.md`; `deploy/dokk-server.service` now runs
  `/opt/dokk/current/dokk-server`.
- `.github/workflows/release.yml` — `deploy-server` job (stable tags only,
  `environment: production`, runner `[self-hosted, linux, dokk-deploy]`).

**Operator-run / remaining:** run `sudo scripts/provision-linux-host.sh` on
rocket-server; sign into `op` for the 1Password mirror; register the `dokk-deploy`
self-hosted runner; create the `production` GitHub environment with the operator
as required reviewer; run a staging deploy + health + rollback drill. No public
`dokk.pranav-suri.com`, Caddy, cloudflared, or DNS (tailnet-only; decisions
D1–D2).


## 13. Live cutover — 2026-12-30

Executed over SSH with one operator sudo TTY (the deploy path itself uses the
`dokk-deploy` service account + narrow sudoers):

- Host provisioned from `scripts/provision-linux-host.sh` (idempotent; users
  `dokk`/`dokk-deploy`/`dokk-ci`, dirs, Postgres roles/dbs + `vector`, units,
  `dokk-deploy` helper, sudoers, backup timer, logrotate).
- Secrets: `/etc/dokk/dokk.env` seeded from 1Password item
  `Dokk/rocket-server-dokk-server` (`DOKK_DATABASE_URL`/`DOKK_JWT_SECRET`); the
  `dokk` role password was set to that item's value. `ci.env` is no longer used
  — CI jobs load from 1Password via `OP_SERVICE_ACCOUNT_TOKEN`.
- Deployed release `72e3a98` (built on-host from `main`; pre-deploy pg_dump
  backup taken) → `dokk-server` active+enabled, `/health` → `{"status":"ok"}`.
- Cutover: `open-webui` disabled+stopped (data kept); `tailscale serve
  --https=8443` → `127.0.0.1:18080`; tailnet health verified from the Mac.
- Service runner: `dokk-deploy` registered as Linux user `dokk-deploy` (label
  `dokk-deploy`, online); its only sudo privilege is
  `/usr/local/sbin/dokk-deploy`.
- `crates/dokk-server/deployed-migration` = `0009` (gate committed).

Known gaps: GitHub plan rejected required-reviewer protection on the
`production` environment; web SPA + Caddy are not published on `:8443` yet
(API-only 404 at `/`); `dokk-ci` user exists but the CI runner still runs as
`gha-dokk`; GitHub Actions "run start delays" incident (20:05 UTC) left CI runs
queued during the cutover.
