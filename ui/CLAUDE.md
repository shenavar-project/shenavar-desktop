# ui/ — notes for the Leptos frontend

Loaded when working under `ui/`; the root `CLAUDE.md` (rules, hard rules) still applies. What a screen does is in its
module's header (`//!`); here is what holds across them, and what was decided. Rebuilt 1405/10/07–08 from the redesign's
canvas (plan and its table: `docs/superpowers/plans/2026-12-28-desktop-redesign.md`; boards:
https://claude.ai/artifact/SBS9JcNiiU9Q55VgvdBmar). The canvas gives looks and words, `rules` gives every number.

## What the user decided

- **One first read per screen** (the designer's note): a sentence or a figure as the headline, then the rest. Phrases, not
  sentences. Texts the user took out of a board by hand don't come back; words they typed stay, typos too.
- **Restyle or move, never drop** a feature.
- **Every change gets motion** ("the animations are the soul of the application"): state change, loading, leaving, and arriving again
  (taken out for a day on 1405/10/08, then: "add more animations, the animations is better, the user experience is so much better").
  What is asked for is more of it and smooth: a jump, a blank or a late start is what gets reported.
- **Say a thing once** ("the تراز section repeated third times"), and nothing stands beside the calendar but a day's sheet ("I think it's
  so annoying when next to the calendar"): a small row of boxes under it, as Today's week ("just like we had in the today page").
- Glass only on the control layer (side bar, toolbar capsules, sheets, menus, dialogs); cards, rows and numbers are solid, and
  bars, switches and tubes have no shine (a switch's, slider's or segment's bead is clear glass only while it is held).
  Light mode ("stronger glass in light mode"): a brighter edge and a deeper shadow on large panes (`--edge-l`, `--deep`), and
  color only in the glass (`--tone`, `--cast`), a trace; the page itself stays neutral gray.
  How much glass is the user's (`app::GLASS`, 0–100, `--gk`): 50 is the usual look, 0 has no blur (what was «شیشه‌ی سبک»).
- One color for worked hours, a neutral (`--presence`); the accent only on what can be pressed. `--w1` is the logo's blue alone. Blue was
  tried once more and taken back ("bring the timeline bar the newest design, the new one is better"); the line under a day's bar names its parts.
- Today says the leaving time once, large; its layout is the user's ("bring back the old one"). No balance line under the calendar.
- Status colors: green good, yellow leave, red a problem (deficit included), sky blue remote, gray holiday, orange only a
  warning. Skins never change them. A color never speaks alone: a word or a shape goes with it. Since 1405/10/08: what waits
  for an approval has a shape and no hue (the half-filled disc, `.dot.pending`); red has two levels (`f-bad` a day that waits for
  its user, `calgrid::asks`; `f-short` one only short of its hours); the noted blue is an indigo, remote work nearer cyan.
- Nothing is set below 12px (Persian): what doesn't fit is left out, not made smaller.
- The table is newest first, days to come in a card of their own. Start to end was tried and taken back (1405/10/08).
- The user's words won over the boards CalendarSettings, Balance and BalanceSkip (1405/10/07): calendar settings are a tab
  of Settings; there is no «تراز» page; its bars are the calendar's third layout, and «خلاصه‌ی دوره», one row of seven boxes, stands
  under all three (`balance::Sums`). The balance is the page's title alone (`month::Heading`), and under it what is left to do; one leave button on a day, with a drop-down for its kind.
- Settings don't edit holidays (the work calendar, then the built-in list). The rules they do edit are one draft with a bar
  (save, undo, defaults), since their times are checked against each other.

## Screens and layout

- Side bar: امروز, تقویم (with the problems' count, red while one is critical, else yellow), then تنظیمات, راهنما, درباره.
  Problems, Requests and Reports are over the calendar; Settings → «چیدمان» (`exp`, localStorage, on unless "off" is
  stored) puts any of the three back on the side bar, as a screen of its own. Both ways must keep working.
- `/month…` and `/day/…` are one screen (`month::Month`), so the calendar stays while its sheet (`panel`) comes, changes and
  goes. Three layouts, `cal_rows` in localStorage: none (grid), `rows` (table), `bars`; `/balance…` leads to the bars.
  The divider (`split`) resizes the sheet, by pointer or arrow keys. The bars are each day's difference from its required hours,
  up or down from zero, cut at 3 hours; a normal day is a tick (`balance/bars.rs`).
- Nothing lies under the side bar: one even pane. The calendar's days and the pages' cards were carried on under it for a day
  (1405/10/08), and the user: "why have seems something under it, please fix it". Don't bring that back. So the bar has no blur
  (work on every frame for nothing), but in «شفاف» and the skins with moving backgrounds. The page does pass under the toolbar.
- Problems and Requests as screens of their own put the chosen item's day beside the list from 1100px (`duo`): the calendar's own
  `DaySheet`, never a second day view. On the calendar's sheet they stay lists. Settings are 1080px wide, two columns at most.
- Cells (`calgrid`): the fill is the kind of day, a full office day has none; a day counted by a noted time is hatched
  blue, an incomplete one hatched gray. Table, legend and Help draw the same fills. No dot repeats a cell's word, and the legend
  names only what the period has.
- Settings → «ظاهر»: four looks at once, the chosen one always among them, the other fourteen in a fold (`look::front`).
- Today's answer, its bar and the rows; the bell (`bell`) lists the last 60 notifications (`reminder::keep`).
- Requests leave only from `send`: `send::confirm`/`open` show a card a day, the server, and the balance after. Put away while
  it sends, it goes on behind a pill (`send/pill`). «افزودن به صف» gathers requests for one sending.
- Settings → «حساب» lists the linked phones (`account::Phones`; `api::links`, `unlink`). One that brings something makes every screen
  read again through the app's `changed` event.
- Settings are six tabs in the toolbar: `account`, `calc`, `rules`, `notify`, `app` (the look), `exp` (the layout).
- A page's note (`info`) opens from its title (the arrow beside it says so), F1 or the right-click menu; at most 4 points and 95 words (tested).
- Right-click (`ctxmenu`) is Shenavar's own; Shift + right-click gives the webview's. Nothing in it sends anything.
- The slides (`tour`): `NEWS_FOR` is the version they are for; the first one shows what moved (`MOVES`), like the changelog's
  «جابه‌جا شد» («کجا بود ← کجاست», read by `changelog::item`), each in two pictures, the version before and this one (`shots`; asked: "use
  screenshots from previous versions to current version"). They are `assets/moved/*.webp`, 640×360, a demo persona's days in the default skin,
  light and dark, the thing ringed; `<!-- pic: name -->` under an item asks for its pair. Write «جابه‌جا شد» from the released version
  itself, run beside this one: three of its lines were wrong when written from memory. Take the pictures last.
- The widget is the same page in a second window (`main.rs` reads the label). It reads only `today` and `day`.
- Not built yet: a Ctrl+K palette, a PDF of Reports, a Gregorian calendar.

## Building blocks (use these, don't draw another)

`dialog::Dialog` (scrim, focus trap, Esc, leaves before it is removed) · `pop::Pop` (a pane that isn't a dialog) ·
`panel` (the sheet beside the calendar) · `fold::{Fold, Unfold}` · `fields` (`Select`, `Switch`, `Slide`, `DateInput`, `ClockInput`) ·
`wheel::Wheel` (a time) · `axis::Axis` (a day's hours in a tube) · `motion::{Count, Swap}` (a figure or a word that changes) ·
`glide` (things that change place) · `icons` (one picture, one meaning) · `art` (drawings, as on the phone).

## CSS

- `css/tokens.css` first, then `style.css` (what is older or shared), then a file per area; `css/skins.css` last. Class names
  are global: grep a new one first (a login class named `.first` once squeezed the calendar's cards).
- Tokens to use: `--r` (the user's corner radius: write `calc(14px * var(--r))`), `--gloss` (0 in skins without glass), `--see`
  (the clear look), `--t1`–`--t4` (below), `--bar-h` (36px under our own title bar: anything that sticks or measures `100vh` subtracts it),
  `--frame` (what the Windows skins draw around the page), `--sp` (the spring), `--ease-out`.
- `--sel` is a tint and `--on` its ink (only Windows 98's dark is solid, white on purple). A classic solid bar in menus is
  written for its skin.
- A skin (`app::SKINS`, 18, `data-skin` + `data-mode`) sets tokens and surfaces, in both modes. Moving backgrounds are `season`'s
  layers, transform and opacity only, stopped by «پس‌زمینه‌ی متحرک» and by reduced motion.
- «شفاف»: the window is see-through from its start or never (`commands::see_through`, `data-clear`), so choosing it offers
  «باز کردن دوباره». Until then the look lies on its own water. The widget stays nearly opaque: it lies over other windows' words.

## Motion

- Four times and three curves, the same in CSS (`--t1` 120 ms, `--t2` 180, `--t3` 280, `--t4` 440; `--ease-out`, `--ease-move`, `--sp`) and in
  Rust (`motion::{T1..T4, EASE, MOVE, SPRING}`). `EASE` is for what comes or goes: it covers 27% in its first 30 ms, a jump when a whole month
  goes that way. What was there and is there after goes by `MOVE`, a spring that starts slowly.
  The calendar's moves (month, layout, sheet, ring, bars) take `T3`, their pictures and the sheet's leaving `T2`: at `T4` they were slow (asked 1405/10/09). `tests/rhythm.rs` fails on another time, or on a height, margin or grid row that animates.
- What folds or leaves is laid out once: `glide::Around` measures what is beside it, the change happens, and it slides there by
  transform (`Unfold`, a settled problem, a row taken out, the closed banner). Never animate a height.
- A page's parts rise into place one after another as it opens (`glide::arrive`, 22 ms apart, over in 0.4 s, never from nothing), the way
  it goes (`data-way`), and small boxes in a row after them. Once: not again when a sync or a switch draws a part anew. A wrapper that
  only holds parts has its class in `HOLDS`. A settings tab comes 20px sideways (`data-side`).
- The day is asked for when the pointer goes down (`month::ahead`), so its words are there as the sheet grows.
- The calendar's changes never show a blank: what was there is a still picture (`glide::Picture`, a clone in a `.cal-leaf`) that fades off what
  is already in its place. The clone hangs outside its card: a custom property set there must be set on `.cal-leaf` too (the bars had lost their color). The month and the day on the sheet go a short way (`step`, 56–130px), not a whole width; the grid's cells glide when
  the sheet opens, the table and the boxes have new columns and fade. A figure counts to its new value (`motion::Count`; not on first show).
- `glide::begin` holds every animation until the frame after the change is drawn: the first frame after one is heavy, and a
  clock that runs through it shows the middle of the move first.
- A list that is filtered or searched: `glide::list(rows, beside, over)` before the change, `settle()` after it.
- What does enter (a row a sync added: class `new`) plays once. Fill `backwards`, not `both` (a finished
  `both` keeps layers composited, and WebKitGTK flashes them while scrolling). The end state is the element's own style, so
  reduced motion shows everything finished; `motion::reduced()` for what a script moves.
- Transform and opacity only while something scrolls or slides. A width that changes on each frame cost half the frames:
  change the layout once and `glide`.
- Glass moves in answer to something, never by itself (WWDC25 "Meet Liquid Glass"; asked: "liquid glass animations"): a press lights the pane
  from under the pointer and reaches the capsules beside it (`motion::glow`); a menu or a dialog springs out of what was pressed
  (`motion::from_press`), its content a moment later; a held bead turns clear; the shadow deepens while the page passes
  under it and goes when the window loses the keyboard (`data-away`).

## Traps

- WebKitGTK: `overscroll-behavior` other than `auto` on `html` or `body` stops the wheel on every page that scrolls as a whole.
  It is only in the Chromium block of `native.css`; `tests/page_scrolls.rs` guards it.
- WebKitGTK gives a layer's graphics memory back only while it draws, three seconds after the layer's last use. A page at rest kept
  the last few screens' (1.5 GB where 0.6 is needed): `motion::follow_rest` draws one pixel a few times once the user stops.
- WebKitGTK also keeps much of what a finished animation was for, and of a removed clone: `glide::begin` cancels what it started
  once it is over (after `SPENT`; one that runs longer is left alone, and kept), and a picture is taken
  apart once it is gone (`glide::empty`): whatever a script held keeps all that is in it until the next collection. Memory climbs for the first 100 or so
  openings of the sheet and then stays: measure at least 200, or it looks like a leak without end (it did, at 26 and 78).
  Measuring it, count the `.cal-leaf`s too: with another sheet width there were none, and the figure looked twice as good.
- WebKitGTK lifts a whole word by two pixels when its element ends in a tanwin («قبلاً» alone in a span): use another word there.
- `.sel` alone is a drop-down (`style.css`, `inline-flex`): a chosen row needs a `display` of its own.
- An ancestor with opacity, filter or mask kills a child's `backdrop-filter`: animate the pane itself, and mount a pane with a
  `Portal` when it would open inside another. Bent edges (`lens.svg`) are Chromium only; WebKit gets plain blur.
- WebKit: a scaled layer blurs a switch (draw it at size); a growing `box-shadow` repaints in strips and a small dashed border
  makes two arcs (use a box of its own, a conic gradient); an animation isn't created again when its layer returns from
  `display: none` (`season::SKIN_EVENT`).
- WebKit clips a composited layer at its own box: a `clip-path` with a negative inset shows nothing outside it. Widen the box and
  `overflow: clip` (`.cal-turn`).
- `overflow: hidden` on an ancestor stops `position: sticky`; use `clip`.
- Drop-downs float in the top layer (`fields::float_place`); placed once, they close when the page scrolls.
- While a dialog is open the page is locked (`html.modal-open`) and the window's keys rest.
- Tauri's dialogs are asked from Rust; there is no `<input type=file>`. The clipboard is read and written in Rust.
- `rules` counts a deficit as positive; `format` is the only place that flips it.

## Words

In the catalog (`core/text`, root CLAUDE.md «Texts»), by the ux-writing skill: front-loaded, informal «تو», a verb and an object
on a button. The server is «سامانه» (or «سرور آزمایشی»), «دستگاه» only the punch device, the computer «رایانه»; core-hour lateness
and leaving early are «کسری ساعت ثابت». An error says what failed and what to do (`api::error_text`). The Persian of the
provider and the mock mirrors the real server's pages: never reword it. `changelog::digits` keeps `Ctrl+1` and `F5` in Latin.

## Looking at it

`cargo tauri dev` against `make mock`. A change is looked at in WebKitGTK, not only Chrome; light and dark; 960×640 and
1240×820; reduced motion; one retro skin; and with Shenavar's own title bar on.
