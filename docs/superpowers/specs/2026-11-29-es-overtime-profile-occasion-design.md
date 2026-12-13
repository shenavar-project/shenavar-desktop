# New system, from home: overtime archive, profile details, today's occasion (1405/09/08)

Asked: "do the TODO tasks I said yesterday right now … I don't have access to the new system, I'm at home". So this
is the part of `TODO.md` → «Requested 1405/09/07» that needs no office: built from what is already captured
(`fixtures/elmosanat-es-json/`) and what the site's code was seen to read (`docs/elmosanat-es-api.md`). Nothing is
sent to the real system; every new read is a route the site itself calls on its own screens.

Also settled by the user today (asked): unpaid leave owes nothing (as built), a mission's hours count as presence
(as built), and the "day-off drop-down" item is fixed.

## 1. Overtime permits on Requests (new system)

`EsProvider::overtime_requests` reads `POST DailyExtraWorkPermission/GetExtraWorkRegisterationSheets` with
`beginDate`, `endDate` (the `archive_window` of the range, as every archive) and `requestState=""`, body `{}`. The
row was never seen filled (the account has no overtime type, so the archive was empty on every capture); its fields
come from the «درخواست ها» grid's columns (chunk `1201`): `Id`, `PermissionTypeInText`, `LocalizedExtraWorkDate`,
`ExtraWorkValue`, `LocalizedBeginDateTimeDateInText`, `LocalizedEndDateTimeDateInText`,
`LocalizedAcceptanceStateInText`, plus `AcceptanceState` (the punch archive's real row carried it though its grid
didn't list it). Every field is optional (`json::ExtraWorkRow`).

`map::overtime_of` makes a permit only from what the row says: the id; the day from `LocalizedExtraWorkDate`, else
from the begin text; the times from the begin and end texts (the first `H:MM` in each, either order with the date,
as `day_and_time` reads the mission row). The status is `AcceptanceState` by `map::approval`, else the state's text
(«تایید/تأیید شده» approved, «رد شده…» rejected, anything else pending).

A row without an id, a day or both times is left out, and so is one whose times don't make a span on one day. A
daily permit (type 0, «روزانه») is a duration on a date with no times, so it is left out too. Faking its times
would draw «۰۰:۰۰ تا …» on Requests, and every number shown must be traceable. Only a count is logged. Showing
daily permits needs a duration field down to the DTO and a store column; build that once a real row shows its shape.

`Capabilities::overtime` stays false: it is what `StatusDto::can_overtime` shows (the filing chip), and filing is
not built (no overtime type for this account). Its doc comment said "reads the archive"; it now says "files". The
mock (`es-replay`) answers the archive's captured rows for any range, like the mission archive, so the app's
sync reads it whatever the range.

## 2. Profile details (new system)

The card at the foot of the sidebar (`ui::profile::card`) gets پست سازمانی (`JobPositionName`), شماره تماس
(`PhoneNumber`) and پست الکترونیکی (`Email`) from `TADashboard/GetUserProfile`, which Shenavar already reads for the
name. It also gets گروه کاری from «کارکرد» (`WorkgroupNameInText`, on every day, calculated or not; «عمومی» in every
captured period): the newest day up to today that names one, in the period around today. That period is usually
already in the 30 s cache, since the sync reads it just before. The read is non-fatal, except that an expired
session still ends it.

چارت سازمانی stays open: the only route seen with it is `Auth/GetUserInfo`, which is never called. Find the profile
card's own route at the office.

The fields go `provider::Profile` → `store::Profile` (serde defaults, so an older cached profile still loads; logout
clears it as before) → `ProfileDto` (added with `#[serde(default)]`, nothing renamed). The card shows a row only
when it has a value; for the captured account only the e-mail and the work group are filled. Phone and e-mail are
never logged. The old system's profile page has neither, so they stay empty there.

## 3. Today's occasion

`POST NavbarNotification/GetCalendarDayDescription {}`: the site's navbar reads it on «میز کار» for today. It
answered `[""]` on 1405/08/23. Shenavar reads it with the profile (`Home::occasions`), keeps the non-empty strings
with the day they were read (`store::Profile::birthdays_on`, the day the home page was read), and Today shows them
in a line under the birthdays, only on that day. Its answer was never seen filled, so a string is shown as it comes.
If a filled one turns out to be a date or a code rather than an occasion's name, drop the line. This is the "a line on
Today" part of «مناسبت‌ها». The calendar cells and the day panel need a year of occasions, from the screen's own
route, captured at the office.

## Still at the office

The first real leave and mission from Shenavar and their archive rows; an approved mission in «کارکرد»; the 08/26
entry to withdraw (the user's call); an overtime type from HR, then one real filing; چارت سازمانی's route; the
«مناسبت‌ها» screen's route and a year of it; `eslic`'s certificate chain.
