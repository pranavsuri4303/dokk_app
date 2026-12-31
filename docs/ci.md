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
| CI and release Linux jobs | `[self-hosted, linux, dokk]` when that runner is `online`; otherwise `ubuntu-latest` | Prefer the user's Linux machine. Hosted is the fallback. One runner process runs one job, so extra processes with the same labels are what let independent jobs overlap. |
| CI Postgres on self-hosted | same `dokk` runner | Host Postgres plus `OP_SERVICE_ACCOUNT_TOKEN` for 1Password DB URLs. |
| CI Postgres on hosted fallback | `ubuntu-latest` + ephemeral `pgvector/pgvector:pg16` | Hosted runners cannot reach the tailnet CI databases. The job generates a disposable password, masks it, and never prints the URL. |
| Apple CI (`swift-lint`, gallery build) | `[self-hosted, macOS]` (or `macos`) when online | These builds need macOS. If no Mac runner is online, the Apple job is skipped and a notice job succeeds. |
| Release macOS server/CLI (and FFI when Xcode is present) | same Mac runner when online | Skips cleanly otherwise; publish still ships Linux and web artifacts. |
| `deploy-server` | `[self-hosted, linux, dokk-deploy]` | Narrow sudoers helper on the production host. This job queues on that runner; it does not fall back to GitHub-hosted. |

If the runner probe cannot list runners (HTTP error or missing token), Linux
jobs stay on the self-hosted `dokk` labels rather than guessing hosted.

If the hosted probe job itself cannot start (billing / spending limit), it is
allowed to fail and Linux jobs still run on `[self-hosted, linux, dokk]`.
Hosted fallback needs working GitHub-hosted minutes.

## Parallel Linux lanes

Run 52895398214 showed every Linux job on the single `rocket-server` process
(`self-hosted`, `linux`, `dokk`). Web, smoke, and the restore drill stayed
queued while Server DB ran because that process was busy. Path classification
already lets those jobs start independently. They still need a free runner
process.

Register additional runner processes on the same Linux machine, same user, same
labels, each with its own directory. `scripts/ci-runner-lanes.sh` prints the
layout. Four processes match the host's four CPUs. Do not add another GitHub
account for this.

`server-db` and `migrations` share `dokk_ci`, so those two jobs use one
concurrency group. Smoke and the restore drill each keep their own database and
concurrency group. Separate workflow runs also pick distinct smoke and drill
ports.

Until a second `dokk` process is online, independent jobs still queue on the
one process.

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
| Actions secrets `OP_SERVICE_ACCOUNT_TOKEN`, `RELEASE_OP_SERVICE_ACCOUNT_TOKEN` | The only GitHub secrets. CI reads vault `Dokk` item `rocket-server-ci-runner` through the CI service account. Release reads vault `Dokk-Release` through the `dokk-release` service account. Values are never printed. |
| `production` environment | `deploy-server` |
| List self-hosted runners | Probe job. `GITHUB_TOKEN` may receive HTTP 403; the probe then keeps the self-hosted Linux labels. A token with repository Administration read would make online/offline fallback accurate. |
