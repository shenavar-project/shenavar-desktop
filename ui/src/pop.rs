//! A pane that opens from a button and is not a dialog: the notifications, the profile card. The page
//! stays in use behind it; Escape, a press anywhere else and going to another screen close it. It
//! leaves the way it came, so it is taken off the page only once it is out ([`Pop::shown`]).
//!
//! Mount the pane with a `Portal`: inside another pane of glass it could not blur the page.

use std::time::Duration;

use leptos::ev;
use leptos::html::Div;
use leptos::prelude::*;
use wasm_bindgen::JsCast;

/// How long a pane takes to leave (`pop-out`, ui/css/controls.css).
const LEAVE: Duration = Duration::from_millis(crate::motion::T1);

#[derive(Clone, Copy)]
pub struct Pop {
    shown: RwSignal<bool>,
    leaving: RwSignal<bool>,
    /// Around the button.
    pub anchor: NodeRef<Div>,
    pub pane: NodeRef<Div>,
}

impl Pop {
    /// Called where the button is built (it listens to the window and the route).
    #[allow(clippy::new_without_default)] // it listens to the window: made where it is mounted, never by default
    pub fn new() -> Self {
        let p = Pop {
            shown: RwSignal::new(false),
            leaving: RwSignal::new(false),
            anchor: NodeRef::new(),
            pane: NodeRef::new(),
        };
        let _esc = window_event_listener(ev::keydown, move |e| {
            if e.key() == "Escape" && p.is_open() && !e.default_prevented() {
                e.prevent_default();
                p.close();
                p.focus_button();
            }
        });
        let _outside = window_event_listener(ev::pointerdown, move |e| {
            if p.is_open() && !p.holds(e.target()) {
                p.close();
            }
        });
        let location = leptos_router::hooks::use_location();
        Effect::new(move |before: Option<()>| {
            location.pathname.track();
            location.search.track();
            if before.is_some() {
                p.close();
            }
        });
        // The keyboard follows: into the pane as it opens.
        Effect::new(move |_| {
            if let Some(el) = p.pane.get() {
                let _ = el.focus();
            }
        });
        p
    }

    fn holds(self, target: Option<web_sys::EventTarget>) -> bool {
        let node = target.and_then(|t| t.dyn_into::<web_sys::Node>().ok());
        let node = node.as_ref();
        self.anchor
            .get_untracked()
            .is_some_and(|a| a.contains(node))
            || self.pane.get_untracked().is_some_and(|a| a.contains(node))
    }

    fn focus_button(self) {
        let button = self
            .anchor
            .get_untracked()
            .and_then(|a| a.query_selector("button").ok().flatten())
            .and_then(|b| b.dyn_into::<web_sys::HtmlElement>().ok());
        if let Some(b) = button {
            let _ = b.focus();
        }
    }

    fn is_open(self) -> bool {
        self.shown.get_untracked() && !self.leaving.get_untracked()
    }

    /// On the page: open, or on its way out.
    pub fn shown(self) -> bool {
        self.shown.get()
    }

    pub fn leaving(self) -> bool {
        self.leaving.get()
    }

    /// For the button's `aria-expanded`.
    pub fn expanded(self) -> String {
        (self.shown.get() && !self.leaving.get()).to_string()
    }

    pub fn toggle(self) {
        if self.is_open() {
            self.close();
        } else {
            self.leaving.set(false);
            self.shown.set(true);
        }
    }

    pub fn close(self) {
        if !self.is_open() {
            return;
        }
        if crate::motion::reduced() {
            self.shown.set(false);
            return;
        }
        self.leaving.set(true);
        set_timeout(
            move || {
                // Opened again meanwhile: it stays.
                if self.leaving.try_get_untracked() == Some(true) {
                    self.shown.try_set(false);
                    self.leaving.try_set(false);
                }
            },
            LEAVE,
        );
    }
}
