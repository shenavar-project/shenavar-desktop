# TODO

Build order lives in [CLAUDE.md](CLAUDE.md), the rules in [core/CLAUDE.md](core/CLAUDE.md); server findings in
[core/docs/elmosanat-real-api.md](core/docs/elmosanat-real-api.md).

## Requested (1405/10/07)

- [ ] **The full Excel report at the end of each period** (asked: "report excel file fully in the end of the period of
      that month"): when the month's period ends, Shenavar gives the whole period's Excel file (summary, days, punches,
      requests, balance). It follows the period set in Settings, not always the Jalali month. To decide: saved by itself or
      offered in a notification; and whether it waits for the last days' punches, which reach the system about a day late

## The redesign (asked 1405/10/07)

Built on the desktop (`docs/superpowers/plans/2026-12-28-desktop-redesign.md`; what was decided: `core/docs/decisions.md`).

- [x] **At the release:** the version the slides are set for (`ui::tour::NEWS_FOR`, 1.2.0) is the version released
- [x] **Memory with the calendar's motion** (1405/10/09): not a leak without end. Over 600 openings of the sheet it levels off after about 120,
      at 239 MB in the table and 228 in the grid (282 and 238 before `glide::empty`; about 200 and 180 with reduced motion, over 160).
      Measured in WebKitGTK only
- [ ] **Look at it on Windows and macOS**: the clear look (acrylic, vibrancy), the bent glass (WebView2), Shenavar's own title
      bar, the window's size after a restart, the widget at 320×236. Only Linux could be looked at here
- [ ] **The phone** has none of it yet and waits for the user's word (a note on a day and a day left out of the balance came
      with the sync, 1405/10/08): the new screens, the notifications' list, «نیاز به اقدام» instead of an hourly leave, all four request buttons on a day's page

## The same notes on the phone and the desktop (asked 1405/10/08)

Built in the core and both apps (`core/docs/superpowers/specs/2026-12-29-lan-sync-design.md`), tested between two cores on one computer.

- [ ] **Try it at the office**: both apps from this version, the phone linked with the desktop's QR code; write a note on each, open
      the phone's app, look at both. If the phone says the computer isn't on this network, the Wi-Fi keeps devices apart or
      Windows' firewall said no
- [ ] **On an iPhone**: it can't ask the whole network where the computer is (Apple's multicast entitlement), so after the
      computer's address changes it needs a new scan. Not tried on a real one

## Requested (1405/09/28)

- [ ] The phone's native texts (home-screen widgets, icon shortcuts, the Android notification channel: about 60 in Swift,
      Kotlin and `res/`) are still in their own files: the catalog writes no Swift, Kotlin or Android resources

## New Elm-o-Sanat (1405/08/26)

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

- [ ] Capture the answer page of a real «حذف برگه» (withdraw): file a throwaway manual punch in the system, withdraw
      it from the app, and add the kept page (`<data dir>/answers/`) to `core/fixtures/elmosanat-html/`
- [ ] Check that a request filed with an empty description is accepted (the import sends none unless asked)
- [ ] Capture the leave form after choosing type `4` («استعلاجي خانم ها», read-only: choose it, don't submit) and,
      once one exists, its archive row: the adapter assumes it is like sick leave (dates only, the list's name)
- [ ] Ask whether the system applies the 07:30–20:00 window now (its day results through 1405/07/20 didn't): Shenavar
      applies it to every day, as the user decided 1405/08/20
- [ ] Submit one real request you actually need from the app (Requests page). Its answer page is kept sanitized in
      `<data dir>/answers/`: check it, add it to `core/fixtures/elmosanat-html/`, and confirm the request shows in the
      archive (if the app says «نامعلوم», look in the system before sending again). Also check the overtime
      archive's columns with a real row (they are read by header; the contract suite reads the page)
- [ ] After the certificate renewal (expires 2026-11-20), check the intermediate is still Certum DV TLS G2 R39
      (unchanged 1405/07/29; Setup's «تست اتصال» says «گواهی…پذیرفته نشد» if it changes)
- [ ] Find an example of arrival after 10:00 or exit before 16:00 without leave, to check the double penalty
      (none up to 1405/07/20, the last day with a system result on 07/29: 07/19 and 07/20 both had a morning leave)

## Decisions needed

- [ ] One rule set per year in `policy.toml` (1404 credited arrivals before 10:00 as 08:00)?
- [ ] The 14 "waived" days in 1405 (no deficit at all): what were they, and how does the app learn of the next one? Ask HR
- [ ] Show the system's gross deficit/overtime next to our net figure?
- [ ] Does payroll net overtime against deficit across a period?
- [ ] Should work on a day off count as overtime? (The system does: 9:00 on a holiday.)

## Rules

- [ ] `earliest_exit` with an evening leave booked (currently `None`)

## Desktop app

- [ ] Issues (unpaired punches, unprocessed days done; waived days wait on HR)
- [ ] Screenshot checks against the 14 artboards (compared in code 1405/07/25: CLAUDE.md "Design vs app")
- [ ] Press the report button once on Windows and on macOS (capture is compile-checked only there)

## Later

- [ ] From the artboards, not built: Ctrl+K command palette (and tray menu shortcuts), Reports' PDF,
      Gregorian calendar toggle (Calendar, Setup), Balance's target bars for the days left
- [ ] Encrypted backup
- [ ] Trust the certificate on the office PCs, and check the v0.2.0 Windows build's signatures on Windows
