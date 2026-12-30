//! «محاسبه و دورکاری» in Settings: the period, remote days, what a request starts from, and the women's
//! day off, as the board CalendarSettings groups them. Each is saved as it is changed.

use domain::{Date, Minutes, Weekday};
use dto::StatusDto;
use leptos::prelude::*;
use leptos::task::spawn_local;
use text::settings as words;

use crate::app::{Icon, ctx};
use crate::fields::{ClockInput, NumberInput, Select};
use crate::noted::parse_clock;
use crate::pages::settings::{Label, SwitchRow, choices, of, save};
use crate::{api, format, icons};

/// The weekdays a remote day can be on; Thursday and Friday are nobody's work days.
const WORK_WEEK: [Weekday; 5] = [
    Weekday::Saturday,
    Weekday::Sunday,
    Weekday::Monday,
    Weekday::Tuesday,
    Weekday::Wednesday,
];

#[component]
pub fn CalendarSettings() -> impl IntoView {
    view! {
        <div class="set-col"><Period/><Defaults/></div>
        <div class="set-col"><Remote/><Women/></div>
    }
}

/// What went wrong with a group's last change, under it.
fn wrong(error: RwSignal<Option<String>>) -> impl IntoView {
    move || {
        error.get().map(
            |e| view! { <div class="row fold-row" role="alert"><span class="hint bad">{e}</span></div> },
        )
    }
}

#[component]
fn Period() -> impl IntoView {
    use words::period as w;
    let c = ctx();
    let start = of(c, 1, |s| s.period_start_day);
    let error = RwSignal::new(None::<String>);
    // «روز دیگر» is open while a day other than the two usual ones is saved, or once it is picked.
    let open = RwSignal::new(false);
    let other = Memo::new(move |_| open.get() || !matches!(start.get(), 1 | 21));
    let typed = RwSignal::new(String::new());
    Effect::new(move |_| typed.set(format::num(start.get())));
    let set = move |day: u8| {
        error.set(None);
        spawn_local(async move {
            match api::set_period_start_day(day).await {
                Ok(s) => {
                    c.status.set(Some(Ok(s)));
                    c.refresh();
                }
                Err(e) => {
                    error.try_set(Some(api::error_text(&e)));
                }
            }
        });
    };
    let pick = move |day: u8| {
        open.set(false);
        set(day);
    };
    // Saved when the field is left or Enter is pressed.
    let typed_day = move |()| {
        let now = start.get_untracked();
        match format::latin(&typed.get_untracked()).parse::<u8>() {
            Ok(d) if (1..=domain::MAX_PERIOD_START).contains(&d) => {
                error.set(None);
                typed.set(format::num(d));
                if d != now {
                    set(d);
                }
            }
            _ => {
                error.set(Some(
                    w::BadDay {
                        from: format::num(1),
                        until: format::num(domain::MAX_PERIOD_START),
                    }
                    .to_string(),
                ));
                typed.set(format::num(now));
            }
        }
    };
    let span = Signal::derive(move || match start.get() {
        1 => w::WHOLE_MONTH.to_string(),
        d => w::FromTo {
            from: format::num(d),
            until: format::num(d - 1),
        }
        .to_string(),
    });
    view! {
        <section>
            <h3 class="cap">{text::common::period::WORD_PERIOD}</h3>
            <div class="grp">
                <div class="row block">
                    <span>{w::START}</span>
                    <span class="seg wide" role="group" aria-label=w::START>
                        <button type="button" aria-pressed=move || (!other.get() && start.get() == 1).to_string()
                            on:click=move |_| pick(1)>{w::MONTH}</button>
                        <button type="button" aria-pressed=move || (!other.get() && start.get() == 21).to_string()
                            on:click=move |_| pick(21)>{w::SYSTEM}</button>
                        <button type="button" aria-pressed=move || other.get().to_string()
                            on:click=move |_| open.set(true)>{w::OTHER}</button>
                    </span>
                </div>
                <Show when=move || other.get()>
                    <div class="row fold-row">
                        <label class="lbl" for="period-day">
                            <span>{w::START_DAY}</span>
                            <span class="hint">{move || span.get()}</span>
                        </label>
                        <NumberInput id="period-day" value=typed maxlength=2 on_change=Callback::new(typed_day)/>
                    </div>
                </Show>
                {wrong(error)}
            </div>
        </section>
    }
}

#[component]
fn Remote() -> impl IntoView {
    use words::telework as w;
    let c = ctx();
    let days = of(c, Vec::new(), |s| s.remote_weekdays.clone());
    let once = of(c, Vec::new(), |s| s.remote_dates.clone());
    let office = of(c, Vec::new(), |s| s.office_dates.clone());
    let remind = of(c, true, |s| s.notify_remote);
    let can_mission = of(c, false, |s| s.can_mission);
    let as_mission = of(c, false, |s| s.remote_as_mission);
    // It moves days on the calendar, so everything is asked for again.
    let set =
        move |f: std::pin::Pin<Box<dyn Future<Output = Result<StatusDto, dto::ErrorDto>>>>| {
            save(c, async move {
                let s = f.await?;
                c.refresh();
                Ok(s)
            });
        };
    let keep = move |days: Vec<Weekday>, remind: bool| {
        set(Box::pin(
            async move { api::set_remote(&days, remind).await },
        ));
    };
    let toggle = move |day: Weekday| {
        let mut d = days.get_untracked();
        match d.iter().position(|x| *x == day) {
            Some(i) => {
                d.remove(i);
            }
            None => d.push(day),
        }
        keep(d, remind.get_untracked());
    };
    // The exceptions, a row each: a remote day once, or a usual one spent at the office.
    let odd = Memo::new(move |_| {
        let mut all: Vec<(Date, bool)> = once
            .get()
            .into_iter()
            .map(|d| (d, true))
            .chain(office.get().into_iter().map(|d| (d, false)))
            .collect();
        all.sort_unstable();
        all
    });
    view! {
        <section>
            <h3 class="cap">{text::calendar::legend::TELEWORK}</h3>
            <div class="grp">
                <div class="row block">
                    <span>{w::WEEKLY}</span>
                    <span class="chips" role="group" aria-label=w::WEEKLY>
                        {WORK_WEEK.into_iter().map(|d| view! {
                            <button class="chipb" type="button" aria-pressed=move || days.with(|x| x.contains(&d)).to_string()
                                on:click=move |_| toggle(d)>{format::weekday_name(d)}</button>
                        }).collect_view()}
                    </span>
                </div>
                <For each=move || odd.get() key=|x| *x children=move |(date, remote)| {
                    let name = format::weekday_day(date);
                    let label = w::forget(&name);
                    view! {
                        <div class="row fold-row">
                            <span class="lbl"><span>{name}</span><span class="hint">{if remote { w::ONCE } else { w::OFFICE }}</span></span>
                            <button class="ibtn" type="button" aria-label=label.clone() title=label
                                on:click=move |_| set(Box::pin(async move { api::set_remote_day(date, !remote).await }))>
                                <Icon d=icons::X/></button>
                        </div>
                    }
                }/>
                // Only where the system files missions; the send dialog starts from it.
                <Show when=move || can_mission.get()>
                    <div class="row block">
                        <span>{w::SEND_AS}</span>
                        <span class="seg wide" role="group" aria-label=w::SEND_AS>
                            <button type="button" aria-pressed=move || (!as_mission.get()).to_string()
                                on:click=move |_| save(c, async { api::set_remote_as_mission(false).await })>{w::AS_PUNCHES}</button>
                            <button type="button" aria-pressed=move || as_mission.get().to_string()
                                on:click=move |_| save(c, async { api::set_remote_as_mission(true).await })>{w::AS_MISSION}</button>
                        </span>
                    </div>
                </Show>
                <SwitchRow text=w::REMINDER on=remind set=move |on: bool| keep(days.get_untracked(), on)/>
            </div>
        </section>
    }
}

/// The hours «ثبت سریع» and the forms start from, and the reason a manual punch goes with. Saved when a
/// field is left; a tick says so.
#[component]
fn Defaults() -> impl IntoView {
    use words::quick as w;
    let c = ctx();
    let hours = of(c, (Minutes::hm(8, 0), Minutes::hm(17, 0)), |s| {
        (s.quick_entry, s.quick_exit)
    });
    let saved_reason = of(c, String::new(), |s| s.request_reason.clone());
    let core = of(c, (Minutes::hm(10, 0), Minutes::hm(16, 0)), |s| {
        s.policy
            .map_or((Minutes::hm(10, 0), Minutes::hm(16, 0)), |p| {
                (p.core_start, p.core_end)
            })
    });
    let (entry, exit) = (RwSignal::new(String::new()), RwSignal::new(String::new()));
    let reason = RwSignal::new(String::new());
    let error = RwSignal::new(None::<String>);
    let done = RwSignal::new(false);
    Effect::new(move |_| {
        let (a, d) = hours.get();
        entry.set(format::clock(a));
        exit.set(format::clock(d));
    });
    Effect::new(move |_| reason.set(saved_reason.get()));
    let tell = move |r: Result<StatusDto, String>| match r {
        Ok(s) => {
            error.try_set(None);
            done.try_set(true);
            set_timeout(
                move || {
                    done.try_set(false);
                },
                std::time::Duration::from_millis(1800),
            );
            c.status.set(Some(Ok(s)));
        }
        Err(e) => {
            error.try_set(Some(e));
        }
    };
    let save_hours = move || {
        let (Some(a), Some(d)) = (
            parse_clock(&entry.get_untracked()),
            parse_clock(&exit.get_untracked()),
        ) else {
            error.set(Some(w::BAD_TIME.into()));
            return;
        };
        if (Minutes(a), Minutes(d)) == hours.get_untracked() {
            error.set(None);
            return;
        }
        spawn_local(async move {
            tell(api::set_quick_times(a, d).await.map_err(|_| {
                let (core_start, core_end) = core.get_untracked();
                w::BadRange {
                    core_start: format::clock(core_start),
                    core_end: format::clock(core_end),
                }
                .to_string()
            }));
        });
    };
    let save_reason = move || {
        let text = reason.get_untracked();
        if text.trim() == saved_reason.get_untracked() {
            return;
        }
        spawn_local(async move {
            let r = api::set_request_reason(&text).await;
            // Left empty, the usual one comes back.
            if let Ok(s) = &r {
                reason.try_set(s.request_reason.clone());
            }
            tell(r.map_err(|e| api::error_text(&e)));
        });
    };
    let enter = |save: fn(&web_sys::HtmlElement)| {
        move |e: leptos::ev::KeyboardEvent| {
            use wasm_bindgen::JsCast;
            if e.key() == "Enter"
                && let Some(el) = e
                    .target()
                    .and_then(|t| t.dyn_into::<web_sys::HtmlElement>().ok())
            {
                save(&el);
            }
        }
    };
    // Leaving the field is what saves it.
    let leave = |el: &web_sys::HtmlElement| {
        let _ = el.blur();
    };
    view! {
        <section>
            <h3 class="cap">{w::TITLE}
                <Show when=move || done.get()><span class="saved-mark" role="status"><Icon d=icons::CHECK/>{w::SAVED}</span></Show>
            </h3>
            <div class="grp">
                <div class="row" on:focusout=move |_| save_hours() on:keydown=enter(leave)>
                    <span>{w::HOURS}</span>
                    <span class="acts">
                        <ClockInput id="quick-entry" value=entry placeholder=w::ENTRY_EXAMPLE label=text::calendar::table::column::ENTRY.to_string()/>
                        <span>{w::UNTIL}</span>
                        <ClockInput id="quick-exit" value=exit placeholder=text::requests::form::END_EXAMPLE label=text::calendar::table::column::EXIT.to_string()/>
                    </span>
                </div>
                <div class="row" on:focusout=move |_| save_reason() on:keydown=enter(leave)>
                    <label for="request-reason">{w::REASON}</label>
                    <input id="request-reason" class="input" type="text" maxlength="100" autocomplete="off"
                        placeholder=words::request::REASON_DEFAULT
                        prop:value=move || reason.get() on:input=move |e| reason.set(event_target_value(&e))/>
                </div>
                {wrong(error)}
            </div>
        </section>
    }
}

/// The women's day off: whether it applies, and its reminder near the period's end.
#[component]
fn Women() -> impl IntoView {
    use words::women_day as w;
    /// The reminder's «خاموش», beside the days.
    const OFF: &str = "off";
    let c = ctx();
    let have = of(c, false, |s| s.women_day);
    let left = of(c, (true, 3), |s| {
        (s.notify_women_day, s.women_day_remind_days)
    });
    let days = of(c, 1, |s| s.policy.map_or(1, |p| p.women_days_per_period));
    let set = move |on: bool, notify: bool, days: u32| {
        let was = have.get_untracked();
        let lotus = c.lotus;
        save(c, async move {
            let s = api::set_women_day(on, notify, days).await?;
            // Just turned on: the lotus says hello, and offers the app's colors.
            if on && !was {
                crate::lotus::welcome(lotus, notify);
            }
            Ok(s)
        });
    };
    let options = Signal::derive(move || {
        let mut all = vec![crate::fields::Choice::new(OFF, words::alerts::OFF)];
        all.extend(choices(&[0, 1, 2, 3, 5, 7], |d| match d {
            0 => w::LAST_DAY.to_string(),
            1 => w::ONE_DAY.to_string(),
            d => w::n_days(format::num(d)),
        }));
        all
    });
    view! {
        <section>
            <h3 class="cap">{text::common::whole_day::WOMEN}</h3>
            <div class="grp">
                <SwitchRow text=w::HAVE hint=Signal::derive(move || w::have_note(format::num(days.get()))) on=have
                    set=move |on: bool| {
                        let (notify, days) = left.get_untracked();
                        set(on, notify, days);
                    }/>
                <Show when=move || have.get()>
                    <div class="row fold-row">
                        <Label text=w::REMINDER/>
                        <Select id="women-lead" label=w::REMINDER width="126px" options=options
                            value=Signal::derive(move || { let (on, d) = left.get(); if on { d.to_string() } else { OFF.into() } })
                            on_change=Callback::new(move |v: String| match v.parse::<u32>() {
                                Ok(d) => set(true, true, d),
                                Err(_) => set(true, false, left.get_untracked().1),
                            })/>
                    </div>
                </Show>
            </div>
        </section>
    }
}
