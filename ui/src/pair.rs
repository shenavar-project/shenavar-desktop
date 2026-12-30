//! «ورود در گوشی» (asked 1405/09/17: "login with QR code … when I scan it with my phone, it logs in
//! automatically, and make the QR code look like the Shenavar logo"). The dialog shows the code the
//! core makes (`api::pair_start`: Shenavar's colors, the icon in the middle, a one-time key, never
//! the password), counts down its two minutes, and gives way to a check once a phone has taken it.
//! Closing it takes the code off (`api::pair_stop`), so the desktop stops listening.

use leptos::prelude::*;
use leptos::task::spawn_local;
use text::pair as words;

use crate::api;
use crate::app::ctx;
use crate::dialog::{Dialog, Shut};
use crate::format::num;
use crate::icons::{self, Orb};
use dto::{PairOfferDto, PairState};

#[derive(Clone, PartialEq)]
enum Stage {
    Making,
    Showing(PairOfferDto),
    /// Couldn't make one (not signed in, no stored password, no network).
    Error(String),
}

/// `m:ss` in Persian digits.
fn left(s: u32) -> String {
    num(format!("{}:{:02}", s / 60, s % 60))
}

#[component]
pub fn PairDialog() -> impl IntoView {
    let c = ctx();
    let stage = RwSignal::new(Stage::Making);
    let state = RwSignal::new(PairState::Idle);
    let secs = RwSignal::new(0u32);
    let device = RwSignal::new(None::<String>);
    let message = RwSignal::new(None::<String>);
    let poll = StoredValue::new(None::<IntervalHandle>);

    let stop_poll = move || {
        if let Some(h) = poll.get_value() {
            h.clear();
            poll.set_value(None);
        }
    };
    let start = move || {
        stop_poll();
        stage.set(Stage::Making);
        state.set(PairState::Idle);
        device.set(None);
        message.set(None);
        spawn_local(async move {
            match api::pair_start().await {
                Ok(o) => {
                    secs.set(o.expires_in);
                    state.set(PairState::Waiting);
                    stage.set(Stage::Showing(o));
                    let tick = move || {
                        spawn_local(async move {
                            let Ok(st) = api::pair_status().await else {
                                return;
                            };
                            secs.try_set(st.seconds_left);
                            device.try_set(st.device.clone());
                            message.try_set(st.message.clone());
                            if state.try_get_untracked() != Some(st.state) {
                                state.try_set(st.state);
                            }
                            if st.state != PairState::Waiting {
                                stop_poll();
                                if st.state == PairState::Joined {
                                    c.refresh();
                                }
                            }
                        });
                    };
                    if let Ok(h) =
                        set_interval_with_handle(tick, std::time::Duration::from_millis(1000))
                    {
                        poll.set_value(Some(h));
                    }
                }
                Err(e) => stage.set(Stage::Error(api::error_text(&e))),
            }
        });
    };

    // Opened: a fresh code each time.
    Effect::new(move |_| {
        if c.pair.get() {
            start();
        }
    });
    on_cleanup(stop_poll);
    let shut = Shut::new(move || {
        stop_poll();
        spawn_local(async {
            let _ = api::pair_stop().await;
        });
        c.pair.set(false);
    });
    // What the sheet shows: the code while it can be scanned, else how it ended.
    let end = Memo::new(move |_| match (stage.get(), state.get()) {
        (Stage::Error(text), _) => Some((icons::PROB, "rejected", text)),
        (_, PairState::Joined) => Some((
            icons::CHECK,
            "approved",
            match device.get() {
                Some(d) if !d.is_empty() => words::sheet::joined_device(d),
                _ => words::sheet::JOINED.to_string(),
            },
        )),
        (_, PairState::Expired) => {
            Some((icons::WAIT, "rejected", words::sheet::EXPIRED.to_string()))
        }
        (_, PairState::Failed) => Some((
            icons::PROB,
            "rejected",
            message.get().unwrap_or_else(|| words::FAILED.into()),
        )),
        _ => None,
    });
    let joined = Memo::new(move |_| state.get() == PairState::Joined);

    move || {
        c.pair.get().then(|| {
            let body = move || match end.get() {
                Some((icon, tone, text)) => view! {
                    <div class="orb-say" role="status"><Orb d=icon tone=tone size=72/><p>{text}</p></div>
                }
                .into_any(),
                None => view! {
                    {move || match stage.get() {
                        Stage::Showing(o) => view! {
                            <div class="pair-code" role="img" aria-label=words::CODE>
                                <div class="pair-qr" inner_html=o.svg></div>
                                <span class="pair-scan" aria-hidden="true"></span>
                            </div>
                        }.into_any(),
                        _ => view! { <div class="pair-code making" aria-busy="true"><span class="pair-shimmer"></span></div> }.into_any(),
                    }}
                    <div class="pair-left" class:soon=move || { secs.get() <= 20 }>
                        <b>{move || words::left(left(secs.get()))}</b>
                        <span class="pair-bar" aria-hidden="true"><i style=move || format!("--p: {}", f64::from(secs.get()) / 120.0)></i></span>
                    </div>
                    <p class="sub">{words::sheet::HOW}</p>
                    <p class="sub">{words::sheet::ONCE}</p>
                    <p class="sub">{words::sheet::SESSION}</p>
                }
                .into_any(),
            };
            let foot = move || match (end.with(Option::is_some), joined.get()) {
                (_, true) => view! {
                    <button class="btn lg pri grow" type="button" on:click=move |_| shut.close()>{words::DONE}</button>
                }
                .into_any(),
                (true, _) => view! {
                    <button class="btn lg pri grow" type="button" on:click=move |_| start()>{words::sheet::AGAIN}</button>
                    <button class="btn lg" type="button" on:click=move |_| shut.close()>{text::day::CLOSE}</button>
                }
                .into_any(),
                _ => view! {
                    <button class="btn lg pri grow" type="button" on:click=move |_| shut.close()>{words::DONE}</button>
                    <button class="btn lg" type="button" on:click=move |_| start()>{words::sheet::AGAIN}</button>
                }
                .into_any(),
            };
            view! {
                <Dialog title=words::sheet::TITLE.to_string() shut=shut width=440 class="pair" foot=Box::new(move || foot.into_any())>
                    {body}
                </Dialog>
            }
        })
    }
}

/// Opens the dialog (Settings → حساب).
pub fn open() {
    ctx().pair.set(true);
}
