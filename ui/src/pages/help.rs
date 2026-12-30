//! Help, after the board Help: how a day is counted (its hours on the axis, the formula as terms that
//! light what they mean), examples worked by `rules` (the `help` command), the days' colors as the
//! calendar draws them, a request's three steps, and the questions that come up. The rest of the
//! rules, every example with its figures and the buttons' names are folded under their cards. The
//! times come from the policy in effect, so nothing here can drift from the calculation.

use domain::Minutes;
use dto::{DayState, ExampleDto, HelpDto, LeaveKind, PolicyBounds, PunchKind};
use leptos::prelude::*;
use leptos_router::components::A;
use text::help as words;

use crate::api;
use crate::app::{Toolbar, fetch, show};
use crate::axis::{Axis, Bar};
use crate::fold::Fold;
use crate::format::{clock, num, result_text, span, weekday_name};
use crate::icons::{self, Icon};

#[component]
pub fn Help() -> impl IntoView {
    let help = fetch(api::help);
    view! {
        <Toolbar title=text::settings::more::HELP.into()>
            <button class="tbb" type="button" on:click=|_| crate::tour::open(crate::tour::Kind::Welcome)>
                <Icon d=icons::INFO/>{words::TOUR}
            </button>
        </Toolbar>
        <div class="body help">
            <h1 class="lt">{text::settings::more::HELP}</h1>
            {show(help, view)}
        </div>
    }
}

fn view(h: HelpDto) -> impl IntoView {
    let p = h.policy;
    let remote: Vec<&str> = h.remote_weekdays.iter().map(|d| weekday_name(*d)).collect();
    view! {
        {day(p, rules(p, remote.join(text::common::LIST_AND)))}
        <div class="cols even">
            <div class="set-col">
                {examples(&h.examples, p)}
                {menu()}
                <section>
                    <h2 class="cap">{text::simulator::TITLE}</h2>
                    <div class="grp">
                        <div class="row">
                            <span class="lbl"><span>{words::page::TRY_TITLE}</span><span class="hint">{words::page::TRY_LINE}</span></span>
                            <A href="/simulator" attr:class="btn pri">{words::page::TRY_OPEN}</A>
                        </div>
                    </div>
                </section>
            </div>
            <div class="set-col">{colors(p)}</div>
        </div>
        {steps()}
        {questions()}
    }
}

/// A whole hour as «۱۰», any other time as «۷:۳۰».
fn hour(m: Minutes) -> String {
    if m.0 % 60 == 0 {
        num(m.0 / 60)
    } else {
        clock(m)
    }
}

/// The day's hours, and the formula under them. A term under the pointer lights its hours.
fn day(p: PolicyBounds, rules: impl IntoView + 'static) -> impl IntoView {
    let hours = [
        words::formula::Entry {
            from: hour(p.float_start),
            until: hour(p.core_start),
        }
        .to_string(),
        text::simulator::timeline::Core {
            from: hour(p.core_start),
            until: hour(p.core_end),
        }
        .to_string(),
        words::day::ZoneExit {
            from: hour(p.core_end),
            until: hour(p.float_end),
        }
        .to_string(),
    ];
    let bar = |from: Minutes, to: Minutes, class| Bar {
        from,
        to,
        class,
        tip: String::new(),
    };
    let step = Minutes(8);
    let bars = vec![
        bar(p.float_start + step, p.float_end - step, "presence"),
        // What each term is about, seen while the pointer is on it (ui/css/help.css).
        bar(p.float_start, p.float_start + Minutes(60), "leave shows"),
        bar(
            p.core_start,
            p.core_start + Minutes(60),
            "penalty shows late",
        ),
        bar(p.core_end - Minutes(60), p.core_end, "penalty shows early"),
    ];
    let label = words::day::FORMULA.to_string();
    let ends = (p.float_start.0.div_euclid(60), (p.float_end.0 + 59) / 60);
    let term = |i: usize, class: &'static str, t: String| view! { <b class=format!("term {class}") style=format!("--i: {i}")>{t}</b> };
    let op =
        |i: usize, t: &'static str| view! { <span class="op" style=format!("--i: {i}")>{t}</span> };
    view! {
        <section class="grp guide-day">
            <h2>{words::page::DAY_TITLE}</h2>
            <div class="day-zones">{hours.map(|t| view! { <span>{t}</span> }).collect_view()}</div>
            <Axis bars core=(p.core_start, p.core_end) label ends/>
            <div class="terms" role="img" aria-label=words::day::FORMULA>
                {term(0, "presence", text::day::timeline::legend::PRESENCE.into())}{op(1, "+")}
                {term(2, "leave", text::day::timeline::legend::HOURLY_LEAVE.into())}{op(3, "−")}
                {term(4, "late", words::formula::late(hour(p.core_start)))}{op(5, "−")}
                {term(6, "early", words::formula::early(hour(p.core_end)))}{op(7, "=")}
                {term(8, "sum", text::calendar::table::column::WORKED.into())}
            </div>
            <p class="sub">{if p.core_double { words::formula::TWICE } else { words::formula::ONCE }}</p>
            <div class="guide-more"><Fold title=words::rules::TITLE.to_string()>{rules}</Fold></div>
        </section>
    }
}

/// Every other rule in effect, a name and a line each.
fn rules(p: PolicyBounds, remote: String) -> impl IntoView {
    use words::rules as w;
    let mut all: Vec<(String, String)> = vec![
        (
            w::WEEK.into(),
            if remote.is_empty() {
                w::WEEK_LINE.into()
            } else {
                w::week_remote(remote)
            },
        ),
        (w::RESULT.into(), w::result_line(span(p.required))),
        (
            w::EXIT.into(),
            if p.core_double {
                w::ExitCoreLine {
                    required: span(p.required),
                    core_end: clock(p.core_end),
                }
                .to_string()
            } else {
                w::exit_line(span(p.required))
            },
        ),
        (
            w::WINDOW.into(),
            if (p.count_from, p.count_until) == (Minutes::ZERO, Minutes::hm(24, 0)) {
                w::WHOLE_DAY.into()
            } else {
                w::WindowLine {
                    from: clock(p.count_from),
                    until: clock(p.count_until),
                }
                .to_string()
            },
        ),
        (w::BREAKS.into(), w::BREAKS_LINE.into()),
    ];
    if p.gap_free > Minutes::ZERO {
        all.push((w::GAP.into(), w::gap_line(num(p.gap_free.0))));
    }
    all.extend([
        (
            w::LONG_GAP.into(),
            if p.gap_needs_leave {
                w::LongGapLeave {
                    from: clock(p.float_start),
                    until: clock(p.float_end),
                }
                .to_string()
            } else {
                w::LONG_GAP_LINE.into()
            },
        ),
        (w::OVERLAP.into(), w::OVERLAP_LINE.into()),
        (w::MORNING.into(), w::morning_line(clock(p.float_start))),
        (
            w::EVENING.into(),
            if p.evening_leave_enabled {
                w::evening_line(clock(p.float_end))
            } else {
                w::EVENING_OFF.into()
            },
        ),
        (w::MIDDAY.into(), w::MIDDAY_LINE.into()),
        (w::QUOTA.into(), w::quota_line(span(p.daily_leave))),
        (
            w::late_entry(clock(p.core_start)),
            w::LATE_ENTRY_LINE.into(),
        ),
        (w::INCOMPLETE.into(), w::INCOMPLETE_LINE.into()),
    ]);
    if p.no_punches_deficit {
        all.push((w::NO_PUNCHES.into(), w::no_punches_line(span(p.required))));
    }
    all.push((w::NO_GUESS.into(), w::NO_GUESS_LINE.into()));
    all.into_iter()
        .map(|(name, line)| {
            view! { <div class="row"><span>{name}</span><span class="sub">{line}</span></div> }
        })
        .collect_view()
}

/// «۸:۰۰ تا ۱۲:۰۰ و ۱۳:۰۰ تا ۱۷:۳۰», «۸:۰۰ تا ؟».
fn times(e: &ExampleDto) -> String {
    let mut punches = e.punches.clone();
    punches.sort_by_key(|p| p.at);
    let mut out = Vec::new();
    let mut open = None;
    for p in punches {
        match (p.kind, open) {
            (PunchKind::In, _) => open = Some(p.at),
            (PunchKind::Out, Some(a)) => {
                out.push(
                    text::common::date::Range {
                        from: clock(a),
                        until: clock(p.at),
                    }
                    .to_string(),
                );
                open = None;
            }
            (PunchKind::Out, None) => out.push(words::example::no_entry(clock(p.at))),
        }
    }
    out.extend(open.map(|a| words::example::no_exit(clock(a))));
    out.join(text::common::LIST_AND)
}

fn leave(e: &ExampleDto) -> Option<String> {
    match e.leave {
        Some(LeaveKind::Hourly { start, end }) => Some(
            text::day::timeline::Leave {
                start: clock(start),
                end: clock(end),
            }
            .to_string(),
        ),
        _ => None,
    }
}

/// The part of the day the window leaves out: «شروع حساب از ۷:۳۰».
fn cut(e: &ExampleDto, p: PolicyBounds) -> Option<String> {
    let first = e.punches.iter().map(|x| x.at).min()?;
    let last = e.punches.iter().map(|x| x.at).max()?;
    if first < p.count_from {
        Some(words::examples::from_window(clock(p.count_from)))
    } else if last > p.count_until {
        Some(words::examples::until_window(clock(p.count_until)))
    } else {
        None
    }
}

/// What the day comes to: its dot, and the words.
fn verdict(state: &DayState) -> (&'static str, String) {
    match state {
        // Late with no leave: the balance takes the whole day until one is filed.
        DayState::Complete {
            counted: Some(_), ..
        } => ("deficit", words::examples::ACT.into()),
        DayState::Complete { breakdown: b, .. } => (
            match () {
                () if b.result <= Minutes::ZERO => "approved",
                () if b.late + b.early > Minutes::ZERO => "core-deficit",
                () => "deficit",
            },
            result_text(b.result),
        ),
        _ => ("missing", text::calendar::cell::INCOMPLETE.into()),
    }
}

/// The four the card opens with: a day that comes out even, one that needs a leave, one the window
/// cuts and one without its exit, in the order they come.
fn first_four(all: &[ExampleDto], p: PolicyBounds) -> Vec<usize> {
    let kinds: [&dyn Fn(&ExampleDto) -> bool; 4] = [
        &|e| matches!(e.state, DayState::Complete { breakdown: b, counted: None, .. } if b.result == Minutes::ZERO),
        &|e| {
            matches!(
                e.state,
                DayState::Complete {
                    counted: Some(_),
                    ..
                }
            )
        },
        &|e| {
            matches!(e.state, DayState::Complete { breakdown: b, .. } if b.doubled == Minutes::ZERO)
                && cut(e, p).is_some()
        },
        &|e| matches!(e.state, DayState::Incomplete { .. }),
    ];
    let mut out: Vec<usize> = Vec::new();
    for is in kinds {
        out.extend(
            all.iter()
                .enumerate()
                .position(|(i, e)| is(e) && !out.contains(&i)),
        );
    }
    out
}

/// «حضور ۸:۳۰ · تأخیر ۱:۳۰ · کارکرد ۷:۰۰».
fn figures(state: &DayState) -> Option<String> {
    use words::examples as w;
    let DayState::Complete { breakdown: b, .. } = state else {
        return None;
    };
    let mut out = vec![w::presence(span(b.presence + b.leave))];
    if b.late > Minutes::ZERO {
        out.push(w::late(span(b.late)));
    }
    if b.early > Minutes::ZERO {
        out.push(w::early(span(b.early)));
    }
    out.push(w::worked(span(b.worked)));
    Some(out.join(" · "))
}

fn examples(all: &[ExampleDto], p: PolicyBounds) -> impl IntoView + use<> {
    let row = |e: &ExampleDto, hints: Vec<String>| {
        let (dot, words) = verdict(&e.state);
        view! {
            <div class="row ex">
                <span class="lbl">
                    <span>{times(e)}</span>
                    {hints.into_iter().map(|h| view! { <span class="hint">{h}</span> }).collect_view()}
                </span>
                <span class="st"><span class=format!("dot {dot}")></span>{words}</span>
            </div>
        }
    };
    let four = first_four(all, p)
        .into_iter()
        .map(|i| &all[i])
        .map(|e| row(e, leave(e).into_iter().chain(cut(e, p)).collect()))
        .collect_view();
    let whole = all
        .iter()
        .map(|e| {
            let hints = leave(e)
                .into_iter()
                .chain(cut(e, p))
                .chain(figures(&e.state));
            row(e, hints.collect())
        })
        .collect_view();
    view! {
        <section>
            <h2 class="cap">{words::example::TITLE}</h2>
            <div class="grp">
                {four}
                <Fold title=words::examples::ALL.to_string()>{whole}</Fold>
            </div>
        </section>
    }
}

/// The right-click menu, and each button with what it opens.
fn menu() -> impl IntoView {
    use words::icons as w;
    let buttons: [(&'static str, &'static str, &'static str); 11] = [
        (icons::TODAY, text::calendar::nav::TODAY, w::TODAY),
        (icons::CAL, text::calendar::TITLE, w::CALENDAR),
        (icons::LEAVE, text::issues::group::REQUESTS, w::REQUESTS),
        (icons::PROB, text::day::issues::TITLE, w::PROBLEMS),
        (
            icons::XLS,
            text::calendar::toolbar::REPORTS_LABEL,
            w::REPORTS,
        ),
        (icons::BAL, text::calendar::layout::BARS, w::BALANCE),
        (icons::ROWS, text::info::calendar::TABLE_TITLE, w::ROWS),
        (icons::BOLT, text::calendar::toolbar::QUICK, w::QUICK),
        (icons::SYNC, text::settings::sync::BUTTON, w::SYNC),
        (icons::SET, text::settings::TITLE, w::SETTINGS),
        (icons::HELP, text::settings::more::HELP, w::HELP),
    ];
    view! {
        <section>
            <h2 class="cap">{w::MENU_TITLE}</h2>
            <div class="grp">
                <div class="row">
                    <span class="lbl"><span>{words::page::MENU}</span><span class="hint">{words::page::MENU_LINE}</span></span>
                </div>
                <Fold title=words::page::BUTTONS.to_string()>
                    {buttons.into_iter().map(|(d, name, line)| view! {
                        <div class="row key">
                            <span class="key-ic"><Icon d/></span>
                            <span class="lbl"><span>{name}</span><span class="hint">{line}</span></span>
                        </div>
                    }).collect_view()}
                </Fold>
            </div>
        </section>
    }
}

/// Each color and hatching the calendar uses, drawn with its own classes.
fn colors(p: PolicyBounds) -> impl IntoView {
    use text::calendar::{cell, legend};
    use words::days as w;
    let swatch =
        |class: &'static str| view! { <span class=format!("sw-day {class}")></span> }.into_any();
    let core = w::Core {
        from: hour(p.core_start),
        until: hour(p.core_end),
    }
    .to_string();
    let all: [(AnyView, &'static str, String); 12] = [
        (swatch(""), legend::COMPLETE, w::COMPLETE.into()),
        (swatch("f-leave"), cell::LEAVE, w::LEAVE.into()),
        (swatch("h-open"), w::INCOMPLETE, w::INCOMPLETE_LINE.into()),
        (swatch("f-short"), legend::DEFICIT, w::DEFICIT.into()),
        (
            view! { <span class="dot core-deficit"></span> }.into_any(),
            legend::CORE_DEFICIT,
            core,
        ),
        (swatch("f-tele"), legend::TELEWORK, w::TELEWORK.into()),
        (swatch("f-off"), legend::HOLIDAY, w::HOLIDAY.into()),
        (swatch("f-off"), w::WEEKEND, w::WEEKEND_LINE.into()),
        (swatch("f-bad"), legend::ASKS, w::ASKS.into()),
        (swatch("h-note"), w::NOTED, w::NOTED_LINE.into()),
        (
            view! { <Icon d=icons::MEMO/> }.into_any(),
            w::MEMO,
            w::MEMO_LINE.into(),
        ),
        (
            view! { <Icon d=icons::OUT_OF_BALANCE/> }.into_any(),
            w::OUT,
            w::OUT_LINE.into(),
        ),
    ];
    view! {
        <section>
            <h2 class="cap">{words::colors::TITLE}</h2>
            <div class="grp days">
                {all.into_iter().enumerate().map(|(i, (mark, name, line))| view! {
                    <div class="row" style=format!("--i: {i}")>
                        <span class="day-mark" aria-hidden="true">{mark}</span><b>{name}</b><span class="sub">{line}</span>
                    </div>
                }).collect_view()}
            </div>
        </section>
    }
}

fn steps() -> impl IntoView {
    use words::steps as w;
    let all = [
        (w::PICK_TITLE, w::PICK),
        (w::REVIEW_TITLE, w::REVIEW),
        (w::SEND_TITLE, w::SEND),
    ];
    view! {
        <section>
            <h2 class="cap">{words::page::REQUEST_TITLE}</h2>
            <ol class="grp steps3">
                {all.into_iter().enumerate().map(|(i, (name, line))| view! {
                    <li style=format!("--i: {i}")>
                        <span class="step-n" aria-hidden="true">{num(i as i32 + 1)}</span>
                        <span class="lbl"><b>{name}</b><span class="hint">{line}</span></span>
                    </li>
                }).collect_view()}
            </ol>
        </section>
    }
}

fn questions() -> impl IntoView {
    use words::question as w;
    let half = |all: [(&'static str, &'static str); 4], first: bool| {
        view! {
            <div class="grp qas">
                {all.into_iter().enumerate().map(|(i, (q, a))| view! {
                    <Fold title=q.to_string() open=RwSignal::new(first && i == 0) class="strong"><p class="answer">{a}</p></Fold>
                }).collect_view()}
            </div>
        }
    };
    view! {
        <section>
            <h2 class="cap">{w::TITLE}</h2>
            <div class="cols even">
                {half([
                    (w::PUNCHES, w::PUNCHES_ANSWER),
                    (w::PENDING, w::PENDING_ANSWER),
                    (w::BALANCE, w::BALANCE_ANSWER),
                    (w::PERIOD_END, w::PERIOD_END_ANSWER),
                ], true)}
                {half([
                    (w::TELEWORK, w::TELEWORK_ANSWER),
                    (w::SETTINGS, w::SETTINGS_ANSWER),
                    (w::DIFFERS, w::DIFFERS_ANSWER),
                    (w::CLOCK, w::CLOCK_ANSWER),
                ], false)}
            </div>
        </section>
    }
}
