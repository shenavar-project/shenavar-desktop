//! The system's own report of a pay period, as a file.

use domain::{DateRange, JalaliDate};
use dto::{ExportDto, ReportFormat};
use leptos::prelude::*;
use leptos::task::spawn_local;
use text::reports as words;

use super::{at_work, saved};
use crate::api;
use crate::app::ctx;
use crate::fields::{Choice, NumberInput, Select};
use crate::format::{latin, month_year, num, range_text};
use crate::pages::shift_month;

/// «مهر ۱۴۰۵», the month the period ends in.
fn name(year: i32, period: u8) -> String {
    month_year(JalaliDate {
        year,
        month: period,
        day: 1,
    })
}

/// «۲۱ شهریور تا ۲۰ مهر».
fn covers(year: i32, period: u8) -> Option<String> {
    DateRange::period(year, period, 21).map(range_text)
}

/// The system's own print-out of a pay period, what «چاپ» on its «کارکرد دوره‌ای» page gives,
/// saved as a PDF or Word file. The system has it only for its pay periods (21 → 20), whatever
/// period the user counts by.
#[component]
pub fn SystemReport(asked: Memo<Option<(i32, u8)>>) -> impl IntoView {
    let c = ctx();
    // The pay period of today, by the month it ends in.
    let current = Memo::new(move |_| {
        asked.get().or_else(|| match c.status.get() {
            Some(Ok(s)) => Some(s.today.period(21)),
            _ => None,
        })
    });
    // The period picked from the list (`y/m`); `None`: the one typed under it.
    let picked = RwSignal::new(None::<(i32, u8)>);
    let typed = RwSignal::new(false);
    let year = RwSignal::new(String::new());
    let period = RwSignal::new(String::new());
    // The list follows the period shown; the fields under it start on the one before.
    Effect::new(move |last: Option<Option<(i32, u8)>>| {
        let now = current.get();
        if now != last.flatten()
            && let Some((y, p)) = now
        {
            picked.set(Some((y, p)));
            typed.set(false);
            let (y, p) = shift_month(y, p, -1);
            year.set(num(y));
            period.set(num(p));
        }
        now
    });
    let other = move || {
        let y = latin(&year.get()).parse::<i32>().ok()?;
        let p = latin(&period.get()).parse::<u8>().ok()?;
        ((1300..=1500).contains(&y) && (1..=12).contains(&p)).then_some((y, p))
    };
    let wanted = move || if typed.get() { other() } else { picked.get() };
    // The last year's periods, the newest first.
    let options = Signal::derive(move || {
        let mut all: Vec<Choice> = current
            .get()
            .map(|(y, p)| {
                (0..12)
                    .map(|n| {
                        let (y, p) = shift_month(y, p, -n);
                        Choice::new(format!("{y}/{p}"), name(y, p))
                            .hint(covers(y, p).unwrap_or_default())
                    })
                    .collect()
            })
            .unwrap_or_default();
        if typed.get() {
            all.push(Choice::new("", words::system::OTHER_PERIOD));
        }
        all
    });
    let value = Signal::derive(move || match picked.get() {
        Some((y, p)) if !typed.get() => format!("{y}/{p}"),
        _ => String::new(),
    });
    let choose = Callback::new(move |v: String| {
        if let Some((y, p)) = v
            .split_once('/')
            .and_then(|(y, p)| Some((y.parse().ok()?, p.parse().ok()?)))
        {
            picked.set(Some((y, p)));
            typed.set(false);
        }
    });
    let format = RwSignal::new(ReportFormat::Pdf);
    let busy = RwSignal::new(false);
    let done = RwSignal::new(None::<Result<ExportDto, dto::ErrorDto>>);
    let save = move |_| {
        let Some((y, p)) = wanted() else {
            return;
        };
        busy.set(true);
        done.set(None);
        let f = format.get_untracked();
        spawn_local(async move {
            // Closing the save dialog is not an error: nothing to say.
            done.set(match api::save_period_report(y, p, f).await {
                Ok(e) if e.cancelled => None,
                r => Some(r),
            });
            busy.set(false);
        });
    };
    let kind = move |f: ReportFormat, label: &'static str| {
        view! {
            <button type="button" aria-pressed=move || (format.get() == f).to_string()
                on:click=move |_| format.set(f)>{label}</button>
        }
    };
    // Typing a year or a number takes the choice from the list.
    let take = move |_: leptos::ev::Event| typed.set(true);
    view! {
        <section aria-label=words::system::TITLE>
            <h2 class="cap">{words::system::TITLE}</h2>
            <div class="grp">
                <div class="row">
                    <span class="two"><span>{text::common::period::WORD_PERIOD}</span><span class="sub">{words::system::PERIODS}</span></span>
                    <Select id="report-of" label=text::common::period::WORD_PERIOD width="130px" options=options value=value on_change=choose/>
                </div>
                <div class="row rep-other" class:on=move || typed.get() on:input=take>
                    <span class="two"><span>{words::system::OTHER_PERIOD}</span>
                        {move || match (typed.get(), other()) {
                            (true, None) => view! { <span class="sub bad" role="alert">{words::system::INVALID}</span> }.into_any(),
                            (true, Some((y, p))) => view! { <span class="sub">{covers(y, p)}</span> }.into_any(),
                            _ => view! { <span class="sub">{words::system::OTHER_NOTE}</span> }.into_any(),
                        }}</span>
                    <span class="rep-dates">
                        <NumberInput id="report-year" value=year maxlength=4 label=words::system::YEAR.to_string()/>
                        <NumberInput id="report-period" value=period maxlength=2 label=words::system::PERIOD.to_string()/>
                    </span>
                </div>
                <div class="row">
                    <span>{words::system::FILE_TYPE}</span>
                    <span class="seg" role="group" aria-label=words::system::FILE_TYPE>
                        {kind(ReportFormat::Pdf, "PDF")}
                        {kind(ReportFormat::Word, "Word")}
                    </span>
                </div>
                <div class="row">
                    <button class="btn block" type="button" disabled=move || busy.get() || wanted().is_none() on:click=save>
                        {at_work(busy, words::system::GET, words::system::GETTING)}
                    </button>
                </div>
                // The system's own answer is shown too, so a problem report says what it was.
                {saved(done, words::system::SAVED, |e| match e.code {
                    dto::ErrorCode::Server => (words::system::REFUSED.into(), Some(format!("{} · {}", words::system::REFUSED_NOTE, e.message))),
                    _ => (api::error_text(e), None),
                })}
            </div>
        </section>
    }
}
