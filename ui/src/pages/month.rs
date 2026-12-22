//! The month calendar: one cell per day in its status color, Saturday first. A day's page
//! (`/day/…`) is the same screen with the day's details beside a compact calendar.
//!
//! The toolbar switches the calendar between that grid and a sheet: the same days one under
//! another, a row each like a spreadsheet (asked 1405/09/16), searched and filtered.

use domain::{Date, JalaliDate, Minutes};
use dto::{DayKind, DayState, MonthDto};
use leptos::prelude::*;
use leptos_router::components::{A, Outlet};
use leptos_router::hooks::use_location;
use text::calendar as words;

use crate::api;
use crate::app::{Icon, Toolbar, ctx, current_period, fetch, show};
use crate::format::{
    Outcome, WEEK_HEADER, balance, clock, is_jalali_month, jalali_path, month_name, num, outcome,
    period_title, range_text, result_text, span, week_col,
};
use crate::pages::leaves::{fold, matches};
use crate::pages::{date_of, day_href};
use crate::quick::QuickButton;
use crate::status::{day_class, day_reason, kind_text};

/// What the path asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shown {
    /// `/month/1405/7`, or `/month` (the current period).
    Month(Option<(i32, u8)>),
    /// `/day/1405/07/19`: its period, with the day beside it.
    Day(JalaliDate),
}

fn shown(path: &str) -> Shown {
    let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
    match parts[..] {
        ["month", y, m] => Shown::Month(y.parse().ok().zip(m.parse().ok())),
        ["day", y, m, d] => {
            let j = y
                .parse()
                .ok()
                .zip(m.parse().ok())
                .zip(d.parse().ok())
                .and_then(|((y, m), d)| Date::from_jalali(y, m, d));
            j.map_or(Shown::Month(None), |d| Shown::Day(d.jalali()))
        }
        _ => Shown::Month(None),
    }
}

/// The period a day is in, given the day periods start on.
fn period_of(j: JalaliDate, start_day: u8) -> Option<(i32, u8)> {
    date_of(j).map(|d| d.period(start_day))
}

/// The umbrella: «درخواست‌ها»'s own mark in the sidebar. Settings → «آزمایشی» puts the requests
/// in the calendar, and its button wears the same mark, not a plain list (asked 1405/09/16).
const ICON_REQUESTS: &str = crate::app::ICON_LEAVE;
/// Three lines: the days one under another.
pub(crate) const ICON_ROWS: &str = "M4 6h16M4 12h16M4 18h16";
/// Four squares: back to the month grid.
const ICON_GRID: &str =
    "M4 4h6.5v6.5H4zM13.5 4H20v6.5h-6.5zM4 13.5h6.5V20H4zM13.5 13.5H20V20h-6.5z";
/// A magnifier and an X: the sheet's search, and clearing it.
const ICON_SEARCH: &str = "M10.5 18a7.5 7.5 0 1 1 0-15 7.5 7.5 0 0 1 0 15zM16 16l5 5";
const ICON_CLEAR: &str = "M7 7l10 10M17 7L7 17";

/// A value in a query string (`?kind=daily&date=…`); empty when it isn't there.
fn query_value(search: &str, key: &str) -> String {
    search
        .trim_start_matches('?')
        .split('&')
        .filter_map(|pair| pair.split_once('='))
        .find(|(k, _)| *k == key)
        .map(|(_, v)| v.to_string())
        .unwrap_or_default()
}

/// What the column beside the calendar shows when no day is open (Settings → «آزمایشی» takes
/// these two off the sidebar and puts them here).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sheet {
    Requests,
    Issues,
}

#[component]
pub fn Month() -> impl IntoView {
    let location = use_location();
    let c = ctx();
    let what = Memo::new(move |_| shown(&location.pathname.get()));
    let selected = Memo::new(move |_| match what.get() {
        Shown::Day(j) => Some(j),
        Shown::Month(_) => None,
    });
    // The period shown, once known (the current one and a day's need the status).
    let ym = Memo::new(move |_| {
        let status = || match c.status.get() {
            Some(Ok(s)) => Some(s),
            _ => None,
        };
        match what.get() {
            Shown::Month(Some(v)) => Some(v),
            Shown::Month(None) => status().map(|s| current_period(&s)),
            Shown::Day(j) => status().and_then(|s| period_of(j, s.period_start_day)),
        }
    });
    let month = LocalResource::new(move || {
        c.epoch.track();
        let ym = ym.get();
        let what = what.get_untracked();
        async move {
            let (y, m) = match ym {
                Some(v) => v,
                None => {
                    let s = api::status().await?;
                    match what {
                        Shown::Day(j) => {
                            period_of(j, s.period_start_day).unwrap_or_else(|| current_period(&s))
                        }
                        _ => current_period(&s),
                    }
                }
            };
            api::month(y, m).await
        }
    });
    let detail = fetch(move || {
        let day = selected.get();
        async move {
            match day {
                Some(j) => api::day(&jalali_path(j)).await.map(Some),
                None => Ok(None),
            }
        }
    });
    let close = move || match ym.get() {
        Some((y, m)) => format!("/month/{y}/{m}"),
        None => "/month".into(),
    };
    // The experimental column (the requests list, or problems), when no day is open. Opening a
    // day takes it back.
    let exp = c.exp;
    let sheet = RwSignal::new(None::<Sheet>);
    // With Problems in the calendar, their count on the button that opens them: red while one
    // leaves a figure wrong, else yellow (asked 1405/09/25). Counted again on each screen change,
    // as the sidebar does, since a request sent from here may have settled one.
    let here = use_location();
    let problems = fetch(move || {
        here.pathname.track();
        api::issues()
    });
    let problems = Signal::derive(move || match problems.get() {
        Some(Ok(i)) => crate::app::open_problems(&i),
        _ => (0, false),
    });
    Effect::new(move |_| {
        if selected.get().is_some() {
            sheet.set(None);
        }
    });
    // The sheet's buttons: links to the calendar itself, so a day's panel makes way for them;
    // the click opens or closes the sheet.
    let month_href = move || {
        ym.get()
            .map_or_else(|| "/month".to_string(), |(y, m)| format!("/month/{y}/{m}"))
    };
    let open = move |which: Sheet| {
        sheet.update(|s| *s = if *s == Some(which) { None } else { Some(which) });
    };
    // The period the calendar last showed (a change of period animates its cells).
    let shown_period = StoredValue::new(None::<(i32, u8)>);
    let quick_period = Signal::derive(move || ym.get());
    // The layout the calendar is drawn in: the month grid, or its days as a sheet. Kept in this
    // browser only, like the skin.
    let rows = RwSignal::new(crate::app::saved_calendar_rows());
    // The sheet's search and filter: kept while the screen is open, so switching layouts and
    // going back to a day don't lose them.
    let query = RwSignal::new(String::new());
    let which = RwSignal::new(Which::All);
    // The panel's width, set with the divider beside it (`split::Splitter`).
    let panel_w = RwSignal::new(crate::split::saved_width());
    // The panel animates when the day changes, not on every render (a sync re-renders it):
    // the day whose details it last showed, and whether it is open with "loading" in it.
    let shown_day = StoredValue::new(None::<JalaliDate>);
    let loading_shown = StoredValue::new(false);
    // The kind the address asks for (`/day/…?kind=daily`: the right-click menu's forms, with
    // Settings → «آزمایشی» on): the panel's own form opens on it.
    let search = location.search;
    let panel = move || {
        let Some(sel) = selected.get() else {
            shown_day.set_value(None);
            loading_shown.set_value(false);
            return None;
        };
        match detail.get() {
            // The day asked for, or (while it loads) the one already shown.
            Some(Ok(Some(d))) if d.day.jalali == sel || shown_day.get_value().is_some() => {
                let fresh = d.day.jalali == sel;
                let asked =
                    crate::pages::leaves::Kind::from_param(&query_value(&search.get(), "kind"));
                let motion = match shown_day.get_value() {
                    _ if !fresh => "",
                    Some(j) if j == sel => "",
                    Some(_) => "switch",
                    None if loading_shown.get_value() => "fade",
                    None => "enter",
                };
                if fresh {
                    shown_day.set_value(Some(sel));
                }
                Some(crate::pages::day::panel(d, close(), motion, asked).into_any())
            }
            Some(Err(e)) => Some(
                view! {
                    <section class="day-panel"><div class="day-body"><div class="banner" role="alert">{api::error_text(&e)}</div></div></section>
                }
                .into_any(),
            ),
            _ => {
                let motion = if loading_shown.get_value() { "" } else { "enter" };
                loading_shown.set_value(true);
                Some(view! { <section class=format!("day-panel {motion}")><div class="day-body"><p class="sub">{words::state::LOADING}</p></div></section> }.into_any())
            }
        }
    };
    // The column: the open day, else the experimental sheet, else nothing.
    let side = move || {
        match sheet.get() {
        Some(Sheet::Requests) => Some(
            view! {
                <crate::pages::leaves::RequestsPanel on_close=Callback::new(move |()| sheet.set(None))/>
            }
            .into_any(),
        ),
        Some(Sheet::Issues) => Some(
            view! {
                <crate::pages::issues::IssuesPanel on_close=Callback::new(move |()| sheet.set(None))/>
            }
            .into_any(),
        ),
        None => panel(),
    }
    };
    view! {
        // Excel and the balance are here, on the calendar only, and both open the period shown.
        <Toolbar title=words::TITLE.into()>
            <crate::pages::PeriodNav ym=ym base="/month"/>
            <span class="tb-div" aria-hidden="true"></span>
            // The two layouts: the month grid, or the days one under another.
            <button class="tbb" type="button"
                attr:aria-label=move || if rows.get() { words::layout::GRID } else { words::layout::TABLE }
                title=move || if rows.get() { words::layout::GRID_TIP } else { words::layout::TABLE_TIP }
                attr:aria-pressed=move || rows.get().to_string()
                on:click=move |_| {
                    let on = !rows.get_untracked();
                    rows.set(on);
                    crate::app::set_calendar_rows(on);
                }>
                {move || if rows.get() {
                    view! { <Icon d=ICON_GRID/> }.into_any()
                } else {
                    view! { <Icon d=ICON_ROWS/> }.into_any()
                }}
            </button>
            // The experimental sheets: the period's requests and problems, here instead of on
            // screens of their own (Settings → «آزمایشی»).
            {move || exp.get().requests_in_calendar.then(|| view! {
                <A href=month_href scroll=false attr:class="tbb" attr:title=words::toolbar::REQUESTS
                    attr:aria-label=words::toolbar::REQUESTS
                    attr:aria-pressed=move || (sheet.get() == Some(Sheet::Requests)).to_string()
                    on:click=move |_| open(Sheet::Requests)>
                    <Icon d=ICON_REQUESTS/>
                </A>
            })}
            {move || exp.get().issues_in_calendar.then(|| view! {
                <A href=month_href scroll=false attr:class="tbb has-count"
                    attr:title=move || match problems.get() {
                        (0, _) => words::toolbar::PROBLEMS.to_string(),
                        (n, crit) => words::toolbar::ProblemsTip {
                            count: num(n),
                            note: if crit { crate::app::PROBLEMS_CRITICAL } else { crate::app::PROBLEMS_WARN },
                        }
                        .to_string(),
                    }
                    attr:aria-label=move || match problems.get().0 {
                        0 => words::toolbar::PROBLEMS.to_string(),
                        n => words::toolbar::problems_label(num(n)),
                    }
                    attr:aria-pressed=move || (sheet.get() == Some(Sheet::Issues)).to_string()
                    on:click=move |_| open(Sheet::Issues)>
                    <Icon d=crate::app::ICON_PROB/>
                    // Drawn again when the count changes, so it pops in again.
                    {move || match problems.get() {
                        (0, _) => None,
                        (n, crit) => Some(view! {
                            <span class=if crit { "tbb-count crit" } else { "tbb-count warn" } aria-hidden="true">{num(n)}</span>
                        }),
                    }}
                </A>
            })}
            <span class="tb-div" aria-hidden="true"></span>
            <A href=move || ym.get().map_or_else(|| "/reports".to_string(), |(y, m)| format!("/reports?y={y}&m={m}"))
                attr:class="tbb" attr:aria-label=words::toolbar::REPORTS_LABEL attr:title=words::toolbar::REPORTS_TIP><Icon d=crate::app::ICON_XLS/></A>
            <span class="tb-div" aria-hidden="true"></span>
            <A href=move || ym.get().map_or_else(|| "/balance".to_string(), |(y, m)| format!("/balance/{y}/{m}"))
                attr:class="tbb" attr:aria-label=words::toolbar::BALANCE_LABEL attr:title=words::toolbar::BALANCE_TIP><Icon d=crate::app::ICON_BAL/></A>
        </Toolbar>
        // Opening a day only narrows the calendar: its rows, cells and header stay as they were.
        <div class="body cal-page" class:split=move || selected.get().is_some() || sheet.get().is_some()
            style=move || format!("--panel-w: {:.0}px", panel_w.get())>
            <div class="cal-main">{show(month, move |m| {
                // Another period than the one shown: its cells come in anew.
                let now = Some((m.month.year, m.month.month));
                let moved = shown_period.get_value().is_some_and(|was| Some(was) != now);
                shown_period.set_value(now);
                view(m, selected, moved, quick_period, rows, query, which)
            })}</div>
            {move || (selected.get().is_some() || sheet.get().is_some()).then(|| view! { <crate::split::Splitter width=panel_w/> })}
            {side}
        </div>
        // The child routes render nothing; this level reads the path itself.
        <Outlet/>
    }
}

/// What a cell writes under its hours.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Note {
    /// A day's result: «۰:۲۴ اضافه‌کار», «۹:۰۰ کسری», «بدون کسری».
    Result(Minutes),
    Text(String),
}

impl Note {
    /// A result's sign, and the words before its figure, the figure, and the words after it
    /// (wherever the catalog's text puts them). None for a plain text, or a day that came out even.
    fn split(&self) -> Option<(&'static str, String, String, String)> {
        let Note::Result(r) = *self else { return None };
        let sign = match outcome(r) {
            Outcome::Overtime => "+",
            Outcome::Deficit => "−",
            Outcome::Even => return None,
        };
        let (text, figure) = (result_text(r), span(r));
        let (before, after) = text.split_once(&figure)?;
        Some((sign, before.to_string(), figure.clone(), after.to_string()))
    }
}

/// A cell's note. A result keeps its word where the cell is wide and gives it up for a sign
/// (+ or −) where it is narrow (the calendar beside a day's panel), so nothing ends in "…"
/// half-way through a word.
fn note_view(note: Note) -> AnyView {
    let word = |w: String| (!w.is_empty()).then(|| view! { <span class="nw">{w}</span> });
    match (note.split(), note) {
        (Some((sign, before, figure, after)), _) => view! {
            <span class="note"><span class="ns">{sign}</span>{word(before)}{figure}{word(after)}</span>
        }
        .into_any(),
        (None, Note::Result(r)) => view! { <span class="note">{result_text(r)}</span> }.into_any(),
        (None, Note::Text(t)) => view! { <span class="note">{t}</span> }.into_any(),
    }
}

fn cell_text(d: &dto::DaySummary) -> (String, Note) {
    use words::cell;
    let text = |t: &str| Note::Text(t.into());
    match d.state {
        // Late with no leave (1405/09/25): counted as absent until one is filed.
        DayState::Complete {
            breakdown: b,
            counted: Some(_),
        } => (span(b.worked), text(cell::NEEDS_LEAVE)),
        DayState::Complete { breakdown: b, .. } => (span(b.worked), Note::Result(b.result)),
        // A past problem day: what the balance counts for it until it is fixed.
        DayState::Incomplete {
            counted: Some(c), ..
        } => (cell::INCOMPLETE.into(), Note::Result(c.result)),
        DayState::Incomplete { reason, .. } => {
            (cell::INCOMPLETE.into(), text(day_reason(d, reason)))
        }
        DayState::DailyLeave => (
            cell::LEAVE.into(),
            text(crate::status::whole_day_name(d.leave)),
        ),
        DayState::InProgress => (cell::IN_PROGRESS.into(), text("")),
        DayState::Off if d.kind == DayKind::Holiday => (
            cell::HOLIDAY.into(),
            text(d.holiday.as_deref().unwrap_or(kind_text(d.kind))),
        ),
        DayState::Off => (String::new(), text(d.holiday.as_deref().unwrap_or(""))),
        DayState::Future if d.kind == DayKind::Telework => {
            (String::new(), text(kind_text(DayKind::Telework)))
        }
        _ => (String::new(), text("")),
    }
}

/// The punches without a pair besides the day's first entry and last exit: entries left open
/// after the first (the report of 1405/09/25: an afternoon punch the system recorded as an entry
/// was nowhere on screen) and exits without an entry before the last.
fn loose(d: &dto::DaySummary) -> (Vec<domain::Minutes>, Vec<domain::Minutes>) {
    let of = |kind, skip: Option<domain::Minutes>| {
        d.unpaired
            .iter()
            .filter(|p| p.kind == kind && Some(p.at) != skip)
            .map(|p| p.at)
            .collect::<Vec<_>>()
    };
    (
        of(dto::PunchKind::In, d.first_in),
        of(dto::PunchKind::Out, d.last_out),
    )
}

/// The first entry with the loose ones after it, or the loose exits before the last:
/// «۷:۴۰ · ۱۶:۵۰».
fn with_loose(at: Option<domain::Minutes>, loose: &[domain::Minutes], entry: bool) -> String {
    let mut all: Vec<String> = loose.iter().map(|&m| clock(m)).collect();
    if let Some(t) = at {
        if entry {
            all.insert(0, clock(t));
        } else {
            all.push(clock(t));
        }
    }
    all.join(" · ")
}

/// The day's entry and exit, or which of them wasn't entered: «۸:۰۵ – ۱۷:۱۰», «۸:۰۵ – خروج ندارد».
/// An entry left without an exit after the first shows beside it: «۷:۴۰ · ۱۶:۵۰ – خروج ندارد».
/// Nothing on days off and days ahead without punches, or on a whole-day leave.
fn entry_exit(d: &dto::DaySummary) -> Option<(impl IntoView + use<>, String)> {
    let expected = matches!(
        d.state,
        DayState::Complete { .. } | DayState::Incomplete { .. } | DayState::InProgress
    );
    if d.first_in.is_none() && d.last_out.is_none() {
        let text = words::cell::NO_PUNCHES;
        return expected.then(|| {
            (
                view! { <span class="io"><span class="miss">{text}</span></span> }.into_any(),
                text.to_string(),
            )
        });
    }
    let still_in = d.is_today && matches!(d.state, DayState::InProgress);
    let (ins, outs) = loose(d);
    let entry = match d.first_in {
        Some(t) => (with_loose(Some(t), &ins, true), ""),
        None => (words::cell::NO_ENTRY.to_string(), "miss"),
    };
    let exit = match d.last_out {
        Some(t) => (with_loose(Some(t), &outs, false), ""),
        None if still_in => (words::exit::NOT_YET.to_string(), "wait"),
        None => (words::cell::NO_EXIT.to_string(), "miss"),
    };
    let label = words::cell::EntryExit {
        entry: &entry.0,
        exit: &exit.0,
    }
    .to_string();
    Some((
        view! {
            <span class="io" title=label.clone()>
                <span class=entry.1>{entry.0}</span><span class="dash">"–"</span><span class=exit.1>{exit.0}</span>
            </span>
        }
        .into_any(),
        label,
    ))
}

/// What the right-click menu reads (`ctxmenu`) from either layout: whether requests can be
/// made for the day, and its name.
fn day_attrs(d: &dto::DaySummary) -> (&'static str, String) {
    let work = if matches!(d.kind, DayKind::Work | DayKind::Telework) {
        "1"
    } else {
        "0"
    };
    let day_label = format!(
        "{} {} {}",
        crate::format::weekday_name(d.weekday),
        num(d.jalali.day),
        month_name(d.jalali.month)
    );
    (work, day_label)
}

fn view(
    m: MonthDto,
    selected: Memo<Option<JalaliDate>>,
    moved: bool,
    quick_period: Signal<Option<(i32, u8)>>,
    rows: RwSignal<bool>,
    query: RwSignal<String>,
    which: RwSignal<Which>,
) -> impl IntoView {
    let problem_days = m
        .days
        .iter()
        .filter(|d| {
            matches!(d.state, DayState::Incomplete { .. })
                || d.issues
                    .iter()
                    .any(|i| *i != dto::IssueKind::PendingRequest)
        })
        .count();
    // Right to left; only the signed balance runs left to right (its minus sign leads).
    let problems = (problem_days != 0).then(|| words::header::problems(num(problem_days)));
    let total = balance(m.totals.balance);
    let jalali = is_jalali_month(m.range);
    let title = period_title(m.month, m.range);
    let sub = words::header::Summary {
        period: if jalali {
            title
        } else {
            words::header::PeriodDates {
                period: title,
                dates: range_text(m.range),
            }
            .to_string()
        },
        counted: num(m.totals.counted_days),
        incomplete: num(m.totals.incomplete_days),
    }
    .to_string();
    // Said under the legend (asked 1405/09/25): an incomplete day isn't fully calculated, and a
    // late day without a leave counts the whole day, so the balance isn't final until they're fixed.
    let incomplete = m.totals.incomplete_days;
    let late_absent = m.days.iter().filter(|d| d.late_absent).count();
    let foot = (incomplete > 0 || late_absent > 0).then(|| {
        let mut parts = Vec::new();
        if incomplete > 0 {
            parts.push(words::unsettled::incomplete(num(incomplete)));
        }
        if late_absent > 0 {
            parts.push(words::unsettled::late(num(late_absent)));
        }
        parts.push(words::unsettled::NOT_FINAL.into());
        parts.join(" ")
    });
    // Unfinished days up to today that a punch settles: «ثبت سریع» has something to propose.
    let fillable = m.days.iter().any(|d| {
        d.date <= m.today
            && d.issues.iter().any(|i| {
                matches!(
                    i,
                    dto::IssueKind::UnpairedPunch
                        | dto::IssueKind::NoPunches
                        | dto::IssueKind::RemoteNotEntered
                )
            })
    });
    let lead = m.days.first().map_or(0, |d| week_col(d.weekday));
    let trail = (7 - (lead + m.days.len()) % 7) % 7;
    // Both layouts draw the same days, and the switch redraws them (so their entrance plays
    // again); the period is kept once and handed over as a copy.
    let days = m.days;
    view! {
        <header class="cal-header">
            <span class="stack" style="gap: 4px; min-width: 0">
                <span class="sub">{sub}</span>
                <h1 class="lt">{problems}{words::header::BALANCE}<span class="ltr">{total}</span></h1>
            </span>
            {fillable.then(|| view! { <QuickButton period=quick_period/> })}
        </header>
        <div class=if moved { "cal moved" } else { "cal" }>
            {move || {
                let days = days.clone();
                if rows.get() {
                    sheet(days, selected, jalali, query, which).into_any()
                } else {
                    grid(days, selected, jalali, lead, trail).into_any()
                }
            }}
        </div>
        // Under the grid, so it wraps without moving the calendar when the panel narrows it.
        <div class="legend cal-legend">
            <span class="st"><span class="dot approved"></span>{words::legend::COMPLETE}</span>
            <span class="st"><span class="dot rejected"></span>{words::legend::REJECTED}</span>
            <span class="st"><span class="dot missing"></span>{words::legend::INCOMPLETE}</span>
            <span class="st"><span class="dot leave"></span>{words::legend::LEAVE}</span>
            <span class="st"><span class="dot holiday"></span>{words::legend::HOLIDAY}</span>
            <span class="st"><span class="dot telework"></span>{words::legend::TELEWORK}</span>
            <span class="st"><span class="dot deficit"></span>{words::legend::DEFICIT}</span>
            <span class="st"><span class="dot core-deficit"></span>{words::legend::CORE_DEFICIT}</span>
            <span class="st"><span class="dot noted-mark"></span>{words::legend::NOTED}</span>
        </div>
        {foot.map(|f| view! { <p class="sub cal-note" role="note">{f}</p> })}
    }
}

/// The month grid: a weekday header, then one cell per day, Saturday first.
fn grid(
    days: Vec<dto::DaySummary>,
    selected: Memo<Option<JalaliDate>>,
    jalali: bool,
    lead: usize,
    trail: usize,
) -> impl IntoView {
    view! {
        <div class="cal-head">{WEEK_HEADER.iter().map(|w| view! { <span>{*w}</span> }).collect_view()}</div>
        <div class="cal-grid">
            {(0..lead).map(|_| view! { <div class="cell empty"></div> }).collect_view()}
            {days.into_iter().enumerate().map(|(n, d)| {
                let cls = day_class(&d);
                let (hrs, note) = cell_text(&d);
                let mut cell_cls = String::from("cell");
                // Every day off is gray, a holiday too (its dot and name say which).
                if matches!(d.state, DayState::Off) { cell_cls.push_str(" off"); }
                if matches!(d.state, DayState::Future) { cell_cls.push_str(" future"); }
                if d.is_today { cell_cls.push_str(" is-today"); }
                let rejected = d.issues.contains(&dto::IssueKind::RejectedRequest);
                let io = entry_exit(&d);
                let mut label = format!("{} {}", num(d.jalali.day), month_name(d.jalali.month));
                if let Some(h) = &d.holiday { label = format!("{label} · {h}"); }
                if let Some((_, io)) = &io { label = format!("{label} · {io}"); }
                let io = io.map(|(v, _)| v);
                // What the right-click menu reads (`ctxmenu`): the day, its name, and whether
                // requests can be made for it.
                let (work, day_label) = day_attrs(&d);
                let j = d.jalali;
                let is_sel = move || selected.get() == Some(j);
                let cell_cls = move || if is_sel() { format!("{cell_cls} sel") } else { cell_cls.clone() };
                view! {
                    <A href=day_href(d.jalali) scroll=false attr:class=cell_cls attr:aria-label=label attr:title=d.holiday.clone()
                        attr:style=format!("--i: {}", n + lead)
                        attr:data-day=crate::format::jalali_path(j) attr:data-day-label=day_label attr:data-day-work=work>
                        <span class="top">
                            <span><span class="num">{num(d.jalali.day)}</span>{(d.jalali.day == 1 && !jalali).then(|| view! { <span class="mon">{month_name(d.jalali.month)}</span> })}</span>
                            <span style="display: flex; gap: 4px">
                                {d.noted.then(|| view! { <span class="dot noted-mark" title=words::cell::NOTED_TIP></span> })}
                                {rejected.then(|| view! { <span class="dot rejected" title=words::cell::REJECTED_TIP></span> })}
                            </span>
                        </span>
                        <span style="display: flex; flex-direction: column; gap: 1px; min-width: 0">
                            <span class="hrs"><span class=format!("dot {cls}")></span><span class="t">{hrs}</span></span>
                            {io}
                            {note_view(note)}
                        </span>
                    </A>
                }
            }).collect_view()}
            {(0..trail).map(|_| view! { <div class="cell empty"></div> }).collect_view()}
        </div>
    }
}

/// Which days the sheet shows: one choice at a time, like a spreadsheet column's autofilter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Which {
    All,
    Work,
    Deficit,
    Incomplete,
    Leave,
    Off,
    Telework,
}

impl Which {
    fn keeps(self, d: &dto::DaySummary) -> bool {
        match self {
            Which::All => true,
            Which::Work => matches!(d.kind, DayKind::Work | DayKind::Telework),
            Which::Deficit => {
                matches!(d.state, DayState::Complete { breakdown: b, counted } if counted.unwrap_or(b).result > domain::Minutes::ZERO)
            }
            Which::Incomplete => matches!(d.state, DayState::Incomplete { .. }),
            Which::Leave => matches!(d.state, DayState::DailyLeave),
            Which::Off => matches!(d.state, DayState::Off),
            Which::Telework => d.kind == DayKind::Telework,
        }
    }
}

/// A finished day's word: the sheet says which side of the target it landed on.
fn result_status(result: domain::Minutes) -> String {
    if result > domain::Minutes::ZERO {
        words::table::status::DEFICIT.into()
    } else if result < domain::Minutes::ZERO {
        words::table::status::OVERTIME.into()
    } else {
        words::table::status::COMPLETE.into()
    }
}

/// One day as the sheet's row: a column per thing, and the text it is found by.
#[derive(Clone)]
struct SheetRow {
    day: dto::DaySummary,
    dot: &'static str,
    status: String,
    entry: String,
    entry_miss: bool,
    exit: String,
    exit_miss: bool,
    worked: String,
    result: String,
    note: String,
    hay: String,
}

fn sheet_row(d: &dto::DaySummary) -> SheetRow {
    use words::table::status;
    let dot = day_class(d);
    // A day that expects punches says which one is missing; a day off or a whole-day leave
    // simply has none to show.
    let expected = matches!(
        d.state,
        DayState::Complete { .. } | DayState::Incomplete { .. } | DayState::InProgress
    );
    let still_in = d.is_today && matches!(d.state, DayState::InProgress);
    let (ins, outs) = loose(d);
    let (entry, entry_miss) = match d.first_in {
        Some(t) => (with_loose(Some(t), &ins, true), false),
        None if !ins.is_empty() => (with_loose(None, &ins, true), false),
        None => ("—".to_string(), expected),
    };
    let (exit, exit_miss) = match d.last_out {
        Some(t) => (with_loose(Some(t), &outs, false), false),
        None if still_in => (words::exit::NOT_YET.to_string(), false),
        None if !outs.is_empty() => (with_loose(None, &outs, false), false),
        None => ("—".to_string(), expected),
    };
    let (state, worked, result, note): (String, String, String, String) = match d.state {
        // Late with no leave (1405/09/25): its hours, and the whole day in the balance.
        DayState::Complete {
            breakdown: b,
            counted: Some(c),
        } => (
            status::NEEDS_LEAVE.into(),
            span(b.worked),
            result_text(c.result),
            words::table::note::NEEDS_LEAVE.into(),
        ),
        DayState::Complete { breakdown: b, .. } => (
            result_status(b.result),
            span(b.worked),
            result_text(b.result),
            d.holiday.clone().unwrap_or_default(),
        ),
        // A past problem day: what the balance counted for it until it is fixed (asked 1405/09/25).
        DayState::Incomplete {
            reason,
            counted: Some(c),
        } => (
            status::INCOMPLETE.into(),
            span(c.worked),
            result_text(c.result),
            if reason == dto::IncompleteReason::InvalidLeave {
                words::table::note::counted_without_leave(day_reason(d, reason))
            } else {
                words::table::note::counted_pairs(day_reason(d, reason))
            },
        ),
        DayState::Incomplete { reason, .. } => (
            status::INCOMPLETE.into(),
            "—".into(),
            "—".into(),
            day_reason(d, reason).into(),
        ),
        DayState::DailyLeave => (
            status::leave(crate::status::whole_day_name(d.leave)),
            "—".into(),
            "—".into(),
            status::leave(crate::status::whole_day_name(d.leave)),
        ),
        DayState::InProgress => (
            status::IN_PROGRESS.into(),
            "—".into(),
            "—".into(),
            String::new(),
        ),
        DayState::Off if d.kind == DayKind::Holiday => (
            status::HOLIDAY.into(),
            "—".into(),
            "—".into(),
            d.holiday
                .clone()
                .unwrap_or_else(|| kind_text(d.kind).into()),
        ),
        DayState::Off => (
            kind_text(d.kind).into(),
            "—".into(),
            "—".into(),
            d.holiday.clone().unwrap_or_default(),
        ),
        DayState::Future if d.kind == DayKind::Telework => (
            status::TELEWORK.into(),
            "—".into(),
            "—".into(),
            String::new(),
        ),
        _ => (status::FUTURE.into(), "—".into(), "—".into(), String::new()),
    };
    let j = d.jalali;
    // Everything the row says, folded so «۱۲», «12» and «۰۸:۳۰» all find it.
    let hay = fold(&format!(
        "{} {} {} {}/{}/{} {}/{} {} {} {} {} {}",
        crate::format::weekday_name(d.weekday),
        j.day,
        month_name(j.month),
        j.year,
        j.month,
        j.day,
        j.month,
        j.day,
        state,
        entry,
        exit,
        worked,
        result,
    )) + &fold(&format!(" {note}"));
    SheetRow {
        day: d.clone(),
        dot,
        status: state,
        entry,
        entry_miss,
        exit,
        exit_miss,
        worked,
        result,
        note,
        hay,
    }
}

/// The other layout, a sheet like a spreadsheet: a header row, then one row per day with its
/// status, entry, exit, hours, result and note — searched as you type and filtered by status or
/// kind, holidays included (asked 1405/09/16).
fn sheet(
    days: Vec<dto::DaySummary>,
    selected: Memo<Option<JalaliDate>>,
    jalali: bool,
    query: RwSignal<String>,
    which: RwSignal<Which>,
) -> impl IntoView {
    use words::table::{column, count, empty, filter};
    let total = days.len();
    let rows = StoredValue::new(days.iter().map(sheet_row).collect::<Vec<_>>());
    // The rows shown, in order, as indices into `rows`.
    let shown = Memo::new(move |_| {
        let q = query.get();
        let w = which.get();
        rows.with_value(|rs| {
            (0..rs.len())
                .filter(|&i| w.keeps(&rs[i].day))
                .filter(|&i| q.trim().is_empty() || matches(&rs[i].hay, &q))
                .collect::<Vec<usize>>()
        })
    });
    // Each row's place among those shown, so the stripes follow the filter.
    let place = Memo::new(move |_| {
        let mut at = vec![None; total];
        for (n, &i) in shown.get().iter().enumerate() {
            at[i] = Some(n);
        }
        at
    });
    let filtered = move || !query.with(|q| q.trim().is_empty()) || which.get() != Which::All;
    let clear = move || {
        query.set(String::new());
        which.set(Which::All);
    };
    let seg = move |label: &'static str, on: Which| {
        view! {
            <button type="button" aria-pressed=move || (which.get() == on).to_string()
                on:click=move |_| which.set(on)>{label}</button>
        }
    };
    view! {
        <section class="calsheet">
            <div class="calsheet-tools">
                <label class="psearch">
                    <svg class="ico" viewBox="0 0 24 24" aria-hidden="true"><path d=ICON_SEARCH></path></svg>
                    <input type="search" class="psearch-in" aria-label=words::table::SEARCH_LABEL
                        placeholder=words::table::SEARCH
                        prop:value=move || query.get()
                        on:input=move |e| query.set(event_target_value(&e))
                        on:keydown=move |e| if e.key() == "Escape" && !query.get_untracked().is_empty() {
                            e.stop_propagation();
                            query.set(String::new());
                        }/>
                    {move || (!query.with(String::is_empty)).then(|| view! {
                        <button type="button" class="psearch-x" aria-label=words::table::CLEAR_SEARCH title=words::table::CLEAR_SEARCH
                            on:click=move |_| query.set(String::new())>
                            <svg class="ico" viewBox="0 0 24 24" aria-hidden="true"><path d=ICON_CLEAR></path></svg>
                        </button>
                    })}
                </label>
                <span class="seg wrap" role="group" aria-label=words::table::filter::LABEL>
                    {seg(filter::ALL, Which::All)}{seg(filter::WORK, Which::Work)}{seg(filter::DEFICIT, Which::Deficit)}
                    {seg(filter::INCOMPLETE, Which::Incomplete)}{seg(filter::LEAVE, Which::Leave)}
                    {seg(filter::OFF, Which::Off)}{seg(filter::TELEWORK, Which::Telework)}
                </span>
                <span class="sub calsheet-count" aria-live="polite">{move || {
                    let n = shown.with(Vec::len);
                    if filtered() { count::Found { shown: num(n as i32), total: num(total as i32) }.to_string() }
                    else { count::all(num(total as i32)) }
                }}</span>
            </div>
            <div class="calsheet-box">
                                    <div class="csrow h" aria-hidden="true">
                    <span class="c-day">{column::DAY}</span>
                    <span class="c-date">{column::DATE}</span>
                    <span class="c-st">{column::STATUS}</span>
                    <span class="c-t">{column::ENTRY}</span>
                    <span class="c-t">{column::EXIT}</span>
                    <span class="c-t c-work">{column::WORKED}</span>
                    <span class="c-res">{column::RESULT}</span>
                    <span class="c-note">{column::NOTE}</span>
                </div>
                <For each=move || shown.get() key=|i| *i let:i>
                    {{
                        let row = rows.with_value(|v| v[i].clone());
                        let j = row.day.jalali;
                        let first = j.day == 1 && !jalali;
                        let (work, day_label) = day_attrs(&row.day);
                        let aria = format!(
                            "{} {} {}",
                            crate::format::weekday_name(row.day.weekday),
                            num(j.day),
                            month_name(j.month)
                        );
                        // One copy per place it is drawn: the row's title, the note's own, and
                        // its text (the macros move what they are given).
                        let note_title = row.note.clone();
                        let note_tip = row.note.clone();
                        let note_text = row.note.clone();
                        let mut base = String::from("csrow");
                        if matches!(row.day.state, DayState::Off) { base.push_str(" off"); }
                        if matches!(row.day.state, DayState::Future) { base.push_str(" future"); }
                        if row.day.is_today { base.push_str(" is-today"); }
                        let cls = move || {
                            let mut s = base.clone();
                            if selected.get() == Some(j) { s.push_str(" sel"); }
                            if place.with(|p| p[i].is_some_and(|n| n % 2 == 1)) { s.push_str(" odd"); }
                            s
                        };
                        view! {
                            <A href=day_href(j) scroll=false attr:class=cls attr:aria-label=aria attr:title=note_title
                                attr:style=format!("--i: {}", place.with_untracked(|p| p[i]).unwrap_or(0).min(16))
                                attr:data-day=crate::format::jalali_path(j) attr:data-day-label=day_label attr:data-day-work=work>
                                <span class="c-day">
                                    <span class="wd">{crate::format::weekday_name(row.day.weekday)}</span>
                                    {first.then(|| view! { <span class="mon">{month_name(j.month)}</span> })}
                                </span>
                                <span class="c-date">{format!("{} {}", num(j.day), month_name(j.month))}</span>
                                <span class="c-st"><span class=format!("dot {}", row.dot)></span>{row.status.clone()}</span>
                                <span class=if row.entry_miss { "c-t miss" } else { "c-t" }>{row.entry.clone()}</span>
                                <span class=if row.exit_miss { "c-t miss" } else { "c-t" }>{row.exit.clone()}</span>
                                <span class="c-t c-work strong">{row.worked.clone()}</span>
                                <span class="c-res">{row.result.clone()}</span>
                                <span class="c-note" title=note_tip>{note_text}</span>
                            </A>
                        }
                    }}
                </For>
                {move || shown.with(Vec::is_empty).then(|| view! {
                    <div class="empty-state calsheet-none">
                        <span>{move || if query.with(|q| q.trim().is_empty()) {
                            empty::FILTERS.to_string()
                        } else {
                            empty::search(query.get().trim())
                        }}</span>
                        <button class="btn sm" type="button" on:click=move |_| clear()>{empty::CLEAR}</button>
                    </div>
                })}
            </div>
        </section>
    }
}

#[cfg(test)]
mod tests {
    use super::{Note, Shown, shown};
    use domain::Minutes;

    #[test]
    fn the_path_says_what_to_show() {
        assert_eq!(shown("/month"), Shown::Month(None));
        assert_eq!(shown("/month/1405/7"), Shown::Month(Some((1405, 7))));
        let j = domain::Date::from_jalali(1405, 7, 19).unwrap().jalali();
        assert_eq!(shown("/day/1405/07/19"), Shown::Day(j));
        assert_eq!(shown("/day/1405/13/40"), Shown::Month(None));
    }

    /// A narrow cell keeps the figure and trades its word for a sign.
    #[test]
    fn a_result_splits_around_its_figure() {
        let part = |n: Note| {
            n.split()
                .map(|(sign, before, figure, after)| (sign, format!("{before}|{figure}|{after}")))
        };
        assert_eq!(
            part(Note::Result(Minutes(24))),
            Some(("−", "|۰:۲۴| کسری".to_string()))
        );
        assert_eq!(
            part(Note::Result(Minutes(-60))),
            Some(("+", "|۱:۰۰| اضافه‌کار".to_string()))
        );
        assert_eq!(part(Note::Result(Minutes::ZERO)), None);
        assert_eq!(part(Note::Text("۲۲ بهمن".into())), None);
    }

    /// The report of 1405/09/25: a day with an entry the system recorded twice (the second really an
    /// exit) showed only the first in the table. Both entries show now, the exit dashed as missing.
    /// The times are made up.
    #[test]
    fn the_table_shows_every_entry_without_an_exit() {
        use super::sheet_row;
        use crate::format::clock;
        use domain::Date;
        use dto::{Approval, PunchDto, PunchKind, PunchSource};
        use dto::{DayKind, DayState};
        let d = Date::from_jalali(1405, 7, 12).unwrap();
        let punch = |at, kind| PunchDto {
            at,
            kind,
            status: Approval::Approved,
            source: PunchSource::Device,
        };
        let (a, b) = (Minutes::hm(7, 40), Minutes::hm(16, 50));
        let day = |unpaired: Vec<PunchDto>| dto::DaySummary {
            date: d,
            jalali: d.jalali(),
            weekday: domain::Weekday::Sunday,
            kind: DayKind::Work,
            state: DayState::Incomplete {
                reason: dto::IncompleteReason::UnpairedPunch,
                counted: None,
            },
            is_today: false,
            provisional: false,
            issues: vec![dto::IssueKind::UnpairedPunch],
            noted: false,
            first_in: Some(a),
            last_out: None,
            unpaired,
            holiday: None,
            leave: None,
            late_absent: false,
        };

        let two = sheet_row(&day(vec![punch(a, PunchKind::In), punch(b, PunchKind::In)]));
        assert_eq!(two.entry, format!("{} · {}", clock(a), clock(b)));
        assert!(!two.entry_miss);
        assert_eq!(two.exit, "—");
        assert!(two.exit_miss, "the missing exit stays marked");
        assert!(two.note.contains("خروج ثبت نشده"), "{}", two.note);

        // A lone entry is listed once, not beside itself.
        let one = sheet_row(&day(vec![punch(a, PunchKind::In)]));
        assert_eq!(one.entry, clock(a));
        assert!(one.exit_miss);
    }
}
