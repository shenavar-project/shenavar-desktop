//! Motion that CSS can't do alone: numbers counting up, the window fading before it hides to
//! the tray. CSS animations stop under `prefers-reduced-motion` (ui/style.css); these check it
//! themselves.

use std::time::Duration;

use domain::Minutes;
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::api;

/// The user asked the OS for less motion.
pub fn reduced() -> bool {
    web_sys::window()
        .and_then(|w| {
            w.match_media("(prefers-reduced-motion: reduce)")
                .ok()
                .flatten()
        })
        .is_some_and(|m| m.matches())
}

/// How long a number takes to count up.
const COUNT: Duration = Duration::from_millis(700);
const FRAME: Duration = Duration::from_millis(16);

/// `value` as `fmt` shows it, counting up from zero when `animate` (the first time a screen
/// shows it, not after every sync). Every frame is a real `Minutes`, formatted the usual way;
/// the final frame is exactly `value`.
pub fn count_up(value: Minutes, fmt: fn(Minutes) -> String, animate: bool) -> impl IntoView {
    if !animate || value == Minutes::ZERO || reduced() {
        return fmt(value).into_any();
    }
    let shown = RwSignal::new(Minutes::ZERO);
    let start = js_sys::Date::now();
    let handle = StoredValue::new(None::<IntervalHandle>);
    let tick = move || {
        let t = ((js_sys::Date::now() - start) / COUNT.as_millis() as f64).min(1.0);
        // Ease out: fast at first, settling on the value.
        let eased = 1.0 - (1.0 - t).powi(3);
        shown.set(Minutes((f64::from(value.0) * eased).round() as i32));
        if t >= 1.0 {
            shown.set(value);
            if let Some(h) = handle.get_value() {
                h.clear();
            }
        }
    };
    if let Ok(h) = set_interval_with_handle(tick, FRAME) {
        handle.set_value(Some(h));
        on_cleanup(move || {
            if let Some(h) = handle.try_get_value().flatten() {
                h.clear();
            }
        });
    } else {
        shown.set(value);
    }
    (move || fmt(shown.get())).into_any()
}

/// Fades the page out while the app hides the window to the tray, and back in when it is
/// shown: `data-win` on the root element (`html[data-win]` in ui/style.css).
pub fn follow_window() {
    let set = |v: Option<&str>| {
        let Some(root) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.document_element())
        else {
            return;
        };
        let _ = match v {
            Some(v) => root.set_attribute("data-win", v),
            None => root.remove_attribute("data-win"),
        };
    };
    spawn_local(api::on_event("window-hiding", move |_| {
        set(Some("leaving"))
    }));
    spawn_local(api::on_event("window-shown", move |_| {
        set(Some("arriving"));
        set_timeout(
            move || {
                let arriving = web_sys::window()
                    .and_then(|w| w.document())
                    .and_then(|d| d.document_element())
                    .and_then(|r| r.get_attribute("data-win"));
                if arriving.as_deref() == Some("arriving") {
                    set(None);
                }
            },
            Duration::from_millis(400),
        );
    }));
}
