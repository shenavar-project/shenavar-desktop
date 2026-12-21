//! Today: when can I leave, how the day stands, this week.

use domain::Minutes;
use dto::{BalanceExit, DayDetailDto, ExitState, MonthDto, PunchKind, TodayDto};
use leptos::prelude::*;
use leptos_router::components::A;

use crate::app::{Icon, Toolbar, ctx, current_period};
use crate::format::{balance, clock, day_month, long_date, period_title, span, weekday_name};
use crate::noted::NotedTimes;
use crate::status::{
    approval_class, approval_text, day_class, kind_text, note_class, note_text, reason_text,
};
use crate::{api, format, pages};
use text::common::punch;
use text::today as t;

#[derive(Clone)]
struct Data {
    today: TodayDto,
    day: DayDetailDto,
    month: MonthDto,
}

async fn load() -> Result<Data, dto::ErrorDto> {
    let today = api::today().await?;
    let j = today.jalali;
    let day = api::day(&format::jalali_path(j)).await?;
    let (y, m) = current_period(&api::status().await?);
    let month = api::month(y, m).await?;
    Ok(Data { today, day, month })
}

#[component]
pub fn Today() -> impl IntoView {
    let epoch = ctx().epoch;
    let data = LocalResource::new(move || {
        epoch.track();
        load()
    });
    // The ring sweeps in the first time this visit shows it, not on every refresh after a sync.
    let sweep = StoredValue::new(true);
    view! {
        // The widget (a small always-on-top window with these numbers) opens from here too: the
        // system's title bar is the default now, and some desktops hide the tray.
        <Toolbar title=t::TITLE.into()>
            <button class="tbb" type="button" aria-label=t::WIDGET title=t::WIDGET_TIP
                on:click=|_| leptos::task::spawn_local(async { let _ = api::toggle_widget().await; })>
                <Icon d=crate::titlebar::ICON_WIDGET/>
            </button>
        </Toolbar>
        <div class="body">{crate::app::show(data, move |d| {
            let first = sweep.get_value();
            sweep.set_value(false);
            view(d, first)
        })}</div>
    }
}

fn headline(today: &TodayDto) -> (String, String) {
    use t::headline as h;
    match today.exit {
        ExitState::LeaveAt { at, in_minutes } => {
            let since = match (today.assumed_in, today.first_in) {
                (Some(a), _) => h::since_noted(clock(a)),
                (None, Some(f)) => h::since(clock(f)),
                (None, None) => String::new(),
            };
            let left = if in_minutes > Minutes::ZERO {
                h::left(span(in_minutes))
            } else {
                h::no_deficit_after(clock(at))
            };
            (
                if in_minutes > Minutes::ZERO {
                    h::leave_at(clock(at))
                } else {
                    h::leave_from(clock(at))
                },
                format!("{since} · {left}"),
            )
        }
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
            h::done_sub(span(breakdown.worked)),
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

/// While clocked in, two exit times side by side: zero deficit for today alone, and with the
/// period's balance so far (`TodayDto::balance_exit`), the time that brings the period to zero.
fn exits(today: &TodayDto, period: &str) -> Option<impl IntoView + use<>> {
    use t::exits as x;
    let ExitState::LeaveAt { at, .. } = today.exit else {
        return None;
    };
    let so_far = if today.month_balance == Minutes::ZERO {
        x::balance_zero(period)
    } else {
        x::Balance {
            period,
            result: format::result_text(today.month_balance),
        }
        .to_string()
    };
    let (cls, value, note) = match today.balance_exit? {
        BalanceExit::LeaveAt { at: b, in_minutes } => {
            let note = if in_minutes > Minutes::ZERO {
                format!("{so_far} · {}", x::more(span(in_minutes)))
            } else {
                format!("{so_far} · {}", x::FROM_NOW)
            };
            let cls = if b > at {
                "deficit"
            } else if b < at {
                "approved"
            } else {
                "today"
            };
            (cls, clock(b), note)
        }
        BalanceExit::NotToday { left } => (
            "core-deficit",
            x::NOT_TODAY.to_string(),
            format!("{so_far} · {}", x::not_today_sub(span(left))),
        ),
        BalanceExit::Unknown => return None,
    };
    Some(view! {
        <div class="exits">
            <div class="exit">
                <span class="st"><span class="dot today"></span>{x::TODAY}</span>
                <span class="v">{clock(at)}</span>
                <span class="sub">{x::TODAY_SUB}</span>
            </div>
            <div class="exit">
                <span class="st"><span class=format!("dot {cls}")></span>{x::with_balance(period)}</span>
                <span class="v">{value}</span>
                <span class="sub">{note}</span>
            </div>
        </div>
    })
}

/// The Today ring, from the day's breakdown.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Ring {
    /// Worked so far. While still in, an early exit (`E`) isn't charged: it applies only on leaving.
    credited: Minutes,
    /// The first lap, 0..=1, up to the required day.
    lap: f64,
    /// The second lap, 0..=1: overtime as a share of the required day.
    over_lap: f64,
    /// Uncapped: 112 for 1:05 over a 9:00 day.
    percent: i32,
    overtime: Option<Minutes>,
}

impl Ring {
    fn of(b: dto::Breakdown, required: Minutes, still_in: bool) -> Ring {
        let credited = if still_in {
            b.worked + b.early
        } else {
            b.worked
        }
        .max(Minutes::ZERO);
        let req = f64::from(required.0.max(1));
        let share = f64::from(credited.0) / req;
        let over = credited - required;
        Ring {
            credited,
            lap: share.min(1.0),
            over_lap: (share - 1.0).clamp(0.0, 1.0),
            percent: (share * 100.0).round() as i32,
            overtime: (over > Minutes::ZERO).then_some(over),
        }
    }
}

fn view(d: Data, sweep: bool) -> impl IntoView {
    let today = d.today.clone();
    let policy = d.day.policy;
    let (title, sub) = headline(&today);
    let exits = exits(&today, &period_title(d.month.month, d.month.range));
    let date_line = {
        let mut s = format!(
            "{} · {}",
            long_date(today.jalali, today.weekday),
            kind_text(today.kind)
        );
        if today.provisional {
            s.push_str(" · ");
            s.push_str(t::date_line::UNAPPROVED);
        }
        if today.assumed_in.is_some() {
            s.push_str(" · ");
            s.push_str(t::date_line::FROM_NOTE);
        }
        s
    };

    // The ring: time credited so far out of the required day; past it, a second lap of overtime.
    let ring = match today.exit {
        ExitState::Done { breakdown } => Some(Ring::of(breakdown, policy.required, false)),
        _ => today.if_out_now.map(|b| Ring::of(b, policy.required, true)),
    }
    .unwrap_or(Ring::of(
        dto::Breakdown {
            presence: Minutes::ZERO,
            leave: Minutes::ZERO,
            late: Minutes::ZERO,
            early: Minutes::ZERO,
            worked: Minutes::ZERO,
            result: policy.required,
            outside: Minutes::ZERO,
            bridged: Minutes::ZERO,
            doubled: Minutes::ZERO,
            deficit: policy.required,
        },
        policy.required,
        false,
    ));
    let circ = 2.0 * std::f64::consts::PI * 96.0;
    let dash = format!("{:.1} {:.1}", circ * ring.lap, circ);
    let over_dash = format!("{:.1} {:.1}", circ * ring.over_lap, circ);
    let ring_label = t::ring::Label {
        credited: span(ring.credited),
        required: span(policy.required),
    }
    .to_string();
    let ring_sub = match ring.overtime {
        Some(o) => t::ring::Over {
            percent: format::num(ring.percent),
            overtime: span(o),
        }
        .to_string(),
        None => t::ring::Under {
            required: span(policy.required),
            percent: format::num(ring.percent),
        }
        .to_string(),
    };
    let has_over = ring.overtime.is_some();

    let punches = today.punches.clone();
    let has_out = punches.iter().any(|p| p.kind == PunchKind::Out);
    let ask_times = today.assumed_in.is_some()
        || (today.exit == ExitState::NoPunchYet
            && matches!(today.kind, dto::DayKind::Work | dto::DayKind::Telework));
    let (assumed_in, assumed_out, now, date) =
        (today.assumed_in, today.assumed_out, today.now, today.date);
    let notes = today.notes.clone();
    let wrong_side = crate::status::wrong_side_text(&today.unpaired);

    // Leaving later by the period's catch-up share clears its deficit by the end.
    let catch_up = match (today.exit, d.month.catch_up) {
        (ExitState::LeaveAt { at, .. }, Some(c)) => Some((at + c.per_day, c.per_day)),
        _ => None,
    };
    let core_left = policy.core_end - today.now;
    let rows_time = view! {
        <div class="grp">
            {(core_left > Minutes::ZERO).then(|| view! {
                <div class="row"><span>{t::times::core_left(clock(policy.core_end))}</span><span class="v">{span(core_left)}</span></div>
            })}
            {today.if_out_now.map(|b| view! {
                <div class="row">
                    <span class="k">{t::times::if_out_now(clock(today.now))}</span>
                    <span class="st">
                        <span class=format!("dot {}", if b.result > Minutes::ZERO { if b.early > Minutes::ZERO || b.late > Minutes::ZERO { "core-deficit" } else { "deficit" } } else { "approved" })></span>
                        {format::result_text(b.result)}
                    </span>
                </div>
                // The breakdown's own terms, so the figure above is traceable.
                <div class="row"><span class="sub" style="font-size: 12px">{
                    use t::times as f;
                    let mut terms = f::presence(span(b.presence));
                    if b.leave > Minutes::ZERO { terms.push_str(&format!(" + {}", f::leave(span(b.leave)))); }
                    if b.late > Minutes::ZERO { terms.push_str(&format!(" − {}", f::Late { time: clock(policy.core_start), span: span(b.late) })); }
                    if b.early > Minutes::ZERO { terms.push_str(&format!(" − {}", f::Early { time: clock(policy.core_end), span: span(b.early) })); }
                    format!("{terms} = {}", f::worked(span(b.worked)))
                }</span></div>
            })}
            <div class="row">
                <span class="k">{t::times::balance_until_yesterday(period_title(d.month.month, d.month.range))}</span>
                <span class="v ltr">{balance(today.month_balance)}</span>
            </div>
            {catch_up.map(|(at, per_day)| view! {
                <div class="row">
                    <span class="k">{t::times::catch_up(span(per_day))}</span>
                    <span class="v">{t::times::catch_up_exit(clock(at))}</span>
                </div>
            })}
        </div>
    };

    // This week, Saturday to Wednesday, from the month's cells.
    let col = format::week_col(today.weekday) as i32;
    let week_start = today.date.add_days(-col);
    let week: Vec<dto::DaySummary> = d
        .month
        .days
        .iter()
        .filter(|x| x.date >= week_start && x.date <= week_start.add_days(4))
        .cloned()
        .collect();
    let month_total = d.month.totals.balance;
    let month_label = t::week::balance(period_title(d.month.month, d.month.range));

    view! {
        <header class="stack" style="gap: 4px">
            <span class="sub">{date_line}</span>
            <h1 class="lt">{title}</h1>
            <p class="sub">{sub}</p>
            {exits}
        </header>

        <crate::profile::Occasions/>
        <crate::profile::Birthdays/>

        <section class="cols">
            <div class="grp ring-card">
                <div class=if sweep { "ring sweep" } else { "ring" }>
                    <svg viewBox="0 0 220 220" role="img" aria-label=ring_label.clone() style=format!("--circ: {circ:.1}")>
                        <circle cx="110" cy="110" r="96" style="fill: none; stroke: var(--fill); stroke-width: 16px"></circle>
                        <circle class="arc" cx="110" cy="110" r="96" style=format!("fill: none; stroke: var(--today); stroke-width: 16px; stroke-linecap: round; stroke-dasharray: {dash}")></circle>
                        {has_over.then(|| view! {
                            <circle class="arc over" cx="110" cy="110" r="96" style=format!("fill: none; stroke: var(--approved); stroke-width: 16px; stroke-linecap: round; stroke-dasharray: {over_dash}")></circle>
                        })}
                    </svg>
                    <div class="c">
                        <span class="big">{span(ring.credited)}</span>
                        <span class="sub" style="font-size: 12px">{ring_sub}</span>
                    </div>
                </div>
                <div style="display: flex; gap: 16px">
                    <span class="st"><span class="dot today"></span>{t::ring::WORKED}</span>
                    {has_over.then(|| view! { <span class="st"><span class="dot approved"></span>{t::ring::OVERTIME}</span> })}
                </div>
            </div>

            <div class="stack">
                <div>
                    <div class="cap">{t::punches::TITLE}</div>
                    <div class="grp">
                        {ask_times.then(|| view! {
                            <NotedTimes date=date arrival=assumed_in departure=assumed_out now=Some(now)
                                label=t::punches::NOTED_LABEL/>
                        })}
                        {punches.into_iter().map(|p| view! {
                            <div class="row">
                                <span>{if p.kind == PunchKind::In { punch::ENTRY } else { punch::EXIT }}</span>
                                <span style="display: flex; align-items: center; gap: 14px">
                                    <span class="st"><span class=format!("dot {}", approval_class(p.status))></span>{approval_text(p.status)}</span>
                                    <span class="v">{clock(p.at)}</span>
                                </span>
                            </div>
                        }).collect_view()}
                        {(!has_out && !ask_times).then(|| view! {
                            <div class="row">
                                <span>{punch::EXIT}</span>
                                <span class="st"><span class="dot missing"></span>{punch::NOT_RECORDED}</span>
                            </div>
                        })}
                    </div>
                </div>
                {(!notes.is_empty() || wrong_side.is_some()).then(|| view! {
                    <div class="grp">
                        // The two that need a leave wear the phone's icons (1405/09/25); the rest a dot.
                        {notes.into_iter().map(|n| view! {
                            <div class="row"><span class="st note-line" style="color: var(--label)">{match crate::status::note_icon(n) {
                                Some(icon) => view! { <span class=format!("note-ic {}", note_class(n)) aria-hidden="true"><Icon d=icon/></span> }.into_any(),
                                None => view! { <span class=format!("dot {}", note_class(n))></span> }.into_any(),
                            }}{note_text(n)}</span></div>
                        }).collect_view()}
                        {wrong_side.map(|w| view! {
                            <div class="row"><span class="st note-line" style="color: var(--label)">
                                <span class="note-ic deficit" aria-hidden="true"><Icon d=crate::app::ICON_SWAP/></span>{w}
                            </span></div>
                        })}
                    </div>
                })}
                <div>
                    <div class="cap">{t::times::TITLE}</div>
                    {rows_time}
                </div>
            </div>
        </section>

        <section>
            <div class="cap">{t::week::TITLE}</div>
            <div class="grp week">
                {week.into_iter().map(|x| {
                    let label = if x.is_today {
                        t::week::Today {
                            weekday: weekday_name(x.weekday),
                            day: format::num(x.jalali.day),
                        }
                        .to_string()
                    } else {
                        format!("{} {}", weekday_name(x.weekday), format::num(x.jalali.day))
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
                    let cls = if x.is_today { "is-today" } else { "" };
                    view! {
                        <A href=pages::day_href(x.jalali) attr:class=cls>
                            <span class="d">{label}</span>
                            <span class="st" style="color: var(--label)"><span class=format!("dot {}", day_class(&x))></span>{value}</span>
                        </A>
                    }
                }).collect_view()}
                <A href="/balance">
                    <span class="d">{month_label}</span>
                    <span class="v" style="display: inline-flex; align-items: center; gap: 2px"><span class="ltr">{balance(month_total)}</span><svg class="ico" viewBox="0 0 24 24" style="width: 13px; height: 13px" aria-hidden="true"><path d="M15 6l-6 6 6 6"></path></svg></span>
                </A>
            </div>
            <p class="sub" style="margin-top: 8px">{t::week::Now { date: day_month(today.jalali), time: clock(today.now) }.to_string()}</p>
        </section>
    }
}

#[cfg(test)]
mod tests {
    use super::Ring;
    use domain::Minutes;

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

    #[test]
    fn ring_keeps_going_past_the_required_day() {
        let nine = Minutes::hm(9, 0);
        let r = Ring::of(b(Minutes::hm(10, 5), Minutes::ZERO), nine, false);
        assert_eq!(r.percent, 112);
        assert_eq!(r.lap, 1.0);
        assert_eq!(r.overtime, Some(Minutes::hm(1, 5)));
        assert!((r.over_lap - 65.0 / 540.0).abs() < 1e-9);

        let r = Ring::of(b(nine, Minutes::ZERO), nine, false);
        assert_eq!((r.percent, r.overtime, r.over_lap), (100, None, 0.0));
    }

    #[test]
    fn ring_while_still_in_ignores_the_early_exit_charge() {
        // In at 08:00, now 12:00: leaving now would charge E = 4:00 (worked 0:00), but the
        // ring shows the four hours done.
        let r = Ring::of(b(Minutes::ZERO, Minutes::hm(4, 0)), Minutes::hm(9, 0), true);
        assert_eq!(r.credited, Minutes::hm(4, 0));
        assert_eq!(r.percent, 44);
        // Done with a heavy core-hour penalty never goes negative.
        let r = Ring::of(b(Minutes(-30), Minutes::hm(4, 0)), Minutes::hm(9, 0), false);
        assert_eq!(r.credited, Minutes::ZERO);
    }
}
