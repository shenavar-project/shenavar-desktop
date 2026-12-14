# Code signing

Windows builds are signed with a **self-signed certificate**, `CN=Shenavar, O=Shenavar Project` (made 1405/09/22;
it replaced one that named a company). A PC trusts it only when its `.crt` is installed (step 2), as IT can do for an
office; it isn't a public CA's. Public certificates (Microsoft Artifact
Signing, DigiCert, SSL.com, Certum) and Apple's Developer ID need a buyer those vendors can sell to;
if that changes, see "Public certificates" below.

What the release workflow does with it (`.github/workflows/release.yml`, Windows job):

- imports the `.pfx` from the `WINDOWS_CERTIFICATE` secret into the runner's certificate store;
- lets `tauri build` sign the exe inside each installer and the `.msi` / `-setup.exe` themselves;
- signs the portable zip's `shenavar.exe` (Tauri puts the unsigned exe back after bundling);
- timestamps every signature (DigiCert's public RFC 3161 server), so they stay valid after the
  certificate expires.

Without the secret the build still runs, unsigned, with a warning in the run summary.

## 1. Get the certificate

**Best: from IT's own CA** (Active Directory Certificate Services, "Code Signing" template). The office
PCs already trust that CA, so only step 2's Trusted Publishers part is needed. Ask for a `.pfx` with the
private key and a password.

**Otherwise: self-signed**, made once and kept safe (on Linux):

```sh
openssl req -x509 -newkey rsa:3072 -sha256 -days 1825 -noenc \
  -keyout shenavar-signing.key -out shenavar-signing.crt \
  -subj "/CN=Shenavar/O=Shenavar Project" \
  -addext "keyUsage=critical,digitalSignature" -addext "extendedKeyUsage=codeSigning"
openssl pkcs12 -export -inkey shenavar-signing.key -in shenavar-signing.crt \
  -out shenavar-signing.pfx          # asks for the .pfx password
```

`shenavar-signing.crt` is public (it goes to the PCs); the `.key` and `.pfx` are secret. Keep the `.pfx`
and its password in a password manager and delete the loose copies. Never commit them (`.gitignore`
covers `*.pfx` and `*.key`).

## 2. Make the office PCs trust it

The public `.crt` goes into two stores on each PC:

- **Trusted Root Certification Authorities** (self-signed only; IT's CA is already there), so the
  signature chains to something trusted;
- **Trusted Publishers**, so Windows treats the publisher as known.

With a domain, IT does it once with Group Policy: Computer Configuration → Policies → Windows Settings →
Security Settings → Public Key Policies → both stores → Import. On a Windows PC outside the domain, copy
the `.crt` there and run, in a Command Prompt opened as administrator (Windows's own `certutil`; the Linux
one is an unrelated NSS tool for browser databases, so don't use it for this):

```bat
certutil -addstore Root shenavar-signing.crt
certutil -addstore TrustedPublisher shenavar-signing.crt
```

Check on a PC: right-click `shenavar.exe` → Properties → Digital Signatures shows the publisher and
"This digital signature is OK".

**SmartScreen:** a privately trusted signature names the publisher (UAC, Properties) and lets IT allow
the app by publisher, but SmartScreen's "Windows protected your PC" is about download reputation, which
only Microsoft's telemetry builds. A file downloaded from GitHub (and an exe unzipped from a downloaded
zip) may still get it. To avoid it, IT can hand the files out from an intranet share or a software
deployment tool (Intune, SCCM), or allow the publisher in the SmartScreen/Defender policy; otherwise
users choose "More info → Run anyway" once.

## 3. Give the certificate to GitHub

```sh
base64 -w0 shenavar-signing.pfx | gh secret set WINDOWS_CERTIFICATE
gh secret set WINDOWS_CERTIFICATE_PASSWORD     # paste the .pfx password when asked
```

The password must not be empty. Then test without releasing: Actions → Release → Run workflow. The
Windows artifacts (`shenavar-Windows-x64`, `shenavar-Windows-arm64`) hold the installers and the portable zip; check their signatures
on a Windows PC as above, or with PowerShell: `Get-AuthenticodeSignature .\shenavar.exe`.

When the certificate nears expiry, make or request a new one, repeat steps 2 and 3. Releases signed
with the old one stay valid thanks to the timestamp. **Keep the old `.pfx` and its password anyway**: it
also signs the Android app (below), which must keep it for good. (It was replaced once, 1405/09/22, before the
repos were public; phones with the 0.1.0 draft reinstall once. The first one is kept outside the repos.)

## The phone uses it too

The same `.pfx` signs shenavar-mobile's Android APK (decided 1405/09/21): its `ANDROID_KEYSTORE` and
`ANDROID_KEYSTORE_PASSWORD` secrets hold this file and this password (`docs/release-secrets.md`). Android
reads a `.pfx` as it is and ignores the *Code Signing* usage and the expiry.

Android accepts an update only when it is signed with the very same **certificate**, so:

- Renewing the Windows certificate (a new one, or the same key re-certified) changes only the desktop's
  `WINDOWS_*` secrets. shenavar-mobile's `ANDROID_*` stay on the old `.pfx`, past its expiry too.
- Losing the `.pfx` or its password means every phone uninstalls and installs again. Keep a backup
  offline (a password manager, an offline drive), not only on this computer.
- iPhone builds can't use it: Apple signs only with its own Apple Distribution certificate.

## macOS

Gatekeeper accepts only Apple's Developer ID with notarization (Apple Developer Program). Until then the
`.dmg` is ad-hoc signed (`bundle.macOS.signingIdentity: "-"`): users open it once, then System Settings →
Privacy & Security → "Open Anyway" (macOS 15 dropped right-click → Open for this).

## Public certificates

If the project can ever buy them:

- **Windows:** Microsoft Artifact Signing (formerly Trusted Signing; organizations in the US, Canada, EU
  or UK) through Tauri's `bundle.windows.signCommand`, or a CA's cloud-HSM signing (SSL.com eSigner,
  Certum SimplySign). Since 2023 public code-signing keys must live in hardware, so a `.pfx` secret no
  longer works for them.
- **macOS:** a Developer ID Application certificate; tauri-action signs and notarizes when given
  `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD`
  (an app-specific password) and `APPLE_TEAM_ID`.
