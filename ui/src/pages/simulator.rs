//! «امتحان کن», in Help (it was the simulator screen, `/simulator` now leads there): what if I
//! arrive at X and leave at Y today? The hours and the timeline, with what the day and the
//! period's balance come to. Every figure comes from the rules (the `simulate` command); nothing
//! is stored or sent.

use domain::Minutes;
use dto::{DayState, SimulationDto};
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::api;
use crate::format::{balance, clock, result_text, span};
use crate::status::reason_text;

/// The sliders' ends and step, minutes since midnight.
const ARRIVE: (i32, i32) = (6 * 60, 12 * 60);
const LEAVE: (i32, i32) = (13 * 60, 21 * 60);
const STEP: i32 = 5;

#[component]
pub fn Playground() -> impl IntoView {
    let arrival = RwSignal::new(8 * 60);
    let departure = RwSignal::new(17 * 60);
    let result = RwSignal::new(None::<Result<SimulationDto, dto::ErrorDto>>);
    // Each change asks the rules; an answer to an older pair is dropped.
    let ask = move || {
        let (a, d) = (arrival.get_untracked(), departure.get_untracked());
        spawn_local(async move {
            let r = api::simulate(a, d).await;
            if (arrival.get_untracked(), departure.get_untracked()) == (a, d) {
                result.set(Some(r));
            }
        });
    };
    // Start from today: its arrival (or the one typed) and its zero-deficit exit.
    spawn_local(async move {
        if let Ok(t) = api::today().await {
            if let Some(f) = t.assumed_in.or(t.first_in) {
                arrival.set(f.0.clamp(ARRIVE.0, ARRIVE.1));
            }
            if let dto::ExitState::LeaveAt { at, .. } = t.exit {
                departure.set(at.0.clamp(LEAVE.0, LEAVE.1));
            }
        }
        ask();
    });
    let set = move |a: i32, d: i32| {
        arrival.set(a);
        departure.set(d);
        ask();
    };
    let slider = move |id: &'static str,
                       label: &'static str,
                       value: RwSignal<i32>,
                       (lo, hi): (i32, i32)| {
        view! {
            <div class="row">
                <label for=id>{label}</label>
                <span class="acts" style="align-items: center; flex: 1; justify-content: flex-end">
                    <span class="sub">{clock(Minutes(lo))}</span>
                    <input id=id type="range" class="range" min=lo max=hi step=STEP
                        prop:value=move || value.get().to_string()
                        on:input=move |e| {
                            if let Ok(v) = event_target_value(&e).parse::<i32>() {
                                value.set(v);
                                ask();
                            }
                        }/>
                    <span class="sub">{clock(Minutes(hi))}</span>
                    <span class="v" style="min-width: 44px; text-align: center">{move || clock(Minutes(value.get()))}</span>
                </span>
            </div>
        }
    };
    let presets = [
        ((8, 20), (17, 20), "۸:۲۰ تا ۱۷:۲۰"),
        ((10, 20), (17, 0), "۱۰:۲۰ تا ۱۷:۰۰"),
        ((8, 0), (16, 0), "۸:۰۰ تا ۱۶:۰۰"),
        ((7, 0), (16, 0), "۷:۰۰ تا ۱۶:۰۰"),
    ];
    view! {
        <section id="try" class="play">
            <h2 class="h2">"امتحان کن"</h2>
            <div class="grp play-head">
                <span class="sub">"امروز را با ساعت‌های فرضی امتحان کن؛ چیزی ذخیره یا فرستاده نمی‌شود."</span>
                <span class="play-t">{move || headline(result.get())}</span>
                <span class="sub">{move || subline(result.get())}</span>
            </div>
            <div class="cols even" style="margin-top: 14px">
                <div class="stack">
                    <section>
                        <div class="cap">"ساعت‌ها"</div>
                        <div class="grp">
                            {slider("sim-in", "ورود", arrival, ARRIVE)}
                            {slider("sim-out", "خروج", departure, LEAVE)}
                            <div class="row" style="justify-content: flex-start; gap: 8px">
                                <span class="sub">"نمونه‌ها:"</span>
                                {presets.into_iter().map(|((ah, am), (dh, dm), label)| view! {
                                    <button class="btn sm" type="button" on:click=move |_| set(ah * 60 + am, dh * 60 + dm)>{label}</button>
                                }).collect_view()}
                            </div>
                        </div>
                    </section>
                    {move || timeline(result.get())}
                </div>
                <div class="stack">
                    {move || details(result.get())}
                </div>
            </div>
        </section>
    }
}

fn headline(r: Option<Result<SimulationDto, dto::ErrorDto>>) -> String {
    match r {
        Some(Ok(s)) => match s.state {
            DayState::Complete { breakdown } if breakdown.result > Minutes::ZERO => {
                format!("این روز {} کسری می‌آورد", span(breakdown.result))
            }
            DayState::Complete { breakdown } if breakdown.result < Minutes::ZERO => {
                format!("این روز {} اضافه‌کار می‌آورد", span(-breakdown.result))
            }
            DayState::Complete { .. } => "این روز بدون کسری تمام می‌شود".into(),
            DayState::Incomplete { reason } => format!("حساب نمی‌شود: {}", reason_text(reason)),
            _ => String::new(),
        },
        Some(Err(e)) => api::error_text(&e),
        None => "در حال محاسبه…".into(),
    }
}

fn subline(r: Option<Result<SimulationDto, dto::ErrorDto>>) -> String {
    let Some(Ok(s)) = r else {
        return String::new();
    };
    let core = match s.state {
        DayState::Complete { breakdown: b } if b.late + b.early > Minutes::ZERO => format!(
            "{} از آن غیبت در ساعت ثابت ({} تا {}) است و دو برابر کم می‌شود",
            span(b.late + b.early),
            clock(s.policy.core_start),
            clock(s.policy.core_end)
        ),
        _ => String::new(),
    };
    let exit = s
        .earliest_exit
        .map(|e| format!("با این ورود، از {} بدون کسری هستی", clock(e)))
        .unwrap_or_default();
    [core, exit]
        .into_iter()
        .filter(|x| !x.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

/// The day on a bar: presence over the floating and core windows.
fn timeline(r: Option<Result<SimulationDto, dto::ErrorDto>>) -> impl IntoView {
    let Some(Ok(s)) = r else {
        return ().into_any();
    };
    let p = s.policy;
    let lo = (s.arrival.min(p.float_start).0 / 60) * 60;
    let hi = (s.departure.max(p.float_end).0 + 59) / 60 * 60;
    let width = f64::from((hi - lo).max(60));
    let pos = move |m: Minutes| format!("{:.2}%", f64::from(m.0 - lo) / width * 100.0);
    let len = move |a: Minutes, b: Minutes| {
        format!("{:.2}%", f64::from((b - a).0.max(0)) / width * 100.0)
    };
    let ticks: Vec<i32> = (lo / 60..=hi / 60).step_by(2).collect();
    view! {
        <section>
            <div class="cap">"تایم‌لاین"</div>
            <div class="grp" style="padding-bottom: 10px">
                <div class="tl" role="img" aria-label="حضور در روز فرضی">
                    <div class="core" style=format!("inset-inline-start: {}; width: {}", pos(p.core_start), len(p.core_start, p.core_end))></div>
                    <div class="bar presence" style=format!("inset-inline-start: {}; width: {}", pos(s.arrival), len(s.arrival, s.departure))></div>
                    {(s.arrival > p.core_start).then(|| view! {
                        <div class="bar penalty" style=format!("inset-inline-start: {}; width: {}", pos(p.core_start), len(p.core_start, s.arrival.min(p.core_end)))></div>
                    })}
                    {(s.departure < p.core_end).then(|| view! {
                        <div class="bar penalty" style=format!("inset-inline-start: {}; width: {}", pos(s.departure.max(p.core_start)), len(s.departure.max(p.core_start), p.core_end))></div>
                    })}
                    <div class="ticks">{ticks.into_iter().map(|h| view! { <span style=format!("inset-inline-start: {}", pos(Minutes::hm(h, 0)))>{crate::format::num(h)}</span> }).collect_view()}</div>
                </div>
                <div style="display: flex; gap: 16px; padding: 4px 14px 0; flex-wrap: wrap">
                    <span class="st"><span class="dot presence"></span>"حضور"</span>
                    <span class="st"><span class="dot core-deficit"></span>{format!("ساعت ثابت {} تا {}", clock(p.core_start), clock(p.core_end))}</span>
                </div>
            </div>
        </section>
    }
    .into_any()
}

fn details(r: Option<Result<SimulationDto, dto::ErrorDto>>) -> impl IntoView {
    let Some(Ok(s)) = r else {
        return ().into_any();
    };
    let p = s.policy;
    let day = match s.state {
        DayState::Complete { breakdown: b } => view! {
            <section>
                <div class="cap">"این روز"</div>
                <div class="grp">
                    <div class="row"><span>"حضور"</span><span class="v">{span(b.presence)}</span></div>
                    {(b.outside > Minutes::ZERO).then(|| view! {
                        <div class="row outside-row"><span class="st" style="color: var(--label)"><span class="dot missing"></span>{format!("بیرون از {} تا {} (حساب نشد)", clock(p.count_from), clock(p.count_until))}</span><span class="v sub">{span(b.outside)}</span></div>
                    })}
                    {(b.bridged > Minutes::ZERO).then(|| view! {
                        <div class="row"><span class="sub">{format!("شامل فاصله‌های کوتاه (تا {}، حضور حساب شد)", span(p.gap_free))}</span><span class="v sub">{span(b.bridged)}</span></div>
                    })}
                    <div class="row"><span class="st" style="color: var(--label)"><span class="dot core-deficit"></span>{format!("− تأخیر بعد از {} (L)", clock(p.core_start))}</span><span class="v">{span(b.late)}</span></div>
                    <div class="row"><span class="st" style="color: var(--label)"><span class="dot core-deficit"></span>{format!("− خروج پیش از {} (E)", clock(p.core_end))}</span><span class="v">{span(b.early)}</span></div>
                    <div class="row"><span>"= کارکرد"</span><span class="v">{span(b.worked)}</span></div>
                    <div class="row"><span>{format!("نتیجه ({} − کارکرد)", span(p.required))}</span><span class="v"><span class="ltr">{balance(b.result)}</span>" · "{result_text(b.result)}</span></div>
                </div>
            </section>
        }
        .into_any(),
        _ => ().into_any(),
    };
    view! {
        {day}
        <section>
            <div class="cap">"تراز دوره"</div>
            <div class="grp">
                <div class="row"><span class="k">"پیش از این روز"</span><span class="v ltr">{balance(s.balance_before)}</span></div>
                <div class="row"><span class="k">"پس از این روز"</span><span class="v ltr">{s.balance_after.map(balance).unwrap_or_else(|| "–".into())}</span></div>
                {s.catch_up_after.map(|c| view! {
                    <div class="row">
                        <span class="k">{format!("برای صفر شدن در {} روز کاری بعد", crate::format::num(c.days_left))}</span>
                        <span class="v">{format!("روزی {} بیشتر", span(c.per_day))}</span>
                    </div>
                })}
            </div>
        </section>
    }
    .into_any()
}
