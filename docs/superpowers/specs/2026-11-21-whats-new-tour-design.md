# "What's new" and welcome slides (1405/08/30)

Asked: "when the new version is installed, pop up the new features with slides and interactive pages, like when you
freshly install Telegram (if you think it's ok)". Answered by the user: **after updates and on a first install**, with
**hand-picked highlights** (3–5 slides a version, each with a small live "try it"), not generated from the changelog.

## When it shows

- Config `tour_seen` (string, the app version whose slides were last closed; none before this feature). Read through
  `StatusDto::tour_seen`, written by the `set_tour_seen` command when the slides close (finished or skipped). Closing the
  app mid-tour shows them again next time.
- The app's version is the UI crate's `CARGO_PKG_VERSION` (the workspace version, bumped on release).
- **First install**: the window logged in from Setup in this run (`Ctx::joined`, set on a successful login) and
  `tour_seen` is none → the **welcome** slides. Closing them marks this version seen, so its news don't follow.
- **Update**: signed in, `tour_seen` differs from the version (none included: an update from a version before this
  feature) → this build's **news** slides; with no news slides, the version is marked seen silently.
- Never over another dialog: it waits while the confirm dialog (in view), the report, the lotus or the secret room is
  open, as the lotus does; the lotus waits for it in turn.
- Shown again on request: «تغییرات» has «نمایش تازه‌ها» (the news), Help has «آشنایی با شناور» (the welcome).

## The sheet

- A modal (joins `html.modal-open`, Esc, focus kept inside like the other dialogs). From the top: «رد کردن» in the corner;
  the art (an accent-tinted stage with the slide's icon drawn stroke by stroke and three small chips floating around it);
  title; one or two short lines; the slide's live "try it"; then the dots (each a button, the current one a pill),
  «قبلی» and «بعدی», which on the last slide is «شروع کن» (welcome) or «فهمیدم» (news). A slide may also have a link that
  closes the tour and opens its screen.
- Moving: the next slide comes in from the left (a right-to-left window), the previous from the right, with the app's
  spring; inside a slide the art, title, text and "try it" follow one another. ← next, → previous, Home/End, Enter next.
  A horizontal drag on the art of more than 60px turns the page. Reduced motion: no movement (the global rule).
- Colors and shapes from the tokens, so every skin restyles it; status colors only where they mean their status.

## Slides

Content is a static table in `ui/src/tour.rs` (`WELCOME`, `NEWS`). `NEWS` is this build's highlights, like the
changelog's «نسخه بعد»: at release, replace it with the next version's (or empty it). Copy follows the ux-writing rules
and the screens' own words.

Welcome (4):
1. «کی می‌توانم بروم؟»: try a time of arrival (a slider, 07:00–11:00, five minutes a step); the exit time with no
   deficit comes from `api::simulate` (rules, never computed in the UI).
2. «تقویم و تراز»: five sample cells in the status colors (کامل، کسری، مرخصی، دورکاری، تعطیل); pressing one says what it
   means. No numbers.
3. «مشکلات و ثبت سریع»: a sample «ثبت سریع» that ticks three made-up rows in, then says nothing goes to the system
   until you confirm. Marked «نمونه»; it calls nothing.
4. «مال خودت کن»: the skins as chips, applied live (`app::set_skin`); F1 and «گزارش مشکل» named.

News (this build, 5):
1. «منوی کلیک راست»: a sample day to right-click (or a button for the keyboard); a small sample menu opens in the slide.
2. «سبک‌ها»: the skin chips, live.
3. «یادداشت هر صفحه»: a sample «i» that opens a sample note; F1 named.
4. «یک مرخصی روزانه»: a real `fields::Select` with the whole-day kinds, choosing changes nothing.
5. «سامانه جدید»: art and text only.

## Not done

- No slides per skipped version: someone jumping two versions sees only the newest's.
- No sound, no video, no images from outside the app.
