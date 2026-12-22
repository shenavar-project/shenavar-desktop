//! «امتحان کن», in Help (it was the simulator screen, `/simulator` now leads there): what if I
//! arrive at X and leave at Y today, step out for a while, take an hourly leave, or the whole day
//! off? Asked 1405/09/25 ("update simulator base on this configuration too … make it fully, add
//! day-off, and other things too"). The day goes through the rules in effect (the
//! `simulate_day` command) as a work day that is over, so it shows what Problems would say (an
//! entry after the core start, a long break, a leave that doesn't fit) and what the balance would
//! take. Nothing is stored or sent.

use domain::Minutes;
use dto::{DayState, IssueKind, LeaveKind, SimDayDto, SimStayDto, SimulationDto, SpanDto};
use leptos::prelude::*;
use leptos::task::spawn_local;
use text::simulator as words;

use crate::api;
use crate::app::{Icon, ctx};
use crate::fields::ClockInput;
use crate::format::{balance, clock, latin, num, result_text, span};
use crate::noted::parse_clock;
use crate::status::reason_text;

/// A minus in a circle: take this row away (the phone's `minus_circle_fill`).
const ICON_REMOVE: &str = "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM8 12h8";
/// Three sliders: try a day (the phone's `slider_horizontal_3`, Settings → «امتحان کن»).
pub const ICON_SLIDERS: &str = "M4 6h9M17 6h3M4 12h3M11 12h9M4 18h11M19 18h1M15 4v4M9 10v4M17 16v4";

/// The sliders' ends and step, minutes since midnight.
const ARRIVE: (i32, i32) = (6 * 60, 12 * 60);
const LEAVE: (i32, i32) = (13 * 60, 21 * 60);
const STEP: i32 = 5;

/// What the day is: worked (with its breaks and hourly leaves), or a whole-day leave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Work,
    Whole(LeaveKind),
}

/// A typed stretch (a break, or an hourly leave): its own key, from and to as typed.
#[derive(Clone, Copy)]
struct Row {
    key: u32,
    from: RwSignal<String>,
    to: RwSignal<String>,
}

impl Row {
    fn new(key: u32, from: Minutes, to: Minutes) -> Row {
        Row {
            key,
            from: RwSignal::new(latin(&clock(from))),
            to: RwSignal::new(latin(&clock(to))),
        }
    }

    /// Its times, once both read and in order.
    fn span(self) -> Option<(Minutes, Minutes)> {
        let (a, b) = (parse_clock(&self.from.get())?, parse_clock(&self.to.get())?);
        (b > a).then_some((Minutes(a), Minutes(b)))
    }
}

/// The day the inputs describe: the stays between the breaks that fall inside entry–exit.
fn day_of(mode: Mode, arrival: i32, departure: i32, breaks: &[Row], leaves: &[Row]) -> SimDayDto {
    if let Mode::Whole(k) = mode {
        return SimDayDto {
            whole_day: Some(k),
            ..SimDayDto::default()
        };
    }
    let (arrival, departure) = (Minutes(arrival), Minutes(departure.max(arrival + 1)));
    let mut outs: Vec<(Minutes, Minutes)> = breaks
        .iter()
        .filter_map(|r| r.span())
        .filter(|&(a, b)| a > arrival && b < departure)
        .collect();
    outs.sort();
    let mut stays = Vec::new();
    let mut start = arrival;
    for (out, back) in outs {
        if out > start {
            stays.push(SimStayDto {
                start,
                end: Some(out),
            });
            start = back;
        }
    }
    stays.push(SimStayDto {
        start,
        end: Some(departure),
    });
    SimDayDto {
        stays,
        leaves: leaves
            .iter()
            .filter_map(|r| r.span())
            .map(|(start, end)| SpanDto { start, end })
            .collect(),
        whole_day: None,
    }
}

#[component]
pub fn Playground() -> impl IntoView {
    let c = ctx();
    let mode = RwSignal::new(Mode::Work);
    let arrival = RwSignal::new(8 * 60);
    let departure = RwSignal::new(17 * 60);
    let breaks = RwSignal::new(Vec::<Row>::new());
    let leaves = RwSignal::new(Vec::<Row>::new());
    let next_key = StoredValue::new(0u32);
    let key = move || {
        next_key.update_value(|k| *k += 1);
        next_key.get_value()
    };
    let result = RwSignal::new(None::<(SimDayDto, Result<SimulationDto, dto::ErrorDto>)>);
    // Each change asks the rules; an answer to an older day is dropped.
    let asked = StoredValue::new(0u32);
    Effect::new(move |_| {
        let day = day_of(
            mode.get(),
            arrival.get(),
            departure.get(),
            &breaks.get(),
            &leaves.get(),
        );
        asked.update_value(|n| *n += 1);
        let n = asked.get_value();
        spawn_local(async move {
            let r = api::simulate_day(&day).await;
            if asked.get_value() == n {
                result.try_set(Some((day, r)));
            }
        });
    });
    // Start from today: its arrival (or the one typed) and its zero-deficit exit.
    spawn_local(async move {
        if let Ok(t) = api::today().await {
            if let Some(f) = t.assumed_in.or(t.first_in) {
                arrival.try_set(f.0.clamp(ARRIVE.0, ARRIVE.1));
            }
            if let dto::ExitState::LeaveAt { at, .. } = t.exit {
                departure.try_set(at.0.clamp(LEAVE.0, LEAVE.1));
            }
        }
    });
    let policy = move || {
        result.with(|r| {
            r.as_ref()
                .and_then(|(_, r)| r.as_ref().ok().map(|s| s.policy))
        })
    };
    let float_start = move || policy().map_or(Minutes::hm(8, 0), |p| p.float_start);
    let float_end = move || policy().map_or(Minutes::hm(17, 0), |p| p.float_end);

    // A preset: entry, exit, breaks and leaves at once.
    let preset = move |a: (i32, i32),
                       d: (i32, i32),
                       out: Option<((i32, i32), (i32, i32))>,
                       leave: Option<((i32, i32), (i32, i32))>| {
        let hm = |(h, m): (i32, i32)| Minutes::hm(h, m);
        mode.set(Mode::Work);
        arrival.set(hm(a).0);
        departure.set(hm(d).0);
        breaks.set(
            out.map(|(x, y)| vec![Row::new(key(), hm(x), hm(y))])
                .unwrap_or_default(),
        );
        leaves.set(
            leave
                .map(|(x, y)| vec![Row::new(key(), hm(x), hm(y))])
                .unwrap_or_default(),
        );
    };
    let slider = move |id: &'static str,
                       label: &'static str,
                       value: RwSignal<i32>,
                       (lo, hi): (i32, i32)| {
        view! {
            <div class="row">
                <label for=id>{label}</label>
                <span class="acts" style="align-items: center; flex: 1; justify-content: flex-end">
                    <span class="sub">{clock(Minutes(lo))}</span>
                    <input id=id type="range" class="range" min=lo max=hi step=STEP
                        prop:value=move || value.get().to_string()
                        on:input=move |e| {
                            if let Ok(v) = event_target_value(&e).parse::<i32>() {
                                value.set(v);
                            }
                        }/>
                    <span class="sub">{clock(Minutes(hi))}</span>
                    <span class="v" style="min-width: 44px; text-align: center">{move || clock(Minutes(value.get()))}</span>
                </span>
            </div>
        }
    };
    // A list of typed stretches: each row's two times and a remove button.
    let rows = move |list: RwSignal<Vec<Row>>,
                     what: &'static str,
                     from: &'static str,
                     to: &'static str| {
        view! {
            <For each=move || list.get() key=|r| r.key let:r>
                <div class="row sim-row">
                    <span class="sim-what">{what}</span>
                    <span class="acts" style="align-items: center">
                        <span class="sub">{from}</span>
                        <ClockInput id=format!("sim-{}-a-{}", what, r.key) value=r.from placeholder=words::times::OUT_EXAMPLE label=words::times::From { what, from }.to_string()/>
                        <span class="sub">{to}</span>
                        <ClockInput id=format!("sim-{}-b-{}", what, r.key) value=r.to placeholder=words::times::BACK_EXAMPLE label=words::times::From { what, from: to }.to_string()/>
                        <button class="sim-del" type="button" title=text::day::inputs::WITHDRAW aria-label=words::times::remove(what)
                            on:click=move |_| list.update(|v| v.retain(|x| x.key != r.key))><Icon d=ICON_REMOVE/></button>
                    </span>
                </div>
            </For>
        }
    };
    let women = move || matches!(c.status.get(), Some(Ok(s)) if s.women_day);
    let kinds = move || {
        let mut k = vec![
            (Mode::Work, words::day::WORK),
            (
                Mode::Whole(LeaveKind::Daily),
                text::requests::kind::DAILY_LEAVE,
            ),
            (Mode::Whole(LeaveKind::Sick), text::common::whole_day::SICK),
        ];
        if women() {
            k.push((
                Mode::Whole(LeaveKind::Women),
                text::common::whole_day::WOMEN,
            ));
        }
        k.push((
            Mode::Whole(LeaveKind::Unpaid),
            text::common::whole_day::UNPAID,
        ));
        k
    };
    view! {
        <section id="try" class="play">
            <h2 class="h2 sim-h"><span class="sim-h-ic" aria-hidden="true"><Icon d=ICON_SLIDERS/></span>{words::TITLE}</h2>
            <div class="grp play-head">
                <span class="sub">{words::INTRO}</span>
                {move || {
                    let r = result.get().map(|(_, r)| r);
                    view! {
                        <span class="play-t">{headline(r.clone())}</span>
                        <span class="sub">{subline(r)}</span>
                    }
                }}
            </div>
            <div class="cols even" style="margin-top: 14px">
                <div class="stack">
                    <section>
                        <div class="cap">{text::calendar::table::column::DAY}</div>
                        <div class="grp">
                            <div class="row" style="justify-content: flex-start; flex-wrap: wrap; gap: 8px">
                                <span class="seg wrap sim-kinds" role="group" aria-label=text::reports::import::DAY_KIND>
                                    {move || kinds().into_iter().map(|(m, label)| view! {
                                        <button type="button" aria-pressed=move || (mode.get() == m).to_string()
                                            on:click=move |_| mode.set(m)>{label}</button>
                                    }).collect_view()}
                                </span>
                            </div>
                            <div class="row" style="justify-content: flex-start; gap: 8px; flex-wrap: wrap">
                                <span class="sub">{words::sample::TITLE}</span>
                                <button class="btn sm" type="button" on:click=move |_| preset((8, 20), (17, 20), None, None)>{words::sample::USUAL}</button>
                                <button class="btn sm" type="button" on:click=move |_| preset((10, 20), (17, 0), None, None)>{words::sample::LATE}</button>
                                <button class="btn sm" type="button" on:click=move |_| preset((10, 30), (17, 0), None, Some(((8, 0), (10, 30))))>{words::sample::MORNING_LEAVE}</button>
                                <button class="btn sm" type="button" on:click=move |_| preset((8, 0), (18, 0), Some(((12, 0), (13, 0))), None)>{words::sample::HOUR_OUT}</button>
                                <button class="btn sm" type="button" on:click=move |_| preset((8, 0), (15, 0), None, Some(((15, 0), (17, 0))))>{words::sample::EVENING_LEAVE}</button>
                                <button class="btn sm" type="button" on:click=move |_| preset((7, 0), (16, 0), None, None)>{words::sample::EARLY}</button>
                            </div>
                        </div>
                    </section>
                    {move || (mode.get() == Mode::Work).then(|| view! {
                        <section class="sim-fold">
                            <div class="cap">{words::times::TITLE}</div>
                            <div class="grp">
                                {slider("sim-in", text::calendar::table::column::ENTRY, arrival, ARRIVE)}
                                {slider("sim-out", text::calendar::table::column::EXIT, departure, LEAVE)}
                                {rows(breaks, words::times::OUT, text::requests::form::FROM, text::requests::form::TO)}
                                <div class="row" style="justify-content: flex-start; gap: 8px; flex-wrap: wrap">
                                    <button class="btn sm" type="button" disabled=move || breaks.with(|b| b.len() >= 3)
                                        on:click=move |_| {
                                            // A half hour at noon, or in the middle of the day.
                                            let (a, d) = (arrival.get_untracked(), departure.get_untracked());
                                            let at = if a < 12 * 60 && d > 13 * 60 { 12 * 60 } else { (a + d) / 2 };
                                            breaks.update(|b| b.push(Row::new(key(), Minutes(at), Minutes(at + 30))));
                                        }>{words::times::ADD_OUT}</button>
                                </div>
                            </div>
                        </section>
                        <section class="sim-fold">
                            <div class="cap">{text::day::timeline::legend::HOURLY_LEAVE}</div>
                            <div class="grp">
                                {rows(leaves, text::calendar::cell::LEAVE, text::requests::form::FROM, text::requests::form::TO)}
                                <div class="row" style="justify-content: flex-start; gap: 8px; flex-wrap: wrap">
                                    <button class="btn sm" type="button" disabled=move || leaves.with(|l| l.len() >= 3)
                                        on:click=move |_| {
                                            let a = Minutes(arrival.get_untracked());
                                            leaves.update(|l| l.push(Row::new(key(), float_start(), a.max(float_start() + Minutes(5)))));
                                        }>{words::times::ADD_MORNING}</button>
                                    <button class="btn sm" type="button" disabled=move || leaves.with(|l| l.len() >= 3)
                                        on:click=move |_| {
                                            let d = Minutes(departure.get_untracked());
                                            leaves.update(|l| l.push(Row::new(key(), d.min(float_end() - Minutes(5)), float_end())));
                                        }>{words::times::ADD_EVENING}</button>
                                    {move || breaks.with(|b| b.first().and_then(|r| r.span())).map(|(a, b)| view! {
                                        <button class="btn sm" type="button" disabled=move || leaves.with(|l| l.len() >= 3)
                                            on:click=move |_| leaves.update(|l| l.push(Row::new(key(), a, b)))>{words::times::ADD_OVER_GAP}</button>
                                    })}
                                </div>
                            </div>
                        </section>
                    })}
                    {move || timeline(result.get())}
                </div>
                <div class="stack">
                    {move || issues(result.get().and_then(|(_, r)| r.ok()))}
                    {move || details(result.get().and_then(|(_, r)| r.ok()))}
                </div>
            </div>
        </section>
    }
}

/// The figure the balance takes for the day: what it counted (a late day without a leave, an
/// incomplete one), else its own; 0 for a whole-day leave.
fn taken(s: &SimulationDto) -> Option<Minutes> {
    match s.state {
        DayState::Complete {
            counted: Some(c), ..
        }
        | DayState::Incomplete {
            counted: Some(c), ..
        } => Some(c.result),
        DayState::Complete { breakdown, .. } => Some(breakdown.result),
        DayState::DailyLeave => Some(Minutes::ZERO),
        _ => None,
    }
}

fn headline(r: Option<Result<SimulationDto, dto::ErrorDto>>) -> String {
    match r {
        Some(Ok(s)) => {
            if matches!(s.state, DayState::DailyLeave) {
                return words::headline::LEAVE.into();
            }
            let late_absent = matches!(
                s.state,
                DayState::Complete {
                    counted: Some(_),
                    ..
                }
            );
            match (taken(&s), s.state) {
                (Some(r), _) if late_absent => words::headline::late_absent(span(r)),
                (Some(r), _) if r > Minutes::ZERO => words::headline::deficit(span(r)),
                (Some(r), _) if r < Minutes::ZERO => words::headline::overtime(span(-r)),
                (Some(_), _) => words::headline::EVEN.into(),
                (None, DayState::Incomplete { reason, .. }) => {
                    words::headline::incomplete(reason_text(reason))
                }
                _ => String::new(),
            }
        }
        Some(Err(e)) => api::error_text(&e),
        None => words::headline::WORKING.into(),
    }
}

fn subline(r: Option<Result<SimulationDto, dto::ErrorDto>>) -> String {
    let Some(Ok(s)) = r else {
        return String::new();
    };
    let core = match s.state {
        DayState::Complete { breakdown: b, .. } if b.doubled > Minutes::ZERO => {
            words::line::Doubled {
                from: clock(s.policy.core_start),
                until: clock(s.policy.core_end),
            }
            .to_string()
        }
        DayState::Complete { breakdown: b, .. } if b.late + b.early > Minutes::ZERO => {
            words::line::CoreTwice {
                span: span(b.late + b.early),
                from: clock(s.policy.core_start),
                until: clock(s.policy.core_end),
            }
            .to_string()
        }
        _ => String::new(),
    };
    let exit = s
        .earliest_exit
        .map(|e| words::line::zero_from(clock(e)))
        .unwrap_or_default();
    [core, exit]
        .into_iter()
        .filter(|x| !x.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

/// What Problems would say about the day, and the hourly cap.
fn issues(s: Option<SimulationDto>) -> impl IntoView {
    let Some(s) = s else {
        return ().into_any();
    };
    let p = s.policy;
    // Its color, the phone's icon for the two that need a leave (else a dot), and its words.
    let mut lines: Vec<(&'static str, Option<&'static str>, String)> = Vec::new();
    for k in &s.issues {
        match k {
            IssueKind::LateEntry => lines.push((
                "core-deficit",
                Some(crate::app::ICON_TIMER),
                if p.late_entry_absent {
                    words::issues::LateCounted {
                        core_start: clock(p.core_start),
                        float_start: clock(p.float_start),
                    }
                    .to_string()
                } else {
                    words::issues::Late {
                        core_start: clock(p.core_start),
                        float_start: clock(p.float_start),
                    }
                    .to_string()
                },
            )),
            IssueKind::LongGap => {
                let spans = s
                    .gaps
                    .iter()
                    .map(|g| {
                        text::common::date::Range {
                            from: clock(g.start),
                            until: clock(g.end),
                        }
                        .to_string()
                    })
                    .collect::<Vec<_>>()
                    .join(text::common::LIST_AND);
                lines.push((
                    "deficit",
                    Some(crate::app::ICON_WAIT),
                    words::issues::LongGap {
                        spans,
                        minutes: num(p.gap_free.0),
                    }
                    .to_string(),
                ));
            }
            IssueKind::InvalidLeave => lines.push((
                "deficit",
                None,
                words::issues::InvalidLeave {
                    float_start: clock(p.float_start),
                    float_end: clock(p.float_end),
                }
                .to_string(),
            )),
            IssueKind::UnpairedPunch => {
                lines.push(("missing", None, words::issues::UNPAIRED.into()))
            }
            _ => {}
        }
    }
    if s.leave_over_cap {
        lines.push((
            "pending",
            None,
            words::issues::over_cap(span(p.hourly_leave_max)),
        ));
    }
    view! {
        <section>
            <div class="cap">{words::issues::TITLE}</div>
            <div class="grp">
                {if lines.is_empty() {
                    view! { <div class="row sim-ok"><span class="st"><span class="dot approved"></span>{words::issues::NONE}</span></div> }.into_any()
                } else {
                    lines.into_iter().enumerate().map(|(n, (cls, icon, text))| view! {
                        <div class="row sim-issue" style=format!("--i: {n}")>
                            <span class="st" style="color: var(--label)">{match icon {
                                Some(icon) => view! { <span class=format!("note-ic {cls}") aria-hidden="true"><Icon d=icon/></span> }.into_any(),
                                None => view! { <span class=format!("dot {cls}")></span> }.into_any(),
                            }}{text}</span>
                        </div>
                    }).collect_view().into_any()
                }}
            </div>
        </section>
    }
    .into_any()
}

/// The day on a bar: each stay, the hourly leaves, the core hours and their penalty.
fn timeline(r: Option<(SimDayDto, Result<SimulationDto, dto::ErrorDto>)>) -> impl IntoView {
    let Some((day, Ok(s))) = r else {
        return ().into_any();
    };
    if day.whole_day.is_some() {
        return ().into_any();
    }
    let p = s.policy;
    let first = day.stays.first().map_or(p.float_start, |x| x.start);
    let last = day.stays.last().and_then(|x| x.end).unwrap_or(p.float_end);
    let lo = (first.min(p.float_start).0 / 60) * 60;
    let hi = (last.max(p.float_end).0 + 59) / 60 * 60;
    let width = f64::from((hi - lo).max(60));
    let pos = move |m: Minutes| format!("{:.2}%", f64::from(m.0 - lo) / width * 100.0);
    let len = move |a: Minutes, b: Minutes| {
        format!("{:.2}%", f64::from((b - a).0.max(0)) / width * 100.0)
    };
    let ticks: Vec<i32> = (lo / 60..=hi / 60).step_by(2).collect();
    // The penalty shows only where the rules charged one.
    let charged = matches!(s.state, DayState::Complete { breakdown: b, .. } if b.late + b.early + b.doubled > Minutes::ZERO);
    view! {
        <section>
            <div class="cap">{words::timeline::TITLE}</div>
            <div class="grp" style="padding-bottom: 10px">
                <div class="tl" role="img" aria-label=words::timeline::LABEL>
                    <div class="core" style=format!("inset-inline-start: {}; width: {}", pos(p.core_start), len(p.core_start, p.core_end))></div>
                    {day.stays.iter().filter_map(|x| x.end.map(|e| (x.start, e))).map(|(a, b)| view! {
                        <div class="bar presence" style=format!("inset-inline-start: {}; width: {}", pos(a), len(a, b))></div>
                    }).collect_view()}
                    {day.leaves.iter().map(|l| view! {
                        <div class="bar leave" style=format!("inset-inline-start: {}; width: {}", pos(l.start), len(l.start, l.end))></div>
                    }).collect_view()}
                    {(charged && first > p.core_start).then(|| view! {
                        <div class="bar penalty" style=format!("inset-inline-start: {}; width: {}", pos(p.core_start), len(p.core_start, first.min(p.core_end)))></div>
                    })}
                    {(charged && last < p.core_end).then(|| view! {
                        <div class="bar penalty" style=format!("inset-inline-start: {}; width: {}", pos(last.max(p.core_start)), len(last.max(p.core_start), p.core_end))></div>
                    })}
                    <div class="ticks">{ticks.into_iter().map(|h| view! { <span style=format!("inset-inline-start: {}", pos(Minutes::hm(h, 0)))>{num(h)}</span> }).collect_view()}</div>
                </div>
                <div style="display: flex; gap: 16px; padding: 4px 14px 0; flex-wrap: wrap">
                    <span class="st"><span class="dot presence"></span>{text::day::timeline::legend::PRESENCE}</span>
                    <span class="st"><span class="dot leave"></span>{text::day::timeline::legend::HOURLY_LEAVE}</span>
                    <span class="st"><span class="dot core-deficit"></span>{words::timeline::Core { from: clock(p.core_start), until: clock(p.core_end) }.to_string()}</span>
                </div>
            </div>
        </section>
    }
    .into_any()
}

fn details(s: Option<SimulationDto>) -> impl IntoView {
    let Some(s) = s else {
        return ().into_any();
    };
    let p = s.policy;
    let counted = match s.state {
        DayState::Complete { counted, .. } | DayState::Incomplete { counted, .. } => counted,
        _ => None,
    };
    let day = match s.state {
        DayState::Complete { breakdown: b, .. }
        | DayState::Incomplete {
            counted: Some(b), ..
        } => view! {
            <section>
                <div class="cap">{words::calc::TITLE}</div>
                <div class="grp">
                    <div class="row"><span>{text::day::timeline::legend::PRESENCE}</span><span class="v">{span(b.presence)}</span></div>
                    {(b.outside > Minutes::ZERO).then(|| view! {
                        <div class="row outside-row"><span class="st" style="color: var(--label)"><span class="dot missing"></span>{words::calc::Outside { from: clock(p.count_from), until: clock(p.count_until) }.to_string()}</span><span class="v sub">{span(b.outside)}</span></div>
                    })}
                    {(b.bridged > Minutes::ZERO).then(|| view! {
                        <div class="row"><span class="sub">{text::day::calc::bridged(span(p.gap_free))}</span><span class="v sub">{span(b.bridged)}</span></div>
                    })}
                    {(b.leave > Minutes::ZERO).then(|| view! {
                        <div class="row"><span class="st" style="color: var(--label)"><span class="dot leave"></span>{text::day::calc::LEAVE}</span><span class="v">{span(b.leave)}</span></div>
                    })}
                    <div class="row"><span class="st" style="color: var(--label)"><span class="dot core-deficit"></span>{words::calc::late(clock(p.core_start))}</span><span class="v">{span(b.late)}</span></div>
                    <div class="row"><span class="st" style="color: var(--label)"><span class="dot core-deficit"></span>{words::calc::early(clock(p.core_end))}</span><span class="v">{span(b.early)}</span></div>
                    <div class="row"><span>{words::calc::WORKED}</span><span class="v">{span(b.worked)}</span></div>
                    {(b.doubled > Minutes::ZERO).then(|| view! {
                        <div class="row"><span class="st" style="color: var(--label)"><span class="dot core-deficit"></span>{words::calc::DOUBLED}</span><span class="v">{span(b.doubled)}</span></div>
                    })}
                    <div class="row"><span>{words::calc::result(span(p.required))}</span><span class="v"><span class="ltr">{balance(b.result)}</span>" · "{result_text(b.result)}</span></div>
                    {counted.filter(|_| matches!(s.state, DayState::Complete { .. })).map(|c| view! {
                        <div class="row tot sim-counted"><span class="st" style="color: var(--label)"><span class="dot core-deficit"></span>{words::calc::COUNTED}</span><span class="v">{result_text(c.result)}</span></div>
                    })}
                </div>
            </section>
        }
        .into_any(),
        DayState::DailyLeave => view! {
            <section>
                <div class="cap">{words::calc::TITLE}</div>
                <div class="grp">
                    <div class="row"><span class="st" style="color: var(--label)"><span class="dot leave"></span>{words::calc::WHOLE_DAY_LEAVE}</span><span class="v">{result_text(Minutes::ZERO)}</span></div>
                </div>
            </section>
        }
        .into_any(),
        _ => ().into_any(),
    };
    view! {
        {day}
        <section>
            <div class="cap">{words::period::TITLE}</div>
            <div class="grp">
                <div class="row"><span class="k">{words::period::BEFORE}</span><span class="v ltr">{balance(s.balance_before)}</span></div>
                <div class="row"><span class="k">{words::period::AFTER}</span><span class="v ltr">{s.balance_after.map(balance).unwrap_or_else(|| "–".into())}</span></div>
                <div class="row"><span class="k">{words::period::QUOTA}</span><span class="v">{if s.leave_used > Minutes::ZERO { span(s.leave_used) } else { words::period::NOTHING.into() }}</span></div>
                {s.catch_up_after.map(|c| view! {
                    <div class="row">
                        <span class="k">{words::period::to_zero(num(c.days_left))}</span>
                        <span class="v">{words::period::per_day(span(c.per_day))}</span>
                    </div>
                })}
            </div>
        </section>
    }
    .into_any()
}
