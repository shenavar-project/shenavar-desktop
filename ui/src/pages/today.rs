//! Today: when can I leave, how the day stands, this week.

use domain::Minutes;
use dto::{BalanceExit, DayDetailDto, ExitState, LeaveKind, MonthDto, PunchKind, TodayDto};
use leptos::prelude::*;
use leptos_router::components::A;

use crate::app::{Icon, Toolbar, ctx, current_period};
use crate::fold::Unfold;
use crate::format::{balance, clock, long_date, num, span, weekday_name};
use crate::noted::{Ask, exit_start};
use crate::status::{
    approval_class, approval_text, day_class, kind_text, note_class, note_text, reason_text,
};
use crate::{api, format, icons, pages};
use text::common::punch;
use text::today as t;

#[derive(Clone)]
struct Data {
    today: TodayDto,
    day: DayDetailDto,
    month: MonthDto,
}

async fn load(known: Option<dto::StatusDto>) -> Result<Data, dto::ErrorDto> {
    let today = api::today().await?;
    let j = today.jalali;
    let day = api::day(&format::jalali_path(j)).await?;
    // The window knows the period already, unless the day has turned since.
    let (y, m) = match known.filter(|s| s.today == today.date) {
        Some(s) => current_period(&s),
        None => current_period(&api::status().await?),
    };
    let month = api::month(y, m).await?;
    Ok(Data { today, day, month })
}

#[component]
pub fn Today() -> impl IntoView {
    let c = ctx();
    let epoch = c.epoch;
    let data = LocalResource::new(move || {
        epoch.track();
        load(c.status.get_untracked().and_then(Result::ok))
    });
    // The very first sync is still bringing the days: shapes in their places, not an empty day.
    let empty = move || {
        c.syncing.get()
            && matches!(c.status.get(), Some(Ok(s)) if s.last_sync.is_none() && s.logged_in)
    };
    let shown = crate::app::show_with(data, || view! { <Loading/> }.into_any(), view);
    view! {
        // The widget (a small always-on-top window with these numbers) opens from here too: the
        // system's title bar is the default now, and some desktops hide the tray.
        <Toolbar title=t::TITLE.into() end=Box::new(|| view! { <crate::bell::Bell/> }.into_any())>
            <button class="tbb icon" type="button" aria-label=t::WIDGET title=t::WIDGET_TIP
                on:click=|_| leptos::task::spawn_local(async { let _ = api::toggle_widget().await; })>
                <Icon d=icons::WIDGET/>
            </button>
        </Toolbar>
        <div class="body today">
            {move || empty().then(|| view! { <Loading/> })}
            <div class="contents" class:gone=empty>{shown}</div>
        </div>
    }
}

/// The screen's shapes while there is nothing to show yet.
#[component]
fn Loading() -> impl IntoView {
    let line = |w: u16, h: u16| {
        view! { <span class="bone" style=format!("width: min({w}px, 100%); height: {h}px")></span> }
    };
    let card = move || {
        view! {
            <div class="grp skel-card">{line(271, 14)}{line(361, 14)}{line(225, 14)}</div>
        }
    };
    view! {
        <div class="stack today-skel" role="status">
            <p class="over">{t::SYNCING}</p>
            {line(420, 40)}
            <div class="grp skel-card day-card">{line(180, 28)}<span class="bone" style="height: 20px"></span>{line(90, 14)}</div>
            <div class="today-cols">{card()}{card()}</div>
        </div>
    }
}

/// The answer with its time drawn large, once: the rest of the sentence is around it. `None` when the answer
/// isn't a time.
fn around(title: &str, today: &TodayDto) -> Option<(String, String, String)> {
    let ExitState::LeaveAt { at, .. } = today.exit else {
        return None;
    };
    let time = clock(at);
    let (before, after) = title.split_once(&time)?;
    Some((before.trim().into(), time, after.trim().into()))
}

/// The answer, and a line under it where the card doesn't already say it.
fn headline(today: &TodayDto) -> (String, String) {
    use t::headline as h;
    match today.exit {
        ExitState::LeaveAt { at, in_minutes } => (
            if in_minutes > Minutes::ZERO {
                h::leave_at(clock(at))
            } else {
                h::leave_from(clock(at))
            },
            String::new(),
        ),
        ExitState::NoPunchYet => (h::NO_PUNCH_YET.into(), h::NO_PUNCH_YET_SUB.into()),
        ExitState::EveningLeaveBooked => {
            let start = today
                .leaves
                .iter()
                .find_map(|l| match l.kind {
                    dto::LeaveKind::Hourly { start, end } if end >= Minutes::hm(16, 0) => {
                        Some(start)
                    }
                    _ => None,
                })
                .map(|s| h::leave_at(clock(s)))
                .unwrap_or_else(|| h::EVENING_LEAVE.into());
            (start, h::EVENING_LEAVE_SUB.into())
        }
        ExitState::OutOfReach { until, left } => (
            h::OutOfReach {
                until: clock(until),
                left: span(left),
            }
            .to_string(),
            h::out_of_reach_sub(clock(until)),
        ),
        ExitState::Done { breakdown } => (
            h::done(format::result_text(breakdown.result)),
            // The card says it, unless there is no entry to draw one from.
            if today.first_in.is_some() {
                String::new()
            } else {
                h::done_sub(span(breakdown.worked))
            },
        ),
        ExitState::DayOff => (h::DAY_OFF.into(), String::new()),
        ExitState::DailyLeave => (h::DAILY_LEAVE.into(), String::new()),
        ExitState::Incomplete { reason } => {
            // The missing side named (1405/09/25), from today's punches without a pair.
            let what = match reason {
                dto::IncompleteReason::UnpairedPunch => {
                    crate::status::missing_text(&today.unpaired).unwrap_or(reason_text(reason))
                }
                _ => reason_text(reason),
            };
            (h::INCOMPLETE.into(), what.into())
        }
        ExitState::Unknown => (h::UNKNOWN.into(), String::new()),
    }
}

/// What the day's bar is made of. Its whole length is the day, from the entry to the time that
/// leaves no deficit (or to now, past it, or to the exit).
#[derive(Debug, Clone, PartialEq)]
struct DayBar {
    start: Minutes,
    end: Minutes,
    /// Worked, over the full day, or on an hourly leave; a break between two is left empty.
    parts: Vec<(Part, Minutes, Minutes)>,
    /// The clock times named under it.
    ticks: Vec<Minutes>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Part {
    Work,
    Over,
    Leave,
}

/// Two names nearer than this share of the bar would touch.
const NEAR: f64 = 0.075;

impl DayBar {
    fn of(today: &TodayDto, core: (Minutes, Minutes)) -> Option<DayBar> {
        let start = today.first_in?;
        // Up to here the day is owed; after it, overtime.
        let (full, reached) = match today.exit {
            ExitState::LeaveAt { at, .. } => (at, today.now),
            ExitState::OutOfReach { until, .. } => (until, today.now),
            ExitState::EveningLeaveBooked => (evening_leave(today)?, today.now),
            ExitState::Done { breakdown } => {
                let out = last_out(today)?;
                (out + breakdown.result.min(Minutes::ZERO), out)
            }
            _ => return None,
        };
        let end = full.max(reached).max(start + Minutes(1));
        let mut parts = Vec::new();
        let mut add = |part, from: Minutes, to: Minutes| {
            let (from, to) = (from.max(start), to.min(end));
            if to > from {
                parts.push((part, from, to));
            }
        };
        for (from, to) in stays(today, reached) {
            add(Part::Work, from, to.min(full));
            add(Part::Over, from.max(full), to);
        }
        for l in &today.leaves {
            if let (LeaveKind::Hourly { start, end }, true) =
                (l.kind, l.status != dto::Approval::Rejected)
            {
                add(Part::Leave, start, end);
            }
        }
        parts.sort_by_key(|(_, from, _)| *from);

        // Both ends are named; the rest where there is room, the leaving time first.
        let mut ticks = vec![start, end];
        let len = f64::from((end - start).0);
        for t in [full, core.1, core.0] {
            let room = |x: &Minutes| f64::from((t - *x).0.abs()) / len >= NEAR;
            if t > start && t < end && ticks.iter().all(room) {
                ticks.push(t);
            }
        }
        ticks.sort();
        Some(DayBar {
            start,
            end,
            parts,
            ticks,
        })
    }

    /// Where `m` falls, in percent of the bar.
    fn at(&self, m: Minutes) -> f64 {
        let m = m.max(self.start).min(self.end);
        f64::from((m - self.start).0) / f64::from((self.end - self.start).0) * 100.0
    }
}

/// The hourly leave that takes the evening: its start.
fn evening_leave(today: &TodayDto) -> Option<Minutes> {
    today
        .leaves
        .iter()
        .filter_map(|l| match l.kind {
            LeaveKind::Hourly { start, .. } => Some(start),
            _ => None,
        })
        .max()
}

/// Today's times that count, the system's and the user's own, in order.
fn times(today: &TodayDto) -> Vec<(PunchKind, Minutes)> {
    let mut all: Vec<_> = today
        .punches
        .iter()
        .filter(|p| p.status != dto::Approval::Rejected)
        .map(|p| (p.kind, p.at))
        .collect();
    let lacks = |k: PunchKind| !today.punches.iter().any(|p| p.kind == k);
    let (no_in, no_out) = (lacks(PunchKind::In), lacks(PunchKind::Out));
    all.extend(
        today
            .assumed_in
            .filter(|_| no_in)
            .map(|m| (PunchKind::In, m)),
    );
    all.extend(
        today
            .assumed_out
            .filter(|_| no_out)
            .map(|m| (PunchKind::Out, m)),
    );
    all.sort_by_key(|(_, at)| *at);
    all
}

fn last_out(today: &TodayDto) -> Option<Minutes> {
    let out = |(k, at)| (k == PunchKind::Out).then_some(at);
    times(today).into_iter().rev().find_map(out)
}

/// The times spent in, the last one up to `reached` while still in.
fn stays(today: &TodayDto, reached: Minutes) -> Vec<(Minutes, Minutes)> {
    let mut out = Vec::new();
    let mut open = None;
    for (kind, at) in times(today) {
        match (kind, open) {
            (PunchKind::In, None) => open = Some(at),
            (PunchKind::Out, Some(from)) => {
                out.push((from, at));
                open = None;
            }
            _ => {}
        }
    }
    out.extend(open.map(|from| (from, reached)));
    out
}

/// The card under the headline: the hours so far, what is left, and the day's bar.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Worked {
    /// Worked so far. While still in, an early exit (`E`) isn't charged: it applies only on leaving.
    credited: Minutes,
    /// Of the required day, uncapped: 112 for 1:05 over a 9:00 day.
    percent: i32,
}

impl Worked {
    fn of(b: dto::Breakdown, required: Minutes, still_in: bool) -> Worked {
        let early = if still_in { b.early } else { Minutes::ZERO };
        let credited = (b.worked + early).max(Minutes::ZERO);
        let share = f64::from(credited.0) / f64::from(required.0.max(1));
        Worked {
            credited,
            percent: (share * 100.0).round() as i32,
        }
    }
}

fn day_card(today: &TodayDto, policy: &dto::PolicyBounds) -> Option<impl IntoView + use<>> {
    use t::bar as w;
    let bar = DayBar::of(today, (policy.core_start, policy.core_end))?;
    let worked = match today.exit {
        ExitState::Done { breakdown } => Worked::of(breakdown, policy.required, false),
        _ => Worked::of(today.if_out_now?, policy.required, true),
    };
    // What is left, or what is over.
    let (tone, side) = match today.exit {
        ExitState::LeaveAt { in_minutes, .. } if in_minutes > Minutes::ZERO => {
            ("", w::left(span(in_minutes)))
        }
        ExitState::LeaveAt { in_minutes, .. } => ("good", w::over(span(-in_minutes))),
        // Gone for the day, the headline has the result.
        _ => ("", String::new()),
    };
    let core = (
        policy.core_start.max(bar.start),
        policy.core_end.min(bar.end),
    );
    let parts = bar
        .parts
        .iter()
        .enumerate()
        .map(|(i, &(part, from, to))| {
            let class = match part {
                Part::Work => "lq",
                Part::Over => "lq over",
                Part::Leave => "lq leave",
            };
            let style = format!(
                "right: {:.2}%; width: {:.2}%; --n: {i}",
                bar.at(from),
                bar.at(to) - bar.at(from)
            );
            view! { <span class=class style=style></span> }
        })
        .collect_view();
    let last = bar.ticks.len() - 1;
    // The leaving time is the headline: the bar's end doesn't say it again.
    let said = match today.exit {
        ExitState::LeaveAt { at, .. } => Some(at),
        _ => None,
    };
    let ticks = bar
        .ticks
        .iter()
        .enumerate()
        .filter(|(_, at)| Some(**at) != said)
        .map(|(i, &at)| {
            let class = match i {
                0 => "tk first",
                i if i == last => "tk last",
                _ => "tk",
            };
            view! { <span class=class style=format!("right: {:.2}%", bar.at(at))>{clock(at)}</span> }
        })
        .collect_view();
    let percent = worked.percent;
    Some(view! {
        <section class="grp day-card">
            <div class="day-line">
                <span class="day-worked">
                    <b>{span(worked.credited)}</b>" "{w::WORKED}
                    <span class="day-share">{w::percent(num(percent))}</span>
                </span>
                <span class=format!("day-left {tone}")>{side}</span>
            </div>
            <div>
                <div class="daybar">
                    {(core.1 > core.0).then(|| view! {
                        <span class="core" role="img"
                            aria-label=w::Core { start: clock(policy.core_start), end: clock(policy.core_end) }.to_string()
                            title=w::Core { start: clock(policy.core_start), end: clock(policy.core_end) }.to_string()
                            style=format!("right: {:.2}%; width: {:.2}%", bar.at(core.0), bar.at(core.1) - bar.at(core.0))></span>
                    })}
                    <div class="day-tube" role="progressbar" aria-label=w::LABEL aria-valuemin="0" aria-valuemax="100"
                        aria-valuenow=percent.min(100).to_string()
                        aria-valuetext=t::ring::Label { credited: span(worked.credited), required: span(policy.required) }.to_string()>
                        {parts}
                    </div>
                </div>
                <div class="ticks">{ticks}</div>
            </div>
        </section>
    })
}

/// Opens the window that asks for one of today's times.
fn ask_time(today: &TodayDto, full: Minutes, kind: PunchKind) {
    let own = |k| match k {
        PunchKind::In => today.assumed_in,
        PunchKind::Out => today.assumed_out,
    };
    let of = |k| own(k).or_else(|| times(today).into_iter().find(|t| t.0 == k).map(|t| t.1));
    let other = match kind {
        PunchKind::In => PunchKind::Out,
        PunchKind::Out => PunchKind::In,
    };
    let start = match (own(kind), kind, today.first_in) {
        (Some(at), ..) => at,
        (None, PunchKind::Out, Some(a)) => exit_start(a, full, Some(today.now)),
        _ => today.now,
    };
    ctx().note_time.set(Some(Ask {
        date: today.date,
        kind,
        at: start,
        other: of(other),
        now: Some(today.now),
        noted: own(kind).is_some(),
        then_exit: false,
        full,
    }));
}

/// Before today's first entry: note it now, or another time.
fn ask_entry(today: &TodayDto, full: Minutes) -> impl IntoView + use<> {
    use t::punches as w;
    let today = StoredValue::new(today.clone());
    let now = today.with_value(|x| x.now);
    let busy = RwSignal::new(false);
    let c = ctx();
    let note_now = move |_| {
        busy.set(true);
        leptos::task::spawn_local(async move {
            match api::note_now(true).await {
                // Noted: the screen itself is the answer.
                Ok(n) if n.noted => {}
                Ok(n) => crate::app::toast_to(c.toast, n.text),
                Err(e) => crate::app::toast_to(c.toast, api::error_text(&e)),
            }
            c.refresh();
            busy.try_set(false);
        });
    };
    view! {
        <section class="grp ask-entry">
            <b>{w::ASK_ENTRY}</b>
            <span class="acts">
                <button class="btn lg" type="button"
                    on:click=move |_| today.with_value(|x| ask_time(x, full, PunchKind::In))>{w::OTHER_TIME}</button>
                <button class="btn pri lg" type="button" disabled=move || busy.get() on:click=note_now>
                    {w::entry_now(clock(now))}
                </button>
            </span>
        </section>
    }
}

/// Today's entries and exits; a time of the user's own opens to be changed or forgotten.
fn punches(d: &Data) -> impl IntoView + use<> {
    use t::punches as w;
    let today = StoredValue::new(d.today.clone());
    let full = d.day.policy.required;
    let ask = move |kind| today.with_value(|x| ask_time(x, full, kind));
    let has = |k| times(&d.today).iter().any(|t| t.0 == k);
    let own = |k: PunchKind, at: Option<Minutes>| {
        let name = match k {
            PunchKind::In => w::NOTE_ENTRY,
            PunchKind::Out => w::NOTE_EXIT,
        };
        at.filter(|_| !d.today.punches.iter().any(|p| p.kind == k))
            .map(move |at| {
                view! {
                    <div class="row">
                        <span>{if k == PunchKind::In { punch::ENTRY } else { punch::EXIT }}</span>
                        <span class="acts">
                            <span class="st"><span class="dot note"></span>{text::noted::rows::YOURS}</span>
                            <button class="v time-btn" type="button" title=name on:click=move |_| ask(k)>{clock(at)}</button>
                        </span>
                    </div>
                }
            })
    };
    let system = d
        .today
        .punches
        .iter()
        .map(|p| {
            view! {
                <div class="row">
                    <span>{if p.kind == PunchKind::In { punch::ENTRY } else { punch::EXIT }}</span>
                    <span class="acts">
                        <span class="st"><span class=format!("dot {}", approval_class(p.status))></span>{approval_text(p.status)}</span>
                        <span class="v">{clock(p.at)}</span>
                    </span>
                </div>
            }
        })
        .collect_view();
    // The exit still to come: noted here while today's times are the user's own (on today they
    // never mix with the system's), or said to be missing.
    let can_note = d.day.can_note && d.today.assumed_in.is_some();
    let exit = (!has(PunchKind::Out)).then(|| {
        view! {
            <div class="row">
                <span>{punch::EXIT}</span>
                {if can_note {
                    view! { <button class="btn sm" type="button" on:click=move |_| ask(PunchKind::Out)>{w::NOTE_EXIT}</button> }.into_any()
                } else {
                    view! { <span class="st"><span class="dot missing"></span>{punch::NOT_RECORDED}</span> }.into_any()
                }}
            </div>
        }
    });
    view! {
        <section>
            <h2 class="cap">{t::punches::TITLE}</h2>
            <div class="grp">
                {own(PunchKind::In, d.today.assumed_in)}
                {system}
                {own(PunchKind::Out, d.today.assumed_out)}
                {exit}
            </div>
        </section>
    }
}

/// Remarks on today's times: what a late entry or a long break asks for, a punch on the wrong side.
fn notes(today: &TodayDto) -> Option<impl IntoView + use<>> {
    let wrong_side = crate::status::wrong_side_text(&today.unpaired);
    let notes = today.notes.clone();
    if notes.is_empty() && wrong_side.is_none() {
        return None;
    }
    let line = |mark: AnyView, text: String| view! { <div class="row note-row">{mark}<span>{text}</span></div> };
    Some(view! {
        <div class="grp">
            {notes.into_iter().map(|n| line(
                match crate::status::note_icon(n) {
                    Some(icon) => view! { <span class=format!("note-ic {}", note_class(n)) aria-hidden="true"><Icon d=icon/></span> }.into_any(),
                    None => view! { <span class=format!("dot {}", note_class(n))></span> }.into_any(),
                },
                note_text(n),
            )).collect_view()}
            {wrong_side.map(|w| line(
                view! { <span class="note-ic deficit" aria-hidden="true"><Icon d=icons::SWAP/></span> }.into_any(),
                w,
            ))}
        </div>
    })
}

/// «اگر الان بروی» opens to the sum behind it: the breakdown's own terms.
fn if_now(b: dto::Breakdown, now: Minutes, policy: dto::PolicyBounds) -> impl IntoView {
    use t::times as f;
    let open = RwSignal::new(false);
    let mut terms = f::presence(span(b.presence));
    if b.leave > Minutes::ZERO {
        terms.push_str(&format!(" + {}", f::leave(span(b.leave))));
    }
    if b.late > Minutes::ZERO {
        let late = f::Late {
            time: clock(policy.core_start),
            span: span(b.late),
        };
        terms.push_str(&format!(" − {late}"));
    }
    if b.early > Minutes::ZERO {
        let early = f::Early {
            time: clock(policy.core_end),
            span: span(b.early),
        };
        terms.push_str(&format!(" − {early}"));
    }
    let terms = format!("{terms} = {}", f::worked(span(b.worked)));
    let dot = if b.result > Minutes::ZERO {
        "deficit"
    } else {
        "approved"
    };
    view! {
        <button class="row row-btn" type="button" aria-expanded=move || open.get().to_string()
            on:click=move |_| open.update(|o| *o = !*o)>
            <span class="two"><span>{f::IF_NOW}</span><span class="sub">{f::if_now_at(clock(now))}</span></span>
            <span class="st"><span class=format!("dot {dot}")></span>{format::result_text(b.result)}</span>
            <Unfold open=open class="line2"><span class="sub">{terms}</span></Unfold>
        </button>
    }
}

fn hours(d: &Data) -> impl IntoView + use<> {
    use t::times as w;
    let today = &d.today;
    let policy = d.day.policy;
    let still_in = matches!(today.exit, ExitState::LeaveAt { .. });
    // What today can still do for the period.
    let sub = match today.balance_exit {
        _ if today.month_balance == Minutes::ZERO => None,
        Some(BalanceExit::LeaveAt { at, in_minutes }) if in_minutes > Minutes::ZERO => {
            Some(w::zero_at(clock(at)))
        }
        Some(BalanceExit::LeaveAt { .. }) => Some(w::ZERO_NOW.to_string()),
        Some(BalanceExit::NotToday { left }) => Some(w::today_at_least(span(left))),
        _ => None,
    };
    let tone = match format::outcome(today.month_balance) {
        format::Outcome::Deficit => "bad",
        format::Outcome::Overtime => "good",
        format::Outcome::Even => "",
    };
    // Leaving later by the period's catch-up share clears its deficit by the end.
    let catch_up = match (today.exit, d.month.catch_up) {
        (ExitState::LeaveAt { at, .. }, Some(c)) => Some((at + c.per_day, c.per_day)),
        _ => None,
    };
    let core_left = policy.core_end - today.now;
    let total = today.month_balance;
    let period = format::period_name(d.month.month, d.month.range);
    view! {
        <section>
            <h2 class="cap">{w::TITLE}</h2>
            <div class="grp">
                <A href="/month?view=bars" attr:class="row row-btn">
                    <span class="two">
                        <span>{w::balance_until_yesterday(period)}</span>
                        {sub.map(|s| view! { <span class="sub">{s}</span> })}
                    </span>
                    <bdi class=format!("key {tone}") dir="ltr">{balance(total)}</bdi>
                </A>
                {catch_up.map(|(at, per_day)| view! {
                    <div class="row">
                        <span class="two"><span>{w::CLEAR_PERIOD}</span><span class="sub">{w::clear_period_sub(span(per_day))}</span></span>
                        <span class="v">{w::catch_up_exit(clock(at))}</span>
                    </div>
                })}
                {today.if_out_now.map(|b| if_now(b, today.now, policy))}
                {(still_in && core_left > Minutes::ZERO).then(|| view! {
                    <div class="row quiet"><span>{w::until_core_end(clock(policy.core_end))}</span><span>{span(core_left)}</span></div>
                })}
            </div>
        </section>
    }
}

/// Saturday to Wednesday, from the month's days.
fn week(d: &Data) -> impl IntoView + use<> {
    let today = &d.today;
    let start = today
        .date
        .add_days(-(format::week_col(today.weekday) as i32));
    let days: Vec<dto::DaySummary> = d
        .month
        .days
        .iter()
        .filter(|x| x.date >= start && x.date <= start.add_days(4))
        .cloned()
        .collect();
    view! {
        <section>
            <h2 class="cap">{t::week::TITLE}</h2>
            <div class="grp week">
                {days.into_iter().map(|x| {
                    let (weekday, day) = (weekday_name(x.weekday), num(x.jalali.day));
                    let label = if x.is_today {
                        t::week::Today { weekday, day }.to_string()
                    } else {
                        format!("{weekday} {day}")
                    };
                    let value = match x.state {
                        dto::DayState::Complete { breakdown, .. } => span(breakdown.worked),
                        dto::DayState::InProgress => t::week::IN_PROGRESS.into(),
                        dto::DayState::DailyLeave => t::week::LEAVE.into(),
                        dto::DayState::Off => kind_text(x.kind).into(),
                        dto::DayState::Incomplete { .. } => t::week::INCOMPLETE.into(),
                        _ if x.kind == dto::DayKind::Telework => t::week::TELEWORK.into(),
                        _ => "–".into(),
                    };
                    // A plain full day and one still ahead need no color.
                    let dot = match day_class(&x) {
                        "none" | "approved" | "today" => None,
                        other => Some(other),
                    };
                    view! {
                        <A href=pages::day_href(x.jalali) attr:class=if x.is_today { "is-today" } else { "" }>
                            <span class="d">{label}</span>
                            <span class="w-v">{dot.map(|c| view! { <span class=format!("dot {c}")></span> })}{value}</span>
                        </A>
                    }
                }).collect_view()}
            </div>
        </section>
    }
}

fn view(d: Data) -> impl IntoView {
    let today = &d.today;
    let policy = d.day.policy;
    let (title, sub) = headline(today);
    let mut over = format!(
        "{} · {}",
        long_date(today.jalali, today.weekday),
        kind_text(today.kind)
    );
    if today.provisional {
        over.push_str(" · ");
        over.push_str(t::date_line::UNAPPROVED);
    }
    let ask = today.exit == ExitState::NoPunchYet
        && matches!(today.kind, dto::DayKind::Work | dto::DayKind::Telework);
    let any_time = !times(today).is_empty();
    let notes = notes(today);
    let beside = any_time || notes.is_some();
    view! {
        <header class="hero-head">
            <p class="over">{over}</p>
            {match around(&title, today) {
                Some((before, time, after)) => view! {
                    <h1 class="hero at"><span>{before}</span>" "<b>{time}</b>" "<span>{after}</span></h1>
                }.into_any(),
                None => view! { <h1 class="hero">{title}</h1> }.into_any(),
            }}
            {(!sub.is_empty()).then(|| view! { <p class="hero-sub">{sub}</p> })}
        </header>
        {ask.then(|| ask_entry(today, policy.required))}
        {day_card(today, &policy)}
        <div class="today-cols" class:one=!beside>
            <div class="stack">
                {any_time.then(|| punches(&d))}
                {notes}
                <crate::profile::Occasions/>
                <crate::profile::Birthdays/>
            </div>
            {hours(&d)}
        </div>
        {week(&d)}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b(worked: Minutes, early: Minutes) -> dto::Breakdown {
        dto::Breakdown {
            presence: worked,
            leave: Minutes::ZERO,
            late: Minutes::ZERO,
            early,
            worked,
            result: Minutes::hm(9, 0) - worked,
            outside: Minutes::ZERO,
            bridged: Minutes::ZERO,
            doubled: Minutes::ZERO,
            deficit: Minutes::ZERO,
        }
    }

    /// The golden day (in at 08:47, still in), with these times instead.
    fn day(ins: &[(PunchKind, Minutes)], now: Minutes, exit: ExitState) -> TodayDto {
        let mut t: TodayDto = serde_json::from_str(include_str!(
            "../../../core/crates/dto/tests/golden/today.json"
        ))
        .expect("the golden day");
        let like = t.punches[0];
        t.punches = ins
            .iter()
            .map(|&(kind, at)| {
                let mut p = like;
                (p.kind, p.at) = (kind, at);
                p
            })
            .collect();
        t.first_in = ins.first().map(|p| p.1);
        (t.assumed_in, t.assumed_out, t.now, t.exit) = (None, None, now, exit);
        t.leaves.clear();
        t
    }

    const CORE: (Minutes, Minutes) = (Minutes::hm(10, 0), Minutes::hm(16, 0));
    use PunchKind::{In, Out};

    #[test]
    fn hours_keep_going_past_the_required_day() {
        let nine = Minutes::hm(9, 0);
        let w = Worked::of(b(Minutes::hm(10, 5), Minutes::ZERO), nine, false);
        assert_eq!((w.credited, w.percent), (Minutes::hm(10, 5), 112));
    }

    #[test]
    fn still_in_ignores_the_early_exit_charge() {
        // In at 08:00, now 12:00: leaving now would charge E = 4:00 (worked 0:00), but the
        // card shows the four hours done.
        let nine = Minutes::hm(9, 0);
        let w = Worked::of(b(Minutes::ZERO, Minutes::hm(4, 0)), nine, true);
        assert_eq!((w.credited, w.percent), (Minutes::hm(4, 0), 44));
        // Done with a heavy core-hour penalty never goes negative.
        let w = Worked::of(b(Minutes(-30), Minutes::hm(4, 0)), nine, false);
        assert_eq!(w.credited, Minutes::ZERO);
    }

    #[test]
    fn the_bar_runs_from_the_entry_to_the_leaving_time() {
        let at = Minutes::hm(17, 7);
        let now = Minutes::hm(14, 12);
        let exit = ExitState::LeaveAt {
            at,
            in_minutes: at - now,
        };
        let bar = DayBar::of(&day(&[(In, Minutes::hm(8, 7))], now, exit), CORE).expect("a bar");
        assert_eq!((bar.start, bar.end), (Minutes::hm(8, 7), at));
        assert_eq!(bar.parts, vec![(Part::Work, Minutes::hm(8, 7), now)]);
        assert_eq!(bar.ticks, vec![Minutes::hm(8, 7), CORE.0, CORE.1, at]);
    }

    #[test]
    fn past_the_leaving_time_the_rest_is_overtime_and_a_break_is_empty() {
        let at = Minutes::hm(17, 30);
        let now = Minutes::hm(18, 30);
        let times = [
            (In, Minutes::hm(8, 0)),
            (Out, Minutes::hm(12, 0)),
            (In, Minutes::hm(12, 30)),
        ];
        let exit = ExitState::LeaveAt {
            at,
            in_minutes: at - now,
        };
        let bar = DayBar::of(&day(&times, now, exit), CORE).expect("a bar");
        assert_eq!(
            bar.parts,
            vec![
                (Part::Work, Minutes::hm(8, 0), Minutes::hm(12, 0)),
                (Part::Work, Minutes::hm(12, 30), at),
                (Part::Over, at, now),
            ]
        );
    }

    #[test]
    fn names_that_would_touch_are_left_out() {
        // Leaving at 16:20: «۱۶:۰۰» has no room beside it.
        let at = Minutes::hm(16, 20);
        let now = Minutes::hm(12, 0);
        let exit = ExitState::LeaveAt {
            at,
            in_minutes: at - now,
        };
        let bar = DayBar::of(&day(&[(In, Minutes::hm(7, 20))], now, exit), CORE).expect("a bar");
        assert_eq!(bar.ticks, vec![Minutes::hm(7, 20), CORE.0, at]);
    }

    #[test]
    fn no_bar_without_an_entry_or_on_a_day_off() {
        let now = Minutes::hm(9, 0);
        assert_eq!(
            DayBar::of(&day(&[], now, ExitState::NoPunchYet), CORE),
            None
        );
        assert_eq!(DayBar::of(&day(&[], now, ExitState::DayOff), CORE), None);
    }
}
