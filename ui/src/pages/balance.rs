//! The period's balance («تراز») on the calendar: each day over or under its hours (`Bars`, the calendar's
//! third layout), what is left to do in one phrase (`outlook`, under the balance itself, `month::Heading`), and
//! under every layout what the days add up to (`Sums`): a row of small boxes, like Today's week, and the days left
//! out of it. The balance is said once, over the calendar (1405/10/08: "the تراز section repeated third times").
//! There was a screen of its own for them until 1405/10/07 (asked: "remove the تراز page, and show
//! bars as an option in the calendar page").

mod bars;
mod left_out;

use domain::Minutes;
use dto::{DayState, DaySummary, MonthDto};
use leptos::prelude::*;
use text::balance as words;

use crate::app::ctx;
use crate::format::{avg_time, clock, num, span};
use crate::motion::{Count, Swap};

pub use bars::Bars;

/// The hours a full day needs, from the policy.
pub fn required() -> Memo<Minutes> {
    let c = ctx();
    Memo::new(move |before: Option<&Minutes>| match c.status.get() {
        Some(Ok(s)) => s.policy.map_or(Minutes::hm(9, 0), |p| p.required),
        _ => before.copied().unwrap_or(Minutes::hm(9, 0)),
    })
}

/// What is left to do in the period, in one phrase, under the balance (asked 1405/10/08: "just say
/// that, and nothing else").
pub fn outlook(m: &MonthDto, required: Minutes) -> String {
    use words::hero as w;
    if m.range.start > m.today {
        // By the dates, not the days' states: days off ahead are `Off`, not `Future`.
        return words::pill::NOT_STARTED.into();
    }
    if m.range.end < m.today {
        return words::pill::CLOSED_LONG.into();
    }
    match m.catch_up {
        Some(c) if c.reachable => w::to_zero(span(c.per_day)),
        Some(_) => words::pill::UNREACHABLE.into(),
        None if m.days_left == 0 => words::pill::NO_DAYS.into(),
        // Over its hours: the balance has said by how much.
        None if m.totals.balance < Minutes::ZERO => w::days_left(num(m.days_left)),
        None => w::stay(span(required)),
    }
}

/// The average entry or exit over complete days (as the Excel summary takes them), and how many.
fn average(m: &MonthDto, pick: fn(&DaySummary) -> Option<Minutes>) -> (String, usize) {
    let times: Vec<Minutes> = m
        .days
        .iter()
        .filter(|d| matches!(d.state, DayState::Complete { .. }))
        .filter_map(pick)
        .collect();
    (avg_time(&times).map_or("—".to_string(), clock), times.len())
}

/// One figure of the period in its box: its name (and how many days made it), then the figure, which counts to its
/// new value when that changes. Nothing to tell is quiet.
#[component]
fn Sum(
    name: &'static str,
    value: Signal<Minutes>,
    #[prop(optional)] days: Option<Signal<u32>>,
    #[prop(default = "")] tone: &'static str,
    #[prop(optional, into)] title: Signal<&'static str>,
) -> impl IntoView {
    let zero = Memo::new(move |_| value.get() == Minutes::ZERO);
    let label = Signal::derive(move || {
        let days = days.map_or(0, |d| d.get());
        if days == 0 {
            return name.to_string();
        }
        format!("{name} · {}", text::common::duration::days(num(days)))
    });
    view! {
        <div class="fig" class:quiet=move || zero.get() title=title>
            <span class="d"><Swap value=label/></span>
            <span class=format!("w-v {tone}")><Count value=value fmt=span/></span>
        </div>
    }
}

/// What the period's days add up to, under the calendar's days whatever their layout: a box under each of the
/// calendar's seven columns.
#[component]
pub fn Sums(month: Memo<Option<MonthDto>>) -> impl IntoView {
    let c = ctx();
    // «محاسبه و دورکاری» can turn the doubling off: then nothing is charged twice.
    let double = Memo::new(move |_| {
        let policy = c.status.get().and_then(Result::ok).and_then(|s| s.policy);
        !policy.is_some_and(|p| !p.core_double)
    });
    let totals = Memo::new(move |_| month.with(|m| m.as_ref().map(|m| m.totals)));
    let minutes = move |pick: fn(&dto::Totals) -> Minutes| {
        Signal::derive(move || totals.with(|t| t.as_ref().map_or(Minutes::ZERO, pick)))
    };
    let count = move |pick: fn(&dto::Totals) -> u32| {
        Signal::derive(move || totals.with(|t| t.as_ref().map_or(0, pick)))
    };
    let averages = Memo::new(move |_| {
        month.with(|m| {
            m.as_ref()
                .map(|m| (average(m, |d| d.first_in), average(m, |d| d.last_out)))
                .unwrap_or_default()
        })
    });
    let outs = Memo::new(move |_| {
        month.with(|m| {
            m.as_ref()
                .map(|m| left_out::of(&m.days))
                .unwrap_or_default()
        })
    });
    let list = RwSignal::new(false);
    let incomplete = count(|t| t.incomplete_days);
    let core = Signal::derive(move || {
        if double.get() {
            words::tiles::CORE_ON
        } else {
            words::tiles::CORE_OFF
        }
    });
    view! {
        <div class="sums">
            <section>
                <h2 class="cap">{words::summary::TITLE}</h2>
                <div class="grp week figs">
                    <Sum name=text::calendar::legend::DEFICIT value=minutes(|t| t.gross_deficit) tone="bad"
                        days=count(|t| t.deficit_days)/>
                    <Sum name=words::summary::CORE value=minutes(|t| t.core_penalty) tone="bad" title=core/>
                    <Sum name=text::calendar::table::status::OVERTIME value=minutes(|t| t.gross_overtime) tone="good"
                        days=count(|t| t.overtime_days)/>
                    <Sum name=words::summary::LEAVE value=minutes(|t| t.leave_used)
                        title=Signal::stored(words::tiles::LEAVE_LONG)/>
                    <div class="fig" class:quiet=move || incomplete.get() == 0 title=words::tiles::INCOMPLETE_LONG>
                        <span class="d">{words::summary::INCOMPLETE}</span>
                        <span class="w-v"><Swap value=Signal::derive(move || num(incomplete.get()))/></span>
                    </div>
                    <div class="fig" title=move || words::tiles::average_in(num(averages.with(|a| a.0.1)))>
                        <span class="d">{words::summary::AVERAGE_IN}</span>
                        <span class="w-v"><Swap value=Signal::derive(move || averages.with(|a| a.0.0.clone()))/></span>
                    </div>
                    <div class="fig" title=move || words::tiles::average_out(num(averages.with(|a| a.1.1)))>
                        <span class="d">{words::summary::AVERAGE_OUT}</span>
                        <span class="w-v"><Swap value=Signal::derive(move || averages.with(|a| a.1.0.clone()))/></span>
                    </div>
                </div>
            </section>
            <left_out::LeftOut days=outs list=list/>
        </div>
        <Show when=move || list.get()><left_out::List days=outs open=list/></Show>
    }
}
