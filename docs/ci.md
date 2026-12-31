# CI and CD

GitHub Actions owns checks, tag builds, publish, and server deploy. The Mac is a
local fallback for incidents and for Apple artifacts when no macOS runner is
online.

## Runners

A probe job on `ubuntu-latest` lists repository runners. Later Linux jobs then
prefer the user's machine when it is available.

| Job | Runner | Why |
|---|---|---|
| Runner probe | `ubuntu-latest` | Must start even when the Linux self-hosted runner is offline, so fallback can be chosen. |
| CI and release Linux jobs | `[self-hosted, linux, dokk]` when that runner is `online`; otherwise `ubuntu-latest` | Prefer the user's Linux machine. Hosted is the fallback. |
| CI Postgres on self-hosted | same `dokk` runner | Host Postgres plus `OP_SERVICE_ACCOUNT_TOKEN` for 1Password DB URLs. |
| CI Postgres on hosted fallback | `ubuntu-latest` + ephemeral `pgvector/pgvector:pg16` | Hosted runners cannot reach the tailnet CI databases. Disposable URLs stay in the job environment and are never printed. |
| Apple CI (`swift-lint`, gallery build) | `[self-hosted, macOS]` (or `macos`) when online | These builds need macOS. If no Mac runner is online, the Apple job is skipped and a notice job succeeds. |
| Release macOS server/CLI (and FFI when Xcode is present) | same Mac runner when online | Skips cleanly otherwise; publish still ships Linux and web artifacts. |
| `deploy-server` | `[self-hosted, linux, dokk-deploy]` | Narrow sudoers helper on the production host. This job queues on that runner; it does not fall back to GitHub-hosted. |

If the runner probe cannot list runners (HTTP error or missing token), Linux
jobs stay on the self-hosted `dokk` labels rather than guessing hosted.

If the hosted probe job itself cannot start (billing / spending limit), it is
allowed to fail and Linux jobs still run on `[self-hosted, linux, dokk]`.
Hosted fallback needs working GitHub-hosted minutes.

## Path classification

`scripts/ci-classify.sh` maps the PR/push diff to job flags. Docs-only Markdown
skips compile jobs. Apple-only diffs set `apple`. Workflow, Makefile, or
`scripts/` changes run every job. `workflow_dispatch`, `workflow_call` with
`force_all`, and an empty diff fail closed to the full set. Release reuses
`ci.yml` with `force_all: true`.

## Caches

Cargo registry/git: `${{ runner.os }}-cargo-registry-${{ hashFiles('**/Cargo.lock') }}`
with restore-key `${{ runner.os }}-cargo-registry-`. `target/` is not cached
(unbounded). cargo-deny advisory DBs use a separate lockfile key. npm uses
`web/package-lock.json`. Playwright browsers key on the same lockfile.

## Permissions this workflow needs

| Scope | Used for |
|---|---|
| `contents: read` | checkout, CI, release verify/build |
| `contents: write` | publish job only (GitHub Release assets) |
| Actions secrets `OP_SERVICE_ACCOUNT_TOKEN`, `RELEASE_OP_SERVICE_ACCOUNT_TOKEN` | 1Password reads; never printed |
| `production` environment | `deploy-server` |
| List self-hosted runners | Probe job. `GITHUB_TOKEN` may receive HTTP 403; the probe then keeps the self-hosted Linux labels. A token with repository Administration read would make online/offline fallback accurate. |
