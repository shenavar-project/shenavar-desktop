//! What opens to what is under it, and folds away again. The page is laid out once, at a stroke, and what stands
//! around it goes to its new place by itself (`glide::Around`). What is folded can't be reached by Tab.

use leptos::prelude::*;

use crate::glide::{self, Around};
use crate::icons::{self, Icon};
use crate::motion::{T1, reduced, time};

/// The part that is there or folded away, whatever decides it (`.unfold`, ui/css/calendar.css).
#[component]
pub fn Unfold(
    #[prop(into)] open: Signal<bool>,
    /// A look beside the usual one.
    #[prop(optional)]
    class: &'static str,
    children: Children,
) -> impl IntoView {
    let el = NodeRef::<leptos::html::Div>::new();
    let shown = RwSignal::new(open.get_untracked());
    // It has given up its room and fades out where it was.
    let going = RwSignal::new(false);
    Effect::new(move |before: Option<bool>| {
        let now = open.get();
        if shown.get_untracked() == now {
            return now;
        }
        let Some(el) = el.get_untracked().filter(|_| before.is_some()) else {
            shown.set(now);
            return now;
        };
        let around = Around::of(&[el.clone().into()]);
        shown.set(now);
        if now {
            going.set(false);
            glide::show(&el);
        } else if !reduced() {
            going.set(true);
            set_timeout(
                move || {
                    going.try_set(false);
                },
                time(T1),
            );
        }
        around.settle();
        now
    });
    view! {
        <div class=format!("unfold {class}") class:shut=move || !shown.get() class:going=move || going.get()
            inert=move || !shown.get() node_ref=el>{children()}</div>
    }
}

/// A line and what is under it.
#[component]
pub fn Fold(
    #[prop(into)] title: Signal<String>,
    #[prop(default = RwSignal::new(false))] open: RwSignal<bool>,
    /// Told what it became, by the user's own press.
    #[prop(optional, into)]
    on_toggle: Option<Callback<bool>>,
    /// A row's look beside the usual one (`strong`: a question).
    #[prop(optional)]
    class: &'static str,
    children: Children,
) -> impl IntoView {
    view! {
        <div class=format!("day-fold {class}") class:open=move || open.get()>
            <button class="row row-btn" type="button" aria-expanded=move || open.get().to_string()
                on:click=move |_| {
                    open.update(|o| *o = !*o);
                    if let Some(told) = on_toggle {
                        told.run(open.get_untracked());
                    }
                }><span>{move || title.get()}</span><Icon d=icons::NEXT/></button>
            <Unfold open=open>{children()}</Unfold>
        </div>
    }
}
