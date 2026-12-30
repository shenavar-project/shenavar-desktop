# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

# Shenavar (شناور) — attendance companion for Elm-o-Sanat

Desktop app (Windows, macOS, Linux) that reads punches and leaves from the
Elm-o-Sanat attendance system and answers: when can I leave today, what is my
monthly balance, and what needs fixing. UI is Persian, RTL, Jalali calendar,
Liquid Glass style. The full spec lives in the design doc; this file and `core/CLAUDE.md` are the
working contract for code. Where they disagree with it, they win for code; flag the conflict.

- Design doc (Persian, Claude Docs): https://claude.ai/artifact/6a6Rtq8TFudzewtPpNEKMn
- Screen designs (the redesign's boards, built on the desktop since 1405/10/07): https://claude.ai/artifact/SBS9JcNiiU9Q55VgvdBmar
  (the first 14 artboards: https://claude.ai/artifact/47Wytx9TF8h5QFGamgonU6). The mockups' numbers are illustrative;
  `rules` is the source of truth.

What the user decided about the interface, its building blocks and its traps: `ui/CLAUDE.md`.

## Stack

Dependencies are in `Cargo.toml`. Conventions: `thiserror` in libraries, `anyhow` only in binaries; table tests
+ `proptest` for rules.
## The core is a submodule

The rules, the adapters, the mock, the cache and `AppCore` live in `shenavar-project/shenavar-core`, checked out here
as `core/` (a git submodule; split off 1405/09/22, asked: "can we separate the core and use with git submodule?").
**`core/CLAUDE.md` is the source of truth for every attendance rule, the product rules in effect and the hard rules**;
`core/docs/decisions.md` is the dated log behind them (read a feature's entries before changing it, add new ones there);
read it before changing what a screen says or counts. This file adds only what is particular to the desktop.

- Clone with `git clone --recurse-submodules`, or `git submodule update --init` after a plain clone.
- A change to the core is made and committed in `core/` (its own repo, its own `make ci`), then the new commit
  is recorded here (`git add core`). The phone app has the same submodule; keep `mobile-ffi`'s methods in step
  with `app/src/commands.rs`, and add DTO fields rather than renaming them.
- The workspace here is `app`, `ui`, `crates/sound`, `crates/webshot`; the core's crates come in as path
  dependencies (`exclude = ["core"]` keeps Cargo from taking them for members). `make ci` runs the core's too.

## Workspace layout

```
core/          the submodule: rules, adapters, mock, cache, AppCore, fixtures, policy.toml (its CLAUDE.md)
crates/
  sound/       the notification sounds (punch clock, scripts/make-punch-sound.py; the secret room's others,
               scripts/make-retro-sounds.py; a user's file, converted to WAV by symphonia), played by each OS's own player
  webshot/     PNG of the native webview (WebKitGTK / WebView2 / WKWebView) for problem reports;
               crate versions pinned to Tauri's, cross-checked with `make lint`
app/           Tauri app: commands (versioned DTOs), tray, notifications, updater
ui/            Leptos frontend; runs only in the app window, data only via Tauri commands (`ui/src/api.rs`)
docs/updates.md        the updater: `latest.json` on the latest published release (the repo is public)
docs/signing.md        Windows signing; docs/release-secrets.md: every release secret of both apps
scripts/update-manifest.py  finishes the draft release's `latest.json` (notes, macOS keys) in the release workflow
```

Builds that carry a value from the environment (`option_env!`, never in the source, so the public repo names no
server): `SHENAVAR_DEFAULT_SERVER`, the address a first run starts with (`app/src/main.rs`; without it setup
asks), and the core's `SHENAVAR_REPORT_EMAIL`. The release workflow passes them from
secrets of the same names (secrets, not variables: a public repo's logs show variables).

The phone app (Flutter, iPhone and Android, the iOS Liquid Glass artboards) is a separate repo,
`shenavar-mobile` (`git@github.com:shenavar-project/shenavar-mobile.git`; this one is `shenavar-project/shenavar-desktop`), checked
out beside this one (`../shenavar-mobile`; split off 1405/09/17). Its own CLAUDE.md is its working contract.
All three repos use git's SHA-256 object format (converted 1405/09/18): GitHub Actions needs `actions/checkout`
v6.0.3 or later (`@v7`).

Dependency direction: `ui → app → core (app-core → {sync, rules, io} → {provider, store, secrets} → domain)`.
The UI never calls HTTP.

## Texts

Every text the window and the tray show is in the core's catalog, `core/text/*.toml` (a file per screen, and
`common.toml`), as the `text` crate: `text::today::TITLE`, `text::today::headline::leave_at(clock(at))`, and a struct of
named fields for a text with two or more placeholders. The phone reads the same file. Change a text there (in the
core, then record it here), never in the code: every screen, the tray and the notifications have moved (1405/09/30–1405/10/01), and
`ui/tests/no_persian.rs` fails on a Persian literal in `ui/src` or `app/src` (month and weekday names aside). Spec: `core/docs/superpowers/specs/2026-12-21-text-catalog-design.md`.

## Hard rules (the desktop's; the core's are in core/CLAUDE.md and hold here too)

- Every user-visible change gets a line in `CHANGELOG.md` (Persian, under «نسخه بعد», in the group it belongs to; the app
  shows it on the «تغییرات» screen and in the update's window). A thing that moved is «کجا بود ← کجاست» under «جابه‌جا شد»,
  written against the last released version. On release, rename that heading to the version and date.
- Requests leave only from the confirm dialog (`ui/src/send.rs`), which lists each request and the server it goes
  to. Never from the poll loop, the tray or a notification.

## Build order

Steps 1–7 (rules, store, mock + adapter, shell and screens, Excel export, real-server alignment) are done; status
lives in `TODO.md`. Excel import is built too (see the 1405/08/13 entry in `core/docs/decisions.md`), and the updater (1405/09/18, `docs/updates.md`).
Still to build: encrypted backup. Windows
signing is wired in CI with a self-signed certificate in the repo secrets (`CN=Shenavar, O=Shenavar Project`, made
1405/09/22 to replace one that named a company, asked: "use anything else"; `docs/signing.md`); macOS
stays ad-hoc signed. The same `.pfx` signs the phone's Android APK (asked 1405/09/21, "for signing, use the desktop
keys for mobile too"): Android needs that exact certificate for good, so renewing the Windows one never touches the
phone's secrets.
Every release secret of both repos, how to make and set it: `docs/release-secrets.md`.

## Commands

- `make help` (all tasks), `make ci` (fmt, clippy incl. the wasm UI, tests, contract vs mock). There is no CI on
  push: run it before committing. The release workflow runs the same checks before it builds
- `make mock` (the core's mock in sim mode on 127.0.0.1:8787; `make -C core help` for the rest: replay, es-replay, contract)
- `cd app && cargo tauri dev` (native window, never a browser; debug data in `target/dev-data`)
- Releases: bump the workspace version and the core's to the same (`core/Cargo.toml`, committed and pushed in the core
  first: the window reads its version from the core's `StatusDto`; a test checks), set `ui::tour::NEWS_FOR` to it with that version's slides (or empty `NEWS`; a test
  fails once the version passes it), `make tag`, push the tag; `.github/workflows/release.yml` checks, then builds
  Windows/macOS/Linux installers into a draft GitHub release (the tag must match the version)
