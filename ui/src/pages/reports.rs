//! Reports and Excel («گزارش‌ها و اکسل»): the period's Excel export, the system's own print-out
//! of a pay period, and the reading of a sheet of times, which has a page of its own once a file
//! is picked.

mod export;
mod import;
mod system;

use domain::Minutes;
use dto::{DayState, ExportDto, MonthDto};
use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::{use_params_map, use_query_map};
use text::reports as words;

use crate::api;
use crate::app::{Icon, Toolbar, ctx, current_period, show};
use crate::format::{balance, clock, is_jalali_month, num, period_title, range_text, span};
use crate::icons;

/// `/reports` is the current period; `/reports/:y/:m`, or `?y=1405&m=7` from the calendar, another.
#[component]
pub fn Reports() -> impl IntoView {
    let c = ctx();
    let (query, params) = (use_query_map(), use_params_map());
    let asked = Memo::new(move |_| {
        let one = |name: &str| params.get().get(name).or_else(|| query.get().get(name));
        one("y")
            .and_then(|y| y.parse::<i32>().ok())
            .zip(one("m").and_then(|m| m.parse::<u8>().ok()))
            .filter(|(_, m)| (1..=12).contains(m))
    });
    let shown = Memo::new(move |_| {
        asked.get().or_else(|| match c.status.get() {
            Some(Ok(s)) => Some(current_period(&s)),
            _ => None,
        })
    });
    let month = LocalResource::new(move || {
        c.epoch.track();
        let shown = shown.get();
        async move {
            let (y, m) = match shown {
                Some(v) => v,
                None => current_period(&api::status().await?),
            };
            api::month(y, m).await
        }
    });
    let file = import::File::new(c);
    let reading = Memo::new(move |_| file.name.with(Option::is_some));
    move || {
        if reading.get() {
            return view! { <import::Page file=file/> }.into_any();
        }
        view! {
            <Toolbar title=text::calendar::toolbar::REPORTS_LABEL.into()
                lead=ToChildren::to_children(move || view! { <crate::pages::PeriodNav ym=shown base="/reports"/> })>
                <A href=move || shown.get().map_or_else(|| "/month".to_string(), |(y, m)| format!("/month/{y}/{m}"))
                    attr:class="tbb icon" attr:title=text::balance::BACK attr:aria-label=text::balance::BACK><Icon d=icons::CAL/></A>
            </Toolbar>
            <div class="body reports">
                {show(month, header)}
                <div class="rep-cols">
                    <export::Export shown=shown/>
                    <div class="rep-side">
                        <import::Pick file=file/>
                        <system::SystemReport asked=asked/>
                    </div>
                </div>
            </div>
        }
        .into_any()
    }
}

/// The period at a glance: what its export will say.
fn header(m: MonthDto) -> impl IntoView {
    let complete: Vec<_> = m
        .days
        .iter()
        .filter(|d| matches!(d.state, DayState::Complete { .. }))
        .collect();
    // As the file adds them up: what the balance counts for each day in it.
    let worked = m
        .days
        .iter()
        .filter(|d| !d.skipped)
        .filter_map(|d| crate::status::figure(d.state))
        .fold(Minutes::ZERO, |a, b| a + b.worked);
    let avg_in = crate::format::avg_time(
        &complete
            .iter()
            .filter_map(|d| d.first_in)
            .collect::<Vec<_>>(),
    );
    let avg_out = crate::format::avg_time(
        &complete
            .iter()
            .filter_map(|d| d.last_out)
            .collect::<Vec<_>>(),
    );
    let title = period_title(m.month, m.range);
    let line = words::Summary {
        days: num(m.totals.counted_days),
        worked: span(worked),
    }
    .to_string();
    let averages = avg_in.zip(avg_out).map(|(i, o)| {
        words::Averages {
            entry: clock(i),
            exit: clock(o),
        }
        .to_string()
    });
    // A period that isn't a month says its days too.
    let dates = (!is_jalali_month(m.range)).then(|| range_text(m.range));
    let under = [dates, averages]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ");
    view! {
        <header class="rep-head">
            <p class="over">{line}<bdi dir="ltr">{balance(m.totals.balance)}</bdi></p>
            <h1 class="lt">{words::title(title)}</h1>
            {(!under.is_empty()).then(|| view! { <p class="sub">{under}</p> })}
        </header>
    }
}

/// What making a file came to: where it is saved, or why it isn't.
fn saved(
    done: RwSignal<Option<Result<ExportDto, dto::ErrorDto>>>,
    title: &'static str,
    wrong: fn(&dto::ErrorDto) -> (String, Option<String>),
) -> impl IntoView {
    move || {
        done.get().map(|r| {
            let ok = r.is_ok();
            let (title, sub) = match &r {
                Ok(e) => (title.to_string(), Some(e.path.clone())),
                Err(e) => wrong(e),
            };
            view! {
                <div class="row rep-done" class:bad=!ok role=if ok { "status" } else { "alert" }>
                    <span class="rep-mark" aria-hidden="true"><Icon d=if ok { icons::CHECK } else { icons::PROB }/></span>
                    <span class="two"><span>{title}</span>{sub.map(|s| view! { <bdi class="sub" dir=if ok { "ltr" } else { "auto" } title=s.clone()>{s.clone()}</bdi> })}</span>
                </div>
            }
        })
    }
}

/// A main button that says it is at work.
fn at_work(busy: RwSignal<bool>, idle: &'static str, working: &'static str) -> impl IntoView {
    view! {
        <crate::motion::Swap value=Signal::derive(move || if busy.get() { working } else { idle }.to_string())/>
        {move || busy.get().then(|| view! { <span class="spin" aria-hidden="true"></span> })}
    }
}
