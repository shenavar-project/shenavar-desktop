# Desktop redesign: implementation plan

**Goal:** every desktop board of the redesign is built in the app, with its motion, and no feature is lost.

**Spec:** the canvas https://claude.ai/artifact/SBS9JcNiiU9Q55VgvdBmar (version 1798452421-9ee8). Local copy:
`~/Projects/shenavar-redesign/canvas/project/*.dc.html`, the same but for `Main`, where the user cut the percentage to
«۶۸٪». Take texts from those files, word for word (not from the `.py` scripts: `words.py` rewrites them afterwards).
Asked 1405/10/07: "start implementation new design for desktop do this fully and match everything with design, don't
forget to add animations, always add animations, the animations are the soul of the application."

**Approach:** keep the app's class and token names and give them the design's values, since the 17 skins hang on them.
CSS is split by screen under `ui/css/`. Built screen by screen, each with its motion, inline (no subagents), nothing
committed until the user asks.

## Constraints

- Figures come from the core; the UI only formats. Core hours come from the policy, never a fixed 10 and 16.
- Status: green good, yellow leave or waiting, red a problem (deficit included), sky blue remote, gray holiday, orange
  only a warning. Skins never change them.
- Liquid Glass on the control layer (side bar, toolbars, panels, menus, dialogs); cards, rows and numbers stay solid.
  The bent edge is Chromium only (WebView2); WebKit gets the same glass without it. The lens maps fit a 212px side bar
  and 36px capsules only.
- Catalog keys are not deleted or renamed (the phone reads them). New texts go to `core/text`.
- The disclaimer's points keep their words. No version bump. The panel's divider and the real server's banner stay.
- Motion: entrances play once, on first show or when a value changes, never after each sync; fill `backwards`; springs
  as CSS `linear()`; all of it off under reduced motion. The boards' `m-*` loops are 6s demos of one-shot motion.
- An ancestor with opacity, filter or mask kills a child's `backdrop-filter`: animate the pane itself.

## Review focus

1. A saved `settings-tab` of `exp` (gone) opens a tab that exists; `calc` is a tab again (below).
2. Someone who had switched a layout experiment off keeps it off after the default turns on: only from this version on;
   1.1.1 stored nothing for "off", so everyone starts with the new layout (the changelog says so).
3. Day bar labels that would touch (a late arrival near 10:00, a leave time near 16:00) don't overlap.
4. A day note never reaches a request, the log or the problem report's zip.
5. A day left out of the balance changes the balance here only, on every screen, the widget and Excel alike.

## Steps

| # | Boards | Files | Core | Motion | Done |
|---|---|---|---|---|---|
| 1 | System*, SkinWinter, CalendarScrolled | `css/{tokens,glass,controls,shell,skins}.css`, `app.rs`, `fields.rs`, `water.rs` | | switch 360ms spring, pill glide, pane pop | |
| 2 | Main, TodayDark, TodayNoEntry, TodayLoading, TodayFailed, TodayOffline, TodaySignedOut, ConnStates | `pages/today.rs`, `daybar.rs`, `profile.rs` | reachable states | bar fills, headline, count up | |
| 3 | TodayNotices | `notices.rs` | log of notifications, read state | bell, popover, rows | |
| 4 | Calendar, CalendarTable, CalendarScrolled, CalendarNoResults | `pages/month.rs`, `pages/day.rs` | day note, skip | cells, panel | |
| 5 | CalendarMenu, CalendarTableMenu, DayNote, SkipDay, SkipStates, BalanceSkip, NoteLate, NoteDone, NoteStates | `ctxmenu.rs`, `noted.rs` | note, skip | menu, badge | |
| 6 | CalendarProblems, CalendarNoProblems, ProblemKinds | `pages/issues.rs` | texts: «نیاز به اقدام» only | rows, all clear | |
| 7 | CalendarSettings | `pages/calset.rs` | | fold, chips | |
| 8 | CalendarRequests, ReqBalance, ReqKinds, CalendarForm, ReqForms, ReqQueue | `pages/leaves.rs` | | steps slide | |
| 9 | ConfirmSend, ReqStates, QuickFill | `send.rs`, `quick.rs` | | rows, progress, check | |
| 10 | Balance, BalanceDark, BalanceSkip | `pages/balance.rs` | running balance per day | tubes rise 400ms/15ms, line draws | done; tests pass |
| 11 | Reports, ImportExcel | `pages/reports.rs` | | steps | done; tests pass; narrow width not photographed |
| 12 | Settings, SettingsAccount, SettingsRules, SettingsNotify, SettingsLayout | `pages/settings.rs`, `pages/rules.rs` | | tab glide | done; update rows texts with 15 |
| 13 | Help, Simulator, About, Changes | `pages/{help,simulator,about,changes}.rs` | | details | done: `/simulator` is a page again; all 13 examples kept (4 shown, the rest folded); a page's note opens from its title, F1 or the right-click menu |
| 14 | Disclaimer, Setup, SetupStates, Tour, TourSteps, SmallSteps | `disclaimer.rs`, `pages/setup.rs`, `tour.rs`, `css/first.css` | | links between circles | done; SmallSteps' pairing and update with 15 |
| 15 | Profile, ProfileQuiet, PairPhone, ReportProblem, Update, WidgetTray, Birthday, BirthdayCard, SecretRoom | their files | details | done: `css/dialogs.css`; the tray menu in the board's order with a tick for «مزاحم نشو»; the widget's window 320×236 |
| 16 | all | docs, CHANGELOG, TODO, the three CLAUDE.md, `core/docs/decisions.md` | | | done, with the READMEs and their pictures |

Each step ends with: its boards compared at 1240×820, then 960×640, dark, reduced motion, WebKit; tests and clippy pass.

## Asked 1405/10/07, after steps 1–12 (the user's words win over the boards CalendarSettings, Balance and BalanceSkip)

| # | Asked | How | Done |
|---|---|---|---|
| A | dropped frames | measured in WebKitGTK (scroll, day panel, layout switch) before and after; transform and opacity only | done (numbers below) |
| B | «تنظیم تقویم» out of the calendar, back in Settings | `pages/calset.rs` as the tab `calc`; its toolbar button goes | done |
| C | no «تراز» page; its bars are the calendar's third layout | `cal_rows` = `rows`, `bars` or none; `/balance…` leads to that period's bars; the line, catch-up, left-out days and "not final" move with them | done |
| D | «اثر در تراز», leave and the sums under the calendar | under all three layouts | done |
| E | one leave button on a day, a drop-down for its kind | `day::Requests` | done |
| F | the day's bar in Liquid Glass | `axis::Axis` as a glass tube | done |
| G | the switches are not sharp | drawn without a scaled layer | done; checked zoomed in Chrome and WebKit |
| H | a noted day hatched blue, an incomplete one hatched | an overlay class beside `calgrid::fill`; grid, table, legend, Help | done; Help with 13 |
| I | the new logo everywhere | `scripts/make-icon.py` from `glass::Logo`'s shapes: `app/icons`, `ui/assets`, splash, About, Help, Setup, tray | done: `make icons` from `app/icons/icon.svg` |
| J | a transparent theme with a radius of one's choice | a skin with a see-through window; corner radius (all skins), see-through and blur as sliders | done; looked at in the real window (WebKitGTK): see-through, own bar with round corners, other skins opaque, dark, the widget |
| K | less like a web page | the arrow pointer, no selecting or dragging of the interface, no reload or zoom keys, native scrollbars | done: `native.rs`, `css/native.css`, the window remembers its size |
| L | more animations everywhere | with each part, once each, within A's budget | done: every screen, panel, menu and dialog checked by script for a part with no entrance or no reaction |
| M | an update says what was removed, moved or changed | groups in `CHANGELOG.md`, a "from → to" slide, the update sheet | done |

Order: A, then B–H, I–K, then steps 13–15, M last (against the released 1.1.1), then step 16.

### Frames a second (A)

"Before" is the redesign before this pass, not 1.1.1. The shipping build in WebKitGTK at scale 2, 1920×1080, on a headless compositor; a run varies by about 5.

| | before | after |
|---|---|---|
| grid scroll | 62 | 62 |
| a day opens | 42 | 45 |
| another day | 54 | 59 |
| scroll with the panel | 58 | 62 |
| a day closes | 50 (p95 51 ms) | 54 (p95 20 ms) |
| next period, the first time | 49 | 39–47 |
| next period, later times | not measured | 57–59 |
| to the table | 44 (p95 64 ms) | 48 (p95 43 ms) |
| table scroll | 40 (p95 40 ms) | 56 (p95 24 ms) |
| to the grid | 55 | 53 |
| to the bars, their scroll | | 54, 62 |

Measured again on the final code (1405/10/07): within 6 of the "after" column. The bars, and the clear look's see-through window,
were not. Changing the period is slow only the first time in a session. With every animation off that first change runs
at 57; the slide of the weeks and the sums under them cost about 5 between them, and no single one is the cause.

Opened a second time, a day costs one or two late frames (41 ms at worst), as many as with every animation off: it is the
grid's own layout. The first time in a session has one frame of about 100 ms.

## After the user tried it (1405/10/08, 2026-12-29)

What the user asked, in their words, and where each stands. Interrupted three times: go on from here.

- [x] "so more fps drop … not smooth animations": the rims were cut out with a mask and drawn on every frame; now a shadow and a
      gradient. 60 frames a second in WebKitGTK with the user's settings (dark, radius 160, sheet 674px).
- [x] "the calendar page in full screen is so much streched"; "calendar page have too much bugs".
- [x] "Remove that نمودار under the calendar page, just say روزی 0:53 بیشتر تا تراز ۰ and nothing else."
- [x] "so much empty space around of that screen in the calendar page"; "The new screenshots seems there's so much empty spaces":
      the calendar fills its window; «مشکلات» and «درخواست‌ها» have the chosen day beside the list; «تنظیمات» is narrower.
- [x] "It seems u removed liquid glass, please change it to liquid glass, but smooth, and no ai slop. More design, more animation,
      more smooth, more real software, less ai-slop."
- [x] "add a feature that they can measure and set how much they want liquid glass", then "research about best liquid glass
      design from apple and best practices and solutions" (read: glass on controls only, never on glass; one slider, the usual
      look in its middle, as iOS 27's; large panes more opaque; content goes on under the bars).

Then a review of the result (Claude's), and the user's "Can you fix this too?". Its list:

- [x] Bars: only the difference from the required hours, from a zero line.
- [x] Glass: the page runs under the toolbar (under the side bar too, until the user asked for that to go); no shine on tubes and switches.
- [x] «امروز»: the old layout ("bring back the old one"), the leaving time once and large.
- [x] «درخواست‌ها» and «مشکلات»: the list, and the chosen item's day beside it. «تنظیمات» narrower.
- [x] One color for worked hours; the accent only on what can be pressed.
- [x] Most entrances cut; the day growing into its sheet, months sliding, figures changing.
- [x] «شیشه‌ی سبک» is the low end of the glass slider.

- [x] "stronger glass in light mode": edge, shadow, a trace of color in the glass only.
- [x] "liquid glass animations too. research about it": press light, panes out of their button, beads that turn clear, shadow by
      what passes under.
- [x] "The liquid glass on the menu section why have seems something under it, please fix it": nothing lies under the side bar now.

And, for after it: "I want to sync data like notes between mobile and desktop, if they are in the same network … this should work in
the office network too, u can see mineparty95 project".

Then, the same day (each in `core/docs/decisions.md`, 1405/10/08; what holds now in `ui/CLAUDE.md`):

- [x] "the scroll in the most pages doesn't work": `overscroll-behavior` on `html`.
- [x] "the transitions … isn't so smooth", and the 13 points of the review the user passed on ("Fix these too").
- [x] The table from start to end, then back to newest first.
- [x] Memory: what WebKit kept of past screens is given back.
- [x] The calendar's page and its changes redone, pages arriving part by part, before and after pictures of what moved.
- [x] Memory again: finished animations are cancelled and pictures emptied (`glide::SPENT`), 1.4 → 0.9 MB for each time the sheet opens and
      closes. The rest isn't explained: it levels off with reduced motion, and still grew after 48 times with it on (`TODO.md`).
- [x] The Excel export's two sheets for one period; the import and the export looked through.
