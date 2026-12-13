# Signing the phone in with a QR code

Asked 1405/09/17, with the phone app's round: "I need a login with QR code, add a QR code feature login with desktop
app too, when I scan it with my phone, it login automatically, and make QR code look like the shenavar logo."

## What the user sees

- Desktop, Settings → the account card's «گوشی» row (only while signed in): «ورود در گوشی با کد QR» opens a sheet with
  the code, the time left (2:00), what to do, the same-network and one-session notes, and «کد تازه». When a phone has
  taken it, the sheet says which one and that the code no longer works; when it expires, «کد تازه» makes another.
  Closing the sheet ends the offer.
- Phone: the login page's «ورود با کد QR» (also the last intro slide) opens the scanner. A code read is a sign-in: a
  check mark, then Today. A `shenavar://pair?…` link (e.g. the code read by the camera app) opens the same flow.

## How it works

`crates/pair` (no app-core dependency, so the phone and the desktop share it):

- `Offer`: the desktop's LAN IPv4 addresses (`a`), a random port (`p`), a 256-bit one-time key (`k`), its expiry
  (`s`), the system's address (`u`) and the username (`n`). Encoded as `shenavar://pair?v=1&a=…&p=…&k=…&s=…&u=…&n=…`
  (URL-safe base64 for the key). The address and the username aren't secret; the password is never in the code.
- The listener (`listen`): accepts TCP connections until one phone succeeds, the offer expires, or `MAX_ATTEMPTS` (5)
  hellos fail to open. Each side sends one JSON line: the phone `{"v":1,"n":<nonce>,"c":<sealed hello>}`, the desktop
  `{"v":1,"n":…,"c":<sealed Credentials>}` or `{"v":1,"e":<reason>}`. ChaCha20-Poly1305 with the code's key, a fresh
  nonce per message. Opening the hello proves the phone read the code.
- `join`: tries each address in turn (5 s each), returns the `Credentials`.
- `qr_svg`: the code as an SVG in the mark's look: error correction H, rounded modules, the three eyes as the clock's
  rim (a square ring with corners rounded half a module: a rounder ring stopped quirc at some sizes) and its round
  hub, the app's icon in the middle (a share of the side that H still covers). Checked: ML Kit (the phone's scanner)
  reads it at every size, and from a blurred, noisy, perspective-warped frame.

`app_core::pairing`:

- `pair_start` → `PairOfferDto` (the SVG, the URL for tests, the expiry); `pair_status` → waiting / taken / expired /
  failed; `pair_stop`. One offer at a time; starting another ends the first.
- What crosses (`Credentials`): the base URL, the username, the stored password, and the config fields that change the
  figures or the sign-in (`SHARED`: system, accept_invalid_certs, close_other_session, period_start_day, the remote
  weekdays and dates, the policy overrides, quick_entry/quick_exit, request_reason, remote_as_mission, women_day,
  utc_offset_minutes). Each as it is; unset stays unset. Preferences of one device (reminders, the sound, the look)
  stay on it.
- `pair_join` (phone): joins, writes the shared config, signs in with the password (stored only in the core's encrypted
  file, as a typed one), syncs. `pair_peek` reads an offer without joining (to show whose code it is).

## Rules kept

- Never logged: the code, the URL, the key, the password (the crate and the commands log only the state).
- The phone signs in to the system itself; nothing is sent to the system by the pairing, and no request is filed.
- On the new system (one session per user), the phone's sign-in ends the desktop's session while «بستن نشست دیگر» is
  on, and the desktop's next sync signs in again and ends the phone's: they take turns. Said in the report, not fixed.
- Same network only: no relay, no server of ours.

## Tests

- `crates/pair`: the offer URL round trips, other texts aren't offers, `Debug` hides the secrets, a sealed message opens
  only with its key, the phone gets the credentials once, a wrong key is refused and the offer still stands, too many
  end it, an offer expires, silence on every address is "unreachable"; the styled code decodes with `rqrr`.
- `crates/app-core/tests/pairing.rs`: the phone signs in from the code (against the mock), a code needs a signed-in
  desktop and can be taken off, other texts are refused.
- Checked by hand: the desktop's dev build and the phone emulator on one LAN, end to end.
