//! The desktop widget: a small always-on-top window (`reminder::toggle_widget`) with today's
//! leave time, the day's progress and the period's balance. It is the app's own page in another
//! window, mounted as this instead of `App` when the window's label is `widget` (`main.rs`), so
//! it reads the same commands and keeps the theme and skin picked in the app.
//!
//! This week shows as seven symbols, Saturday first, no day names (asked 1405/09/22: "maybe
//! should week too, but not with days, just show it with icon").

use domain::{Date, Minutes};
use dto::{ExitState, TodayDto};
use leptos::prelude::*;
use leptos::task::spawn_local;
use text::widget as words;

use crate::{api, format};

#[derive(Clone)]
struct Data {
    today: TodayDto,
    required: Minutes,
    /// Saturday to Friday of this week, as the periods read them (none: not read).
    week: Vec<Option<dto::DaySummary>>,
}

async fn load() -> Result<Data, dto::ErrorDto> {
    let today = api::today().await?;
    let day = api::day(&format::jalali_path(today.jalali)).await?;
    let week = week_of(&today).await;
    Ok(Data {
        today,
        required: day.policy.required,
        week,
    })
}

/// This week's days from today's period, and from the one beside it when the week crosses into it.
async fn week_of(today: &TodayDto) -> Vec<Option<dto::DaySummary>> {
    let Ok(status) = api::status().await else {
        return Vec::new();
    };
    let (y, m) = crate::app::current_period(&status);
    let col = today.weekday as i32;
    let dates: Vec<Date> = (0..7).map(|k| today.date.add_days(k - col)).collect();
    let mut days = api::month(y, m).await.map(|m| m.days).unwrap_or_default();
    if dates.iter().any(|d| !days.iter().any(|x| x.date == *d)) {
        for by in [-1, 1] {
            let (py, pm) = crate::pages::shift_month(y, m, by);
            if let Ok(other) = api::month(py, pm).await {
                days.extend(other.days);
            }
        }
    }
    dates
        .iter()
        .map(|d| days.iter().find(|x| x.date == *d).cloned())
        .collect()
}

const ICON_STAR: &str =
    "M12 4.5l2.3 4.7 5.2.7-3.8 3.6.9 5.1L12 16.2l-4.6 2.4.9-5.1-3.8-3.6 5.2-.7z";
const ICON_HOME: &str = "M4.5 11.5L12 5l7.5 6.5M7 10v9h10v-9";

/// One day of the week: its status as the calendar colors it, a symbol inside, today ringed.
fn week_day(i: usize, d: &Option<dto::DaySummary>) -> impl IntoView + use<> {
    let (cls, icon, title) = match d {
        None => ("none", None, String::new()),
        Some(d) => {
            let cls = crate::status::day_class(d);
            let icon = match cls {
                "approved" => Some(crate::app::ICON_CHECK),
                "deficit" => Some(crate::app::ICON_DOWN),
                "core-deficit" => Some(crate::app::ICON_PROB),
                "leave" => Some(crate::app::ICON_LEAVE),
                "holiday" => Some(ICON_STAR),
                "telework" => Some(ICON_HOME),
                _ => None,
            };
            let what = match cls {
                "approved" => text::balance::legend::COMPLETE,
                "deficit" => text::calendar::legend::DEFICIT,
                "core-deficit" => text::balance::legend::CORE_DEFICIT,
                "leave" => text::calendar::cell::LEAVE,
                "holiday" => text::calendar::cell::HOLIDAY,
                "telework" => text::balance::legend::TELEWORK,
                "missing" => text::calendar::cell::INCOMPLETE,
                "today" => text::calendar::nav::TODAY,
                _ => "",
            };
            let day = format::day_month(d.jalali);
            (
                cls,
                icon,
                if what.is_empty() {
                    day
                } else {
                    format!("{day} · {what}")
                },
            )
        }
    };
    let now = d.as_ref().is_some_and(|d| d.is_today);
    view! {
        <span class=format!("wd {cls}{}", if now { " is-today" } else { "" }) style=format!("--i: {i}") title=title>
            {icon.map(|d| view! { <crate::app::Icon d=d/> })}
        </span>
    }
}

#[component]
pub fn Widget() -> impl IntoView {
    let epoch = RwSignal::new(0u32);
    let data = LocalResource::new(move || {
        epoch.track();
        load()
    });
    // A background sync, the tray noting a time, or the app changing something: follow along.
    spawn_local(api::on_event("synced", move |_| epoch.update(|e| *e += 1)));
    spawn_local(api::on_event("changed", move |_| epoch.update(|e| *e += 1)));
    // Every half minute, so «… مانده» counts down without anything to sync.
    set_interval(
        move || epoch.update(|e| *e += 1),
        std::time::Duration::from_secs(30),
    );
    view! { <div class="wg" dir="rtl">{crate::app::show(data, card)}</div> }
}

/// Today, in one line for the widget: what the day is, and the note under it.
fn headline(t: &TodayDto) -> (String, String, &'static str) {
    match t.exit {
        ExitState::LeaveAt { at, in_minutes } => (
            text::today::headline::leave_at(format::clock(at)),
            if in_minutes > Minutes::ZERO {
                words::headline::left(format::span(in_minutes))
            } else {
                text::today::exits::FROM_NOW.into()
            },
            "today",
        ),
        ExitState::Done { breakdown } => (
            words::headline::DONE.into(),
            format::result_text(breakdown.result),
            if breakdown.result > Minutes::ZERO {
                "deficit"
            } else {
                "approved"
            },
        ),
        ExitState::NoPunchYet => (
            words::headline::NO_ENTRY.into(),
            words::headline::NO_ENTRY_NOTE.into(),
            "missing",
        ),
        ExitState::EveningLeaveBooked => (
            text::today::headline::EVENING_LEAVE.into(),
            words::headline::EVENING_NOTE.into(),
            "today",
        ),
        ExitState::OutOfReach { until, left } => (
            words::headline::OUT_OF_REACH.into(),
            words::headline::OutOfReachNote {
                until: format::clock(until),
                left: format::span(left),
            }
            .to_string(),
            "deficit",
        ),
        ExitState::DayOff => (
            text::today::headline::DAY_OFF.into(),
            String::new(),
            "missing",
        ),
        ExitState::DailyLeave => (
            text::today::headline::DAILY_LEAVE.into(),
            String::new(),
            "approved",
        ),
        ExitState::Incomplete { .. } => (
            text::today::headline::INCOMPLETE.into(),
            words::headline::INCOMPLETE_NOTE.into(),
            "missing",
        ),
        ExitState::Unknown => (words::headline::UNKNOWN.into(), String::new(), "missing"),
    }
}

/// Time credited so far and its share of the required day (`0..=100`).
fn progress(t: &TodayDto, required: Minutes) -> (Minutes, i32) {
    let worked = match t.exit {
        ExitState::Done { breakdown } => breakdown.worked,
        // Still in: an early exit isn't charged yet (`today::Ring`).
        _ => t.if_out_now.map_or(Minutes::ZERO, |b| b.worked + b.early),
    }
    .max(Minutes::ZERO);
    let percent = if required > Minutes::ZERO {
        (worked.0 * 100 / required.0).clamp(0, 100)
    } else {
        0
    };
    (worked, percent)
}

/// What a screen reader says for the week: how many days of each kind.
fn week_label(week: &[Option<dto::DaySummary>]) -> String {
    let kinds = [
        ("approved", text::balance::legend::COMPLETE),
        ("deficit", text::calendar::legend::DEFICIT),
        ("core-deficit", text::balance::legend::CORE_DEFICIT),
        ("leave", text::calendar::cell::LEAVE),
        ("holiday", text::calendar::cell::HOLIDAY),
        ("telework", text::balance::legend::TELEWORK),
        ("missing", text::calendar::cell::INCOMPLETE),
    ];
    let parts: Vec<String> = kinds
        .iter()
        .filter_map(|(cls, name)| {
            let n = week
                .iter()
                .flatten()
                .filter(|d| crate::status::day_class(d) == *cls)
                .count();
            (n > 0).then(|| {
                words::week::Days {
                    n: format::num(n),
                    name,
                }
                .to_string()
            })
        })
        .collect();
    if parts.is_empty() {
        text::today::week::TITLE.into()
    } else {
        words::week::summary(parts.join(text::common::LIST_COMMA))
    }
}

fn card(d: Data) -> impl IntoView {
    let t = d.today;
    let (title, sub, tone) = headline(&t);
    let (worked, percent) = progress(&t, d.required);
    let date = format::long_date(t.jalali, t.weekday);
    let period_balance = format::balance(t.month_balance);
    let required = format::span(d.required);
    let open = move |_| {
        spawn_local(async move {
            let _ = api::open_main().await;
        });
    };
    let hide = move |_| api::hide_window();
    let sync = move |_| {
        spawn_local(async move {
            let _ = api::sync().await;
        });
    };
    view! {
        <div class="wg-bar" data-tauri-drag-region="true">
            <span class="wg-brand" data-tauri-drag-region="true">{text::day::timeline::FLOAT}</span>
            <span class="wg-spacer" data-tauri-drag-region="true"></span>
            <button class="wg-btn" type="button" aria-label=words::bar::OPEN title=words::bar::OPEN on:click=open>
                <svg class="ico" viewBox="0 0 24 24" aria-hidden="true">
                    <path d="M14 4h6v6M20 4l-9 9M9 4H5v15h15v-4"></path>
                </svg>
            </button>
            <button class="wg-btn" type="button" aria-label=words::bar::CLOSE title=words::bar::CLOSE on:click=hide>
                <svg class="ico" viewBox="0 0 24 24" aria-hidden="true">
                    <path d="M6 6l12 12M18 6L6 18"></path>
                </svg>
            </button>
        </div>
        <div class="wg-body">
            <span class="wg-date">{date}</span>
            <h2 class=format!("wg-title {tone}")>{title}</h2>
            {(!sub.is_empty()).then(|| view! { <p class="wg-sub">{sub}</p> })}
            <div class="wg-stats">
                <div class="wg-stat">
                    <span class="cap">{words::figure::WORKED}</span>
                    <span class="wg-v">{format::span(worked)}</span>
                </div>
                <div class="wg-stat">
                    <span class="cap">{text::simulator::period::TITLE}</span>
                    <span class="wg-v ltr">{period_balance}</span>
                </div>
            </div>
            {(d.week.len() == 7).then(|| {
                let label = week_label(&d.week);
                view! {
                    <div class="wg-week" role="img" aria-label=label>
                        {d.week.iter().enumerate().map(|(i, w)| week_day(i, w)).collect_view()}
                    </div>
                }
            })}
            <div class="wg-track">
                <span class="wg-fill" style=format!("width: {percent}%")></span>
            </div>
            <div class="wg-foot">
                <span class="sub">{text::calendar::cell::since(required)}</span>
                <button class="wg-link" type="button" on:click=sync>{text::settings::sync::BUTTON}</button>
            </div>
        </div>
    }
}
