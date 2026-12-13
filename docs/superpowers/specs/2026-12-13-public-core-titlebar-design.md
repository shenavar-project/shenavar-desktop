# Going public: the core as a submodule, no employer names, screenshots, the title bar, iOS in releases (1405/09/22)

Asked on 1405/09/22, in this order:

- "Can we separate the core and use with git submodule?" Answers: create `shenavar-project/shenavar-core` on GitHub now;
  commit the phone's open work first; the rules move to the core's CLAUDE.md.
- "In the desktop version, the header title bar, add two options, one is the default that OS handles it, the other
  one is the shenavar provides, fix that too."
- Making the repos public: nothing may name the employer or its servers, only Elm-o-Sanat; the READMEs get
  screenshots, as other repositories have. Answers: fresh history (the old one kept private, never pushed
  public); the server is a build-time default; the real captures are anonymized; commits carry the GitHub noreply
  address.
- "In the github, add ios output build in releases too, people sign it and install it on their phone."

Nothing is released, tagged or made public here. The desktop and phone repos are not force-pushed without asking.

## 1. The title bar: a setting with two choices

Today it is an experiment (`exp::TITLEBAR`, localStorage), the window is created undecorated on Linux and Windows,
and the page turns the decorations on once it has loaded.

- **Setting.** Settings → «ظاهر» → «نوار عنوان»: «سیستم» (the default: the OS draws it) or «شناور» (ours). Kept in
  `config.toml` (`title_bar = "system" | "shenavar"`), because the window has to be made with it before the page
  exists. The experiment goes; a saved `exp-shenavar-titlebar` = on is moved over once.
- **Startup.** The window is created decorated (as the OS wants), hidden. Rust reads `title_bar` and, for «شناور»,
  takes the decorations off before it is first shown. No page involvement, so a slow or broken page never leaves a
  window without a bar.
- **Switching.** The command sets the decorations at once, and saves the choice. On macOS «سیستم» is the plain
  visible title bar and «شناور» is the overlay with the traffic lights over our bar (`set_title_bar_style`).
- **Our bar.** One drag path (Tauri's `data-tauri-drag-region`, which also maximizes on double-click), not a second
  `startDragging` on mousedown. Whatever else running it on this machine (Hyprland, Wayland) shows broken gets fixed
  here and noted.

## 2. Nothing names the employer

- **Server.** The source names no server. A build reads `SHENAVAR_DEFAULT_SERVER` (Rust `option_env!`, Dart
  `--dart-define`; the workflows take it from the repository variable of that name). Without it a fresh install asks
  for the address with an empty field. The old system is no longer recognized by its name: an address that doesn't
  say `es.`/`eslic.` is asked, as an IP or the mock already is.
- **Defaults.** `diagnostics_email` defaults to empty (also build-time: `SHENAVAR_REPORT_EMAIL`); the mail app
  then opens with no recipient.
- **Fixtures.** Every captured answer (`fixtures/elmosanat-*`) is rewritten by one script with one table: real
  hosts → `es.example.com`, `eslic.example.com`, `eos.example.com`; names, personnel numbers, employee ids, emails,
  phone numbers, national ids and birthdays → made-up ones, the same everywhere so the tests' cross-references
  hold. A last grep for every real value in the table must find nothing.
- **Words.** Docs, CLAUDE.md, README, CHANGELOG and comments say "Elm-o-Sanat", "the new system", "the old system".
  Testers are not named by their personnel numbers.
- **Not changed, flagged:** the code-signing certificate's subject names the employer. It signs the Windows builds and
  the Android APK, and CLAUDE.md says never to replace it (a new key means Android users reinstall once). The `.crt`
  leaves the repo; the key itself is the user's decision.

## 3. The core as its own repo

- **What moves.** `domain dto rules provider provider-elmosanat provider-es mock-elmosanat store sync secrets io
  pair app-core mobile-ffi dev-api`, `fixtures/`, `policy.toml`, the systems' notes (`docs/elmosanat-*`,
  `docs/config.md`) and their scripts (`with-mock.sh`, `es-schema.py`, `office-check.py`), in the same layout, so
  `../../fixtures` and `../../../policy.toml` still resolve. The desktop keeps `app`, `ui`, `crates/sound`,
  `crates/webshot`.
- **The core repo.** Its own workspace (`[workspace.package]` version 0.6.0, the shared dependencies, the `mobile`
  profile), its own lock, a Makefile (`ci`: fmt, clippy, tests), CLAUDE.md with every attendance rule and server
  finding (moved from the desktop's), README, and a manual-only CI workflow (the user's rule: no tests on every
  commit).
- **The desktop.** `core/` is a submodule (`../shenavar-core.git`, relative, so HTTPS and SSH clones both work).
  The workspace excludes `core` and reaches its crates by path; `make ci` runs the core's checks too; `release.yml`
  fetches the submodule with a read-only deploy key while the core is private (`CORE_REPO_SSH_KEY`), anonymously
  once it is public.
- **The phone.** `core/` is a submodule too; it replaces `core.ref` and the checkout of the whole desktop repo.
  `SHENAVAR` defaults to `core`; `make licenses`, `core-ios.sh` and the workflows follow.

## 4. Screenshots

Each README opens with screenshots of the demo (made-up personas, «نسخه نمایشی»): the phone's from the emulator
(Today, calendar, تراز, requests, the widgets, dark), the desktop's from its window on this machine. In
`docs/screenshots/`, sized for a README.

## 5. iOS in the releases

The unsigned `.ipa` (its entitlements under an ad-hoc signature, made for Sideloadly or AltStore, which sign it with
the user's own Apple ID) is attached to the draft release as `Shenavar_<version>_ios_unsigned.ipa`, with a line on
installing it. A signed TestFlight build, when its secrets exist, is unchanged.

## 6. Fresh history

Each repo's current history is saved as a git bundle in `~/Projects/shenavar-archive/` (local, private). The public
history starts with one commit per repo, authored with the GitHub noreply address. The core is pushed to the new
private `shenavar-project/shenavar-core`. Replacing the desktop's and the phone's history on GitHub (a force-push, or new
repos with the old ones renamed and kept private) waits for the user's word: tags, draft releases and secrets depend
on the choice.
