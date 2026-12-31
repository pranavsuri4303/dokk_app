#!/usr/bin/env bash
# Choose CI runners: prefer the online self-hosted Linux `dokk` runner, else
# GitHub-hosted ubuntu-latest. macOS jobs run only when a self-hosted Mac
# runner is online. Never prints tokens or the raw runners API body.
# Usage:
#   ./scripts/ci-pick-runners.sh              # GITHUB_OUTPUT lines
#   ./scripts/ci-pick-runners.sh --self-test
set -euo pipefail

linux_self='["self-hosted","linux","dokk"]'
linux_hosted='"ubuntu-latest"'
macos_self='["self-hosted","macOS"]'

emit() {
  printf 'linux_json=%s\n' "$1"
  printf 'self_hosted=%s\n' "$2"
  printf 'macos_available=%s\n' "$3"
  printf 'macos_json=%s\n' "$4"
}

labels_of() {
  python3 -c '
import json, sys
runner = json.loads(sys.argv[1])
print(" ".join(lbl.get("name", "") for lbl in runner.get("labels") or []))
' "$1"
}

has_label() {
  local labels=" $1 " want="$2"
  [[ "$labels" == *" $want "* ]]
}

pick_from_json() {
  local payload="$1"
  local linux_online=false
  local linux_lanes=0
  local macos_online=false
  local macos_labels="$macos_self"
  local count i runner status labels

  count="$(python3 -c 'import json,sys; print(len(json.loads(sys.argv[1]).get("runners") or []))' "$payload")"
  i=0
  while [[ "$i" -lt "$count" ]]; do
    runner="$(python3 -c 'import json,sys; print(json.dumps(json.loads(sys.argv[1])["runners"][int(sys.argv[2])]))' "$payload" "$i")"
    status="$(python3 -c 'import json,sys; print(json.loads(sys.argv[1]).get("status") or "")' "$runner")"
    labels="$(labels_of "$runner")"
    if [[ "$status" == "online" ]]; then
      if has_label "$labels" "self-hosted" && has_label "$labels" "linux" && has_label "$labels" "dokk"; then
        linux_online=true
        linux_lanes=$((linux_lanes + 1))
      fi
      if has_label "$labels" "self-hosted" && { has_label "$labels" "macOS" || has_label "$labels" "macos"; }; then
        macos_online=true
        if has_label "$labels" "macOS"; then
          macos_labels='["self-hosted","macOS"]'
        else
          macos_labels='["self-hosted","macos"]'
        fi
      fi
    fi
    i=$((i + 1))
  done

  if [[ "$linux_online" == true ]]; then
    emit "$linux_self" true "$macos_online" "$macos_labels"
    printf 'linux_lanes=%s\n' "$linux_lanes"
    if [[ "$linux_lanes" -lt 2 ]]; then
      echo "ci-pick-runners: one dokk Linux runner is online; independent jobs will queue on that process" >&2
    fi
  else
    emit "$linux_hosted" false "$macos_online" "$macos_labels"
    printf 'linux_lanes=0\n'
  fi
}

self_test() {
  local out
  out="$(pick_from_json '{"runners":[{"status":"online","labels":[{"name":"self-hosted"},{"name":"linux"},{"name":"dokk"}]}]}')"
  grep -qx 'self_hosted=true' <<< "$out"
  grep -qx 'linux_json=\["self-hosted","linux","dokk"\]' <<< "$out"
  grep -qx 'linux_lanes=1' <<< "$out"
  grep -qx 'macos_available=false' <<< "$out"

  out="$(pick_from_json '{"runners":[{"status":"offline","labels":[{"name":"self-hosted"},{"name":"linux"},{"name":"dokk"}]}]}')"
  grep -qx 'self_hosted=false' <<< "$out"
  grep -qx 'linux_json="ubuntu-latest"' <<< "$out"

  out="$(pick_from_json '{"runners":[{"status":"online","labels":[{"name":"self-hosted"},{"name":"macOS"}]}]}')"
  grep -qx 'self_hosted=false' <<< "$out"
  grep -qx 'macos_available=true' <<< "$out"
  grep -qx 'linux_json="ubuntu-latest"' <<< "$out"

  out="$(pick_from_json '{"runners":[]}')"
  grep -qx 'self_hosted=false' <<< "$out"
  grep -qx 'macos_available=false' <<< "$out"

  echo "ci-pick-runners: self-test ok"
}

if [[ "${1:-}" == "--self-test" ]]; then
  self_test
  exit 0
fi

if [[ -n "${CI_PICK_RUNNERS_JSON:-}" ]]; then
  pick_from_json "$CI_PICK_RUNNERS_JSON"
  exit 0
fi

token="${GH_TOKEN:-${GITHUB_TOKEN:-}}"
repo="${GITHUB_REPOSITORY:-}"
api="${GITHUB_API_URL:-https://api.github.com}"

if [[ -z "$token" || -z "$repo" ]]; then
  echo "ci-pick-runners: no token or repo; preferring self-hosted Linux" >&2
  emit "$linux_self" true false "$macos_self"
  exit 0
fi

tmp="$(mktemp)"
trap 'rm -f "$tmp"' EXIT
code="$(curl -sS -o "$tmp" -w '%{http_code}' \
  -H "Authorization: Bearer ${token}" \
  -H "Accept: application/vnd.github+json" \
  -H "X-GitHub-Api-Version: 2022-11-28" \
  "${api}/repos/${repo}/actions/runners?per_page=100" || true)"

if [[ "$code" != "200" ]]; then
  echo "ci-pick-runners: runner probe HTTP ${code}; preferring self-hosted Linux" >&2
  emit "$linux_self" true false "$macos_self"
  exit 0
fi

pick_from_json "$(cat "$tmp")"
