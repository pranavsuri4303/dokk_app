#!/usr/bin/env bash
# Dokk release builder — all platform artifacts in parallel, every one gated.
# Usage: scripts/release.sh [--skip-gate]
# Output: build/release/v<version>/ with artifacts, logs/, manifest.json,
# SHA256SUMS. Version comes from [workspace.package] in Cargo.toml (single
# source). Procedure + tagging: docs/release.md.
# build_* functions are invoked indirectly via `job <name> <fn>` (SC2329).
# ShellCheck 0.9 reports the same unreachable bodies as SC2317.
# shellcheck disable=SC2329,SC2317
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
if [[ -f "$HOME/.cargo/env" ]]; then
  # shellcheck source=/dev/null
  source "$HOME/.cargo/env"
fi

skip_gate=0
[[ "${1:-}" == "--skip-gate" ]] && skip_gate=1

version="$(python3 -c "
import re, pathlib
t = pathlib.Path('Cargo.toml').read_text()
print(re.search(r'\[workspace\.package\][^\[]*?version = \"([^\"]+)\"', t, re.S).group(1))
")"
sha="$(git rev-parse --short HEAD)"
out="$(pwd)/build/release/v$version"
mkdir -p "$out/logs"

if [[ -n "$(git status --porcelain)" ]]; then
  echo "release: working tree not clean — commit or stash first" >&2
  exit 1
fi

# Deterministic gate first (P7): the full test suite gates every artifact.
if [[ $skip_gate -eq 0 ]]; then
  echo "release: running make check (all artifacts share this gate)"
  make check > "$out/logs/gate.log" 2>&1 || {
    echo "release: GATE FAILED — see $out/logs/gate.log" >&2; exit 1; }
else
  echo "release: WARNING — gate skipped (--skip-gate); manifest records it"
fi

# --- parallel platform jobs -------------------------------------------------
# Each job writes its own log and a status file. Cargo invocations serialize
# naturally on the target-dir lock; Swift builds run alongside them.
pids=(); names=()
job() { # job <name> <script...>
  local name="$1"; shift
  # Pre-create as fail: a job SIGKILL'd before its guard still counts as failed.
  echo fail > "$out/logs/$name.status"
  ( "$@" > "$out/logs/$name.log" 2>&1 \
      && echo ok > "$out/logs/$name.status" \
      || echo fail > "$out/logs/$name.status" ) &
  pids+=($!); names+=("$name")
  echo "release: started $name"
}

build_cli() {
  cargo build --release -p dokk-cli
  local bin; bin="$(cargo metadata --no-deps --format-version 1 \
    | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')/release/dokk"
  "$bin" --help > /dev/null   # artifact smoke
  cp "$bin" "$out/dokk-cli-$version-macos-arm64"
}

build_server() {
  cargo build --release -p dokk-server
  local bin; bin="$(cargo metadata --no-deps --format-version 1 \
    | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')/release/dokk-server"
  [[ -x "$bin" ]] || { echo "missing server binary at $bin"; return 2; }
  cp "$bin" "$out/dokk-server-$version-macos-arm64"
}

build_web() {
  ( cd web && npm ci && npm run build )
  tar -czf "$out/dokk-web-$version.tar.gz" -C web build
}

build_swift() {
  # Subshell: cwd changes must not leak into the job wrapper's status writes.
  ( cd apple && swift build -c release && swift test )
}

build_ffi() {
  ./scripts/build-xcframework.sh
  ditto -c -k --keepParent apple/Binaries/DokkCore.xcframework \
    "$out/dokk-ffi-$version.xcframework.zip"
}

build_macapp() {
  if [[ -x scripts/bundle-mac-app.sh ]]; then
    DOKK_VERSION="$version" ./scripts/bundle-mac-app.sh
    ditto -c -k --keepParent build/DokkMac.app "$out/dokk-macos-$version.app.zip"
  else
    echo "pending: bundle-mac-app.sh lands in Lane 1.5"; return 2
  fi
}

build_ios() {
  if [[ -x scripts/bundle-ios-sim.sh ]]; then
    DOKK_VERSION="$version" ./scripts/bundle-ios-sim.sh
    ditto -c -k --keepParent build/DokkiOS-sim.app "$out/dokk-ios-$version-simulator.app.zip"
  else
    echo "pending: bundle-ios-sim.sh lands in Lane 1.5"; return 2
  fi
}

# FFI artifacts are a prerequisite for the Swift jobs (apple/Binaries +
# apple/Bindings are gitignored and consumed by `swift build`), so build them
# first and only then fan out the independent artifact jobs.
echo "release: building FFI xcframework (prerequisite for Swift artifacts)"
echo fail > "$out/logs/ffi.status"
( build_ffi > "$out/logs/ffi.log" 2>&1 && echo ok > "$out/logs/ffi.status" \
    || echo fail > "$out/logs/ffi.status" )
echo "release: ffi: $(cat "$out/logs/ffi.status")"

# Export job functions + vars for subshells (they inherit by fork, not exec).
job cli    build_cli
job server build_server
job swift  build_swift
job web    build_web
job macapp build_macapp
job ios    build_ios

for pid in "${pids[@]}"; do wait "$pid" || true; done

# --- manifest + checksums ----------------------------------------------------
rc=0
python3 - "$out" "$version" "$sha" "$skip_gate" <<'EOF' || rc=$?
import json, pathlib, sys, datetime
out, version, sha, skip = pathlib.Path(sys.argv[1]), sys.argv[2], sys.argv[3], sys.argv[4] == "1"
jobs = {}
required = {"cli", "server", "swift", "ffi", "web", "macapp"}
failed = []
for s in sorted(out.glob("logs/*.status")):
    name = s.stem
    status = s.read_text().strip()
    jobs[name] = "ok" if status == "ok" else ("pending" if name in ("macapp", "ios") and status == "fail" and "pending:" in (out / "logs" / f"{name}.log").read_text() else "fail")
    if jobs[name] == "fail" and name in required:
        failed.append(name)
manifest = {
    "version": version, "git_sha": sha,
    "built_at": datetime.datetime.now(datetime.timezone.utc).isoformat(),
    "gate": "skipped" if skip else "make check green",
    "jobs": jobs,
    "artifacts": sorted(p.name for p in out.iterdir() if p.is_file() and p.name not in ("manifest.json", "SHA256SUMS")),
}
(out / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
print(json.dumps(manifest, indent=2))
sys.exit(1 if failed else 0)
EOF

if command -v shasum > /dev/null; then
  ( cd "$out" && find . -maxdepth 1 -type f ! -name 'SHA256SUMS*' ! -name manifest.json \
      -exec shasum -a 256 {} + > SHA256SUMS.tmp && mv SHA256SUMS.tmp SHA256SUMS )
fi

if [[ $rc -eq 0 ]]; then
  echo "release: v$version artifacts in $out (pending jobs are pre-Lane-1.5, see manifest)"
else
  echo "release: FAILED jobs — see $out/logs/" >&2
fi
exit $rc