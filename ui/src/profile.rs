//! The user's card (the name at the foot of the sidebar) and Today's birthday and occasion lines,
//! from the server's profile page («مشخصات فردی», `api::profile`), as of the last sync that read
//! it. The new system adds the job position, phone and e-mail, and names the day's occasions.

use dto::ProfileDto;
use leptos::prelude::*;

use crate::api;
use crate::app::{Icon, ctx, fetch};
use crate::format::{self, birthday_text, full_date, num};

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
    // A click anywhere else closes it. (Not a fixed backdrop: the sidebar's backdrop-filter
    // would confine it to the sidebar.)
    let wrap = NodeRef::<leptos::html::Div>::new();
    let _outside = window_event_listener(leptos::ev::pointerdown, move |e| {
        if !open.get_untracked() {
            return;
        }
        let inside = match (wrap.get_untracked(), e.target()) {
            (Some(w), Some(t)) => {
                use wasm_bindgen::JsCast;
                t.dyn_ref::<web_sys::Node>()
                    .is_some_and(|n| w.contains(Some(n)))
            }
            _ => false,
        };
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
            .unwrap_or_else(|| "مهمان".into()),
        _ => String::new(),
    };
    let state = move || match c.status.get() {
        Some(Ok(s)) if !s.logged_in => "وارد نشده · داده‌های قبلی".to_string(),
        Some(Ok(s)) => match s.last_sync {
            Some(t) => format!(
                "همگام‌شده {}",
                format::ago((js_sys::Date::now() / 1000.0) as i64 - t)
            ),
            None => "هنوز همگام نشده".into(),
        },
        _ => String::new(),
    };
    let party = move || matches!(profile.get(), Some(Ok(p)) if mine_today(&p));

    view! {
        <Show when=move || matches!(c.status.get(), Some(Ok(_)))>
            <div class="who-wrap" node_ref=wrap>
                <Show when=move || open.get()>
                    <div class="profile glass" role="dialog" aria-label="مشخصات من">
                        {move || match profile.get() {
                            Some(Ok(p)) => card(p, name()).into_any(),
                            Some(Err(e)) => view! { <p class="sub">{api::error_text(&e)}</p> }.into_any(),
                            None => view! { <p class="sub">"…"</p> }.into_any(),
                        }}
                    </div>
                </Show>
                <button type="button" class="who" aria-haspopup="dialog"
                    aria-expanded=move || open.get().to_string()
                    title="مشخصات من"
                    on:click=move |_| open.update(|o| *o = !*o)>
                    <span class="avatar" class:party=party>{move || initials(&name())}</span>
                    <span class="who-t">
                        <span class="n">{name}</span>
                        <span class="s">{state}</span>
                    </span>
                </button>
            </div>
        </Show>
    }
}

fn card(p: ProfileDto, fallback_name: String) -> impl IntoView {
    let name = p.full_name.clone().unwrap_or(fallback_name);
    let others = colleagues(&p);
    let mine = mine_today(&p);
    let row = |k: &'static str, v: Option<String>| {
        v.map(|v| view! { <div class="row"><span class="k">{k}</span><span>{v}</span></div> })
    };
    // A phone number or an address reads left to right inside the Persian card.
    let ltr = |k: &'static str, v: Option<String>| {
        v.map(|v| view! { <div class="row"><span class="k">{k}</span><bdi class="pf-ltr" dir="ltr">{v}</bdi></div> })
    };
    let birth = p.birth_date.map(|b| {
        view! {
            <div class="row">
                <span class="k">"تاریخ تولد"</span>
                <span class="pf-birth">
                    <span>{full_date(b)}</span>
                    {p.days_to_birthday.map(|d| view! { <span class="s">{birthday_text(d, p.turns)}</span> })}
                </span>
            </div>
        }
    });
    let has_rows = p.job_title.is_some()
        || p.org_chart.is_some()
        || p.work_group.is_some()
        || p.part.is_some()
        || p.birth_date.is_some();
    let has_contact = p.phone.is_some() || p.email.is_some();
    view! {
        <div class="pf-head">
            <span class="avatar lg" class:party=mine>{initials(&name)}</span>
            <span class="pf-id">
                <span class="pf-name">{name}</span>
                {p.personnel_no.clone().map(|n| view! { <span class="s">"شماره پرسنلی " {format::fa(&n)}</span> })}
            </span>
        </div>
        {mine.then(|| view! {
            <div class="pf-party"><Icon d=ICON_CAKE/>
                <span>{match p.turns {
                    Some(n) => format!("تولدت مبارک! {} ساله شدی.", num(n)),
                    None => "تولدت مبارک!".into(),
                }}</span>
            </div>
        })}
        {if p.loaded {
            view! {
                {has_rows.then(|| view! {
                    <div class="grp">
                        {row("پست سازمانی", p.job_title.clone())}
                        {row("چارت سازمانی", p.org_chart.clone())}
                        {row("گروه کاری", p.work_group.clone())}
                        {row("قسمت", p.part.clone())}
                        {birth}
                    </div>
                })}
                {has_contact.then(|| view! {
                    <div class="grp">
                        {ltr("شماره تماس", p.phone.as_deref().map(format::fa))}
                        {ltr("پست الکترونیکی", p.email.clone())}
                    </div>
                })}
            }.into_any()
        } else {
            view! { <p class="sub">"مشخصات پس از همگام‌سازی اینجا می‌آید."</p> }.into_any()
        }}
        {(!others.is_empty()).then(|| view! {
            <div class="pf-cap">"تولد همکاران، امروز"</div>
            <div class="grp">
                {others.into_iter().map(|n| view! {
                    <div class="row pf-bday"><Icon d=ICON_CAKE/><span class="grow">{n}</span></div>
                }).collect_view()}
            </div>
        })}
        {(!p.upcoming_birthdays.is_empty()).then(|| view! {
            <div class="pf-cap">"تولدهای نزدیک"</div>
            <div class="grp">
                {p.upcoming_birthdays.iter().map(|b| view! {
                    <div class="row pf-bday"><Icon d=ICON_CAKE/><span class="grow">{b.name.clone()}</span>
                        <span class="s">{if b.days == 1 { "فردا".to_string() } else { format!("{} روز دیگر", num(b.days)) }}</span></div>
                }).collect_view()}
            </div>
        })}
        <p class="pf-src">"از سامانه، آخرین همگام‌سازی"</p>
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
            <div class="occasion" role="status">
                <Icon d=ICON_STAR/>
                <span class="stack" style="gap: 2px">
                    <span class="sub" style="font-size: 12px">"مناسبت امروز، طبق سامانه"</span>
                    {p.occasions_today.into_iter().map(|o| view! { <strong>{o}</strong> }).collect_view()}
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
            Some(n) => format!("تولدت مبارک! {} ساله شدی.", num(n)),
            None => "تولدت مبارک!".into(),
        });
        let theirs = (!others.is_empty())
            .then(|| format!("امروز تولد {} است؛ تبریک یادت نرود.", others.join("، ")));
        let ahead: Vec<String> = p
            .upcoming_birthdays
            .iter()
            .map(|b| {
                let when = match b.days {
                    1 => "فردا".to_string(),
                    d => format!(
                        "{} روز دیگر، {}",
                        num(d),
                        format::long_date(b.jalali, b.date.weekday())
                    ),
                };
                format!("تولد {}: {when}", b.name)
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
        view! {
            <div class="bday" class:party-link=can role=if can { "button" } else { "status" }
                tabindex=can.then_some("0")
                aria-description=can.then_some("جشن را دوباره ببین")
                on:click=move |_| open()
                on:keydown=move |e: web_sys::KeyboardEvent| {
                    if matches!(e.key().as_str(), "Enter" | " ") {
                        e.prevent_default();
                        open();
                    }
                }>
                <Icon d=ICON_CAKE/>
                <span class="stack" style="gap: 2px">
                    {mine.map(|m| view! { <strong>{m}</strong> })}
                    {theirs.map(|t| view! { <span>{t}</span> })}
                    {ahead.into_iter().map(|a| view! { <span class="sub" style="font-size: 12px">{a}</span> }).collect_view()}
                </span>
            </div>
        }
        .into_any()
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
