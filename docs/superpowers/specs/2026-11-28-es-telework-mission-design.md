# A remote day as a mission (new system), and three icons

Asked 1405/09/07: "in the new system we have two options for remote work, one is submit in/out request, the other
one is submit mission, can you add this feature too? Make it configurable in the settings for submit which one, and
with a button before sending request that says want to submit as mission or not; also the icons … especially for
settings and when submit request running in the background, the `دیدن` button is better as an eye icon."

## What the system has (read 1405/09/07, at the office, read-only)

- `GET RegisterMission/WebGetMissionListByEmployeeIdForMissionRegistration?beginDate=1405/09/07` →
  `[{Id 10002, Name «دورکاری», MissionType 0, IsDefaultMission true}, {Id 10004, «ماموریت خارج از کشور», MissionType 1}]`.
  `MissionType` 0 is hourly («ساعتی», `MissionTypeInText`), 1 daily.
- `GET RegisterMission/WebGetMissionGroupPeriodRuleForMissionRegistration?missionId=10002&beginDate=…` →
  `IsRequestable true, MissionActivation true`, every other flag off (no attachment, subject, origin, cost).
- The user filed one themselves that day from the system: «دورکاری» 1405/08/26 08:00–17:00. It is in
  `GET MissionSheetsArchive/GetMissionSheetsArchiveGridData?beginDate&endDate&requestState=` as
  `{Id 4, MissionRegisterationId 4, LocalizedBeginDateInText «08:00 - 1405/08/26», LocalizedEndDateInText «17:00 - 1405/08/26»,
  BeginTimeInText, EndTimeInText, AcceptanceState 0 «ثبت اولیه», Name, MissionType 0, MissionTypeHourly true, DurationInText «9:00»}`,
  and «کارکرد» lists it on the day only as a flag (`MissionRequestFlagsWithId [{Id 4, Description «دورکاری - از ساعت 08:00 تا ساعت 17:00 - ثبت اولیه», AcceptanceState 0}]`),
  beside the day's own pending entry request. `RequestReason` was empty and the server took it.
- The body, from the mission form's code (chunk 2445, the dialog the «+» → ماموریت opens; never watched being sent):
  `POST RegisterMission/AddMission {MissionId, OperationType "add", MissionRegistrationId 0, MissionType, BeginDate,
  EndDate, BeginTime, EndTime, RequestReason, MissionSubject "", Description, DistanceOfSource 0, MissionResidenceTypeId null,
  MissionTransportTypeId null, InitialMissionCost 0, MissionTransportTypeReturnTimeId null, MissionMembersTypeId null,
  PersistBy "<BusinessPartnerId>", MissionRegistrationDetails [], EmployeeIds [], SelectedEmployeeIds [], PersistByMe true,
  missionRegistrationCostDetails [], AttachedFiles []}` (fields the form leaves `undefined` are left out). The site also has a
  telework calendar that ticks whole days (`GetTeleworkingList`, a body without times); Shenavar uses the form's body, since
  an hourly mission carries its times.

## Design

**Filing** (`provider-es`). `Request::Mission { date, start, end, note }`, a telework mission on one day. The adapter picks
the hourly type named «دورکاری» (else the system's default hourly one), checks its rule for that day, reads the mission
archive, returns a pending identical mission instead of filing it again and refuses over an approved one, sends the body
above, then finds the new row by diffing the archive's ids (as punches and leaves). Its reason is the note, else the type's
name («دورکاری»): Settings' reason «ثبت دستی تردد» is a punch's. The old system answers `Unsupported`;
`Capabilities::mission`, `StatusDto::can_mission`.

**Reading back.** A mission that isn't refused is read from the mission archive into `punches()` as an In at its start and
an Out at its end, `PunchSource::Mission`, with the archive's status. So everything that reads punches sees the day as in the
system: noted times stop counting, no `RemoteNotEntered`, «ثبت سریع» and the Excel import propose nothing for it, and a
mission's times are never "replaced" (they are the system's, like a device punch). Daily missions (no times) are left out
(logged): not a remote-day kind.

**Counting** (`rules`). A mission is presence. `pair_punches` pairs the mission punches on their own and the others as
before, and takes the union. If the others don't pair, it tries again without those inside a mission (inclusive): a lone
pending entry at 08:00 under a 08:00–17:00 mission (the real 08/26) is covered, not an unpaired punch. A day with only a
mission is a complete day.

**Requests and notifications.** Requests lists the period's missions under «ماموریت‌های دورکاری» (`LeavesDto::missions`),
read-only. A mission the system approves or rejects is one notification line («ماموریت دورکاری ۰۷/۱۴ از ۰۸:۰۰ تا ۱۷:۰۰»), not
an entry and an exit.

**Setting.** `config.remote_as_mission` (default off: in/out requests as before). Settings → محاسبه و دورکاری → درخواست‌ها:
a seg «ثبت روز دورکاری»: «ورود و خروج» / «ماموریت»; shown only while the connected system files missions.

**The send dialog.** When the system files missions and a row is a remote day (`remote_weekdays`/`remote_dates`) whose entry
and exit are both new (as for «مرخصی روزانه»), a switch «ارسال روزهای دورکاری به‌صورت ماموریت» above the rows, set from
the setting. On, such a row is one mission request (its first choice reads «ماموریت» with a briefcase instead of «ورود و خروج», and
its fields «شروع ماموریت»/«پایان ماموریت», in telework teal); off, two punches.
The preview checks it (future, later than now, not synced, day off, the day already has punches or the same mission). The
daily-leave choice still wins over it.

**Icons.** Settings: a gear (it was a sun). The background pill: an eye in place of «دیدن». «ادامه در پس‌زمینه»: a chevron
down (it looked like a download).

## Tests

`rules`: mission only → 0; lone entry inside a mission → complete; office morning then a mission without a return; a punch
outside a mission that doesn't pair stays `UnpairedPunch`. `provider-es`: the real archive row → two punches; the body;
filing against the es-replay mock (files once, finds its id, a second send returns the same id). `dto` golden.
