# Drop-downs, one whole-day leave, page info, and a copy pass: design

Written 2026-11-17 (1405/08/26), after the user asked for: a better design and animation for every drop-down;
the day-off types merged into one «day off» with a drop-down to pick the type; a design review "with a UI/UX and
Apple-design designer", fixing what it finds; an info button on every page; and a better-UX-writing pass over every
text. "Surprise me."

## What the user said, and how it is read

- **"all of the drop-down buttons"**: the five native `<select>`s (Settings: sync interval, reminder before the exit
  time, birthday lead, women's-day lead; Reports: the Excel import's column picker). One component replaces them.
- **"move all of the day-off types into one-day off, then add a drop-down … which type"**: the three whole-day kinds
  (`استحقاقی روزانه`, `استعلاجی`, `استعلاجی خانم‌ها`: the system's own leave form types 2, 3, 4) become one chip,
  «مرخصی روزانه», on Requests, and one link in the Day panel; choosing it shows a «نوع مرخصی» drop-down. **Hourly leave
  stays its own chip**: it asks for times, not an end date, so it is not a "one-day" kind. If the user meant hourly
  too, it is one more option in the same drop-down (the component is generic).
- **Conflict with an earlier decision, flagged and superseded.** On 1405/08/26 the user took back a selector and then
  a custom menu for the leave kinds ("bring it back right now"). That attempt put *all* kinds in one select. This
  request is explicit, later the same day, and shaped differently (only the whole-day kinds fold, the other chips
  stay). It supersedes the "leave kinds stay one button each, no drop-down" lines in `CLAUDE.md`, `ui/CLAUDE.md`
  and the memory note, which are rewritten with it. If it is taken back again, the pre-change patch is in the
  session scratchpad and the change is confined to `leaves.rs`, `day.rs` and `fields.rs`.

## Design (Apple HIG, read for this: pop-up-buttons, pull-down-buttons, menus, popovers, offering-help, motion,
right-to-left, plus the always-load set)

### 1. `fields::Select` (a pop-up button)

`pop-up-buttons.md › Best practices`: "a flat list of mutually exclusive options"; "give people a way to predict a
pop-up button's options without opening it": the trigger shows the current choice and a chevron, so the choice is
visible closed. `menus.md › Toggled items`: "consider using a checkmark to show that an attribute is currently in
effect": the selected row carries a drawn checkmark.

- Trigger: `button[role=combobox]`, `aria-expanded`, `aria-controls`, `aria-activedescendant`. Focus stays on the
  trigger (the list is never focused), so the keys always reach it.
- List: `role=listbox`, rows `role=option` with `aria-selected`, an optional colored dot and a one-line hint
  (secondary text) under the label.
- Keys: Arrow Down/Up, Home/End, Enter/Space choose, Esc closes (`stopPropagation`, focus stays), Tab closes, a typed
  letter jumps to the next label that starts with it (type-ahead, cleared after 700 ms). Opening on Arrow Down/Up/
  Enter/Space from the trigger. Mouse: hover moves the active row, press chooses, a press outside closes.
- Placement: under the trigger, aligned to its start edge in RTL (`inset-inline-start`), flips above when there is not
  room below (measured on open), `max-height` with scroll for long lists (the column picker).
- Colors: `--menu` and `--menu-ink`, which every skin already defines, so all ten skins work; the skin blocks that
  restyle `.input` get `.sel-btn` / `.sel-list` too.
- Motion (keyframes with fill `backwards`, never `both`, for WebKitGTK; all stopped by `prefers-reduced-motion`):
  chevron turns 180° with a spring, the list scales/fades in from the trigger edge (`sel-in`), rows follow one after
  another (`--i`), the checkmark draws itself (`stroke-dashoffset`), the trigger's label slides in when the value
  changes, the list eases out on close (a short `leaving` state, closed by a timeout so reduced motion can't strand it).
- One shared helper, `fields::on_outside_press`, replaces the copy in `DateInput` and serves the popovers below.

### 2. One whole-day leave

- Requests: chips are «ورود و خروج دستی», «مرخصی ساعتی», «مرخصی روزانه», «مجوز اضافه‌کار». Under the third, a
  «نوع مرخصی» `Select`: **استحقاقی** (hint: «از سهمیه مرخصی کم می‌شود»), **استعلاجی** («از سهمیه کم نمی‌شود · تا ۳ روز
  در سال»), **استعلاجی خانم‌ها** (hint: «دوره‌ای یک روز»; offered only while Settings' women's day is on, or when
  editing one, as before). `Kind` keeps its six variants and `build`/`preview`/`Replace` are untouched: only the
  rendering changes. `?kind=daily|sick|women` still selects the chip and the type, so the Day panel, Problems, the
  lotus popup and the edit links keep working. The chip remembers the last type chosen in the form.
- Day panel: «درخواست برای این روز» goes from five links to four (the whole-day link is `kind=daily`); the type is
  picked on arrival, where its hints are.
- The request list keeps naming the specific kind (it is data, not a selector). The confirm dialog is unchanged.

### 3. Info on every page

`info::Info { title, lead, points, keys, more }` and a registry keyed by route (`info::for_path`). `Toolbar` renders
one round «i» button (after sync) that opens a popover (`popovers.md`: small, one at a time, closes on an outside
press or Esc, never used for a warning; `offering-help.md`: "directly relate the help you provide to the precise
task", "avoid explaining how standard components work", short). F1 opens it from anywhere (the platform's help key).
Content: what the page is for, what the numbers/controls mean in this app's terms (from the rules in `CLAUDE.md`,
never invented), the shortcuts that work there, and a link to Help (`«بیشتر در راهنما»`). The login page gets one too
(where the password goes: the system's keyring, never a file). Help itself, About and the changelog get one: short.

### 4. Review findings that are fixed here

Found in review (each cites the guideline it breaks; fixes are made, not just listed):

- Leave kinds were 5 flat links + 6 chips with two spellings of the same kind. Fixed by §2.
- The native selects ignore the skin on some webviews and cannot show a hint; fixed by §1.
- Icon-only toolbar buttons had no description of what the page is for. Fixed by §3.
- Copy: scripted scan for a missing half-space (` ها`, ` های`, `می `, `نمی `), mixed vocabulary against the glossary in
  `ui/CLAUDE.md`, buttons that are not verb + object, sentences over ~20 words. The provider's and mock's Persian is
  never touched (it mirrors the server). Strings that the core sends (`crates/dto/tests/golden/*.json`) change only
  with the goldens.
- Found while checking the built screens in the native window (all fixed):
  - Settings' «سبک» was a 10-segment control that wrapped with an orphan on a second line
    (`segmented-controls.md › Best practices`: "no more than about five to seven segments in a wide interface").
    It is now a `Select`, each skin with its one-line description as the hint.
  - The info note opened from F1 on a scrolled page showed only its bottom edge (the toolbar had scrolled away):
    opening now scrolls the button into view first.
  - The note painted *under* a page's switches: the toolbar's glass is a stacking context, so `.tb` is raised
    (`z-index: 6`, below the dialogs' 10).
  - A list wider than its button for short labels (a `min-width: 190px`): now exactly the button's width unless a
    hint needs more.
  - Requests' prefilled date was in Latin digits in a Persian-digit form; the same fact (the quota cost) was said
    three times (the list's hint, a grey row, the preview): the rows now carry only what the others don't.
  - The retro skins (Windows 98, Terminal) get square corners on the new list, rows and note.
  - The not-found screen was a dead end: it now links back to Today.
- Not changed, flagged at most: skins and the appearance setting (`dark-mode.md` advises against an app-specific
  appearance setting; the user asked for them), the lotus, the secret room, «گزارشات و اکسل ها» (the user's own name;
  only the half-space).

## Not building

A pull-down menu for the Day panel's leave link (a menu button that navigates): the Day panel keeps plain links, and
the type is chosen where its hints are. A glided highlight inside the list (macOS menus snap). Gregorian toggle etc.

## Checks

`make ci` (fmt, clippy incl. wasm, tests, goldens). Native window via the `devcheck` identifier and a scratch data
dir on the mock at port 8799, keys only: open each drop-down, arrow through it, type-ahead, Esc, Tab; the leave chip
and its types; F1 on each page; light and dark; two skins (win98, terminal); reduced motion.

## Addendum (same day): the designer's advice applied, and the sidebar

The user asked for the advice to be applied fully across the app, and for the designer's view on "the main buttons on
the right of the page": read as the **sidebar** (the app is right-to-left, so its main navigation sits on the right).

### Advice from the first review

1. **Calendar cells clip** («۸:۱۷ – ۱…», «۰:۲۴ اضاف…») when the Day panel narrows them. Each cell becomes a size
   container (`container: cell / inline-size`): below ~100px the entry–exit line shrinks and the note's word
   («کسری» / «اضافه‌کار») gives way to a sign (−/+), below ~76px the entry–exit line goes (it stays in the cell's
   title and aria-label, and in the panel beside it). No clipped digit anywhere.
2. **One-click sick leave in the Day panel** without the old buttons: «مرخصی ▾», a pull-down button
   (`pull-down-buttons.md`: "an Add button could present a menu that lets people specify the item", "a minimum of
   three items"): ساعتی, استحقاقی, استعلاجی, استعلاجی خانم‌ها (only when the women's day is on). Built as a mode of
   `fields::Select` (`menu` prop: a constant label, no check, choosing runs the action), so keys, flip and motion are
   the same.
3. **Live preview of a skin** while arrowing through its list: `Select` gets `on_preview`; Esc, Tab or an outside press
   put the saved skin back, Enter keeps it.
4. **«گزارشات و اکسل‌ها» → «گزارش‌ها و اکسل»** everywhere (the user's own name; changed on their instruction to apply the
   advice fully; one string each, easy to take back).

### The sidebar (HIG › Sidebars, Keyboards, Menus)

- Findings: (a) it can't be hidden (`sidebars.md`: "Consider letting people hide the sidebar", with a show/hide button
  or View-menu commands, and "consider automatically hiding … when its container window resizes"); (b) «ابزار» lumps
  work screens with the app's own (تنظیمات, راهنما, درباره); (c) the problems badge is a neutral gray pill, and its
  count is not in the link's accessible name; (d) no keyboard way between screens (`keyboards.md`: custom shortcuts
  "for only the most frequently used commands", modifiers in the system's order); (e) nothing to jump by name.
- Built: groups «کارکرد» (امروز, تقویم, مشکلات), «ثبت و گزارش» (درخواست‌ها, گزارش‌ها و اکسل) and, apart at the foot and
  above the profile, «برنامه» (تنظیمات, راهنما, درباره); a toggle in the sidebar's head and `Ctrl/⌘ B` fold it to an
  icon rail (width eases with a spring; labels fade; a count badge becomes a dot; the label is the tooltip). It folds by
  itself under 1040px wide until the user chooses, and the choice is kept (localStorage `side`). The badge is tinted
  with the deficit color and the link reads «مشکلات، ۲ مورد». `Ctrl/⌘ 1–5` open the first five screens (they use the
  key's code, so a Persian layout works), shown in each link's tooltip.
- Surprise: **`Ctrl/⌘ K`**, a command palette (`palette.rs`; it was on «Not built yet»): type to jump to a screen, sync,
  start a request, fold the sidebar, change the theme or a skin; Persian and ASCII digits fold together, arrows and
  Enter work, Esc closes, each row shows its shortcut.
- Not built: letting people reorder or hide sidebar items (`sidebars.md`: "when possible"): five fixed screens don't
  need it yet.
