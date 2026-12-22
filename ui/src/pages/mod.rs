pub mod about;
pub mod balance;
pub mod changes;
pub mod day;
pub mod help;
pub mod issues;
pub mod leaves;
pub mod month;
pub mod reports;
pub mod rules;
pub mod settings;
pub mod setup;
pub mod simulator;
pub mod today;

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

/// Previous, current and next period buttons for a screen that shows one period (`ym`, once
/// known). Each links to `{base}/{year}/{month}`: the calendar (`/month`) and the balance
/// (`/balance`) change period the same way.
#[component]
pub fn PeriodNav(ym: Memo<Option<(i32, u8)>>, base: &'static str) -> impl IntoView {
    let c = ctx();
    move || {
        ym.get().map(|(y, m)| {
            let (py, pm) = shift_month(y, m, -1);
            let (ny, nm) = shift_month(y, m, 1);
            let today = match c.status.get() {
                Some(Ok(s)) => {
                    let (y, m) = current_period(&s);
                    format!("{base}/{y}/{m}")
                }
                _ => base.to_string(),
            };
            view! {
                <A href=format!("{base}/{py}/{pm}") attr:class="tbb" attr:aria-label=nav::previous_label(month_name(pm)) attr:title=nav::PREVIOUS><Icon d=ICON_PREV/></A>
                <A href=today attr:class="tbb">{nav::TODAY}</A>
                <A href=format!("{base}/{ny}/{nm}") attr:class="tbb" attr:aria-label=nav::next_label(month_name(nm)) attr:title=nav::NEXT><Icon d=ICON_NEXT/></A>
            }
        })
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
