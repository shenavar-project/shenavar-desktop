#!/usr/bin/env python3
"""Finishes the update manifest a release carries, where the installed apps look for a newer version.

The repos are public, so the apps read the manifest straight from the latest published release
(`releases/latest/download/<file>`), without a token; publishing the draft is the gate. The release
workflow runs this and uploads what it writes. The phone's repo has its own copy, for `android`:

    update-manifest.py desktop latest.json VERSION SIGS URL
        writes latest.json from the folder SIGS of the draft's .sig files, one per installer, each
        installer being at URL/<its name>: version, notes, and every platform's signature and URL.
        Writes nothing and fails when an installer kind has no .sig, or a .sig isn't a known kind.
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


# An installer's name (without .sig) → the keys it is under. An installed copy looks up its own kind
# first, then {os}-{arch}: the AppImage on Linux, the MSI on Windows. The macOS build is universal.
def desktop_kinds(version: str) -> dict[str, list[str]]:
    v = version
    return {
        f"Shenavar_{v}_amd64.AppImage": ["linux-x86_64", "linux-x86_64-appimage"],
        f"Shenavar_{v}_amd64.deb": ["linux-x86_64-deb"],
        f"Shenavar-{v}-1.x86_64.rpm": ["linux-x86_64-rpm"],
        f"Shenavar_{v}_aarch64.AppImage": ["linux-aarch64", "linux-aarch64-appimage"],
        f"Shenavar_{v}_arm64.deb": ["linux-aarch64-deb"],
        f"Shenavar-{v}-1.aarch64.rpm": ["linux-aarch64-rpm"],
        f"Shenavar_{v}_x64_en-US.msi": ["windows-x86_64", "windows-x86_64-msi"],
        f"Shenavar_{v}_x64-setup.exe": ["windows-x86_64-nsis"],
        f"Shenavar_{v}_arm64_en-US.msi": ["windows-aarch64", "windows-aarch64-msi"],
        f"Shenavar_{v}_arm64-setup.exe": ["windows-aarch64-nsis"],
        "Shenavar_universal.app.tar.gz": ["darwin-aarch64", "darwin-aarch64-app",
                                          "darwin-x86_64", "darwin-x86_64-app"],
    }


def desktop(path: str, version: str, sigs: str, url: str) -> None:
    kinds = desktop_kinds(version)
    found = {f.removesuffix(".sig") for f in os.listdir(sigs) if f.endswith(".sig")}
    problems = [f"the release has no {name}.sig" for name in kinds if name not in found]
    problems += [f"{name}.sig is not a known installer" for name in sorted(found - set(kinds))]
    if problems:
        sys.exit("\n".join(f"::error::{p}" for p in problems))
    platforms = {}
    for name, keys in kinds.items():
        signature = open(os.path.join(sigs, name + ".sig"), encoding="utf-8").read()
        for key in keys:
            platforms[key] = {"signature": signature, "url": f"{url}/{name}"}
    write(path, {
        "version": version,
        "notes": changelog_section(version),
        "pub_date": now(),
        "platforms": platforms,
    })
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
        "pub_date": now(),
    })


def now() -> str:
    return dt.datetime.now(dt.timezone.utc).replace(microsecond=0).isoformat()


def write(path: str, value: dict) -> None:
    with open(path, "w", encoding="utf-8") as f:
        f.write(json.dumps(value, ensure_ascii=False, indent=2) + "\n")


def main() -> None:
    args = sys.argv[1:]
    if len(args) == 5 and args[0] == "desktop":
        desktop(*args[1:])
    elif len(args) == 5 and args[0] == "android":
        android(*args[1:])
    else:
        sys.exit(__doc__)


if __name__ == "__main__":
    main()
