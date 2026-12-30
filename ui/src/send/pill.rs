//! The two pills of glass at the window's foot: the requests that wait in the queue, and the batch that is
//! being sent behind the window. Never both: the one being sent goes first.

use leptos::prelude::*;
use text::send as words;

use super::sheet::progress;
use super::{Phase, does, ended, phase, queued};
use crate::app::{Icon, ctx};
use crate::format::num;
use crate::icons;
use crate::motion::Swap;
use crate::pages::requests::{Show, show};

/// While requests wait in the queue («افزودن به صف»): how many, and a press opens the sheet that lists them.
/// It makes way for that sheet and for the confirm dialog.
#[component]
pub fn QueuePill() -> impl IntoView {
    let c = ctx();
    let n = Memo::new(move |_| queued(c));
    let shown =
        Memo::new(move |_| n.get() > 0 && c.send.with(Option::is_none) && !c.in_queue.get());
    let navigate = StoredValue::new(leptos_router::hooks::use_navigate());
    let title = Signal::derive(move || text::requests::queue::title(num(n.get())));
    view! {
        <Show when=move || shown.get()>
            <button class="queue-pill glass" type="button"
                on:click=move |_| navigate.with_value(|go| show(c, go, Show::Queue))>
                <span class="badge" aria-hidden="true">
                    // It hops as another one joins.
                    {move || view! { <span class="hop">{num(n.get())}</span> }}
                </span>
                <span class="lbl" role="status"><b>{move || title.get()}</b><span class="hint">{words::queue_pill::TEXT}</span></span>
            </button>
        </Show>
    }
}

/// While the confirm dialog is put away: how far the sending is, then how it ended; a press brings the
/// dialog back.
#[component]
pub fn SendPill() -> impl IntoView {
    let c = ctx();
    let shown = Memo::new(move |_| c.send.with(Option::is_some) && c.send_away.get());
    let at = Memo::new(move |_| c.send_states.with(|s| phase(s, c.send_busy.get())));
    let title = Signal::derive(move || {
        c.send_states.with(|s| {
            if c.send_busy.get() {
                let (done, n) = progress(s);
                words::button::Sending {
                    n: num((done + 1).min(n)),
                    total: num(n),
                }
                .to_string()
            } else {
                let what = c
                    .send
                    .with(|b| b.as_ref().map_or(super::Does::File, |b| does(&b.requests)));
                ended(s, what)
            }
        })
    });
    let part = move || {
        let (done, n) = c.send_states.with(|s| progress(s));
        done as f64 / n.max(1) as f64 * 100.0
    };
    view! {
        <Show when=move || shown.get()>
            <div class="queue-pill glass going" class:ok=move || at.get() == Phase::AllIn role="status" aria-live="polite">
                <button class="going-main" type="button" title=words::button::SEE_REQUESTS on:click=move |_| c.send_away.set(false)>
                    <span class="sd-mark" aria-hidden="true">
                        {move || match at.get() {
                            Phase::Sending => view! { <span class="spin"></span> }.into_any(),
                            Phase::AllIn => view! { <Icon d=icons::CHECK/>{crate::art::burst()} }.into_any(),
                            _ => view! { <Icon d=icons::PROB/> }.into_any(),
                        }}
                    </span>
                    <span class="lbl"><b><Swap value=title/></b>
                        <span class="tube thin" aria-hidden="true"><span style=move || format!("width: {:.1}%", part())></span></span></span>
                </button>
                <Show when=move || !c.send_busy.get()>
                    <button class="ibtn plain" type="button" aria-label=text::day::CLOSE title=text::day::CLOSE
                        on:click=move |_| c.send_shut.set(true)><Icon d=icons::X/></button>
                </Show>
            </div>
        </Show>
    }
}
