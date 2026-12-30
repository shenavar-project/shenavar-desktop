//! The user's card (the name at the foot of the sidebar) and Today's birthday and occasion lines,
//! from the server's profile page («مشخصات فردی», `api::profile`), as of the last sync that read
//! it. The new system adds the job position, phone and e-mail, and names the day's occasions.
//! The avatar carries the presence dot (asked 1405/09/28): green while the system answers, a red «!»
//! when it doesn't, a gray «–» without a network or an account; and a moon with «مزاحم نشو».

use std::time::Duration;
use text::profile as words;

use dto::{ProfileDto, StatusDto};
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::api;
use crate::app::{Ctx, Icon, ctx, fetch};
use crate::fields::Switch;
use crate::fold::Fold;
use crate::format::{self, birthday_text, full_date, num};
use crate::motion::Swap;

/// What the profile's dot says: only whether the system answers. «مزاحم نشو» has a moon of its own
/// ([`quiet`]) and doesn't change it (asked 1405/10/07; the dot used to turn red for it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Presence {
    /// Signed in, and the system answered the last call that went to it.
    Online,
    /// There is a network, but the system didn't answer, or not with what was asked.
    NoAnswer,
    /// The computer has no network, so nothing was asked.
    NoNetwork,
    SignedOut,
    /// Not asked yet (the first seconds of a start): no dot.
    Asking,
}

impl Presence {
    pub fn of(s: &StatusDto, network: bool) -> Self {
        match (s.logged_in, network, s.reachable) {
            (false, ..) => Presence::SignedOut,
            (_, false, _) => Presence::NoNetwork,
            (.., Some(true)) => Presence::Online,
            (.., Some(false)) => Presence::NoAnswer,
            (.., None) => Presence::Asking,
        }
    }

    /// For the tooltip, the line under the name and a screen reader.
    pub fn words(self) -> &'static str {
        match self {
            Presence::Online => words::presence::ANSWERS,
            Presence::NoAnswer => words::presence::NO_ANSWER,
            Presence::NoNetwork => words::presence::NO_NETWORK,
            Presence::SignedOut => words::presence::SIGNED_OUT,
            Presence::Asking => "",
        }
    }

    /// Told apart by shape as well as color: plain, «!», «–».
    fn class(self) -> &'static str {
        match self {
            Presence::Online => "presence on",
            Presence::NoAnswer => "presence bad",
            Presence::NoNetwork | Presence::SignedOut => "presence off",
            Presence::Asking => "presence none",
        }
    }
}

/// «مزاحم نشو», Shenavar's own or the computer's: the moon on the avatar.
pub fn quiet(s: &StatusDto, device_quiet: bool) -> bool {
    s.do_not_disturb || device_quiet
}

/// Under «مزاحم نشو» in the card: whether notifications come, and who holds them back.
fn quiet_note(s: &StatusDto, device_quiet: bool) -> &'static str {
    if s.do_not_disturb {
        words::presence::QUIET_NOTE
    } else if device_quiet {
        words::presence::QUIET_SYSTEM
    } else {
        words::presence::QUIET_OFF
    }
}

/// Whether the computer has a network, as the webview knows it, kept in [`Ctx::network`].
pub fn follow_network(network: RwSignal<bool>) {
    let now = || web_sys::window().is_none_or(|w| w.navigator().on_line());
    network.set(now());
    for name in ["online", "offline"] {
        let on = wasm_bindgen::closure::Closure::<dyn Fn()>::new(move || network.set(now()));
        if let Some(w) = web_sys::window() {
            use wasm_bindgen::JsCast;
            let _ = w.add_event_listener_with_callback(name, on.as_ref().unchecked_ref());
        }
        // As long as the window.
        on.forget();
    }
}

/// The «مزاحم نشو» switch, for the profile card and Settings: the core keeps it, the app holds
/// its notifications back. [`Ctx`] is taken where the component is built: called from a click or a
/// Tauri event, there is no reactive owner to find it.
pub fn set_do_not_disturb(c: Ctx, on: bool) {
    spawn_local(async move {
        if let Ok(s) = api::set_do_not_disturb(on).await {
            c.status.set(Some(Ok(s)));
        }
    });
}

/// Asks whether the system answers (`ping`) and whether the computer's Do Not Disturb is on.
fn check_presence(c: Ctx) {
    spawn_local(async move {
        if let Ok(q) = api::device_quiet().await {
            c.device_quiet.set(q);
        }
        let signed_in = matches!(c.status.get_untracked(), Some(Ok(s)) if s.logged_in);
        if signed_in
            && !c.syncing.get_untracked()
            && let Ok(s) = api::ping().await
        {
            c.status.set(Some(Ok(s)));
        }
    });
}

/// A cake with a candle.
pub const ICON_CAKE: &str = "M4 21h16M5 21v-6.5A2.5 2.5 0 0 1 7.5 12h9a2.5 2.5 0 0 1 2.5 2.5V21M5 16.5c1.4 1 2.8 1 4.2 0s2.8-1 4.2 0 2.8 1 4.2 0M12 12V8.5M12 4.5c.8.9.8 1.8 0 2.2-.8-.4-.8-1.3 0-2.2z";
/// A star: the day's occasion.
const ICON_STAR: &str =
    "M12 3.5l2.6 5.4 5.9.8-4.3 4.1 1 5.8L12 16.8l-5.2 2.8 1-5.8-4.3-4.1 5.9-.8z";

/// Up to two initials, joined by a zero-width non-joiner so they don't connect.
pub fn initials(name: &str) -> String {
    name.split_whitespace()
        .filter_map(|w| w.chars().next())
        .take(2)
        .map(String::from)
        .collect::<Vec<_>>()
        .join("\u{200c}")
}

/// Colleagues the page greets today, without the user (whose own birthday is shown apart).
pub(crate) fn colleagues(p: &ProfileDto) -> Vec<String> {
    p.birthdays_today
        .iter()
        .filter(|n| Some(n.as_str()) != p.full_name.as_deref())
        .cloned()
        .collect()
}

pub(crate) fn mine_today(p: &ProfileDto) -> bool {
    p.days_to_birthday == Some(0)
}

/// The name at the foot of the sidebar; a click opens the card above it.
#[component]
pub fn Who() -> impl IntoView {
    let c = ctx();
    let open = RwSignal::new(false);
    let profile = fetch(api::profile);
    let _esc = window_event_listener(leptos::ev::keydown, move |e| {
        if e.key() == "Escape" && open.get_untracked() {
            open.set(false);
        }
    });
    // A click anywhere else closes it.
    let wrap = NodeRef::<leptos::html::Div>::new();
    let sheet = NodeRef::<leptos::html::Div>::new();
    let _outside = window_event_listener(leptos::ev::pointerdown, move |e| {
        if !open.get_untracked() {
            return;
        }
        let inside = e.target().is_some_and(|t| {
            use wasm_bindgen::JsCast;
            t.dyn_ref::<web_sys::Node>().is_some_and(|n| {
                wrap.get_untracked().is_some_and(|w| w.contains(Some(n)))
                    || sheet.get_untracked().is_some_and(|s| s.contains(Some(n)))
            })
        });
        if !inside {
            open.set(false);
        }
    });
    // Moving to another screen closes it.
    let location = leptos_router::hooks::use_location();
    Effect::new(move |_| {
        location.pathname.track();
        open.set(false);
    });

    let name = move || match c.status.get() {
        Some(Ok(s)) => s
            .full_name
            .clone()
            .or(s.username.clone())
            .unwrap_or_else(|| words::card::GUEST.into()),
        _ => String::new(),
    };
    let state = move || match c.status.get() {
        // What the dot says, in words; while all is well, how fresh the data is.
        Some(Ok(s))
            if !matches!(
                Presence::of(&s, c.network.get()),
                Presence::Online | Presence::Asking
            ) =>
        {
            Presence::of(&s, c.network.get()).words().to_string()
        }
        Some(Ok(s)) => match s.last_sync {
            Some(t) => words::card::synced(format::ago((js_sys::Date::now() / 1000.0) as i64 - t)),
            None => text::common::sync::NEVER.into(),
        },
        _ => String::new(),
    };
    let party = move || matches!(profile.get(), Some(Ok(p)) if mine_today(&p));

    // The dot: a memo, so it is drawn anew (and pops in) only when what it says changes.
    let presence = Memo::new(move |_| match c.status.get() {
        Some(Ok(s)) => Presence::of(&s, c.network.get()),
        _ => Presence::Asking,
    });
    let dot = move || {
        let p = presence.get();
        view! { <i class=p.class() role="img" aria-label=p.words()></i> }
    };
    let hushed = Memo::new(
        move |_| matches!(c.status.get(), Some(Ok(s)) if quiet(&s, c.device_quiet.get())),
    );
    let moon = move || {
        hushed.get().then(|| {
            view! {
                <span class="moon" role="img" aria-label=words::presence::QUIET_ON>
                    <Icon d=crate::icons::MOON/>
                </span>
            }
        })
    };
    // Every five minutes while the window shows, and when it comes back; syncs say so in between.
    // The computer's Do Not Disturb is asked again when the window gets the focus.
    check_presence(c);
    let every = set_interval_with_handle(
        move || {
            let shown = web_sys::window()
                .and_then(|w| w.document())
                .is_some_and(|d| !d.hidden());
            if shown {
                check_presence(c);
            }
        },
        Duration::from_secs(5 * 60),
    );
    on_cleanup(move || {
        if let Ok(h) = every {
            h.clear();
        }
    });
    spawn_local(api::on_event("window-shown", move |_| check_presence(c)));
    let _focus = window_event_listener(leptos::ev::focus, move |_| {
        spawn_local(async move {
            if let Ok(q) = api::device_quiet().await {
                c.device_quiet.set(q);
            }
        });
    });
    let last_sync = move || match c.status.get() {
        Some(Ok(s)) => match s.last_sync {
            Some(t) => {
                words::card::last_sync(format::ago((js_sys::Date::now() / 1000.0) as i64 - t))
            }
            None => text::common::sync::NEVER.into(),
        },
        _ => String::new(),
    };
    let quiet_on = move || matches!(c.status.get(), Some(Ok(s)) if s.do_not_disturb);
    let note = move || match c.status.get() {
        Some(Ok(s)) => quiet_note(&s, c.device_quiet.get()).to_string(),
        _ => String::new(),
    };

    view! {
        <Show when=move || matches!(c.status.get(), Some(Ok(_)))>
            <div class="who-wrap" node_ref=wrap>
                <button type="button" class="who" aria-haspopup="dialog"
                    aria-expanded=move || open.get().to_string()
                    title=move || words::card::title_with(presence.get().words())
                    on:click=move |_| open.update(|o| *o = !*o)>
                    <span class="avatar" class:party=party>{move || initials(&name())}{dot}{moon}</span>
                    <span class="who-t">
                        <span class="n">{name}</span>
                        <span class="s">{state}</span>
                    </span>
                </button>
            </div>
            // Out of the side bar: its glass would keep the card from blurring the page.
            <leptos::portal::Portal>
                <Show when=move || open.get()>
                    <div class="profile glass dialog-glass" role="dialog" aria-label=words::card::TITLE node_ref=sheet>
                        {move || match profile.get() {
                            Some(Ok(p)) => head(&p, name(), presence, hushed).into_any(),
                            _ => ().into_any(),
                        }}
                        <div class="grp">
                            <div class="row pf-line">
                                <span class="pf-mark">{dot}</span>
                                <span class="lbl"><span><Swap value=Signal::derive(move || presence.get().words().to_string())/></span>
                                    <span class="hint">{last_sync}</span></span>
                            </div>
                            <div class="row pf-line" class:on=move || hushed.get()>
                                <span class="pf-mark moon-mark"><Icon d=crate::icons::MOON/></span>
                                <span class="lbl"><span>{text::settings::alerts::DO_NOT_DISTURB}</span>
                                    <span class="hint"><Swap value=Signal::derive(note)/></span></span>
                                <Switch on=Signal::derive(quiet_on) label=text::settings::alerts::DO_NOT_DISTURB set=move |on| set_do_not_disturb(c, on)/>
                            </div>
                        </div>
                        {move || match profile.get() {
                            Some(Ok(p)) => card(p, open).into_any(),
                            Some(Err(e)) => view! { <p class="sub">{api::error_text(&e)}</p> }.into_any(),
                            None => view! { <p class="sub">"…"</p> }.into_any(),
                        }}
                        <p class="pf-src">{state}</p>
                    </div>
                </Show>
            </leptos::portal::Portal>
        </Show>
    }
}

#[cfg(test)]
mod presence_tests {
    use super::*;

    fn status(logged_in: bool, reachable: Option<bool>, dnd: bool) -> StatusDto {
        let mut s: StatusDto = serde_json::from_str(include_str!(
            "../../core/crates/dto/tests/golden/status.json"
        ))
        .expect("the golden status");
        s.logged_in = logged_in;
        s.reachable = reachable;
        s.do_not_disturb = dnd;
        s
    }

    #[test]
    fn the_dot_says_only_whether_the_system_answers() {
        let of = |login, answers, network| Presence::of(&status(login, answers, false), network);
        assert_eq!(of(true, Some(true), true), Presence::Online);
        assert_eq!(of(true, Some(false), true), Presence::NoAnswer);
        assert_eq!(of(true, None, true), Presence::Asking);
        assert_eq!(of(true, Some(true), false), Presence::NoNetwork);
        assert_eq!(of(false, Some(true), false), Presence::SignedOut);
    }

    #[test]
    fn do_not_disturb_has_its_own_mark() {
        let s = status(true, Some(true), true);
        assert_eq!(Presence::of(&s, true), Presence::Online);
        assert!(quiet(&s, false));
        let s = status(true, Some(true), false);
        assert!(quiet(&s, true) && !quiet(&s, false));
    }
}

/// Who it is: the picture with its dot, the name, the number and the group.
fn head(
    p: &ProfileDto,
    fallback_name: String,
    presence: Memo<Presence>,
    hushed: Memo<bool>,
) -> impl IntoView + use<> {
    let name = p.full_name.clone().unwrap_or(fallback_name);
    let under = [
        p.personnel_no
            .as_deref()
            .map(|n| format!("{}{}", words::card::PERSONNEL_NO, format::fa(n))),
        p.work_group.clone(),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ");
    let mine = mine_today(p);
    let age = p
        .turns
        .map_or(text::today::alerts::BIRTHDAY.to_string(), |n| {
            words::card::birthday_age(num(n))
        });
    view! {
        <div class="pf-head" class:quiet=move || hushed.get()>
            <span class="avatar lg" class:party=mine>{initials(&name)}
                {move || { let p = presence.get(); view! { <i class=p.class() aria-hidden="true"></i> } }}
            </span>
            <span class="pf-id">
                <span class="pf-name">{name}</span>
                <span class="s">{under}</span>
            </span>
        </div>
        {mine.then(|| view! { <div class="pf-party"><Icon d=ICON_CAKE/><span>{age}</span></div> })}
    }
}

fn card(p: ProfileDto, open: RwSignal<bool>) -> impl IntoView {
    let others = colleagues(&p);
    let me = p.full_name.clone();
    let row = |k: &'static str, v: Option<String>| {
        v.map(|v| view! { <div class="row"><span>{k}</span><b>{v}</b></div> })
    };
    // A phone number or an address reads left to right inside the Persian card.
    let ltr = |k: &'static str, v: Option<String>| {
        v.map(|v| view! { <div class="row"><span>{k}</span><bdi class="pf-ltr" dir="ltr">{v}</bdi></div> })
    };
    let birth = p.birth_date.map(|b| {
        view! {
            <div class="row">
                <span class="lbl"><span>{text::settings::account::BIRTH_DATE}</span>
                    {p.days_to_birthday.map(|d| view! { <span class="hint">{birthday_text(d, p.turns)}</span> })}</span>
                <b>{full_date(b)}</b>
            </div>
        }
    });
    let has_rows = p.job_title.is_some()
        || p.org_chart.is_some()
        || p.work_group.is_some()
        || p.part.is_some()
        || p.birth_date.is_some();
    let has_contact = p.phone.is_some() || p.email.is_some();
    let unfolded = RwSignal::new(false);
    view! {
        {if p.loaded {
            view! {
                {has_rows.then(|| view! {
                    <div class="grp">
                        {row(text::settings::account::POST, p.job_title.clone())}
                        {row(text::settings::account::WORK_GROUP, p.work_group.clone())}
                        {row(text::settings::account::PART, p.part.clone())}
                        {birth}
                        // The chart is a long path: its row opens it.
                        {p.org_chart.clone().map(|v| view! {
                            <Fold title=Signal::stored(words::card::CHART.to_string()) open=unfolded><p class="pf-chart">{v}</p></Fold>
                        })}
                    </div>
                })}
                {has_contact.then(|| view! {
                    <div class="grp">
                        {ltr(text::settings::account::TELEPHONE, p.phone.as_deref().map(format::fa))}
                        {ltr(text::settings::account::EMAIL, p.email.clone())}
                    </div>
                })}
            }.into_any()
        } else {
            view! { <p class="sub">{words::card::EMPTY}</p> }.into_any()
        }}
        {(!others.is_empty()).then(|| view! {
            <section>
                <h3 class="cap">{words::card::COLLEAGUES_TODAY}</h3>
                <div class="grp">
                    {others.into_iter().map(|n| {
                        let (name, me) = (StoredValue::new(n.clone()), StoredValue::new(me.clone()));
                        view! {
                            <div class="row"><span>{n}</span>
                                <button class="btn sm" type="button" on:click=move |_| {
                                    open.set(false);
                                    crate::party::show(crate::party::Open::Theirs { names: vec![name.get_value()], me: me.get_value() });
                                }>{words::card::GREET}</button></div>
                        }
                    }).collect_view()}
                </div>
            </section>
        })}
        {(!p.upcoming_birthdays.is_empty()).then(|| view! {
            <section>
                <h3 class="cap">{words::card::COMING}</h3>
                <div class="grp">
                    {p.upcoming_birthdays.iter().map(|b| view! {
                        <div class="row"><span>{b.name.clone()}</span>
                            <span class="sub">{if b.days == 1 { text::common::date::TOMORROW.to_string() } else { text::common::date::in_days(num(b.days)) }}</span></div>
                    }).collect_view()}
                </div>
            </section>
        })}
    }
}

/// Today's occasion line: what the system's home page names for the day (the new system's navbar),
/// on the day it was read. Nothing when it names none, as on every capture.
#[component]
pub fn Occasions() -> impl IntoView {
    let profile = fetch(api::profile);
    move || {
        let Some(Ok(p)) = profile.get() else {
            return ().into_any();
        };
        if p.occasions_today.is_empty() {
            return ().into_any();
        }
        view! {
            <div class="grp day-event" role="status">
                <span class="ev-ic star"><Icon d=ICON_STAR/></span>
                <span class="two">
                    {p.occasions_today.into_iter().map(|o| view! { <span>{o}</span> }).collect_view()}
                    <span class="sub">{text::today::alerts::OCCASION}</span>
                </span>
            </div>
        }
        .into_any()
    }
}

/// Today's birthday line: the user's own, or the colleagues the system greets today. Nothing on
/// other days.
#[component]
pub fn Birthdays() -> impl IntoView {
    let profile = fetch(api::profile);
    move || {
        let Some(Ok(p)) = profile.get() else {
            return ().into_any();
        };
        let others = colleagues(&p);
        let mine = mine_today(&p).then(|| match p.turns {
            Some(n) => words::card::birthday_age(num(n)),
            None => text::today::alerts::BIRTHDAY.into(),
        });
        let theirs =
            (!others.is_empty()).then(|| words::birthday::of(others.join(text::common::LIST_AND)));
        let ahead: Vec<String> = p
            .upcoming_birthdays
            .iter()
            .map(|b| {
                let when = match b.days {
                    1 => text::common::date::TOMORROW.to_string(),
                    d => words::birthday::InDaysOn {
                        days: num(d),
                        day: format::long_date(b.jalali, b.date.weekday()),
                    }
                    .to_string(),
                };
                words::birthday::Ahead {
                    name: &b.name,
                    when,
                }
                .to_string()
            })
            .collect();
        if mine.is_none() && theirs.is_none() && ahead.is_empty() {
            return ().into_any();
        }
        // Today's own or colleagues' birthday: the line opens the celebration again (`party`).
        let (own, others) = crate::party::of_profile(&p);
        let party = own.or(others);
        let can = party.is_some();
        let party = StoredValue::new(party);
        let open = move || {
            if let Some(o) = party.get_value() {
                crate::party::show(o);
            }
        };
        let lines = view! {
            <span class="ev-ic"><Icon d=crate::icons::CAKE/></span>
            <span class="two" style="flex: 1">
                {mine.map(|m| view! { <strong>{m}</strong> })}
                {theirs.map(|t| view! { <span>{t}</span> })}
                {ahead.into_iter().map(|a| view! { <span class="sub">{a}</span> }).collect_view()}
            </span>
        };
        if can {
            view! {
                <button class="grp day-event" type="button" aria-description=words::birthday::AGAIN
                    title=words::birthday::AGAIN on:click=move |_| open()>
                    {lines}
                    <svg class="ico chev" viewBox="0 0 24 24" aria-hidden="true"><path d=crate::icons::NEXT></path></svg>
                </button>
            }
            .into_any()
        } else {
            view! { <div class="grp day-event" role="status">{lines}</div> }.into_any()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn initials_join_without_connecting() {
        assert_eq!(initials("کاربر نمونه"), "ک\u{200c}ن");
        assert_eq!(initials("punctual"), "p");
    }

    #[test]
    fn colleagues_leave_out_the_user() {
        let p = ProfileDto {
            full_name: Some("کاربر نمونه".into()),
            birthdays_today: vec!["کاربر نمونه".into(), "همکار".into()],
            ..ProfileDto::default()
        };
        assert_eq!(colleagues(&p), ["همکار"]);
    }
}
