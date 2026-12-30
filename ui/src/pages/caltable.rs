//! The calendar's other layout: its days one under another, the newest on top, a column per thing
//! (asked 1405/09/16). Searched as you type and filtered by status or kind, days off included. The
//! rows wear the grid's fills. As the page scrolls the column names stay, as a strip of glass, and
//! the rows pass under it.

use domain::{Date, JalaliDate, Minutes};
use dto::{DayKind, DayState, DaySummary};
use leptos::prelude::*;
use leptos_router::components::A;
use text::calendar as words;

use crate::app::Icon;
use crate::format::{jalali_path, month_name, num, result_text, span, weekday_name};
use crate::icons;
use crate::pages::calgrid::{attrs, fill, hatch, loose, say, with_loose};
use crate::pages::day_href;
use crate::pages::leaves::{fold, matches};
use crate::status::{day_class, day_reason, kind_text, whole_day_name};

/// Nothing in a column.
const NONE: &str = "–";

/// Which days the table shows: one choice at a time, like a spreadsheet column's autofilter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    All,
    Work,
    Deficit,
    Incomplete,
    Leave,
    Off,
    Telework,
}

impl Which {
    fn keeps(self, d: &DaySummary) -> bool {
        match self {
            Which::All => true,
            Which::Work => matches!(d.kind, DayKind::Work | DayKind::Telework),
            Which::Deficit => {
                matches!(d.state, DayState::Complete { breakdown: b, counted } if counted.unwrap_or(b).result > Minutes::ZERO)
            }
            Which::Incomplete => matches!(d.state, DayState::Incomplete { .. }),
            Which::Leave => matches!(d.state, DayState::DailyLeave),
            Which::Off => matches!(d.state, DayState::Off),
            Which::Telework => d.kind == DayKind::Telework,
        }
    }
}

/// One day as the table's row, and the text it is found by.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Row {
    day: DaySummary,
    /// The status dot; none on a plain day.
    dot: Option<&'static str>,
    status: String,
    entry: String,
    /// The day expected one and has none.
    entry_miss: bool,
    exit: String,
    exit_miss: bool,
    leave: String,
    worked: String,
    result: String,
    /// More about it: the row's tooltip.
    note: String,
    hay: String,
}

/// A finished day's word: which side of the target it landed on.
fn result_status(result: Minutes) -> &'static str {
    use words::table::status;
    if result > Minutes::ZERO {
        status::DEFICIT
    } else if result < Minutes::ZERO {
        status::OVERTIME
    } else {
        status::COMPLETE
    }
}

/// «۹:۰۰ کسری»; a day that came out even is only its zero.
fn figure(result: Minutes) -> String {
    if result == Minutes::ZERO {
        span(result)
    } else {
        result_text(result)
    }
}

fn row(d: &DaySummary) -> Row {
    use words::table::{note, status};
    let expected = !d.waiting
        && matches!(
            d.state,
            DayState::Complete { .. } | DayState::Incomplete { .. } | DayState::InProgress
        );
    let still_in = d.is_today && matches!(d.state, DayState::InProgress);
    let (ins, outs) = loose(d);
    let (entry, entry_miss) = match d.first_in {
        Some(t) => (with_loose(Some(t), &ins, true), false),
        None if !ins.is_empty() => (with_loose(None, &ins, true), false),
        None => (NONE.to_string(), expected),
    };
    let (exit, exit_miss) = match d.last_out {
        Some(t) => (with_loose(Some(t), &outs, false), false),
        None if still_in => (words::exit::NOT_YET.to_string(), false),
        None if !outs.is_empty() => (with_loose(None, &outs, false), false),
        None => (NONE.to_string(), expected),
    };
    let none = || NONE.to_string();
    let with_why = |s: &str, why: &str| status::WithWhy { status: s, why }.to_string();
    let hours = |m: Minutes| if m > Minutes::ZERO { span(m) } else { none() };
    let (state, leave, worked, result, more) = match d.state {
        // Late with no leave (1405/09/25): its hours, and the whole day in the balance.
        DayState::Complete {
            breakdown: b,
            counted: Some(c),
        } => (
            status::NEEDS_LEAVE.to_string(),
            hours(b.leave),
            span(b.worked),
            figure(c.result),
            note::NEEDS_LEAVE.to_string(),
        ),
        DayState::Complete { breakdown: b, .. } => (
            if b.result == Minutes::ZERO && d.kind == DayKind::Telework {
                status::TELEWORK.to_string()
            } else {
                result_status(b.result).to_string()
            },
            hours(b.leave),
            span(b.worked),
            figure(b.result),
            d.holiday.clone().unwrap_or_default(),
        ),
        DayState::Incomplete { .. } if d.waiting => (
            status::WAITING.to_string(),
            none(),
            none(),
            none(),
            String::new(),
        ),
        // A past problem day: what the balance counted for it until it is fixed (asked 1405/09/25).
        DayState::Incomplete { reason, counted } => (
            with_why(status::INCOMPLETE, day_reason(d, reason)),
            counted.map_or_else(none, |c| hours(c.leave)),
            counted.map_or_else(none, |c| span(c.worked)),
            counted.map_or_else(none, |c| figure(c.result)),
            match counted {
                Some(_) if reason == dto::IncompleteReason::InvalidLeave => {
                    note::counted_without_leave(day_reason(d, reason))
                }
                Some(_) => note::counted_pairs(day_reason(d, reason)),
                None => day_reason(d, reason).to_string(),
            },
        ),
        DayState::DailyLeave => (
            words::cell::LEAVE.to_string(),
            whole_day_name(d.leave).to_string(),
            none(),
            span(Minutes::ZERO),
            status::leave(whole_day_name(d.leave)),
        ),
        DayState::InProgress => (
            status::IN_PROGRESS.to_string(),
            none(),
            none(),
            none(),
            String::new(),
        ),
        DayState::Off => (
            match &d.holiday {
                Some(h) => with_why(status::HOLIDAY, h),
                None => kind_text(d.kind).to_string(),
            },
            none(),
            none(),
            none(),
            String::new(),
        ),
        DayState::Future if d.kind == DayKind::Telework => (
            status::TELEWORK.to_string(),
            none(),
            none(),
            none(),
            String::new(),
        ),
        _ => (
            status::FUTURE.to_string(),
            none(),
            none(),
            none(),
            String::new(),
        ),
    };
    let state = if d.skipped {
        with_why(status::LEFT_OUT, &state)
    } else {
        state
    };
    let dot = match day_class(d) {
        _ if d.skipped => Some("out"),
        "approved" | "off" | "holiday" | "none" => None,
        c => Some(c),
    };
    let j = d.jalali;
    // Everything the row says, folded so «۱۲», «12» and «۰۸:۳۰» all find it.
    let hay = fold(&format!(
        "{} {} {} {}/{}/{} {}/{} {state} {entry} {exit} {leave} {worked} {result} {more}",
        weekday_name(d.weekday),
        j.day,
        month_name(j.month),
        j.year,
        j.month,
        j.day,
        j.month,
        j.day,
    ));
    Row {
        day: d.clone(),
        dot,
        status: state,
        entry,
        entry_miss,
        exit,
        exit_miss,
        leave,
        worked,
        result,
        note: more,
        hay,
    }
}

/// The table of `days`, with its search and filters. `query` and `which` are the screen's, so going
/// to a day and back keeps them.
#[component]
pub fn Table(
    days: Memo<Vec<DaySummary>>,
    today: Memo<Date>,
    /// What today has counted so far.
    now: Signal<Option<Minutes>>,
    selected: Memo<Option<JalaliDate>>,
    jalali: bool,
    query: RwSignal<String>,
    which: RwSignal<Which>,
) -> impl IntoView {
    use words::table::{column, count, empty, filter};
    let rows = Memo::new(move |_| days.with(|v| v.iter().map(row).collect::<Vec<_>>()));
    let shown = Memo::new(move |_| {
        let (q, w) = (query.get(), which.get());
        rows.with(|v| {
            v.iter()
                .filter(|r| w.keeps(&r.day))
                .filter(|r| q.trim().is_empty() || matches(&r.hay, &q))
                .cloned()
                .collect::<Vec<_>>()
        })
    });
    // The newest first, from today back; the days ahead after them, the nearest first (start to end was tried
    // 1405/10/08 and taken back the same day: "the previous one was better").
    let past = Memo::new(move |_| {
        let t = today.get();
        shown.with(|v| {
            v.iter()
                .rev()
                .filter(|r| r.day.date <= t)
                .cloned()
                .collect::<Vec<_>>()
        })
    });
    let ahead = Memo::new(move |_| {
        let t = today.get();
        shown.with(|v| {
            v.iter()
                .filter(|r| r.day.date > t)
                .cloned()
                .collect::<Vec<_>>()
        })
    });
    let filtered =
        Memo::new(move |_| !query.with(|q| q.trim().is_empty()) || which.get() != Which::All);
    // The rows that stay go to their new places, and the others fade (`glide::list`).
    let change = move |to: Box<dyn FnOnce()>| {
        let rows = crate::glide::list(
            ".cal-main .ct-row:not(.cal-leaf *)",
            ".cal-main .ct-ahead:not(.cal-leaf *), .cal-main > .sums",
            Some(".cal-main .ct-rows:not(.cal-leaf *)"),
        );
        to();
        rows.settle();
    };
    let clear = move |_| {
        change(Box::new(move || {
            query.set(String::new());
            which.set(Which::All);
        }));
    };
    let chip = move |label: &'static str, on: Which| {
        view! {
            <button type="button" class="chipb" aria-pressed=move || (which.get() == on).to_string()
                on:click=move |_| change(Box::new(move || which.set(on)))>{label}</button>
        }
    };
    let body = NodeRef::<leptos::html::Div>::new();
    let pinned = pin(body);
    // A row stays through a search or a sync that leaves it as it was; the others come and go.
    let list = move |v: Memo<Vec<Row>>| {
        let each = move || v.get().into_iter().enumerate().collect::<Vec<_>>();
        let key = |(_, r): &(usize, Row)| (r.day.date, r.hay.clone(), r.day.has_note);
        let children = move |(n, r): (usize, Row)| {
            view! { <TableRow r=r n=n now=now selected=selected jalali=jalali/> }
        };
        view! { <div class="ct-in"><For each=each key=key children=children/></div> }
    };
    view! {
        <div class="ct-tools">
            <label class="ct-search glass pane-36">
                <Icon d=icons::SEARCH/>
                <input type="search" aria-label=words::table::SEARCH_LABEL placeholder=words::table::SEARCH
                    prop:value=move || query.get()
                    on:input=move |e| { let v = event_target_value(&e); change(Box::new(move || query.set(v))) }
                    on:keydown=move |e| if e.key() == "Escape" && !query.get_untracked().is_empty() {
                        e.prevent_default();
                        e.stop_propagation();
                        change(Box::new(move || query.set(String::new())));
                    }/>
                <Show when=move || !query.with(String::is_empty)>
                    <button type="button" class="ibtn" aria-label=words::table::CLEAR_SEARCH title=words::table::CLEAR_SEARCH
                        on:click=move |_| change(Box::new(move || query.set(String::new())))><Icon d=icons::X/></button>
                </Show>
            </label>
            <span class="sub ct-count" aria-live="polite">{move || filtered.get().then(|| view! {
                <span class="swap">{count::Found { shown: num(shown.with(Vec::len)), total: num(rows.with(Vec::len)) }.to_string()}</span>
            })}</span>
            <span class="chips" role="group" aria-label=filter::LABEL>
                {chip(filter::ALL, Which::All)}{chip(filter::WORK, Which::Work)}{chip(filter::DEFICIT, Which::Deficit)}
                {chip(filter::INCOMPLETE, Which::Incomplete)}{chip(filter::LEAVE, Which::Leave)}
                {chip(filter::OFF, Which::Off)}{chip(filter::TELEWORK, Which::Telework)}
            </span>
        </div>
        <Show when=move || !shown.with(Vec::is_empty) fallback=move || view! {
            <div class="nothing" role="status">
                <Icon d=icons::SEARCH/>
                <b>{move || if query.with(|q| q.trim().is_empty()) {
                    empty::FILTER_TITLE.to_string()
                } else {
                    empty::search_title(query.get().trim())
                }}</b>
                <span class="sub">{move || empty::scope(num(rows.with(Vec::len)))}</span>
                <button class="btn" type="button" on:click=clear>{move || if which.get() == Which::All {
                    empty::CLEAR_SEARCH
                } else {
                    empty::CLEAR
                }}</button>
            </div>
        }>
            <div class="ct" node_ref=body>
                <div class="ct-edge" aria-hidden="true"></div>
                <div class="ct-head" class:glass=move || pinned.get() class:pane-36=move || pinned.get() aria-hidden="true">
                    <span>{column::DAY}</span><span>{column::STATUS}</span><span>{column::ENTRY}</span><span>{column::EXIT}</span>
                    <span class="c-leave">{column::LEAVE}</span><span>{column::WORKED}</span><span>{column::RESULT}</span>
                </div>
                <div class="ct-rows">
                    <Show when=move || !past.with(Vec::is_empty)><div class="ct-card">{list(past)}</div></Show>
                    <Show when=move || !ahead.with(Vec::is_empty)>
                        <Show when=move || !past.with(Vec::is_empty)><h2 class="cap ct-ahead">{words::table::status::FUTURE}</h2></Show>
                        <div class="ct-card">{list(ahead)}</div>
                    </Show>
                </div>
            </div>
        </Show>
    }
}

#[component]
fn TableRow(
    r: Row,
    n: usize,
    now: Signal<Option<Minutes>>,
    selected: Memo<Option<JalaliDate>>,
    jalali: bool,
) -> impl IntoView {
    let day = r.day.clone();
    let d = &day;
    let j = d.jalali;
    let bad = fill(d) == "f-bad";
    let base = format!(
        "ct-row {} {}{}{}{}{}",
        fill(d),
        hatch(d),
        if bad { " loud" } else { "" },
        if d.is_today { " is-today" } else { "" },
        if matches!(d.state, DayState::Off) {
            " off"
        } else {
            ""
        },
        if matches!(d.state, DayState::Future) {
            " future"
        } else {
            ""
        },
    );
    let class = move || {
        if selected.get() == Some(j) {
            format!("{base} sel")
        } else {
            base.clone()
        }
    };
    let mut name = format!("{} {}", weekday_name(d.weekday), num(j.day));
    // A pay period spans two months, so its days say which.
    if !jalali {
        name = format!("{name} {}", month_name(j.month));
    }
    if d.is_today {
        name = words::table::status::today(name);
    }
    let a = attrs(d);
    let dot = r.dot.map(|c| {
        if c == "out" {
            view! { <Icon d=icons::OUT_OF_BALANCE/> }.into_any()
        } else {
            view! { <span class=format!("dot {c}")></span> }.into_any()
        }
    });
    let label = say(d);
    let tip = if r.note.is_empty() {
        label.clone()
    } else {
        r.note.clone()
    };
    let has_note = d.has_note;
    // Today counts as it goes.
    let running = matches!(d.state, DayState::InProgress);
    let worked = Signal::derive(move || {
        now.get()
            .filter(|_| running)
            .map_or_else(|| r.worked.clone(), span)
    });
    view! {
        <A href=day_href(j) scroll=false attr:class=class attr:aria-label=label attr:title=tip
            attr:style=format!("--i: {}", n.min(18))
            attr:data-day=jalali_path(j) attr:data-day-label=a.label attr:data-day-work=a.work
            attr:data-day-remote=a.remote attr:data-day-out=a.out>
            <span class="c-day">{name}{has_note.then(|| view! { <Icon d=icons::MEMO/> })}</span>
            <span class="c-st">{dot}<span class="t">{r.status}</span></span>
            <span class:miss=r.entry_miss>{r.entry}</span>
            <span class:miss=r.exit_miss>{r.exit}</span>
            <span class="c-leave quiet">{r.leave}</span>
            <span class="c-work">{worked}</span>
            <span class="c-res">{r.result}</span>
        </A>
    }
}

/// Follows the page's scroll while the table shows: whether its column names are pinned under the
/// toolbar. The rows go on under the strip and the toolbar, as the grid's do: cutting them off above it
/// painted every row again on each step of the scroll.
fn pin(body: NodeRef<leptos::html::Div>) -> RwSignal<bool> {
    let pinned = RwSignal::new(false);
    // The toolbar's soft edge reaches down to it then (`.edge`, ui/css/shell.css).
    let say = |on: bool| {
        if let Some(root) = document().document_element() {
            let _ = root.toggle_attribute_with_force("data-pinned", on);
        }
    };
    let measure = move || {
        let Some(el) = body.get_untracked() else {
            return;
        };
        let Ok(Some(head)) = el.query_selector(".ct-head") else {
            return;
        };
        let (top, at) = (
            el.get_bounding_client_rect().top(),
            head.get_bounding_client_rect().top(),
        );
        // It is pinned once the table has gone further up than it.
        let on = at - top > 0.5;
        if pinned.get_untracked() != on {
            pinned.set(on);
            say(on);
        }
    };
    let scroll = window_event_listener(leptos::ev::scroll, move |_| measure());
    let resize = window_event_listener(leptos::ev::resize, move |_| measure());
    on_cleanup(move || {
        scroll.remove();
        resize.remove();
        say(false);
    });
    pinned
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::format::clock;
    use crate::pages::calgrid::tests::{breakdown, complete, day};
    use dto::{Approval, PunchDto, PunchKind, PunchSource};

    /// The report of 1405/09/25: a day with an entry the system recorded twice (the second really an
    /// exit) showed only the first in the table. Both entries show now, the exit marked as missing.
    /// The times are made up.
    #[test]
    fn every_entry_without_an_exit_shows() {
        let punch = |at, kind| PunchDto {
            at,
            kind,
            status: Approval::Approved,
            source: PunchSource::Device,
        };
        let (a, b) = (Minutes::hm(7, 40), Minutes::hm(16, 50));
        let half = |unpaired: Vec<PunchDto>| DaySummary {
            issues: vec![dto::IssueKind::UnpairedPunch],
            first_in: Some(a),
            unpaired,
            ..day(
                12,
                DayState::Incomplete {
                    reason: dto::IncompleteReason::UnpairedPunch,
                    counted: None,
                },
            )
        };
        let two = row(&half(vec![
            punch(a, PunchKind::In),
            punch(b, PunchKind::In),
        ]));
        assert_eq!(two.entry, format!("{} · {}", clock(a), clock(b)));
        assert!(!two.entry_miss);
        assert!(two.exit_miss, "the missing exit stays marked");
        assert!(two.status.contains("خروج ثبت نشده"), "{}", two.status);
        // A lone entry is listed once, not beside itself.
        let one = row(&half(vec![punch(a, PunchKind::In)]));
        assert_eq!(one.entry, clock(a));
        assert!(one.exit_miss);
    }

    #[test]
    fn a_day_reads_as_the_boards_have_it() {
        let full = row(&day(18, complete(Minutes::hm(9, 0), Minutes::ZERO)));
        assert_eq!(full.dot, None);
        assert_eq!(full.result, "۰:۰۰");
        let mut b = breakdown(Minutes::hm(9, 0), Minutes::ZERO);
        b.leave = Minutes(90);
        let with_leave = DayState::Complete {
            breakdown: b,
            counted: None,
        };
        assert_eq!(row(&day(18, with_leave)).leave, "۱:۳۰");
        let short = row(&day(11, complete(Minutes::ZERO, Minutes::hm(9, 0))));
        assert_eq!(short.dot, Some("deficit"));
        assert_eq!(short.result, result_text(Minutes::hm(9, 0)));
        let now = DaySummary {
            is_today: true,
            first_in: Some(Minutes::hm(8, 7)),
            ..day(19, DayState::InProgress)
        };
        let now = row(&now);
        assert_eq!(
            (now.worked.as_str(), now.exit.as_str()),
            (NONE, words::exit::NOT_YET)
        );
    }

    #[test]
    fn a_filter_keeps_its_days() {
        let short = day(11, complete(Minutes::ZERO, Minutes::hm(9, 0)));
        let full = day(12, complete(Minutes::hm(9, 0), Minutes::ZERO));
        assert!(Which::Deficit.keeps(&short) && !Which::Deficit.keeps(&full));
        assert!(Which::Work.keeps(&short) && !Which::Off.keeps(&short));
        assert!(Which::All.keeps(&full));
    }
}
