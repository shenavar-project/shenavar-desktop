//! "Report a problem", from any screen: picture the window first, then ask what went wrong,
//! then hand a zip (logs, attendance, note, picture) to the user's mail client.

use dto::{DiagnosticsDto, ErrorDto, ReportVia};
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::api;
use crate::app::{Icon, ctx};

pub const ICON_REPORT: &str = "M5 21V4M5 4h11l-2 4 2 4H5";

/// The dialog's state while it is open.
#[derive(Clone)]
pub struct Open {
    /// The preview (`data:` URL), or why there is no picture.
    pub shot: Result<String, String>,
    /// The route it was opened from.
    pub screen: String,
}

fn route() -> String {
    web_sys::window()
        .and_then(|w| w.location().pathname().ok())
        .unwrap_or_default()
}

/// Takes the picture, then opens the dialog (so the dialog isn't in it).
pub fn open() {
    let c = ctx();
    if c.capturing.get_untracked() || c.report.get_untracked().is_some() {
        return;
    }
    c.capturing.set(true);
    let screen = route();
    spawn_local(async move {
        let shot = api::capture_window()
            .await
            .map(|s| s.data_url)
            .map_err(|e| e.message);
        c.capturing.set(false);
        c.report.set(Some(Open { shot, screen }));
    });
}

/// The toolbar's report button.
#[component]
pub fn ReportButton() -> impl IntoView {
    let c = ctx();
    view! {
        <button class="tbb" type="button" aria-label="گزارش مشکل" title="گزارش مشکل (همراه تصویر این صفحه)"
            disabled=move || c.capturing.get()
            on:click=move |_| open()>
            <Icon d=ICON_REPORT/>
        </button>
    }
}

/// Mounted once for the whole app; shows while `ctx().report` is set.
#[component]
pub fn ReportDialog() -> impl IntoView {
    let c = ctx();
    let note = RwSignal::new(String::new());
    let attach = RwSignal::new(true);
    let sending = RwSignal::new(false);
    let result = RwSignal::new(None::<Result<DiagnosticsDto, ErrorDto>>);

    let close = move || {
        if sending.get_untracked() {
            return;
        }
        let sent = matches!(result.get_untracked(), Some(Ok(_)));
        c.report.set(None);
        note.set(String::new());
        attach.set(true);
        result.set(None);
        if !sent {
            spawn_local(async {
                let _ = api::discard_screenshot().await;
            });
        }
    };
    let _esc = window_event_listener(leptos::ev::keydown, move |e| {
        if e.key() == "Escape" && c.report.get_untracked().is_some() {
            close();
        }
    });

    let send = move |r: Open, via: ReportVia| {
        sending.set(true);
        let with_shot = attach.get_untracked() && r.shot.is_ok();
        let text = note.get_untracked();
        spawn_local(async move {
            result.set(Some(api::report(&text, &r.screen, with_shot, via).await));
            sending.set(false);
        });
    };

    let outcome = move || {
        result.get().map(|r| match r {
            Ok(d) if d.via == ReportVia::GitHub => view! {
                <div class=if d.chat_opened { "banner info" } else { "banner warn" }>
                    <span>
                        {if d.chat_opened {
                            "صفحه‌ی مشکل تازه در GitHub و پوشه‌ی گزارش باز شدند. مشکل را آنجا بنویس. مشکل‌های GitHub را همه می‌بینند و فایل zip ترددهایت را دارد؛ فقط اگر خواستی پیوستش کن: "
                        } else {
                            "GitHub باز نشد، ولی پوشه‌ی گزارش باز شد. این نشانی را باز کن: "
                        }}
                        <span class="ltr">{d.path.clone()}</span>
                        {(!d.chat_opened).then(|| view! { " — " <span class="ltr">{d.to.clone()}</span> })}
                    </span>
                </div>
            }.into_any(),
            Ok(d) if d.mail_opened => view! {
                <div class="banner info">
                    <span>{if d.to.is_empty() {
                        "ایمیل با فایل پیوست آماده است؛ گیرنده را بنویس و «ارسال» را بزن. اگر پیوست نبود، فایل اینجاست: ".to_string()
                    } else {
                        format!("ایمیل به {} با فایل پیوست آماده است؛ فقط «ارسال» را بزن. اگر پیوست نبود، فایل اینجاست: ", d.to)
                    }}<span class="ltr">{d.path.clone()}</span></span>
                </div>
            }.into_any(),
            Ok(d) => view! {
                <div class="banner warn">
                    <span>{format!("ایمیل{} باز شد، ولی برنامه ایمیلت پیوست نمی‌گیرد. این فایل را خودت پیوست کن (پوشه‌اش باز است): ", if d.to.is_empty() { String::new() } else { format!(" به {}", d.to) })}<span class="ltr">{d.path.clone()}</span></span>
                </div>
            }.into_any(),
            Err(e) => view! { <div class="banner" role="alert">{api::error_text(&e)}</div> }.into_any(),
        })
    };

    move || {
        c.report.get().map(|r| {
            let picture = match r.shot.clone() {
                Ok(url) => view! {
                    <figure class="shot"><img src=url alt="تصویر این صفحه"/></figure>
                    <label class="check">
                        <input type="checkbox" prop:checked=move || attach.get()
                            on:change=move |e| attach.set(event_target_checked(&e))/>
                        "تصویر این صفحه هم برود (ترددهایت در آن دیده می‌شود)"
                    </label>
                }.into_any(),
                Err(e) => view! {
                    <div class="banner warn"><span>"تصویر صفحه گرفته نشد؛ گزارش بی‌تصویر می‌رود. " <span class="ltr">{e}</span></span></div>
                }.into_any(),
            };
            let done = move || matches!(result.get(), Some(Ok(_)));
            view! {
                <div class="modal-bg" on:click=move |_| close()>
                    <div class="modal" role="dialog" aria-modal="true" aria-labelledby="report-title"
                        on:click=|e| e.stop_propagation()>
                        <header class="stack" style="gap: 4px">
                            <h2 id="report-title" class="mt">"گزارش مشکل"</h2>
                            <p class="sub">"لاگ‌ها، ترددهای دو ماه اخیر، توضیحت و تصویر این صفحه در یک فایل zip جمع می‌شود. رمز و نشست در آن نیست. پیام را خودت می‌فرستی."</p>
                        </header>
                        {picture}
                        <label class="stack" style="gap: 6px">
                            <span class="v">"چه اتفاقی افتاد؟"</span>
                            <textarea class="input area" rows="4" autofocus
                                placeholder="مثلاً: بعد از ورود، صفحه امروز خالی ماند."
                                prop:value=move || note.get()
                                on:input=move |e| note.set(event_target_value(&e))></textarea>
                        </label>
                        {outcome}
                        <div class="acts" style="justify-content: flex-end">
                            {move || if done() {
                                view! { <button class="btn pri" type="button" on:click=move |_| close()>"بستن"</button> }.into_any()
                            } else {
                                let (r2, r3) = (r.clone(), r.clone());
                                view! {
                                    <button class="btn" type="button" style="margin-inline-end: auto" disabled=move || sending.get() on:click=move |_| close()>"انصراف"</button>
                                    <button class="btn" type="button" disabled=move || sending.get()
                                        on:click=move |_| send(r3.clone(), ReportVia::GitHub)>
                                        "ثبت در GitHub"
                                    </button>
                                    <button class="btn pri" type="button" disabled=move || sending.get()
                                        on:click=move |_| send(r2.clone(), ReportVia::Email)>
                                        "ارسال با ایمیل"
                                    </button>
                                    <Show when=move || sending.get()><span class="sub">"در حال ساخت…"</span></Show>
                                }.into_any()
                            }}
                        </div>
                    </div>
                </div>
            }
        })
    }
}
