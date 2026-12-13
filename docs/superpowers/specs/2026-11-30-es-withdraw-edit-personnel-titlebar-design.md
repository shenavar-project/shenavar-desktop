# New system: delete and edit requests, personnel info; a tester's leave report; «?» notes; period picker; title bar

Asked 1405/09/09 (2026-11-30), at the office until the network dropped mid-session. Decisions asked back the same day:
leaves and missions are edited with the system's own edit; punches by filing the new one and deleting the old; the
date picker pages by period everywhere; the window buttons sit on the right (macOS keeps its own on the left).

## 1. A tester's report: «ثبت مرخصی» refused (`shenavar-report-14050908-1615.zip`)

What the report shows (Windows, 0.5.0, the new system): `status.leave_types` is `[]`; the log has no
"weren't read" warning and no "left out" line (provider-es INFO lines do reach the log: the filter is `info,…`), so the
system answered the leave-type list (`WebGetVacationListByEmployeeIdForVacationRegistration`, which the site also calls
with no parameter) with an empty list for that account. `Shared/GetRemainVacationForChart` answered 500 for it in the
same minute. The account is probably not set up for leave on the new system yet (HR).

What made it worse is ours: `leaves::offered` read an empty list as "an older core" and offered the old system's four
kinds, so the tester could pick «مرخصی روزانه», which the adapter then refused in English («the system offers no Daily
leave to this account») under «خطای آخر».

Fix:
- `StatusDto` says whether the list is the system's own (`leave_types_listed: bool`, added): on the new system an empty
  list then means "none offered", not "unknown".
- `offered` returns nothing for the new system's empty list; Requests hides the hourly and whole-day chips (the form
  falls back to manual punch) and says «سامانه‌ی جدید برای حساب تو نوع مرخصی‌ای تعریف نکرده؛ از کارگزینی بپرس.»; the Day
  panel's leave link and the right-click leave rows hide too.
- The adapter doesn't keep an empty list for the whole sign-in (it is read again at the next sync), logs how many
  types it read, and never falls back to the built-in list on an empty answer (that would file a type the system
  didn't offer).
- `api::error_text` gives the refusal Persian words.

## 2. Personnel info («اطلاعات پرسنل»)

The site's avatar menu → «اطلاعات پرسنل» reads `GET Auth/GetUserInfo` → `Data.UserInfo.EmployeeInfo` and shows
FullName, EmployeeCode, JobPositionName (پست سازمانی), OrganizationChartName (چارت سازمانی), WorkgroupName (گروه کاری),
MobileNumber (شماره تماس), Email (chunk 3743, build 20260817100848). The rest of that answer is sensitive (a password
placeholder, national code, father's name, every permission), which is why it was never called. The user asked for it,
so it is called, with these limits:

- Read by a route of its own (`EsProvider::personnel`) into a struct holding only those seven fields, each read leniently
  (a string or a number). Its errors never carry the answer's text (a serde error can quote a value): a failure is
  "personnel info unreadable", status code only. It is never logged, never kept in `answers/`, and the mock's answer is
  written by hand.
- `home()` merges it over `GetUserProfile`: its values win where present (name, personnel number, job title, work group,
  phone, e-mail), and `Profile::org_chart` (new) carries چارت سازمانی. A failure leaves the profile as it was.
- The account card shows چارت سازمانی as a row beside پست سازمانی and گروه کاری (`ProfileDto::org_chart`, added).

## 3. Deleting requests on the new system

The «درخواست ها» screen's delete dialog (chunk 1201, module 16591) sends, for every request type, the type's mutation
with `{"Id": <row.Id>}`: leave → `EmployeePanelVacation/RemoveVacationRegisterationSheetGridData`, punch →
`IoSheetsArchive/RemoveIoSheet`, mission → `RegisterMission/RemoveMission`. (The leave edit dialog's own delete sends
`{"ids": [VacationRegistraionId]}`; Shenavar uses the screen's.) `map::remove_body(id)`.

`EsProvider::withdraw`:
- **Leave** (`Withdrawal::Leave { id, date }`): the `@day` suffix is dropped (one request covers all its days: deleting
  it deletes every day, the user said). The id must be a row of the leave archive that is still open (not approved,
  not refused); else nothing is sent.
- **Punch** (`Withdrawal::Punch { date, at, kind }`): the id is taken only from the punch-request archive: exactly one
  pending row of that day, time and kind, else nothing is sent. `RemoveIoSheet` takes **any** punch id (a device
  punch's too), so an id from anywhere else is never sent.
- **Mission** (`Withdrawal::Mission { date, start, end }`, new): exactly one open row of the mission archive for that
  day and those hours.
- After the write, whatever it answered, the archive is read again: the row gone is success; still there after a 2xx or
  a lost answer is `Unconfirmed`; another answer `Refused` with the server's words, a 5xx `Server`. Never sent twice.
- `Capabilities::withdraw` becomes true, so the send dialog's refusal of withdrawing batches lifts on the new system, and
  with it punch replacements (Requests' punch edit, the Excel import's and «ثبت سریع»'s replacing of a pending time).

Tested once for real (the user allowed deleting their day off of 1405/08/30): with the read-only guard armed for that one
route and body, then the archive read again. Until then it is built from the code alone. The first filled leave row it
shows settles `json::LeaveRow`'s names and whether `Id` and `VacationRegistraionId` agree.

UI: a multi-day leave is **one row** on Requests (its first and last day and the day count, `۳۰ آبان تا ۲ آذر · ۳ روز`),
both systems, and its «حذف» says it goes whole («حذف مرخصی روزانه ۳۰ آبان تا ۲ آذر، هر ۳ روز با هم»;
`RequestDto::WithdrawLeave` gains `until`). Missions on Requests get «ویرایش» and «حذف» while pending
(`RequestDto::WithdrawMission`, added).

## 4. Editing requests on the new system

- **Leaves and missions: the system's own edit** (the user's choice). `Request::Edit { old: Withdrawal, new: Request }`
  (provider) and `RequestDto::Edit { old, new }` (added; `old` is the withdrawal that names the request). The adapter
  finds the request as `withdraw` does, then:
  - leave → `EmployeePanelVacation/ModifyVacation` with the «درخواست ها» edit dialog's body (chunk 2876):
    `{Id: <VacationRegistraionId, else Id>, GroupGuid: <row's, else null>, RegionId: 0, Group: false, EmployeeId: E,
    EmployeeIds: null, RemoveAttechedPicture: true, VacationRegistrationId: 0, AttachedPictureContentType: "jpg",
    VacationId, VacationKind, VacationTypeId, BeginDate, EndDate, BeginTime/EndTime ("HH:MM", "00:00" for a whole day),
    RequestDate: today, RequestReason, Description, DontConfirmReq: false}` (`map::modify_vacation_body`);
  - mission → `RegisterMission/ModifyMission` with the mission form's edit body (chunk 2445): the add body with
    `OperationType: "edit"`, `MissionRegistrationId: <row's>`, `MissionLocationId: null` and `PersistBy` = the user id
    (the add sends the employee id) (`map::modify_mission_body`);
  - then the archive is read again: the same row now asking for the new days/hours is success; unchanged after a 2xx
    or lost answer `Unconfirmed`; else `Refused`/`Server`. Never sent twice. An edit to another leave type is allowed
    (the body carries the type).
  Never watched being sent: the user's first real edit is its test. `Capabilities::modify` (new; the new system only)
  and `StatusDto::can_modify` (added).
- **Punches: the new one, then the old one deleted** (as on the old system), now that withdrawing works.
- UI: `Replace::batch` sends one `Edit` when the system modifies and the replaced request is a leave or mission; else
  the new request(s) and then the withdrawal, as before. Multi-day leaves can be edited (the replaced request carries
  its last day). The confirm dialog names an edit «ویرایش مرخصی … ← …». `build::preview_requests` counts an `Edit` as
  its withdrawal plus its new request. A mission is edited in the Requests form (`Kind::Mission`: a date and hours, no
  chip; reached only from a mission's «ویرایش»).

## 5. «?» for the page notes

The toolbar's note button (`info::InfoButton`, and the login page's) shows «?» instead of «i»; its label stays
«درباره‌ی این صفحه». Every copy that named «i» says «؟» (the tour's slide, `info.rs`, the right-click row, CHANGELOG
text going forward, CLAUDE.md files).

## 6. The date picker follows «شروع دوره»

`fields::DateInput`'s pop-up pages by the user's period when `period_start_day > 1`: title «دوره آذر ۱۴۰۵» with
«۲۱ آبان تا ۲۰ آذر» under it, the period's days (the 1st of the next month marked with its month's name), arrows step a
period, «امروز» as before. With 1 it stays the Jalali month. One component, so every date field follows (Requests,
Reports). Also: «استفاده‌شده در …» on Requests names the period by `period_title` (the month it ends in).

## 7. A title bar in the app's colors

Like Chrome and Telegram: the window's top is Shenavar's own, in the theme and skin's colors, with «شناور» centered.

- Windows and Linux: `decorations: false`, a 36 px bar (`ui::titlebar::TitleBar`) at the window's top with
  `data-tauri-drag-region` (drag; double-click maximizes), «شناور» centered, and minimize / maximize-restore / close on
  the right (`dir=ltr` group; close turns red on hover). Tauri 2.12 resizes undecorated windows from their edges on both
  (`tauri-runtime-wry::undecorated_resizing`) and keeps the Windows shadow. Close goes through `CloseRequested`, so
  «با بستن پنجره» (hide to tray) still holds.
- macOS: native traffic lights over the bar (`TitleBarStyle::Overlay`, title hidden); the bar leaves them room.
- Colors from tokens (`--tb-bg`, `--tb-ink`, defaulting to the page and ink), each skin may set its own (win98 navy,
  winxp blue, win7 glass); hover and state changes animate; reduced motion respected.
- Settings → ظاهر: «نوار عنوان هم‌رنگ شناور» (config `custom_titlebar`, default on); off gives the system's bar back
  (`set_decorations` at once).
- Capability: `core:window:allow-start-dragging`, `allow-minimize`, `allow-toggle-maximize`,
  `allow-internal-toggle-maximize`, `allow-close`, `allow-is-maximized` for the main window. The bar calls them through
  `window.__TAURI__.window` (`withGlobalTauri`).
- Checked on Linux (Hyprland, XWayland) only; Windows and macOS are unverified here.

## Not in this slice

- Overtime permits on the new system (filing, edit, delete): still no overtime type for the account.
- `RegisterIo/ModifyIo` (it can change any punch): punches are edited by replacement.
