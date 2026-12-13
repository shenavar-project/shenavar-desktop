# Filing manual punches in the new Elm-o-Sanat (1405/08/27)

Built from the user's own recorded filing (`fixtures/elmosanat-es-json/write/`, `docs/elmosanat-es-api.md`, Write paths).
Scope: **manual punch requests only** (entry and exit). Not built, and said so plainly: leaves, overtime permits, editing
and withdrawing (their capture is still to come).

## What the system does

- «+» of «تردد و کارکرد» sends `POST RegisterIo/AddIo` with `{DateTime: "yyyy/mm/dd HH:MM:SS", Type: 1|2, PersistBy: "<BusinessPartnerId>",
  PersistByMe: true, useCurrentDateTime: false, hasMobile: false, RequestReason, Description, Employees: [{key, value, text}]}`.
  An untouched form sends `Description: ""` (its state starts as an empty string), never `null` or a missing field, and never
  coordinates (those are the GPS check-in path the hard rules forbid). The reason may not be empty: the real server refused
  an empty one on the first real filing (see decision 4).
- The answer is `200 {Message, Data: null}`: **no request id**. The request is a row of `IoSheetsArchive/GetIoSheetsArchiveGridData`
  (state 0 «ثبت اولیه» = pending), not a punch: «کارکرد» and `Shared/GetEmployeeIoInRange` don't show it.
- The «درخواست ها» dialog's body (`OrgDateTimeInText`…) answers 417 here: never send it.

## Decisions

1. **Find the new request by diffing archive ids**, never by the answer. Before sending: read the archive; if a pending row for
   the same date, time and kind exists, return its id and send nothing (a request is never filed twice). After sending (any
   outcome except a 401, which means nothing was processed): read the archive again; a new `Id` matching date, time and kind is
   success whatever the answer said; none on a 2xx or a lost connection is `Unconfirmed`; none on another 4xx is `Refused` with the
   server's `Message`; none on a 5xx is `Server`. If that second read fails the outcome is `Unconfirmed`.
2. **The write is never resent.** A 401 means it wasn't processed: refresh the token and send once more.
3. **The archive's date range is unknown** (every capture used a whole year; a row has a punch date and a filed-on date, and which
   one `beginDate`/`endDate` filters isn't known). Always read from the start of the earlier of (the range's year, this year) to the end
   of the later one, then filter by punch date here.
4. `note` goes to `Description` (the UI sends it only when the user ticks «فرستادن توضیح به سامانه»). **`RequestReason` is never
   empty: the real server refused an empty one** (first real filing, 1405/08/27), so every request carries Settings' reason
   (`config.request_reason`, default «ثبت دستی تردد», one line of at most 100 characters, empty means the default;
   `AppCore::submit` puts it on the request, and the adapter refuses an empty one before sending).
5. `punches()` also returns the archive's open requests, so a request filed here (or in the system) counts everywhere, as the
   1405/07/29 decision says: states 3 and 7 are Rejected, every other open state Pending (`map::approval`), source Manual. State 2
   (approved) is skipped: approved punches come from «کارکرد». A row whose date, time and kind equal a «کارکرد» punch is dropped
   (the store's key would collide). Approved-in-the-archive-but-not-in-«کارکرد» stays deferred (it will simply be absent).
6. **A replacement is file-then-withdraw** (the Excel import, an edit row in the send dialog, «ثبت سریع»). With withdrawing
   unsupported that would leave two pending requests, so `StatusDto::can_withdraw` (new field, default false when absent) says
   whether the system can withdraw, and the send dialog refuses any batch with a withdrawal while it can't. Plain filings go.
7. Capabilities: `submit` true, `withdraw` false. Leaves and overtime permits answer `Unsupported` with a clear message before
   anything is sent.
8. Tests run only against `es-replay`; nothing in development touches the real system. The mock keeps its own archive (the captured
   rows plus what `AddIo` adds), accepts only the «+» body (the dialog's body answers 417, as the real server did), and answers
   `GetIoGroupPeriodRule` for any date. The real system sees the next filing only when the user presses «ارسال» in the confirm dialog.
