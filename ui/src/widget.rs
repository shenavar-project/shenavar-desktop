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

use crate::app::Icon;
use crate::{api, format, icons};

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

/// One day of the week: its status as the calendar colors it, a symbol inside, today ringed.
fn week_day(i: usize, d: &Option<dto::DaySummary>) -> impl IntoView + use<> {
    let (cls, icon, title) = match d {
        None => ("none", None, String::new()),
        Some(d) => {
            let cls = crate::status::day_class(d);
            let icon = match cls {
                "approved" => Some(icons::CHECK),
                "deficit" => Some(icons::DOWN),
                "core-deficit" => Some(icons::PROB),
                "leave" => Some(icons::LEAVE),
                "holiday" => None,
                "telework" => Some(icons::HOME),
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
    // Red in full only for a day that waits for the user, as in the calendar.
    let asks = d.as_ref().is_some_and(crate::pages::asks);
    view! {
        <span class=format!("wd {cls}{}{}", if now { " is-today" } else { "" }, if asks { " asks" } else { "" }) style=format!("--i: {i}") title=title>
            {icon.map(|d| view! { <Icon d=d/> })}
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
    // Its parts come in once, as the window opens, not with every reading.
    let fresh = RwSignal::new(true);
    set_timeout(
        move || fresh.set(false),
        std::time::Duration::from_millis(1600),
    );
    view! { <div class="wg" class:fresh=move || fresh.get() dir="rtl">{crate::app::show(data, card)}</div> }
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
    let left = match t.exit {
        ExitState::LeaveAt { in_minutes, .. } if in_minutes > Minutes::ZERO => {
            words::headline::left(format::span(in_minutes))
        }
        _ => sub.clone(),
    };
    // The headline has the hour; the note goes under it only when it says something else.
    let note = (left != sub && !sub.is_empty()).then_some(sub);
    view! {
        <div class="wg-bar" data-tauri-drag-region="true">
            <span class="wg-date" data-tauri-drag-region="true">{date}</span>
            <button class="wg-btn" type="button" aria-label=text::settings::sync::BUTTON title=text::settings::sync::BUTTON on:click=sync>
                <Icon d=icons::SYNC/>
            </button>
            <button class="wg-btn" type="button" aria-label=words::bar::OPEN title=words::bar::OPEN on:click=open>
                <Icon d=icons::WIDGET/>
            </button>
            <button class="wg-btn" type="button" aria-label=words::bar::CLOSE title=words::bar::CLOSE on:click=hide>
                <Icon d=icons::X/>
            </button>
        </div>
        <div class="wg-body">
            <h2 class=format!("wg-title {tone}")>{title}</h2>
            {note.map(|n| view! { <p class="wg-sub">{n}</p> })}
            <div class="wg-line">
                <span>{words::figure::WorkedOf { worked: format::span(worked), required }.to_string()}</span>
                <b>{left}</b>
            </div>
            <div class="tube wg-tube"><span style=format!("width: {percent}%")></span></div>
            <div class="wg-line wg-foot">
                <span class="sub">{text::simulator::period::TITLE}</span>
                <b class="ltr">{period_balance}</b>
            </div>
            {(d.week.len() == 7).then(|| {
                let label = week_label(&d.week);
                view! {
                    <div class="wg-week" role="img" aria-label=label>
                        {d.week.iter().enumerate().map(|(i, w)| week_day(i, w)).collect_view()}
                    </div>
                }
            })}
        </div>
    }
}
