# Updates: how installed copies find a new version

The repos are public, so the apps read the update manifest straight from the **latest published
release** of their own repo, with no token:

- desktop: `https://github.com/shenavar-project/shenavar-desktop/releases/latest/download/latest.json`
  (`plugins.updater.endpoints` in `app/tauri.conf.json`), every installer signed with the updater key;
- Android: `https://github.com/shenavar-project/shenavar-mobile/releases/latest/download/android.json`
  (`lib/data/update.dart` there), the APK checked by its SHA-256 and by Android's own signature check.

`latest` is the newest release that is neither a draft nor a pre-release, so **publishing the draft is the
gate**: nothing reaches an installed copy before you press «Publish release». There is no second repo,
no token in the apps and no publish workflow (the private `shenavar-releases` and its two tokens, before
1405/09/22, are gone: revoke `UPDATE_TOKEN` and `RELEASES_TOKEN` and delete the old repo when nothing
older reads it).

Only release builds check (a debug build asks `SHENAVAR_UPDATE_URL`, a local `latest.json`, when it is set).
Until the first release is published, the address answers 404, which the apps take as "nothing newer".

## One-time setup: the updater key (desktop)

The key signs every desktop update; the app installs only what this key signed. Its public half is
already in `app/tauri.conf.json` (`plugins.updater.pubkey`). The private half was generated outside
the repo, with no password:

    ~/.tauri/shenavar-updater.key       (private: the secret below; keep a backup offline)
    ~/.tauri/shenavar-updater.key.pub   (public: what tauri.conf.json holds)

In **shenavar-desktop** → Settings → Secrets and variables → Actions → New repository secret:

| Secret | Value |
|---|---|
| `TAURI_SIGNING_PRIVATE_KEY` | the whole content of `~/.tauri/shenavar-updater.key` |

(`TAURI_SIGNING_PRIVATE_KEY_PASSWORD` stays unset: the key has no password.) Losing this key means
installed copies can't update any more: they would need one manual install of a build with a new
public key. So back it up (a password manager, an offline drive).

To make a new key instead: `cargo tauri signer generate -w ~/.tauri/shenavar-updater.key`, put the
new `.pub` content in `app/tauri.conf.json`, and update the secret. Every release secret of both apps,
with the commands that set them: `docs/release-secrets.md`.

## Each desktop release

1. As always: bump the version, the CHANGELOG section, `make tag`, push the tag.
2. `release.yml` builds the draft. With the key set, the draft also has `*.sig` files, and once every build
   is in, the last job (`scripts/update-manifest.py`) writes `latest.json` from them, with the CHANGELOG
   section as the notes; it fails if an installer is missing. Without the key the run warns and installed
   copies won't hear of this release. **Don't publish a draft whose run isn't green**: re-run its failed jobs.
3. Review the draft, then **Publish release**.
4. Installed copies see it within 6 hours (30 s after their next start), or at once from
   «درباره» → «بررسی به‌روزرسانی».

To hold a release back after publishing: mark it a pre-release (or delete it); `latest` then points at the
one before (installed copies only move forward; one that already updated stays).

## What installs where

| Installed from | Updates by itself | How |
|---|---|---|
| Windows `-setup.exe` / `.msi` | yes | downloads the same kind of installer and runs it (passive); the app reopens |
| macOS `.dmg` | yes | replaces the app bundle, then restarts |
| Linux `.AppImage` | yes | replaces the file, then restarts |
| Linux `.deb` / `.rpm` | yes | `dpkg -i` / `rpm -U` through pkexec (asks for the computer's password), then restarts |
| Windows portable zip | no | says a new version is out; get the new zip |
| a debug build | no | doesn't check |

## The phone (Android)

`shenavar-mobile`'s release workflow writes `android.json` into its draft the same way (`docs/release.md`
there). iPhone builds don't check: TestFlight and the App Store update them, and a sideloaded `.ipa` is
updated by installing the new one.

## Copies built with the token (before 1405/09/22)

Copies that read the private `shenavar-releases` keep reading it until they are replaced. Publish one
last release there (the old `publish.yml`, as it was) whose version is the first public one, or ask
their users to install it by hand once; from then on they read the public releases.
