# Deploying dokk-server (self-host cutover)

Self-host cutover of the owned Dokk server on a Linux systemd host, replacing
Open WebUI on rocket-server. Env variables: `deploy/dokk.env.example`.

The R3/R4 track (`docs/plans/release-ops-2026-12-30.md`) adds an automated deploy
helper + provisioning + backups; the manual steps below remain the fallback and
first-run reference. **Current exposure is tailnet-only** (`tailscale serve`, see
[`deploy/tailscale-serve.md`](tailscale-serve.md)); no Caddy/cloudflared/DNS yet.

## Files

| Source | Install to | Mode |
|---|---|---|
| `scripts/deploy/dokk-deploy.sh` | `/usr/local/sbin/dokk-deploy` | `0755` root:root |
| `scripts/deploy/dokk-deploy-web.sh` | `/usr/local/sbin/dokk-deploy-web` | `0755` root:root |
| `deploy/Caddyfile` | `/etc/caddy/Caddyfile` | `0644` root:root |
| `scripts/provision-linux-host.sh` | run in place (operator) | — |
| `scripts/bootstrap-secrets.sh` | run in place (operator) | — |
| `deploy/dokk-server.service` | `/etc/systemd/system/dokk-server.service` | `0644` |
| `deploy/dokk-backup.service` | `/etc/systemd/system/dokk-backup.service` | `0644` |
| `deploy/dokk-backup.timer` | `/etc/systemd/system/dokk-backup.timer` | `0644` |
| `deploy/dokk-backup.sh` | `/usr/local/sbin/dokk-backup` | `0755` root:root |
| `deploy/dokk.env.example` | `/etc/dokk/dokk.env` | `0600` root:root |
| `target/release/dokk-server` | `/opt/dokk/current/dokk-server` (release layout) | `0755` |

## Automated deploy (R3)

Production deploys run from `.github/workflows/release.yml` (`deploy-server` job,
stable tags only, `environment: production` with operator reviewer). The
self-hosted `dokk-deploy` runner invokes:

```sh
sudo /usr/local/sbin/dokk-deploy <artifact.tar.gz|binary> <sha256> --version <git-sha>
```

The helper verifies the SHA-256, takes a pre-deploy `pg_dump` backup, stages
`/opt/dokk/releases/<id>/dokk-server`, atomically swaps `/opt/dokk/current`,
restarts `dokk-server`, polls `http://127.0.0.1:18080/health`, auto-rolls back to
the previous release on failure, prunes to keep 5 releases, and logs to
`/var/log/dokk/deploy.log`. It never prints secrets. Dry-run without root:

```sh
scripts/deploy/dokk-deploy.sh artifact.tar.gz <sha256> --dry-run
```

## Automated web deploy

Stable tags run `deploy-web` after `deploy-server`. The runner invokes:

```sh
sudo /usr/local/sbin/dokk-deploy-web <dokk-web-<v>.tar.gz> <sha256> --version <git-sha> --release <vX.Y.Z>
```

The helper verifies the checksum, extracts the static bundle to
`/srv/dokk/web/releases/<id>`, writes `dokk-version.json`, and atomically flips
`/srv/dokk/web/current`. It does not install Caddy or change `tailscale serve`.
Until those host settings exist, `:8443/` stays API-only.

Dry-run without root:

```sh
scripts/deploy/dokk-deploy-web.sh artifact.tar.gz <sha256> --version <git-sha> --release <vX.Y.Z> --dry-run
```

First-time host setup is one operator command (idempotent, sudo TTY):

```sh
sudo scripts/provision-linux-host.sh            # users, dirs, DB, units, sudoers, logrotate, env
sudo scripts/provision-linux-host.sh --dry-run  # preview only
```

Daily backups: `dokk-backup.timer` → `dokk-backup.service` →
`/usr/local/sbin/dokk-backup` (14 daily + 4 weekly dumps under
`/var/backups/dokk/`).

Migrations are embedded in the binary (`sqlx::migrate!`) and applied at boot;
there is no separate migrate step or binary. The service needs no writable
paths — all state lives in Postgres (pgvector).

## Checklist

> Prefer `sudo scripts/provision-linux-host.sh` (idempotent) on a fresh host; the
> manual steps below are the un-provisioned fallback. On a provisioned host the
> binary lives at `/opt/dokk/current/dokk-server` (release layout), not
> `/usr/local/bin/dokk-server`.

| # | Step | Command / check | Expected |
|---|---|---|---|
| 0 | Preconditions | Linux host with systemd, reachable Postgres 16 + pgvector, Tailscale up, `main` checked out at a gated commit | — |
| 1 | Build + install binary | `cargo build --release -p dokk-server` then `sudo install -m 0755 target/release/dokk-server /usr/local/bin/dokk-server` | — |
| 2 | Provision DB (once) | create role/db (`CREATE EXTENSION IF NOT EXISTS vector;` if the role cannot create extensions) | `pg_isready` ok |
| 3 | Pre-flight smoke (disposable DB) | `DOKK_DATABASE_URL=postgres://…/dokk_smoke DOKK_JWT_SECRET="$(openssl rand -base64 32)" DOKK_BIND=127.0.0.1:18081 ./scripts/server-smoke.sh` | `server-smoke: ALL PASSED` |
| 4 | Install env file | see below | `600 root:root` |
| 5 | Backup (P5.1/P5.2, before first boot) | see below | dump + schema snapshot non-empty |
| 6 | Install + enable unit | see below | `active (running)`, `listening` |
| 7 | Local probe | `curl -fsS http://127.0.0.1:18080/health` | `{"status":"ok"}` |
| 8 | Tailscale exposure | `sudo tailscale serve --bg --https=8443 http://127.0.0.1:18080`; `tailscale serve status` | `:8443` → `127.0.0.1:18080` |
| 9 | Verify auth + PKCE | see below, from another tailnet node | all checks pass |
| 10 | Switch over | `sudo systemctl disable --now open-webui` (keep code + data for rollback) | old service stopped |
| 11 | Repoint clients | `dokk --server https://<host>.<tailnet>.ts.net:8443 login` (PKCE; API keys do not work on realtime) | PKCE login succeeds |

### 4. Env file

```sh
sudo install -d -m 0711 -o root -g root /etc/dokk
sudo install -m 0600 -o root -g root deploy/dokk.env.example /etc/dokk/dokk.env
sudoedit /etc/dokk/dokk.env            # DOKK_DATABASE_URL, DOKK_JWT_SECRET (>=32 chars), providers
stat -c '%a %U:%G' /etc/dokk /etc/dokk/dokk.env  # 711 root:root, 600 root:root
```

`/etc/dokk` is `0711 root:root` (traverse-only): `dokk-server` runs as a
`DynamicUser` and stats `DOKK_ENV_FILE` at startup, so a `0700` directory makes
it refuse to start with "not accessible". Env files keep their own modes
(`0600` for `dokk.env`; `0640 root:gha-dokk` for the CI runner's `ci.env` on
rocket-server).

`DOKK_JWT_SECRET`: `openssl rand -base64 32`. systemd reads `EnvironmentFile`
as PID 1; the service runs as `DynamicUser` and never reads the file itself.
The unit pins `DOKK_ENV_FILE=/etc/dokk/dokk.env` for the server-side 0600 check.

`sudo scripts/bootstrap-secrets.sh` is idempotent: an existing `dokk.env` with
real values is kept as-is (operator edits preserved), and an existing
`/etc/dokk` directory is normalized to `0711 root:root` without touching its
files. On a host that already has a legacy env file with
`DOKK_DATABASE_URL`/`DOKK_JWT_SECRET` (rocket-server's `/etc/dokk/ci.env`), seed
the new file without rotating secrets:

```sh
sudo env DOKK_ENV_SEED_FILE=/etc/dokk/ci.env scripts/bootstrap-secrets.sh
# re-seed over an existing dokk.env that has the wrong values:
sudo env DOKK_ENV_SEED_FILE=/etc/dokk/ci.env DOKK_ENV_FORCE_SEED=1 scripts/bootstrap-secrets.sh
```

Note `sudo` resets the environment by default — pass `DOKK_ENV_SEED_FILE`/`DOKK_ENV_FORCE_SEED`
through `env` (as above) or `sudo -E`.

### 5. Backup

```sh
DOKK_DATABASE_URL=$(sudo sed -n 's/^DOKK_DATABASE_URL=//p' /etc/dokk/dokk.env)
sudo install -d -m 0750 /var/backups/dokk
# `dokk-deploy` and `dokk-backup` parse DOKK_DATABASE_URL and pass credentials via
# PGPASSWORD (never argv); PGDATABASE does NOT accept a URI. For a manual dump:
#   PGPASSWORD=<pw> pg_dump -h 127.0.0.1 -p 5432 -U dokk -d dokk -Fc -f <file>
# (e.g. run /usr/local/sbin/dokk-backup to produce the daily dump layout).
```

The dump includes the `_sqlx_migrations` journal. On a fresh DB the data dump is
empty; still record the snapshots.

### 6. Unit

```sh
sudo install -m 0644 deploy/dokk-server.service /etc/systemd/system/dokk-server.service
systemd-analyze verify /etc/systemd/system/dokk-server.service
sudo systemctl daemon-reload
sudo systemctl enable --now dokk-server
systemctl status dokk-server --no-pager
journalctl -u dokk-server -n 50 --no-pager
```

First boot applies pending migrations; a failed migration or config error exits
non-zero and the unit fails after `Restart=on-failure` retries.

### 9. Verify auth + PKCE

```sh
BASE=https://<host>.<tailnet>.ts.net:8443
JAR=$(mktemp) && chmod 600 "$JAR"

curl -fsS "$BASE/health"                                         # {"status":"ok"}
curl -fsS -X POST "$BASE/api/v1/auths/signup" -H 'Content-Type: application/json' \
  -d '{"email":"admin@example.com","name":"Admin","password":"CHANGE_ME_LONG_PW"}' | jq -e '.token'
TOKEN=$(curl -fsS -c "$JAR" -X POST "$BASE/api/v1/auths/signin" -H 'Content-Type: application/json' \
  -d '{"email":"admin@example.com","password":"CHANGE_ME_LONG_PW"}' | jq -r '.token')
curl -fsS "$BASE/api/v1/auths/me" -H "Authorization: Bearer $TOKEN" | jq -e '.email'

# PKCE: request -> authorize -> exchange -> refresh -> replay rejected
VERIFIER="dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"
CHALLENGE="E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
SID=$(curl -fsS -X POST "$BASE/api/v1/auths/sessions/requests" -H 'Content-Type: application/json' \
  -d "{\"name\":\"cutover\",\"redirect_uri\":\"http://127.0.0.1:9999/cb\",\"state\":\"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\",\"code_challenge\":\"$CHALLENGE\"}" | jq -r '.session_id')
LOC=$(curl -sS -o /dev/null -w '%{redirect_url}' -b "$JAR" -X POST \
  "$BASE/api/v1/auths/sessions/$SID/authorize" -d 'action=approve')
CODE=$(printf '%s' "$LOC" | sed -n 's/.*[?&]code=\([^&]*\).*/\1/p')
EXCH=$(curl -fsS -X POST "$BASE/api/v1/auths/sessions/exchange" -H 'Content-Type: application/json' \
  -d "{\"session_id\":\"$SID\",\"code\":\"$CODE\",\"code_verifier\":\"$VERIFIER\",\"redirect_uri\":\"http://127.0.0.1:9999/cb\"}")
printf '%s' "$EXCH" | jq -e '.token and .refresh_token'
REFRESH=$(printf '%s' "$EXCH" | jq -r '.refresh_token')
curl -fsS -X POST "$BASE/api/v1/auths/sessions/refresh" -H 'Content-Type: application/json' \
  -d "{\"refresh_token\":\"$REFRESH\"}" | jq -e '.token'
[ "$(curl -s -o /dev/null -w '%{http_code}' -X POST "$BASE/api/v1/auths/sessions/refresh" \
  -H 'Content-Type: application/json' -d "{\"refresh_token\":\"$REFRESH\"}")" = "401" ]
rm -f "$JAR"
```

The PKCE verifier/challenge pair is the public RFC 7636 test vector, not a
secret. Full assertion set (API keys, completions gate, open signup after the first admin):
`scripts/server-smoke.sh`.

Owned-server health is `{"status":"ok"}`, not Open WebUI's `{"status":true}`;
point probes at `/health` only (`/ready` is not implemented). For a staged
tailnet check before touching `:8443`, run tailscale serve on a spare port
(e.g. `--https=9443`) and verify there first.

## Rollback (P5.1)

Restore the backup and the old binary. Open WebUI's SQLite data is untouched
by the cutover; owned-Postgres migrations are forward-only, so never point an
older `dokk-server` at a newer schema.

```sh
sudo systemctl disable --now dokk-server
DOKK_DATABASE_URL=$(sudo sed -n 's/^DOKK_DATABASE_URL=//p' /etc/dokk/dokk.env)
# `dokk-deploy`/`dokk-backup` parse the URL into -h/-U/-d + PGPASSWORD; for a manual restore
# pass the same -h/-p/-U/-d flags with PGPASSWORD in the environment (no URI in PGDATABASE).
pg_restore --clean --if-exists -h 127.0.0.1 -U dokk -d dokk /var/backups/dokk/pre-cutover-<date>.dump
# (--clean restores the archived objects; if the owned DB was fresh at backup time, drop and recreate it instead)
sudo tailscale serve --bg --https=8443 http://127.0.0.1:8080
sudo systemctl start open-webui
curl -fsS https://<host>.<tailnet>.ts.net:8443/health             # {"status":true}
```

After cutover, expand/contract is mandatory for schema changes (P5.3).
