# Shenavar offline build (steps 2–6) Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build everything that does not need the office network: storage, secrets, providers,
the fake Elm-o-Sanat server, sync, Excel, the app service layer and the Leptos UI, all running
against `mock-elmosanat`.

**Architecture:** Hexagonal. `rules` stays pure. `provider` defines the port; `provider-elmosanat`
(HTTP) and `MockProvider` (fixtures) are adapters. `app-core` holds every command as plain async
Rust with versioned DTOs, so it is fully testable without a webview; `app` (Tauri) is a thin
wrapper around it. A `dev-api` binary exposes the same commands over HTTP so the UI can run in a
normal browser during development.

**Tech Stack:** Rust 2024, tokio, axum (mock server, dev-api), reqwest, sqlx (sqlite), keyring,
argon2 + chacha20poly1305, rust_xlsxwriter + calamine, icu_calendar, Leptos 0.8 CSR + trunk, Tauri 2.

**Spec:** `CLAUDE.md` (working contract) and the design doc / canvas linked from it.

## Global Constraints

- All time math in `Minutes(i32)`; Persian digits only in `ui`.
- Never store passwords, cookies or tokens in SQLite, config files, logs or fixtures.
- Never auto-register punches; only submit requests the system offers.
- IPC DTOs are versioned (`v1` module): add fields, never rename or remove.
- Migrations forward-only; copy the DB file to `<db>.bak-<version>` before running pending ones.
- `rules` depends only on `domain`; the UI never calls HTTP except through `app-core`'s bridge.
- `thiserror` in libraries, `anyhow` only in binaries. `cargo clippy --workspace -- -D warnings` clean.

## Review Focus

1. Session expiry mid-sync (401) → re-login once with stored credentials, never lose cached data.
2. Malformed JSON / 500 / latency from the server → sync reports an error, store unchanged.
3. Month boundaries in Jalali (Mehr has 30 days, Esfand 29/30) → ranges built from icu, never hard-coded.
4. A day still in progress (open In, today) → not an issue, not counted in the month balance.
5. Re-running sync with no server changes → zero change events (idempotent diff).

---

### Task 1: Dates in `domain`

**Files:** `crates/domain/src/date.rs`, modify `crates/domain/src/lib.rs`

**Produces:** `Date { year: i32, month: u8, day: u8 }` (Gregorian, serde `"YYYY-MM-DD"`),
`JalaliDate { year, month, day }`, `Date::from_jalali(y, m, d) -> Option<Date>`, `Date::jalali()`,
`Date::weekday() -> Weekday`, `Date::add_days(i32)`, `DateRange { start, end }` (inclusive) with
`DateRange::jalali_month(y, m)` and `days()`. `Punch` gains `date: Date` and `source: PunchSource
{ Device, Manual }`. New `Leave { id: String, date: Date, kind: LeaveKind, status }`,
`LeaveKind::{ Hourly { start, end }, Daily }`.

- [ ] Tests: 1 Mehr 1405 = 2026-09-23 and is a Wednesday; Mehr 1405 has 30 days; Esfand 1403 has 30 (leap), Esfand 1404 has 29; serde round-trip.
- [ ] Implement with `icu_calendar::{Date, Iso, cal::Persian}` via rata die. Commit.

### Task 2: Month evaluation in `rules`

**Files:** `crates/rules/src/month.rs`, `policy.rs`, `policy.toml`

**Produces:** `DayKind::{ Work, Telework, Weekend, Holiday }`, `classify(&Policy, Date, &[Date]) -> DayKind`;
`DayStatus::{ Future, InProgress, Off, DailyLeave, Done(DayOutcome) }`;
`evaluate_day(&Policy, &DayInput, today: Date, holidays) -> DayStatus` where `DayInput { date, punches: Vec<Punch>, leaves: Vec<Leave> }`;
`Issue { date, kind: IssueKind }` with `IssueKind::{ UnpairedPunch, NoPunches, InvalidLeave, WorkOnDayOff, PendingRequest, RejectedRequest }`;
`MonthSummary { days: Vec<(Date, DayKind, DayStatus)>, balance: Minutes, leave_used: Minutes, issues: Vec<Issue> }`;
`evaluate_month(&Policy, inputs, today, holidays) -> MonthSummary`. Policy gains `daily_leave = "9:00"` (UNCONFIRMED, see open questions).

- [ ] Tests: Thursday → Weekend; Tuesday → Telework; holiday wins; future day excluded from balance; today with open In → InProgress (no issue); past workday no punches → NoPunches issue; daily leave → 0 and `daily_leave` minutes of quota; punches on Friday → WorkOnDayOff issue, excluded. Commit.

### Task 3: `provider` crate + `MockProvider` + fixtures

**Files:** `crates/provider/src/{lib,mock}.rs`, `fixtures/mehr-1405/*.json`

**Produces:** the trait from CLAUDE.md; `Credentials { username, password }` and `Session { token, user }` with redacted `Debug`;
`Request::{ HourlyLeave { date, start, end, note }, ManualPunch { date, at, kind, note } }`; `RequestId(String)`;
`ProviderError::{ InvalidCredentials, SessionExpired, Network(String), Server(u16), Malformed(String) }`;
`MockProvider::from_dir(path)`, `MockProvider::from_persona(persona)`.

- [ ] Tests: login with fixture creds ok / wrong → InvalidCredentials; punches filtered by range; submit returns id and the request shows up as Pending. Commit.

### Task 4: `mock-elmosanat` sim mode

**Files:** `crates/mock-elmosanat/src/{lib,main,routes,wire,personas,state,faults}.rs`

**Produces:** `router(SimConfig) -> axum::Router`, `SimConfig { session_ttl, latency_ms, fail_rate, faults }`;
CLI `--mode sim|replay --port 8787 --session-ttl-secs --latency-ms --fail-rate --fault {500,malformed,expire} --dump-fixtures <dir>`.
Personas (usernames): `punctual`, `late`, `early`, `missing`, `telework`, `multi`, `leaves`, password `demo`.
Routes in `routes.rs`, JSON in `wire.rs` (a guess until HAR captures land): `POST /api/auth/login`,
`GET /api/attendance/punches?from=&to=` (Jalali `1405/07/01`), `GET /api/attendance/leaves`, `POST /api/requests`,
admin `POST /__admin/{approve,reject}/{id}`, `/__admin/clock`, `/__admin/reset`.

- [ ] Tests (tower `oneshot`): login sets cookie; expired session → 401; request starts Pending, admin approve → Approved; reset clears; `--fault malformed` returns invalid JSON. Commit.

### Task 5: `provider-elmosanat` + contract tests

**Files:** `crates/provider-elmosanat/src/{lib,wire}.rs`, `tests/contract.rs`, `tests/faults.rs`

**Produces:** `ElmoProvider::new(base_url: Url) -> ElmoProvider` implementing the trait.

- [ ] `contract.rs`: read-only, skips unless `ELMO_BASE_URL` set (creds `ELMO_USER`/`ELMO_PASS`).
- [ ] `faults.rs`: spawns the mock in-process: 401 → SessionExpired, 500 → Server(500), malformed → Malformed, latency within timeout ok. Commit.

### Task 6: `store` + `secrets`

**Produces:** `Store::open(path) -> Result<Store>` (backup + migrate), `Store::in_memory()`, `upsert_punches`, `upsert_leaves`,
`punches(range)`, `leaves(range)`, `last_sync()`, `set_last_sync`; `Config` (`config.toml`, `schema_version = 1`, base_url, username,
poll_secs, holidays (Jalali strings), annual_leave_quota, theme) with `Config::load_or_default(path)`/`save`.
`SecretStore` trait (`get/set/delete(account)`), `KeyringStore`, `EncryptedFileStore::new(path, passphrase)`.

- [ ] Tests: migration creates tables and backs up an existing file; upsert idempotent; config round-trip and unknown schema_version rejected; encrypted file round-trip, wrong passphrase fails, file has no plaintext. Commit.

### Task 7: `sync`

**Produces:** `Syncer::new(provider, store, secrets)`, `sync(range) -> Result<Vec<ChangeEvent>>`,
`ChangeEvent::{ PunchAdded, PunchStatusChanged, LeaveAdded, LeaveStatusChanged, Removed }`; re-login once on `SessionExpired`.

- [ ] Tests with `MockProvider`: first sync emits adds; second emits nothing; status flip emits StatusChanged; expired session re-logins; provider error leaves store untouched. Commit.

### Task 8: `io` (Excel)

**Produces:** `export_month(&MonthSummary, path)`, `import_punches(path) -> Result<Vec<Punch>>`, `FORMAT_VERSION = 1` in hidden `_meta`.

- [ ] Tests: export→import round-trip of punches; missing/newer `_meta` version rejected. Commit.

### Task 9: `app-core` + `dev-api`

**Produces:** `Core` with async commands returning `dto::v1` types: `today`, `month(y, m)`, `day(date)`, `issues`, `leaves`,
`simulate(exit)`, `sync_now`, `login(user, pass)`, `export_excel(y, m, path)`, `settings`/`save_settings`.
`dev-api` binary: `POST /invoke/{command}` with JSON args → JSON, CORS for the trunk dev server.

- [ ] Tests against `MockProvider`: today's earliest exit; month balance; day breakdown terms; login stores password only in secrets. Commit.

### Task 10: `ui` (Leptos) + `app` (Tauri)

Screens per the canvas: Today, Calendar, Day detail, Balance, Problems, Leaves, Simulator, Reports, Settings, Setup.
`api::invoke` uses `window.__TAURI__` when present, else the dev-api bridge. Persian digits + Jalali formatting in `ui::fmt`.
Tauri shell with tray + notifications; builds only once `libwebkit2gtk-4.1-dev` is installed.

- [ ] Unit tests for `ui::fmt` (digits, `−۳:۴۵`, Jalali month names). Manual check in the browser against dev-api. Commit.
