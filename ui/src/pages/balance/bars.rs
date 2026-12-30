//! Each day's difference from its required hours, from one zero line: ahead goes up, short goes down, and a
//! usual day is a tick on the line. So the days that cost something are what is seen (1405/10/08; a tube of
//! all the day's hours before that, where most of the ink said «a normal day»).

use domain::{JalaliDate, Minutes};
use dto::{DayKind, DayState, DaySummary};
use leptos::prelude::*;
use leptos_router::components::A;
use text::balance as words;

use crate::app::Icon;
use crate::format::{balance, day_month, num, result_text, span, week_col};
use crate::icons;
use crate::pages::calgrid::{attrs, hatch};
use crate::pages::day_href;
use crate::status::{day_reason, figure, whole_day_name};

/// Hours drawn on each side of the line at most: a whole day short would flatten all the others, so a bar past
/// them is cut, and its figure says how far it goes.
const MOST: i32 = 3;

/// What a day is on the line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mark {
    /// Minutes over the required hours, or under them (negative), as the balance counts the day.
    By(i32),
    /// A whole day on leave.
    Leave,
    /// Left out of the balance.
    Out,
    /// Nothing counted of it: on its way, or no figure to give.
    Blank,
    /// Today, still going on: short of nothing yet.
    Now,
    /// Still to come.
    Ahead,
}

fn mark(d: &DaySummary) -> Mark {
    if d.skipped {
        return Mark::Out;
    }
    match d.state {
        DayState::DailyLeave => Mark::Leave,
        DayState::Future => Mark::Ahead,
        DayState::InProgress => Mark::Now,
        // `rules` counts a deficit as positive; here it goes down.
        _ => figure(d.state).map_or(Mark::Blank, |b| Mark::By(-b.result.0)),
    }
}

/// How many hours are drawn over the line and under it. How tall one is, the window decides (`--h`,
/// ui/css/balance.css).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Scale {
    up: i32,
    down: i32,
}

impl Scale {
    fn of(marks: impl Iterator<Item = Mark> + Clone) -> Scale {
        let most = |sign: i32| {
            let far = marks.clone().filter_map(|m| match m {
                Mark::By(n) => Some(n * sign),
                _ => None,
            });
            // Whole hours, and one at least: the line keeps something on both its sides.
            ((far.max().unwrap_or(0).max(0) + 59) / 60).clamp(1, MOST)
        };
        Scale {
            up: most(1),
            down: most(-1),
        }
    }

    /// A bar's length in hours, and whether it is cut.
    fn bar(self, by: i32) -> (f64, bool) {
        let room = 60 * if by > 0 { self.up } else { self.down };
        (f64::from(by.abs().min(room)) / 60.0, by.abs() > room)
    }
}

/// What the pointer over a day says, and its name for a screen reader.
fn tip(d: &DaySummary, now: Option<Minutes>) -> String {
    let day = day_month(d.jalali);
    if d.skipped {
        return words::line::left_out(day);
    }
    match d.state {
        // Late with no leave: its hours, and the whole day in the balance.
        DayState::Complete {
            breakdown,
            counted: Some(c),
        } => words::chart::DayLate {
            date: day,
            worked: span(breakdown.worked),
            result: result_text(breakdown.result),
            counted: result_text(c.result),
        }
        .to_string(),
        DayState::Complete { breakdown, .. } if breakdown.leave > Minutes::ZERO => {
            words::chart::DayLeave {
                date: day,
                worked: span(breakdown.worked),
                result: result_text(breakdown.result),
                leave: span(breakdown.leave),
            }
            .to_string()
        }
        DayState::Complete { breakdown, .. } => {
            format!(
                "{day} · {} · {}",
                span(breakdown.worked),
                result_text(breakdown.result)
            )
        }
        DayState::Incomplete {
            reason,
            counted: Some(c),
        } => words::chart::DayIncomplete {
            date: day,
            reason: day_reason(d, reason),
            counted: result_text(c.result),
        }
        .to_string(),
        DayState::Incomplete { reason, .. } => format!("{day} · {}", day_reason(d, reason)),
        DayState::DailyLeave => words::chart::DayOffLeave {
            date: day,
            leave: whole_day_name(d.leave),
        }
        .to_string(),
        DayState::InProgress => match now {
            Some(n) => format!("{day} · {}", span(n)),
            None => day,
        },
        _ => day,
    }
}

/// A day as it is drawn: all that changing one means drawing it again.
#[derive(Debug, Clone, PartialEq)]
struct Drawn {
    day: DaySummary,
    mark: Mark,
    scale: Scale,
    now: Option<Minutes>,
    /// The first day of a week that isn't the first.
    week: bool,
    /// Its place among them: the bars grow one after another.
    n: usize,
}

/// The period's work days, each with its bar. `now`: today's hours so far.
fn draw(days: &[DaySummary], now: Option<Minutes>) -> (Scale, Vec<Drawn>) {
    let shown: Vec<(&DaySummary, Mark)> = days
        .iter()
        .filter(|d| !matches!(d.state, DayState::Off))
        .map(|d| (d, mark(d)))
        .collect();
    let scale = Scale::of(shown.iter().map(|(_, m)| *m));
    let mut last = None;
    let drawn = shown
        .into_iter()
        .enumerate()
        .map(|(n, (d, mark))| {
            let col = week_col(d.weekday);
            let week = last.is_some_and(|l| col <= l);
            last = Some(col);
            Drawn {
                day: d.clone(),
                mark,
                scale,
                now: now.filter(|_| mark == Mark::Now),
                week,
                n,
            }
        })
        .collect();
    (scale, drawn)
}

/// The day's core hours were missed in part.
fn core_short(d: &DaySummary) -> bool {
    !d.skipped && figure(d.state).is_some_and(|b| b.late + b.early > Minutes::ZERO)
}

/// Part of the day is on leave.
fn hours_off(d: &DaySummary) -> bool {
    !d.skipped && figure(d.state).is_some_and(|b| b.leave > Minutes::ZERO)
}

/// The calendar's days as bars, a period's work days from right to left; pressed, a day opens beside them.
#[component]
pub fn Bars(
    days: Memo<Vec<DaySummary>>,
    /// Today's hours so far, while it isn't over.
    now: Signal<Option<Minutes>>,
    selected: Memo<Option<JalaliDate>>,
) -> impl IntoView {
    let required = super::required();
    let all = Memo::new(move |_| days.with(|d| draw(d, now.get())));
    let scale = Memo::new(move |_| all.with(|a| a.0));
    let any =
        move |keeps: fn(&Drawn) -> bool| Memo::new(move |_| all.with(|a| a.1.iter().any(keeps)));
    // A sign's name, while a day has it.
    let key = move |on: Memo<bool>, sign: fn() -> AnyView, name: &'static str| {
        view! { <Show when=move || on.get()><span>{sign()}{name}</span></Show> }
    };
    // Days to look at, named under the bars. Unapproved days count like approved ones; the
    // incomplete are listed apart.
    fn incomplete(d: &DaySummary) -> bool {
        matches!(d.state, DayState::Incomplete { .. })
    }
    let of = move |keeps: fn(&DaySummary) -> bool| {
        Memo::new(move |_| {
            days.with(|v| {
                v.iter()
                    .filter(|d| !d.skipped && keeps(d))
                    .map(|d| d.jalali)
                    .collect::<Vec<_>>()
            })
        })
    };
    let pending = of(|d| incomplete(d) || d.noted);
    let unapproved = of(|d| d.provisional && !incomplete(d));
    // The hours over the line and under it, and the line itself.
    let grid = move || {
        let s = scale.get();
        (-s.down..=s.up)
            .map(|h| {
                let class = if h == 0 { "zero" } else { "" };
                view! { <i class=class style=format!("--n: {h}")><span class="ltr">{balance(Minutes(-60 * h))}</span></i> }
            })
            .collect_view()
    };
    view! {
        <div class="vt-key">
            <b>{move || words::chart::by(span(required.get()))}</b>
            {key(any(|d| matches!(d.mark, Mark::By(1..))), || view! { <i class="vt-sw up"></i> }.into_any(), text::calendar::table::status::OVERTIME)}
            {key(any(|d| matches!(d.mark, Mark::By(..0))), || view! { <i class="vt-sw down"></i> }.into_any(), text::calendar::legend::DEFICIT)}
            {key(any(|d| core_short(&d.day)), || view! { <i class="vt-core"></i> }.into_any(), words::legend::CORE_DEFICIT)}
            {key(any(|d| d.day.kind == DayKind::Telework), || view! { <Icon d=icons::HOME/> }.into_any(), words::legend::TELEWORK)}
            {key(any(|d| d.mark == Mark::Leave || hours_off(&d.day)), || view! { <Icon d=icons::LEAVE/> }.into_any(), text::calendar::cell::LEAVE)}
            {key(any(|d| hatch(&d.day) == "h-note"), || view! { <i class="sw-day h-note"></i> }.into_any(), text::calendar::legend::NOTED)}
            {key(any(|d| d.mark == Mark::Blank), || view! { <i class="vt-at blank"></i> }.into_any(), text::calendar::cell::INCOMPLETE)}
            {key(any(|d| d.mark == Mark::Out), || view! { <Icon d=icons::OUT_OF_BALANCE/> }.into_any(), words::legend::LEFT_OUT)}
            {key(any(|d| d.mark == Mark::Now), || view! { <i class="vt-at now"></i> }.into_any(), words::legend::TODAY)}
        </div>
        <div class="vts" role="list" aria-label=words::chart::LABEL
            style=move || { let s = scale.get(); format!("--up-h: {}; --down-h: {}", s.up, s.down) }>
            <div class="vt-grid" aria-hidden="true">{grid}</div>
            <For each=move || all.with(|a| a.1.clone())
                key=|d| Key(d.clone()) children=move |d| view! { <Day d=d selected=selected/> }/>
        </div>
        <DaysRow icon=icons::PROB name=words::legend::INCOMPLETE label=words::legend::INCOMPLETE_LONG days=pending/>
        <DaysRow icon=icons::WAIT name=text::requests::timeline::LEGEND_PENDING label=words::legend::PENDING_LONG days=unapproved/>
    }
}

/// A day is another one when anything it shows is.
#[derive(Clone, PartialEq)]
struct Key(Drawn);
impl Eq for Key {}
impl std::hash::Hash for Key {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        self.0.day.date.hash(h);
    }
}

/// A day: its bar, its number, and the signs of what kind of day it is.
#[component]
fn Day(d: Drawn, selected: Memo<Option<JalaliDate>>) -> impl IntoView {
    let Drawn {
        day: d,
        mark,
        scale,
        now,
        week,
        n,
    } = d;
    let j = d.jalali;
    let tip = tip(&d, now);
    let label = tip.clone();
    let hatch = hatch(&d);
    let short = matches!(mark, Mark::By(..0));
    let bar = match mark {
        Mark::By(0) => view! { <i class=format!("vt-at even {hatch}")></i> }.into_any(),
        Mark::By(by) => {
            let (long, cut) = scale.bar(by);
            let side = if by > 0 { "up" } else { "down" };
            let class = format!("vt-b {side} {hatch}{}", if cut { " cut" } else { "" });
            view! {
                <i class=class style=format!("--long: {long:.3}")></i>
                // The figure of what is missing; one over is in the tip, unless its bar doesn't tell.
                {(short || cut).then(|| view! {
                    <span class=format!("vt-w ltr {side}{}", if cut { " cut" } else { "" }) style=format!("--long: {long:.3}")>{balance(Minutes(-by))}</span>
                })}
            }
            .into_any()
        }
        Mark::Blank => view! { <i class=format!("vt-at blank {hatch}")></i> }.into_any(),
        Mark::Now => view! { <i class="vt-at now"></i> }.into_any(),
        Mark::Ahead => view! { <i class="vt-at ahead"></i> }.into_any(),
        Mark::Leave | Mark::Out => ().into_any(),
    };
    let signs = [
        (d.kind == DayKind::Telework, "tele", icons::HOME),
        (mark == Mark::Leave || hours_off(&d), "leave", icons::LEAVE),
        (mark == Mark::Out, "out", icons::OUT_OF_BALANCE),
    ]
    .into_iter()
    .filter(|(on, ..)| *on)
    .map(|(_, class, icon)| view! { <span class=class><Icon d=icon/></span> })
    .collect_view();
    let core = core_short(&d);
    let num_class = match d.is_today {
        true => "n now",
        false if short => "n bad",
        false => "n",
    };
    let class = move || {
        let mut c = String::from("vt-day");
        for (on, name) in [(week, " wk"), (selected.get() == Some(j), " sel")] {
            if on {
                c.push_str(name);
            }
        }
        c
    };
    let a = attrs(&d);
    view! {
        <A href=day_href(j) scroll=false attr:class=class attr:role="listitem" attr:aria-label=label attr:style=format!("--i: {n}")
            attr:aria-current=move || (selected.get() == Some(j)).then_some("true")
            attr:data-day=a.path attr:data-day-label=a.label attr:data-day-work=a.work
            attr:data-day-remote=a.remote attr:data-day-out=a.out>
            <span class="tip">{tip}</span>
            <span class="vt-plot">{bar}</span>
            <span class=num_class>{num(j.day)}</span>
            <span class="vt-signs">{core.then(|| view! { <i class="vt-core"></i> })}{signs}</span>
        </A>
    }
}

/// A row of day links under the bars, behind its symbol; nothing when there are none.
#[component]
fn DaysRow(
    icon: &'static str,
    name: &'static str,
    label: &'static str,
    days: Memo<Vec<JalaliDate>>,
) -> impl IntoView {
    let some = Memo::new(move |_| days.with(|d| !d.is_empty()));
    view! {
        <Show when=move || some.get()>
            <p class="days-row" aria-label=label>
                <span class="dr-name" title=label><Icon d=icon/>{name}</span>
                <For each=move || days.get() key=|d| *d children=|d| view! {
                    <A href=day_href(d) scroll=false attr:class="chip">{day_month(d)}</A>
                }/>
            </p>
        </Show>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::calgrid::tests::{breakdown, day as sample};

    fn day(state: DayState) -> DaySummary {
        sample(11, state)
    }

    fn done(worked: i32, leave: i32, result: i32) -> DaySummary {
        let mut b = breakdown(Minutes(worked), Minutes(result));
        b.leave = Minutes(leave);
        day(DayState::Complete {
            breakdown: b,
            counted: None,
        })
    }

    #[test]
    fn a_bar_is_what_the_balance_counts() {
        assert_eq!(mark(&done(540, 0, 0)), Mark::By(0));
        // Short is positive in `rules`, and goes down here.
        assert_eq!(mark(&done(420, 0, 120)), Mark::By(-120));
        assert_eq!(mark(&done(600, 0, -60)), Mark::By(60));
        // Late without leave: the whole day in the balance, whatever its own hours say.
        let late = day(DayState::Complete {
            breakdown: breakdown(Minutes(500), Minutes(40)),
            counted: Some(breakdown(Minutes::ZERO, Minutes(540))),
        });
        assert_eq!(mark(&late), Mark::By(-540));
    }

    #[test]
    fn days_without_a_figure_have_a_mark_of_their_own() {
        let left_out = DaySummary {
            skipped: true,
            ..done(420, 0, 120)
        };
        assert_eq!(mark(&left_out), Mark::Out);
        let none = day(DayState::Incomplete {
            reason: dto::IncompleteReason::NoPunches,
            counted: None,
        });
        assert_eq!(mark(&none), Mark::Blank);
        assert_eq!(mark(&day(DayState::DailyLeave)), Mark::Leave);
        assert_eq!(mark(&day(DayState::Future)), Mark::Ahead);
        // Today is short of nothing until it is over.
        assert_eq!(mark(&day(DayState::InProgress)), Mark::Now);
    }

    #[test]
    fn a_whole_day_short_is_cut_and_flattens_nothing() {
        let days = [done(540, 0, 20), done(0, 0, 540), done(560, 0, -20)];
        let (scale, drawn) = draw(&days, None);
        assert_eq!((scale.up, scale.down), (1, MOST));
        // A third of an hour takes a third of the hour's room.
        assert_eq!(scale.bar(-20), (20.0 / 60.0, false));
        assert_eq!(scale.bar(-540), (f64::from(MOST), true));
        assert_eq!(drawn.len(), 3);
    }

    #[test]
    fn a_quiet_period_keeps_an_hour_on_both_sides() {
        let (scale, drawn) = draw(&[done(540, 0, 5), day(DayState::Off)], None);
        assert_eq!((scale.up, scale.down, drawn.len()), (1, 1, 1));
    }

    #[test]
    fn only_today_is_drawn_again_as_its_hours_go_by() {
        let today = DaySummary {
            is_today: true,
            ..day(DayState::InProgress)
        };
        let at = |n| draw(&[done(540, 0, 0), today.clone()], Some(Minutes(n))).1;
        let (a, b) = (at(60), at(61));
        assert!(a[0] == b[0] && a[1] != b[1]);
    }
}
