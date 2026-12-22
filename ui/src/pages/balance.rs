//! The month's balance: totals, and time worked per day against the required line.

use domain::Minutes;
use dto::{DayState, MonthDto};
use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::use_params_map;
use text::balance as words;

use crate::api;
use crate::app::{
    ICON_CAL, ICON_CHECK, ICON_DOWN, ICON_LEAVE, ICON_LOCK, ICON_PROB, ICON_TIMER, ICON_TODAY,
    ICON_UP, ICON_WAIT, ICON_WORK, Icon, Toolbar, ctx, current_period, show_first,
};
use crate::format::{
    avg_time, balance, clock, day_month, is_jalali_month, num, period_title, range_text,
    result_text, span,
};
use crate::motion::count_up;
use crate::pages::day_href;
use crate::status::{day_class, day_reason};

const PLOT: f64 = 180.0;

/// `/balance` is the current period; `/balance/:y/:m` the one the calendar was showing.
#[component]
pub fn Balance() -> impl IntoView {
    let c = ctx();
    let params = use_params_map();
    let wanted = Memo::new(move |_| {
        let p = params.get();
        p.get("y")
            .and_then(|y| y.parse::<i32>().ok())
            .zip(p.get("m").and_then(|m| m.parse::<u8>().ok()))
    });
    // The period shown, once known, for the previous / next buttons.
    let ym = Memo::new(move |_| {
        wanted.get().or_else(|| match c.status.get() {
            Some(Ok(s)) => Some(current_period(&s)),
            _ => None,
        })
    });
    let month = LocalResource::new(move || {
        c.epoch.track();
        let wanted = wanted.get();
        async move {
            let (y, m) = match wanted {
                Some(v) => v,
                None => current_period(&api::status().await?),
            };
            api::month(y, m).await
        }
    });
    view! {
        <Toolbar title=words::TITLE.into()>
            <crate::pages::PeriodNav ym=ym base="/balance"/>
            <A href=move || ym.get().map_or_else(|| "/month".to_string(), |(y, m)| format!("/month/{y}/{m}"))
                attr:class="tbb" attr:title=words::BACK><Icon d=ICON_CAL/></A>
        </Toolbar>
        <div class="body">{show_first(month, view)}</div>
    }
}

/// `first`: the first time this visit shows it, so numbers count up and the bars grow.
///
/// The period is named once, in the hero's caption; the balance, its sign, an arrow and a meter
/// carry the rest, with symbols for the figures behind it (asked 1405/09/22: "more icons and
/// visuals, less texts … you say the month more than once").
fn view(m: MonthDto, first: bool) -> impl IntoView {
    let t = m.totals;
    let policy = match crate::app::ctx().status.get_untracked() {
        Some(Ok(s)) => s.policy,
        _ => None,
    };
    // Settings' «قوانین» can turn the doubling off: then nothing is charged here.
    let double = !policy.is_some_and(|p| !p.core_double);
    let day = policy.map_or(Minutes::hm(9, 0), |p| p.required);
    let today = m.days.iter().find(|d| d.is_today).map(|d| d.jalali);
    let title = if is_jalali_month(m.range) {
        period_title(m.month, m.range)
    } else {
        format!(
            "{} ({})",
            period_title(m.month, m.range),
            range_text(m.range)
        )
    };
    // By the dates, not the days' states: weekends and holidays ahead are `Off`, not `Future`.
    let not_started = m.range.start > m.today;
    let closed = m.range.end < m.today;
    let (tone, glyph, word) = if not_started {
        ("even", ICON_WAIT, words::pill::NOT_STARTED)
    } else if t.balance > Minutes::ZERO {
        ("deficit", ICON_DOWN, text::calendar::legend::DEFICIT)
    } else if t.balance < Minutes::ZERO {
        ("overtime", ICON_UP, text::calendar::table::status::OVERTIME)
    } else {
        ("even", ICON_CHECK, words::word::ZERO)
    };
    // Worked time and leave against the required: the meter, and the terms of the required.
    let required_all = Minutes(day.0 * t.counted_days as i32);
    let credited = Minutes(required_all.0 - t.balance.0);
    let fill = if required_all.0 > 0 {
        (f64::from(credited.0) / f64::from(required_all.0) * 100.0).clamp(0.0, 100.0)
    } else {
        0.0
    };
    // What it takes to reach zero, as chips: the extra a day and the days left, or why not.
    let chip = |icon: &'static str, cls: &'static str, text: String, label: String| {
        view! { <span class=format!("chip {cls}") role="note" aria-label=label><Icon d=icon/>{text}</span> }
    };
    let mut chips = Vec::new();
    if not_started {
        chips.push(chip(
            ICON_WAIT,
            "",
            words::pill::NOT_STARTED.into(),
            words::pill::NOT_STARTED_LONG.into(),
        ));
    } else if let Some(c) = m.catch_up {
        if c.reachable {
            chips.push(chip(
                ICON_TIMER,
                "accent",
                words::pill::per_day(span(c.per_day)),
                words::pill::per_day_long(span(c.per_day)),
            ));
        } else {
            chips.push(chip(
                ICON_PROB,
                "bad",
                words::pill::UNREACHABLE.into(),
                words::pill::unreachable_long(span(c.per_day)),
            ));
        }
        chips.push(chip(
            ICON_CAL,
            "",
            words::pill::days_left(num(c.days_left)),
            words::pill::days_left_long(num(c.days_left)),
        ));
    } else if closed {
        chips.push(chip(
            ICON_LOCK,
            "",
            words::pill::CLOSED.into(),
            words::pill::CLOSED_LONG.into(),
        ));
    } else if t.balance > Minutes::ZERO {
        chips.push(chip(
            ICON_CAL,
            "",
            words::pill::NO_DAYS.into(),
            words::pill::NO_DAYS_LONG.into(),
        ));
    }
    // The average entry and exit, over complete days (as the Excel summary takes them).
    let times = |pick: fn(&dto::DaySummary) -> Option<Minutes>| -> Vec<Minutes> {
        m.days
            .iter()
            .filter(|d| matches!(d.state, DayState::Complete { .. }))
            .filter_map(pick)
            .collect()
    };
    let ins = times(|d| d.first_in);
    let outs = times(|d| d.last_out);
    let (avg_in, avg_out) = (avg_time(&ins), avg_time(&outs));
    let (in_days, out_days) = (ins.len(), outs.len());

    let late_absent = m.days.iter().filter(|d| d.late_absent).count();
    let required = day;
    let worked: Vec<(dto::DaySummary, Minutes)> = m
        .days
        .iter()
        .filter(|d| !matches!(d.state, DayState::Off | DayState::Future))
        .map(|d| {
            let h = match d.state {
                DayState::Complete { breakdown, .. } => breakdown.worked,
                // A past problem day: what the balance counted for it (asked 1405/09/25).
                DayState::Incomplete {
                    counted: Some(c), ..
                } => c.worked,
                _ => required,
            };
            (d.clone(), h)
        })
        .collect();
    let max = worked
        .iter()
        .map(|(_, h)| h.0)
        .max()
        .unwrap_or(0)
        .max(required.0 + 60);
    let pct = move |v: Minutes| format!("{:.1}%", f64::from(v.0.max(0)) / f64::from(max) * 100.0);
    // The plot is PLOT px tall, above an 18 px row of day numbers.
    let goal_px = 18.0 + f64::from(required.0) / f64::from(max) * PLOT;
    // Unapproved days count like approved ones; incomplete days are listed apart.
    let unapproved: Vec<dto::DaySummary> = m
        .days
        .iter()
        .filter(|d| d.provisional && !matches!(d.state, DayState::Incomplete { .. }))
        .cloned()
        .collect();
    let pending: Vec<dto::DaySummary> = m
        .days
        .iter()
        .filter(|d| matches!(d.state, DayState::Incomplete { .. }) || d.noted)
        .cloned()
        .collect();

    // Only the kinds of day this period has, so the key stays short.
    let has = |cls: &str| worked.iter().any(|(d, _)| day_class(d) == cls);
    let hourly = worked
        .iter()
        .any(|(d, _)| matches!(d.state, DayState::Complete { breakdown, .. } if breakdown.leave > Minutes::ZERO));
    let legend = [
        ("approved", words::legend::COMPLETE),
        ("deficit", text::calendar::legend::DEFICIT),
        ("core-deficit", words::legend::CORE_DEFICIT),
        ("telework", words::legend::TELEWORK),
        ("leave", text::calendar::cell::LEAVE),
        ("missing", text::calendar::cell::INCOMPLETE),
    ]
    .into_iter()
    .filter(|(cls, _)| has(cls))
    .chain(hourly.then_some(("leave-hourly", text::day::timeline::legend::HOURLY_LEAVE)))
    .map(|(cls, name)| view! { <span class="st"><span class=format!("dot {cls}")></span>{name}</span> })
    .collect_view();
    view! {
        <header class="grp bal-hero">
            <div class="bh-top">
                <span class=format!("bh-glyph {tone}") aria-hidden="true"><Icon d=glyph/></span>
                <span class=format!("bh-v ltr {tone}") role="text" aria-label=words::ring::Label { balance: balance(t.balance), word }.to_string()>{count_up(t.balance, balance, first)}</span>
                <span class="bh-cap">
                    <span>{title}</span>
                    {today.map(|j| view! { <span class="bh-upto" title=words::ring::UP_TO_TODAY><Icon d=ICON_TODAY/>{day_month(j)}</span> })}
                </span>
            </div>
            {(required_all.0 > 0).then(|| view! {
                <div class=format!("bh-meter {tone}") role="meter" aria-valuemin="0" aria-valuemax="100" aria-valuenow=format!("{fill:.0}")
                    aria-label=words::tiles::WorkedLabel { done: span(credited), required: span(required_all) }.to_string()>
                    <span class=if first { "grow" } else { "" } style=format!("width: {fill:.1}%")></span>
                </div>
                <div class="bh-terms">
                    <span title=words::tiles::WORKED><Icon d=ICON_WORK/>{words::tiles::Of { done: span(credited), required: span(required_all) }.to_string()}</span>
                    <span class="s">{words::tiles::DaysTimes { days: num(t.counted_days), day: span(day) }.to_string()}</span>
                </div>
            })}
            {(!chips.is_empty()).then(|| view! { <div class="chips">{chips}</div> })}
        </header>

        <div class="grp metrics stats">
            <div title=text::common::duration::days(num(t.deficit_days))><span class="st"><span class="ic deficit"><Icon d=ICON_DOWN/></span>{text::calendar::legend::DEFICIT}</span><span class="v">{count_up(t.gross_deficit, span, first)}</span><span class="s">{text::common::duration::days(num(t.deficit_days))}</span></div>
            <div title=if double { words::tiles::CORE_ON } else { words::tiles::CORE_OFF }><span class="st"><span class="ic core-deficit"><Icon d=ICON_PROB/></span>{text::day::timeline::CORE}</span><span class="v">{count_up(t.core_penalty, span, first)}</span><span class="s">{if double { words::tiles::TWICE } else { words::tiles::ONCE }}</span></div>
            <div title=text::common::duration::days(num(t.overtime_days))><span class="st"><span class="ic approved"><Icon d=ICON_UP/></span>{text::calendar::table::status::OVERTIME}</span><span class="v">{count_up(t.gross_overtime, span, first)}</span><span class="s">{text::common::duration::days(num(t.overtime_days))}</span></div>
            <div title=words::tiles::LEAVE_LONG><span class="st"><span class="ic leave"><Icon d=ICON_LEAVE/></span>{text::calendar::cell::LEAVE}</span><span class="v">{count_up(t.leave_used, span, first)}</span><span class="s">{words::tiles::LEAVE}</span></div>
            <div title=words::tiles::INCOMPLETE_LONG><span class="st"><span class="ic missing"><Icon d=ICON_PROB/></span>{text::calendar::cell::INCOMPLETE}</span><span class="v">{num(t.incomplete_days)}</span><span class="s">{words::tiles::INCOMPLETE}</span></div>
            <div title=words::tiles::AverageLong { in_days: num(in_days), out_days: num(out_days) }.to_string()><span class="st"><span class="ic"><Icon d=ICON_TODAY/></span>{words::tiles::AVERAGE}</span><span class="v ltr-name">{format!("{} – {}", avg_in.map_or("—".to_string(), clock), avg_out.map_or("—".to_string(), clock))}</span><span class="s">{words::tiles::IN_OUT}</span></div>
        </div>
        // Asked 1405/09/25: say plainly that an incomplete day isn't fully calculated, so the
        // balance isn't final until it is fixed.
        {(t.incomplete_days > 0 || late_absent > 0).then(|| view! {
            <div class="banner warn bal-note" role="note">
                // The phone's triangle (1405/09/25).
                <span class="note-ic deficit" aria-hidden="true"><Icon d=crate::app::ICON_WARN/></span>
                <span class="banner-text">{
                    let mut parts = Vec::new();
                    if t.incomplete_days > 0 {
                        parts.push(words::unsettled::incomplete(num(t.incomplete_days)));
                    }
                    if late_absent > 0 {
                        parts.push(words::unsettled::late(num(late_absent)));
                    }
                    parts.push(text::calendar::unsettled::NOT_FINAL.into());
                    parts.join(" ")
                }</span>
                <A href="/issues" attr:class="btn sm">{words::unsettled::SEE_PROBLEMS}</A>
            </div>
        })}

        <section>
            <div class="cap">
                <span>{words::chart::TITLE}</span>
                <span class="legend">{legend}</span>
            </div>
            <div class="grp">
                <div class=if first { "bars grow" } else { "bars" } role="list" aria-label=words::chart::LABEL>
                    <div class="goal" style=format!("bottom: {goal_px:.1}px") aria-hidden="true"><span>{span(required)}</span></div>
                    {worked.into_iter().enumerate().map(|(i, (d, h))| {
                        let cls = day_class(&d);
                        // Hourly leave counted in the day: the top of its bar, in the leave color.
                        let leave = match d.state {
                            DayState::Complete { breakdown, .. } if breakdown.leave > Minutes::ZERO && h > Minutes::ZERO => {
                                Some(f64::from(breakdown.leave.0) / f64::from(h.0) * 100.0)
                            }
                            _ => None,
                        };
                        let tip = match d.state {
                            // Late with no leave: its hours, and the whole day in the balance.
                            DayState::Complete { breakdown, counted: Some(c) } => words::chart::DayLate { date: day_month(d.jalali), worked: span(breakdown.worked), result: result_text(breakdown.result), counted: result_text(c.result) }.to_string(),
                            DayState::Complete { breakdown, .. } if breakdown.leave > Minutes::ZERO => words::chart::DayLeave { date: day_month(d.jalali), worked: span(breakdown.worked), result: result_text(breakdown.result), leave: span(breakdown.leave) }.to_string(),
                            DayState::Complete { breakdown, .. } => format!("{} · {} · {}", day_month(d.jalali), span(breakdown.worked), result_text(breakdown.result)),
                            DayState::Incomplete { reason, counted: Some(c) } => words::chart::DayIncomplete { date: day_month(d.jalali), reason: day_reason(&d, reason), counted: result_text(c.result) }.to_string(),
                            DayState::Incomplete { reason, .. } => format!("{} · {}", day_month(d.jalali), day_reason(&d, reason)),
                            DayState::DailyLeave => words::chart::DayOffLeave { date: day_month(d.jalali), leave: crate::status::whole_day_name(d.leave) }.to_string(),
                            _ => day_month(d.jalali),
                        };
                        let label = tip.clone();
                        view! {
                            <A href=day_href(d.jalali) attr:class="b" attr:role="listitem" attr:aria-label=label>
                                <span class="tip">{tip}</span>
                                <span class="plot"><span class=format!("m {cls}") style=format!("height: {}; --i: {i}", pct(h))>
                                    {leave.map(|p| view! { <span class="lv" style=format!("height: {:.1}%", p.min(100.0))></span> })}
                                </span></span>
                                <span class="n">{num(d.jalali.day)}</span>
                            </A>
                        }
                    }).collect_view()}
                </div>
                {days_row(ICON_PROB, words::legend::INCOMPLETE, words::legend::INCOMPLETE_LONG, pending)}
                {days_row(ICON_WAIT, text::requests::timeline::LEGEND_PENDING, words::legend::PENDING_LONG, unapproved)}
            </div>
        </section>
    }
}

/// A row of day links under the chart, behind its symbol; nothing when there are none.
fn days_row(
    icon: &'static str,
    name: &'static str,
    label: &'static str,
    days: Vec<dto::DaySummary>,
) -> Option<impl IntoView> {
    (!days.is_empty()).then(|| {
        view! {
            <p class="days-row" aria-label=label>
                <span class="dr-name" title=label><Icon d=icon/>{name}</span>
                {days.into_iter().map(|d| view! { <A href=day_href(d.jalali) attr:class="chip">{day_month(d.jalali)}</A> }).collect_view()}
            </p>
        }
    })
}
