# TODO

Build order lives in [CLAUDE.md](CLAUDE.md), the rules in [core/CLAUDE.md](core/CLAUDE.md); server findings in
[core/docs/elmosanat-real-api.md](core/docs/elmosanat-real-api.md).

## Now

- [x] Commit the WebForms client and mock rewrite (`provider-elmosanat`, `mock-elmosanat`); keep `app-core` separate
- [x] Update CLAUDE.md: `wire.rs` is pages/fields not JSON, replay uses `--fixtures`, build step 7 is done,
      answered open questions (below)
- [x] Commit `app-core` (with its root `Cargo.toml` member line and lock entries) when it is ready

## Requested (1405/09/28)

- [x] **The disclaimer scrolls over «شناور»** (a user's report): the gate's card (922px) was taller than the window
      (820 by default, 640 at least), so the whole page scrolled and the text slid under the title bar. Fixed in 1.1.1:
      the gate fits the window (`.disc-win`), only its points scroll inside the card (`.disc-scroll`, faded at the
      edges), the title, checkbox and buttons stay. Checked offscreen in WebKitGTK at 960×640/820/1000, both title bars
- [ ] The login (`/setup`, the same `.setup-win` layout) may scroll under our title bar the same way in a short
      window: check it
- [ ] **Every text through i18n** (asked: "use i18n for all texts, because I want to revise it"): move the copy out of the
      code into one place the user can edit and revise, keyed by id. About 1,960 Persian literals in `ui/src`, 160 in
      `app/src` (tray, notifications, dialogs), 30 in the core's `app-core` and 4 in `mobile-ffi`. Decide first: the
      format (Fluent `.ftl`, a TOML/JSON table, or a Rust module of constants), whether the core's lines go in the same
      catalogue or the core keeps its own (the phone shares the core; its own copy is in `shenavar-mobile`), and whether
      the files ship inside the build or can be replaced beside `config.toml`. Keep out: the provider's and the mock's
      Persian, which mirror the system's own pages (never reword those). The disclaimer moves verbatim (the user's own
      text, `DISCLAIMER_REVISION` bumps only when its wording changes). Persian digits stay at the UI edge (`format.rs`)
- [ ] **The simulator ignores the double penalty** (`fixed_shortage_double`, on by default; maybe `core_double` too):
      with it on in Settings → قوانین, Help's «امتحان کن» doesn't charge a day past the fixed hours double (e.g. in
      10:03, out 17:00 should be 4:06 short, not 2:06). Find where it drops: `build::simulate_day` (core; its policy is
      `i.policy` with every weekday a work day) and the Playground's formula rows (`pages::simulator`, the `b.doubled`
      row). Add a test in `app-core/tests/build.rs` for both switches. `build::simulate` (the welcome slide's slider)
      goes through the same path

## Requested (1405/07/25)

- [x] Settings: the period's first and last day are configurable (e.g. 21st → 20th, the system's pay period, or
      1st → end of the Jalali month). Balance, month view and Excel follow it. Settles "pay period vs Jalali month"
      below by making it the user's choice
- [x] Settings: start Shenavar at login (off by default), and whether it opens its window or starts quietly
      in the tray
- [x] Today: the ring and percentage cap at 100%; overtime needs showing (e.g. the ring keeps going past 9:00 in
      a second colour, and "۱۱۲٪ · ۱:۰۵ اضافه‌کار")
- [x] Today: once leaving is free of deficit, say «از ساعت ۱۸:۰۱ می‌توانی بروی» instead of «ساعت ۱۸:۰۱ می‌توانی بروی»
- [x] A help / FAQ screen: how a day is calculated (required 9:00, floating and core hours, `L` and `E` counted
      twice, hourly leave as presence, overlapping punches, mid-day leave, incomplete days), why device punches
      arrive a day late, what "provisional" means, how the balance is summed. Examples from the required cases
- [x] CI: no tests on every commit; run the checks only for release tags (fold `ci.yml` into `release.yml`, keep
      `make ci` for local runs)
- [x] Tray: enter today's in and out time from the tray menu (the typed arrival, plus a typed departure), with
      friendly notes on what the time means:
  - arriving before 08:00 (counts, but before the floating window)
  - arriving after 10:00 (late in core hours: counted twice)
  - leaving before 16:00 (early in core hours: counted twice)
  - leaving well after the zero-deficit time (overtime so far)
- [x] Notifications configurable in Settings beyond on/off: a heads-up N minutes before the leave time, the
      leave time itself, maybe sync failures
- [x] Remote (telework) days: away from the office there's no access to Elm-o-Sanat. Make remote days
      configurable (fixed weekdays, Tuesday by default per policy, and one-off dates), let the user note their
      in/out locally on those days, and when the server is reachable again, remind them to submit the remote
      hours to the system (telework punches are entered by hand there), listing the days and times noted

## New Elm-o-Sanat (1405/08/26)

- [x] `provider-es`, read-only first slice, and `mock-elmosanat --mode es-replay` (built from the fixtures; nothing was
      sent to the real server)
- [ ] At the office, once, with your agreement (a Shenavar login most likely ends your browser session, and whether the
      token works from another IP is untested): log in from Setup with the new system's address (the app finds out the system itself), then compare Today, a few days
      and the balance with the system's own screens
- [ ] File one real request in the new system, then capture its archive row and the answer (read-only from Shenavar),
      add them to `core/fixtures/elmosanat-es-json/`, and build slice 2: pending requests from the archives, filing,
      editing and withdrawing, and the «approved in the archive but not in کارکرد» warning (calculated days only).
      **Manual punch captured (1405/08/27).** Claude's two tries with the «درخواست ها» dialog's body got 417 and filed
      nothing; then the user filed an entry from the «+» of «تردد و کارکرد» while a logging-only hook recorded it: the body,
      the 200 answer (no request id) and the archive row (state 0 «ثبت اولیه» = pending) are in
      `core/docs/elmosanat-es-api.md` (Write paths) and `core/fixtures/elmosanat-es-json/write/`.
      **Built (1405/08/27, spec `docs/superpowers/specs/2026-11-18-es-filing-manual-punch-design.md`):** filing manual
      punches in `provider-es` (found again by diffing the archive's ids, never resent, deduped), the archive's open
      requests in `punches()`, the mock's own archive with a strict «+» body, `StatusDto::can_withdraw` and the send
      dialog's refusal of any batch with a withdrawal while the system can't withdraw. All on the mock: **the first real
      filing from Shenavar is the user's own, from the confirm dialog, with them watching.** Still to do: capture
      **editing and withdrawing** the same way (the user does it in the recorded tab: the edit form sends
      `IoRecordRegistrationId` with the same fields; which route the trash icon calls and whether the archive row's `Id`
      is what it takes are unconfirmed), then build them, which also lifts the replacement refusal (Excel import, edits,
      «ثبت سریع» replacing). Leaves are filed since 1405/09/07 (see below); overtime permits still answer «not built»
      before anything is sent, and the Requests page hides them on the new system. That request is still pending in the
      new system (the user's own, not withdrawn by Claude).
- [ ] Hourly leaves in the new system: «کارکرد» has their minutes but not their times; check
      `GetVacationRegisterationDetail` on the first real leave

### Requested 1405/09/07

- [x] The leave menus follow the system (the new one's six types, read from its leave form's list) and leaves are filed
      there (spec `docs/superpowers/specs/2026-11-28-es-leave-types-and-filing-design.md`). Built on the mock only
- [ ] **File the first real leave from Shenavar** (the confirm dialog, with you watching): its body was read from the
      site's code, never watched being sent. Refused = nothing filed; «نامعلوم» = look in the system before sending again
- [ ] Then let Claude read that leave's archive row (read-only, scrubbed, like the `AddIo` capture), add it to
      `core/fixtures/elmosanat-es-json/write/`, and fix `json::LeaveRow` and the mock's row if the field names differ. Until a
      row reads, Shenavar refuses a second leave rather than risk filing one twice (`map::leave_archive_readable`). Also
      check an hourly row carries its times (`BeginTime`/`EndTime` or in the localized text)
- [ ] **اضافه‌کار on the Requests page (new system):** show the overtime archive in the page's list: **built
      1405/09/08 from home** (`EsProvider::overtime_requests`, `json::ExtraWorkRow` from the grid's columns, every field
      optional; spec `docs/superpowers/specs/2026-11-29-es-overtime-profile-occasion-design.md`): hourly permits are
      listed, a daily one (a duration with no times) is left out until a real row shows its shape. Check the first real
      row's field names. Filing needs an overtime type, and `GetDailyExtraWorkPermissionType` is empty for this account:
      ask whether HR defines one, then capture one real filing (the «+» → اضافه کار form's body for `AddExtraWork`) and
      build it, which lifts `can_overtime = false`
- [x] **ماموریت on the Requests page (new system):** a remote day goes as a telework mission («دورکاری») when the user
      picks it (Settings «ثبت روز دورکاری», the send dialog's switch); missions are read from their archive as presence
      and listed on Requests (1405/09/07, spec `docs/superpowers/specs/2026-11-28-es-telework-mission-design.md`). The
      kinds, the rule and the user's own mission of 08/26 were read at the office; the body comes from the form's code.
- [ ] **File the first real mission from Shenavar** (the confirm dialog, with you watching): its body was read from the
      site's code, never watched being sent. Then check the system's «ماموریت» archive shows it once, with the right
      times, and let Claude read the row (read-only, scrubbed).
- [ ] Capture how an **approved** mission shows in «کارکرد» (`MissionRequestFlagsWithId`, `MisAmtTotalMissionToHourAndMinute`,
      whether `UiIOTimes` gets its times) and whether the system counts it like presence (core-hour lateness, the
      07:30–20:00 window): Shenavar assumes it does.
- [ ] 1405/08/26 holds a pending entry request at 08:00 **and** the pending «دورکاری» mission 08:00–17:00. Shenavar counts
      the day as the mission (the lone entry is covered); withdraw the entry in the system if it isn't wanted.
- [ ] **مناسبت‌ها (new system):** find the screen and the route behind it, read-only with the guard (candidates in the
      route catalog: `EmployeesEvent/GetEmployeesEventsGridData` and `EmployeesEvent/GetEventTypes`,
      `SpecialCalendarManagement/GetAllUiSpecialCalendarDayInYearBySpecialCalendar`, `MainCalendarDayType/GetAllMainCalendarDayTypeData`,
      `NavbarNotification/GetCalendarDayDescription` (today only; `[""]` on 1405/08/23)). Capture a year, then show each
      occasion's name on its calendar cell and in the day panel (holiday names now come from the built-in
      `domain::holidays`), and a line on Today on the day. **Today's line is built (1405/09/08, from home)** on
      `NavbarNotification/GetCalendarDayDescription` (today only, read with the profile; `[""]` on every capture, so a
      filled answer is unseen: if it turns out to be a date or a code, drop the line). The screen, its route and a
      year's capture (for the cells and the day panel) still need the office
- [ ] **Profile details (new system):** show پست سازمانی, چارت سازمانی, گروه کاری, شماره تماس and پست الکترونیکی.
      `TADashboard/GetUserProfile` has `JobPositionName`, `PhoneNumber` and `Email` (already read for the name);
      چارت سازمانی and گروه کاری aren't in it, and `Auth/GetUserInfo` (which has them) must never be called: find the
      route the site's own profile card uses and capture it scrubbed. Cache them with the profile (`store::Profile`,
      cleared by logout), never in logs, reports or fixtures unscrubbed. Where they show (Settings → حساب, the sidebar's
      account card, or About) is yours to pick. **Built 1405/09/08 (from home), all but چارت سازمانی:** پست سازمانی,
      شماره تماس and پست الکترونیکی from `GetUserProfile`, گروه کاری from «کارکرد» (`WorkgroupNameInText`), in the
      sidebar's account card (a row only when it has a value). چارت سازمانی waits for the profile card's own route
- [ ] Snow and leaves after a Hyprland workspace switch with no skin change: not reproduced (a hidden window kept
      animating, WebKitGTK 2.52, native Wayland). Report if it still stops; `season::SeasonFx` re-checks on focus and
      visibility
- [ ] After the certificate renewal (the leaf expires 2026-11-20), check the new system's API host's chain is still complete
- [ ] Ask whether the system counts a gap of 5 minutes or less as presence (no real day in either system's data has
      one, so the gap rule rests on your word)

## Office only

- [x] Capture editing and withdrawing a request (the row-click pages, 1405/08/16), then build edit/remove in
      `provider-elmosanat` on them, with withdrawals listed in the confirm dialog. The import's «به‌روز شود» rows
      now go as edits too (1405/08/19)
- [ ] Capture the answer page of a real «حذف برگه» (withdraw): file a throwaway manual punch in the system, withdraw
      it from the app, and add the kept page (`<data dir>/answers/`) to `core/fixtures/elmosanat-html/`
- [ ] Check that a request filed with an empty description is accepted (the import sends none unless asked)
- [ ] Capture the leave form after choosing type `4` («استعلاجي خانم ها», read-only: choose it, don't submit) and,
      once one exists, its archive row: the adapter assumes it is like sick leave (dates only, the list's name)
- [ ] Ask whether the system applies the 07:30–20:00 window now (its day results through 1405/07/20 didn't): Shenavar
      applies it to every day, as the user decided 1405/08/20
- [x] Run the contract suite against the real server (README, "At the office"). Checks the Rust login, bundled
      TLS intermediate, per-status archive filters, daily results, calendar, balance, dead-session detection.
      Passed 1405/07/27: 31 punches and 2 leaves in Mehr, 20 day results, 365 calendar days, balance 118:17 / 204:57
- [x] Capture the failed-login page (one wrong password, then `core/scripts/office-check.py` saves it). Done 1405/07/27:
      it adds a captcha, but only in that session; a fresh login right after succeeded
- [ ] Submit one real request you actually need from the app (Requests page). Its answer page is kept sanitized in
      `<data dir>/answers/`: check it, add it to `core/fixtures/elmosanat-html/`, and confirm the request shows in the
      archive (if the app says «نامعلوم», look in the system before sending again). Also check the overtime
      archive's columns with a real row (they are read by header; the contract suite reads the page)
- [ ] After the certificate renewal (expires 2026-11-20), check the intermediate is still Certum DV TLS G2 R39
      (unchanged 1405/07/29; Setup's «تست اتصال» says «گواهی…پذیرفته نشد» if it changes)
- [ ] Find an example of arrival after 10:00 or exit before 16:00 without leave, to check the double penalty
      (none up to 1405/07/20, the last day with a system result on 07/29: 07/19 and 07/20 both had a morning leave)

## Decisions needed

- [x] Monthly balance per **pay period** (21st to 20th) instead of Jalali month? The user's choice (Settings → دوره)
- [ ] One rule set per year in `policy.toml` (1404 credited arrivals before 10:00 as 08:00)?
- [ ] The 14 "waived" days in 1405 (no deficit at all): what were they, and how does the app learn of the next one? Ask HR
- [ ] Show the system's gross deficit/overtime next to our net figure?
- [ ] Does payroll net overtime against deficit across a period?
- [ ] Should work on a day off count as overtime? (The system does: 9:00 on a holiday.)
- [x] Sick leave: model it so it doesn't use the leave quota (`LeaveKind::Sick`)
- [x] Unpaid leave (the new system's «بدون حقوق» and «استعلاجی بدون حقوق»): Shenavar counts the day as owing nothing and
      using no quota, with no yearly cap. Confirmed by the user 1405/09/08
- [x] A mission (ماموریت): its hours count as presence, with the same formula as punches (core-hour lateness doubled,
      the 07:30–20:00 window). Confirmed by the user 1405/09/08; whether the system counts it so is still to see on an
      approved one (above)
- [x] "Click on the day-off, the drop-down doesn't work" (1405/09/07): the Day panel's «مرخصی» pull-down, fixed (the
      user, 1405/09/08: "I think it fixed")

## Answered by the capture (apply to `rules` / `policy.toml`)

- [x] Full-day leave costs 9:00 (keep `daily_leave = 9:00`, close the open question)
- [x] Holidays come from the server's work calendar, not a user-edited list
- [x] Overlapping punch pairs are merged (union), not summed
- [x] A mid-day hourly leave only counts for the gap it covers
- [x] Device punches show up with a delay (not same day): Today takes a typed arrival (local only, ignored
      once the real punch arrives, cleared by logout)

## Rules

- [x] Test `rules` against the system's 571 daily results (`app-core/tests/system_results.rs`): 1405 matches on
      all 109 comparable days; the rest are days off, daily leaves and the 14 waived days. 1404 is reported only
- [x] `evaluate_month` → period evaluation (it takes any range; `DateRange::period`)
- [ ] `earliest_exit` with an evening leave booked (currently `None`)

## Desktop app

- [x] `app-core`: versioned DTOs (`TodayDto`, `MonthDto`, `DayDetailDto`, `BalanceDto`, `IssuesDto`, `LeavesDto`)
      built from sync + rules + store
- [x] `dev-api` binary serving the DTOs over HTTP (now for curl only; the UI runs only in the app)
- [x] Tauri shell: commands, background sync, `base_url` → mock in dev, debug data in `target/dev-data`
- [x] Leptos UI shell: RTL, Vazirmatn, Persian digits at the edge, semantic status colors, light/dark
- [x] Today: leave time, today's balance, countdown, typed arrival
- [x] Month calendar (status colors, holidays from the server calendar), Excel export
- [x] Day detail with every formula term
- [x] Period balance (the Jalali month or the pay period, per Settings)
- [ ] Issues (unpaired punches, unprocessed days done; waived days wait on HR)
- [x] Leaves and requests: list with status, and submitting (manual in/out, hourly/daily/sick leave, overtime
      permit) through the confirm dialog; the first real submit at the office is also its capture (Office only)
- [ ] Remove (withdraw) a request from the app: a pending manual punch or leave sent by mistake or twice (e.g.
      1405/07/25 and 07/27 each have two «ورود» requests, so those days stay incomplete). Find out at the office
      whether the archive pages offer delete/withdraw and capture it; only through the confirm dialog, like sending
- [x] Settings and login, About, changelog, report button
- [ ] Screenshot checks against the 14 artboards (compared in code 1405/07/25: CLAUDE.md "Design vs app")

- [x] Report button on every screen (and setup): window screenshot + note + logs, mailed by the user
- [ ] Press the report button once on Windows and on macOS (capture is compile-checked only there)

## Later

- [x] Notifications and tray (closing the window still quits; single-instance exists now, but stock GNOME
      still shows no tray, so a hidden window could only come back by starting the app again)
- [x] Excel export from the UI (month calendar → Downloads)
- [x] Excel import from the UI: rows become noted times where they could be noted by hand (decided 1405/08/13)
- [x] Reports: export a range with a summary sheet (average entry and exit, time worked, balance) and optional sheets
- [ ] From the artboards, not built: Ctrl+K command palette (and tray menu shortcuts), Reports' PDF,
      Gregorian calendar toggle (Calendar, Setup), Balance's target bars for the days left
- [x] From the artboards (1405/08/19): Problems with tiles and tabs, ConfirmSend, Guide (with the simulator's hours and
      timeline; the simulator screen is gone), Settings' tabs in the toolbar with switches, Calendar cells, checkboxes
- [x] «ثبت سریع»: proposals for a period's unfinished days, edited and sent from the confirm dialog (1405/08/19)
- [x] Birthdays a week ahead (remembered colleagues) and the user's own (1405/08/19)
- [x] From the artboards: simulator, balance catch-up, issue actions, leave balance in days, decision notifications,
      Setup's «تست اتصال» (no password sent; checked on the real server 1405/07/29)
- [ ] Updater, encrypted backup
- [x] Windows code signing with a company-trusted certificate, wired in CI ([docs/signing.md](docs/signing.md))
- [x] Company certificate in the `WINDOWS_CERTIFICATE` / `WINDOWS_CERTIFICATE_PASSWORD` secrets (1405/07/29;
      v0.2.0 is the first release built with them)
- [ ] Trust the certificate on the office PCs, and check the v0.2.0 Windows build's signatures on Windows
- [x] Windows portable zip (data beside the exe)
- [x] Fake the real attendance times in `core/fixtures/` before the repo is shared (1405/09/22: each day's moved
      alike in both systems' answers, their figures recomputed; `core/CLAUDE.md`)
