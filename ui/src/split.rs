//! The divider between the calendar and a day's details (`month::Month`), moved like a
//! window's split: drag it, or focus it and use the arrow keys; a double click puts it back.
//! The panel's width is remembered in this browser only (a convenience, like the theme).

use leptos::prelude::*;
use wasm_bindgen::JsCast;

/// The panel's width when none is remembered, and the narrowest it gets (px).
pub const DEFAULT: f64 = 400.0;
pub const MIN: f64 = 320.0;
/// What the calendar keeps beside the panel (px): cells about 70px wide, so a day's hours
/// («۱۰:۳۰») still show whole. `.day-panel`'s max-width in style.css keeps it too when the
/// window shrinks.
const MIN_CALENDAR: f64 = 500.0;
/// One arrow key press; with Shift, four.
const STEP: f64 = 16.0;
const KEY: &str = "day-panel-width";

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

/// The remembered width, or `DEFAULT`.
pub fn saved_width() -> f64 {
    storage()
        .and_then(|s| s.get_item(KEY).ok().flatten())
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|w| w.is_finite())
        .map_or(DEFAULT, |w| w.max(MIN))
}

fn save(width: f64) {
    if let Some(s) = storage() {
        let _ = s.set_item(KEY, &format!("{width:.0}"));
    }
}

/// While the whole page shows the resize cursor and selects no text.
fn set_resizing(on: bool) {
    if let Some(root) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.document_element())
    {
        let list = root.class_list();
        let _ = if on {
            list.add_1("resizing")
        } else {
            list.remove_1("resizing")
        };
    }
}

/// How far the panel can go, measured from the page as it is now.
#[derive(Debug, Clone, Copy)]
struct Room {
    /// The panel's width now.
    width: f64,
    /// The widest it can get: the calendar keeps `MIN_CALENDAR`, and any free space past the
    /// panel (a wide window, the calendar at its own max-width) is the panel's too.
    max: f64,
    /// `1.0` when the panel is to the divider's left (right-to-left), so a drag to the right
    /// widens it; `-1.0` when it is to its right.
    sign: f64,
}

fn room(divider: &web_sys::Element) -> Option<Room> {
    let calendar = divider
        .previous_element_sibling()?
        .get_bounding_client_rect();
    let panel = divider.next_element_sibling()?.get_bounding_client_rect();
    let page = divider.parent_element()?.get_bounding_client_rect();
    let left = panel.left() < divider.get_bounding_client_rect().left();
    let free = if left {
        panel.left() - page.left()
    } else {
        page.right() - panel.right()
    };
    let width = panel.width();
    Some(Room {
        width,
        max: (width + (calendar.width() - MIN_CALENDAR).max(0.0) + free.max(0.0)).max(MIN),
        sign: if left { 1.0 } else { -1.0 },
    })
}

/// A drag in progress: where it started and the room it had.
#[derive(Debug, Clone, Copy)]
struct Drag {
    pointer: i32,
    x: f64,
    room: Room,
}

/// The divider; `width` is the panel's (`--panel-w` on the page).
#[component]
pub fn Splitter(width: RwSignal<f64>) -> impl IntoView {
    let drag = StoredValue::new(None::<Drag>);
    let dragging = RwSignal::new(false);
    let target = |e: &web_sys::Event| {
        e.current_target()
            .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
    };
    let end = move |e: web_sys::PointerEvent| {
        if drag
            .get_value()
            .is_some_and(|d| d.pointer == e.pointer_id())
        {
            drag.set_value(None);
            dragging.set(false);
            set_resizing(false);
            save(width.get_untracked());
        }
    };
    view! {
        <div class="splitter" class:drag=move || dragging.get()
            role="separator" aria-orientation="vertical" tabindex="0"
            aria-label="پهنای جزئیات روز"
            aria-valuemin=format!("{MIN:.0}")
            aria-valuenow=move || format!("{:.0}", width.get())
            title="برای تغییر اندازه بکش؛ با دو بار کلیک به اندازه اول برمی‌گردد"
            on:pointerdown=move |e| {
                if e.button() != 0 {
                    return;
                }
                let Some(el) = target(&e) else { return };
                let Some(room) = room(&el) else { return };
                e.prevent_default();
                let _ = el.set_pointer_capture(e.pointer_id());
                drag.set_value(Some(Drag { pointer: e.pointer_id(), x: f64::from(e.client_x()), room }));
                width.set(room.width);
                dragging.set(true);
                set_resizing(true);
            }
            on:pointermove=move |e| {
                if let Some(d) = drag.get_value().filter(|d| d.pointer == e.pointer_id()) {
                    let moved = (f64::from(e.client_x()) - d.x) * d.room.sign;
                    width.set((d.room.width + moved).clamp(MIN, d.room.max));
                }
            }
            on:pointerup=end
            on:pointercancel=end
            on:lostpointercapture=end
            on:dblclick=move |_| {
                width.set(DEFAULT);
                save(DEFAULT);
            }
            on:keydown=move |e| {
                let step = if e.shift_key() { STEP * 4.0 } else { STEP };
                let dir = match e.key().as_str() {
                    "ArrowRight" => 1.0,
                    "ArrowLeft" => -1.0,
                    _ => return,
                };
                let Some(room) = target(&e).and_then(|el| room(&el)) else { return };
                e.prevent_default();
                let w = (room.width + dir * room.sign * step).clamp(MIN, room.max);
                width.set(w);
                save(w);
            }>
        </div>
    }
}
