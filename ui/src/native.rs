//! What makes the page behave like a window of the computer's rather than a page of a browser (asked
//! 1405/10/07): its keys do the app's work and never the browser's, its buttons aren't dragged about as
//! links, and what is chosen turns gray while another window is in front. The rest is CSS (ui/css/native.css):
//! the arrow over buttons, and words that aren't marked by dragging over them.

use leptos::ev;
use leptos::prelude::*;
use wasm_bindgen::JsCast;

use crate::app::{Ctx, ctx};

/// What a key pressed anywhere does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Does {
    /// Opens one of the main screens.
    Open(&'static str),
    /// Gets the latest from the system, as «به‌روزرسانی» does everywhere.
    Sync,
    /// Puts the caret in the screen's search field, where it has one.
    Find,
    Close,
    /// The browser's own, which has no meaning here: printing, its find bar, the page's source.
    Nothing,
}

/// `code` is the key's place, not its letter: with a Persian layout «ق» is on R's key. `cmd`: Ctrl, or ⌘ on
/// a Mac.
fn does(code: &str, cmd: bool, shift: bool, alt: bool) -> Option<Does> {
    if alt {
        return None;
    }
    if !cmd {
        return match code {
            "F5" => Some(Does::Sync),
            "F3" | "F7" => Some(Does::Nothing),
            _ => None,
        };
    }
    Some(match code {
        "KeyR" => Does::Sync,
        "Comma" if !shift => Does::Open("/settings"),
        "Digit1" if !shift => Does::Open("/"),
        "Digit2" if !shift => Does::Open("/month"),
        "KeyF" if !shift => Does::Find,
        "KeyW" if !shift => Does::Close,
        "KeyP" | "KeyG" | "KeyJ" | "KeyU" | "KeyS" | "KeyO" | "KeyH" | "KeyD" => Does::Nothing,
        _ => return None,
    })
}

/// The search field on the screen, if it has one; true once the caret is in it.
fn find() -> bool {
    document()
        .query_selector(".main :is(.ct-search, .search) input")
        .ok()
        .flatten()
        .and_then(|el| el.dyn_into::<web_sys::HtmlInputElement>().ok())
        .is_some_and(|field| {
            field.select();
            field.focus().is_ok()
        })
}

/// Behind a dialog the app's own keys rest too: Esc closes it first.
fn dialog_open() -> bool {
    document()
        .document_element()
        .is_some_and(|r| r.class_list().contains("modal-open"))
}

/// The window's keys. The browser's reload and print are stopped even behind a dialog.
#[component]
pub fn WindowKeys() -> impl IntoView {
    let c: Ctx = ctx();
    let navigate = leptos_router::hooks::use_navigate();
    let keys = window_event_listener(ev::keydown, move |e| {
        let cmd = e.ctrl_key() || e.meta_key();
        let Some(what) = does(&e.code(), cmd, e.shift_key(), e.alt_key()) else {
            return;
        };
        e.prevent_default();
        if e.repeat() || (dialog_open() && what != Does::Close) {
            return;
        }
        match what {
            Does::Open(path) => navigate(path, Default::default()),
            Does::Sync => crate::app::sync_with(c),
            Does::Find => {
                find();
            }
            Does::Close => crate::titlebar::close_window(),
            Does::Nothing => {}
        }
    });
    on_cleanup(move || keys.remove());
}

/// Once, before the first screen: nothing is dragged out of the page, and `data-away` on the root while
/// another window is in front.
pub fn settle() {
    let away = |on: bool| {
        if let Some(root) = document().document_element() {
            let _ = root.toggle_attribute_with_force("data-away", on);
        }
    };
    // They last as long as the page.
    std::mem::forget(window_event_listener(ev::blur, move |_| away(true)));
    std::mem::forget(window_event_listener(ev::focus, move |_| away(false)));
    std::mem::forget(window_event_listener(ev::dragstart, |e| {
        // A selection in a field can still be moved.
        let field = e
            .target()
            .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
            .is_some_and(|t| t.closest("input, textarea").ok().flatten().is_some());
        if !field {
            e.prevent_default();
        }
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_does_the_apps_work_or_none() {
        assert_eq!(does("F5", false, false, false), Some(Does::Sync));
        // Reloading the page with Shift is still the app's own sync, never a reload.
        assert_eq!(does("KeyR", true, true, false), Some(Does::Sync));
        assert_eq!(
            does("Comma", true, false, false),
            Some(Does::Open("/settings"))
        );
        assert_eq!(does("KeyP", true, false, false), Some(Does::Nothing));
        assert_eq!(does("KeyW", true, false, false), Some(Does::Close));
        // A field's own keys are left to it, and letters alone are typing.
        for code in ["KeyC", "KeyV", "KeyX", "KeyA", "KeyZ", "Enter"] {
            assert_eq!(does(code, true, false, false), None);
        }
        assert_eq!(does("KeyR", false, false, false), None);
        // AltGr writes letters on some layouts: it comes as Ctrl with Alt.
        assert_eq!(does("KeyS", true, false, true), None);
    }
}
