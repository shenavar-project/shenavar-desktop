//! Help, after the Guide artboard: how a day is calculated (the day's zones, the formula as
//! terms), «امتحان کن» (the hours and the timeline, `simulator::Playground`), the required
//! examples as a table, what the app's marks and status colors mean, how a request is made and
//! sent, hourly leave, overlapping punches and incomplete days, the questions that come up, and
//! the app. The times come from the policy in effect and the examples are worked by `rules` (the
//! `help` command), so nothing here can drift from the calculation; the marks are drawn with the
//! app's own icons (`app::Icon`), not copied pictures.

use dto::{DayState, ExampleDto, HelpDto, LeaveKind, PunchKind};
use leptos::prelude::*;
use leptos_router::components::A;
use text::help as words;

use crate::api;
use crate::app::{Icon, Toolbar, ctx, fetch, show};
use crate::format::{clock, num, result_text, span, weekday_name};
use crate::pages::simulator::Playground;
use crate::status::reason_text;

/// A check: what the review says before sending.
const ICON_CHECK: &str = "M5 12l5 5 9-10";

#[component]
pub fn Help() -> impl IntoView {
    let help = fetch(api::help);
    // A link to `/help#try` (the old `/simulator` route redirects there) scrolls to the playground once it's there.
    let location = leptos_router::hooks::use_location();
    Effect::new(move |_| {
        if help.get().is_some() && location.hash.get() == "#try" {
            request_animation_frame(|| {
                if let Some(el) = web_sys::window()
                    .and_then(|w| w.document())
                    .and_then(|d| d.get_element_by_id("try"))
                {
                    el.scroll_into_view();
                }
            });
        }
    });
    view! {
        <Toolbar title=text::settings::more::HELP.into()>
            <button class="tbb" type="button" on:click=|_| crate::tour::open(crate::tour::Kind::Welcome)>
                <Icon d=crate::app::ICON_INFO/>{words::TOUR}
            </button>
        </Toolbar>
        <div class="body help">{show(help, view)}</div>
    }
}

/// A term of the formula, as a chip; `sum` is the one it comes to.
fn term(text: String, sum: bool, i: usize) -> impl IntoView {
    view! { <span class=if sum { "term sum" } else { "term" } style=format!("--i: {i}")>{text}</span> }
}

fn op(text: &'static str, i: usize) -> impl IntoView {
    view! { <span class="op" style=format!("--i: {i}")>{text}</span> }
}

/// One of the app's marks, with what it is for: the button itself, not a picture of it.
fn mark(icon: &'static str, name: &'static str, line: &str, i: usize) -> impl IntoView {
    view! {
        <span class="mark" style=format!("--i: {i}")>
            <Icon d=icon/>
            <span class="stack" style="gap: 1px; min-width: 0">
                <span class="t">{name}</span>
                <span class="d">{line.to_string()}</span>
            </span>
        </span>
    }
}

/// A status color: its dot, its name and what it says about a day.
fn color(dot: &'static str, name: &'static str, line: &str, i: usize) -> impl IntoView {
    view! {
        <span class="mark color" style=format!("--i: {i}")>
            <span class=format!("dot {dot}")></span>
            <span class="stack" style="gap: 1px; min-width: 0">
                <span class="t">{name}</span>
                <span class="d">{line.to_string()}</span>
            </span>
        </span>
    }
}

/// A step of a request: its mark, its name, and what happens there.
fn step(icon: &'static str, name: &'static str, line: &str, i: usize) -> impl IntoView {
    view! {
        <span class="step" style=format!("--i: {i}")>
            <span class="step-ico"><Icon d=icon/></span>
            <span class="stack" style="gap: 2px; min-width: 0">
                <span class="t">{format!("{}. {name}", num(i as i32 + 1))}</span>
                <span class="d">{line.to_string()}</span>
            </span>
        </span>
    }
}

fn example_row(e: ExampleDto) -> impl IntoView {
    let times: Vec<String> = {
        let mut ps = e.punches.clone();
        ps.sort_by_key(|p| p.at);
        let mut out = Vec::new();
        let mut open = None;
        for p in ps {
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
        if let Some(a) = open {
            out.push(words::example::no_exit(clock(a)));
        }
        out
    };
    let leave = match e.leave {
        Some(LeaveKind::Hourly { start, end }) => Some(
            text::day::timeline::Leave {
                start: clock(start),
                end: clock(end),
            }
            .to_string(),
        ),
        _ => None,
    };
    let cells = match e.state {
        DayState::Complete { breakdown: b, .. } => {
            let cls = if b.result > domain::Minutes::ZERO {
                if b.late + b.early > domain::Minutes::ZERO {
                    "core-deficit"
                } else {
                    "deficit"
                }
            } else {
                "approved"
            };
            view! {
                <td>{span(b.presence + b.leave)}</td>
                <td>{span(b.late)}</td>
                <td>{span(b.early)}</td>
                <td>{span(b.worked)}</td>
                <td><span class="st" style="color: var(--label)"><span class=format!("dot {cls}")></span>{result_text(b.result)}</span></td>
            }
            .into_any()
        }
        DayState::Incomplete { reason, .. } => view! {
            <td colspan="4" class="sub">{words::example::incomplete(reason_text(reason))}</td>
            <td><span class="st" style="color: var(--label)"><span class="dot missing"></span>{text::calendar::cell::INCOMPLETE}</span></td>
        }
        .into_any(),
        _ => view! { <td colspan="5"></td> }.into_any(),
    };
    view! {
        <tr>
            <td>
                <span class="stack" style="gap: 1px">
                    <span>{times.join(text::common::LIST_AND)}</span>
                    {leave.map(|l| view! { <span class="sub" style="font-size: 12px">{l}</span> })}
                </span>
            </td>
            {cells}
        </tr>
    }
}

fn qa(q: &'static str, a: String) -> impl IntoView {
    view! {
        <details class="qa">
            <summary class="q">{q}</summary>
            <p class="p">{a}</p>
        </details>
    }
}

fn view(h: HelpDto) -> impl IntoView {
    let p = h.policy;
    // The day from the floating start to the floating end, its zones as shares of it.
    let (lo, hi) = (p.float_start.0, p.float_end.0);
    let width = f64::from((hi - lo).max(60));
    let pct = |a: i32, b: i32| f64::from(b - a) / width * 100.0;
    let at = |m: i32| f64::from(m - lo) / width * 100.0;
    let zones = [
        (
            pct(lo, p.core_start.0),
            words::day::ZoneEntry {
                from: num(p.float_start.0 / 60),
                until: num(p.core_start.0 / 60),
            }
            .to_string(),
            "float",
        ),
        (
            pct(p.core_start.0, p.core_end.0),
            text::simulator::timeline::Core {
                from: num(p.core_start.0 / 60),
                until: num(p.core_end.0 / 60),
            }
            .to_string(),
            "core",
        ),
        (
            pct(p.core_end.0, hi),
            words::day::ZoneExit {
                from: num(p.core_end.0 / 60),
                until: num(p.float_end.0 / 60),
            }
            .to_string(),
            "float",
        ),
    ];
    let ticks: Vec<i32> = {
        let mut t: Vec<i32> = (lo / 60..=hi / 60).step_by(2).map(|h| h * 60).collect();
        for m in [p.core_start.0, p.core_end.0, hi] {
            if !t.contains(&m) {
                t.push(m);
            }
        }
        t.sort_unstable();
        t
    };
    let remote = if h.remote_weekdays.is_empty() {
        words::NO_REMOTE.to_string()
    } else {
        let days: Vec<&str> = h.remote_weekdays.iter().map(|d| weekday_name(*d)).collect();
        words::remote(days.join(text::common::LIST_AND))
    };
    let evening = if p.evening_leave_enabled {
        words::cards::evening(clock(p.float_end))
    } else {
        words::cards::NO_EVENING.to_string()
    };
    let version = match ctx().status.get_untracked() {
        Some(Ok(s)) => s.app_version,
        _ => String::new(),
    };
    view! {
        // The app's own icon heads the page, as it does About and the splash.
        <header class="help-head">
            <img class="app-ico" src="/assets/icon.png" alt="" width="56" height="56"/>
            <div class="stack" style="gap: 4px; min-width: 0">
                <span class="sub">{words::TITLE}</span>
                <h1 class="lt">{if p.core_double {
                    words::subtitle_doubled(span(p.required))
                } else {
                    words::subtitle(span(p.required))
                }}</h1>
                <p class="sub">{words::lead(remote)}</p>
            </div>
        </header>

        <section>
            <h2 class="h2">{words::day::TITLE}</h2>
            <div class="grp guide-day">
                <div class="zbar" aria-hidden="true">
                    <div class="zlabels">
                        {zones.iter().map(|(w, label, _)| view! { <span style=format!("width: {w:.2}%")>{label.clone()}</span> }).collect_view()}
                    </div>
                    <div class="zline">
                        {zones.iter().enumerate().map(|(i, (w, _, cls))| view! { <span class=format!("z {cls}") style=format!("width: {w:.2}%; --i: {i}")></span> }).collect_view()}
                    </div>
                    <div class="zticks">
                        {ticks.iter().map(|&m| view! { <span style=format!("inset-inline-start: {:.2}%", at(m))>{num(m / 60)}</span> }).collect_view()}
                    </div>
                </div>
                <div class="terms" role="img" aria-label=words::day::FORMULA>
                    {term(text::day::timeline::legend::PRESENCE.into(), false, 0)}{op("+", 1)}{term(text::day::timeline::legend::HOURLY_LEAVE.into(), false, 2)}{op("−", 3)}
                    {term("L".into(), false, 4)}{op("−", 5)}{term("E".into(), false, 6)}{op("=", 7)}{term(text::calendar::table::column::WORKED.into(), true, 8)}
                </div>
                <div class="terms" role="img" aria-label=words::day::RESULT>
                    {term(span(p.required), false, 9)}{op("−", 10)}{term(text::calendar::table::column::WORKED.into(), false, 11)}{op("=", 12)}{term(text::calendar::table::column::RESULT.into(), true, 13)}
                    <span class="sub" style="margin-inline-start: 8px">{words::day::RESULT_NOTE}</span>
                </div>
                <p class="p">
                    <b>"L"</b>{words::day::late(clock(p.core_start))}<b>"E"</b>
                    {if p.core_double {
                        words::day::early_doubled(clock(p.core_end))
                    } else {
                        words::day::early(clock(p.core_end))
                    }}
                </p>
                <p class="p">{if (p.count_from, p.count_until) == (domain::Minutes::ZERO, domain::Minutes::hm(24, 0)) {
                    words::day::Whole { from: clock(p.float_start), until: clock(p.float_end) }.to_string()
                } else {
                    words::day::Window { float_start: clock(p.float_start), float_end: clock(p.float_end), count_from: clock(p.count_from), count_until: clock(p.count_until) }.to_string()
                }}</p>
                <p class="p sub">{if p.core_double {
                    words::day::ExitDoubled { required: span(p.required), core_end: clock(p.core_end) }.to_string()
                } else {
                    words::day::exit(span(p.required))
                }}</p>
            </div>
        </section>

        <Playground/>

        <section>
            <h2 class="h2">{words::example::TITLE}</h2>
            <div class="grp table-box guide-table">
                <table class="tbl">
                    <thead><tr><th>{text::send::row::PUNCHES}</th><th>{text::day::timeline::legend::PRESENCE}</th><th>"L"</th><th>"E"</th><th>{text::calendar::table::column::WORKED}</th><th>{text::calendar::table::column::RESULT}</th></tr></thead>
                    <tbody>{h.examples.into_iter().map(example_row).collect_view()}</tbody>
                </table>
            </div>
            <p class="sub" style="margin-top: 6px; font-size: 12px">{words::example::NOTE}</p>
        </section>

        <section>
            <h2 class="h2">{words::icons::TITLE}</h2>
            <h3 class="h3">{words::icons::BUTTONS}</h3>
            <div class="marks">
                {mark(crate::app::ICON_TODAY, text::calendar::nav::TODAY, words::icons::TODAY, 0)}
                {mark(crate::app::ICON_CAL, text::calendar::TITLE, words::icons::CALENDAR, 1)}
                {mark(crate::app::ICON_LEAVE, text::issues::group::REQUESTS, words::icons::REQUESTS, 2)}
                {mark(crate::app::ICON_PROB, text::day::issues::TITLE, words::icons::PROBLEMS, 3)}
                {mark(crate::app::ICON_XLS, text::calendar::toolbar::REPORTS_LABEL, words::icons::REPORTS, 4)}
                {mark(crate::app::ICON_BAL, text::balance::TITLE, words::icons::BALANCE, 5)}
                {mark(crate::quick::ICON_QUICK, text::calendar::toolbar::QUICK, words::icons::QUICK, 6)}
                {mark(crate::pages::month::ICON_ROWS, text::info::calendar::TABLE_TITLE, words::icons::ROWS, 7)}
                {mark(crate::app::ICON_SYNC, text::settings::sync::BUTTON, words::icons::SYNC, 8)}
                {mark(crate::app::ICON_SET, text::settings::TITLE, words::icons::SETTINGS, 9)}
                {mark(crate::app::ICON_HELP, text::settings::more::HELP, words::icons::HELP, 10)}
                {mark(crate::app::ICON_MENU, words::icons::MENU_TITLE, words::icons::MENU, 11)}
            </div>
            <h3 class="h3" style="margin-top: 14px">{words::colors::TITLE}</h3>
            <div class="marks">
                {color("approved", text::balance::legend::COMPLETE, words::colors::COMPLETE, 0)}
                {color("leave", text::calendar::cell::LEAVE, words::colors::LEAVE, 1)}
                {color("missing", text::calendar::cell::INCOMPLETE, words::colors::INCOMPLETE, 2)}
                {color("deficit", text::calendar::legend::DEFICIT, words::colors::DEFICIT, 3)}
                {color("core-deficit", text::balance::legend::CORE_DEFICIT, words::colors::CORE_DEFICIT, 4)}
                {color("holiday", text::calendar::cell::HOLIDAY, words::colors::HOLIDAY, 5)}
                {color("off", words::colors::DAY_OFF_TITLE, words::colors::DAY_OFF, 6)}
                {color("telework", text::balance::legend::TELEWORK, words::colors::TELEWORK, 7)}
                {color("noted-mark", text::calendar::legend::NOTED, words::colors::NOTED, 8)}
                {color("rejected", text::calendar::legend::REJECTED, words::colors::REJECTED, 9)}
            </div>
        </section>

        <section>
            <h2 class="h2">{words::request::TITLE}</h2>
            <div class="grp steps">
                {step(crate::app::ICON_LEAVE, words::request::PICK_TITLE, words::request::PICK, 0)}
                {step(ICON_CHECK, words::request::REVIEW_TITLE, words::request::REVIEW, 1)}
                {step(crate::send::ICON_SEND, words::request::SEND_TITLE, words::request::SEND, 2)}
            </div>
            <p class="sub" style="margin-top: 8px">{words::request::NOTE}</p>
        </section>

        <section class="cards3">
            <div class="grp card">
                <h3 class="h3">{text::day::timeline::legend::HOURLY_LEAVE}</h3>
                <p class="p">{words::cards::Leave { float_start: clock(p.float_start), evening, daily_leave: span(p.daily_leave) }.to_string()}</p>
            </div>
            <div class="grp card">
                <h3 class="h3">{words::cards::OVERLAP_TITLE}</h3>
                <p class="p">{
                    // Asked 1405/09/25: a longer break needs a leave (a warning, while `gap_needs_leave`).
                    let leave = if p.gap_needs_leave {
                        words::cards::LongGap { from: clock(p.float_start), until: clock(p.float_end) }.to_string()
                    } else {
                        String::new()
                    };
                    if p.gap_free > domain::Minutes::ZERO {
                        words::cards::Overlap { gap_free: span(p.gap_free), leave }.to_string()
                    } else {
                        words::cards::overlap_no_free(leave)
                    }
                }</p>
            </div>
            <div class="grp card">
                <h3 class="h3">{words::cards::INCOMPLETE_TITLE}</h3>
                <p class="p">{if p.no_punches_deficit {
                    words::cards::Incomplete { required: span(p.required), core_start: clock(p.core_start) }.to_string()
                } else {
                    words::cards::incomplete_no_deficit(clock(p.core_start))
                }}</p>
            </div>
        </section>

        <section>
            <h2 class="h2">{words::question::TITLE}</h2>
            <div class="grp qas">
                {qa(words::question::PUNCHES,
                    words::question::PUNCHES_ANSWER.into())}
                {qa(words::question::PENDING,
                    words::question::PENDING_ANSWER.into())}
                {qa(words::question::BALANCE,
                    words::question::BALANCE_ANSWER.into())}
                {qa(words::question::PERIOD_END,
                    words::question::PERIOD_END_ANSWER.into())}
                {qa(words::question::TELEWORK,
                    words::question::TELEWORK_ANSWER.into())}
                {qa(words::question::SETTINGS,
                    words::question::SETTINGS_ANSWER.into())}
                {qa(words::question::DIFFERS,
                    words::question::DIFFERS_ANSWER.into())}
                {qa(words::question::CLOCK,
                    words::question::CLOCK_ANSWER.into())}
            </div>
        </section>

        <section class="grp about-strip">
            <img class="app-ico" src="/assets/icon.png" alt="" width="52" height="52"/>
            <span class="stack" style="gap: 2px; flex: 1">
                <span class="v" style="font-size: 15px">{words::foot::about(crate::format::fa(&version))}</span>
                <span class="sub">{words::foot::RULES}</span>
            </span>
            <A href="/about" attr:class="btn"><Icon d=crate::app::ICON_INFO/>{text::settings::more::ABOUT}</A>
        </section>
    }
}
