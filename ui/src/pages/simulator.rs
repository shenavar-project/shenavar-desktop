//! «امتحان کن» (`/simulator`), after the board Simulator: what if I arrive at X and leave at Y today, step out
//! for a while, take an hourly leave, or the whole day off? Asked 1405/09/25 ("update simulator base
//! on this configuration too … make it fully, add day-off, and other things too"). The day goes
//! through the rules in effect (the `simulate_day` command) as a work day that is over, so it shows what Problems
//! would say (an entry after the core start, a long break, a leave that doesn't fit) and what the
//! balance would take. Nothing is stored or sent. Every figure stays in its place as the day changes
//! and counts to its new value.

use domain::Minutes;
use dto::{DayState, IssueKind, LeaveKind, SimDayDto, SimStayDto, SimulationDto, SpanDto};
use leptos::prelude::*;
use leptos::task::spawn_local;
use text::simulator as words;

use crate::api;
use crate::app::{Toolbar, ctx};
use crate::axis::{Bar, LiveAxis};
use crate::fields::{ClockInput, Slide};
use crate::format::{balance, clock, num, result_text, span};
use crate::icons::{self, Icon};
use crate::motion::{Count, Swap};
use crate::noted::parse_clock;
use crate::status::reason_text;

/// The sliders' ends and step, minutes since midnight.
const ARRIVE: (u16, u16) = (6 * 60, 12 * 60);
const LEAVE: (u16, u16) = (13 * 60, 21 * 60);
const STEP: u16 = 5;

/// What the day is: worked (with its breaks and hourly leaves), or a whole-day leave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Work,
    Whole(LeaveKind),
}

/// A typed stretch (a break, or an hourly leave): its own key, from and to as typed.
#[derive(Clone, Copy, PartialEq)]
struct Row {
    key: u32,
    from: RwSignal<String>,
    to: RwSignal<String>,
}

impl Row {
    fn new(key: u32, from: Minutes, to: Minutes) -> Row {
        Row {
            key,
            from: RwSignal::new(clock(from)),
            to: RwSignal::new(clock(to)),
        }
    }

    /// Its times, once both read and in order.
    fn span(self) -> Option<(Minutes, Minutes)> {
        let (a, b) = (parse_clock(&self.from.get())?, parse_clock(&self.to.get())?);
        (b > a).then_some((Minutes(a), Minutes(b)))
    }
}

type Span = (Minutes, Minutes);

/// The day the inputs describe: the stays between the breaks that fall inside entry–exit.
fn day_of(
    mode: Mode,
    (arrival, departure): Span,
    mut outs: Vec<Span>,
    leaves: Vec<Span>,
) -> SimDayDto {
    if let Mode::Whole(k) = mode {
        return SimDayDto {
            whole_day: Some(k),
            ..SimDayDto::default()
        };
    }
    let departure = departure.max(arrival + Minutes(1));
    outs.retain(|&(a, b)| a > arrival && b < departure);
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
            .into_iter()
            .map(|(start, end)| SpanDto { start, end })
            .collect(),
        whole_day: None,
    }
}

/// A ready-made day: its name, its entry and exit, a break and an hourly leave.
struct Sample {
    name: &'static str,
    worked: (i32, i32),
    out: Option<(i32, i32)>,
    leave: Option<(i32, i32)>,
}

const fn hm(h: i32, m: i32) -> i32 {
    h * 60 + m
}

const SAMPLES: [Sample; 6] = [
    sample(words::sample::USUAL, (hm(8, 20), hm(17, 20)), None, None),
    sample(words::sample::LATE, (hm(10, 20), hm(17, 0)), None, None),
    sample(
        words::sample::MORNING_LEAVE,
        (hm(10, 30), hm(17, 0)),
        None,
        Some((hm(8, 0), hm(10, 30))),
    ),
    sample(
        words::sample::HOUR_OUT,
        (hm(8, 0), hm(18, 0)),
        Some((hm(12, 0), hm(13, 0))),
        None,
    ),
    sample(
        words::sample::EVENING_LEAVE,
        (hm(8, 0), hm(15, 0)),
        None,
        Some((hm(15, 0), hm(17, 0))),
    ),
    sample(words::sample::EARLY, (hm(7, 0), hm(16, 0)), None, None),
];

const fn sample(
    name: &'static str,
    worked: (i32, i32),
    out: Option<(i32, i32)>,
    leave: Option<(i32, i32)>,
) -> Sample {
    Sample {
        name,
        worked,
        out,
        leave,
    }
}

fn spanned((a, b): (i32, i32)) -> Span {
    (Minutes(a), Minutes(b))
}

impl Sample {
    fn day(&self) -> SimDayDto {
        day_of(
            Mode::Work,
            spanned(self.worked),
            self.out.map(spanned).into_iter().collect(),
            self.leave.map(spanned).into_iter().collect(),
        )
    }
}

/// A day's stretches on the axis: its stays, its leaves, and the core hours it was charged for.
fn bars(day: &SimDayDto, s: Option<&SimulationDto>) -> Vec<Bar> {
    let bar = |from: Minutes, to: Minutes, class| Bar {
        from,
        to,
        class,
        tip: String::new(),
    };
    let mut out: Vec<Bar> = day
        .stays
        .iter()
        .filter_map(|x| Some(bar(x.start, x.end?, "presence")))
        .chain(day.leaves.iter().map(|l| bar(l.start, l.end, "leave")))
        .collect();
    let (Some(first), Some(last)) = (
        day.stays.first().map(|x| x.start),
        day.stays.last().and_then(|x| x.end),
    ) else {
        return out;
    };
    if let Some(s) = s
        && matches!(s.state, DayState::Complete { breakdown: b, .. } if b.late + b.early + b.doubled > Minutes::ZERO)
    {
        let p = s.policy;
        if first > p.core_start {
            out.push(bar(p.core_start, first.min(p.core_end), "penalty in"));
        }
        if last < p.core_end {
            out.push(bar(last.max(p.core_start), p.core_end, "penalty out"));
        }
    }
    out
}

/// What the day comes to, in a figure or in words.
#[derive(Debug, Clone, PartialEq)]
enum Head {
    Figure,
    Says(String),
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

fn head(r: Option<&Result<SimulationDto, dto::ErrorDto>>) -> Head {
    use words::result as w;
    let s = match r {
        None => return Head::Says(words::headline::WORKING.into()),
        Some(Err(e)) => return Head::Says(api::error_text(e)),
        Some(Ok(s)) => s,
    };
    match s.state {
        DayState::DailyLeave => Head::Says(w::LEAVE.into()),
        DayState::Complete {
            counted: Some(_), ..
        } => Head::Says(w::WHOLE_DAY.into()),
        DayState::Incomplete {
            reason,
            counted: None,
            ..
        } => Head::Says(w::incomplete(reason_text(reason))),
        _ => Head::Figure,
    }
}

fn under(s: &SimulationDto) -> String {
    use words::result as w;
    let core = match s.state {
        DayState::Complete { breakdown: b, .. } if b.doubled > Minutes::ZERO => {
            Some(w::DOUBLED.to_string())
        }
        DayState::Complete { breakdown: b, .. } if b.late + b.early > Minutes::ZERO => {
            Some(w::core_twice(span(b.late + b.early)))
        }
        _ => None,
    };
    let exit = s.earliest_exit.map(|e| w::free_from(clock(e)));
    core.into_iter().chain(exit).collect::<Vec<_>>().join(" · ")
}

/// What Problems would say about the day, and the hourly cap: its color, a line, and what fixes it.
fn raised(s: &SimulationDto) -> Vec<(&'static str, String, Option<String>)> {
    use words::raises as w;
    let p = s.policy;
    let mut out = Vec::new();
    for k in &s.issues {
        match k {
            IssueKind::LateEntry => out.push((
                "deficit",
                w::late(clock(p.core_start)),
                Some(w::late_fix(clock(p.float_start))),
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
                out.push(("deficit", w::gap(spans), Some(w::GAP_FIX.into())));
            }
            IssueKind::InvalidLeave => out.push((
                "deficit",
                w::BAD_LEAVE.into(),
                Some(
                    w::BadLeaveFix {
                        float_start: clock(p.float_start),
                        float_end: clock(p.float_end),
                    }
                    .to_string(),
                ),
            )),
            IssueKind::UnpairedPunch => out.push(("missing", w::UNPAIRED.into(), None)),
            _ => {}
        }
    }
    if s.leave_over_cap {
        out.push((
            "warn",
            w::over_cap(span(p.hourly_leave_max)),
            Some(w::OVER_CAP_FIX.into()),
        ));
    }
    out
}

type Answer = Option<Result<SimulationDto, dto::ErrorDto>>;

#[component]
pub fn Simulator() -> impl IntoView {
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
    let spans = |rows: RwSignal<Vec<Row>>| -> Vec<Span> {
        rows.get().into_iter().filter_map(Row::span).collect()
    };
    let day = Memo::new(move |_| {
        day_of(
            mode.get(),
            (
                Minutes(arrival.get().into()),
                Minutes(departure.get().into()),
            ),
            spans(breaks),
            spans(leaves),
        )
    });
    let answer = RwSignal::new(None::<Result<SimulationDto, dto::ErrorDto>>);
    // Each change asks the rules; an answer to an older day is dropped.
    let asked = StoredValue::new(0u32);
    Effect::new(move |_| {
        let day = day.get();
        asked.update_value(|n| *n += 1);
        let n = asked.get_value();
        spawn_local(async move {
            let r = api::simulate_day(&day).await;
            if asked.try_get_value() == Some(n) {
                answer.try_set(Some(r));
            }
        });
    });
    // Start from today: its arrival (or the one typed) and its zero-deficit exit.
    spawn_local(async move {
        let within = |at: Minutes, (lo, hi): (u16, u16)| at.0.clamp(lo.into(), hi.into()) as u16;
        if let Ok(t) = api::today().await {
            if let Some(f) = t.assumed_in.or(t.first_in) {
                arrival.try_set(within(f, ARRIVE));
            }
            if let dto::ExitState::LeaveAt { at, .. } = t.exit {
                departure.try_set(within(at, LEAVE));
            }
        }
    });
    let put = move |s: &Sample| {
        let row = |x: Option<(i32, i32)>| {
            x.map(|(a, b)| Row::new(key(), Minutes(a), Minutes(b)))
                .into_iter()
                .collect::<Vec<_>>()
        };
        mode.set(Mode::Work);
        arrival.set(s.worked.0 as u16);
        departure.set(s.worked.1 as u16);
        breaks.set(row(s.out));
        leaves.set(row(s.leave));
    };
    let sim =
        Memo::new(move |_| answer.with(|a| a.as_ref().and_then(|r| r.as_ref().ok().cloned())));
    let policy = Memo::new(move |was: Option<&Option<dto::PolicyBounds>>| {
        sim.with(|s| s.as_ref().map(|s| s.policy))
            .or_else(|| was.copied().flatten())
    });
    view! {
        <Toolbar title=words::TITLE.into()/>
        <div class="body sim">
            <Headline answer=answer.read_only() sim/>
            <div class="cols even">
                <div class="set-col">
                    <Kinds mode day put=Callback::new(move |i: usize| put(&SAMPLES[i]))/>
                    <div class="set-col sim-work" class:off=move || mode.get() != Mode::Work
                        inert=move || mode.get() != Mode::Work>
                        <Hours arrival departure breaks key=Callback::new(move |()| key())/>
                        <Leaves arrival departure breaks leaves policy key=Callback::new(move |()| key())/>
                    </div>
                </div>
                <div class="set-col">
                    <OnAxis day sim policy/>
                    <Raised sim/>
                    <Sum sim policy/>
                    <Period sim/>
                </div>
            </div>
        </div>
    }
}

#[component]
fn Headline(answer: ReadSignal<Answer>, sim: Memo<Option<SimulationDto>>) -> impl IntoView {
    let head = Memo::new(move |_| answer.with(|a| head(a.as_ref())));
    let figure = Signal::derive(move || {
        sim.with(|s| s.as_ref().and_then(taken))
            .unwrap_or(Minutes::ZERO)
    });
    view! {
        <header class="sim-head">
            <p class="sub">{words::page::LEAD}</p>
            <h1 class="lt" aria-live="polite">
                {move || match head.get() {
                    Head::Figure => view! { <span class="swap"><Count value=figure fmt=result_text/></span> }.into_any(),
                    Head::Says(t) => view! { <Swap value=t/> }.into_any(),
                }}
            </h1>
            <p class="sub">{move || sim.with(|s| s.as_ref().map(under))}</p>
        </header>
    }
}

/// What kind of day it is, and the ready-made ones: the one on screen is lit.
#[component]
fn Kinds(mode: RwSignal<Mode>, day: Memo<SimDayDto>, put: Callback<usize>) -> impl IntoView {
    use text::common::whole_day;
    let c = ctx();
    let women = Memo::new(move |_| matches!(c.status.get(), Some(Ok(s)) if s.women_day));
    let chip = move |(m, label): (Mode, &'static str)| {
        view! {
            <button class="chipb" type="button" aria-pressed=move || (mode.get() == m).to_string()
                on:click=move |_| mode.set(m)>{label}</button>
        }
    };
    view! {
        <section>
            <h2 class="cap">{text::calendar::table::column::DAY}</h2>
            <div class="grp">
                <div class="row block">
                    <div class="chips" role="group" aria-label=text::reports::import::DAY_KIND>
                        {[
                            (Mode::Work, words::day::WORK),
                            (Mode::Whole(LeaveKind::Daily), text::requests::kind::DAILY_LEAVE),
                            (Mode::Whole(LeaveKind::Sick), whole_day::SICK),
                        ].map(chip).collect_view()}
                        <Show when=move || women.get()>{move || chip((Mode::Whole(LeaveKind::Women), whole_day::WOMEN))}</Show>
                        {chip((Mode::Whole(LeaveKind::Unpaid), whole_day::UNPAID))}
                    </div>
                </div>
                <div class="row block">
                    <span class="sub">{words::page::SAMPLES}</span>
                    <div class="chips" role="group" aria-label=words::page::SAMPLES>
                        {SAMPLES.iter().enumerate().map(|(i, s)| {
                            let its = s.day();
                            let on = Memo::new(move |_| day.with(|d| *d == its));
                            view! {
                                <button class="chipb" type="button" aria-pressed=move || on.get().to_string()
                                    on:click=move |_| put.run(i)>{s.name}</button>
                            }
                        }).collect_view()}
                    </div>
                </div>
            </div>
        </section>
    }
}

/// The typed stretches of a list, each with a button that takes it away.
fn typed(
    list: RwSignal<Vec<Row>>,
    name: &'static str,
    id: &'static str,
    remove: &'static str,
) -> impl IntoView {
    use text::requests::form;
    let field =
        move |value: RwSignal<String>, id: String, from: &'static str, hint: &'static str| {
            let label = words::times::From { what: name, from }.to_string();
            view! { <ClockInput id value placeholder=hint label/> }
        };
    view! {
        <For each=move || list.get() key=|r| r.key let:r>
            <div class="row fold-row sim-row">
                <span>{name}</span>
                <span class="acts">
                    {field(r.from, format!("sim-{id}-a-{}", r.key), form::FROM, words::times::OUT_EXAMPLE)}
                    <span>{words::page::UNTIL}</span>
                    {field(r.to, format!("sim-{id}-b-{}", r.key), form::TO, words::times::BACK_EXAMPLE)}
                    <button class="btn round" type="button" title=text::common::REMOVE aria-label=remove
                        on:click=move |_| list.update(|v| v.retain(|x| x.key != r.key))><Icon d=icons::X/></button>
                </span>
            </div>
        </For>
    }
}

/// How many breaks, and how many hourly leaves, a day may have.
const MOST: usize = 3;

#[component]
fn Hours(
    arrival: RwSignal<u16>,
    departure: RwSignal<u16>,
    breaks: RwSignal<Vec<Row>>,
    key: Callback<(), u32>,
) -> impl IntoView {
    use text::calendar::table::column;
    let at = |m: u16| clock(Minutes(m.into()));
    let slider = move |id: &'static str,
                       label: &'static str,
                       value: RwSignal<u16>,
                       range: (u16, u16)| {
        view! {
            <div class="row block hour-row">
                <span class="hour-h"><label for=id>{label}</label><b>{move || at(value.get())}</b></span>
                <span class="hour-s">
                    <span class="sub">{at(range.0)}</span>
                    <Slide id label range step=STEP value say=move |m: u16| at(m) on_input=|_: u16| ()/>
                    <span class="sub">{at(range.1)}</span>
                </span>
            </div>
        }
    };
    view! {
        <section>
            <h2 class="cap">{words::times::TITLE}</h2>
            <div class="grp">
                {slider("sim-in", column::ENTRY, arrival, ARRIVE)}
                {slider("sim-out", column::EXIT, departure, LEAVE)}
                {typed(breaks, words::times::OUT, "out", words::page::REMOVE_OUT)}
                <div class="row set-acts">
                    <button class="btn" type="button" disabled=move || { breaks.with(Vec::len) >= MOST }
                        on:click=move |_| {
                            // A half hour at noon, or in the middle of the day.
                            let (a, d) = (i32::from(arrival.get_untracked()), i32::from(departure.get_untracked()));
                            let at = if a < 12 * 60 && d > 13 * 60 { 12 * 60 } else { (a + d) / 2 };
                            breaks.update(|b| b.push(Row::new(key.run(()), Minutes(at), Minutes(at + 30))));
                        }>{words::times::ADD_OUT}</button>
                </div>
            </div>
        </section>
    }
}

#[component]
fn Leaves(
    arrival: RwSignal<u16>,
    departure: RwSignal<u16>,
    breaks: RwSignal<Vec<Row>>,
    leaves: RwSignal<Vec<Row>>,
    policy: Memo<Option<dto::PolicyBounds>>,
    key: Callback<(), u32>,
) -> impl IntoView {
    let float = move || {
        policy
            .get_untracked()
            .map_or((Minutes::hm(8, 0), Minutes::hm(17, 0)), |p| {
                (p.float_start, p.float_end)
            })
    };
    let add = move |a: Minutes, b: Minutes| leaves.update(|l| l.push(Row::new(key.run(()), a, b)));
    let full = Signal::derive(move || leaves.with(Vec::len) >= MOST);
    let gap = Memo::new(move |_| breaks.get().into_iter().find_map(Row::span));
    view! {
        <section>
            <h2 class="cap">{text::day::timeline::legend::HOURLY_LEAVE}</h2>
            <div class="grp">
                {typed(leaves, text::calendar::cell::LEAVE, "leave", words::page::REMOVE_LEAVE)}
                <div class="row set-acts">
                    <button class="btn" type="button" disabled=full on:click=move |_| {
                        let start = float().0;
                        add(start, Minutes(arrival.get_untracked().into()).max(start + Minutes(5)));
                    }>{words::times::ADD_MORNING}</button>
                    <button class="btn" type="button" disabled=full on:click=move |_| {
                        let end = float().1;
                        add(Minutes(departure.get_untracked().into()).min(end - Minutes(5)), end);
                    }>{words::times::ADD_EVENING}</button>
                    <button class="btn" type="button" disabled=move || full.get() || gap.get().is_none()
                        on:click=move |_| if let Some((a, b)) = gap.get_untracked() { add(a, b) }>{words::times::ADD_OVER_GAP}</button>
                </div>
            </div>
        </section>
    }
}

#[component]
fn OnAxis(
    day: Memo<SimDayDto>,
    sim: Memo<Option<SimulationDto>>,
    policy: Memo<Option<dto::PolicyBounds>>,
) -> impl IntoView {
    use text::day::timeline::legend;
    let drawn = Memo::new(move |_| day.with(|d| sim.with(|s| bars(d, s.as_ref()))));
    let core = Memo::new(move |_| {
        policy
            .get()
            .map_or((Minutes::hm(10, 0), Minutes::hm(16, 0)), |p| {
                (p.core_start, p.core_end)
            })
    });
    let has = move |class: &'static str| {
        Memo::new(move |_| drawn.with(|b| b.iter().any(|b| b.class.starts_with(class))))
    };
    let (leave, missed) = (has("leave"), has("penalty"));
    view! {
        <section>
            <h2 class="cap">{words::page::AXIS}</h2>
            <div class="grp sim-axis">
                <LiveAxis bars=drawn core label=words::timeline::LABEL/>
                <div class="axis-says">
                    <span class="st"><span class="dot presence"></span>{legend::PRESENCE}</span>
                    <Show when=move || leave.get()><span class="st swap"><span class="dot leave"></span>{legend::HOURLY_LEAVE}</span></Show>
                    <Show when=move || missed.get()><span class="st swap"><span class="dot core-deficit"></span>{words::page::OUT_OF_CORE}</span></Show>
                </div>
            </div>
        </section>
    }
}

#[component]
fn Raised(sim: Memo<Option<SimulationDto>>) -> impl IntoView {
    let lines = Memo::new(move |_| sim.with(|s| s.as_ref().map(raised)).unwrap_or_default());
    let clear = Memo::new(move |_| lines.with(Vec::is_empty));
    view! {
        <section>
            <h2 class="cap">{words::issues::TITLE}</h2>
            <div class="grp" aria-live="polite">
                <Show when=move || clear.get()>
                    <div class="row fold-row"><span class="st"><span class="dot approved"></span>{words::raises::NONE}</span></div>
                </Show>
                <For each=move || lines.get() key=|l| l.clone() let((dot, line, fix))>
                    <div class="row fold-row raise">
                        <span class=format!("dot {dot}")></span>
                        <span class="lbl"><span>{line}</span>{fix.map(|f| view! { <span class="hint">{f}</span> })}</span>
                    </div>
                </For>
            </div>
        </section>
    }
}

/// The formula, line by line, in the day panel's words. A line that takes nothing is quiet.
#[component]
fn Sum(sim: Memo<Option<SimulationDto>>, policy: Memo<Option<dto::PolicyBounds>>) -> impl IntoView {
    use text::day::calc as w;
    let whole = Memo::new(move |_| {
        sim.with(|s| matches!(s, Some(s) if matches!(s.state, DayState::DailyLeave)))
    });
    let b = Memo::new(move |was: Option<&Option<dto::Breakdown>>| {
        sim.with(|s| match s.as_ref()?.state {
            DayState::Complete { breakdown: b, .. }
            | DayState::Incomplete {
                counted: Some(b), ..
            } => Some(b),
            _ => None,
        })
        // While the next day is worked out, and under a whole-day leave, the last one stays.
        .or_else(|| was.copied().flatten())
    });
    let counted = Memo::new(move |_| {
        sim.with(|s| match s.as_ref()?.state {
            DayState::Complete { counted, .. } => counted.map(|c| c.result),
            _ => None,
        })
    });
    let part = move |f: fn(&dto::Breakdown) -> Minutes| {
        Signal::derive(move || b.with(|b| b.as_ref().map_or(Minutes::ZERO, f)))
    };
    let line = move |label: Signal<String>, f: fn(&dto::Breakdown) -> Minutes| {
        let value = part(f);
        view! {
            <div class="row" class:quiet=move || value.get() == Minutes::ZERO>
                <span>{move || label.get()}</span><b class="v"><Count value fmt=span/></b>
            </div>
        }
    };
    // Only on a day that has one.
    let some = move |label: Signal<String>, f: fn(&dto::Breakdown) -> Minutes| {
        let value = part(f);
        view! {
            <Show when=move || { value.get() > Minutes::ZERO }>
                <div class="row fold-row"><span>{move || label.get()}</span><b class="v"><Count value fmt=span/></b></div>
            </Show>
        }
    };
    let says = |t: &'static str| Signal::derive(move || t.to_string());
    let named = move |f: fn(&dto::PolicyBounds) -> String| {
        Signal::derive(move || policy.with(|p| p.as_ref().map(f)).unwrap_or_default())
    };
    let window = named(|p| {
        w::outside(w::Window {
            from: clock(p.count_from),
            until: clock(p.count_until),
        })
    });
    let result = part(|b| b.result);
    view! {
        <section>
            <h2 class="cap">{words::page::CALC}</h2>
            <div class="grp sim-sum">
                <Show when=move || whole.get() fallback=move || view! {
                    {line(says(w::PRESENCE), |b| b.presence)}
                    {some(window, |b| b.outside)}
                    {some(says(w::BRIDGED), |b| b.bridged)}
                    {line(says(w::LEAVE), |b| b.leave)}
                    {some(named(|p| w::late(clock(p.core_start))), |b| b.late)}
                    {some(named(|p| w::early(clock(p.core_end))), |b| b.early)}
                    <div class="row sum"><b>{w::WORKED}</b><b class="v"><Count value=part(|b| b.worked) fmt=span/></b></div>
                    {some(says(w::DOUBLED), |b| b.doubled)}
                    <div class="row"><span>{words::sum::RESULT}</span><b class="v"><Count value=result fmt=result_text/></b></div>
                    {move || counted.get().map(|c| view! {
                        <div class="row fold-row"><span>{words::sum::COUNTED}</span><b class="v bad">{result_text(c)}</b></div>
                    })}
                }>
                    <div class="row fold-row"><span class="st"><span class="dot leave"></span>{words::calc::WHOLE_DAY_LEAVE}</span></div>
                </Show>
            </div>
        </section>
    }
}

/// The period's balance before the day and with it.
#[component]
fn Period(sim: Memo<Option<SimulationDto>>) -> impl IntoView {
    use words::period as w;
    let of = move |f: fn(&SimulationDto) -> Option<Minutes>| {
        Signal::derive(move || {
            sim.with(|s| s.as_ref().and_then(f))
                .unwrap_or(Minutes::ZERO)
        })
    };
    let used = Memo::new(move |_| {
        sim.with(|s| s.as_ref().map(|s| s.leave_used))
            .filter(|u| *u > Minutes::ZERO)
    });
    let catch_up = Memo::new(move |_| {
        sim.with(|s| {
            s.as_ref()
                .and_then(|s| s.catch_up_after.map(|c| (c.days_left, c.per_day)))
        })
    });
    view! {
        <section>
            <h2 class="cap">{w::TITLE}</h2>
            <div class="grp">
                <div class="row"><span>{w::BEFORE}</span><b class="v"><bdi dir="ltr"><Count value=of(|s| Some(s.balance_before)) fmt=balance/></bdi></b></div>
                <div class="row"><span>{w::AFTER}</span><b class="v"><bdi dir="ltr"><Count value=of(|s| s.balance_after) fmt=balance/></bdi></b></div>
                {move || used.get().map(|u| view! {
                    <div class="row fold-row"><span>{w::QUOTA}</span><b class="v">{span(u)}</b></div>
                })}
                {move || catch_up.get().map(|(days, more)| view! {
                    <div class="row"><span>{w::to_zero(num(days))}</span><b class="v">{w::per_day(span(more))}</b></div>
                })}
            </div>
        </section>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_break_splits_the_day_only_inside_it() {
        let at = |h| Minutes::hm(h, 0);
        let day = |outs| day_of(Mode::Work, (at(8), at(17)), outs, vec![]).stays;
        assert_eq!(day(vec![]).len(), 1);
        let two = day(vec![(at(12), at(13))]);
        assert_eq!((two[0].start, two[0].end), (at(8), Some(at(12))));
        assert_eq!((two[1].start, two[1].end), (at(13), Some(at(17))));
        // Before the entry, or past the exit: no break of this day.
        assert_eq!(day(vec![(at(7), at(9)), (at(16), at(18))]).len(), 1);
        // The one inside another's hours adds nothing.
        assert_eq!(day(vec![(at(12), at(14)), (at(12), at(13))]).len(), 2);
    }

    #[test]
    fn an_exit_is_never_before_its_entry() {
        let d = day_of(
            Mode::Work,
            (Minutes::hm(12, 0), Minutes::hm(11, 0)),
            vec![],
            vec![],
        );
        assert_eq!(d.stays[0].end, Some(Minutes::hm(12, 1)));
    }

    #[test]
    fn a_whole_day_leave_has_no_stays() {
        let d = day_of(
            Mode::Whole(LeaveKind::Sick),
            (Minutes::hm(8, 0), Minutes::hm(17, 0)),
            vec![],
            vec![],
        );
        assert_eq!(d.whole_day, Some(LeaveKind::Sick));
        assert!(d.stays.is_empty());
    }

    #[test]
    fn each_ready_made_day_is_its_own() {
        let all: Vec<SimDayDto> = SAMPLES.iter().map(Sample::day).collect();
        for (i, d) in all.iter().enumerate() {
            assert!(all[..i].iter().all(|x| x != d), "{}", SAMPLES[i].name);
        }
    }
}
