# The new system's leave types, and filing leaves there (1405/09/07)

Asked by the user: "the type of the days-off is different in the new and old system … we have different types of requests
in new system. So fix all of them", then, asked back, "build leave filing". Builds on the manual punch filing
(`2026-11-18-es-filing-manual-punch-design.md`) and `docs/elmosanat-es-api.md` (Leave types, Request lists, Write paths).

## What each system offers

| | old system (WebForms) | new system (es) |
|---|---|---|
| hourly leave | «ساعتی» | 10002 «مرخصی استحقاقی ساعتی» (VacationKind 0, quota 10002) |
| daily entitled | «استحقاقی روزانه» (type 2) | 10003 «مرخصی استحقاقی روزانه» (kind 1, quota 10002) |
| sick, paid | «استعلاجی» (type 3) | 10004 «مرخصی استعلاجی روزلنه با حقوق» (sic) |
| women's day | «استعلاجی خانم ها» (type 4) | 10005 «مرخصی بانوان روزانه» |
| sick, unpaid | – | 10006 «مرخصی استعلاجی روزانه بدون حقوق» |
| unpaid | – | 10007 «مرخصی بدون حقوق روزانه» |
| manual in/out | yes | yes (built 1405/08/27) |
| overtime permit | yes | its type list is **empty** for this account, so it can't be filed; not built |
| mission (ماموریت) | – | exists; its form was never opened, so its body is unknown: **not offered** |

## Decisions

1. **The menus follow the system.** `StatusDto::leave_types` (new, `#[serde(default)]`) lists the kinds the connected system
   files (the menus show them in one order whatever the system: hourly, entitled daily, sick, women's, unpaid sick, unpaid): the old system's four, or, for the new one, what `EmployeePanelVacation/WebGetVacationListByEmployeeIdForVacationRegistration`
   answers, each classified (`provider_es::map::leave_sort`): kind 0 = hourly; kind 1 sharing the hourly type's quota = daily;
   «بدون حقوق» with «استعلاجی» = unpaid sick; «بدون حقوق» = unpaid; «بانوان»/«خانم» = women's; «استعلاجی» = sick. A type it can't
   classify is left out (logged), never guessed into another. Read at sign-in and with each sync, kept in memory; until then
   (or if the read fails) the new system's built-in list (the six above) stands in. Empty from an older core: the UI keeps its
   own list.
2. **Labels are Shenavar's, per system**, not the system's verbatim names (one has a typo, all repeat «مرخصی»): on the new system
   «استحقاقی ساعتی», «استحقاقی روزانه», «استعلاجی با حقوق», «بانوان», «استعلاجی بدون حقوق», «بدون حقوق»; the old system's stay
   as they were. The women's kind still shows only for whom Settings' women's day is on (or when editing one).
3. **Unpaid leave is a new request and leave kind.** `Request::UnpaidLeave { date, until, note, sick }` (`sick`: the unpaid sick
   type), `LeaveKind::Unpaid`, the DTOs' `RequestDto::UnpaidLeave` and `LeaveKind::Unpaid`. Proposed by Claude, to be confirmed:
   an approved unpaid day is a whole-day leave, like sick leave: the day's result is 0 and it uses no quota (attendance doesn't
   owe the day; pay is payroll's). No yearly cap: the 3-day cap is the paid sick leave's. The old system answers `Unsupported`.
4. **Overtime follows the system too**: `StatusDto::can_overtime` (new, true when absent) is the capability `overtime`; while
   false, the Requests chip, the Day panel's link and the right-click row are hidden. False on the new system.
5. **Filing a leave on the new system** (`EsProvider::submit`): the «+» → مرخصی form of «تردد و کارکرد» sends
   `POST EmployeePanelVacation/AddVacation`. Its body is read from the site's code, never watched, so it is shaped like the
   captured `AddIo` from the same screen where the two differ in what the code shows (`PersistBy` and the one `Employees` entry
   are the employee's id as a string, as `AddIo`'s are):
   `{VacationId, VacationKind, VacationTypeId, VacationName, BeginDate, EndDate, BeginTime, EndTime, RequestReason, Description,
   AlternateVacationJobPositionId: null, PersistBy, PersistByMe: true, Employees: [{key, value, text}], AttachedFiles: []}`,
   dates `yyyy/mm/dd` (ASCII), times `HH:MM` for hourly and `null` for whole days. **`RequestReason` is never empty**: the note
   when there is one, else the type's own name. `Description` is the note. The first real leave the user files is the test
   (as with `AddIo`, whose first body was refused with 417 and filed nothing).
6. **Before sending**, `WebGetVacationGroupPeriodRuleForVacationRegistration?vacationId=` must not say `IsRequestable: false`;
   the leave archive (`EmployeePanelVacation/GetVacationRegisterationSheetsGridData`, read over `archive_window` like the punch
   archive) is read: a pending row of the same type and days (and times, for hourly) is returned and nothing is sent; an
   approved one is refused. **After**, the archive is read again: a new row whose first day matches is the request, whatever
   the answer said; none is `Unconfirmed` on a 2xx or a lost answer, `Refused` (the server's words) on another 4xx, `Server` on a
   5xx. Never sent twice (a 401 refreshes and sends once more, as `write` does).
7. **The leave archive's row shape is not known yet** (empty on every capture). It is read leniently (`json::LeaveRow`, every
   field optional): the id from `Id` or `VacationRegistraionId`, the type from `VacationId` or `Name`, the days from
   `LocalizedBeginDateInText`/`BeginDateInText` (and the end ones), times from `BeginTime`/`EndTime` or the localized text,
   state from `AcceptanceState`. A row it can't place is skipped with a warning when reading leaves, but **stops a filing**
   (`map::leave_archive_readable`; also an hourly row of that day without times, when filing an hourly leave): it might be
   the very leave being sent, so nothing goes rather than risk a second copy. Check it against the first real row.
8. **Open leave requests count** (1405/07/29: pending counts like approved): `leaves()` also returns the archive's rows that
   aren't approved (approved ones come from «کارکرد»), as the punch archive does; an hourly row without times is left out.
   So a leave just filed keeps «ثبت سریع» from proposing punches over it.
9. **Withdrawing and editing** stay unbuilt on the new system (no capture): a leave can't be replaced there, as before.
10. Tests run only against `es-replay`. The mock answers the rule for any type, keeps a leave archive of what `AddVacation`
    adds (row fields as decision 7 reads them), and takes only decision 5's body (417 otherwise, like `AddIo`).
