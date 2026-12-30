# Shenavar

[فارسی](README.fa.md)

A desktop companion for the Elm-o-Sanat attendance system (Windows, macOS, Linux). It reads your
punches and leaves and answers three questions: **when can I leave today**, **what is my balance this
period**, and **what needs fixing**. Persian, right to left, the Jalali calendar.

<p align="center">
  <img src="docs/screenshots/today.png" width="49%" alt="Today: when you can leave, and the day as a bar">
  <img src="docs/screenshots/calendar.png" width="49%" alt="The period's calendar, each day in its status color, and a day's details beside it">
</p>
<p align="center">
  <img src="docs/screenshots/balance.png" width="49%" alt="The calendar as bars: each day's hours, and what they do to the balance">
  <img src="docs/screenshots/problems.png" width="49%" alt="What needs fixing, beside the calendar, each with its fix">
</p>

Shenavar reads your data and sends only the requests the system itself offers (manual in/out, hourly,
daily and sick leave, overtime permit, telework missions), each one listed and confirmed by you first.
It never registers a punch on its own.

- **Today:** when you can leave with no deficit, the day as a bar from arrival to leaving, what
  your times mean, and a noted arrival and departure while the device's punch hasn't reached the system.
  Also from the tray, and as a small widget window.
- **Calendar, balance, problems:** as cells, a table or bars, per period (the Jalali month or the system's 21st-to-20th pay period),
  every number traceable to its terms, with the catch-up a day needs to end at zero.
- **Requests:** send manual in/out, leaves and missions from the app, see their status, get a notification
  when the system approves or rejects them. Never sent twice.
- **And:** a simulator, a guide, Excel export and import, notifications with a punch-clock sound, 18 looks (one of them see-through),
  the phone's QR sign-in, updates that install themselves, a problem report in one zip.

There is a phone app too: **[Shenavar for Android and iPhone](https://github.com/shenavar-project/shenavar-mobile)**,
the same figures from the same core.

## Compatible Elm-o-Sanat versions

Shenavar is not made by or affiliated with Elm-o-Sanat. It talks to the system the way its own web pages do:

| System | Version | What works |
|---|---|---|
| The new system (web app with a JSON API, usually at `es.…`) | 3.0 (build code 0.5, published 1405/05/26) | everything: reading, and filing manual punches, leaves and telework missions |
| The old site (ASP.NET WebForms) | 1400.0.1.3 | reading; requests are built but not yet tried on a real server |

Another version may answer differently; if something reads wrong, «گزارش مشکل» (top of every page) makes a
report. Both systems answer only on their organization's network; away from it Shenavar shows what it last read.

## Install

From [Releases](https://github.com/shenavar-project/shenavar-desktop/releases/latest):

| | File | Notes |
|---|---|---|
| Windows | `_x64-setup.exe` or `.msi`; `_portable.zip` without installing. ARM: the `_arm64` files | needs WebView2 (built into Windows 11) |
| macOS | `.dmg` (Apple Silicon and Intel) | not notarized: open it once, then System Settings → Privacy & Security → «Open Anyway» |
| Linux | `.deb`, `.rpm` or `.AppImage` (`amd64` / `x86_64`; ARM: `arm64` / `aarch64`) | |

The first run asks for the system's address, then your personnel number and password. The password stays
in the OS keyring; nothing leaves your computer except to that address. Installed copies update
themselves: «درباره» → «بررسی به‌روزرسانی», or a pill at the window's foot when a version is out.

## How it is built

```
core/          the core, a git submodule (shenavar-project/shenavar-core): the rules, both adapters, the mock
               server, the cache and AppCore, which the phone app runs too. Its CLAUDE.md has every rule
app/           the Tauri app: the window, the commands, the tray, notifications, the updater
ui/            the Leptos (WASM) frontend, shown only inside the app window
crates/sound/  the notification sounds, played by each OS's own player
crates/webshot/  a picture of the window for problem reports (per OS)
docs/          the updater, signing, the release secrets, the UI notes, specs
```

Rust end to end: the UI is Leptos compiled to WebAssembly, shown by Tauri in the OS's own web view; it
reads everything through the app's commands and never calls the network. `core/` holds what both apps
share; [shenavar-core](https://github.com/shenavar-project/shenavar-core) says how it talks to each system.

## Developing

```sh
git clone --recurse-submodules https://github.com/shenavar-project/shenavar-desktop.git
# or, after a plain clone:
git submodule update --init
```

Git 2.42 or later (the repos use SHA-256 object names), a recent stable Rust (edition 2024), the Tauri CLI, Trunk and the wasm target (`make tools`), and on
Ubuntu/Debian Tauri's packages (`make deps-linux`). `make help` lists the tasks:

```sh
make ci          # format, clippy (the UI for wasm too), tests, then the core's checks
make mock        # the core's fake server on 127.0.0.1:8787: personas punctual late early missing telework multi leaves, password demo
make dev         # the app in a native window, against the mock (start `make mock` first)
make build       # the installers for this OS, in target/release/bundle
```

A release build starts with the address its build names (`SHENAVAR_DEFAULT_SERVER`; without one, setup
asks) and keeps its data in the platform's folders (`~/.config/shenavar`, `~/.local/share/shenavar` on
Linux), or, with `portable.txt` beside the exe (the Windows portable zip), in `data/` next to it. Debug
builds keep theirs in `target/dev-data` and use the mock's clock (19 Mehr 1405 14:12) while the server is
local; override with `SHENAVAR_DATA_DIR` and `SHENAVAR_NOW` (`system`, or `"1405/07/19 14:12"`). If the
window stays blank on Linux, try `WEBKIT_DISABLE_DMABUF_RENDERER=1`.

A change to the core is made in `core/` (its own repo, its own `make ci`), committed there, then recorded
here with `git add core`.

### Releases

There is no CI on every push: run `make ci` locally. `.github/workflows/release.yml` runs the same checks
first, then builds Windows (.msi, .exe, a portable .zip), macOS (universal .dmg) and Linux (.deb, .rpm,
.AppImage), Windows and Linux each for x64 and ARM64, into a draft GitHub release:

```sh
# bump [workspace.package] version in Cargo.toml and the CHANGELOG heading, commit, then
make tag                  # tags v<version> on a clean tree
git push origin v0.7.0    # CI builds and drafts the release; review and publish it on GitHub
```

Publishing the draft is what installed copies see ([docs/updates.md](docs/updates.md)). The secrets:
[docs/release-secrets.md](docs/release-secrets.md).

## Privacy

- Passwords, cookies and tokens are never written to the cache, the config, the logs or the fixtures.
- Logging out is complete: the username, the stored password, the session and the whole attendance cache
  are removed from the computer. The next login syncs everything back from the server.
- A problem report is a zip on your computer (a picture of the window, your note, the logs with passwords
  and cookies taken out) that you send yourself; Shenavar sends nothing by itself.
