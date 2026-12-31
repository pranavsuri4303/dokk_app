# dokk-server ops runbook

> Automation plan: [`plans/release-ops-2026-12-30.md`](plans/release-ops-2026-12-30.md) (R3 server deploy helper/layout, R4 web/domain, backups, service users). Manual steps below remain the fallback/first-run reference. **Current exposure is tailnet-only** (`tailscale serve`); public Cloudflare/`dokk.pranav-suri.com` deferred. Production deploy uses a `production` environment with operator reviewer; R1/R2 (version gate + tag build/publish) landed 2026-12-30.

Plan: `docs/plans/stability-machinery-2026-12-25.md` P2.5, P5.1–P5.3. Every
production step needs the operator's explicit OK.

## Live state (2026-12-30)

- Provisioned and cut over on rocket-server: `dokk-server` active + enabled at
  `/opt/dokk/current` → `/opt/dokk/releases/72e3a98`, bound to `127.0.0.1:18080`;
  `tailscale serve --https=8443` → `http://127.0.0.1:18080`;
  `https://rocket-server.falcon-lydian.ts.net:8443/health` → `{"status":"ok"}`.
- Open WebUI is **disabled + stopped** (kept for rollback; rollback steps in
  `deploy/README.md`).
- `/etc/dokk/dokk.env` (`0600 root:root`) was seeded from 1Password item
  `Dokk/rocket-server-dokk-server`; `/etc/dokk` is `0711 root:root` so the
  DynamicUser server can stat it. `/etc/dokk/ci.env` is absent by design now —
  CI loads its DB/JWT from 1Password (`OP_SERVICE_ACCOUNT_TOKEN` secret).
- Deploy service account is live: Linux user `dokk-deploy` runs runner
  `dokk-deploy` (label `dokk-deploy`), whose only sudo rule is
  `NOPASSWD: /usr/local/sbin/dokk-deploy`. After provision is re-run from this
  branch, sudoers also allows `/usr/local/sbin/dokk-deploy-web`. The existing CI
  runner stays on `gha-dokk` (labels `self-hosted, linux, dokk`).
- GitHub's plan rejected required-reviewer protection on the `production`
  environment ("billing plan does not support"), so stable-tag deploys are not
  GitHub-gated yet; tag protection + operator-controlled releases are the gate.
- Remaining R4-tailnet piece: the release workflow can publish the web bundle
  on an approved stable tag, but the host still needs Caddy on
  `127.0.0.1:8081` serving `/srv/dokk/web/current` and proxying `/api`, `/auth`,
  `/health`, and `/ws` to `:18080`, then `tailscale serve :8443` pointed at
  Caddy. Today `:8443/` returns 404 (API-only); Apple/CLI clients work against
  the API. Public `dokk.pranav-suri.com` stays deferred.
- First admin: the fresh `dokk` database has no users; sign up once in the app.
  Later signups stay open (default role `user`) until an admin disables signup.
  Migration `0011` reopens a persisted `ui.enable_signup=false` from the old
  bootstrap close; production stays closed until that binary is deployed.
- `crates/dokk-server/deployed-migration` is `0009` (migration-safety gate now
  enforces expand-only migrations after 0009). Tag deploy applies later
  migrations, including `0011`, when the new binary boots.

Migrations run when the binary boots (`sqlx::migrate!`); there is no separate
migrate command. A backup is one `pg_dump` custom-format archive: schema,
data, and the `_sqlx_migrations` journal.

## Automated deploy + tailnet exposure (R3)

**Tailnet-only for now** — no public `dokk.pranav-suri.com`, no Caddy/cloudflared/
DNS. The owned server stays bound to `127.0.0.1:18080` and is reached over the
tailnet via `tailscale serve` (see [`deploy/tailscale-serve.md`](../../deploy/tailscale-serve.md)).

| Piece | What happens |
|---|---|
| `deploy-server` job | `.github/workflows/release.yml`; stable tags only, `environment: production` (operator reviewer), runner `[self-hosted, linux, dokk-deploy]` |
| `deploy-web` job | same workflow and runner; flips `/srv/dokk/web/current` and records `https://rocket-server.falcon-lydian.ts.net:8443/` plus `/dokk-version.json` on the GitHub release |
| `dokk-deploy` helper | `/usr/local/sbin/dokk-deploy` — verifies SHA-256 → pre-deploy `pg_dump` → stage `/opt/dokk/releases/<id>` → atomic `/opt/dokk/current` swap → `systemctl restart dokk-server` → poll `/health` → auto-rollback on failure → prune to 5 releases → log `/var/log/dokk/deploy.log` |
| `dokk-deploy-web` helper | `/usr/local/sbin/dokk-deploy-web` — verifies SHA-256, stages `/srv/dokk/web/releases/<id>`, writes `dokk-version.json`, atomic `/srv/dokk/web/current` swap, keep 5 |
| Provisioning | `sudo scripts/provision-linux-host.sh` (idempotent): users/dirs/Postgres/systemd/sudoers/logrotate/env — one-time operator step |
| Secrets | `sudo scripts/bootstrap-secrets.sh` — generates (or seeds via `DOKK_ENV_SEED_FILE`) JWT, DB password and `DOKK_ENCRYPTION_KEY` (AES-256-GCM key for per-user provider API keys at rest), writes `/etc/dokk/dokk.env` (0600; dir `/etc/dokk` 0711 so the DynamicUser server can stat it), mirrors to 1Password when `op` is signed in; never echoes values (R9). Per-user provider keys live encrypted in the `connections` table (see [`providers.md`](providers.md)); never set a global provider key unless you want an env fallback. |

### Deploy

Production deploy is triggered by pushing a stable `vX.Y.Z` tag; the operator
approves via the `production` environment review. Manual fallback:

```sh
sudo /usr/local/sbin/dokk-deploy /path/to/dokk-server-<v>-linux-x86_64.tar.gz <sha256> --version <git-sha>
# dry-run (no root needed):
scripts/deploy/dokk-deploy.sh artifact.tar.gz <sha256> --dry-run
```

### Rollback (automated + manual)

The helper rolls back automatically when `systemctl restart` or the `/health`
probe fails (restores the previous `/opt/dokk/current` target and restarts).
Manual rollback to a known-good release:

```sh
sudo systemctl stop dokk-server
sudo ln -sfn /opt/dokk/releases/<previous-id> /opt/dokk/current.new
sudo mv -T /opt/dokk/current.new /opt/dokk/current
sudo systemctl start dokk-server
curl -fsS http://127.0.0.1:18080/health   # {"status":"ok"}
```

If a migration is implicated, restore the pre-deploy dump (`dokk-deploy` leaves
one in `/var/backups/dokk/pre-deploy-*.dump`) with the old binary; never point an
older binary at a newer schema (migrations are forward-only).

### Backups + rotation

`dokk-backup.timer` (daily, `03:30` UTC ±10 min jitter) runs
`/usr/local/sbin/dokk-backup`: `pg_dump -Fc` to `/var/backups/dokk/daily/`
(keep 14) and, on Sundays, promotes a copy to `/var/backups/dokk/weekly/`
(keep 4). Dumps are 0600. Pre-deploy backups are separate. Off-host copy is TBD
(decision D8); `make restore-drill` proves the restore path.

## Commands

| Command | Does |
|---|---|
| `scripts/db-backup.sh [OUT_DIR]` | Dumps `DOKK_DATABASE_URL` to `OUT_DIR/dokk-<UTC>.dump` (0600), verifies it is readable, prints the path |
| `scripts/db-restore.sh ARCHIVE` | Restores into an empty `DOKK_DATABASE_URL`; refuses a populated database |
| `scripts/db-restore.sh --clean ARCHIVE` | Replaces a populated database (rollback). Stop the server first |
| `make restore-drill` | Seed → backup → restore → boot → verify on scratch databases; CI job `restore-drill` |
| `make migration-safety-check` | Destructive DDL lint; hard gate once `crates/dokk-server/deployed-migration` exists |

The scripts use host `pg_dump`/`pg_restore`/`psql` (client major ≥ server
major), falling back to the dev container when the host has none.

## Deploy

| # | Step | Pass when |
|---|---|---|
| 1 | Release gates green on the commit being deployed (`docs/release.md`) | `make check`, `make test-db`, `make server-smoke`, `make restore-drill` |
| 2 | `scripts/db-backup.sh <backup dir>`; copy the archive off the host | path printed; archive stored in a second location |
| 3 | Keep the running binary as `dokk-server.prev` | file exists |
| 4 | Stop the service, install the new binary, start the service | process up; log shows `listening` |
| 5 | Verify | `GET /health` → `{"status":"ok"}`; sign in; open an existing chat; send one message |
| 6 | Record the deployed commit and the highest migration version | noted with the backup |

## Rollback

A migration that has run is not reversed; rollback is restore plus the old
binary.

| # | Step |
|---|---|
| 1 | Stop the service |
| 2 | `scripts/db-restore.sh --clean <archive from deploy step 2>` |
| 3 | Reinstall `dokk-server.prev` and start the service |
| 4 | Repeat deploy step 5 |

Writes made between the backup and the rollback are lost. Say so before
rolling back.

## First deployment (one time)

| # | Step |
|---|---|
| 1 | Decide whether to squash migrations into `0001` first (allowed only before this point, plan P2.1) |
| 2 | Deploy as above |
| 3 | Commit `crates/dokk-server/deployed-migration` containing the highest applied version (for example `0004`) |

Step 3 turns expand/contract into a hard gate: `make check` and the CI
`migrations` job fail on any `DROP`, `RENAME`, or `ALTER … TYPE` in a later
migration. From then on the dev-database reset freedom ends for production
schema: landed migrations are never edited, and destructive changes ship as
expand in one release and contract in a later one. Update the marker after
each deploy that applies new migrations.

## Linux host (CI, demo, later product)

Operator 2026-12-27: rocket-server hosts the self-hosted Actions runner, local
Postgres 16 + pgvector, and later the product on Tailscale. Secrets live in
1Password. Open WebUI data import is out of scope. GitHub Actions stays
disabled until the runner is proven with `scripts/ci-linux.sh`.

| Runner env | Database |
|---|---|
| `DOKK_TEST_DATABASE_URL` | `dokk_ci` — server tests, migrations, schema check |
| `DOKK_SMOKE_DATABASE_URL` | `dokk_smoke` — HTTP smoke |
| `DOKK_DRILL_DATABASE_URL` | `dokk_drill` — restore drill admin URL |
| `DOKK_DATABASE_URL` | `dokk` — demo / product |

Non-DB runner env (scripts default them; CI sets them explicitly):
`DOKK_JWT_SECRET` (dev JWT), `DOKK_BIND` / `DOKK_SMOKE_BASE` (smoke host + URL),
`DOKK_DRILL_BIND` (restore-drill host).

CI jobs reset their database with `scripts/ci-pg-reset.sh`. The product
database is never the CI database.

Independent CI jobs queue when only one `dokk` runner process is online.
Add more processes on rocket-server with the same labels and separate
directories; see `docs/ci.md` and `scripts/ci-runner-lanes.sh`.

## Open operator decisions

| Decision | Why it blocks cutover |
|---|---|
| systemd unit, service user, install path, `DOKK_ENV_FILE` location (0600) | unit install needs interactive sudo |
| Backup schedule, retention, and off-host destination | the host has no `crontab` binary and no existing backup job |
