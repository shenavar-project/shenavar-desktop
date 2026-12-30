pub mod about;
pub mod balance;
mod calgrid;
pub mod calset;
mod caltable;
pub mod changes;
pub mod day;
pub mod help;
pub mod issues;
pub mod leaves;
pub mod month;
pub mod reports;
pub mod requests;
pub mod rules;
pub mod settings;
pub mod setup;
pub mod simulator;
pub mod today;

pub use calgrid::asks;

use domain::{Date, JalaliDate};
use leptos::prelude::*;
use leptos_router::components::A;
use text::calendar::nav;

use crate::app::{Icon, ctx, current_period};
use crate::format::month_name;

/// Chevrons as drawn, not as text: `‹` and `›` are mirrored in right-to-left text, so they
/// point the other way there. "Before" points right (the side the calendar starts on).
const ICON_PREV: &str = "M9 6l6 6-6 6";
const ICON_NEXT: &str = "M15 6l-6 6 6 6";

/// The period a screen shows, between the ones before and after it: each links to
/// `{base}/{year}/{month}`, so the calendar (`/month`) and Reports (`/reports`) change period the same way. On another period than the current one, «امروز» comes in beside them.
#[component]
pub fn PeriodNav(ym: Memo<Option<(i32, u8)>>, base: &'static str) -> impl IntoView {
    let c = ctx();
    let current = Memo::new(move |_| {
        c.status
            .get()
            .and_then(Result::ok)
            .map(|s| current_period(&s))
    });
    let to = move |by: i32| {
        move || {
            ym.get().map_or_else(
                || base.to_string(),
                |(y, m)| {
                    let (y, m) = shift_month(y, m, by);
                    format!("{base}/{y}/{m}")
                },
            )
        }
    };
    let name = move |by: i32, label: fn(&'static str) -> String| {
        move || {
            ym.get()
                .map(|(y, m)| label(month_name(shift_month(y, m, by).1)))
        }
    };
    let title = Signal::derive(move || {
        ym.get()
            .map(|(y, m)| format!("{} {}", month_name(m), crate::format::num(y)))
            .unwrap_or_default()
    });
    let away = Memo::new(move |_| ym.get().zip(current.get()).is_some_and(|(a, b)| a != b));
    view! {
        <Show when=move || away.get()>
            <A href=move || current.get().map_or_else(|| base.to_string(), |(y, m)| format!("{base}/{y}/{m}"))
                attr:class="tbb now">{nav::TODAY}</A>
            <span class="tb-div" aria-hidden="true"></span>
        </Show>
        <A href=to(-1) attr:class="tbb icon" attr:aria-label=name(-1, nav::previous_label) attr:title=nav::PREVIOUS><Icon d=ICON_PREV/></A>
        <span class="period" aria-live="polite"><crate::motion::Swap value=title/></span>
        <A href=to(1) attr:class="tbb icon" attr:aria-label=name(1, nav::next_label) attr:title=nav::NEXT><Icon d=ICON_NEXT/></A>
    }
}

/// `/day/1405/07/19`
pub fn day_href(j: JalaliDate) -> String {
    format!("/day/{}", crate::format::jalali_path(j))
}

/// The Jalali month before / after.
pub fn shift_month(year: i32, month: u8, by: i32) -> (i32, u8) {
    let i = year * 12 + i32::from(month) - 1 + by;
    (i.div_euclid(12), (i.rem_euclid(12) + 1) as u8)
}

pub fn date_of(j: JalaliDate) -> Option<Date> {
    Date::from_jalali(j.year, j.month, j.day)
}

#[cfg(test)]
mod tests {
    #[test]
    fn shifting_months_crosses_years() {
        assert_eq!(super::shift_month(1405, 1, -1), (1404, 12));
        assert_eq!(super::shift_month(1405, 12, 1), (1406, 1));
        assert_eq!(super::shift_month(1405, 7, 1), (1405, 8));
    }
}
