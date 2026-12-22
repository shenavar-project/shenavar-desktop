//! Settings, after the artboard: four tabs in the toolbar (account and sync, calculation and
//! remote days, notifications and sound, look and start), each with a line saying what is set,
//! on/off settings as switches.

use domain::{Date, Weekday};
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::components::A;
use leptos_router::hooks::use_navigate;
use text::settings as words;

use crate::app::{CertSwitch, Toolbar, ctx, saved_theme, set_theme, sync_now};
use crate::fields::{Choice, ClockInput, NumberInput, Select, Switch};
use crate::noted::parse_clock;
use crate::{api, format, report};

#[component]
pub fn Settings() -> impl IntoView {
    let c = ctx();
    let theme = RwSignal::new(saved_theme());
    let navigate = use_navigate();

    let logout = move |_| {
        let navigate = navigate.clone();
        spawn_local(async move {
            // Show the logged-out status at once: a refetch would show the old one meanwhile.
            if let Ok(s) = api::logout().await {
                c.status.set(Some(Ok(s)));
            }
            c.refresh();
            navigate("/setup", Default::default());
        });
    };

    let account = move || {
        match c.status.get() {
        Some(Ok(s)) => view! {
            <div class="grp">
                <div class="row"><span class="k">{words::account::SYSTEM}</span><span class="ltr">{s.base_url.clone()}</span></div>
                <div class="row"><span class="k">{words::account::USER}</span><span><span class="ltr">{s.username.clone().unwrap_or_default()}</span>{s.full_name.clone().map(|n| format!(" · {n}"))}</span></div>
                {s.logged_in.then(|| view! {
                    <div class="row">
                        <span class="k">{words::account::PHONE}</span>
                        <span class="acts" style="align-items: center">
                            <span class="sub">{words::account::PHONE_NOTE}</span>
                            <button class="btn" type="button" on:click=move |_| crate::pair::open()>{words::account::PHONE_BUTTON}</button>
                        </span>
                    </div>
                })}
                <div class="row">
                    <span class="st" style="color: var(--label)">
                        <span class=if s.logged_in { "dot approved" } else { "dot missing" }></span>
                        {if s.logged_in { words::account::CONNECTED } else { words::account::SIGNED_OUT }}
                    </span>
                    <span class="acts">
                        <A href="/setup" attr:class="btn">{words::account::CHANGE}</A>
                        {s.username.is_some().then(|| view! {
                            <button class="btn" type="button" on:click=logout.clone()
                                title=words::account::SIGN_OUT_NOTE>
                                {words::account::SIGN_OUT}
                            </button>
                        })}
                    </span>
                </div>
                <div class="row">
                    <span class="k">{match s.last_sync {
                        Some(t) => words::sync::last(format::ago((js_sys::Date::now() / 1000.0) as i64 - t)),
                        None => words::sync::NEVER.into(),
                    }}</span>
                    <button class="btn" type="button" disabled=move || c.syncing.get() on:click=move |_| sync_now()>
                        {move || if c.syncing.get() { words::sync::RUNNING } else { words::sync::BUTTON }}
                    </button>
                </div>
                {s.last_error.clone().map(|e| view! {
                    <div class="row"><span class="diff">{words::sync::LAST_ERROR}</span><span class="ltr" style="font-size: 12px">{e}</span></div>
                })}
                <div class="row"><span class="k">{words::sync::NOW}</span><span>{format!("{} · {}", format::long_date(s.today.jalali(), s.today.weekday()), format::clock(s.now))}</span></div>
                <div class="row">
                    <span class="k">{words::sync::VERSION}</span>
                    <span class="acts" style="align-items: center">
                        <span class="ltr">{format!("{} · dto {}", s.app_version, s.version)}</span>
                        <A href="/changes" attr:class="btn">{words::sync::CHANGES}</A>
                    </span>
                </div>
            </div>
        }.into_any(),
        Some(Err(e)) => view! { <div class="banner">{api::error_text(&e)}</div> }.into_any(),
        None => view! { <p class="sub">{text::calendar::state::LOADING}</p> }.into_any(),
    }
    };

    let notifications = move || matches!(c.status.get(), Some(Ok(s)) if s.notifications);
    let set_notifications = move |on: bool| {
        spawn_local(async move {
            if let Ok(s) = api::set_notifications(on).await {
                c.status.set(Some(Ok(s)));
            }
        });
    };

    let start_day = move || match c.status.get() {
        Some(Ok(s)) => s.period_start_day,
        _ => 1,
    };
    let period_error = RwSignal::new(None::<String>);
    // «روز دیگر» is open while a day other than the two usual ones is saved, or once it is picked.
    let custom_open = RwSignal::new(false);
    let custom = move || custom_open.get() || !matches!(start_day(), 1 | 21);
    let day_text = RwSignal::new(String::new());
    Effect::new(move |_| day_text.set(format::num(start_day())));
    let set_start = move |day: u8| {
        spawn_local(async move {
            match api::set_period_start_day(day).await {
                Ok(s) => {
                    period_error.set(None);
                    c.status.set(Some(Ok(s)));
                    c.refresh();
                }
                Err(e) => period_error.set(Some(api::error_text(&e))),
            }
        });
    };

    // The custom day, saved when the field is left or Enter is pressed.
    let save_day = move || {
        let typed = format::latin(&day_text.get_untracked());
        match typed.parse::<u8>() {
            Ok(d) if (1..=domain::MAX_PERIOD_START).contains(&d) => {
                period_error.set(None);
                if d == start_day() {
                    day_text.set(format::num(d));
                } else {
                    set_start(d);
                }
            }
            _ => {
                period_error.set(Some(
                    words::period::BadDay {
                        from: format::num(1),
                        until: format::num(domain::MAX_PERIOD_START),
                    }
                    .to_string(),
                ));
                day_text.set(format::num(start_day()));
            }
        }
    };

    let before = move || match c.status.get() {
        Some(Ok(s)) => s.notify_before_minutes,
        _ => 0,
    };
    let sync_failure = move || matches!(c.status.get(), Some(Ok(s)) if s.notify_sync_failure);
    let birthdays_on = move || matches!(c.status.get(), Some(Ok(s)) if s.notify_birthdays);
    let set_birthdays = move |on: bool| {
        spawn_local(async move {
            if let Ok(s) = api::set_notify_birthdays(on).await {
                c.status.set(Some(Ok(s)));
            }
        });
    };
    let days_before = move || match c.status.get() {
        Some(Ok(s)) => s.birthday_days_before,
        _ => 7,
    };
    let own_on = move || matches!(c.status.get(), Some(Ok(s)) if s.notify_own_birthday);
    let popup_on = move || matches!(c.status.get(), Some(Ok(s)) if s.birthday_popup);
    let set_popup = move |on: bool| {
        spawn_local(async move {
            if let Ok(s) = api::set_birthday_popup(on).await {
                c.status.set(Some(Ok(s)));
            }
        });
    };
    let set_birthday_options = move |days: u32, own: bool| {
        spawn_local(async move {
            if let Ok(s) = api::set_birthday_options(days, own).await {
                c.status.set(Some(Ok(s)));
            }
        });
    };

    // The women's day off: whether it applies, and its reminder near the period's end.
    let women_on = move || matches!(c.status.get(), Some(Ok(s)) if s.women_day);
    let women_notify = move || matches!(c.status.get(), Some(Ok(s)) if s.notify_women_day);
    let women_days = move || match c.status.get() {
        Some(Ok(s)) => s.women_day_remind_days,
        _ => 3,
    };
    let set_women = move |on: bool, notify: bool, days: u32| {
        let was = women_on();
        let lotus = c.lotus;
        spawn_local(async move {
            if let Ok(s) = api::set_women_day(on, notify, days).await {
                c.status.set(Some(Ok(s)));
                // Just turned on: the lotus says hello, and offers the app's colors.
                if on && !was {
                    crate::lotus::welcome(lotus, notify);
                }
            }
        });
    };

    // The clock's time zone: the computer's, Tehran's, or another UTC offset.
    let offset = move || match c.status.get() {
        Some(Ok(s)) => s.utc_offset_minutes,
        _ => None,
    };
    let offset_open = RwSignal::new(false);
    let offset_text = RwSignal::new(String::new());
    let offset_error = RwSignal::new(None::<String>);
    let set_offset = move |m: Option<i32>| {
        offset_error.set(None);
        spawn_local(async move {
            match api::set_utc_offset(m).await {
                Ok(s) => {
                    c.status.set(Some(Ok(s)));
                }
                Err(e) => offset_error.set(Some(api::error_text(&e))),
            }
        });
    };
    let save_offset = move || {
        let t = format::latin(&offset_text.get_untracked()).replace(['−', '–'], "-");
        let t = t.trim();
        let (sign, rest) = match t.strip_prefix('-') {
            Some(r) => (-1, r),
            None => (1, t.strip_prefix('+').unwrap_or(t)),
        };
        let parsed = rest.split_once(':').map_or_else(
            || rest.parse::<i32>().ok().map(|h| h * 60),
            |(h, m)| Some(h.parse::<i32>().ok()? * 60 + m.parse::<i32>().ok()?),
        );
        match parsed {
            Some(m) => set_offset(Some(sign * m)),
            None => offset_error.set(Some(words::time::BAD_OFFSET.into())),
        }
    };

    // End the user's session elsewhere when this one signs in (the new system allows one per
    // user), instead of stopping to ask. On unless switched off.
    let close_other = move || matches!(c.status.get(), Some(Ok(s)) if s.close_other_session);
    let set_close_other = move |on: bool| {
        spawn_local(async move {
            if let Ok(s) = api::set_close_other_session(on).await {
                c.status.set(Some(Ok(s)));
            }
        });
    };

    // How a remote day goes to the new system: its entry and exit, or one mission («دورکاری»).
    // Only where the system files missions; the send dialog's switch starts from it.
    let can_mission = move || matches!(c.status.get(), Some(Ok(s)) if s.can_mission);
    let as_mission = move || matches!(c.status.get(), Some(Ok(s)) if s.remote_as_mission);
    let set_as_mission = move |on: bool| {
        spawn_local(async move {
            if let Ok(s) = api::set_remote_as_mission(on).await {
                c.status.set(Some(Ok(s)));
            }
        });
    };

    // The «علت درخواست» put on every manual punch request: the new system refuses a request
    // without one. The field takes the saved value when it changes, not on every status update,
    // so a sync doesn't wipe what is being typed.
    let reason_text = RwSignal::new(String::new());
    let reason_seen = RwSignal::new(None::<String>);
    Effect::new(move |_| {
        if let Some(Ok(s)) = c.status.get()
            && reason_seen.get_untracked().as_deref() != Some(s.request_reason.as_str())
        {
            reason_seen.set(Some(s.request_reason.clone()));
            reason_text.set(s.request_reason.clone());
        }
    });
    let reason_error = RwSignal::new(None::<String>);
    let reason_saved = RwSignal::new(false);
    let save_reason = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let text = reason_text.get_untracked();
        spawn_local(async move {
            match api::set_request_reason(&text).await {
                Ok(s) => {
                    reason_error.set(None);
                    reason_saved.set(true);
                    c.status.set(Some(Ok(s)));
                }
                Err(e) => {
                    reason_saved.set(false);
                    reason_error.set(Some(api::error_text(&e)));
                }
            }
        });
    };

    // «ثبت سریع»'s entry and exit for a day with no times.
    let quick_entry = RwSignal::new(String::new());
    let quick_exit = RwSignal::new(String::new());
    Effect::new(move |_| {
        if let Some(Ok(s)) = c.status.get() {
            quick_entry.set(format::clock(s.quick_entry));
            quick_exit.set(format::clock(s.quick_exit));
        }
    });
    let quick_error = RwSignal::new(None::<String>);
    let quick_saved = RwSignal::new(false);
    let save_quick = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let (Some(a), Some(d)) = (
            parse_clock(&quick_entry.get_untracked()),
            parse_clock(&quick_exit.get_untracked()),
        ) else {
            quick_error.set(Some(words::quick::BAD_TIME.into()));
            return;
        };
        spawn_local(async move {
            match api::set_quick_times(a, d).await {
                Ok(s) => {
                    quick_error.set(None);
                    quick_saved.set(true);
                    c.status.set(Some(Ok(s)));
                }
                Err(_) => {
                    let (core_start, core_end) = match c.status.get_untracked() {
                        Some(Ok(dto::StatusDto {
                            policy: Some(p), ..
                        })) => (p.core_start, p.core_end),
                        _ => (domain::Minutes::hm(10, 0), domain::Minutes::hm(16, 0)),
                    };
                    quick_error.set(Some(
                        words::quick::BadRange {
                            core_start: format::clock(core_start),
                            core_end: format::clock(core_end),
                        }
                        .to_string(),
                    ));
                }
            }
        });
    };
    let sound_on = move || matches!(c.status.get(), Some(Ok(s)) if s.notify_sound);
    let decisions_on = move || matches!(c.status.get(), Some(Ok(s)) if s.notify_decisions);
    let set_decisions = move |on: bool| {
        spawn_local(async move {
            if let Ok(s) = api::set_notify_decisions(on).await {
                c.status.set(Some(Ok(s)));
            }
        });
    };
    let set_sound = move |on: bool| {
        spawn_local(async move {
            if let Ok(s) = api::set_notify_sound(on).await {
                c.status.set(Some(Ok(s)));
            }
        });
    };
    let set_options = move |before: u32, sync_failure: bool| {
        spawn_local(async move {
            if let Ok(s) = api::set_notify_options(before, sync_failure).await {
                c.status.set(Some(Ok(s)));
            }
        });
    };

    let startup = LocalResource::new(api::startup);
    let startup_error = RwSignal::new(None::<String>);
    let set_startup = move |at_login: bool, hidden: bool| {
        spawn_local(async move {
            match api::set_startup(at_login, hidden).await {
                Ok(v) => {
                    startup_error.set(None);
                    startup.set(Some(Ok(v)));
                }
                Err(e) => startup_error.set(Some(api::error_text(&e))),
            }
        });
    };
    let set_close = move |on: bool| {
        spawn_local(async move {
            match api::set_close_to_tray(on).await {
                Ok(v) => {
                    startup_error.set(None);
                    startup.set(Some(Ok(v)));
                }
                Err(e) => startup_error.set(Some(api::error_text(&e))),
            }
        });
    };
    // Who draws the title bar: applied to the window at once, and before it opens from now on.
    let set_bar = move |ours: bool| {
        spawn_local(async move {
            match api::set_title_bar(ours).await {
                Ok(v) => {
                    startup_error.set(None);
                    crate::titlebar::remember(c.own_bar, v.own_title_bar);
                    startup.set(Some(Ok(v)));
                }
                Err(e) => startup_error.set(Some(api::error_text(&e))),
            }
        });
    };
    let startup_rows = move || {
        match startup.get() {
        Some(Ok(st)) => view! {
            <div class="row">
                <span style="display: flex; flex-direction: column; gap: 2px">
                    <span>{words::window::TITLE_BAR}</span>
                    <span class="sub" style="font-size: 12px">{words::window::TITLE_BAR_NOTE}</span>
                </span>
                <span class="seg" role="group" aria-label=words::window::TITLE_BAR>
                    <button type="button" aria-pressed=(!st.own_title_bar).to_string()
                        on:click=move |_| set_bar(false)>{words::window::TITLE_BAR_SYSTEM}</button>
                    <button type="button" aria-pressed=st.own_title_bar.to_string()
                        on:click=move |_| set_bar(true)>{words::window::TITLE_BAR_OURS}</button>
                </span>
            </div>
            <div class="row">
                <span style="display: flex; flex-direction: column; gap: 2px">
                    <span>{words::window::ON_CLOSE}</span>
                    <span class="sub" style="font-size: 12px">{if st.tray {
                        words::window::ON_CLOSE_NOTE
                    } else {
                        words::window::NO_TRAY_CLOSE
                    }}</span>
                </span>
                <span class="seg" role="group" aria-label=words::window::ON_CLOSE>
                    <button type="button" aria-pressed=(st.tray && st.close_to_tray).to_string() disabled=!st.tray
                        on:click=move |_| set_close(true)>{words::window::KEEP_IN_TRAY}</button>
                    <button type="button" aria-pressed=(!st.tray || !st.close_to_tray).to_string()
                        disabled=!st.tray on:click=move |_| set_close(false)>{words::window::QUIT}</button>
                </span>
            </div>
            <div class="row">
                <span style="display: flex; flex-direction: column; gap: 2px">
                    <span>{words::window::AUTOSTART}</span>
                    <span class="sub" style="font-size: 12px">{words::window::AUTOSTART_NOTE}</span>
                </span>
                <Switch on=st.at_login label=words::window::AUTOSTART
                    set=move |on: bool| set_startup(on, st.hidden)/>
            </div>
            {st.at_login.then(|| view! {
                <div class="row">
                    <span style="display: flex; flex-direction: column; gap: 2px">
                        <span>{words::window::ON_AUTOSTART}</span>
                        <span class="sub" style="font-size: 12px">{if st.tray {
                            words::window::ON_AUTOSTART_NOTE
                        } else {
                            words::window::NO_TRAY_OPEN
                        }}</span>
                    </span>
                    <span class="seg" role="group" aria-label=words::window::ON_AUTOSTART>
                        <button type="button" aria-pressed=(!st.hidden).to_string()
                            on:click=move |_| set_startup(true, false)>{words::window::OPEN_WINDOW}</button>
                        <button type="button" aria-pressed=st.hidden.to_string() disabled=!st.tray
                            on:click=move |_| set_startup(true, true)>{words::window::STAY_IN_TRAY}</button>
                    </span>
                </div>
            })}
        }.into_any(),
        Some(Err(e)) => view! { <div class="row"><span class="diff">{api::error_text(&e)}</span></div> }.into_any(),
        None => ().into_any(),
    }
    };

    // Remote days: the weekdays, one-off dates, and the reminder to enter them in the system.
    let remote = move || match c.status.get() {
        Some(Ok(s)) => (s.remote_weekdays, s.remote_dates, s.notify_remote),
        _ => (vec![], vec![], true),
    };
    let remote_error = RwSignal::new(None::<String>);
    let save_remote = move |weekdays: Vec<Weekday>, dates: Vec<Date>, remind: bool| {
        spawn_local(async move {
            match api::set_remote(&weekdays, &dates, remind).await {
                Ok(s) => {
                    remote_error.set(None);
                    c.status.set(Some(Ok(s)));
                    c.refresh();
                }
                Err(e) => remote_error.set(Some(api::error_text(&e))),
            }
        });
    };
    let toggle_weekday = move |day: Weekday| {
        let (mut days, dates, remind) = remote();
        if days.contains(&day) {
            days.retain(|d| *d != day);
        } else {
            days.push(day);
        }
        save_remote(days, dates, remind);
    };
    let new_date = RwSignal::new(String::new());
    let add_date = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let Some(date) = format::parse_jalali(&new_date.get_untracked()) else {
            remote_error.set(Some(text::requests::problem::DATE.into()));
            return;
        };
        let (days, mut dates, remind) = remote();
        dates.push(date);
        new_date.set(String::new());
        save_remote(days, dates, remind);
    };
    let remote_rows = move || {
        let (days, dates, remind) = remote();
        let weekday_btns = [
            Weekday::Saturday,
            Weekday::Sunday,
            Weekday::Monday,
            Weekday::Tuesday,
            Weekday::Wednesday,
        ]
        .into_iter()
        .map(|d| {
            view! {
                <button type="button" aria-pressed=days.contains(&d).to_string()
                    on:click=move |_| toggle_weekday(d)>{format::weekday_name(d)}</button>
            }
        })
        .collect_view();
        let date_rows = dates
            .iter()
            .map(|&d| {
                let rest: Vec<Date> = dates.iter().copied().filter(|x| *x != d).collect();
                let days = days.clone();
                view! {
                    <div class="row">
                        <span>{format::long_date(d.jalali(), d.weekday())}</span>
                        <button class="btn sm danger" type="button"
                            on:click=move |_| save_remote(days.clone(), rest.clone(), remind)>{text::day::inputs::WITHDRAW}</button>
                    </div>
                }
            })
            .collect_view();
        let (days2, dates2) = (days.clone(), dates.clone());
        let (days3, dates3) = (days.clone(), dates.clone());
        view! {
            <div class="row">
                <Label text=words::telework::WEEKLY hint=words::telework::WEEKLY_NOTE/>
                <span class="seg" role="group" aria-label=words::telework::WEEKLY_LABEL>{weekday_btns}</span>
            </div>
            {date_rows}
            <form class="row" on:submit=add_date>
                <label for="remote-date">{words::telework::ONE_MORE}</label>
                <span class="acts">
                    <crate::fields::DateInput id="remote-date" value=new_date placeholder=text::requests::form::DATE_EXAMPLE/>
                    <button class="btn" type="submit">{words::telework::ADD}</button>
                </span>
            </form>
            <div class="row">
                <span style="display: flex; flex-direction: column; gap: 2px">
                    <span>{words::telework::REMINDER}</span>
                    <span class="sub" style="font-size: 12px">{words::telework::REMINDER_NOTE}</span>
                </span>
                <Switch on=remind label=words::telework::REMINDER_LABEL
                    set=move |on: bool| if on { save_remote(days2.clone(), dates2.clone(), true) } else { save_remote(days3.clone(), dates3.clone(), false) }/>
            </div>
        }
    };

    let theme_btn = move |value: &'static str, label: &'static str| {
        view! {
            <button type="button" aria-pressed=move || (theme.get() == value).to_string()
                on:click=move |_| { set_theme(value); theme.set(value.into()); }>{label}</button>
        }
    };

    let volume = move || match c.status.get() {
        Some(Ok(s)) => s.sound_volume,
        _ => 100,
    };
    let set_volume = move |percent: u8| {
        spawn_local(async move {
            if let Ok(s) = api::set_sound_volume(percent).await {
                c.status.set(Some(Ok(s)));
                let _ = api::play_sound().await;
            }
        });
    };
    let poll = move || match c.status.get() {
        Some(Ok(s)) => s.poll_minutes,
        _ => 15,
    };
    let set_poll = move |m: u32| {
        spawn_local(async move {
            if let Ok(s) = api::set_poll_minutes(m).await {
                c.status.set(Some(Ok(s)));
            }
        });
    };

    let tab = RwSignal::new(Tab::saved());
    let tab_btn = move |t: Tab| {
        view! {
            <button class="tbb" type="button" role="tab" aria-selected=move || (tab.get() == t).to_string()
                aria-pressed=move || (tab.get() == t).to_string()
                class:has-dot=move || t == Tab::Account && crate::update::waiting(c.updates)
                on:click=move |_| { tab.set(t); t.save(); }>
                {t.label()}
                {move || (t == Tab::Account && crate::update::waiting(c.updates)).then(|| view! {
                    <span class="tbb-dot" title=words::headline::NEW_VERSION></span>
                })}
            </button>
        }
    };

    // What each tab has set, in a line and a half (the artboard's headline per tab).
    let headline = move || {
        let Some(Ok(s)) = c.status.get() else {
            return (String::new(), String::new());
        };
        match tab.get() {
            Tab::Account => {
                let head = if !s.logged_in {
                    words::headline::SIGNED_OUT.to_string()
                } else if crate::send::is_local(&s.base_url) {
                    words::headline::TEST_SERVER.to_string()
                } else {
                    words::headline::CONNECTED.to_string()
                };
                (
                    head,
                    words::headline::every_minutes(format::num(s.poll_minutes)),
                )
            }
            Tab::Calculation => {
                let head = match s.period_start_day {
                    1 => words::headline::PERIOD_MONTH.to_string(),
                    21 => words::headline::PERIOD_SYSTEM.to_string(),
                    d => words::headline::period_from(format::num(d)),
                };
                let days: Vec<&str> = s
                    .remote_weekdays
                    .iter()
                    .map(|d| format::weekday_name(*d))
                    .collect();
                let remote = match (days.is_empty(), s.remote_dates.len()) {
                    (true, 0) => words::headline::NO_TELEWORK.to_string(),
                    (false, 0) => words::headline::telework(days.join(text::common::LIST_AND)),
                    (true, n) => words::headline::telework_once(format::num(n)),
                    (false, n) => words::headline::TeleworkBoth {
                        days: days.join(text::common::LIST_AND),
                        n: format::num(n),
                    }
                    .to_string(),
                };
                (
                    head,
                    words::headline::Quick {
                        telework: remote,
                        entry: format::clock(s.quick_entry),
                        exit: format::clock(s.quick_exit),
                    }
                    .to_string(),
                )
            }
            Tab::Notifications => {
                let head = if s.notifications {
                    if s.notify_sound {
                        words::headline::sound(crate::look::sound_name(&s.sound))
                    } else {
                        words::headline::SILENT.to_string()
                    }
                } else {
                    words::headline::LEAVE_OFF.to_string()
                };
                let before = if s.notify_before_minutes > 0 && s.notifications {
                    words::headline::before(format::num(s.notify_before_minutes))
                } else {
                    String::new()
                };
                let bday = if s.notify_birthdays && s.birthday_days_before > 0 {
                    words::headline::birthdays_ahead(format::num(s.birthday_days_before))
                } else if s.notify_birthdays {
                    words::headline::BIRTHDAYS_SAME_DAY.to_string()
                } else {
                    String::new()
                };
                (head, format!("{before}{bday}"))
            }
            Tab::Rules => match s.policy {
                Some(p) => {
                    let window = if (p.count_from, p.count_until)
                        == (domain::Minutes::ZERO, domain::Minutes::hm(24, 0))
                    {
                        words::headline::ANY_HOUR.to_string()
                    } else {
                        words::headline::Window {
                            from: format::clock(p.count_from),
                            until: format::clock(p.count_until),
                        }
                        .to_string()
                    };
                    (
                        words::headline::Rules {
                            required: format::span(p.required),
                            window,
                        }
                        .to_string(),
                        words::headline::RULES_NOTE.into(),
                    )
                }
                None => (String::new(), String::new()),
            },
            Tab::Experimental => {
                let n = c.exp.get().count();
                if n == 0 {
                    (
                        words::headline::NO_EXPERIMENTS.into(),
                        words::headline::NO_EXPERIMENTS_NOTE.into(),
                    )
                } else {
                    (
                        words::headline::experiments(format::num(n as usize)),
                        words::headline::EXPERIMENTS_NOTE.into(),
                    )
                }
            }
            Tab::App => match startup.get() {
                Some(Ok(st)) if st.at_login && st.hidden => (
                    words::headline::START_SILENT.into(),
                    words::headline::START_SILENT_NOTE.into(),
                ),
                Some(Ok(st)) if st.at_login => (
                    words::headline::START_OPEN.into(),
                    words::headline::START_OPEN_NOTE.into(),
                ),
                _ => (
                    words::headline::START_BY_HAND.into(),
                    words::headline::START_BY_HAND_NOTE.into(),
                ),
            },
        }
    };

    let account_tab = move || {
        view! {
            <section>
                <div class="cap">{words::tab::ACCOUNT_SHORT}</div>
                {account}
            </section>
            <section>
                <div class="cap">{words::sync::UPDATE}</div>
                <div class="grp"><crate::update::UpdateRows/></div>
            </section>
            <section>
                <div class="cap">{words::sync::BUTTON}</div>
                <div class="grp">
                    <div class="row">
                        <Label text=words::sync::AUTO hint=words::sync::AUTO_NOTE/>
                        <Select id="poll-minutes" label=words::sync::EVERY width="160px"
                            options=choices(&[5, 10, 15, 30, 60], |m| words::sync::every_minutes(format::num(m)))
                            value=Signal::derive(move || poll().to_string())
                            on_change=Callback::new(move |v: String| { if let Ok(m) = v.parse::<u32>() { set_poll(m) } })/>
                    </div>
                    <div class="row">
                        <Label text=words::sync::OTHER_SESSION hint=words::sync::OTHER_SESSION_NOTE/>
                        <Switch on=Signal::derive(close_other) label=words::sync::OTHER_SESSION set=set_close_other/>
                    </div>
                    <CertSwitch/>
                </div>
            </section>
            <section>
                <div class="cap">{words::sync::REPORT}</div>
                <div class="grp">
                    <div class="row" style="align-items: flex-start; padding-top: 12px; padding-bottom: 12px">
                        <Label text=words::sync::REPORT hint=words::sync::REPORT_NOTE/>
                        <button class="btn pri" type="button" disabled=move || c.capturing.get() on:click=move |_| report::open()>
                            {words::sync::REPORT_BUTTON}
                        </button>
                    </div>
                </div>
            </section>
        }
    };

    let calc_tab = move || {
        view! {
            <section>
                <div class="cap">{text::common::period::WORD_PERIOD}</div>
                <div class="grp">
                    <div class="row">
                        <Label text=words::period::START hint=words::period::NOTE/>
                        <span class="seg wrap" role="group" aria-label=words::period::START>
                            <button type="button" aria-pressed=move || (!custom() && start_day() == 1).to_string()
                                on:click=move |_| { custom_open.set(false); period_error.set(None); set_start(1); }>
                                {words::period::MONTH}
                            </button>
                            <button type="button" aria-pressed=move || (!custom() && start_day() == 21).to_string()
                                on:click=move |_| { custom_open.set(false); period_error.set(None); set_start(21); }>
                                {words::period::SYSTEM}
                            </button>
                            <button type="button" aria-pressed=move || custom().to_string()
                                on:click=move |_| custom_open.set(true)>
                                {words::period::OTHER}
                            </button>
                        </span>
                    </div>
                    {move || custom().then(|| view! {
                        <div class="row">
                            <label class="lbl" for="period-day">
                                <span>{words::period::START_DAY}</span>
                                <span class="hint">{move || match start_day() {
                                    1 => words::period::WHOLE_MONTH.to_string(),
                                    d => words::period::FromTo { from: format::num(d), until: format::num(d - 1) }.to_string(),
                                }}</span>
                            </label>
                            <NumberInput id="period-day" value=day_text maxlength=2
                                on_change=Callback::new(move |()| save_day())/>
                        </div>
                    })}
                    {move || period_error.get().map(|e| view! { <div class="row"><span class="diff">{e}</span></div> })}
                </div>
            </section>
            <section>
                <div class="cap">{text::calendar::toolbar::QUICK}</div>
                <form class="grp" on:submit=save_quick>
                    <div class="row">
                        <Label text=words::quick::TITLE hint=words::quick::NOTE/>
                        <span class="acts">
                            <label class="sfield" for="quick-entry"><span class="sub">{text::calendar::table::column::ENTRY}</span><ClockInput id="quick-entry" value=quick_entry placeholder=words::quick::ENTRY_EXAMPLE/></label>
                            <label class="sfield" for="quick-exit"><span class="sub">{text::calendar::table::column::EXIT}</span><ClockInput id="quick-exit" value=quick_exit placeholder=text::requests::form::END_EXAMPLE/></label>
                            <button class="btn" type="submit">{text::fields::SAVE}</button>
                        </span>
                    </div>
                    {move || quick_error.get().map(|e| view! { <div class="row"><span class="diff">{e}</span></div> })}
                    {move || (quick_saved.get() && quick_error.get().is_none()).then(|| view! { <div class="row saved-row"><span class="st"><span class="dot approved"></span>{words::quick::SAVED}</span></div> })}
                </form>
            </section>
            <section>
                <div class="cap">{words::request::TITLE}</div>
                <form class="grp" on:submit=save_reason>
                    <div class="row">
                        <Label text=words::request::REASON hint=words::request::REASON_NOTE/>
                        <span class="acts">
                            <input id="request-reason" class="input" type="text" maxlength="100" autocomplete="off"
                                aria-label=words::request::REASON style="width: 220px"
                                prop:value=move || reason_text.get()
                                on:input=move |e| {
                                    reason_text.set(event_target_value(&e));
                                    reason_saved.set(false);
                                }/>
                            <button class="btn" type="submit">{text::fields::SAVE}</button>
                        </span>
                    </div>
                    {move || reason_error.get().map(|e| view! { <div class="row"><span class="diff">{e}</span></div> })}
                    {move || (reason_saved.get() && reason_error.get().is_none()).then(|| view! { <div class="row saved-row"><span class="st"><span class="dot approved"></span>{words::quick::SAVED}</span></div> })}
                </form>
            </section>
            <section>
                <div class="cap">{text::common::whole_day::WOMEN}</div>
                <div class="grp">
                    <div class="row">
                        <Label text=words::women_day::HAVE hint=words::women_day::HAVE_NOTE/>
                        <Switch on=Signal::derive(women_on) label=text::common::whole_day::WOMEN set=move |on: bool| set_women(on, women_notify(), women_days())/>
                    </div>
                </div>
            </section>
            <section>
                <div class="cap">{text::calendar::legend::TELEWORK}</div>
                <div class="grp">
                    {remote_rows}
                    <Show when=can_mission>
                        <div class="row mission-row">
                            <Label text=words::telework::SEND_AS hint=words::telework::SEND_AS_NOTE/>
                            <span class="seg fixed" role="group" aria-label=words::telework::SEND_AS>
                                <button type="button" aria-pressed=move || (!as_mission()).to_string()
                                    on:click=move |_| set_as_mission(false)>{words::telework::AS_PUNCHES}</button>
                                <button type="button" aria-pressed=move || as_mission().to_string()
                                    on:click=move |_| set_as_mission(true)>{words::telework::AS_MISSION}</button>
                            </span>
                        </div>
                    </Show>
                    {move || remote_error.get().map(|e| view! { <div class="row"><span class="diff">{e}</span></div> })}
                </div>
            </section>
            <p class="sub" style="margin: 0 4px; font-size: 12px">{words::telework::RULES_ELSEWHERE}</p>
        }
    };

    let quiet_on = move || matches!(c.status.get(), Some(Ok(s)) if s.do_not_disturb);
    let notify_tab = move || {
        view! {
            <section>
                <div class="cap">{words::alerts::DO_NOT_DISTURB}</div>
                <div class="grp">
                    <div class="row">
                        <Label text=words::alerts::DO_NOT_DISTURB hint=words::alerts::DO_NOT_DISTURB_NOTE/>
                        <Switch on=Signal::derive(quiet_on) label=words::alerts::DO_NOT_DISTURB set=move |on| crate::profile::set_do_not_disturb(c, on)/>
                    </div>
                </div>
            </section>
            <section>
                <div class="cap">{words::alerts::LEAVE}</div>
                <div class="grp">
                    <div class="row">
                        <Label text=words::alerts::LEAVE_LABEL hint=words::alerts::LEAVE_NOTE/>
                        <Switch on=Signal::derive(notifications) label=words::alerts::LEAVE_LABEL set=set_notifications/>
                    </div>
                    <div class="row">
                        <Label text=words::alerts::BEFORE hint=words::alerts::BEFORE_NOTE/>
                        <Select id="notify-before" label=words::alerts::BEFORE_LABEL width="140px"
                            options=choices(&[0, 5, 10, 15, 30, 60], |m| if m == 0 { words::alerts::OFF.to_string() } else { words::alerts::minutes_before(format::num(m)) })
                            value=Signal::derive(move || before().to_string())
                            on_change=Callback::new(move |v: String| { if let Ok(m) = v.parse::<u32>() { set_options(m, sync_failure()) } })/>
                    </div>
                </div>
            </section>
            <section>
                <div class="cap">{words::alerts::BIRTHDAY}</div>
                <div class="grp">
                    <div class="row">
                        <Label text=words::alerts::OWN_BIRTHDAY hint=words::alerts::OWN_BIRTHDAY_NOTE/>
                        <Switch on=Signal::derive(own_on) label=words::alerts::OWN_BIRTHDAY_LABEL set=move |on: bool| set_birthday_options(days_before(), on)/>
                    </div>
                    <div class="row">
                        <Label text=words::alerts::COLLEAGUES hint=words::alerts::COLLEAGUES_NOTE/>
                        <Switch on=Signal::derive(birthdays_on) label=words::alerts::COLLEAGUES_LABEL set=set_birthdays/>
                    </div>
                    <div class="row">
                        <Label text=words::alerts::CARD hint=words::alerts::CARD_NOTE/>
                        <Switch on=Signal::derive(popup_on) label=words::alerts::CARD set=set_popup/>
                    </div>
                    <div class="row">
                        <Label text=words::alerts::AHEAD hint=words::alerts::AHEAD_NOTE/>
                        <Select id="birthday-lead" label=words::alerts::AHEAD_LABEL width="160px"
                            disabled=Signal::derive(move || !birthdays_on())
                            options=choices(&[0, 1, 2, 3, 7, 14], |d| match d {
                                0 => words::alerts::SAME_DAY.to_string(),
                                1 => words::alerts::ONE_DAY.to_string(),
                                7 => words::alerts::ONE_WEEK.to_string(),
                                14 => words::alerts::TWO_WEEKS.to_string(),
                                d => words::alerts::days_before(format::num(d)),
                            })
                            value=Signal::derive(move || days_before().to_string())
                            on_change=Callback::new(move |v: String| { if let Ok(d) = v.parse::<u32>() { set_birthday_options(d, own_on()) } })/>
                    </div>
                </div>
            </section>
            <section class="fold-in" class:shut=move || !women_on()>
                <div class="cap">{text::common::whole_day::WOMEN}</div>
                <div class="grp">
                    <div class="row">
                        <Label text=words::women_day::REMINDER hint=words::women_day::REMINDER_NOTE/>
                        <Switch on=Signal::derive(women_notify) label=words::women_day::REMINDER_LABEL set=move |on: bool| set_women(women_on(), on, women_days())/>
                    </div>
                    <div class="row">
                        <Label text=words::women_day::DAYS_LEFT hint=words::women_day::DAYS_LEFT_NOTE/>
                        <Select id="women-lead" label=words::women_day::DAYS_LEFT_LABEL width="160px"
                            disabled=Signal::derive(move || !women_notify())
                            options=choices(&[0, 1, 2, 3, 5, 7], |d| match d {
                                0 => words::women_day::LAST_DAY.to_string(),
                                1 => words::women_day::ONE_DAY.to_string(),
                                d => words::women_day::n_days(format::num(d)),
                            })
                            value=Signal::derive(move || women_days().to_string())
                            on_change=Callback::new(move |v: String| { if let Ok(d) = v.parse::<u32>() { set_women(women_on(), women_notify(), d) } })/>
                    </div>
                </div>
            </section>
            <section>
                <div class="cap">{words::alerts::REQUESTS}</div>
                <div class="grp">
                    <div class="row">
                        <Label text=words::alerts::DECISIONS hint=words::alerts::DECISIONS_NOTE/>
                        <Switch on=Signal::derive(decisions_on) label=words::alerts::DECISIONS_LABEL set=set_decisions/>
                    </div>
                    <div class="row">
                        <Label text=words::alerts::SYNC_FAILED hint=words::alerts::SYNC_FAILED_NOTE/>
                        <Switch on=Signal::derive(sync_failure) label=words::alerts::SYNC_FAILED_LABEL set=move |on: bool| set_options(before(), on)/>
                    </div>
                </div>
            </section>
            <section>
                <div class="cap">{words::sound::TITLE}</div>
                <div class="grp">
                    <div class="row">
                        <Label text=words::sound::ALERTS hint=words::sound::NOTE/>
                        <span class="acts">
                        {move || c.secret_found.get().then(|| view! {
                            <button class="btn sm seg-in" type="button" on:click=move |_| crate::secret::open()>{words::sound::OTHERS}</button>
                        })}
                        <span class="seg" role="group" aria-label=words::sound::ALERTS>
                            <button type="button" aria-pressed=move || sound_on().to_string()
                                on:click=move |_| set_sound(true)>{move || match c.status.get() {
                                    Some(Ok(s)) => crate::look::sound_name(&s.sound),
                                    _ => words::sound::PUNCH,
                                }}</button>
                            <button type="button" aria-pressed=move || (!sound_on()).to_string()
                                on:click=move |_| set_sound(false)>{words::sound::SILENT}</button>
                        </span>
                        </span>
                    </div>
                    <div class="row">
                        <Label text=words::sound::VOLUME hint=words::sound::VOLUME_NOTE/>
                        <span class="seg" role="group" aria-label=words::sound::VOLUME>
                            {[(40u8, words::sound::LOW), (70, words::sound::MEDIUM), (100, words::sound::HIGH)].into_iter().map(|(v, label)| view! {
                                <button type="button" disabled=move || !sound_on()
                                    aria-pressed=move || (volume() == v).to_string()
                                    on:click=move |_| set_volume(v)>{label}</button>
                            }).collect_view()}
                        </span>
                    </div>
                    <div class="row">
                        <span class="sub">{move || match c.status.get() {
                            Some(Ok(s)) if s.sound != "punch" => words::sound::short(crate::look::sound_name(&s.sound)),
                            _ => words::sound::PUNCH_NOTE.to_string(),
                        }}</span>
                        <button class="btn" type="button" disabled=move || !sound_on()
                            on:click=move |_| { spawn_local(async { let _ = api::play_sound().await; }); }>
                            <svg class="ico" viewBox="0 0 24 24" style="width: 14px; height: 14px" aria-hidden="true"><path d="M8 5v14l11-7z"></path></svg>
                            {words::sound::SAMPLE}
                        </button>
                    </div>
                </div>
            </section>
        }
    };

    // Experimental features: off unless switched on, and each one applies at once.
    let exp_tab = move || {
        view! {
            <section>
                <div class="cap">{words::experiment::TITLE}</div>
                <div class="grp">
                    {exp_row(c, crate::exp::REQUESTS, words::experiment::REQUESTS,
                        words::experiment::REQUESTS_NOTE,
                        |e| e.requests_in_calendar, |e, v| e.requests_in_calendar = v)}
                    {exp_row(c, crate::exp::ISSUES, words::experiment::ISSUES,
                        words::experiment::ISSUES_NOTE,
                        |e| e.issues_in_calendar, |e, v| e.issues_in_calendar = v)}
                    {exp_row(c, crate::exp::EXCEL, words::experiment::EXCEL,
                        words::experiment::EXCEL_NOTE,
                        |e| e.excel_hidden, |e, v| e.excel_hidden = v)}
                </div>
            </section>
            <p class="sub" style="margin: 0 4px; font-size: 12px">
                {words::experiment::NOTE}
            </p>
        }
    };

    let app_tab = move || {
        view! {
            <section>
                <div class="cap">{words::window::SECTION}</div>
                <div class="grp">
                    {startup_rows}
                    {move || startup_error.get().map(|e| view! { <div class="row"><span class="diff">{e}</span></div> })}
                </div>
            </section>
            <section>
                <div class="cap">{words::time::TITLE}</div>
                <div class="grp">
                    <div class="row">
                        <Label text=words::time::ZONE hint=words::time::ZONE_NOTE/>
                        <span class="seg wrap" role="group" aria-label=words::time::ZONE>
                            <button type="button" aria-pressed=move || (offset().is_none() && !offset_open.get()).to_string()
                                on:click=move |_| { offset_open.set(false); set_offset(None); }>{words::time::COMPUTER}</button>
                            <button type="button" aria-pressed=move || (offset() == Some(210) && !offset_open.get()).to_string()
                                on:click=move |_| { offset_open.set(false); set_offset(Some(210)); }>{words::time::TEHRAN}</button>
                            <button type="button" aria-pressed=move || (offset_open.get() || offset().is_some_and(|m| m != 210)).to_string()
                                on:click=move |_| {
                                    offset_text.set(format::utc_offset(offset().unwrap_or(210)));
                                    offset_open.set(true);
                                }>{words::time::OTHER}</button>
                        </span>
                    </div>
                    {move || offset_open.get().then(|| view! {
                        <form class="row fold-row" on:submit=move |e: leptos::ev::SubmitEvent| { e.prevent_default(); save_offset(); }>
                            <label class="lbl" for="utc-offset">
                                <span>{words::time::OFFSET}</span>
                                <span class="hint">{words::time::OFFSET_EXAMPLE}</span>
                            </label>
                            <span class="acts">
                                <input id="utc-offset" class="input ltr clockf" type="text" maxlength="6" autocomplete="off"
                                    prop:value=move || offset_text.get() on:input=move |e| offset_text.set(event_target_value(&e))/>
                                <button class="btn" type="submit">{text::fields::SAVE}</button>
                            </span>
                        </form>
                    })}
                    {move || offset_error.get().map(|e| view! { <div class="row"><span class="diff">{e}</span></div> })}
                    <div class="row">
                        <span class="sub">{words::time::CLOCK}</span>
                        {move || match c.status.get() {
                            Some(Ok(s)) => {
                                // Re-made with each new time, so it fades in.
                                let text = format!("{} · {}", format::clock(s.now), format::long_date(s.today.jalali(), s.today.weekday()));
                                let zone = s.utc_offset_minutes.map_or(words::time::COMPUTER.to_string(), |m| format!("UTC {}", format::utc_offset(m)));
                                view! { <span class="st clock-now"><span class="v">{text}</span><span class="sub">{zone}</span></span> }.into_any()
                            }
                            _ => ().into_any(),
                        }}
                    </div>
                </div>
            </section>
            <section>
                <div class="cap">{words::tab::LOOK_SHORT}</div>
                <div class="grp">
                    <div class="row">
                        <Label text=words::look::SKIN hint=words::look::SKIN_NOTE/>
                        <Select id="skin" label=words::look::SKIN_LABEL width="170px"
                            options=skin_choices()
                            value=Signal::derive(move || c.skin.get())
                            on_preview=Callback::new(|key: String| crate::app::preview_skin(&key))
                            on_change=Callback::new(move |key: String| {
                                if let Some((k, ..)) = crate::app::SKINS.iter().find(|(k, ..)| *k == key) {
                                    crate::app::set_skin(k);
                                    c.skin.set(key);
                                }
                            })/>
                    </div>
                    <div class="row fold-row">
                        <Label text=words::look::THEME hint=words::look::THEME_NOTE/>
                        <span class="seg" role="group" aria-label=words::look::THEME>
                            {theme_btn("auto", words::look::AUTO)}
                            {theme_btn("light", words::look::LIGHT)}
                            {theme_btn("dark", words::look::DARK)}
                        </span>
                    </div>
                    {move || crate::season::skin_moves(&c.skin.get()).then(|| view! {
                        <div class="row fold-row">
                            <Label text=words::look::MOTION hint=words::look::MOTION_NOTE/>
                            <Switch on=c.motion label=words::look::MOTION
                                set=move |on: bool| {
                                    crate::app::set_motion(on);
                                    c.motion.set(on);
                                }/>
                        </div>
                    })}
                </div>
            </section>
        }
    };

    view! {
        <Toolbar title=words::TITLE.into() lead=Box::new(move || view! {
            <span class="tb-tabs" role="tablist" aria-label=words::TABS>
                {Tab::ALL.into_iter().map(tab_btn).collect_view()}
            </span>
        }.into_any())/>
        <div class="body settings">
            <header class="stack" style="gap: 4px">
                <span class="sub">{move || tab.get().label()}</span>
                {move || {
                    // Re-made with the tab, so the line comes in with it.
                    let (head, sub) = headline();
                    view! {
                        <h1 class="lt set-head">{head}</h1>
                        <p class="sub set-sub">{sub}</p>
                    }
                }}
            </header>
            // Every tab is built once and kept; only the chosen one shows.
            <div class="tab-pane" role="tabpanel" hidden=move || tab.get() != Tab::Account>{account_tab()}</div>
            <div class="tab-pane" role="tabpanel" hidden=move || tab.get() != Tab::Calculation>{calc_tab()}</div>
            <div class="tab-pane" role="tabpanel" hidden=move || tab.get() != Tab::Rules>
                <crate::pages::rules::RulesTab/>
            </div>
            <div class="tab-pane" role="tabpanel" hidden=move || tab.get() != Tab::Notifications>{notify_tab()}</div>
            <div class="tab-pane" role="tabpanel" hidden=move || tab.get() != Tab::App>{app_tab()}</div>
            <div class="tab-pane" role="tabpanel" hidden=move || tab.get() != Tab::Experimental>{exp_tab()}</div>
        </div>
    }
}

/// One experimental feature: its name, what it changes, and a switch (`on`/`set` read and write
/// its field of `Ctx::exp`). The title bar's switch also tells the window to decorate itself.
fn exp_row(
    c: crate::app::Ctx,
    key: &'static str,
    label: &'static str,
    hint: &'static str,
    on: fn(&crate::exp::Exp) -> bool,
    set: fn(&mut crate::exp::Exp, bool),
) -> impl IntoView {
    view! {
        <div class="row">
            <Label text=label hint=hint/>
            <Switch on=Signal::derive(move || on(&c.exp.get())) label=label
                set=move |v: bool| {
                    crate::exp::set(key, v);
                    c.exp.update(|e| set(e, v));
                }/>
        </div>
    }
}

/// A setting's name with a line explaining it.
/// The looks, each with its one-line description as the hint.
fn skin_choices() -> Vec<Choice> {
    crate::app::SKINS
        .into_iter()
        .map(|(key, name, line)| Choice::new(key, name).hint(line))
        .collect()
}

/// The rows of a drop-down of whole numbers, each with its label.
fn choices(values: &[u32], label: impl Fn(u32) -> String) -> Vec<Choice> {
    values.iter().map(|&v| Choice::new(v, label(v))).collect()
}

#[component]
fn Label(text: &'static str, hint: &'static str) -> impl IntoView {
    view! {
        <span class="lbl">
            <span>{text}</span>
            <span class="hint">{hint}</span>
        </span>
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Account,
    Calculation,
    Rules,
    Notifications,
    App,
    Experimental,
}

impl Tab {
    const ALL: [Tab; 6] = [
        Tab::Account,
        Tab::Calculation,
        Tab::Rules,
        Tab::Notifications,
        Tab::App,
        Tab::Experimental,
    ];

    fn label(self) -> &'static str {
        match self {
            Tab::Account => words::tab::ACCOUNT,
            Tab::Calculation => words::tab::CALC,
            Tab::Rules => words::tab::RULES,
            Tab::Notifications => words::tab::ALERTS,
            Tab::App => words::tab::LOOK,
            Tab::Experimental => words::tab::EXPERIMENTS,
        }
    }

    fn key(self) -> &'static str {
        match self {
            Tab::Account => "account",
            Tab::Calculation => "calc",
            Tab::Rules => "rules",
            Tab::Notifications => "notify",
            Tab::App => "app",
            Tab::Experimental => "exp",
        }
    }

    /// The tab open last time (this window only; a convenience, so failures are ignored).
    fn saved() -> Tab {
        let key = web_sys::window()
            .and_then(|w| w.local_storage().ok().flatten())
            .and_then(|s| s.get_item("settings-tab").ok().flatten())
            .unwrap_or_default();
        Tab::ALL
            .into_iter()
            .find(|t| t.key() == key)
            .unwrap_or(Tab::Account)
    }

    fn save(self) {
        if let Some(s) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
            let _ = s.set_item("settings-tab", self.key());
        }
    }
}
