#!/usr/bin/env python3
"""Write manifest.json + SHA256SUMS for a release output directory."""
from __future__ import annotations

import argparse
import datetime
import hashlib
import json
import pathlib


def sha256(path: pathlib.Path) -> str:
    digest = hashlib.sha256()
    with path.open("rb") as handle:
        for chunk in iter(lambda: handle.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--out", required=True)
    parser.add_argument("--version", required=True)
    parser.add_argument("--sha", required=True)
    parser.add_argument("--gate", default="unknown")
    parser.add_argument("--run-url", default="")
    args = parser.parse_args()

    out = pathlib.Path(args.out)
    files = sorted(
        p
        for p in out.iterdir()
        if p.is_file() and p.name not in ("manifest.json", "SHA256SUMS")
    )
    checksums = {p.name: sha256(p) for p in files}
    (out / "SHA256SUMS").write_text(
        "".join(f"{checksums[name]}  {name}\n" for name in checksums)
    )
    manifest = {
        "version": args.version,
        "git_sha": args.sha,
        "built_at": datetime.datetime.now(datetime.timezone.utc).isoformat(),
        "gate": args.gate,
        "run_url": args.run_url or None,
        "artifacts": sorted(checksums),
        "checksums": checksums,
    }
    (out / "manifest.json").write_text(json.dumps(manifest, indent=2) + "\n")
    print(json.dumps(manifest, indent=2))


if __name__ == "__main__":
    main()
