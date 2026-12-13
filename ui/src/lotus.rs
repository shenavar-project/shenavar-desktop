//! The lotus popup (1405/08/23, asked for the users the women's day applies to): a lotus that
//! blooms over still water, with the women's day reminder near a period's end (`api::women_day_due`,
//! shown until it is taken or the popup is closed for that period), or a welcome when the women's
//! day is turned on in Settings. The app's color is picked only in Settings → ظاهر; the popup
//! doesn't offer it (asked 1405/09/11). Only Settings' switch decides who sees it: the profile's
//! gender is never read.

use dto::WomenDayDto;
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::api;
use crate::app::ctx;
use crate::format::{day_month, num};

/// What the popup shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Open {
    /// The period's women's day is still to take and its end is near.
    Due(WomenDayDto),
    /// The women's day was just turned on.
    Welcome { remind: bool },
}

/// Opens the welcome on `lotus` (`Ctx::lotus`, taken beforehand: Settings opens it from the
/// `spawn_local` task that saved the switch, where `ctx()` panics).
pub fn welcome(lotus: RwSignal<Option<Open>>, remind: bool) {
    lotus.try_set(Some(Open::Welcome { remind }));
}

/// Mounted once for the whole app. Asks whether the reminder is due when the app starts, after
/// each sync or change, and when the reminder fires.
#[component]
pub fn LotusPopup() -> impl IntoView {
    let c = ctx();
    let navigate = leptos_router::hooks::use_navigate();
    // Asked only for whom it applies, and once at a time.
    let asking = StoredValue::new(false);
    // Another dialog open (the confirm dialog in view, the report, the secret room): wait for it
    // to close, so the lotus never lands on top of it (and one Esc never closes both).
    let busy = move || {
        (c.send.with_untracked(Option::is_some) && !c.send_away.get_untracked())
            || c.report.with_untracked(Option::is_some)
            || c.secret.get_untracked()
            || c.tour.with_untracked(Option::is_some)
            || c.party.with_untracked(Option::is_some)
    };
    let check = move || {
        let applies =
            matches!(c.status.get_untracked(), Some(Ok(s)) if s.women_day && s.notify_women_day);
        if !applies || asking.get_value() || c.lotus.get_untracked().is_some() || busy() {
            return;
        }
        asking.set_value(true);
        let lotus = c.lotus;
        let (send, away, report, secret, tour, party) =
            (c.send, c.send_away, c.report, c.secret, c.tour, c.party);
        spawn_local(async move {
            let free = move || {
                !(send.try_with_untracked(Option::is_some).unwrap_or(false)
                    && !away.try_get_untracked().unwrap_or(false))
                    && !report.try_with_untracked(Option::is_some).unwrap_or(false)
                    && !secret.try_get_untracked().unwrap_or(false)
                    && !tour.try_with_untracked(Option::is_some).unwrap_or(false)
                    && !party.try_with_untracked(Option::is_some).unwrap_or(false)
            };
            if let Ok(Some(d)) = api::women_day_due().await
                && free()
                && lotus.try_get_untracked().flatten().is_none()
            {
                lotus.try_set(Some(Open::Due(d)));
            }
            asking.try_set_value(false);
        });
    };
    Effect::new(move |_| {
        c.status.track();
        // …and again once another dialog closes.
        c.send.track();
        c.send_away.track();
        c.report.track();
        c.secret.track();
        c.tour.track();
        c.party.track();
        check();
    });
    spawn_local(api::on_event("women-day", move |_| check()));

    // Closing, however it is done, holds for the period (the reminder came once already).
    let close = move || {
        if let Some(Open::Due(d)) = c.lotus.get_untracked() {
            spawn_local(async move {
                let _ = api::close_women_day(&d.key).await;
            });
        }
        c.lotus.set(None);
    };
    let _esc = window_event_listener(leptos::ev::keydown, move |e| {
        if e.key() == "Escape" && c.lotus.get_untracked().is_some() {
            close();
        }
    });
    let card = NodeRef::<leptos::html::Div>::new();
    Effect::new(move |_| {
        if let Some(el) = card.get() {
            // The main button, so Enter does what the popup is for.
            let first = el
                .query_selector(".btn.pri")
                .ok()
                .flatten()
                .and_then(|b| wasm_bindgen::JsCast::dyn_into::<web_sys::HtmlElement>(b).ok());
            let _ = first.map_or_else(|| el.focus(), |b| b.focus());
        }
    });
    let trap = move |e: leptos::ev::KeyboardEvent| {
        if e.key() == "Tab"
            && let Some(el) = card.get_untracked()
        {
            crate::send::keep_focus_in(&el, &e);
        }
    };

    move || {
        let open = c.lotus.get()?;
        let navigate = navigate.clone();
        let (title, text) = match &open {
            Open::Due(d) => {
                let when = match d.left {
                    0 => "امروز آخرین روز دوره است".to_string(),
                    1 => "فردا آخرین روز دوره است".to_string(),
                    n => format!(
                        "{} روز تا پایان دوره ({}) مانده",
                        num(n),
                        day_month(d.jalali)
                    ),
                };
                (
                    "استعلاجی خانم‌ها یادت نرود".to_string(),
                    format!("{when} و هنوز استعلاجی خانم‌های این دوره را ثبت نکرده‌ای."),
                )
            }
            Open::Welcome { remind } => (
                "استعلاجی خانم‌ها روشن شد".to_string(),
                if *remind {
                    "هر دوره یک روز استعلاجی خانم‌ها داری. اگر نزدیک پایان دوره هنوز نگرفته باشی، همین‌جا یادت می‌اندازم.".to_string()
                } else {
                    "هر دوره یک روز استعلاجی خانم‌ها داری؛ از صفحه «درخواست‌ها» ثبتش کن.".to_string()
                },
            ),
        };
        let due = matches!(open, Open::Due(_));
        Some(view! {
            <div class="modal-bg lotus-bg" on:click=move |_| close()>
                <div class="modal lotus-card" role="dialog" aria-modal="true" aria-labelledby="lotus-title"
                    aria-describedby="lotus-text" tabindex="-1" node_ref=card on:keydown=trap
                    on:click=|e| e.stop_propagation()>
                    <Lotus/>
                    <h2 id="lotus-title" class="lotus-title">{title}</h2>
                    <p id="lotus-text" class="lotus-text">{text}</p>
                    <div class="lotus-acts">
                        {if due {
                            view! {
                                <button class="btn" type="button" on:click=move |_| close()>"بعداً"</button>
                                <button class="btn pri" type="button" on:click=move |_| {
                                    close();
                                    navigate("/requests?kind=women", Default::default());
                                }>"ثبت استعلاجی"</button>
                            }.into_any()
                        } else {
                            view! { <button class="btn pri" type="button" on:click=move |_| close()>"فهمیدم"</button> }.into_any()
                        }}
                    </div>
                </div>
            </div>
        })
    }
}

/// A petal pointing up from its base at the origin.
const PETAL: &str = "M0 0C-15-20-15-50 0-74 15-50 15-20 0 0Z";
/// A wide, low petal lying out to the side.
const PETAL_LOW: &str = "M0 0C-12-14-12-38 0-56 12-38 12-14 0 0Z";

/// The lotus: petals open from the middle out over still water, then the flower floats and
/// glows; motes drift up. Drawn here (no image), so it follows no one's artwork. Without motion
/// (reduced motion) it stands open.
#[component]
fn Lotus() -> impl IntoView {
    // (angle, layer, delay ms): back petals first, then the middle ones, the upright one last.
    let petals: [(i32, &str, u32); 9] = [
        (-80, "back", 0),
        (80, "back", 0),
        (-48, "back", 90),
        (48, "back", 90),
        (-62, "mid", 220),
        (62, "mid", 220),
        (-26, "mid", 320),
        (26, "mid", 320),
        (0, "front", 440),
    ];
    let motes = [
        (-46, 0.0, 5.2),
        (38, 1.6, 6.0),
        (-14, 3.1, 5.6),
        (60, 2.2, 6.4),
        (-70, 4.0, 5.8),
    ];
    let sparkles = [
        (52, 44, 0.9),
        (190, 58, 1.5),
        (40, 112, 2.2),
        (204, 120, 1.2),
    ];
    view! {
        <div class="lotus-art" aria-hidden="true">
            <svg viewBox="0 0 240 190">
                <defs>
                    <radialGradient id="lotus-glow" cx="50%" cy="55%" r="50%">
                        <stop offset="0" stop-color="#ff9cc5" stop-opacity=".55"/>
                        <stop offset=".55" stop-color="#ffb3d1" stop-opacity=".18"/>
                        <stop offset="1" stop-color="#ffb3d1" stop-opacity="0"/>
                    </radialGradient>
                    <linearGradient id="lotus-front" x1="0" y1="1" x2="0" y2="0">
                        <stop offset="0" stop-color="#fff3f8"/>
                        <stop offset=".55" stop-color="#ffc2dc"/>
                        <stop offset="1" stop-color="#f0609c"/>
                    </linearGradient>
                    <linearGradient id="lotus-mid" x1="0" y1="1" x2="0" y2="0">
                        <stop offset="0" stop-color="#ffe4ef"/>
                        <stop offset="1" stop-color="#e04f8c"/>
                    </linearGradient>
                    <linearGradient id="lotus-back" x1="0" y1="1" x2="0" y2="0">
                        <stop offset="0" stop-color="#f9c5dc"/>
                        <stop offset="1" stop-color="#c93a78"/>
                    </linearGradient>
                    <linearGradient id="lotus-pad" x1="0" y1="0" x2="0" y2="1">
                        <stop offset="0" stop-color="#7fd4a4"/>
                        <stop offset="1" stop-color="#2f9e6a"/>
                    </linearGradient>
                    <radialGradient id="lotus-water" cx="50%" cy="50%" r="50%">
                        <stop offset="0" stop-color="#5ab7d6" stop-opacity=".35"/>
                        <stop offset="1" stop-color="#5ab7d6" stop-opacity="0"/>
                    </radialGradient>
                    <radialGradient id="lotus-heart" cx="50%" cy="40%" r="60%">
                        <stop offset="0" stop-color="#fff2b0"/>
                        <stop offset="1" stop-color="#f5b83d"/>
                    </radialGradient>
                </defs>
                <circle class="l-glow" cx="120" cy="112" r="92" fill="url(#lotus-glow)"/>
                <g class="l-water">
                    <ellipse class="l-ripple" cx="120" cy="160" rx="70" ry="9"/>
                    <ellipse class="l-ripple r2" cx="120" cy="160" rx="70" ry="9"/>
                </g>
                // Two lily pads, round with a narrow notch toward the flower, on a soft sheen of water.
                <ellipse class="l-sheen" cx="120" cy="165" rx="104" ry="15" fill="url(#lotus-water)"/>
                <path class="l-pad left" d="M74 164L118.4 160.9A46 12 0 1 0 119 166.5Z" fill="url(#lotus-pad)"/>
                <path class="l-pad right" d="M168 167L127.4 164.3A42 10.5 0 1 1 126.9 169.2Z" fill="url(#lotus-pad)"/>
                <g class="l-flower">
                    {petals.into_iter().map(|(a, layer, delay)| {
                        let shape = if layer == "back" && a.abs() > 70 { PETAL_LOW } else { PETAL };
                        view! {
                            <g transform=format!("translate(120 150) rotate({a})")>
                                <path class=format!("l-petal {layer}") d=shape fill=format!("url(#lotus-{layer})")
                                    style=format!("--close: {}deg; --d: {delay}ms", -a)/>
                            </g>
                        }
                    }).collect_view()}
                    <ellipse class="l-heart" cx="120" cy="140" rx="11" ry="6" fill="url(#lotus-heart)"/>
                    {[-7, -3, 1, 5, 8].into_iter().enumerate().map(|(i, x)| view! {
                        <circle class="l-stamen" cx=120 + x cy=137 - (i as i32 % 2) * 2 r="1.4" style=format!("--d: {}ms", 700 + i * 60)/>
                    }).collect_view()}
                </g>
                {motes.into_iter().map(|(x, delay, dur)| view! {
                    <circle class="l-mote" cx=120 + x cy="150" r="2.2" style=format!("animation-delay: {delay}s; animation-duration: {dur}s")/>
                }).collect_view()}
                {sparkles.into_iter().map(|(x, y, delay)| view! {
                    <path class="l-spark" d=format!("M{x} {}l2 5 5 2-5 2-2 5-2-5-5-2 5-2z", y - 7) style=format!("animation-delay: {delay}s")/>
                }).collect_view()}
            </svg>
        </div>
    }
}
