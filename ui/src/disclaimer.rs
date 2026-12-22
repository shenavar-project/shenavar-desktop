//! The disclaimer (asked 1405/09/25: "add a disclaimer too, and call that this is the tool of help
//! people, so always check your تردد in the company's website, and from this version, users should
//! accept that, if they didn't, don't let them use shenavar"). Before anything else, the login
//! included: until it is accepted (`StatusDto::disclaimer_accepted`, config `disclaimer_accepted`
//! at `dto::DISCLAIMER_REVISION`) the window shows only this, and the app neither syncs nor
//! notifies. «نمی‌پذیرم» says why it can't go on and offers to close Shenavar. «درباره» shows the
//! same text again (`Points`). «می‌پذیرم» opens after [`WAIT`] seconds of the gate on screen, counted
//! down on the button (asked 1405/09/25: "add a timer too when they accept disclaimer, for 10
//! seconds").

use std::time::Duration;
use text::disclaimer as words;

use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::api;
use crate::app::{Icon, ctx, toast};

/// Seconds the gate is on screen before «می‌پذیرم» can be pressed. Seconds the window is hidden
/// (started in the tray, minimized) don't count; going to «نمی‌پذیرم» and back doesn't start over.
pub const WAIT: u32 = 10;

/// The text's title, over the points (and over them in «درباره»).
pub const TITLE: &str = words::TITLE;

/// A shield with a check: "read this before you rely on it".
pub const ICON_SHIELD: &str =
    "M12 3l7.5 3v5.5c0 4.6-3.2 8.3-7.5 9.5-4.3-1.2-7.5-4.9-7.5-9.5V6zM8.5 12l2.5 2.5 4.5-5";

/// The text, a point at a time: the user's own, word for word (1405/09/28: "for disclaimer use this
/// text instead"), in its formal register. The phone's `lib/ui/disclaimer.dart` says the same, but for the
/// last point's way to report (the phone has no flag button).
pub const POINTS: &[(&str, &str)] = &[
    (words::point::INDEPENDENT_TITLE, words::point::INDEPENDENT),
    (words::point::ERRORS_TITLE, words::point::ERRORS),
    (words::point::REFERENCE_TITLE, words::point::REFERENCE),
    (
        words::point::RESPONSIBILITY_TITLE,
        words::point::RESPONSIBILITY,
    ),
    (words::point::REPORT_TITLE, words::point::REPORT),
];

/// The points, as a list (the gate's body, and «درباره»).
#[component]
pub fn Points() -> impl IntoView {
    view! {
        <ol class="disc-points">
            {POINTS.iter().enumerate().map(|(n, (title, body))| view! {
                <li style=format!("--i: {n}")>
                    <span class="disc-n" aria-hidden="true">{crate::format::num(n + 1)}</span>
                    <span class="disc-t">
                        <b>{*title}</b>
                        <span>{*body}</span>
                    </span>
                </li>
            }).collect_view()}
        </ol>
    }
}

/// The whole window until the disclaimer is accepted.
#[component]
pub fn Gate() -> impl IntoView {
    let c = ctx();
    let read = RwSignal::new(false);
    let declined = RwSignal::new(false);
    let busy = RwSignal::new(false);
    // The countdown: one second off for each second the window is seen.
    let left = RwSignal::new(WAIT);
    let tick = StoredValue::new(None::<IntervalHandle>);
    if let Ok(h) = set_interval_with_handle(
        move || {
            let hidden = web_sys::window()
                .and_then(|w| w.document())
                .is_some_and(|d| d.hidden());
            if hidden {
                return;
            }
            let n = left.get_untracked().saturating_sub(1);
            left.set(n);
            if n == 0
                && let Some(h) = tick.get_value()
            {
                h.clear();
            }
        },
        Duration::from_secs(1),
    ) {
        tick.set_value(Some(h));
    }
    on_cleanup(move || {
        if let Some(h) = tick.try_get_value().flatten() {
            h.clear();
        }
    });
    let accept = move |e: leptos::ev::SubmitEvent| {
        e.prevent_default();
        if !read.get_untracked() || busy.get_untracked() || left.get_untracked() > 0 {
            return;
        }
        busy.set(true);
        spawn_local(async move {
            match api::accept_disclaimer(dto::DISCLAIMER_REVISION).await {
                // The status says it's accepted: `App` opens the window up.
                Ok(_) => c.refresh(),
                Err(e) => toast(api::error_text(&e)),
            }
            busy.try_set(false);
        });
    };
    view! {
        // `disc-win`: the window never scrolls; only the points do, inside the card.
        <div class="win setup-win disc-win">
        {move || c.own_bar.get().then(|| view! { <crate::titlebar::TitleBar/> })}
        <div class="setup">
            <div class="setup-bg" aria-hidden="true"><i></i><i></i><i></i><i></i></div>
            <crate::season::SeasonFx/>
            {move || if declined.get() {
                view! {
                    <form class="disc" aria-labelledby="disc-title" on:submit=|e| e.prevent_default()>
                        <header class="disc-head">
                            <span class="disc-icon no" aria-hidden="true"><Icon d=ICON_SHIELD/></span>
                            <h1 class="lt" id="disc-title">{words::declined::TITLE}</h1>
                            <p class="sub">{words::declined::TEXT}</p>
                        </header>
                        <div class="acts" style="justify-content: flex-end">
                            <button class="btn" type="button" on:click=move |_| declined.set(false)>{words::declined::AGAIN}</button>
                            <button class="btn pri" type="button" on:click=move |_| spawn_local(async {
                                let _ = api::quit().await;
                            })>{words::declined::CLOSE}</button>
                        </div>
                    </form>
                }.into_any()
            } else {
                view! {
                    <form class="disc" aria-labelledby="disc-title" on:submit=accept>
                        <header class="disc-head">
                            <span class="disc-icon" aria-hidden="true"><Icon d=ICON_SHIELD/></span>
                            <h1 class="lt" id="disc-title">{TITLE}</h1>
                        </header>
                        // The points scroll here, under the title and above the buttons (a user's
                        // report, 1405/09/28: the whole window scrolled, the text under «شناور»).
                        // Focusable, so the keys scroll it too.
                        <div class="disc-scroll" tabindex="0" role="region" aria-labelledby="disc-title">
                            <Points/>
                        </div>
                        // Said once for a screen reader, not every second.
                        <p class="sub disc-wait" aria-live="polite">{move || if left.get() > 0 {
                            words::accept::wait(crate::format::num(WAIT as usize))
                        } else {
                            String::new()
                        }}</p>
                        <div class="grp">
                            <label class="chk">
                                <input type="checkbox" prop:checked=move || read.get()
                                    on:change=move |e| read.set(event_target_checked(&e))/>
                                <span>{words::accept::READ}</span>
                            </label>
                        </div>
                        <div class="acts" style="justify-content: flex-end">
                            <button class="btn" type="button" on:click=move |_| declined.set(true)>{words::accept::DECLINE}</button>
                            // The fill under the label grows a step a second; at the end it goes
                            // and the button pops, ready.
                            <button type="submit"
                                class=move || { if left.get() > 0 { "btn pri disc-accept waiting" } else { "btn pri disc-accept ready" } }
                                style=move || format!("--p: {}", (WAIT - left.get()) as f32 / WAIT as f32)
                                title=move || { (left.get() > 0).then(|| words::accept::button_wait(crate::format::num(left.get() as usize))) }
                                disabled=move || { !read.get() || busy.get() || left.get() > 0 }>
                                {move || if busy.get() {
                                    view! { <span class="spin light" aria-hidden="true"></span>{words::accept::BUSY} }.into_any()
                                } else if left.get() > 0 {
                                    view! {
                                        <span>{words::accept::BUTTON}</span>
                                        <span class="disc-count" aria-hidden="true">{crate::format::num(left.get() as usize)}</span>
                                    }.into_any()
                                } else {
                                    words::accept::BUTTON.into_any()
                                }}
                            </button>
                        </div>
                    </form>
                }.into_any()
            }}
        </div>
        </div>
    }
}
