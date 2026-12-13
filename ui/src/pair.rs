//! «ورود در گوشی» (asked 1405/09/17: "login with QR code … when I scan it with my phone, it logs in
//! automatically, and make the QR code look like the Shenavar logo"). The dialog shows the code the
//! core makes (`api::pair_start`: Shenavar's colors, the icon in the middle, a one-time key, never
//! the password), counts down its two minutes, and turns into a check once a phone has taken it.
//! Closing it takes the code off (`api::pair_stop`), so the desktop stops listening.

use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::api;
use crate::app::ctx;
use crate::format::num;
use dto::{PairOfferDto, PairState};

#[derive(Clone)]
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
    let leaving = RwSignal::new(false);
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

    let close = move || {
        if leaving.get_untracked() {
            return;
        }
        leaving.set(true);
        stop_poll();
        spawn_local(async move {
            let _ = api::pair_stop().await;
        });
        set_timeout(
            move || {
                c.pair.set(false);
                leaving.set(false);
            },
            std::time::Duration::from_millis(160),
        );
    };

    // Opened: a fresh code each time.
    Effect::new(move |_| {
        if c.pair.get() {
            start();
        }
    });
    on_cleanup(stop_poll);
    let _esc = window_event_listener(leptos::ev::keydown, move |e| {
        if e.key() == "Escape" && c.pair.get_untracked() {
            close();
        }
    });
    let card = NodeRef::<leptos::html::Div>::new();
    Effect::new(move |_| {
        if let Some(el) = card.get() {
            let _ = el.focus();
        }
    });
    let trap = move |e: leptos::ev::KeyboardEvent| {
        if e.key() == "Tab"
            && let Some(el) = card.get_untracked()
        {
            crate::send::keep_focus_in(&el, &e);
        }
    };

    move || {
        c.pair.get().then(|| {
            let code = move || match stage.get() {
                Stage::Making => view! { <div class="pair-code making" aria-busy="true"><span class="pair-shimmer"></span></div> }.into_any(),
                Stage::Error(text) => view! {
                    <div class="pair-code dim"><span class="pair-mark" aria-hidden="true">"!"</span></div>
                    <p class="pair-error" role="alert">{text}</p>
                }.into_any(),
                Stage::Showing(o) => {
                    let svg = o.svg.clone();
                    view! {
                        <div class="pair-code" class:spent=move || state.get() != PairState::Waiting
                            role="img" aria-label="کد ورود؛ با گوشی اسکنش کن">
                            <div class="pair-qr" inner_html=svg></div>
                            <span class="pair-scan" aria-hidden="true"></span>
                            <Show when=move || state.get() == PairState::Joined>
                                <svg class="pair-done" viewBox="0 0 52 52" aria-hidden="true">
                                    <circle cx="26" cy="26" r="24"/>
                                    <path d="M15 27l7 7 15-16"/>
                                </svg>
                            </Show>
                        </div>
                    }.into_any()
                }
            };
            let line = move || match (stage.get(), state.get()) {
                (Stage::Showing(_), PairState::Waiting) => view! {
                    <p class="pair-left" aria-live="off">
                        <span class="pair-bar"><i style=move || format!("--p: {}", secs.get() as f64 / 120.0)></i></span>
                        {move || format!("{} مانده", left(secs.get()))}
                    </p>
                }.into_any(),
                (_, PairState::Joined) => view! {
                    <p class="pair-ok" role="status">
                        {move || match device.get() {
                            Some(d) if !d.is_empty() => format!("«{d}» وارد شد. کد دیگر کار نمی‌کند."),
                            _ => "گوشی وارد شد. کد دیگر کار نمی‌کند.".to_string(),
                        }}
                    </p>
                }.into_any(),
                (_, PairState::Expired) => view! { <p class="pair-warn" role="status">"کد منقضی شد. یک کد تازه بساز."</p> }.into_any(),
                (_, PairState::Failed) => view! {
                    <p class="pair-warn" role="status">{move || message.get().unwrap_or_else(|| "ورود با کد متوقف شد.".into())}</p>
                }.into_any(),
                _ => ().into_any(),
            };
            let again = move || {
                matches!(state.get(), PairState::Expired | PairState::Failed)
                    || matches!(stage.get(), Stage::Error(_))
            };
            view! {
                <div class="modal-bg pair-bg" class:leaving=move || leaving.get() on:click=move |_| close()>
                    <div class="modal pair-card" role="dialog" aria-modal="true" aria-labelledby="pair-title"
                        aria-describedby="pair-text" tabindex="-1" node_ref=card on:keydown=trap
                        on:click=|e| e.stop_propagation()>
                        <h2 id="pair-title" class="pair-title">"ورود در گوشی"</h2>
                        <p id="pair-text" class="pair-text">
                            "در شناور گوشی «ورود با کد QR» را بزن و این کد را اسکن کن. گوشی خودش وارد می‌شود و تنظیماتت هم با آن می‌رود."
                        </p>
                        {code}
                        {line}
                        <ul class="pair-notes">
                            <li>"گوشی و رایانه باید در یک شبکه باشند. اگر ویندوز درباره‌ی دسترسی شبکه پرسید، «اجازه» را بزن."</li>
                            <li>"کد یک‌بار مصرف است و دو دقیقه کار می‌کند. رمزت در کد نیست، ولی کد را به کسی نشان نده."</li>
                            <li>"سامانه‌ی جدید هر کاربر را فقط یک جا نگه می‌دارد؛ گوشی و رایانه نشست هم را می‌بندند و هر کدام خودش دوباره وارد می‌شود."</li>
                        </ul>
                        <div class="pair-acts">
                            <Show when=again>
                                <button class="btn" type="button" on:click=move |_| start()>"کد تازه"</button>
                            </Show>
                            <button class="btn pri" type="button" on:click=move |_| close()>
                                {move || if state.get() == PairState::Joined { "تمام" } else { "بستن" }}
                            </button>
                        </div>
                    </div>
                </div>
            }
        })
    }
}

/// Opens the dialog (Settings → حساب).
pub fn open() {
    ctx().pair.set(true);
}
