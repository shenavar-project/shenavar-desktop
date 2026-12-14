#!/usr/bin/env python3
"""Finishes the update manifest a release carries, where the installed apps look for a newer version.

The repos are public, so the apps read the manifest straight from the latest published release
(`releases/latest/download/<file>`), without a token; publishing the draft is the gate. The release
workflow downloads the draft's file, runs this, and uploads it back. Same file in both app repos:

    update-manifest.py desktop latest.json VERSION
        tauri-action's latest.json: the version, the CHANGELOG section as the notes, a universal macOS
        build listed for both chips, and a warning for each installer kind the file doesn't name.
    update-manifest.py android android.json VERSION APK URL
        writes android.json for the APK: version, notes, its download URL, SHA-256 and size.

Reads CHANGELOG.md from the current folder. Prints no secret; needs none.
"""

from __future__ import annotations

import datetime as dt
import hashlib
import json
import os
import re
import sys


def changelog_section(version: str) -> str:
    """The version's section of CHANGELOG.md, as the app's «تغییرات» shows it."""
    text = open("CHANGELOG.md", encoding="utf-8").read().splitlines()
    out, on = [], False
    for line in text:
        if re.match(rf"^## {re.escape(version)}( |$)", line):
            on = True
            continue
        if on and line.startswith("## "):
            break
        if on:
            out.append(line)
    notes = "\n".join(out).strip()
    if not notes:
        sys.exit(f"::error::CHANGELOG.md has no «## {version}» section")
    return notes


def desktop(path: str, version: str) -> None:
    latest = json.load(open(path, encoding="utf-8"))
    platforms = latest.setdefault("platforms", {})
    # A universal macOS build serves both chips.
    universal = next((v for k, v in platforms.items() if k.startswith("darwin-universal")), None)
    for key in ("darwin-aarch64", "darwin-x86_64"):
        if universal and key not in platforms:
            platforms[key] = dict(universal)
    # What each installed kind looks up first; a missing one falls back to {os}-{arch}, which is the
    # AppImage on Linux (a .deb install then can't update itself) or the MSI on Windows.
    for key in ("windows-x86_64-nsis", "windows-x86_64-msi", "windows-aarch64-nsis",
                "windows-aarch64-msi", "linux-x86_64-appimage", "linux-x86_64-deb", "linux-x86_64-rpm",
                "linux-aarch64-appimage", "linux-aarch64-deb", "linux-aarch64-rpm", "darwin-aarch64",
                "darwin-x86_64"):
        if key not in platforms:
            print(f"::warning::latest.json has no {key}: copies installed that way won't update themselves")
    latest["version"] = version
    latest["notes"] = changelog_section(version)
    write(path, latest)
    print("platforms:", ", ".join(sorted(platforms)))


def android(path: str, version: str, apk: str, url: str) -> None:
    data = open(apk, "rb").read()
    write(path, {
        "version": version,
        "notes": changelog_section(version),
        "name": os.path.basename(apk),
        "url": url,
        "sha256": hashlib.sha256(data).hexdigest(),
        "size": len(data),
        "pub_date": dt.datetime.now(dt.timezone.utc).replace(microsecond=0).isoformat(),
    })


def write(path: str, value: dict) -> None:
    with open(path, "w", encoding="utf-8") as f:
        f.write(json.dumps(value, ensure_ascii=False, indent=2) + "\n")


def main() -> None:
    args = sys.argv[1:]
    if len(args) == 3 and args[0] == "desktop":
        desktop(args[1], args[2])
    elif len(args) == 5 and args[0] == "android":
        android(*args[1:])
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
