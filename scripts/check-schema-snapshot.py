#!/usr/bin/env python3
"""Schema-drift gate: compare live Postgres schema to crates/dokk-server/schema.sql."""

from __future__ import annotations

import argparse
import difflib
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path
from urllib.parse import unquote, urlparse

REPO_ROOT = Path(__file__).resolve().parent.parent
SNAPSHOT = REPO_ROOT / "crates" / "dokk-server" / "schema.sql"
DEFAULT_DATABASE_URL = "postgres://dokk:dokk_dev_pw@localhost:5433/dokk"
PG_DUMP_FLAGS = ("--schema-only", "--no-owner", "--no-privileges")
# pg_dump >= 16.10 emits \restrict/\unrestrict with a random nonce; version and
# timestamp comment lines vary by client/environment. The SET preamble is client
# boilerplate, not schema — pg minors add/remove lines (e.g. transaction_timeout),
# so the whole block is noise. Strip all non-schema lines.
NOISE = (
    re.compile(r"^\\(?:un)?restrict\b.*$"),
    re.compile(r"^-- Dumped (?:from database|by pg_dump) version\b.*$"),
    re.compile(r"^-- (?:Started|Completed) on\b.*$"),
    re.compile(r"^SET \w.*;$"),
)


def fail(message: str) -> None:
    print(f"check-schema-snapshot: error: {message}", file=sys.stderr)
    sys.exit(1)


def normalize(raw: str) -> str:
    lines = raw.replace("\r\n", "\n").splitlines()
    kept = [line for line in lines if not any(p.match(line) for p in NOISE)]
    return re.sub(r"\n{3,}", "\n\n", "\n".join(kept).strip("\n") + "\n")


def dump_command(url: str) -> list[str]:
    if shutil.which("pg_dump"):
        return ["pg_dump", *PG_DUMP_FLAGS, "--dbname", url]
    # Dev Postgres runs in Docker; use the container's pg_dump when the host lacks a client.
    parsed = urlparse(url)
    if not shutil.which("docker") or parsed.hostname not in ("localhost", "127.0.0.1", "::1"):
        fail("pg_dump not found on PATH (install postgresql-client or point --database-url at the dev DB)")
    container = os.environ.get("DOKK_PG_CONTAINER", "dokk-dev-pg")
    cmd = ["docker", "exec"]
    if parsed.password:
        cmd += ["-e", f"PGPASSWORD={unquote(parsed.password)}"]
    cmd += [container, "pg_dump", *PG_DUMP_FLAGS]
    if parsed.username:
        cmd += ["-U", unquote(parsed.username)]
    database = unquote(parsed.path.lstrip("/"))
    if database:
        cmd += ["-d", database]
    return cmd


def live_schema(url: str) -> str:
    result = subprocess.run(dump_command(url), capture_output=True, text=True, check=False)
    if result.returncode != 0:
        fail(f"pg_dump failed (exit {result.returncode}): {result.stderr.strip()}")
    return normalize(result.stdout)


def main() -> None:
    parser = argparse.ArgumentParser(
        description="Diff the live Postgres schema against crates/dokk-server/schema.sql"
    )
    parser.add_argument(
        "--database-url",
        default=os.environ.get("DOKK_TEST_DATABASE_URL", DEFAULT_DATABASE_URL),
        help="Postgres connection URL (default: $DOKK_TEST_DATABASE_URL or the dev DB)",
    )
    parser.add_argument(
        "--update",
        action="store_true",
        help="rewrite the snapshot from the live database",
    )
    args = parser.parse_args()

    rel = SNAPSHOT.relative_to(REPO_ROOT).as_posix()
    live = live_schema(args.database_url)

    if args.update:
        SNAPSHOT.parent.mkdir(parents=True, exist_ok=True)
        SNAPSHOT.write_text(live, encoding="utf-8")
        print(f"check-schema-snapshot: wrote {rel}")
        return

    if not SNAPSHOT.is_file():
        fail(f"snapshot missing: {rel} (run `python3 scripts/check-schema-snapshot.py --update`)")

    on_disk = SNAPSHOT.read_text(encoding="utf-8")
    if on_disk != live:
        sys.stdout.writelines(
            difflib.unified_diff(
                on_disk.splitlines(keepends=True),
                live.splitlines(keepends=True),
                fromfile=rel,
                tofile="live database",
            )
        )
        print(
            f"check-schema-snapshot: error: schema drift detected; run "
            f"`python3 scripts/check-schema-snapshot.py --update` and commit {rel}",
            file=sys.stderr,
        )
        sys.exit(1)
    print(f"check-schema-snapshot: {rel} matches live schema")


if __name__ == "__main__":
    main()
