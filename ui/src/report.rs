//! "Report a problem", from any screen: picture the window first, then ask what went wrong,
//! then save a zip (logs, attendance, note, picture) where the user chooses, for them to send
//! (asked 1405/09/25: "instead of sending email, just say, where to save … so people send
//! that"), or open a GitHub issue.

use dto::{DiagnosticsDto, ErrorDto, ReportVia};
use leptos::prelude::*;
use leptos::task::spawn_local;
use text::report as words;

use crate::api;
use crate::app::{Icon, ctx};

pub const ICON_REPORT: &str = "M5 21V4M5 4h11l-2 4 2 4H5";
/// A tray with an arrow down into it: save.
const ICON_SAVE: &str = "M12 4v11M7.5 10.5L12 15l4.5-4.5M4 15v4a1 1 0 0 0 1 1h14a1 1 0 0 0 1-1v-4";
/// A check in a circle: saved.
const ICON_SAVED: &str = "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM8 12.5l2.7 2.7L16 9.8";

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
        <button class="tbb" type="button" aria-label=text::settings::sync::REPORT title=words::TIP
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
            match api::report(&text, &r.screen, with_shot, via).await {
                // The save dialog closed without saving: back to the form as it was.
                Ok(d) if d.cancelled => result.set(None),
                answer => result.set(Some(answer)),
            }
            sending.set(false);
        });
    };

    let outcome = move || {
        result.get().map(|r| match r {
            Ok(d) if d.via == ReportVia::GitHub => view! {
                <div class=if d.chat_opened { "banner info" } else { "banner warn" }>
                    <span>
                        {if d.chat_opened {
                            words::saved::GITHUB
                        } else {
                            words::saved::GITHUB_CLOSED
                        }}
                        <span class="ltr">{d.path.clone()}</span>
                        {(!d.chat_opened).then(|| view! { " — " <span class="ltr">{d.to.clone()}</span> })}
                    </span>
                </div>
            }.into_any(),
            Ok(d) => view! {
                <div class="banner info report-saved">
                    <span class="report-saved-ic" aria-hidden="true"><Icon d=ICON_SAVED/></span>
                    <span class="stack" style="gap: 4px">
                        <b>{words::saved::TITLE}</b>
                        <span class="ltr report-path">{d.path.clone()}</span>
                        <span>{if d.shown {
                            words::saved::FOLDER_OPEN
                        } else {
                            words::saved::FOLDER_CLOSED
                        }}{if d.to.is_empty() {
                            words::saved::SEND_YOURSELF.to_string()
                        } else {
                            words::saved::send_to(d.to)
                        }}</span>
                    </span>
                </div>
            }.into_any(),
            Err(e) => view! { <div class="banner" role="alert">{api::error_text(&e)}</div> }.into_any(),
        })
    };

    move || {
        c.report.get().map(|r| {
            let picture = match r.shot.clone() {
                Ok(url) => view! {
                    <figure class="shot"><img src=url alt=words::form::PICTURE/></figure>
                    <label class="check">
                        <input type="checkbox" prop:checked=move || attach.get()
                            on:change=move |e| attach.set(event_target_checked(&e))/>
                        {words::form::WITH_PICTURE}
                    </label>
                }.into_any(),
                Err(e) => view! {
                    <div class="banner warn"><span>{words::form::NO_PICTURE} <span class="ltr">{e}</span></span></div>
                }.into_any(),
            };
            let done = move || matches!(result.get(), Some(Ok(_)));
            view! {
                <div class="modal-bg" on:click=move |_| close()>
                    <div class="modal" role="dialog" aria-modal="true" aria-labelledby="report-title"
                        on:click=|e| e.stop_propagation()>
                        <header class="stack" style="gap: 4px">
                            <h2 id="report-title" class="mt">{text::settings::sync::REPORT}</h2>
                            <p class="sub">{words::form::NOTE}</p>
                        </header>
                        {picture}
                        <label class="stack" style="gap: 6px">
                            <span class="v">{words::form::WHAT}</span>
                            <textarea class="input area" rows="4" autofocus
                                placeholder=words::form::EXAMPLE
                                prop:value=move || note.get()
                                on:input=move |e| note.set(event_target_value(&e))></textarea>
                        </label>
                        {outcome}
                        <div class="acts" style="justify-content: flex-end">
                            {move || if done() {
                                view! { <button class="btn pri" type="button" on:click=move |_| close()>{text::day::CLOSE}</button> }.into_any()
                            } else {
                                let (r2, r3) = (r.clone(), r.clone());
                                view! {
                                    <button class="btn" type="button" style="margin-inline-end: auto" disabled=move || sending.get() on:click=move |_| close()>{text::calendar::menu::CANCEL}</button>
                                    <button class="btn" type="button" disabled=move || sending.get()
                                        on:click=move |_| send(r3.clone(), ReportVia::GitHub)>
                                        {words::form::GITHUB}
                                    </button>
                                    <button class="btn pri" type="button" disabled=move || sending.get()
                                        on:click=move |_| send(r2.clone(), ReportVia::Save)>
                                        <Icon d=ICON_SAVE/>{words::form::SAVE}
                                    </button>
                                    <Show when=move || sending.get()><span class="sub">{text::reports::export::MAKING}</span></Show>
                                }.into_any()
                            }}
                        </div>
                    </div>
                </div>
            }
        })
    }
}
