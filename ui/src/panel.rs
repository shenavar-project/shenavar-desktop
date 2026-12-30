//! The sheet of glass beside the calendar: a day's details, a request being written, the lists of
//! requests and problems. One sheet for all of them: it slides in once and
//! leaves once, and what is on it changes in between. Its head (the title, and the way out) stays while
//! the rest scrolls.

use leptos::prelude::*;

use crate::app::Icon;
use crate::icons;

/// The head: a line over the title, the title, what is under it, and the ✕.
#[component]
pub fn PanelHead(
    #[prop(into)] title: Signal<String>,
    /// The line over the title.
    #[prop(into, optional)]
    over: Option<Signal<String>>,
    close: Callback<()>,
    /// The ✕'s name, when it goes back to the day rather than closing the sheet.
    #[prop(default = text::day::CLOSE)]
    close_label: &'static str,
    /// The head of a list (requests, problems, settings): a smaller title than a day's.
    #[prop(optional)]
    list: bool,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    view! {
        <header class="panel-h" class:list=list>
            <div class="stack">
                {over.map(|o| view! { <p class="over">{move || o.get()}</p> })}
                <h2>{move || title.get()}</h2>
                {children.map(|c| c())}
            </div>
            <button class="ibtn" type="button" aria-label=close_label title=close_label
                on:click=move |_| close.run(())><Icon d=icons::X/></button>
        </header>
    }
}
