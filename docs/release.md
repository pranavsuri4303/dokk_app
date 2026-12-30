# Dokk release procedure

> Automation plan: [`plans/release-ops-2026-12-30.md`](plans/release-ops-2026-12-30.md) (versioning gate, tag-driven `release.yml`, auto-deploy, service accounts, `dokk.pranav-suri.com`). This file stays the manual/local procedure.

Single version source: `[workspace.package] version` in the root `Cargo.toml`.
App bundles read the same version (`DOKK_VERSION` env passed by the release
script). All platform artifacts build **in parallel**, all gated by the full
test suite.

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
## Local Mac release (current path, 2026-12-31)

GitHub-hosted release workflows run on the self-hosted runner; while that
runner is backlogged/unavailable (e.g. GitHub Actions incidents), releases are
built locally on the operator's Mac and published with the same tag/version/
changelog contract:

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
git tag -a v0.2.0 -m "Dokk v0.2.0" && git push origin v0.2.0
make release-publish    # gh release create/upload from build/release/v0.2.0 (or --dry-run via ARGS="--dry-run")
```

`make release` artifacts (macOS arm64): `dokk-<v>-macos-arm64` (CLI),
`dokk-server-<v>-macos-arm64`, `DokkMac-<v>.app.zip`,
`DokkiOS-<v>-sim.app.zip`, `DokkCore-<v>.xcframework.zip`,
`dokk-web-<v>.tar.gz`, `manifest.json`, `SHA256SUMS`; per-job logs in `logs/`.
The Linux server + web artifacts for the hosted deployment are built on
rocket-server (`scripts/release/linux.sh` / `scripts/release/web.sh` build the
same inputs) because cross-compiling the Rust server from macOS is not wired.

The tag workflow (`.github/workflows/release.yml`) remains the automated path
and is idempotent: if a release already exists it uploads the CI-built assets
with `--clobber` instead of failing; `deploy-server` runs on stable tags once
the self-hosted `dokk-deploy` runner is healthy.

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
  changelog + tag is on main + `make check-linux` → build Linux server/CLI
  (`scripts/release/linux.sh`) and web (`scripts/release/web.sh`) → publish
  GitHub Release with `manifest.json` + `SHA256SUMS`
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
