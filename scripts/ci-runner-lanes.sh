#!/usr/bin/env bash
# Describe extra GitHub Actions runner processes on the existing Linux host.
# Each process uses its own directory and the labels self-hosted, linux, dokk.
# This script never registers a runner and never prints tokens.
# Usage:
#   ./scripts/ci-runner-lanes.sh
#   ./scripts/ci-runner-lanes.sh --self-test
set -euo pipefail

lanes="${DOKK_CI_RUNNER_LANES:-4}"

if [[ "${1:-}" == "--self-test" ]]; then
  [[ "$lanes" =~ ^[1-9][0-9]*$ ]]
  echo "ci-runner-lanes: self-test ok"
  exit 0
fi

if [[ ! "$lanes" =~ ^[1-9][0-9]*$ ]]; then
  echo "ci-runner-lanes: DOKK_CI_RUNNER_LANES must be a positive integer" >&2
  exit 1
fi

cat <<EOF
ci-runner-lanes: register ${lanes} runner processes on this Linux machine.
Keep the existing process. Add the rest as the same gha-dokk user.
Each process needs its own install directory, for example:
  /srv/gha-dokk/runner
  /srv/gha-dokk/runner-2
  /srv/gha-dokk/runner-3
  /srv/gha-dokk/runner-4
Configure every process with labels: self-hosted,linux,dokk
Use a fresh registration token from the repository runner settings.
Pass the token only to config.sh on the host. Do not paste it into chat,
workflow files, or shell history that gets committed.
Install one systemd unit per directory, then confirm the processes are online.
Jobs that share dokk_ci, dokk_smoke, or dokk_drill stay serialized by the
workflow. Independent jobs can run together once more than one process is online.
EOF
