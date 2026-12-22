//! «تغییرات»: CHANGELOG.md, newest first, as built into this version.

use leptos::prelude::*;
use text::changes as words;

use crate::app::Toolbar;
use crate::changelog::{Release, TEXT, parse};
use crate::format::fa;

#[component]
pub fn Changes() -> impl IntoView {
    view! {
        <Toolbar title=text::settings::sync::CHANGES.into()/>
        <div class="body">
            <header class="stack" style="gap: 4px">
                <h1 class="lt">{text::settings::sync::CHANGES}</h1>
                <p class="sub">{words::LEAD}</p>
                {(!crate::tour::NEWS.is_empty()).then(|| view! {
                    <div><button class="btn" type="button" on:click=|_| crate::tour::open(crate::tour::Kind::News)>
                        {words::SEE_NEWS}
                    </button></div>
                })}
            </header>
            {parse(TEXT).into_iter().map(release).collect_view()}
        </div>
    }
}

pub fn release(r: Release) -> impl IntoView {
    view! {
        <section>
            <div class="cap">{fa(&r.title)}</div>
            <div class="grp">
                {r.note.map(|n| view! { <div class="row"><span>{fa(&n)}</span></div> })}
                {r.groups.into_iter().map(|g| view! {
                    <div class="row" style="flex-direction: column; align-items: stretch; gap: 6px; padding-top: 10px; padding-bottom: 10px">
                        <span class="v">{g.title}</span>
                        <ul class="changes">
                            {g.items.into_iter().map(|i| view! { <li>{fa(&i)}</li> }).collect_view()}
                        </ul>
                    </div>
                }).collect_view()}
            </div>
        </section>
    }
}
