//! «ثبت سریع»: at the end of a period, entry and exit times for its unfinished days, proposed by
//! the app (`api::quick_fill`, `app_core::build::quick_fill`) and opened in the confirm dialog,
//! where each day can still be changed, made a daily leave or left out. Nothing goes without it.

use dto::{QuickFillDto, QuickSkip, QuickWhy};
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::app::{Icon, ctx, toast_to};
use crate::format::{clock, day_month, span, weekday_name};
use crate::{api, send};

/// A lightning bolt.
pub const ICON_QUICK: &str = "M13 3L5 13.5h6L10 21l9-11.5h-6z";

/// Where a day's proposal comes from.
fn hint(d: &dto::QuickDayDto) -> String {
    match d.why {
        QuickWhy::NoPunches => "تردد ندارد؛ ورود و خروج پیشنهادی".into(),
        QuickWhy::NoExit => match d.kept_in {
            Some(t) => format!("ورود {} در سامانه هست؛ خروج پیشنهادی", clock(t)),
            None => "خروج پیشنهادی".into(),
        },
        QuickWhy::NoEntry => match d.kept_out {
            Some(t) => format!("خروج {} در سامانه هست؛ ورود پیشنهادی", clock(t)),
            None => "ورود پیشنهادی".into(),
        },
        QuickWhy::Remote => "دورکاری؛ ساعت‌های یادداشت خودت".into(),
        QuickWhy::Unknown => String::new(),
    }
}

fn skip_text(why: QuickSkip) -> &'static str {
    match why {
        QuickSkip::MayArrive => "آخرین روز حضوری؛ تردد دستگاه شاید هنوز در راه باشد",
        QuickSkip::Mixed => "چند ورود و خروج دارد؛ کمبودش را خودت ثبت کن",
        QuickSkip::InvalidLeave => "مرخصی ساعتی‌اش با ترددها جور نیست؛ اول آن را درست کن",
        QuickSkip::NotSynced => "هنوز از سامانه گرفته نشده",
        QuickSkip::Unknown => "",
    }
}

/// The confirm dialog's content for a fill.
pub fn batch(q: QuickFillDto, entry: domain::Minutes, exit: domain::Minutes) -> send::Batch {
    let days = q.days.len();
    let lead = format!(
        "شناور برای {} روز ناقص ساعت گذاشته؛ روز بی‌تردد از {} تا {}. هیچ ساعتی کسری ساعت ثابت ندارد و خروج‌ها تا جایی دیرتر شده‌اند که تراز دوره منفی نشود.",
        crate::format::num(days),
        clock(entry),
        clock(exit)
    );
    let warning = (q.shortfall > domain::Minutes::ZERO).then(|| {
        format!(
            "حتی با خروج تا {} و ورود از {}، {} کسری در این دوره می‌ماند.",
            clock(q.latest_exit),
            clock(q.earliest_entry),
            span(q.shortfall)
        )
    });
    send::Batch {
        title: "ثبت سریع ورود و خروج".into(),
        after: vec![None; q.requests.len()],
        requests: q.requests,
        lead: Some(lead),
        hints: q.days.iter().map(|d| (d.date, hint(d))).collect(),
        left_out: q
            .skipped
            .iter()
            .map(|s| {
                format!(
                    "{} {}: {}",
                    weekday_name(s.date.weekday()),
                    day_month(s.jalali),
                    skip_text(s.why)
                )
            })
            .collect(),
        warning,
        strict: true,
        from_queue: false,
    }
}

/// The blue «ثبت سریع» button for period `month` of `year`.
#[component]
pub fn QuickButton(#[prop(into)] period: Signal<Option<(i32, u8)>>) -> impl IntoView {
    let c = ctx();
    let busy = RwSignal::new(false);
    let go = move |_| {
        let Some((y, m)) = period.get_untracked() else {
            return;
        };
        if busy.get_untracked() {
            return;
        }
        let (entry, exit) = match c.status.get_untracked() {
            Some(Ok(s)) => (s.quick_entry, s.quick_exit),
            _ => (domain::Minutes::hm(8, 0), domain::Minutes::hm(17, 0)),
        };
        busy.set(true);
        spawn_local(async move {
            match api::quick_fill(y, m).await {
                Ok(q) if q.requests.is_empty() => {
                    let why: Vec<String> = q
                        .skipped
                        .iter()
                        .map(|s| format!("{}: {}", day_month(s.jalali), skip_text(s.why)))
                        .collect();
                    toast_to(
                        c.toast,
                        if why.is_empty() {
                            "روز ناقصی نیست.".to_string()
                        } else {
                            format!("شناور ساعتی پیشنهاد نداد. {}", why.join("؛ "))
                        },
                    );
                }
                Ok(q) => {
                    send::open_in(c, batch(q, entry, exit));
                }
                Err(e) => toast_to(c.toast, api::error_text(&e)),
            }
            busy.try_set(false);
        });
    };
    view! {
        <button class="btn pri quick" type="button" disabled=move || busy.get() || period.get().is_none()
            title="ساعت روزهای ناقص این دوره را پیشنهاد می‌دهد؛ پیش از ارسال می‌بینی و عوض می‌کنی"
            on:click=go>
            {move || if busy.get() {
                view! { <span class="spin light" aria-hidden="true"></span> }.into_any()
            } else {
                view! { <Icon d=ICON_QUICK/> }.into_any()
            }}
            "ثبت سریع"
        </button>
    }
}
