# Dokk release procedure

> Automation plan: [`plans/release-ops-2026-12-30.md`](plans/release-ops-2026-12-30.md) (versioning gate, tag-driven `release.yml`, auto-deploy, service accounts, `dokk.pranav-suri.com`). This file stays the manual/local procedure.

Single version source: `[workspace.package] version` in the root `Cargo.toml`.
App bundles read the same version (`DOKK_VERSION` env passed by the release
script). All platform artifacts build **in parallel**, all gated by the full
test suite.

## Version and tag conventions

Dokk releases the **whole product** under one SemVer. There are no
per-component tags: the server, web app, CLI, FFI and both Apple apps are built
from the same commit, share the `[workspace.package]` version, and are only
compatible as that set (the HTTP contract is the compatibility boundary).

| Thing | Convention |
|---|---|
| Version source | `[workspace.package] version` in root `Cargo.toml`; `scripts/version.py` mirrors it to `web/package.json` (+ lock) and the Apple projects. Never edit one of those by hand. |
| Stable tag | annotated (preferably signed, `git tag -s`) `vMAJOR.MINOR.PATCH` on the `chore(release): vX.Y.Z` commit on `main`. Never moved or deleted once pushed. |
| Prerelease tag | `vX.Y.Z-rc.N` / `-beta.N` / `-alpha.N` (any tag containing `-`): built and published as a GitHub prerelease, never deployed. |
| Deploy to production | stable tags only, via the `deploy-server` and `deploy-web` jobs behind the GitHub `production` environment. |
| Tag creation | `make release-tag` (`scripts/release/tag.sh`): clean tree, on `main`, `HEAD == origin/main`, tag == version sources + changelog section with a section present, never reuses an existing local/remote tag. |
| Traceability | `manifest.json` records `version`, `git_sha`, `built_at`, gate, per-job status and the full asset list; `SHA256SUMS` covers every other asset in the release. |

**Naming.** Artifacts are `<component>-<version>[-<os>-<arch>][-<variant>].<ext>`,
lowercase, with `DokkMac`/`DokkiOS` reserved for the bundle names *inside* the
archives:

| Component | Artifacts |
|---|---|
| server | `dokk-server-<v>-linux-x86_64.tar.gz`, `dokk-server-<v>-macos-arm64` (raw executable) |
| CLI | `dokk-cli-<v>-linux-x86_64.tar.gz`, `dokk-cli-<v>-macos-arm64` (raw executable) |
| web | `dokk-web-<v>.tar.gz` (static SPA bundle, extract root = build output) |
| macOS app | `dokk-macos-<v>.app.zip` |
| iOS app (simulator build) | `dokk-ios-<v>-simulator.app.zip` |
| UniFFI bindings | `dokk-ffi-<v>.xcframework.zip` |
| release metadata | `manifest.json`, `SHA256SUMS` |

If a component ever needs an independent cadence, introduce
`<component>-vX.Y.Z` tags **and** a compatibility matrix in this file first —
until then a single `vX.Y.Z` tag is the rule.

## Cutting a release

1. **Version bump** (integrator, on `chore/release-v<X.Y.Z>` from fresh main):
   edit `[workspace.package] version`, move `CHANGELOG.md` `[Unreleased]`
   entries under `## [X.Y.Z] - <date>`, commit
   `chore(release): v<X.Y.Z>`, merge via the train.
2. **Build + test all platforms**: `make release`
   (runs `make check` first, then parallel jobs: CLI release binary + smoke,
   Swift release build + `swift test`, XCFramework, macOS `.app`, iOS sim
   `.app`). Output: `build/release/v<X.Y.Z>/` with artifacts, per-job logs,
   `manifest.json` (version, git SHA, gate result, job statuses), `SHA256SUMS`.
   Required jobs: cli, swift, ffi. App jobs report `pending` until Lane 1.5
   lands the bundle scripts, then become required.
3. **Tag**: `git tag -a v<X.Y.Z> -m "Dokk v<X.Y.Z>" && git push origin v<X.Y.Z>`
   (annotated tag on the release commit; never move a published tag).
4. **Record**: attach `manifest.json` + `SHA256SUMS` to the GitHub release
   (print the `gh release create` command for the user — `gh` needs a TTY).

## Rules

- A release is built only from a **clean, committed tree** — the script refuses
  otherwise. `--skip-gate` exists for debugging and is recorded in the manifest;
  never ship a skipped-gate artifact.
- Every wave exit ships a runnable artifact (plan §8): the wave's refreshed
  `.app` is built with `make release` and smoke-launched before the wave closes.
- Versioning is SemVer: 0.x while the port is in flight; bump minor per
  completed wave/milestone, patch for fixes. 1.0 = M4 exit + full coverage.
- Platform matrix grows with the native-everywhere scope (Windows/Linux/
  Android): each new platform adds one parallel job to `scripts/release.sh`
  and one required entry in the manifest — no procedure change.

## Tag-driven GitHub Actions (primary)

Pushing an annotated, SSH-signed `v*` tag on `main` runs `.github/workflows/release.yml` only:
verify the tag, reuse `ci.yml` with every job forced on, build Linux server/CLI and
the web bundle, publish the GitHub release, then deploy the server and the web UI
on a stable tag. The web job records the tailnet UI URL and
`/dokk-version.json` on the GitHub release.
Linux jobs prefer the self-hosted `dokk` runner and fall back to GitHub-hosted.
macOS artifacts build in the tag workflow only when a self-hosted Mac runner is
online; otherwise those jobs skip and the Mac remains the local fallback.
Cache keys and runner labels match CI; see [`docs/ci.md`](ci.md).

Release order:

1. Integrator branch `chore/release-vX.Y.Z` from fresh `main`.
2. `python3 scripts/version.py release X.Y.Z`, then commit `chore(release): vX.Y.Z`.
3. Merge that branch to `main`. `main` is pushed and `HEAD` equals `origin/main`.
4. On a clean tree, `make release` when this version needs Mac artifacts. The gate runs first. `--skip-gate` is never shipped.
5. `make release-tag` creates a signed annotated `vX.Y.Z` when a signing key is configured, then pushes it.
6. The tag workflow verifies the SSH signature and versions, builds, publishes, and deploys a stable tag. A tag containing `-` publishes and does not deploy.
7. Never move, delete, or reuse a published tag. Bump the version instead.

The operator approves the version bump, the tag, and the production deploy. An agent does not tag or deploy on its own. Ruleset `Release tags (v*)` restricts create, update, and delete of `v*` tags. `deploy-server` and `deploy-web` use the GitHub `production` environment. The first web deploy also needs Caddy on `127.0.0.1:8081` and `tailscale serve :8443` pointed at Caddy.

The Mac is for local gates, Apple and FFI builds, and incident fallback. It does not run production deploy or `dokk-deploy`, build the official Linux tarballs, run CI database jobs, or host `release.yml`. A Mac `make release-publish` does not replace the tag workflow's Linux and web assets, manifest, or checksums. Do not tag from a dirty tree, from a branch other than `main`, or while `HEAD` is not `origin/main`. Local `make check`, `make ffi`, `make app`, `make ios-sim`, and `make release` stay on the Mac until a Mac runner exists.

## Local Mac release (fallback)

While the self-hosted runner is backlogged/unavailable, or when Apple artifacts
are required, releases can still be built locally on the operator's Mac and
published with the same tag/version/changelog contract:

```sh
# 1. clean, gated main at the release commit
git switch main && git pull --ff-only

# 2. version + changelog (version.py syncs Cargo.toml, web/package.json(+lock), Apple projects)
python3 scripts/version.py release 0.2.0            # moves [Unreleased] under [0.2.0] - <date>
git add -A && git commit -m "chore(release): v0.2.0"
git push origin main

# 3. build every Mac-built artifact from the clean tree (gate runs first)
export DEVELOPER_DIR=/Applications/Xcode.app/Contents/Developer
make release            # → build/release/v0.2.0/ (artifacts, logs/, manifest.json, SHA256SUMS)
                        #   jobs: ffi (first), cli, server, swift, web, macapp, ios

# 4. annotated tag on the release commit, then publish
make release-tag        # verifies + creates annotated/signed v0.2.0 on clean main and pushes it
make release-publish    # gh release create/upload from build/release/v0.2.0 (or --dry-run via ARGS="--dry-run")
```

`make release` artifacts (macOS arm64): `dokk-cli-<v>-macos-arm64`,
`dokk-server-<v>-macos-arm64`, `dokk-macos-<v>.app.zip`,
`dokk-ios-<v>-simulator.app.zip`, `dokk-ffi-<v>.xcframework.zip`,
`dokk-web-<v>.tar.gz`, `manifest.json`, `SHA256SUMS`; per-job logs in `logs/`.
The Linux server + web artifacts for the hosted deployment are built on
rocket-server (`scripts/release/linux.sh` / `scripts/release/web.sh` build the
same inputs) because cross-compiling the Rust server from macOS is not wired.

The tag workflow is idempotent: if a release already exists it uploads the
CI-built assets with `--clobber` instead of failing; `deploy-server` and
`deploy-web` run on stable tags on the self-hosted `dokk-deploy` runner.
`:8443/` stays API-only until Caddy serves the deployed bundle.

Release management rules: SemVer 0.x, minor bump per milestone/wave, patch for
fixes; annotated tags only on `main`; never move a published tag; a release is
built from a clean tree and the gate log is recorded in `manifest.json`; the
live tailnet deployment is updated separately (build on host + `dokk-deploy`)
and verified with `curl /health` + the web smoke.

## Automation (2026-12-30)

- **Versioning**: `scripts/version.py {current,check,set,release,verify-tag,notes}`
  syncs `Cargo.toml`, `web/package.json` + `package-lock.json`, and Apple
  `project*.yml` + committed `project.pbxproj` files. `make version-check` is in
  `make check-linux`.
- **Cut a release**: `python3 scripts/version.py release X.Y.Z` (updates versions
  + moves CHANGELOG `[Unreleased]` under `## [X.Y.Z] - date`) → commit
  `chore(release): vX.Y.Z` → merge to `main` → `git tag -s vX.Y.Z` → push tag.
  `-beta.N` tags are marked prerelease.
- **Tag workflow** (`.github/workflows/release.yml`): verify tag == sources +
  changelog + tag is on main → full `ci.yml` gates (`force_all`) → build Linux
  server/CLI (`scripts/release/linux.sh`) and web (`scripts/release/web.sh`) →
  publish GitHub Release with `manifest.json` + `SHA256SUMS`
  (`scripts/release/manifest.py`) → `deploy-server` (stable tags only,
  `environment: production`).
- **Server deploy (R3)**: the `deploy-server` job runs the self-hosted
  `dokk-deploy` helper (`/usr/local/sbin/dokk-deploy`) which verifies the
  checksum, backs up, atomically swaps `/opt/dokk/current`, restarts, and
  health-checks with auto-rollback. See [`docs/ops-runbook.md`](ops-runbook.md)
  and [`deploy/README.md`](../deploy/README.md). Provisioning is one operator
  command: `sudo scripts/provision-linux-host.sh`.
- **Apple = local**: `make ffi` → open `apple/DokkApple.xcworkspace` → run
  `DokkMac` or `DokkiOS`; login uses browser PKCE and defaults to the tailnet
  server URL (`https://rocket-server.falcon-lydian.ts.net:8443`). `make app`,
  `make ios-sim`, and `make release` produce local artifacts. No hosted macOS
  runner / TestFlight / notarization automation yet (decisions D3–D5).
- **Access**: tailnet-only for now (`tailscale serve`); Cloudflare Tunnel +
  `dokk.pranav-suri.com` are the approved future public path.

## Credentials and key management (1Password)

No secret lives in the repository, workflow files, or logs. Everything is
provisioned from 1Password and referenced by item + field path.

| Credential | 1Password location | GitHub / host location | Who can read it |
|---|---|---|---|
| Release tag signing key (SSH ed25519) | vault `Developer`, item `ssh-github-macbook` (private key; used through the 1Password SSH agent) | registered on GitHub as an SSH signing key; GitHub shows tags/commits Verified | local `git tag -s` / `commit -S`; never leaves 1Password |
| Release signing public key + principal + repo | vault `Dokk-Release`, item `dokk-release` (`TAG_SIGNING_PUBLIC_KEY`, `TAG_SIGNING_PRINCIPAL`, `TAG_SIGNING_FINGERPRINT`, `GITHUB_REPOSITORY`) | — | read-only `dokk-release` service account |
| Release service account token | vault `Dokk`, item `dokk-release-service-account` | repo secret `RELEASE_OP_SERVICE_ACCOUNT_TOKEN` | Release workflow `verify` job only. Scope: `read_items` on `Dokk-Release` only; expires 90 days |
| Optional local publish PAT | vault `Dokk-Release`, item `dokk-release`, field `GITHUB_RELEASE_TOKEN` (fine-grained, repo `dokk_app` only, Contents RW + Metadata R, ≤90 days) | — | local `make release-publish` (reads via `op` when `GH_TOKEN` is unset); CI never uses a PAT |
| Runtime secrets (`DOKK_DATABASE_URL`, `DOKK_JWT_SECRET`, `DOKK_ENCRYPTION_KEY`, `DOKK_BIND`) | vault `Dokk`, item `rocket-server-dokk-server` | `/etc/dokk/dokk.env` on rocket-server (0600 root:root), written by `scripts/bootstrap-secrets.sh` / the deploy run | `dokk-server` service + root deploy helper |
| CI database/test secrets | vault `Dokk`, item `rocket-server-ci-runner` | repo secret `OP_SERVICE_ACCOUNT_TOKEN` (CI service account token in `Dokk/dokk-ci-service-account`) | CI workflow jobs that run DB tests |
| Per-user provider API keys | — (user-supplied at runtime) | `connections.key_ciphertext` in Postgres, AES-256-GCM under `DOKK_ENCRYPTION_KEY` | `dokk-server`; write-only over the API (`has_key`/`key_hint`) |

**GitHub tokens.** CI never uses a long-lived PAT: the Release workflow uses the
ephemeral `GITHUB_TOKEN` with `contents: write` only on the `publish` job.
Local publishing prefers the fine-grained PAT in 1Password and falls back to the
operator's `gh` login.

**Rotation.**
- *Release service account (90 days):* `op service-account create dokk-release --vault Dokk-Release:read_items --expires-in=2160h --raw`, store in `Dokk/dokk-release-service-account`, `gh secret set RELEASE_OP_SERVICE_ACCOUNT_TOKEN`, verify with the next tag, then delete the old account in the 1Password admin console.
- *Tag signing key:* create a new SSH key in 1Password, add its public key to GitHub (Settings → SSH and GPG keys → New SSH signing key), update `TAG_SIGNING_PUBLIC_KEY`/`TAG_SIGNING_PRINCIPAL`/`TAG_SIGNING_FINGERPRINT` in `Dokk-Release/dokk-release`, make and verify a test tag, then remove the old key from GitHub.
- *Local publish token (optional):* rotate the fine-grained PAT in GitHub and update `GITHUB_RELEASE_TOKEN` in `Dokk-Release/dokk-release`.
- *Runtime secrets:* rotate in 1Password + `/etc/dokk/dokk.env` and restart `dokk-server`. Rotating `DOKK_ENCRYPTION_KEY` makes existing per-user provider ciphertexts unreadable (there is no key-version wrapper) — users must re-enter their provider keys.
- *Provider keys:* per-user, write-only; a user rotates/clears their own key in Settings → Providers.

Repo settings that back this up: ruleset `Release tags (v*)` (only admins
create/update/delete `refs/tags/v*`), `production` environment (reviewers
require a paid plan; tag protection is the gate meanwhile), and SSH-signed
commits/tags verified by GitHub.

## Tag-triggered pipeline (`.github/workflows/release.yml`)

Pushing a `v*` tag runs, in order:

1. **verify** (self-hosted `linux` `dokk` runner): the tag name must be SemVer
   and match every version source (`scripts/version.py verify-tag`), include a
   matching CHANGELOG section, be **annotated** (`git cat-file -t` = `tag`),
   carry a valid **SSH signature from the Dokk release key** (public key +
   principal read from the release-only 1Password vault `Dokk-Release` via the
   read-only `dokk-release` service account, verified with
   `git verify-tag` + an allowed-signers file), and its commit must be an
   ancestor of `origin/main`. Verify does not run `make check-linux`; the called CI workflow does.
2. **build-linux** / **build-web**: Linux server + CLI tarballs and the static
   web bundle.
3. **publish** (self-hosted `linux` `dokk` runner — GitHub-hosted runners are
   unavailable on this account's billing — the **only** job with
   `contents: write`; needs `gh` on the runner host): downloads the built
   artifacts, **merges** any assets
   already attached to the release (e.g. from a local Mac `make release-publish`
   — `dokk-macos-*`, `dokk-ios-*`, `dokk-ffi-*` are carried forward,
   CI-built files win on clashes), regenerates `manifest.json` + `SHA256SUMS`
   over the complete asset set, uploads them with `--clobber`, and marks `-`
   tags as prereleases.
4. **deploy-server** then **deploy-web** (self-hosted `dokk-deploy` runner, stable tags only):
   `environment: production`, serialized by the job-level
   `concurrency: deploy-production` group; it downloads the Linux server
   tarball, verifies its SHA-256 against `SHA256SUMS`, runs the narrow-sudo
   `/usr/local/sbin/dokk-deploy` (backup → atomic swap → restart → health with
   automatic rollback), then re-checks `/health` and the unit. `deploy-web`
   verifies the web tarball, flips `/srv/dokk/web/current`, and records
   `https://rocket-server.falcon-lydian.ts.net:8443/` plus
   `/dokk-version.json` on the release. The UI is reachable on that tailnet
   URL only after Caddy is serving `/srv/dokk/web/current` and `:8443` points
   at Caddy. `https://dokk.pranav-suri.com` stays the deferred public URL.

Least privilege: the workflow token is read-only by default; `publish` and
`deploy-web` get `contents: write`; deploy jobs rely on NOPASSWD entries for
`/usr/local/sbin/dokk-deploy` and `/usr/local/sbin/dokk-deploy-web`; no secrets
live in workflow files (host env is seeded from 1Password).

Repository controls to keep configured (GitHub settings, not code):

- **Tag ruleset** on `refs/tags/v*`: only maintainers/admins create tags;
  updates and deletions blocked (no force-push, no re-tagging).
- **`production` environment**: required reviewers and deployment branch
  policies need a paid GitHub plan for private repositories (the API rejects
  them on this repo with HTTP 422). Until then the **tag ruleset is the
  release gate**: only repository admins can create `v*` tags, so a deploy can
  only be triggered by an authorized tag push. Add reviewers/branch policy in
  Settings → Environments when the plan allows.
- `main` accepts only fast-forward merges from feature branches; releases are
  tagged on `main` with `make release-tag`.

Configured on the repo: ruleset `Release tags (v*)` (id 30939225) — creation,
update and deletion restricted to repository admins. The local Mac path
(`make release` + `make release-publish`) stays as the
fallback that supplies macOS/iOS/FFI artifacts and works while CI runners are
backlogged; the tag workflow completes the same release with Linux/web assets
and the canonical merged manifest/checksums.
