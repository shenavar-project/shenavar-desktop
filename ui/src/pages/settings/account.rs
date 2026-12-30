//! «حساب و همگام‌سازی»: who is signed in and where, the phone, the updates, the sync, the
//! certificate, and the report.

use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::components::A;
use leptos_router::hooks::use_navigate;
use text::settings as words;

use super::{Label, SwitchRow, choices, hint, of, save};
use crate::app::{CertSwitch, ctx, sync_now};
use crate::dialog::{Dialog, Shut};
use crate::fields::Select;
use crate::{api, format, report};
use dto::LinkDto;

#[component]
pub fn Account() -> impl IntoView {
    let c = ctx();
    let server = of(c, String::new(), |s| s.base_url.clone());
    let username = of(c, None, |s| s.username.clone());
    let name = of(c, None, |s| s.full_name.clone());
    let logged_in = of(c, true, |s| s.logged_in);
    let version = of(c, String::new(), |s| s.app_version.clone());
    let last = of(c, None, |s| s.last_sync);
    let error = of(c, None, |s| s.last_error.clone());
    let clock = of(c, String::new(), |s| {
        format!(
            "{} · {}",
            format::weekday_day(s.today),
            format::clock(s.now)
        )
    });
    let poll = of(c, 15, |s| s.poll_minutes);
    let close_other = of(c, true, |s| s.close_other_session);
    let leaving = RwSignal::new(false);
    view! {
        <div class="set-col">
            <section>
                <h2 class="cap">{words::tab::ACCOUNT_SHORT}</h2>
                <div class="grp">
                    <div class="row"><span>{words::account::SYSTEM}</span><b class="v ltr">{move || server.get()}</b></div>
                    {move || username.get().map(|u| view! {
                        <div class="row"><span>{words::account::USER}</span><b class="v" title=u.clone()>{name.get().unwrap_or_else(|| u.clone())}</b></div>
                    })}
                    <Show when=move || !logged_in.get()>
                        <div class="row"><span class="st"><span class="dot missing"></span>{words::account::SIGNED_OUT}</span></div>
                    </Show>
                    <div class="row set-acts">
                        <A href="/setup" attr:class="btn">{words::account::CHANGE}</A>
                        <Show when=move || username.get().is_some()>
                            <button class="btn bad" type="button" on:click=move |_| leaving.set(true)>{words::account::SIGN_OUT}</button>
                        </Show>
                    </div>
                </div>
            </section>
            <Show when=move || logged_in.get()>
                <section>
                    <h2 class="cap">{words::account::PHONE}</h2>
                    <div class="grp">
                        <div class="row">
                            <Label text=words::account::PHONE_ROW hint=hint(words::account::PHONE_NOTE)/>
                            <button class="btn" type="button" on:click=move |_| crate::pair::open()>{words::account::PHONE_BUTTON}</button>
                        </div>
                        <Phones/>
                    </div>
                </section>
            </Show>
            <section>
                <h2 class="cap">{words::sync::UPDATE}</h2>
                <div class="grp">
                    <crate::update::UpdateRows/>
                    <div class="row">
                        <span>{move || words::sync::version_n(format::fa(&version.get()))}</span>
                        <A href="/changes" attr:class="btn">{words::sync::CHANGES}</A>
                    </div>
                </div>
            </section>
        </div>
        <div class="set-col">
            <section>
                <h2 class="cap">{words::sync::BUTTON}</h2>
                <div class="grp">
                    <div class="row">
                        <span class="lbl">
                            <span>{move || match last.get() {
                                Some(t) => {
                                    // Said again as time goes by.
                                    c.status.track();
                                    words::sync::last(format::ago((js_sys::Date::now() / 1000.0) as i64 - t))
                                }
                                None => words::sync::NEVER.into(),
                            }}</span>
                            {move || error.get().map(|e| view! {
                                <span class="hint bad" title=words::sync::LAST_ERROR>{e}</span>
                            })}
                        </span>
                        <button class="btn" type="button" disabled=move || c.syncing.get() on:click=move |_| sync_now()>
                            {move || if c.syncing.get() {
                                view! { <span class="spin" aria-hidden="true"></span>{words::sync::RUNNING} }.into_any()
                            } else {
                                words::sync::BUTTON.into_any()
                            }}
                        </button>
                    </div>
                    <div class="row">
                        <Label text=words::sync::AUTO/>
                        <Select id="poll-minutes" label=words::sync::AUTO width="130px"
                            options=choices(&[5, 10, 15, 30, 60], |m| words::sync::every_minutes(format::num(m)))
                            value=Signal::derive(move || poll.get().to_string())
                            on_change=Callback::new(move |v: String| if let Ok(m) = v.parse::<u32>() {
                                save(c, async move { api::set_poll_minutes(m).await });
                            })/>
                    </div>
                    <SwitchRow text=words::sync::OTHER_SESSION hint=hint(words::sync::OTHER_SESSION_NOTE) on=close_other
                        set=move |on: bool| save(c, async move { api::set_close_other_session(on).await })/>
                    <div class="row"><span>{words::sync::CLOCK}</span><b class="v">{move || clock.get()}</b></div>
                </div>
            </section>
            <section>
                <h2 class="cap">{words::sync::SECURITY}</h2>
                <div class="grp"><CertSwitch/></div>
            </section>
            <section>
                <h2 class="cap">{words::sync::SUPPORT}</h2>
                <div class="grp">
                    <div class="row">
                        <Label text=words::sync::REPORT hint=hint(words::sync::REPORT_NOTE)/>
                        <button class="btn" type="button" disabled=move || c.capturing.get() on:click=move |_| report::open()>
                            {words::sync::REPORT_BUTTON}
                        </button>
                    </div>
                </div>
            </section>
        </div>
        <Show when=move || leaving.get()><SignOut open=leaving/></Show>
    }
}

/// The phones that keep the same notes, each with its last exchange and a way to end it.
#[component]
fn Phones() -> impl IntoView {
    let c = ctx();
    let phones = RwSignal::new(Vec::<LinkDto>::new());
    let ending = RwSignal::new(None::<LinkDto>);
    Effect::new(move |_| {
        c.epoch.track();
        spawn_local(async move {
            if let Ok(l) = api::links().await {
                phones.try_set(l.links);
            }
        });
    });
    let row = move |id: String| {
        let of = {
            let id = id.clone();
            Memo::new(move |_| phones.with(|p| p.iter().find(|l| l.id == id).cloned()))
        };
        let name = move || of.get().and_then(|l| l.name);
        let last = move || {
            // Said again as time goes by.
            c.status.track();
            match of.get().and_then(|l| l.last) {
                Some(t) => words::account::linked_last(format::ago(
                    (js_sys::Date::now() / 1000.0) as i64 - t,
                )),
                None => words::account::LINKED_NEVER.into(),
            }
        };
        view! {
            <div class="row">
                <span class="lbl">
                    <span>{move || name().unwrap_or_else(|| words::account::LINKED.into())}</span>
                    <span class="hint">{last}</span>
                </span>
                <button class="btn" type="button" on:click=move |_| ending.set(of.get_untracked())>{words::account::UNLINK}</button>
            </div>
        }
    };
    view! {
        <For each=move || phones.get().into_iter().map(|l| l.id) key=String::clone children=row/>
        {move || ending.get().map(|l| view! { <Unlink phone=l open=ending phones=phones/> })}
    }
}

/// Asked first: linking again takes a new code.
#[component]
fn Unlink(
    phone: LinkDto,
    open: RwSignal<Option<LinkDto>>,
    phones: RwSignal<Vec<LinkDto>>,
) -> impl IntoView {
    let c = ctx();
    let shut = Shut::new(move || open.set(None));
    let id = StoredValue::new(phone.id);
    let end = move |_| {
        spawn_local(async move {
            match api::unlink(&id.get_value()).await {
                Ok(l) => shut.then(move || phones.set(l.links)),
                Err(e) => crate::app::toast_to(c.toast, api::error_text(&e)),
            }
        });
    };
    view! {
        <Dialog title=words::account::UNLINK_TITLE.to_string() shut=shut width=400 foot=Box::new(move || view! {
            <button class="btn pri" type="button" on:click=end>{words::account::UNLINK}</button>
            <button class="btn" type="button" on:click=move |_| shut.close()>{text::noted::CANCEL}</button>
        }.into_any())>
            <p class="under in">{words::account::UNLINK_TEXT}</p>
        </Dialog>
    }
}

/// Asked first: the notes and the days left out are in no system, at most on a linked phone.
#[component]
fn SignOut(open: RwSignal<bool>) -> impl IntoView {
    let c = ctx();
    let navigate = use_navigate();
    let shut = Shut::new(move || open.set(false));
    let out = move |_| {
        let navigate = navigate.clone();
        spawn_local(async move {
            match api::logout().await {
                // Shown signed out at once: a refetch would show the old one meanwhile.
                Ok(s) => {
                    c.status.set(Some(Ok(s)));
                    c.refresh();
                    shut.then(move || navigate("/setup", Default::default()));
                }
                Err(e) => crate::app::toast_to(c.toast, api::error_text(&e)),
            }
        });
    };
    view! {
        <Dialog title=words::account::SIGN_OUT_TITLE.to_string() shut=shut width=400 foot=Box::new(move || view! {
            <button class="btn pri" type="button" on:click=out>{words::account::SIGN_OUT}</button>
            <button class="btn" type="button" on:click=move |_| shut.close()>{text::noted::CANCEL}</button>
        }.into_any())>
            <p class="under in">{words::account::SIGN_OUT_TEXT}</p>
        </Dialog>
    }
}
