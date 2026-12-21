# ui/ — notes for the Leptos frontend

Loaded when working under `ui/`; the root `CLAUDE.md` (rules, hard rules, status colors) still applies.

## Design vs app (compared 1405/07/25; decided which is better)

Adopted from the artboards: the balance catch-up ("X more a day to end at zero"), action buttons
on each issue, leave balance in days + hours, request approval/rejection notifications, and (requested 1405/08/13)
the day detail's split view: `/day/…` is the calendar (`month::Month`) with `day::panel` beside it, past a divider that
resizes it like a window split (`split::Splitter`: drag, arrow keys, double click resets; the width is kept in
localStorage). Opening a day only narrows the calendar: its header, rows and cells don't change (legend under the grid,
one line per cell row, the cells' links don't scroll to the top). The cells follow the Calendar artboard (number in
a circle, the month's name beside the 1st, a dot and hours, a note) plus the entry–exit line asked for earlier; they
ease into hover, the day picked is ringed (no press-in), and a new period's cells come in one after another. No pending
dot or legend entry (pending counts like approved; 1405/08/19). The panel
also keeps the system's gross figures (under «جزئیات سامانه»), the punches and leaves with status, and the issues; the
policy's times are in the timeline zones and formula rows rather than a "rules used" list. The artboard's "a 09:50–10:20
leave clears the penalty" still loses to the rules (that leave is `InvalidLeave`). Kept the app's way:
- Today's ring shows overtime as a second lap (requested), not the artboard's core-hours arc.
- Settings don't edit holidays (the server's work calendar, then the built-in list past what it has entered:
  `app_core::build::holidays`). The rules they do edit since 1405/08/20 (asked): the «قوانین» tab
  (`pages::rules::RulesTab`) edits them as one draft with a sticky bar (save, undo, all defaults), since their times
  are checked against each other; a changed rule gets a dot and its default as a button; the window's two times fold
  open with its switch. Only what differs from `policy.toml` is stored.
- The tray is a native menu (text lines and actions); the artboard's rich popover isn't possible in OS menus.
Problems (`/issues`) follows its artboard (requested 1405/08/19): a tile per issue (icon and status tint), a kind line,
a title and a description with the day's own times (`IssueDto::first_in`/`last_out`/`leave_*`), one action; groups
«ترددها» and «درخواست‌ها», filtered by the toolbar's «همه / ترددها / درخواست‌ها». Its wording follows the rules, not the
artboard (pending counts; a no-punch day costs the whole day). Problems and the calendar have the blue «ثبت سریع»
(`quick::QuickButton`), which opens the confirm dialog with the proposals.
While it sends, «انصراف» becomes «ادامه در پس‌زمینه» (Esc and the backdrop do the same): the sheet shrinks away but stays
mounted (`Ctx::send_away`, `prop:inert`, no page lock), so the sending and its rows go on, and a pill at the window's
foot shows the progress, then the result (green, or orange with what didn't go); pressing it brings the sheet back. A
new batch while one is away only toasts. Until the checks come back the rows shimmer and «ارسال» (strict) says «در حال
بررسی…». The confirm dialog (`send.rs`) follows ConfirmSend: the server banner (test teal, real orange), rows with a ready ring,
a spinner, green/red/yellow results, the "unknown" warning; plus a row per day that can be edited before sending, the
period's balance before and after, and a progress bar. Strict batches (Excel, «ثبت سریع») block «ارسال» until every
check passes (red); others show the checks as yellow warnings. Focus moves into it and Tab stays inside. Help (`/help`) follows Guide (zones bar, formula terms,
examples table, three cards, questions, the app), with the old simulator's hours and timeline as «امتحان کن»
(`simulator::Playground`; there is no simulator screen). Since 1405/09/25 it is the whole day (`api::simulate_day`):
a «روز کاری / مرخصی روزانه / استعلاجی / [استعلاجی خانم‌ها] / بدون حقوق» seg, presets, the entry and exit sliders, up to
three breaks and three hourly leaves (`ClockInput` rows that come in one by one), the timeline with each stay and
leave, «در «مشکلات»» (what the day would raise, staggered in) and the formula with what the balance takes. The seg
is `.seg.wrap`: in Help's half-width column at full screen, five kinds wrap whole buttons to a second line (they used
to break their words out of the pill). The problems' count (`app::open_problems`) is red while one is critical
(`IssueKind::critical`), else yellow with dark figures: on «مشکلات», or with Problems in the calendar on the
sidebar's calendar item and the toolbar's problems button (`.tbb-count`). Today's two leave notes and the
wrong-direction line, the simulator's, and the balance's "not final" banner wear the phone's icons (`status::note_icon`).
The report dialog saves the zip through the save dialog (`ReportVia::Save`) instead of opening mail. The
disclaimer (`disclaimer::Gate`, 1405/09/25) is the whole window until it is accepted: `App` renders it in place of
`Screens` (the routes and dialogs), like the login, with Toast and the right-click menu only. It fits the window (`.disc-win`, 1.1.1: the
card was taller than the window, so the page scrolled under the title bar): only its points scroll, inside the card
(`.disc-scroll`, focusable, faded at the edges), the title, checkbox and buttons stay. Settings' tabs are in the toolbar (`Toolbar::lead`, the
artboard's top-left group), with a headline per tab and one column; on/off settings are switches (`fields::Switch`).
Checkboxes are the artboards' box (styled `<input type="checkbox">`, ui/style.css). Settings' «شروع دوره» is a
`.seg` of ماه شمسی (1) / دوره سامانه (21) / روز دیگر, which opens a day field (1–29, Persian digits, saved on change),
not a 29-item select. Each kind of issue has its own
tile color (missing exit blue, missing entry indigo, no punches gray, remote teal, invalid leave orange, rejected red,
pending yellow, day off purple). While a dialog is open the page is locked (`html.modal-open`). Entrance animations
use fill `backwards`, not `both`: a finished `both` keeps tall layers composited, and WebKitGTK then flashes them while
scrolling (the changes page). The calendar has no max-width beside a day's panel, so the divider follows the pointer.
Every UI change gets animations (entrance, state change, loading; asked 1405/08/20), from the keyframes in
ui/style.css where one fits. The drawings that move (`art.rs`, the same as the phone's `lib/ui/art.dart`; asked
1405/09/24) are SVG whose every animation is an entrance ending on the element's own style, so reduced motion shows them
finished: the issues page's all-clear, the requests page's empty lists, the burst on a send's check. The words live in the core's catalog (`core/text/*.toml`, the `text` crate; root CLAUDE.md «Texts»), not in `ui/src`.
Copy follows the ux-writing skill (rewritten everywhere 1405/08/20, CHANGELOG included): short, front-loaded
sentences, informal «تو», buttons as verb + object. Words: the server is «سامانه» (or «سرور آزمایشی»), never "real";
«دستگاه» is only the punch device, the computer is «رایانه»; the user's noted times are «یادداشت خودت»; core-hour
lateness and early leaving are «کسری ساعت ثابت», counted «دو برابر»; «ردشده», «تأییدشده» as one word. Errors say what
failed and what to do (`api::error_text` keeps the technical detail only for the system's refusal and internal
errors). The provider's and mock's Persian mirror the real server's own pages: never reword those.
Reports (`/reports`, the sidebar's «گزارشات و اکسل‌ها» (was «اکسل», renamed 1405/08/20), also from Balance and the calendar's «اکسل») follows its artboard: export range presets and dates, sheet
checkboxes, import with column mapping and a checked preview. Field ← column (the artboard draws column → field).
The import's rows are noted, or sent as manual punches (two choice cards; sending opens `send::confirm`). A workbook
with several sheets shows them as chips and reads none until one is pressed (they stay above an error too); the app
keeps the bytes (`PickedFileDto::token`), the preview carries every row that acts and at most 300 skipped ones (the rest
counted by reason under the table), and the table opens 200 rows at a time («نمایش ۲۰۰ ردیف بعدی»).
Files go through the system's own dialogs, asked from Rust (`tauri-plugin-dialog`, no JS permission): the export opens
a save dialog in Downloads with the name to change (`commands::ask_save_path`; closing it is `ExportDto::cancelled`,
no banner), and the import's «انتخاب فایل» is `pick_excel`, an open dialog filtered to Excel files that reads the file
(`PickedFileDto`) and refuses another extension. A third card, `SystemReport`, saves the system's own period report
(its print-out: `save_period_report`, PDF or Word, through the same save dialog) for the system's pay periods
(21 → 20) only, whatever period the user counts by. There is no `<input type=file>` any more (its `accept` list is only
a hint to the webview).
Balance (1405/08/26, asked) is not in the sidebar: only the calendar's toolbar has Excel and Balance (icons, after
`pages::PeriodNav`), and both open the period the calendar shows: `/reports?y=&m=` (Reports reads it: its export dates,
header and system report follow, `reports::Reports`' `asked`) and `/balance/:y/:m` (`/balance` is the current one, for
Today's link). Balance changes period with `PeriodNav` too. Under its counters it shows «میانگین ورود» and «میانگین خروج» (`format::avg_time`, over
complete days, as the Excel summary does). The whole-day leave kinds are one chip, «مرخصی روزانه» (Requests; one link in the
Day panel), with a «نوع مرخصی» `fields::Select` under it listing what the connected system files (`StatusDto::leave_types`,
`leaves::offered`; the old system: استحقاقی / استعلاجی / استعلاجی خانم‌ها; the new one adds استعلاجی بدون حقوق and بدون حقوق
and says «استعلاجی با حقوق», «بانوان»; hints under each); the overtime chip, the Day panel's link and the right-click row
hide while `can_overtime` is false (the new system);
hourly leave and overtime keep their chips. Asked later on 1405/08/26, after an earlier select for *all* kinds was
taken back; `Kind` has a variant per request (eight since the new system's unpaid kinds), only `Chip` folds them. The login page has a CSS-only
drifting backdrop (`.setup-bg`) under a frosted form, and no choice of system: the core finds it from the address.
Skins (`app::SKINS`, `set_skin`, `data-skin`, localStorage like the theme; Settings → ظاهر → «سبک»): seventeen (the
seasons, عشق, پینک اسپارکل, کروم هارتز, غروب شهر, ویندوز ۹۸/XP/۷, ترمینال, and the plain color looks نیلوفری / بنفش /
سبز ساده, which change nothing but the accent and a tint of page and glass), each with a light
and a dark variant keyed on `data-mode` (`app::apply_mode`: the theme setting resolved, «خودکار» following the OS and
watched by `watch_system_mode`). CSS in ui/style.css, `html:root[data-skin=…][data-mode=…][data-skin]` so it out-weighs the
theme and accent blocks. The four seasons set only ink, surface, page and accent (the rest is `color-mix`); the retro
ones (win98 = High Contrast Black by night, winxp = Royale Noir, win7 = smoked glass) read their chrome from `--sk-*`.
Tokens and surfaces only; status colors are never touched. Apple's HIG advises against an app-specific appearance
setting (`dark-mode.md`); the skins are the user's explicit ask, and «خودکار» stays the theme default.
Winter and fall animate (1405/08/27, asked): `season::SeasonFx` renders two always-present layers (`.sfx.snow`, `.sfx.leaves`;
~30 flakes, ~15 leaves, placed by a seeded xorshift, each piece's numbers as inline custom properties) that CSS shows only
under their own skin and moves with `<i>` falling and `<b>` swaying (a leaf's `::before` also flutters, drawn as an SVG mask).
`.win` is isolated under those skins (`.setup` always is) so the layer's `z-index: -1` sits above the background and
behind the content. Transforms and opacity only; under reduced motion the pieces rest at `--p`. Keep new skin effects to this pattern.
The Xmas skin (`data-skin="xmas"`, shares the four seasons' token block) adds two more layers to `SeasonFx`: `.sfx.lights`
(an SVG wire in swags, 100 wide so x is percent, with `<span>` bulbs placed on the same quadratic swag, each flickering on its
own beat) and `.sfx.stars` (gold sparkles drawn as a mask; «پینک اسپارکل» recolors them pink, and «کروم هارتز» redraws
the same spans as chrome hearts, with a sheen sliding over `chromehearts .win::before`). Settings' «پس‌زمینه‌ی متحرک» switch (`Ctx::motion`, only while
`season::skin_moves(skin)`) sets `data-motion="off"` on the root, which stops every `.sfx` animation and rests the pieces like
reduced motion; the lights stay lit. WebKit (2.52) doesn't create a piece's CSS animation again when its layer comes back from `display: none`
(winter → another skin → winter left the snow parked at the top), so `SeasonFx` checks a frame after each skin change
(`season::SKIN_EVENT`, sent by `app::apply_skin`) and on window focus and `visibilitychange` whether the shown layer's first
piece is running, and if not toggles `html.sfx-reset` (animation names away for one style pass), which starts them anew.
Rebuilding the elements doesn't work: Leptos patches a same-shaped view in place.
Drop-downs are `fields::Select` (asked 1405/08/26; replaced the native `<select>`s): a pop-up button whose list opens
from its edge with a spring, rows following one by one, the chosen row's check drawn, the chevron turning; focus stays on
the button (combobox/listbox roles, arrows, Home/End, type-ahead, Esc, Tab, outside press), it flips up near the window's
foot, and its colors are `--menu`/`--menu-ink`, so every skin has them. The list floats in the top layer (`popover="manual"`,
placed by `fields::float_place` from the button's box, 1405/09/07): a scrolling ancestor (the calendar's day panel, which is
`overflow-y: auto`) cut it off before. Placed once, it closes when the page scrolls under it or the window resizes; a webview
without popovers keeps the old absolute placement. The button is an `.input`, so skins that
restyle fields restyle it. Every screen's toolbar ends with the «i» note (`info::InfoButton`; F1; the text is in
`info.rs`, keyed by route; a dot until read, kept in localStorage `info-seen`).
Reviewed against the HIG 1405/08/26 (`apple-design`): label tokens raised to meet 4.5:1 (light label3 was 2.6:1, dark 3.3:1),
`prefers-reduced-transparency` and `prefers-contrast` answered, `Ctrl/⌘+,` opens Settings.
The right-click menu (`ctxmenu`, asked 1405/08/30) replaces the webview's (Back, Forward, Reload, «Open Link in New
Window»). One window listener, mounted in `App` (so Setup has it too), reads what was right-clicked: a text field gets only
cut, copy, paste and select all (the clipboard is read and written in Rust, `commands::read_clipboard`/`write_clipboard` over
`arboard`, since the webview won't let a page paste; text goes in with `execCommand('insertText')`, so the field's undo and
`input` event work, with `setRangeText` as the fallback); selected text gets «کپی»; a calendar cell (`data-day`,
`data-day-label`, `data-day-work`) gets its details and, on a work day, its requests' forms (prefilled links: nothing is sent
from the menu); and everywhere «ورودم/خروجم: الان» (`commands::note_now`: the tray's checks and wording, in a toast), sync,
the main screens (the one shown dimmed), back, the «i» note (`Ctx::info_ask`), the report (opened once the menu has gone, so
its picture doesn't show it) and Settings. Behind a dialog only the edit rows, and no menu at all where none apply. Shift +
right-click still gives the webview's own menu; the ContextMenu key and Shift+F10 open it at the focused element with the
first row lit. It uses the drop-down's surface (`--menu`/`--menu-ink`), opens leftward from the pointer and flips at the
window's edges (`place`, measured by layout size: the bounding box is the entrance's scaled one), and its rows come in one
after another. Its key handler is on the menu itself (this build doesn't delegate events), so stopping a key there keeps it
from the window's shortcuts (F1, Ctrl+,, the secret room's arrows).
The slides (`tour`, asked 1405/08/30, "like Telegram"): a modal sheet with «رد کردن», an art stage (the slide's icon drawn
stroke by stroke with `pathLength=1`, two breathing halos, three floating chips), title, text, the slide's live "try it" and a
row for its link (always there, so the sheet's height and its buttons don't move between slides), then «قبلی», dots and
«بعدی»/«شروع کن»/«فهمیدم». A slide comes in from its side (the next from the left), its parts one after another; ← and → turn
pages (right to left), a drag on the art too, Esc skips; its key handler stops what it doesn't use, so F1, Ctrl+, and the secret
arrows don't act behind it. The "try it"s are samples marked as such (a right-click demo with its own menu, since the real one
offers only copy behind a dialog; a sample «i»; a sample «ثبت سریع» that calls nothing) except the arrival slider
(`api::simulate`), the skin chips (applied for real) and the leave `Select` (from `leave_menu`, so the women's kind only for
whom it applies). Every end state is the element's own style, so reduced motion leaves it all visible. Opens by itself once a
version (`tour::due`, config `tour_seen`), never over another dialog; «تغییرات» and Help's toolbar open it again.
Birthdays (`party`, asked 1405/08/30): the user's own is a full-window celebration (a sky layer of confetti thrown from the
lower corners then falling, a slow rain, swaying balloons, a rainbow glow behind the card; a cake whose candles are the age's
digits, the title word by word since Persian letters join, «فوت کن» or a press on the cake blowing the candles out into smoke,
five firework rings and a second confetti wave; a press off the card throws a burst there). A colleague's is a card with a
greeting per colleague and «کپی پیام» (`api::write_clipboard`). Opens by itself once a day each (localStorage `party`; the user's own
while «تولد خودم» is on, the colleagues' card while Settings' «کارت تولد همکاران», `birthday_popup`, is), never over another dialog; Today's birthday line is a button that opens it again (`party::show`, which counts as shown that
day, so turning the card's switch on afterwards doesn't pop it up again). Party colors are decoration, never a status; under
reduced motion the sky is hidden and the cake and words stand still.
Every screen's toolbar has a back button (`app::BackButton`, history in `Ctx::trail`).
Dates are typed or picked from a month (`fields::DateInput`); clock times put in their own `:` (`fields::ClockInput`).
Not built yet: the Ctrl+K palette, Reports' PDF, Gregorian calendar toggle (Calendar and Setup), Balance's target
bars for the days left.
The design now agrees with the rules on the 09:50–10:20 leave («حساب نشد»).
Timelines (day panel, Help's «امتحان کن») draw presence in `--presence` (blue, asked 1405/08/19) and hourly leave in
`--leave` (yellow, as in Balance's chart and the calendar); an unapproved entry is striped, since pending is yellow too. The drop-down's and the info note's surfaces are `--menu`/`--menu-ink`
(each skin sets them).
Requests' manual entries and exits (`leaves::PunchList`, asked 1405/08/23): a search field (folded: Persian, Arabic and
ASCII digits alike, ی/ي and ک/ك, no half-spaces; every word must match the kind, weekday, «۱۲ آبان», 1405/08/12,
08/12, 8/12, 08:30, 8:30 or the status), a «همه / ورود / خروج» seg and status chips with counts; rows striped by
their place among those shown (`class:odd` from a place memo, not `:nth-child`, so a filter only reshades kept rows),
entry indigo and exit blue as on Problems' tiles. Only this list; the leave and overtime lists are as they were.
The app's look (1405/08/23; the accent picker removed 1405/09/11, the color merged into the skins): a skin carries
the accent (`--accent`), and may tint `--page` and `--glass`; status colors never change. Changes cross-fade through
`html.theme-fade`. The
lotus popup (`lotus.rs`) is a hand-drawn SVG: petals open from upright to their angle, back ones first, over rippling
water; it floats and glows, motes rise. Reduced motion leaves it standing open. The secret room (`secret.rs`) opens on
↑ ↑ ↓ ↓ ← → ← → (not while typing; keys never swallowed): arrows at the foot light up from the fifth key, burst
on the last, pixels fly out, and the sheet springs in with the colors and the sounds (radio rows, a play button that
turns into bars, the user's own file). Both join the `modal-open` lock, Esc and the focus trap like the other dialogs.
The account card (`profile::card`, 1405/09/08): on the new system it also has پست سازمانی (with گروه کاری, قسمت and the birth
date) and a second group with شماره تماس and پست الکترونیکی, read left to right (`.pf-ltr`, a `<bdi dir=ltr>`); a row shows
only with a value, and the rows come in one after another as the card opens. Today has «مناسبت امروز، طبق سامانه»
(`profile::Occasions`) above the birthday line when the new system's navbar names the day, in the accent's tint (an
occasion isn't a status, so no status color).
The presence dot (asked 1405/09/28, both apps; the phone repo's `docs/specs/2026-12-19-presence-dot-design.md`): on the
sidebar's avatar (`profile::Presence`, `.presence`), red with «مزاحم نشو» (the core's `do_not_disturb`, the switch at the
top of the card and in Settings → اعلان و صدا; `reminder::notify` holds every notification of Shenavar's own back, while
`reminder::tell`, the answer to the user's own action, still shows) or the computer's own DND (`device_quiet`, the app's
`quiet.rs`: the running notification server's state on Linux, toasts off for all apps on Windows; `Ctx::device_quiet`),
green while the core's `reachable` is true, else an empty ring; the tooltip says it. `ping` every five minutes while the
window shows and on `window-shown`; syncs set `reachable` in between. A memo, so the dot pops in only when it changes.
Experiments (1405/09/16, asked; `exp.rs`, Settings' sixth tab «آزمایشی»): four switches, off by default, kept in
localStorage (`exp-requests-in-calendar`, `exp-issues-in-calendar`, `exp-excel-hidden`, `exp-shenavar-titlebar`) and read
by every screen through `Ctx::exp`, so turning one on changes the layout at once. «درخواست‌ها داخل تقویم» takes that link off
the sidebar and puts the form in a day's panel (`leaves::RequestForm` with `compact`: the same form as `/requests`, no
headline, no queue list and no «محور تردد», since the panel draws that day's timeline already) and the period's list in the
column beside the calendar (`leaves::RequestsPanel`, opened by a toolbar button that is an `<A>` to the calendar itself so
an open day makes way; picking a day closes it). «افزودن به صف» stays in the compact form; `send::QueuePill` at the window's
foot opens the confirm dialog for the queue (not on `/requests`, whose queue list says the same; a canceled send keeps the
queue). With this switch on, the right-click menu's day items open `/day/…?kind=…` (`ctxmenu::Target::exp_requests`) and
the panel's form starts on that kind (`day::panel`'s `kind`). «مشکلات داخل تقویم» does the same for `issues::IssuesPanel`
(the screen's list and filter). «اکسل پنهان در نوار کنار» takes «گزارش‌ها و اکسل» off the sidebar; the calendar's Excel
icon still opens it. «نوار عنوان شناور» is the other way round: the system's bar is the default, and the switch draws
`titlebar::TitleBar` and asks Rust to undecorate the window (`commands::set_native_titlebar(!on)`, applied at startup
too). The toolbar buttons are icons only, named in `title`/`aria-label`.
The day panel's sections are `<details>` (`day::remember` keeps each open or closed, localStorage `day_sec_*`;
«جزئیات سامانه» starts closed). A manual punch or a single-day leave still waiting has «ویرایش» (the compact form,
prefilled, in place of the request links) and «حذف» (the confirm dialog) there; a multi-day leave and a mission only
in «درخواست‌های من», which handle them whole.
The widget (`widget.rs`, asked 1405/09/14): a second window (`reminder::toggle_widget`, label `widget`, capability
`app/capabilities/widget.json`) with the same page mounted as `Widget` instead of `App` (`main.rs` reads the window's
label; the theme and skin are applied before either mounts). Frameless, always on top, out of the taskbar; opened and put
away from Today's toolbar, the tray's «ویجت امروز» or our title bar's panes button. It holds today's headline, the
day's progress bar and the period's balance, refreshes on `synced`/`changed` and every 30 s, and its bar drags the window
(`data-tauri-drag-region`). It reads only `today` and `day` (for `policy.required`): no writes.
The calendar has two layouts since 1405/09/16 (asked): the month grid it always had, and the same days as a sheet like a
spreadsheet (`month::sheet`, `.calsheet`: a header row of روز/تاریخ/وضعیت/ورود/خروج/کارکرد/نتیجه/یادداشت, one row per
day, zebra stripes by place among those shown). The sheet is searched as you type (`leaves::fold`/`matches`, as the
punch list) and filtered by status or kind (کاری، کسری، ناقص، مرخصی، تعطیل، دورکاری) with a «۱۲ روز از ۳۰» count and a
«پاک کردن فیلترها» empty state; its search and filter live in `month::Month`'s signals, so switching layouts or opening
a day keeps them. A row is an `<A>` to the day with the cells' `data-day` attributes (`day_attrs`), so the right-click
menu works on it; a missing time is dashed gray, today's date wears the accent pill. The toolbar's button after
`PeriodNav` switches layouts («نمایش جدولی» / «نمایش خانه‌خانه»); the choice is kept in localStorage `cal_rows`.
With «درخواست‌ها داخل تقویم» on, the requests' toolbar button wears the sidebar's umbrella (`app::ICON_LEAVE`).
Help (`/help`) was rewritten the same day: the app's own icon heads it, «نشانه‌ها و رنگ‌ها» draws the buttons with
`app::Icon` (the shapes the app itself uses: `month::ICON_ROWS`, `send::ICON_SEND`, `app::ICON_MENU` for the
right-click menu as the slides draw it) and every day color with its `.dot` (a day off as its gray swatch), and «یک
درخواست چه مسیری دارد» spells out form → review → send.
