//! The Excel export: a range of days, and the sheets it has.

use domain::DateRange;
use dto::{ExportDto, ExportSheets};
use leptos::prelude::*;
use leptos::task::spawn_local;
use text::reports as words;

use super::{at_work, saved};
use crate::api;
use crate::app::{Icon, ctx, current_period};
use crate::fields::DateInput;
use crate::format::{fa, jalali_path, num, parse_jalali};
use crate::icons;
use crate::pages::shift_month;

/// `۱۴۰۵/۰۷/۰۱`, as the date fields show it.
fn field(d: domain::Date) -> String {
    fa(&jalali_path(d.jalali()))
}

/// The Excel file: which days, which sheets.
#[component]
pub fn Export(shown: Memo<Option<(i32, u8)>>) -> impl IntoView {
    let c = ctx();
    let from = RwSignal::new(String::new());
    let to = RwSignal::new(String::new());
    // The presets: this period, the one before, this year's twelve periods (whole ones: a pay-period user's year
    // was cut at both ends by the Jalali one's first and last day).
    let presets = Memo::new(move |_| {
        let Some(Ok(s)) = c.status.get() else {
            return None;
        };
        let current = current_period(&s);
        let (y, m) = shown.get().unwrap_or(current);
        let start = s.period_start_day;
        let this = DateRange::period(y, m, start)?;
        let (py, pm) = shift_month(y, m, -1);
        let before = DateRange::period(py, pm, start)?;
        let year = current.0;
        let first = DateRange::period(year, 1, start)?;
        let last = DateRange::period(year, 12, start)?;
        Some([
            (
                // Another period than today's (picked in the calendar) is named, not «this».
                if (y, m) == current {
                    text::requests::balance::THIS_PERIOD.to_string()
                } else {
                    text::common::period::title(crate::format::month_name(m))
                },
                this,
            ),
            (text::fields::PREVIOUS_PERIOD.to_string(), before),
            (
                words::range::year(num(year)),
                DateRange {
                    start: first.start,
                    end: last.end,
                },
            ),
        ])
    });
    // The dates start on the period shown, and follow it when another one is asked for (a sync
    // refreshing the page leaves what was typed alone: only a different period resets them).
    Effect::new(move |last: Option<Option<DateRange>>| {
        let this = presets.get().map(|p| p[0].1);
        if this != last.flatten()
            && let Some(r) = this
        {
            from.set(field(r.start));
            to.set(field(r.end));
        }
        this
    });
    let sheets = RwSignal::new(ExportSheets {
        days: true,
        punches: true,
        requests: true,
        chart: false,
    });
    let busy = RwSignal::new(false);
    let done = RwSignal::new(None::<Result<ExportDto, dto::ErrorDto>>);
    let range = move || {
        let (a, b) = (parse_jalali(&from.get())?, parse_jalali(&to.get())?);
        (a <= b && b.add_days(-366) <= a).then_some((a, b))
    };
    let export = move |_| {
        let Some((a, b)) = range() else {
            return;
        };
        busy.set(true);
        done.set(None);
        let s = sheets.get_untracked();
        spawn_local(async move {
            let (a, b) = (jalali_path(a.jalali()), jalali_path(b.jalali()));
            // Closing the save dialog is not an error: nothing to say.
            done.set(match api::export_range(&a, &b, s).await {
                Ok(e) if e.cancelled => None,
                r => Some(r),
            });
            busy.set(false);
        });
    };
    let sheet = move |label: &'static str,
                      hint: &'static str,
                      get: fn(&ExportSheets) -> bool,
                      set: fn(&mut ExportSheets, bool)| {
        view! {
            <label class="row pick-row">
                <input type="checkbox" prop:checked=move || get(&sheets.get())
                    on:change=move |ev| sheets.update(|s| set(s, event_target_checked(&ev)))/>
                <span class="two"><span>{label}</span><span class="sub">{hint}</span></span>
            </label>
        }
    };
    view! {
        <section aria-label=words::export::TITLE>
            <h2 class="cap">{words::export::TITLE}</h2>
            <div class="grp">
                <div class="row">
                    <span>{words::range::TITLE}</span>
                    <span class="seg" role="group" aria-label=words::range::TITLE>
                        {move || presets.get().map(|ps| ps.into_iter().map(|(label, r)| {
                            let on = move || from.get() == field(r.start) && to.get() == field(r.end);
                            view! {
                                <button type="button" aria-pressed=move || on().to_string()
                                    on:click=move |_| { from.set(field(r.start)); to.set(field(r.end)); }>
                                    {label}
                                </button>
                            }
                        }).collect_view())}
                    </span>
                </div>
                <div class="row">
                    <span class="two"><span>{words::range::DATES}</span>
                        {move || (range().is_none() && !from.get().is_empty()).then(|| view! { <span class="sub bad" role="alert">{words::range::INVALID}</span> })}</span>
                    <span class="rep-dates">
                        <DateInput id="export-from" value=from digits=true label=text::requests::form::FROM/>
                        <DateInput id="export-to" value=to digits=true label=text::requests::form::TO/>
                    </span>
                </div>
                <div class="row">
                    <span class="two"><span>{words::export::SUMMARY}</span><span class="sub">{words::export::SUMMARY_NOTE}</span></span>
                    <Icon d=icons::CHECK/>
                </div>
                {sheet(words::export::DAYS, words::export::DAYS_NOTE, |s| s.days, |s, v| s.days = v)}
                {sheet(text::issues::group::PUNCHES, words::export::PUNCHES_NOTE, |s| s.punches, |s, v| s.punches = v)}
                {sheet(text::issues::group::REQUESTS, words::export::REQUESTS_NOTE, |s| s.requests, |s, v| s.requests = v)}
                {sheet(words::export::CHART, words::export::CHART_NOTE, |s| s.chart, |s, v| s.chart = v)}
                <div class="row">
                    <button class="btn pri block" type="button" disabled=move || busy.get() || range().is_none() on:click=export>
                        {at_work(busy, words::export::MAKE, words::export::MAKING)}
                    </button>
                </div>
                {saved(done, words::export::SAVED, |e| (api::error_text(e), None))}
            </div>
        </section>
    }
}
