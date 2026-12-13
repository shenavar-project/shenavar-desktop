# The new Elm-o-Sanat, the 5-minute gap rule, and UI changes: design

Written 2026-11-17 (1405/08/26). Decisions below were made by the user in conversation; where this file and
`CLAUDE.md` disagree, `CLAUDE.md` wins for code and the conflict is flagged here.

## Decided by the user

- Support the new system (`es.example.com`, JSON API at `eslic.example.com`) **beside** the old one; the old adapter
  stays and keeps working.
- The seam is a trait (approach **A**): `AttendanceSystem`, implemented by both adapters; the app holds
  `Arc<dyn AttendanceSystem>`.
- The first slice of the new adapter is **read-only**. Writes wait until the user files a real request in the new
  system and we capture its archive row and the answer.
- Approved requests are read from «کارکرد» (the daily results), because admins change or remove invalid requests; if
  a request the archive calls approved is not in «کارکرد», show it **with a warning**.
- Gap rule, for **both systems**: leaving the office and coming back must be punched. A gap of **5 minutes or less
  is ignored** (counts as presence); a **longer gap is deducted in full**, like any mid-day gap (no doubling).
  Configurable: `policy.gap_free`, default `0:05`.
- UI: «تراز دوره» leaves the sidebar and becomes a button in
  the calendar's toolbar that follows the period shown, with «میانگین ورود» and «میانگین خروج»; the login page gets
  an animated background.

## Order

1. Gap rule (`rules`, small, independent).
2. UI changes (small, independent of the new system).
3. The seam, then `provider-es` and its mock (the large part).
4. Approved-from-«کارکرد» reconciliation (needs 3).

Each step ends with `make ci`-level checks for what it touched. Nothing is committed until the user asks.

## 1. The gap rule

- `Policy.gap_free: Minutes`, `policy.toml`: `gap_free = "0:05"`. `0:00` turns it off. Validated in
  `app_core::policy::validate` (`0 ≤ gap_free ≤ 1:00`). Editable in Settings «قوانین» with its default button.
- `rules::compute_day`: after `clamp`, adjacent presence intervals whose gap (`next.start − prev.end`) is
  `≤ gap_free` merge into one; the gap counts as presence. `first_in` and `last_out` do not change. A gap above
  `gap_free` is untouched (deducted in full, as now).
- `DayBreakdown.bridged: Minutes` (new): the short gaps counted as present. `presence` includes it. The day panel's
  formula shows a row «فاصله‌های کوتاه (تا ۵ دقیقه)» when it is above zero, so every number stays traceable. The
  DTO only gains a field (`#[serde(default)]`).
- `earliest_exit` and the "no mid-day gaps" shortcut use the merged intervals, so a bridged gap no longer
  disables the shortcut.
- A mid-day hourly leave that covers a gap is applied after merging (a gap already bridged is not covered twice).
- Tests: the required table is unchanged (all its multi-pair case has a 1-hour gap); new cases: gap 5:00 free,
  5:01 deducted, two gaps, a bridged gap beside a leave, a bridged gap with `core_double` off, proptest (result
  never exceeds the gap-free result, `bridged` equals the sum of gaps ≤ `gap_free`).
- **Check against the old system's data:** `app-core/tests/system_results.rs` (109 comparable 1405 days) must still
  pass. If a day with a gap ≤ 5 min and a system result disagrees, stop and report: "both systems" would then
  conflict with the old system's data.
- The new system's real data holds one multi-pair day, 1405/08/11 (six punches, a 3:36 gap), not calculated by the
  system, so there is no system answer for the short-gap case. The rule rests on what the user said.
- Docs: `docs/config.md`, `policy.toml` comment, Help («چطور محاسبه می‌شود»), `CHANGELOG.md`, `CLAUDE.md` rules list.
  Help also says each leave and return needs a fingerprint.

## 2. UI

### Leave kinds: unchanged (superseded later on 1405/08/26)

> The user then asked for the whole-day kinds as one chip with a type drop-down, and for every drop-down to be
> redesigned: see `2026-11-17-dropdowns-leave-merge-info-copy-design.md`. What follows is the earlier state.

Built as a selector, then as a custom drop-down menu, and **taken back** at the user's word (1405/08/26): the Day
panel keeps a button per kind and Requests a chip per kind, exactly as before. Settings' reminders and the import's
column pickers stay native selects. My reading of «off-day» as the leave kinds was a guess that was wrong.

### Balance

- Sidebar: «تراز دوره» removed. The calendar's toolbar gets «تراز» after «اکسل» (the leftmost of the calendar's own
  buttons). It links to `/balance/{year}/{month}` of the period the calendar shows (a day's page too).
- Routes: `/balance` (the current period, Today's link) and `/balance/:year/:month`. Balance gets the calendar's
  previous / today / next chevrons.
- «میانگین ورود» and «میانگین خروج» join the metrics, over complete days, with the helper the Excel summary page
  uses (`reports.rs`'s `avg`, moved to `format.rs`).

### Login background

- `.setup` gets a CSS-only backdrop: slow drifting blurred blobs in `--accent` over `--page`, light and dark, no image
  assets; stops under `prefers-reduced-motion`.

## 3. The new system

### The seam

`provider` gains `trait AttendanceSystem: AttendanceProvider` with what `service.rs` now calls on the concrete
`ElmoProvider`: `probe`, `day_work`, `work_calendar`, `leave_balance`, `home`, `overtime_requests`,
`punch_requests`, `withdraw`, `period_report`, and `capabilities() -> Capabilities { submit, withdraw,
period_report, overtime, leave_rows }`. The neutral return types (`SystemDay`, `CalendarDay`, `LeaveBalance`,
`Profile`/`Home`, `Withdrawal`, `ReportFile`, `Probe`) move into `provider`; `provider-elmosanat::pages` converts to
them. Methods a system lacks default to `ProviderError::Unsupported` (new variant) and `capabilities` says so, so
the UI hides or disables what cannot work (Requests' sending, the period report) with a one-line reason.

`config.toml` gets `system = "elmo" | "es"` (default `elmo`, so existing installs are unchanged).
`account_for` builds the matching adapter. **No UI picks the system** (the user asked, 1405/08/26: find it
automatically): an address named `es.`/`eslic.` is the new system; any other address (an IP, a
mock) is asked once, because the new system's app serves `config.json` and the old site doesn't. The answer is used
for the login and kept only once the login worked; a stored sign-in is checked at startup (`settle_system`). Only a yes
is ever kept: unreachable (away from the office) stays `auto` and is asked again, so being offline never fixes the wrong
system. Another address resets it. `config.toml`'s `system` can still force one by hand.

### `provider-es` (new crate)

- `wire`: route names, query builders, the envelope `{Message, Data}`. One place, like the old `wire.rs`.
- `json`: serde structs naming only the fields Shenavar reads; JSON.NET noise (`$id`, `$ref`, `ChangeTracker`, …)
  is ignored. Built from `docs/elmosanat-es-schema.md`, deserialised from `fixtures/elmosanat-es-json/` in tests.
- `auth`: login `POST Auth/Login` with `IsForceToLogOut: false`; header `Authorization: ETSBearer <token>`; a 401
  refreshes **once** with `POST Api/Auth/ReloginWithToken` (the refresh token rotates), then fails as
  `SessionExpired` so the syncer logs in again with the stored password. Tokens and the refresh token live in
  memory only. A 202 («another session») becomes `ProviderError::SessionTaken`; Setup then asks before logging in
  again with `IsForceToLogOut: true` (a checkbox on the retry, off by default). Never retries a rejected password
  (captcha after 2 failures, 5 tries). `culture` is never sent as `1` (it switches dates to Gregorian).
- TLS: normal verification (the chain is complete); the leaf expires 2026-11-20, so Setup's test says so if the
  chain changes after renewal.
- Dates: Jalali strings with ASCII digits in and out; durations `"H:MM"` or minutes.

Slice 1 (read-only) maps:

| trait method | endpoint |
|---|---|
| `login`, `probe` | `Auth/Login`; reachability `GET Home/Test` (the user exists is unknown without a password: `user_known = None`) |
| `punches(range)` | `DailyFunctionality/GetDailyFunctionalityData` for each period the range overlaps; the day's `IoRecords` (`FinalDateInText` + `FinalTimeInText`, `FinalRecordIOType` 1/2); `AcceptanceState` 2 → Approved. Never `FinalTime`'s date part (always today) |
| `leaves(range)` | none filed in the new system yet. A day whose `VacAmtTotalVacation` equals `required` and has no punches reads as a daily leave; any other leave minutes wait for a real archive row (never guessed) |
| `day_work(range)` | the same daily results (`UiShiftCalculation` 0 days are marked not calculated, never read as zero) |
| `work_calendar` | `IsHoliday` on `Shared/GetEmployeeIoInRange` for the year (one call) |
| `leave_balance` | `Shared/GetRemainVacationForChart` |
| `home` | `TADashboard/GetUserProfile`; today's birthdays `POST NavbarNotification/GetAllTodayBirthDateEmployeeList {}` |
| periods | `ShareData/GetPeriodListByWorkingYear`; today's period found **by date** (`GetCurrentPeriod` lags); `periodId` is a database id, not the period number |
| `submit`, `withdraw`, `overtime_requests`, `punch_requests`, `period_report` | `Unsupported` (slice 2) |

Never called: `Auth/GetUserInfo` (it returns the whole user entity), the GPS and check-in routes, a manager's
approve and refuse routes, and every non-read POST. Contract tests read only; at the office they are run by hand.

### The mock

`mock-elmosanat --mode es-replay --fixtures fixtures/elmosanat-es-json` serves the captured answers by route and
query, any credentials log in, tokens expire after 30 minutes, a missing or `Bearer` header gets 401, refresh
rotates. A range read the fixtures hold only once (e.g. `GetEmployeeIoInRange`) is sliced from the widest capture.
Fault flags (latency, failure rate, 503s) work as in the old modes. A sim mode on the same shapes follows with
slice 2 (requests going pending → approved).

### Approved requests from «کارکرد» (step 4)

- Approved punches come from «کارکرد» by construction (above): the daily results hold the punches for days the
  system has not calculated yet too (1405/08/11, 08/23), so reading them there loses nothing.
- Pending and rejected requests come from the archives (slice 2); they count as before (decided 1405/07/29).
- A **warning** is shown when the archive calls a request approved and «کارکرد» does not hold it. It is raised
  **only for days the system has calculated** (`UiShiftCalculation` 1): four of period 8's thirty days were
  calculated three days after it ended, so without this limit every fresh approval would warn. On other days the
  archive is trusted. The warned request stays visible (Requests, the day panel) in yellow and stops counting
  once its day is calculated without it.
- Slice 1 has no archive rows, so there is nothing to compare «کارکرد» with: the warning is **not built** (no
  producer; dead plumbing would only rot). It is built with slice 2, when the first real request gives the archive's
  row shape (a store table of notes, `DaySummary.warnings`, the day panel's row). What slice 1 does deliver is the
  source: approved punches and whole-day leaves come from «کارکرد».

## Out of scope and open

- Writes in the new system (`AddIo`, `AddVacation`, `AddExtraWork`, withdraw) and the leave and punch archive rows:
  slice 2, after a real request exists.
- Whether a token works from another IP and whether a Shenavar login ends the browser session
  (`MaxIncomingSession 1`): the user decides the office test; nothing logs in from development.
- Status 8 (suspended): pending or rejected.
- The period print-out for the new system (no static report for this account).
- Whether hourly leave intervals can be read from a detail call (`GetVacationRegisterationDetail`): check on the
  first real row.

## Verification

`cargo test --workspace`, `cargo clippy --workspace --all-targets -D warnings`, the UI's wasm build
(`make ci` runs all of it), the contract suite against the mock (old modes and `es-replay`), and a look at the
running app (`cargo tauri dev`, throwaway data dir, per the project's notes) for the UI changes.
