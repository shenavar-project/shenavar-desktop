//! A list with what is chosen in it beside it: Problems and Requests, on screens of their own in a window
//! with room for both (asked 1405/10/08: the lines ran a metre from the text to its mark). In a smaller one
//! the list is the screen, and a line leads to its day on the calendar as it does there.

use leptos::ev::MouseEvent;
use leptos::prelude::*;

/// The window width that holds a list and a day's sheet beside the side bar, px.
const ROOM: f64 = 1100.0;

/// Whether there is room for both, as the window is resized.
pub fn wide() -> Memo<bool> {
    let width = || {
        web_sys::window()
            .and_then(|w| w.inner_width().ok()?.as_f64())
            .unwrap_or_default()
    };
    let now = RwSignal::new(width());
    let resize = window_event_listener(leptos::ev::resize, move |_| now.set(width()));
    on_cleanup(move || resize.remove());
    Memo::new(move |_| now.get() >= ROOM)
}

/// How a list's lines choose what is beside them.
#[derive(Clone, Copy)]
pub struct Pick {
    /// There is room beside the list.
    pub wide: Memo<bool>,
    /// The line whose details are there.
    pub now: Signal<Option<String>>,
    pub choose: Callback<String>,
}

impl Pick {
    pub fn chosen(self, key: &str) -> bool {
        self.wide.get() && self.now.with(|n| n.as_deref() == Some(key))
    }

    /// A plain click on a line's link chooses it; where there is no room beside the list, or with a key held,
    /// the link goes where it leads. Whether it chose.
    pub fn takes(self, e: &MouseEvent, key: &str) -> bool {
        let plain =
            e.button() == 0 && !(e.ctrl_key() || e.meta_key() || e.shift_key() || e.alt_key());
        if !plain || !self.wide.get_untracked() {
            return false;
        }
        e.prevent_default();
        self.choose.run(key.to_string());
        true
    }
}
