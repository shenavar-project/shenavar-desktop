//! The calendar's grid: a cell per day, Saturday first. The fill says what kind of day it is, the
//! words name what is off, and the hours are always there; a full day at the office has no fill. A
//! mark is only for what a fill can't say: not finished, from the user's own note, left out.
//!
//! The cells stay the same elements through a sync or a switch in the day's panel, so a day that
//! changes shows it changing; only another period builds the grid anew.

use domain::{JalaliDate, Minutes};
use dto::{DayKind, DayState, DaySummary};
use leptos::prelude::*;
use leptos_router::components::A;
use text::calendar as words;

use crate::app::Icon;
use crate::format::{
    WEEK_HEADER, clock, jalali_path, month_name, num, result_text, span, week_col, weekday_name,
};
use crate::icons;
use crate::pages::day_href;
use crate::status::{day_class, day_reason, kind_text, whole_day_name};

/// A line of a cell, under the day's number.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Line {
    /// The hours or the state, larger than what is under it.
    pub big: bool,
    /// The left-out sign before it. Everything else a cell says is in its word and its fill: a dot beside
    /// the word that said the same was one more thing to learn (1405/10/08).
    pub out: bool,
    pub text: String,
    /// How it is said: `""`, `bad`, `now`, or `word` (a kind of day, a little heavier).
    pub tone: &'static str,
}

/// What a day's cell says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Face {
    pub fill: &'static str,
    /// A problem: the number and the hours are heavier.
    pub loud: bool,
    pub lines: Vec<Line>,
}

/// Whether the day waits for the user: its figure stays wrong until they do something (`IssueKind::critical`).
pub fn asks(d: &DaySummary) -> bool {
    !d.skipped && (d.late_absent || d.issues.iter().any(|i| i.critical()))
}

/// The day's fill (`.f-…`, ui/css/calendar.css): the one rule for the grid, the table, the legend and
/// Help. Red wins, then a whole day off, then remote work, then a day nobody works. Red has two levels
/// (1405/10/08): a day that waits for the user, and one that is only short of its hours.
pub fn fill(d: &DaySummary) -> &'static str {
    if d.skipped {
        return "";
    }
    match day_class(d) {
        "deficit" | "core-deficit" if asks(d) => "f-bad",
        "deficit" | "core-deficit" => "f-short",
        "leave" => "f-leave",
        "holiday" | "off" => "f-off",
        _ if d.kind == DayKind::Telework => "f-tele",
        _ => "",
    }
}

/// The hatching over a day's fill (`.h-…`, ui/css/calendar.css; asked 1405/10/07): blue where one of its
/// times is the user's own note, gray where the day is incomplete. A noted day is blue even while
/// incomplete; one on its way isn't incomplete yet, and one left out has neither.
pub fn hatch(d: &DaySummary) -> &'static str {
    match d.state {
        _ if d.skipped => "",
        _ if d.noted => "h-note",
        DayState::Incomplete { .. } if !d.waiting => "h-open",
        _ => "",
    }
}

fn line(big: bool, text: impl Into<String>, tone: &'static str) -> Line {
    Line {
        big,
        out: false,
        text: text.into(),
        tone,
    }
}

/// «۸:۰۵ – ۱۷:۱۰», once the day has both.
fn times(d: &DaySummary) -> Option<String> {
    let (a, b) = d.first_in.zip(d.last_out)?;
    Some(format!("{} – {}", clock(a), clock(b)))
}

/// The one time an unfinished day has: «ورود ۷:۴۰».
fn one_side(d: &DaySummary) -> Option<String> {
    use words::table::column as c;
    match (d.first_in, d.last_out) {
        (Some(a), None) => Some(format!("{} {}", c::ENTRY, clock(a))),
        (None, Some(b)) => Some(format!("{} {}", c::EXIT, clock(b))),
        _ => times(d),
    }
}

pub fn face(d: &DaySummary) -> Face {
    use words::cell as w;
    let mut lines = Vec::new();
    let fill = fill(d);
    if d.skipped {
        lines.push(Line {
            out: true,
            ..line(true, w::OUT, "")
        });
        lines.push(line(false, w::OUT_SUB, ""));
        return Face {
            fill,
            loud: false,
            lines,
        };
    }
    let rejected = d.issues.contains(&dto::IssueKind::RejectedRequest);
    match d.state {
        DayState::Complete { breakdown, counted } => {
            let b = counted.unwrap_or(breakdown);
            let bad = fill == "f-bad";
            let short = bad || fill == "f-short";
            lines.push(line(
                true,
                span(breakdown.worked),
                if bad { "bad" } else { "" },
            ));
            if let Some(t) = times(d) {
                lines.push(line(false, t, ""));
            }
            if short {
                let text = if d.late_absent {
                    w::NEEDS_LEAVE.to_string()
                } else if rejected {
                    w::REJECTED.to_string()
                } else if d.first_in.is_none() && d.last_out.is_none() {
                    w::NO_PUNCHES.to_string()
                } else {
                    result_text(b.result)
                };
                lines.push(line(false, text, if bad { "bad" } else { "short" }));
            }
        }
        DayState::Incomplete { .. } if d.waiting => {
            lines.push(line(true, w::WAITING, "word"));
            lines.push(line(false, w::WAITING_SUB, ""));
        }
        DayState::Incomplete { counted, .. } => {
            lines.push(line(true, w::INCOMPLETE, "word"));
            if let Some(t) = one_side(d) {
                lines.push(line(false, t, ""));
            }
            if let Some(b) = counted.filter(|b| b.result > Minutes::ZERO) {
                lines.push(line(false, result_text(b.result), "bad"));
            }
        }
        DayState::DailyLeave => {
            lines.push(line(true, w::LEAVE, "word"));
            lines.push(line(false, whole_day_name(d.leave), ""));
        }
        DayState::InProgress => {
            lines.push(line(true, w::IN_PROGRESS, "now"));
            if let Some(a) = d.first_in {
                lines.push(line(false, w::since(clock(a)), ""));
            }
        }
        DayState::Off => {
            if let Some(t) = times(d) {
                lines.push(line(false, t, ""));
            }
            if let Some(h) = &d.holiday {
                lines.push(line(false, h.clone(), ""));
            }
        }
        // A remote day ahead: its fill says it, the legend and the cell's name too.
        DayState::Future | DayState::Unknown => {}
    }
    if d.noted {
        lines.push(line(false, w::NOTED, ""));
    } else if rejected && fill != "f-bad" {
        lines.push(line(false, w::REJECTED, "bad"));
    }
    Face {
        fill,
        loud: fill == "f-bad",
        lines,
    }
}

/// The punches without a pair besides the day's first entry and last exit: entries left open
/// after the first (the report of 1405/09/25: an afternoon punch the system recorded as an entry
/// was nowhere on screen) and exits without an entry before the last.
pub fn loose(d: &DaySummary) -> (Vec<Minutes>, Vec<Minutes>) {
    let of = |kind, skip: Option<Minutes>| {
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
pub fn with_loose(at: Option<Minutes>, loose: &[Minutes], entry: bool) -> String {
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

/// The day's entry and exit in words, every loose punch with them: the cell's tooltip.
fn entry_exit(d: &DaySummary) -> Option<String> {
    let expected = matches!(
        d.state,
        DayState::Complete { .. } | DayState::Incomplete { .. } | DayState::InProgress
    );
    if d.first_in.is_none() && d.last_out.is_none() {
        return (expected && !d.waiting).then(|| words::cell::NO_PUNCHES.to_string());
    }
    let still_in = d.is_today && matches!(d.state, DayState::InProgress);
    let (ins, outs) = loose(d);
    let entry = match d.first_in {
        Some(t) => with_loose(Some(t), &ins, true),
        None => words::cell::NO_ENTRY.to_string(),
    };
    let exit = match d.last_out {
        Some(t) => with_loose(Some(t), &outs, false),
        None if still_in => words::exit::NOT_YET.to_string(),
        None => words::cell::NO_EXIT.to_string(),
    };
    Some(
        words::cell::EntryExit {
            entry: &entry,
            exit: &exit,
        }
        .to_string(),
    )
}

/// The kind of day in a word, as the legend has it.
fn kind(d: &DaySummary) -> String {
    use words::{cell, legend, table::status};
    if d.skipped {
        return legend::LEFT_OUT.into();
    }
    match d.state {
        DayState::Complete {
            counted: Some(_), ..
        } => cell::NEEDS_LEAVE.into(),
        DayState::Complete { breakdown, .. } if breakdown.result > Minutes::ZERO => {
            result_text(breakdown.result)
        }
        DayState::Complete { breakdown, .. } if breakdown.result < Minutes::ZERO => {
            result_text(breakdown.result)
        }
        DayState::Complete { .. } if d.kind == DayKind::Telework => legend::TELEWORK.into(),
        DayState::Complete { .. } => legend::COMPLETE.into(),
        DayState::Incomplete { .. } if d.waiting => cell::WAITING.into(),
        DayState::Incomplete { reason, .. } => day_reason(d, reason).into(),
        DayState::DailyLeave => status::leave(whole_day_name(d.leave)),
        DayState::InProgress => cell::IN_PROGRESS.into(),
        DayState::Off => d
            .holiday
            .clone()
            .unwrap_or_else(|| kind_text(d.kind).into()),
        DayState::Future if d.kind == DayKind::Telework => legend::TELEWORK.into(),
        DayState::Future | DayState::Unknown => String::new(),
    }
}

/// What a screen reader says, and the pointer's tooltip: the date, what kind of day, its hours, its
/// times, and that it has a note.
pub fn say(d: &DaySummary) -> String {
    let mut parts = vec![format!(
        "{} {}",
        num(d.jalali.day),
        month_name(d.jalali.month)
    )];
    if d.is_today {
        parts.push(words::nav::TODAY.into());
    }
    parts.push(kind(d));
    if let DayState::Complete { breakdown, .. } = d.state {
        parts.push(span(breakdown.worked));
    }
    parts.extend(entry_exit(d));
    if d.noted {
        parts.push(words::legend::NOTED.into());
    }
    if d.has_note {
        parts.push(words::cell::HAS_NOTE.into());
    }
    parts.retain(|p| !p.is_empty());
    parts.join(text::common::LIST_COMMA)
}

/// What the right-click menu reads from a cell or a row (`ctxmenu`): the day's path and name, and
/// what it can be asked.
#[derive(Clone, PartialEq, Eq)]
pub struct Attrs {
    pub path: String,
    pub label: String,
    pub work: &'static str,
    pub remote: &'static str,
    pub out: &'static str,
}

pub fn attrs(d: &DaySummary) -> Attrs {
    let flag = |on: bool| if on { "1" } else { "0" };
    Attrs {
        path: jalali_path(d.jalali),
        label: format!(
            "{} {} {}",
            weekday_name(d.weekday),
            num(d.jalali.day),
            month_name(d.jalali.month)
        ),
        work: flag(matches!(d.kind, DayKind::Work | DayKind::Telework)),
        remote: flag(d.kind == DayKind::Telework),
        out: flag(d.skipped),
    }
}

/// The grid of `days`, a whole period.
#[component]
pub fn Grid(
    days: Memo<Vec<DaySummary>>,
    selected: Memo<Option<JalaliDate>>,
    /// The period is a Jalali month: its days need no month's name beside them.
    jalali: bool,
) -> impl IntoView {
    let dates: Vec<_> = days.with_untracked(|v| v.iter().map(|d| (d.date, d.jalali)).collect());
    let lead = days.with_untracked(|v| v.first().map_or(0, |d| week_col(d.weekday)));
    let first = dates.first().map(|d| d.0);
    // A whole number of weeks, the days before the first and after the last left empty.
    let slots: Vec<Option<_>> = std::iter::repeat_n(None, lead)
        .chain(dates.iter().copied().map(Some))
        .collect();
    view! {
        <div class="cal-days" aria-hidden="true">
            {WEEK_HEADER.iter().map(|w| view! { <span>{*w}</span> }).collect_view()}
        </div>
        <div class="cal-grid">
            {slots.chunks(7).enumerate().map(|(row, week)| view! {
                <div class="cal-week">
                    {week.iter().enumerate().map(|(col, slot)| match *slot {
                        None => view! { <span></span> }.into_any(),
                        Some((date, j)) => {
                            let named = !jalali && (j.day == 1 || first == Some(date));
                            view! { <Cell date=date j=j days=days selected=selected wave=row * 2 + col named=named/> }
                                .into_any()
                        }
                    }).collect_view()}
                </div>
            }).collect_view()}
        </div>
    }
}

#[component]
fn Cell(
    date: domain::Date,
    j: JalaliDate,
    days: Memo<Vec<DaySummary>>,
    selected: Memo<Option<JalaliDate>>,
    /// Its turn in the wave the cells come in with.
    wave: usize,
    /// With its month's name.
    named: bool,
) -> impl IntoView {
    let day = Memo::new(move |before: Option<&Option<DaySummary>>| {
        days.with(|v| v.iter().find(|d| d.date == date).cloned())
            .or_else(|| before.cloned().flatten())
    });
    let shown = Memo::new(move |_| day.with(|d| d.as_ref().map(face)));
    let class = move || {
        let mut c = String::from("cell");
        shown.with(|f| {
            if let Some(f) = f {
                c.push(' ');
                c.push_str(f.fill);
                if f.loud {
                    c.push_str(" loud");
                }
            }
        });
        day.with(|d| {
            if let Some(d) = d {
                c.push(' ');
                c.push_str(hatch(d));
                if d.is_today {
                    c.push_str(" is-today");
                }
                if d.skipped {
                    c.push_str(" out");
                }
                if matches!(d.state, DayState::Off) {
                    c.push_str(" off");
                }
                if matches!(d.state, DayState::Future) {
                    c.push_str(" future");
                }
            }
        });
        if selected.get() == Some(j) {
            c.push_str(" sel");
        }
        c
    };
    // What changes from here on comes with a move of its own; the grid itself comes at once.
    let live = StoredValue::new(false);
    request_animation_frame(move || {
        live.try_set_value(true);
    });
    let new = move || if live.get_value() { "new" } else { "" };
    let at = Memo::new(move |_| day.with(|d| d.as_ref().map(attrs)));
    let of = move |pick: fn(Attrs) -> String| move || at.get().map(pick);
    let name = move || day.with(|d| d.as_ref().map(say));
    view! {
        <A href=day_href(j) scroll=false attr:class=class attr:aria-label=name attr:title=name
            attr:style=format!("--i: {wave}")
            attr:aria-current=move || (selected.get() == Some(j)).then_some("true")
            attr:data-day=jalali_path(j) attr:data-day-label=of(|a| a.label)
            attr:data-day-work=of(|a| a.work.into()) attr:data-day-remote=of(|a| a.remote.into())
            attr:data-day-out=of(|a| a.out.into())>
            <span class="num">{num(j.day)}</span>
            {named.then(|| view! { <span class="mon">{month_name(j.month)}</span> })}
            <For each=move || shown.with(|f| f.iter().flat_map(|f| f.lines.clone()).enumerate().collect::<Vec<_>>())
                key=|l| l.clone() children=move |(_, l)| view! {
                    <span class=format!("ln {} {} {}", if l.big { "big" } else { "" }, l.tone, new())>{l.out.then(|| view! { <Icon d=icons::OUT_OF_BALANCE/> })}<span class="t">{l.text}</span></span>
                }/>
            <Show when=move || day.with(|d| d.as_ref().is_some_and(|d| d.has_note))>
                <span class=format!("memo {}", new())><Icon d=icons::MEMO/></span>
            </Show>
        </A>
    }
}

/// What the fills and signs of these days are: only the ones that are here, the usual day first.
fn key(days: &[DaySummary]) -> Vec<(&'static str, &'static str)> {
    use words::legend as w;
    let has = |on: fn(&DaySummary) -> bool| days.iter().any(on);
    [
        ("", w::COMPLETE, true),
        ("f-short", w::DEFICIT, has(|d| fill(d) == "f-short")),
        ("f-bad", w::ASKS, has(|d| fill(d) == "f-bad")),
        (
            "h-open",
            words::cell::INCOMPLETE,
            has(|d| hatch(d) == "h-open"),
        ),
        ("f-leave", w::LEAVE, has(|d| fill(d) == "f-leave")),
        ("f-tele", w::TELEWORK, has(|d| fill(d) == "f-tele")),
        ("h-note", w::NOTED, has(|d| hatch(d) == "h-note")),
        ("f-off", w::HOLIDAY, has(|d| fill(d) == "f-off")),
    ]
    .into_iter()
    .filter(|(.., here)| *here)
    .map(|(fill, name, _)| (fill, name))
    .collect()
}

#[component]
pub fn Legend(days: Memo<Vec<DaySummary>>) -> impl IntoView {
    use words::legend as w;
    let fills = Memo::new(move |_| days.with(|v| key(v)));
    let out = Memo::new(move |_| days.with(|v| v.iter().any(|d| d.skipped)));
    let memo = Memo::new(move |_| days.with(|v| v.iter().any(|d| d.has_note)));
    view! {
        <div class="cal-legend" role="list" aria-label=w::LABEL>
            <For each=move || fills.get() key=|k| *k children=move |(fill, name)| view! {
                <span class="lg" role="listitem"><span class=format!("sw-day {fill}") aria-hidden="true"></span>{name}</span>
            }/>
            <Show when=move || out.get()><span class="lg" role="listitem"><Icon d=icons::OUT_OF_BALANCE/>{w::LEFT_OUT}</span></Show>
            <Show when=move || memo.get()><span class="lg" role="listitem"><Icon d=icons::MEMO/>{w::NOTE}</span></Show>
        </div>
    }
}

/// Why the balance isn't final (asked 1405/09/25): the days still on their way, those that aren't
/// complete and count only in part, and those that count whole until a leave is filed.
pub fn unsettled(days: &[DaySummary]) -> Option<String> {
    use words::unsettled as w;
    let of = |keeps: fn(&DaySummary) -> bool| -> Option<String> {
        let found: Vec<JalaliDate> = days
            .iter()
            .filter(|d| !d.skipped && !d.is_today && keeps(d))
            .map(|d| d.jalali)
            .collect();
        (!found.is_empty()).then(|| dates_text(&found))
    };
    let why: Vec<String> = [
        of(|d| d.waiting).map(w::waiting),
        of(|d| !d.waiting && matches!(d.state, DayState::Incomplete { .. })).map(w::incomplete),
        of(|d| d.late_absent).map(w::late),
    ]
    .into_iter()
    .flatten()
    .collect();
    (!why.is_empty()).then(|| w::not_final(why.join(" · ")))
}

/// «۱۸ مهر», «۱۲ و ۱۸ مهر», «۳۰ مهر و ۲ آبان»; past three, the first two and how many more.
fn dates_text(days: &[JalaliDate]) -> String {
    let (shown, more) = if days.len() > 3 {
        (&days[..2], days.len() - 2)
    } else {
        (days, 0)
    };
    // The month once, after the last of its days.
    let mut parts: Vec<String> = Vec::new();
    for (n, d) in shown.iter().enumerate() {
        let last = shown.get(n + 1).is_none_or(|next| next.month != d.month);
        parts.push(if last {
            format!("{} {}", num(d.day), month_name(d.month))
        } else {
            num(d.day)
        });
    }
    let text = match parts.split_last() {
        Some((last, rest)) if !rest.is_empty() && more == 0 => words::unsettled::And {
            first: rest.join(text::common::LIST_COMMA),
            last,
        }
        .to_string(),
        _ => parts.join(text::common::LIST_COMMA),
    };
    if more > 0 {
        words::unsettled::AndMore {
            days: text,
            count: num(more),
        }
        .to_string()
    } else {
        text
    }
}

#[cfg(test)]
pub mod tests {
    use super::*;
    use domain::{Date, Weekday};
    use dto::{Breakdown, IncompleteReason};

    /// A plain office day in Mehr 1405 with nothing in it.
    pub fn day(n: u8, state: DayState) -> DaySummary {
        let date = Date::from_jalali(1405, 7, n).expect("a date");
        DaySummary {
            date,
            jalali: date.jalali(),
            weekday: Weekday::Saturday,
            kind: DayKind::Work,
            state,
            is_today: false,
            provisional: false,
            issues: Vec::new(),
            noted: false,
            first_in: None,
            last_out: None,
            unpaired: Vec::new(),
            holiday: None,
            leave: None,
            late_absent: false,
            skipped: false,
            has_note: false,
            waiting: false,
            running: None,
        }
    }

    pub fn breakdown(worked: Minutes, result: Minutes) -> Breakdown {
        let none = Minutes::ZERO;
        Breakdown {
            presence: worked,
            outside: none,
            bridged: none,
            leave: none,
            late: none,
            early: none,
            worked,
            doubled: none,
            deficit: result.max(none),
            result,
        }
    }

    pub fn complete(worked: Minutes, result: Minutes) -> DayState {
        DayState::Complete {
            breakdown: breakdown(worked, result),
            counted: None,
        }
    }

    fn texts(d: &DaySummary) -> Vec<String> {
        face(d).lines.into_iter().map(|l| l.text).collect()
    }

    #[test]
    fn a_full_day_has_its_hours_and_no_fill() {
        let d = DaySummary {
            first_in: Some(Minutes::hm(8, 3)),
            last_out: Some(Minutes::hm(17, 3)),
            ..day(1, complete(Minutes::hm(9, 0), Minutes::ZERO))
        };
        assert_eq!(face(&d).fill, "");
        assert_eq!(texts(&d), ["۹:۰۰", "۸:۰۳ – ۱۷:۰۳"]);
        let remote = DaySummary {
            kind: DayKind::Telework,
            ..d
        };
        assert_eq!(face(&remote).fill, "f-tele");
    }

    #[test]
    fn a_problem_is_red_and_says_why() {
        let d = DaySummary {
            issues: vec![dto::IssueKind::NoPunches],
            ..day(11, complete(Minutes::ZERO, Minutes::hm(9, 0)))
        };
        let f = face(&d);
        assert_eq!((f.fill, f.loud), ("f-bad", true));
        assert_eq!(texts(&d), ["۰:۰۰", words::cell::NO_PUNCHES]);
        // Left out of the balance, it is neither.
        let out = DaySummary { skipped: true, ..d };
        assert_eq!((face(&out).fill, face(&out).loud), ("", false));
        assert_eq!(texts(&out), [words::cell::OUT, words::cell::OUT_SUB]);
    }

    #[test]
    fn a_day_that_is_only_short_is_a_lighter_red() {
        let short = DaySummary {
            first_in: Some(Minutes::hm(9, 0)),
            last_out: Some(Minutes::hm(17, 0)),
            ..day(5, complete(Minutes::hm(8, 0), Minutes::hm(1, 0)))
        };
        let f = face(&short);
        assert_eq!((f.fill, f.loud), ("f-short", false));
        let tones: Vec<_> = f.lines.iter().map(|l| l.tone).collect();
        assert_eq!(tones, ["", "", "short"], "only what is missing is red");
        // Something to do about it: a leave to file, a request to send again.
        let late = DaySummary {
            late_absent: true,
            ..short.clone()
        };
        assert_eq!(fill(&late), "f-bad");
        let rejected = DaySummary {
            issues: vec![dto::IssueKind::RejectedRequest],
            ..short.clone()
        };
        assert_eq!(fill(&rejected), "f-bad");
        // Told, but nothing to do: a request that waits.
        let waits = DaySummary {
            issues: vec![dto::IssueKind::PendingRequest],
            ..short.clone()
        };
        assert_eq!(fill(&waits), "f-short");
        // The key names what the period has.
        let fills = |v: &[DaySummary]| key(v).into_iter().map(|k| k.0).collect::<Vec<_>>();
        let full = day(1, complete(Minutes::hm(9, 0), Minutes::ZERO));
        assert_eq!(fills(std::slice::from_ref(&full)), [""]);
        assert_eq!(fills(&[full, short, late]), ["", "f-short", "f-bad"]);
    }

    #[test]
    fn a_day_on_its_way_is_not_an_incomplete_one() {
        let state = DayState::Incomplete {
            reason: IncompleteReason::NoPunches,
            counted: None,
        };
        let d = DaySummary {
            waiting: true,
            ..day(18, state)
        };
        assert_eq!(texts(&d), [words::cell::WAITING, words::cell::WAITING_SUB]);
        let half = DaySummary {
            first_in: Some(Minutes::hm(7, 40)),
            ..day(12, state)
        };
        assert_eq!(texts(&half)[0], words::cell::INCOMPLETE);
        assert!(texts(&half)[1].contains("۷:۴۰"));
    }

    #[test]
    fn a_noted_day_is_hatched_blue_and_an_incomplete_one_gray() {
        let state = DayState::Incomplete {
            reason: IncompleteReason::NoPunches,
            counted: None,
        };
        let open = day(12, state);
        assert_eq!(hatch(&open), "h-open");
        let noted = DaySummary {
            noted: true,
            ..open.clone()
        };
        assert_eq!(hatch(&noted), "h-note");
        let done = DaySummary {
            noted: true,
            ..day(5, complete(Minutes::hm(9, 0), Minutes::ZERO))
        };
        assert_eq!(hatch(&done), "h-note");
        let waiting = DaySummary {
            waiting: true,
            ..open
        };
        assert_eq!(hatch(&waiting), "");
        assert_eq!(
            hatch(&DaySummary {
                skipped: true,
                ..noted
            }),
            ""
        );
        assert_eq!(
            hatch(&day(1, complete(Minutes::hm(9, 0), Minutes::ZERO))),
            ""
        );
    }

    #[test]
    fn why_the_balance_is_not_final() {
        let state = DayState::Incomplete {
            reason: IncompleteReason::NoPunches,
            counted: None,
        };
        let full = day(1, complete(Minutes::hm(9, 0), Minutes::ZERO));
        assert_eq!(unsettled(std::slice::from_ref(&full)), None);
        let on_its_way = DaySummary {
            waiting: true,
            ..day(18, state)
        };
        assert_eq!(
            unsettled(&[full, on_its_way.clone()]).unwrap(),
            words::unsettled::not_final(words::unsettled::waiting("۱۸ مهر"))
        );
        let out = DaySummary {
            skipped: true,
            ..on_its_way
        };
        assert_eq!(unsettled(&[out]), None);
    }

    #[test]
    fn dates_share_their_month() {
        let j = |m, d| Date::from_jalali(1405, m, d).unwrap().jalali();
        assert_eq!(dates_text(&[j(7, 18)]), "۱۸ مهر");
        assert_eq!(dates_text(&[j(7, 12), j(7, 18)]), "۱۲ و ۱۸ مهر");
        assert_eq!(dates_text(&[j(7, 30), j(8, 2)]), "۳۰ مهر و ۲ آبان");
        let many = dates_text(&[j(7, 1), j(7, 4), j(7, 5), j(7, 6)]);
        assert!(many.contains("۱، ۴ مهر") && many.contains('۲'), "{many}");
    }
}
