#!/usr/bin/env python3
"""Dokk version tooling — single source is Cargo.toml [workspace.package].version.

Subcommands:
  current                 print the current version
  check                   fail if any version source drifts from Cargo.toml
  set X.Y.Z [--build N]   update every version source (+ optional Apple build number)
  release X.Y.Z           set + move CHANGELOG [Unreleased] under the new version
  verify-tag vX.Y.Z       check tag == sources and a changelog section exists
  notes vX.Y.Z            print the changelog section for a tag (release notes)
"""
from __future__ import annotations

import argparse
import datetime
import json
import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
SEMVER_RE = re.compile(
    r"^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?$"
)
TAG_RE = re.compile(
    r"^v(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)(?:-[0-9A-Za-z.-]+)?$"
)

CARGO = ROOT / "Cargo.toml"
PKG = ROOT / "web" / "package.json"
LOCK = ROOT / "web" / "package-lock.json"
CHANGELOG = ROOT / "CHANGELOG.md"
APPLE_YML = [ROOT / "apple" / "project.yml", ROOT / "apple" / "project-ios.yml"]
APPLE_PBX = [
    ROOT / "apple" / "DokkMac.xcodeproj" / "project.pbxproj",
    ROOT / "apple" / "DokkiOS.xcodeproj" / "project.pbxproj",
]

MARKETING_YML = re.compile(r'(MARKETING_VERSION:\s*")[^"]+(")')
BUILD_YML = re.compile(r'(CURRENT_PROJECT_VERSION:\s*")[^"]+(")')
MARKETING_PBX = re.compile(r"(MARKETING_VERSION = )[^;]+(;)")
BUILD_PBX = re.compile(r"(CURRENT_PROJECT_VERSION = )[^;]+(;)")
CARGO_VERSION = re.compile(
    r'(\[workspace\.package\][^\[]*?version\s*=\s*")[^"]+(")', re.S
)


def fail(message: str) -> "NoReturn":
    print(f"version: {message}", file=sys.stderr)
    sys.exit(1)


def cargo_current() -> str:
    match = CARGO_VERSION.search(CARGO.read_text())
    if not match:
        fail("Cargo.toml has no [workspace.package] version")
    return re.search(r'version\s*=\s*"([^"]+)"', match.group(0)).group(1)


def apple_yml_version(path: pathlib.Path) -> str:
    values = MARKETING_YML.findall(path.read_text())
    if len(values) != 1:
        fail(f"{path.relative_to(ROOT)}: expected one MARKETING_VERSION")
    return re.search(r'MARKETING_VERSION:\s*"([^"]+)"', path.read_text()).group(1)


def apple_pbx_version(path: pathlib.Path) -> str:
    values = set(re.findall(r"MARKETING_VERSION = ([^;]+);", path.read_text()))
    if len(values) != 1:
        fail(f"{path.relative_to(ROOT)}: expected one MARKETING_VERSION ({values})")
    return values.pop().strip()


def read_versions() -> dict[str, str]:
    versions: dict[str, str] = {
        "Cargo.toml": cargo_current(),
        "web/package.json": json.loads(PKG.read_text())["version"],
        "web/package-lock.json": json.loads(LOCK.read_text())["version"],
    }
    for path in APPLE_YML:
        versions[path.relative_to(ROOT).as_posix()] = apple_yml_version(path)
    for path in APPLE_PBX:
        if path.is_file():
            versions[path.relative_to(ROOT).as_posix()] = apple_pbx_version(path)
    return versions


def write_versions(version: str, build: int | None) -> None:
    text = CARGO.read_text()
    CARGO.write_text(
        CARGO_VERSION.sub(lambda m: m.group(1) + version + m.group(2), text, count=1)
    )

    for path in (PKG, LOCK):
        data = json.loads(path.read_text())
        data["version"] = version
        if path is LOCK:
            data.setdefault("packages", {}).setdefault("", {})["version"] = version
        path.write_text(json.dumps(data, indent=2, ensure_ascii=False) + "\n")

    for path in APPLE_YML:
        text = MARKETING_YML.sub(
            lambda m: m.group(1) + version + m.group(2), path.read_text()
        )
        if build is not None:
            text = BUILD_YML.sub(lambda m: m.group(1) + str(build) + m.group(2), text)
        path.write_text(text)

    for path in APPLE_PBX:
        if not path.is_file():
            continue
        text = MARKETING_PBX.sub(
            lambda m: m.group(1) + version + m.group(2), path.read_text()
        )
        if build is not None:
            text = BUILD_PBX.sub(
                lambda m: m.group(1) + str(build) + m.group(2), text
            )
        path.write_text(text)


def changelog_section(version: str) -> str | None:
    text = CHANGELOG.read_text()
    marker = f"## [{version}]"
    start = text.find(marker)
    if start < 0:
        return None
    body_start = text.find("\n", start) + 1
    next_heading = text.find("\n## [", body_start)
    body = text[body_start:] if next_heading < 0 else text[body_start:next_heading]
    return body.strip()


def cmd_current(_args: argparse.Namespace) -> None:
    print(cargo_current())


def cmd_check(_args: argparse.Namespace) -> None:
    versions = read_versions()
    expected = cargo_current()
    drift = {name: value for name, value in versions.items() if value != expected}
    for name, value in versions.items():
        print(f"version: {name}: {value}")
    if drift:
        fail(
            "version drift — run `python3 scripts/version.py set "
            f"{expected}`: {drift}"
        )
    if not re.search(r"^## \[Unreleased\]", CHANGELOG.read_text(), re.M):
        fail("CHANGELOG.md has no ## [Unreleased] section")
    print(f"version: OK — {expected} across {len(versions)} sources")


def cmd_set(args: argparse.Namespace) -> None:
    version = args.version
    if not SEMVER_RE.match(version):
        fail(f"invalid SemVer version: {version}")
    write_versions(version, args.build)
    print(f"version: set {version} across {len(read_versions())} sources")


def cmd_release(args: argparse.Namespace) -> None:
    version = args.version
    if not SEMVER_RE.match(version):
        fail(f"invalid SemVer version: {version}")
    if changelog_section(version) is not None:
        fail(f"CHANGELOG.md already has a section for {version}")
    text = CHANGELOG.read_text()
    unreleased = re.search(
        r"^## \[Unreleased\]\s*\n(.*?)(?=^## \[)", text, re.M | re.S
    )
    if not unreleased or not unreleased.group(1).strip():
        fail("CHANGELOG.md [Unreleased] is empty — nothing to release")
    date = args.date or datetime.date.today().isoformat()
    text = text.replace(
        "## [Unreleased]",
        f"## [Unreleased]\n\n## [{version}] - {date}",
        1,
    )
    write_versions(version, args.build)
    CHANGELOG.write_text(text)
    print(f"version: released {version} ({date}); next steps:")
    print(f"  git add -A && git commit -m 'chore(release): v{version}'")
    print("  merge to main, then: git tag -s v" + version + " -m 'Dokk v" + version + "'")
    print(f"  git push origin v{version}")


def cmd_verify_tag(args: argparse.Namespace) -> None:
    tag = args.tag
    if not TAG_RE.match(tag):
        fail(f"invalid release tag: {tag} (expected vX.Y.Z[-pre])")
    version = tag[1:]
    versions = read_versions()
    drift = {name: value for name, value in versions.items() if value != version}
    if drift:
        fail(f"tag {tag} does not match version sources: {drift}")
    if not changelog_section(version):
        fail(f"CHANGELOG.md has no ## [{version}] section for tag {tag}")
    print(f"version: tag {tag} matches sources and changelog")


def cmd_notes(args: argparse.Namespace) -> None:
    tag = args.tag
    version = tag[1:] if tag.startswith("v") else tag
    body = changelog_section(version)
    if not body:
        fail(f"CHANGELOG.md has no ## [{version}] section")
    print(body)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    sub = parser.add_subparsers(dest="command", required=True)

    sub.add_parser("current").set_defaults(func=cmd_current)
    sub.add_parser("check").set_defaults(func=cmd_check)

    p_set = sub.add_parser("set")
    p_set.add_argument("version")
    p_set.add_argument("--build", type=int)
    p_set.set_defaults(func=cmd_set)

    p_release = sub.add_parser("release")
    p_release.add_argument("version")
    p_release.add_argument("--date")
    p_release.add_argument("--build", type=int)
    p_release.set_defaults(func=cmd_release)

    p_tag = sub.add_parser("verify-tag")
    p_tag.add_argument("tag")
    p_tag.set_defaults(func=cmd_verify_tag)

    p_notes = sub.add_parser("notes")
    p_notes.add_argument("tag")
    p_notes.set_defaults(func=cmd_notes)

    args = parser.parse_args()
    args.func(args)


if __name__ == "__main__":
    main()
