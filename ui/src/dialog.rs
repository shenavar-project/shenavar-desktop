//! A dialog's frame: the scrim, the sheet of thick glass, its title and the close button, and how
//! it comes and goes. Escape, a press outside and the ✕ all close it the same way: the sheet eases
//! out first, then the caller hears of it ([`Shut`]). Focus goes in, stays in, and returns to
//! where it was.

use leptos::prelude::*;
use wasm_bindgen::JsCast;

use crate::app::Icon;

/// How long a sheet takes to leave (`modal-out`, ui/css/controls.css).
const LEAVE: u64 = crate::motion::T2;

/// Closes a [`Dialog`] from anywhere in it: out first, then `gone` runs.
#[derive(Clone, Copy)]
pub struct Shut {
    leaving: RwSignal<bool>,
    gone: Callback<()>,
    /// Asked first; `true` keeps the dialog (what it does instead is its own).
    hold: Option<Callback<(), bool>>,
}

impl Shut {
    /// `gone` takes the dialog off the page (a signal set back to `None`).
    pub fn new(gone: impl Fn() + Send + Sync + 'static) -> Self {
        Shut {
            leaving: RwSignal::new(false),
            gone: Callback::new(move |()| gone()),
            hold: None,
        }
    }

    /// `new`, for a dialog that may not close now: while `hold` says `true` it stays.
    pub fn held(
        gone: impl Fn() + Send + Sync + 'static,
        hold: impl Fn() -> bool + Send + Sync + 'static,
    ) -> Self {
        Shut {
            hold: Some(Callback::new(move |()| hold())),
            ..Shut::new(gone)
        }
    }

    pub fn close(self) {
        self.then(|| ());
    }

    /// Closes, then runs `after` (the next dialog of a pair).
    pub fn then(self, after: impl FnOnce() + 'static) {
        if self.leaving.get_untracked() || self.hold.is_some_and(|h| h.run(())) {
            return;
        }
        self.leaving.set(true);
        set_timeout(
            move || {
                self.gone.run(());
                self.leaving.try_set(false);
                after();
            },
            crate::motion::time(LEAVE),
        );
    }
}

#[component]
pub fn Dialog(
    #[prop(into)] title: Signal<String>,
    shut: Shut,
    /// The sheet's width; it narrows with the window.
    #[prop(default = 500)]
    width: u16,
    /// More classes for the sheet.
    #[prop(default = "")]
    class: &'static str,
    /// Put away for now: out of sight and out of reach, but still there.
    #[prop(into, optional)]
    away: Signal<bool>,
    /// Its own keys, asked before the dialog's.
    #[prop(optional, into)]
    on_key: Option<Callback<leptos::ev::KeyboardEvent>>,
    /// The buttons under it, the main one first.
    #[prop(optional)]
    foot: Option<Children>,
    children: Children,
) -> impl IntoView {
    let sheet = NodeRef::<leptos::html::Div>::new();
    // What had the focus gets it back.
    let before = StoredValue::new_local(
        document()
            .active_element()
            .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok()),
    );
    Effect::new(move |_| {
        if let Some(el) = sheet.get() {
            crate::motion::from_press(&el);
            let first = el
                .query_selector("[data-focus]")
                .ok()
                .flatten()
                .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok());
            let _ = first.unwrap_or_else(|| el.into()).focus();
        }
    });
    on_cleanup(move || {
        if let Some(el) = before.try_get_value().flatten() {
            let _ = el.focus();
        }
    });
    let keys = move |e: leptos::ev::KeyboardEvent| {
        if let Some(f) = on_key {
            f.run(e.clone());
        }
        match e.key().as_str() {
            "Tab" => {
                if let Some(el) = sheet.get_untracked() {
                    crate::send::keep_focus_in(&el, &e);
                }
            }
            "Escape" if !e.default_prevented() => {
                e.stop_propagation();
                shut.close();
            }
            _ => {}
        }
    };
    // A press that starts inside and ends outside (selecting a text) isn't a press outside.
    let down = StoredValue::new(false);
    let outside = |e: &web_sys::Event| {
        e.target().is_some_and(|t| {
            t.dyn_ref::<web_sys::Element>()
                .is_some_and(|el| el.class_list().contains("modal-bg"))
        })
    };
    view! {
        <div class="modal-bg" class:leaving=move || shut.leaving.get() class:away=move || away.get()
            prop:inert=move || away.get()
            on:pointerdown=move |e| down.set_value(outside(&e))
            on:click=move |e| if down.get_value() && outside(&e) { shut.close() }>
            <div class=format!("modal d {class}") role="dialog" aria-modal="true" aria-label=move || title.get()
                tabindex="-1" node_ref=sheet on:keydown=keys style=format!("--mw: {width}px")>
                <header class="mhead">
                    <h2 class="mt"><crate::motion::Swap value=title/></h2>
                    <button class="btn round" type="button" aria-label=text::day::CLOSE title=text::day::CLOSE
                        on:click=move |_| shut.close()>
                        <Icon d=crate::icons::X/>
                    </button>
                </header>
                <div class="mbody">{children()}</div>
                {foot.map(|f| view! { <footer class="mfoot">{f()}</footer> })}
            </div>
        </div>
    }
}
