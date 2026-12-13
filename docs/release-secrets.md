# Release secrets, both apps

Every secret the release workflows of shenavar-desktop and shenavar-mobile read, how to make each and how
to set it. The details behind them: `docs/updates.md` (the updater), `docs/signing.md` (the certificate),
shenavar-mobile's `docs/release.md` (the phone).

Each secret is set in each repo that uses it. A value never goes into a file in either repo, a chat or an
issue: the commands below read it from its file, or from a hidden prompt. The repos are public: values that
must not show in a log are secrets, never repository variables (a public repo's logs show variables).

| Secret | desktop | mobile | What | From |
|---|---|---|---|---|
| `TAURI_SIGNING_PRIVATE_KEY` | ✓ | | the updater key | `~/.tauri/shenavar-updater.key` |
| `WINDOWS_CERTIFICATE` | ✓ | | the code-signing certificate, base64 | `shenavar-signing.pfx` |
| `WINDOWS_CERTIFICATE_PASSWORD` | ✓ | | its password | you |
| `ANDROID_KEYSTORE` | | ✓ | the same certificate (one key for both apps) | `shenavar-signing.pfx` |
| `ANDROID_KEYSTORE_PASSWORD` | | ✓ | the same password | you |
| `SHENAVAR_DEFAULT_SERVER` | ✓ | ✓ | the address a first run starts with (`https://…`); built in, never in the source | you |
| `SHENAVAR_REPORT_EMAIL` | ✓ | ✓ | where «گزارش مشکل» e-mails a report by default | you |
| `CORE_REPO_SSH_KEY` | ✓ | ✓ | only while `shenavar-core` is private: a read-only deploy key on it | `ssh-keygen` (below) |

Not needed: `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` (the key has none), `ANDROID_KEY_ALIAS` and
`ANDROID_KEY_PASSWORD` (the workflow takes the `.pfx`'s one key, whose password is the file's). The iOS
ones (`IOS_*`, `ASC_*`) wait for an Apple Developer account; until then iOS is built unsigned only, the
`.ipa` people sign and install themselves. The two `SHENAVAR_*` are optional: without the server, setup
asks for the address; without the report address, a report offers GitHub's issues and the share sheet.

Gone since the repos are public (1405/09/22): `UPDATE_TOKEN` and `RELEASES_TOKEN` (the apps read their own
public releases now, `docs/updates.md`). Delete both secrets from both repos and revoke the two fine-grained
tokens (github.com → Settings → Developer settings → Fine-grained tokens).

## The deploy key (while the core is private)

The builds fetch `core/` from `shenavar-core` with a **deploy key**: an SSH key on that repo alone,
read-only, that never expires and needs no approval. The organization must allow deploy keys (new
organizations start with them off): the organization's Settings → Member privileges → Deploy keys →
Enabled → Save. A key already on another repo is refused, so the old one (on this repo, for the phone's
builds before the split) can't move: make a new pair, and remove the old one under this repo's Settings →
Deploy keys. Once `shenavar-core` is public, delete the secret and the key: the builds fetch over HTTPS.

## Set them

In fish, from this repo's root (where `shenavar-signing.pfx` is). `gh secret set` takes the value on
stdin, so nothing is echoed or kept in the shell's history.

```fish
set D shenavar-project/shenavar-desktop; set M shenavar-project/shenavar-mobile

# Once: the .pfx from shenavar-signing.key and .crt (made 1405/09/22), with a password you choose
# (asked twice, hidden). Keep both in a password manager.
openssl pkcs12 -export -inkey shenavar-signing.key -in shenavar-signing.crt -out shenavar-signing.pfx

# The keys: straight from their files.
gh secret set TAURI_SIGNING_PRIVATE_KEY -R $D < ~/.tauri/shenavar-updater.key
base64 -w0 shenavar-signing.pfx | gh secret set WINDOWS_CERTIFICATE -R $D
base64 -w0 shenavar-signing.pfx | gh secret set ANDROID_KEYSTORE -R $M

# The .pfx password, typed once (hidden), for both repos.
read -s -P 'pfx password: ' P
printf '%s' $P | gh secret set WINDOWS_CERTIFICATE_PASSWORD -R $D
printf '%s' $P | gh secret set ANDROID_KEYSTORE_PASSWORD -R $M
set -e P

# What the builds carry, typed once each (hidden), for both repos.
for s in SHENAVAR_DEFAULT_SERVER SHENAVAR_REPORT_EMAIL
    read -s -P "$s: " V; for r in $D $M; printf '%s' $V | gh secret set $s -R $r; end; set -e V
end

# The deploy key: made here, its public half on the core (read-only), its private half both apps'
# secret, then deleted.
set K (mktemp -d)/core
ssh-keygen -q -t ed25519 -N '' -C 'shenavar release: reads shenavar-core' -f $K
gh repo deploy-key add $K.pub -R shenavar-project/shenavar-core --title 'shenavar releases (read-only)'
for r in $D $M; gh secret set CORE_REPO_SSH_KEY -R $r < $K; end; rm $K $K.pub; set -e K

# The old updater's tokens.
for r in $D $M; gh secret delete UPDATE_TOKEN -R $r; gh secret delete RELEASES_TOKEN -R $r; end

gh secret list -R $D; gh secret list -R $M
```

The same in the browser: each repo's Settings → Secrets and variables → Actions → New repository secret
(for the files, paste the output of `base64 -w0 shenavar-signing.pfx` and the key file's content).

## Check before the first tag

Run each workflow by hand: Actions → Release → Run workflow. It builds everything as artifacts and
releases nothing.

- The run's warnings name any secret still missing (on the phone, the iOS signing ones stay, as expected).
- The phone's run summary shows the APK's certificate SHA-256. It must match the desktop's:
  `openssl x509 -in shenavar-signing.crt -noout -fingerprint -sha256`.
- The phone's iOS build has never run (`docs/release.md` there, «Not tried yet»). Its release job waits
  for Android **and** iOS, so if the unsigned iOS build fails, no draft is made for Android either: the
  manual run shows it before a tag does.

Then release as usual: push the core's commit first (both apps build the commit their `core/` records),
then tag and publish each app.

## When they expire

The keys don't expire, the deploy key neither. The certificate's expiry (2031) matters only to Windows
(`docs/signing.md`); Android keeps the same `.pfx` for good.
