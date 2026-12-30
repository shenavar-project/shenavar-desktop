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
use crate::dialog::{Dialog, Shut};
use crate::fields::Switch;
use crate::fold::Unfold;
use crate::icons::Orb;

pub const ICON_REPORT: &str = crate::icons::FLAG;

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
    open_in(ctx());
}

/// [`open`], from where the context can't be read (a dialog that has just gone).
pub fn open_in(c: crate::app::Ctx) {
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
    move || c.report.get().map(|r| view! { <Form r/> })
}

#[component]
fn Form(r: Open) -> impl IntoView {
    let c = ctx();
    let note = RwSignal::new(String::new());
    let attach = RwSignal::new(true);
    let sending = RwSignal::new(false);
    let result = RwSignal::new(None::<Result<DiagnosticsDto, ErrorDto>>);
    let saved = Memo::new(move |_| result.with(|r| matches!(r, Some(Ok(_)))));
    let shut = Shut::held(
        move || {
            if !saved.get_untracked() {
                spawn_local(async {
                    let _ = api::discard_screenshot().await;
                });
            }
            c.report.set(None);
        },
        move || sending.get_untracked(),
    );
    let has_picture = r.shot.is_ok();
    let screen = StoredValue::new(r.screen.clone());
    let send = move |via: ReportVia| {
        sending.set(true);
        let with_picture = attach.get_untracked() && has_picture;
        let text = note.get_untracked();
        spawn_local(async move {
            match api::report(&text, &screen.get_value(), with_picture, via).await {
                // The save dialog closed without saving: back to the form as it was.
                Ok(d) if d.cancelled => result.set(None),
                answer => result.set(Some(answer)),
            }
            sending.set(false);
        });
    };
    let title = Signal::derive(move || {
        if saved.get() {
            words::saved::TITLE
        } else {
            text::settings::sync::REPORT
        }
        .to_string()
    });
    let shot = StoredValue::new(r.shot);
    let body = move || {
        match result.get() {
        Some(Ok(d)) => done(d).into_any(),
        _ => view! {
            <div>
                <label class="cap" for="report-note">{words::form::WHAT}</label>
                <textarea class="input area" id="report-note" rows="3" data-focus="" placeholder=words::form::EXAMPLE
                    prop:value=move || note.get() on:input=move |e| note.set(event_target_value(&e))></textarea>
            </div>
            <div class="grp">
                {match shot.get_value() {
                    Ok(url) => view! { <Picture url attach/> }.into_any(),
                    Err(e) => view! {
                        <div class="row said">
                            <span class="said-m bad"><Icon d=crate::icons::PROB/></span>
                            <span class="lbl"><span>{words::form::NO_PICTURE}</span><span class="hint ltr">{e}</span></span>
                        </div>
                    }.into_any(),
                }}
            </div>
            {result.with(|r| match r {
                Some(Err(e)) => Some(view! { <div class="banner" role="alert">{api::error_text(e)}</div> }),
                _ => None,
            })}
            <p class="sub">{words::form::NOTE}</p>
        }
        .into_any(),
    }
    };
    let foot = move || {
        if saved.get() {
            return view! { <button class="btn lg pri grow" type="button" on:click=move |_| shut.close()>{words::saved::DONE}</button> }.into_any();
        }
        view! {
            <button class="btn lg pri grow" type="button" disabled=move || sending.get() on:click=move |_| send(ReportVia::Save)>
                {move || sending.get().then(|| view! { <span class="spin light" aria-hidden="true"></span> })}
                {move || if sending.get() { text::reports::export::MAKING } else { words::form::SAVE }}
            </button>
            <button class="btn lg" type="button" disabled=move || sending.get() on:click=move |_| send(ReportVia::GitHub)>
                {words::form::GITHUB}
            </button>
        }
        .into_any()
    };
    view! {
        <Dialog title=title shut=shut width=480 class="report" foot=Box::new(move || foot.into_any())>{body}</Dialog>
    }
}

/// The picture that goes along: small beside its switch, and whole when pressed, so nobody sends
/// a page they haven't seen.
#[component]
fn Picture(url: String, attach: RwSignal<bool>) -> impl IntoView {
    let whole = RwSignal::new(false);
    let large = url.clone();
    view! {
        <div class="row" class:off=move || !attach.get()>
            <span class="shot-row">
                <button class="shot-s" type="button" aria-label=words::form::PICTURE aria-expanded=move || whole.get().to_string()
                    on:click=move |_| whole.update(|w| *w = !*w)><img src=url alt=""/></button>
                <span class="lbl"><span>{words::form::PICTURE}</span><span class="hint">{words::form::PICTURE_HINT}</span></span>
            </span>
            <Switch on=attach label=words::form::PICTURE set=move |on: bool| attach.set(on)/>
        </div>
        <Unfold open=whole>
            <img class="shot-l" src=large alt=words::form::PICTURE/>
        </Unfold>
    }
}

/// Saved, or handed to GitHub: where the file is and what to do with it.
fn done(d: DiagnosticsDto) -> impl IntoView {
    let github = d.via == ReportVia::GitHub;
    let good = !github || d.chat_opened;
    let what = match (github, d.chat_opened) {
        (true, true) => words::saved::GITHUB.to_string(),
        (true, false) => words::saved::GITHUB_CLOSED.to_string(),
        _ if d.to.is_empty() => words::saved::SEND_YOURSELF.to_string(),
        _ => words::saved::send_to(d.to.clone()),
    };
    view! {
        <div class="orb-say">
            <Orb d=if good { crate::icons::CHECK } else { crate::icons::PROB } tone=if good { "approved" } else { "warn" } size=64/>
            <p role="status">{what}</p>
            {(github && !d.chat_opened).then(|| view! { <span class="copyable ltr">{d.to.clone()}</span> })}
        </div>
        <div class="grp"><div class="row">
            <span class="lbl">
                <span>{if d.shown { words::saved::FOLDER_OPEN } else { words::saved::FOLDER_CLOSED }}</span>
                <span class="hint ltr copyable report-path">{d.path.clone()}</span>
            </span>
        </div></div>
    }
}
