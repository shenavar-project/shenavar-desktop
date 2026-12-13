# Updater: desktop and Android, from the private `shenavar-project/shenavar-releases`

Asked 1405/09/18: "I created a private repository too: `git@github.com:shenavar-project/shenavar-releases.git`
create an updater too", then "Create a release updater for android too, but the iphone doesn't will work".
The binaries are under NDA (they name the company's servers), so nothing is public: the releases repo is
private and the apps read it with a read-only token built into them.

## What the user sees

- **Desktop.** Shortly after start, then every 6 hours, Shenavar asks whether a newer version exists. When
  one does, a pill at the window's foot says «نسخه‌ی ‹v› آمده»; it opens a sheet with that version's
  changelog section (the same lines as «تغییرات»), «به‌روزرسانی و شروع دوباره» and «بعداً». The update
  downloads with a progress bar, is checked against Shenavar's own signature, installs and restarts.
  «بعداً» hides the pill until the next start. With the window hidden, one native notification per version.
  «درباره» has «بررسی به‌روزرسانی» (asks now, says the result) and the state.
- Linux: an AppImage replaces itself; a `.deb`/`.rpm` install is updated through the system's package tool,
  which asks for the system password (`pkexec`, else a password dialog and `sudo`); the sheet says so.
- Where the updater can't replace the app (the Windows portable zip, a build whose kind is unknown), the
  sheet says a new version is out and where to get it, without the install button.
- A build without the token (a local `cargo tauri build`, a fork) never asks: «درباره» says this build
  doesn't check for updates.
- **Android.** The same check (start, then at most every 6 hours while open); a row on Today and in
  Settings opens a sheet with the notes, «دانلود و نصب», a progress bar, then Android's own install prompt
  (Android verifies the APK is signed with the same key, so only our release key can update it). The
  first time, Android asks to allow installs from Shenavar; the sheet says so.
- **iPhone.** Nothing: iOS installs only through the App Store or TestFlight, which update by themselves.

## The releases repo

`shenavar-project/shenavar-releases` (private) holds only what was released:

- a GitHub release per published version, `desktop-vX.Y.Z` and `android-vX.Y.Z`, with the files;
- `latest.json` (desktop, Tauri's updater format) and `android.json` (the phone) on `main`. Committing one
  of them is what tells the installed apps; nothing else does.

`latest.json`:
```json
{ "version": "0.6.0", "notes": "<the CHANGELOG section>", "pub_date": "2026-12-10T08:00:00Z",
  "platforms": { "windows-x86_64-nsis": { "signature": "…", "url": "https://api.github.com/repos/shenavar-project/shenavar-releases/releases/assets/123" }, … } }
```
`android.json`: `{ "version", "notes", "pub_date", "url" (asset API address), "sha256", "size" }`.

Files are fetched through the API address (`/releases/assets/<id>`, `Accept: application/octet-stream`,
the token), which answers with a short-lived link to the file; `releases/latest/download/…` links don't take
a token for a private repo.

## Publishing (the gate stays "Publish" on the draft)

- The desktop release workflow builds as today. When the secret `TAURI_SIGNING_PRIVATE_KEY` is set, it adds
  `bundle.createUpdaterArtifacts` (a `--config` overlay, so a local build without the key still works), and
  `tauri-action` attaches the `.sig` files and its own `latest.json` to the draft.
- `publish.yml` (new, in each app repo) runs when a release is **published** (or by hand for a tag). It
  copies the release's files to `shenavar-releases` (creating the release there), rewrites the URLs in
  `latest.json` to those assets' API addresses and its `notes` to the CHANGELOG section, and commits it. The
  phone's computes `sha256` and size of the APK and commits `android.json`. It writes with `RELEASES_TOKEN`
  (fine-grained, *Contents: read and write* on `shenavar-releases` only), a secret in each app repo.
- So: tag → draft (as today) → review → Publish → the apps see it within 6 hours.

## Secrets and keys (the user creates them; Claude never sees the token values)

| Where | Secret | What |
|---|---|---|
| desktop | `TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | the updater signing key (`cargo tauri signer generate`); its public half is in `app/tauri.conf.json` |
| desktop, mobile | `UPDATE_TOKEN` | fine-grained, *Contents: read-only* on `shenavar-releases` only; built into the apps |
| desktop, mobile | `RELEASES_TOKEN` | fine-grained, *Contents: read and write* on `shenavar-releases`; only the publish job uses it |

The read token is built in at compile time (`SHENAVAR_UPDATE_TOKEN`: Rust `option_env!`, Dart
`--dart-define`), never in a file, a log, the config or a report. Anyone who pulls it out of the app reaches
only the releases, which they already have; if a copy leaves the company, revoke it and release with a new
one. Fine-grained tokens expire: release with the next token before the old one runs out (the publish job
warns when `UPDATE_TOKEN` is within 30 days of its expiry, if GitHub says).

## Desktop, in code

- `tauri-plugin-updater` (2), configured in `tauri.conf.json` with the public key (the plugin's config
  requires it) and the endpoint
  `https://raw.githubusercontent.com/shenavar-project/shenavar-releases/main/latest.json`; the token goes on as
  `Authorization: Bearer …` through `updater_builder().header(…)`, which the plugin sends with both the check
  and the download (with `Accept: application/octet-stream` on the download, which the asset API needs).
  The plugin looks up `{os}-{arch}-{installer}` (e.g. `linux-x86_64-deb`) before `{os}-{arch}`.
- `app/src/update.rs`: the schedule (30 s after start, then 6 h), the found `Update` kept for install, the
  `update-available` and `update-progress` events, the notification, and the "can it install" test: the
  bundle kind the bundler stamped into the binary (`tauri::utils::platform::bundle_type`) is known, an
  AppImage runs as one (`APPIMAGE`), and this isn't the Windows portable copy. Windows exits by itself once
  the installer starts (which reopens the app); macOS and Linux restart after installing.
- Commands `update_status` (what is known, no network), `update_check` (asks now), `update_install`
  (download, install, restart). DTO `UpdateDto` (versioned, in `dto`). Desktop-only, like `pair_*`: the phone
  has its own updater.
- UI: `ui/src/update.rs` (the pill, the sheet, progress, animations), «درباره»'s row.

## Android, in code

- Dart (`lib/data/update.dart`): `android.json` with the token; compare with `appVersion`; download the APK
  into the app's cache (the redirect followed by hand, without the token on the second request), check
  `sha256`, hand it to Kotlin.
- Kotlin: `installApk(path)` through a `FileProvider` and `ACTION_VIEW`; `REQUEST_INSTALL_PACKAGES` in the
  manifest; when installs from Shenavar aren't allowed yet, open that setting.
- iOS builds compile the same Dart and never show it (`Platform.isAndroid`).

## Not in this round

- A mirror inside Iran for internet shutdowns (the updater can take a second endpoint later).
- Rollback or staged rollout.
