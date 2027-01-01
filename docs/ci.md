# CI and CD

GitHub Actions owns checks, tag builds, publish, and production deploy. The Mac is a
local fallback for incidents and for Apple artifacts when no macOS runner is
online.

## Triggers

`ci.yml` starts one run per commit:

| Event | When it runs |
|---|---|
| `pull_request` | Every pull request. This is the CI path for a branch that has an open PR. |
| `push` to `main` | After merge, so `main` stays covered. Tag pushes do not start this workflow. |
| `workflow_dispatch` | Manual run on the selected ref. |
| `workflow_call` | `release.yml` reuses this workflow with `force_all: true`. |

`ci-cache-maint.yml` runs daily at 03:17 UTC and on `workflow_dispatch`. It
reports runner disk usage and cleans stale Cargo caches on
`[self-hosted, linux, dokk]`.

A push to a branch that also has an open pull request used to start both a `push` run and a `pull_request` run. Concurrency was keyed by `github.event_name`, so those two runs did not cancel each other. Push is now limited to `main`. Feature-branch commits get CI from the pull request.

A branch with no open pull request does not get GitHub Actions CI until a pull request is opened. That is the tradeoff for never starting two runs for the same commit. `workflow_dispatch` can still run that branch by hand.

Concurrency is keyed by workflow plus pull request number or ref. A newer run on the same pull request or on `main` cancels the older one. `workflow_call` stays in its own group, so a release verify keeps running if a dispatch or a `main` push starts.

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
| `deploy-server`, `deploy-web` | `[self-hosted, linux, dokk-deploy]` | Narrow sudoers helpers on the production host. These jobs queue on that runner; they do not fall back to GitHub-hosted. |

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

`server-db` uses `dokk_ci`. Migrations use `dokk_ci_migrate`, so those jobs no
longer share one database. Smoke and the restore drill each keep their own
database and concurrency group. Separate workflow runs also pick distinct smoke
and drill ports.

Until a second `dokk` process is online, independent jobs still queue on the
one process.

## Path classification

`scripts/ci-classify.sh` maps a `main` push diff to job flags. Docs-only
Markdown skips compile jobs. Apple-only diffs set `apple`. Workflow, Makefile,
or `scripts/` changes run every job. A pull request runs the full merge set.
`workflow_dispatch`, `workflow_call` with `force_all`, and an empty diff fail
closed to the full set. Release reuses `ci.yml` with `force_all: true`. Tags
do not start `ci.yml`; `release.yml` is the tag path.

## Waterfall

Cheap gates run first: `make check-linux-fast` (fmt, contract, secrets,
ratchets, shellcheck, agents). Web, deny, WASM, citations, and the Apple-skip
notice wait until cheap finishes so those short jobs do not occupy the Linux
runners first. After cheap, a `dokk-server` binary job builds and uploads
`dokk-server-dev`. Clippy, nextest, and doctests then run in the workspace
job. Migrations, smoke, and the restore drill start after the binary upload
and overlap nextest. They reuse the uploaded binary. Server DB tests start
after workspace nextest and still run `cargo test -p dokk-server` with
Postgres.

The migrations job no longer runs `cargo test -p dokk-server`. Server DB
already runs that suite, including the migration smoke test. Migrations boots
the built server on `dokk_ci_migrate`, then runs `make schema-check` and
`make migration-safety-check`. Citation checks stay in the citations job,
which initializes `vendor`. `make check-linux` still runs `citations-check`
locally; without `vendor` that command skips, so CI does not treat the skip
as the citation gate.

## Caches

Cargo registry/git: `${{ runner.os }}-cargo-registry-${{ hashFiles('**/Cargo.lock') }}`
with restore-key `${{ runner.os }}-cargo-registry-`. A self-hosted run that is
the only user of `target-dev`, `target-wasm`, or `target-release` builds in
that warm cache in place. An overlapping run seeds a private directory under
`/srv/gha-dokk/ci-cache/runs/<run-id>/` so the two runs do not share one Cargo
lock, unless that copy would leave less than max(10 GiB, 10% of the volume)
free on the runner disk. In that case the overlapping run waits, then builds
in the warm cache. The same free-space margin applies before a promote copy.
Later jobs in the overlapping run reuse the private directory. Promote
copies that directory back onto the warm cache only when no other run is
still using it and the copy fits. A final job drops this run's cache claim
and deletes its private directory so the next run can reuse the warm cache
in place, including after a failed job. A cancelled run may skip that final
job; the next cache select removes orphaned private directories and leftover
`target-<kind>.promote.*` staging directories. Each shared kind is capped at
15 GiB: when a kind exceeds that cap and no other run holds it, the warm
cache for that kind is wiped so the next build starts clean. `ci-cache-maint.yml`
reports runner disk usage and runs the same cleanup. `git clean` does not
delete the host cache. cargo-deny advisory DBs use a separate lockfile key.
npm uses `web/package-lock.json`. Playwright browsers key on the same lockfile.

## Permissions this workflow needs

| Scope | Used for |
|---|---|
| `contents: read` | checkout, CI, release verify/build |
| `contents: write` | publish job (GitHub Release assets) and `deploy-web` (versioned UI URL on the release notes) |
| Actions secrets `OP_SERVICE_ACCOUNT_TOKEN`, `RELEASE_OP_SERVICE_ACCOUNT_TOKEN` | The only GitHub secrets. CI reads vault `Dokk` item `rocket-server-ci-runner` through the CI service account. Release reads vault `Dokk-Release` through the `dokk-release` service account. Values are never printed. |
| `production` environment | `deploy-server`, `deploy-web` |
| List self-hosted runners | Probe job. `GITHUB_TOKEN` may receive HTTP 403; the probe then keeps the self-hosted Linux labels. A token with repository Administration read would make online/offline fallback accurate. |
