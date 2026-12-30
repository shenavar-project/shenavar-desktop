//! Connect to the attendance system: its address, the personnel number and the password. What it
//! answers (a test, or the sign-in itself) comes in one row under the fields, and the main button
//! is always the next thing to do: sign in, test again, or report a certificate it won't take.

use dto::{ConnectionProblem, ConnectionTestDto};
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::components::A;
use leptos_router::hooks::use_navigate;
use text::setup as words;
use words::page as w;

use crate::app::{CertSwitch, ctx};
use crate::dialog::{Dialog, Shut};
use crate::fold::Unfold;
use crate::glass::Logo;
use crate::icons::{self, Icon};
use crate::{api, format, report};

/// What the row under the fields says.
#[derive(Clone, PartialEq)]
enum Answer {
    Testing,
    Good(&'static str),
    /// It didn't work: why, a word more, and the technical detail.
    Bad(Fail, String, &'static str, Option<String>),
}

/// What is wrong, as far as the next step goes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Fail {
    /// No answer from it: test again.
    Connection,
    Certificate,
    /// The number or the password: fix it and sign in.
    Account,
}

/// The main button.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Next {
    SignIn,
    TestAgain,
    Report,
}

fn next(answer: Option<&Answer>, any_certificate: bool) -> Next {
    match answer {
        Some(Answer::Bad(Fail::Connection, ..)) => Next::TestAgain,
        Some(Answer::Bad(Fail::Certificate, ..)) if !any_certificate => Next::Report,
        _ => Next::SignIn,
    }
}

/// The connection test's answer in a phrase.
fn read(t: ConnectionTestDto, user: &str) -> Answer {
    let bad = |f, text: &str, note| Answer::Bad(f, text.to_string(), note, t.detail.clone());
    if t.reachable {
        return if t.user_known == Some(false) {
            let user = format::fa(user.trim());
            Answer::Bad(Fail::Account, w::user_unknown(user), "", None)
        } else if t.tls_unchecked {
            Answer::Good(w::UNCHECKED)
        } else {
            Answer::Good(w::SECURE)
        };
    }
    match t.problem {
        Some(ConnectionProblem::BadUrl) => bad(Fail::Connection, words::test::BAD_ADDRESS, ""),
        Some(ConnectionProblem::Certificate) => bad(Fail::Certificate, w::CERTIFICATE, ""),
        Some(ConnectionProblem::Server) => bad(Fail::Connection, words::test::SERVER, ""),
        Some(ConnectionProblem::NotElmo) => bad(Fail::Connection, words::test::NOT_ELMO, ""),
        Some(ConnectionProblem::Unreachable) => {
            bad(Fail::Connection, w::UNREACHABLE, w::UNREACHABLE_NOTE)
        }
        Some(ConnectionProblem::Unknown) | None => bad(Fail::Connection, words::test::UNKNOWN, ""),
    }
}

#[component]
pub fn Setup() -> impl IntoView {
    let c = ctx();
    let base_url = RwSignal::new(String::new());
    let username = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let answer = RwSignal::new(None::<Answer>);
    // Signed in elsewhere (the new system allows one session): asks before ending that one.
    let taken = RwSignal::new(false);
    // The test under way: a later one, or «انصراف», leaves its answer behind.
    let run = StoredValue::new(0u32);
    let navigate = use_navigate();

    // Prefill from the current status once it arrives.
    Effect::new(move |_| {
        if let Some(Ok(s)) = c.status.get() {
            if base_url.get_untracked().is_empty() {
                base_url.set(s.base_url.clone());
            }
            if username.get_untracked().is_empty()
                && let Some(u) = s.username
            {
                username.set(u);
            }
        }
    });

    // `force`: end the user's session elsewhere, after they said so.
    let attempt = Callback::new(move |force: bool| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        run.update_value(|n| *n += 1);
        answer.set(None);
        let navigate = navigate.clone();
        spawn_local(async move {
            let refused = |e: &dto::ErrorDto, f| Answer::Bad(f, api::error_text(e), "", None);
            let current = match c.status.get_untracked() {
                Some(Ok(s)) => s.base_url,
                _ => String::new(),
            };
            let url = base_url
                .get_untracked()
                .trim()
                .trim_end_matches('/')
                .to_string();
            if url != current
                && let Err(e) = api::set_base_url(&url).await
            {
                answer.set(Some(refused(&e, Fail::Connection)));
                busy.set(false);
                return;
            }
            let r = api::login(&username.get_untracked(), &password.get_untracked(), force).await;
            // Kept while the user decides whether to end the other session.
            let wait = matches!(&r, Err(e) if e.code == dto::ErrorCode::SessionTaken);
            if !wait {
                password.set(String::new());
            }
            match r {
                Ok(s) => {
                    // A first login shows the welcome slides (`tour`).
                    c.joined.set(true);
                    // A refetch keeps showing the old status (no account) until it lands, and
                    // the shell would send us straight back here. Use the one login returned.
                    c.status.set(Some(Ok(s)));
                    c.refresh();
                    navigate("/", Default::default());
                }
                Err(_) if wait => taken.set(true),
                // No way through: the test knows why (an address, the network, a certificate).
                Err(e) if matches!(e.code, dto::ErrorCode::Network | dto::ErrorCode::Server) => {
                    let why = api::connection_test(&url, "").await.map(|t| read(t, ""));
                    answer.set(Some(match why {
                        Ok(a @ Answer::Bad(..)) => a,
                        _ => refused(&e, Fail::Connection),
                    }));
                }
                Err(e) => answer.set(Some(refused(&e, Fail::Account))),
            }
            busy.try_set(false);
        });
    });

    // Read-only: no password is sent, so a test never counts as a failed login.
    let test = move || {
        run.update_value(|n| *n += 1);
        let mine = run.get_value();
        answer.set(Some(Answer::Testing));
        spawn_local(async move {
            let url = base_url.get_untracked();
            let user = username.get_untracked();
            let r = api::connection_test(url.trim().trim_end_matches('/'), &user).await;
            if run.try_get_value() == Some(mine) {
                answer.set(Some(match r {
                    Ok(t) => read(t, &user),
                    Err(e) => Answer::Bad(Fail::Connection, api::error_text(&e), "", None),
                }));
            }
        });
    };
    let stop = move || {
        run.update_value(|n| *n += 1);
        answer.set(None);
    };

    let any_certificate =
        Memo::new(move |_| matches!(c.status.get(), Some(Ok(s)) if s.accept_invalid_certs));
    let testing = Memo::new(move |_| answer.with(|a| a == &Some(Answer::Testing)));
    let step = Memo::new(move |_| answer.with(|a| next(a.as_ref(), any_certificate.get())));
    let bad_certificate = Memo::new(move |_| {
        any_certificate.get()
            || answer.with(|a| matches!(a, Some(Answer::Bad(Fail::Certificate, ..))))
    });
    let is_mock =
        Memo::new(move |_| base_url.with(|u| u.contains("127.0.0.1") || u.contains("localhost")));
    // There is an account already: this is a change of it, and it can be left.
    let has_account =
        Memo::new(move |_| matches!(c.status.get(), Some(Ok(s)) if s.username.is_some()));

    let field = move |id: &'static str,
                      label: &'static str,
                      note: &'static str,
                      kind: &'static str,
                      complete: &'static str,
                      value: RwSignal<String>| {
        view! {
            <div class="row">
                <label class="lbl" for=id>
                    <span>{label}</span>
                    {(!note.is_empty()).then(|| view! { <span class="hint">{note}</span> })}
                </label>
                <input class="input ltr" id=id type=kind autocomplete=complete required
                    placeholder=if id == "baseurl" { "https://" } else { "" }
                    prop:value=move || value.get() on:input=move |e| value.set(event_target_value(&e))/>
            </div>
        }
    };

    view! {
        <div class="win setup-win">
        // The bar chosen in Settings, here too: without it an undecorated window couldn't be
        // moved or closed before signing in.
        {move || c.own_bar.get().then(|| view! { <crate::titlebar::TitleBar/> })}
        <div class="setup">
            <crate::glass::Sea waves=true/>
            // The winter and fall skins' falling snow and leaves, as on the other screens.
            <crate::season::SeasonFx/>
            // Reports before any login: "login doesn't work" is the likeliest report.
            <div class="setup-top">
                <Show when=move || has_account.get()>
                    <A href="/" attr:class="btn round" attr:aria-label=text::calendar::menu::CANCEL attr:title=text::calendar::menu::CANCEL>
                        <Icon d=icons::BACK/>
                    </A>
                </Show>
                <nav class="tbg glass" aria-label=text::shell::TOOLS>
                    <button class="tbb" type="button" aria-label=text::settings::sync::REPORT title=text::settings::sync::REPORT
                        disabled=move || c.capturing.get() on:click=move |_| report::open()>
                        <Icon d=icons::FLAG/>
                    </button>
                    <crate::info::InfoButton fixed=&crate::info::SETUP/>
                </nav>
            </div>
            <form class="opening" aria-label=words::TITLE
                on:submit=move |e: leptos::ev::SubmitEvent| { e.prevent_default(); attempt.run(false) }>
                <Logo size=72/>
                <h1 class="lt">{w::HEADING}</h1>
                <div class="grp">
                    {field("baseurl", words::ADDRESS, "", "url", "url", base_url)}
                    {field("user", text::settings::account::PERSONNEL_NO, "", "text", "username", username)}
                    {field("pass", words::PASSWORD, w::PASSWORD_NOTE, "password", "current-password", password)}
                </div>
                <Show when=move || is_mock.get()><p class="sub">{words::MOCK_NOTE}</p></Show>
                <Unfold open=Signal::derive(move || answer.with(Option::is_some))>
                    <div class="grp"><Said answer=answer/></div>
                </Unfold>
                <Unfold open=bad_certificate>
                    <div class="grp"><CertSwitch note=w::CERTIFICATE_NOTE/></div>
                </Unfold>
                <div class="first-acts">
                    {move || match step.get() {
                        Next::SignIn => view! {
                            <button class="btn lg pri grow" type="submit" disabled=move || busy.get() || testing.get()>
                                {move || busy.get().then(|| view! { <span class="spin light" aria-hidden="true"></span> })}
                                <span class="swap">{move || if busy.get() { words::button::SIGNING_IN } else { words::button::SIGN_IN }}</span>
                            </button>
                        }.into_any(),
                        Next::TestAgain => view! {
                            <button class="btn lg pri grow" type="button" on:click=move |_| test()><span class="swap">{w::TEST_AGAIN}</span></button>
                        }.into_any(),
                        Next::Report => view! {
                            <button class="btn lg pri grow" type="button" disabled=move || c.capturing.get()
                                on:click=move |_| report::open()><span class="swap">{text::settings::sync::REPORT}</span></button>
                        }.into_any(),
                    }}
                    {move || if testing.get() {
                        view! {
                            <button class="btn lg" type="button" on:click=move |_| stop()><span class="swap">{text::calendar::menu::CANCEL}</span></button>
                        }.into_any()
                    } else if step.get() == Next::TestAgain {
                        view! {
                            <button class="btn lg" type="submit" disabled=move || busy.get()><span class="swap">{words::button::SIGN_IN}</span></button>
                        }.into_any()
                    } else {
                        view! {
                            <button class="btn lg" type="button" title=words::TEST_NOTE disabled=move || busy.get()
                                on:click=move |_| test()><span class="swap">{words::button::TEST}</span></button>
                        }.into_any()
                    }}
                </div>
            </form>
        </div>
        </div>
        <Show when=move || taken.get()>
            {move || {
                let shut = Shut::new(move || taken.set(false));
                view! {
                    <Dialog title=w::TAKEN_TITLE.to_string() shut width=440 foot=Box::new(move || view! {
                        <button class="btn lg pri grow" type="button" data-focus="" on:click=move |_| shut.then(move || attempt.run(true))>
                            {words::button::CLOSE_OTHER}
                        </button>
                        <button class="btn lg" type="button" on:click=move |_| shut.close()>{text::calendar::menu::CANCEL}</button>
                    }.into_any())>
                        <p class="sub">{w::TAKEN}</p>
                    </Dialog>
                }
            }}
        </Show>
    }
}

/// The row that answers: a ring while it asks, then a check or a warning drawn in its place.
#[component]
fn Said(answer: RwSignal<Option<Answer>>) -> impl IntoView {
    // While the row folds away it keeps the words it had.
    let last = Memo::new(move |before: Option<&Option<Answer>>| {
        answer.get().or_else(|| before.cloned().flatten())
    });
    view! {
        <div class="row said" role="status" aria-live="polite">
            {move || last.get().map(|a| match a {
                Answer::Testing => view! {
                    <span class="said-m"><span class="spin" aria-hidden="true"></span></span>
                    <span class="lbl swap">{words::button::TESTING}</span>
                }.into_any(),
                Answer::Good(text) => view! {
                    <span class="said-m good"><Icon d=icons::CHECK/></span>
                    <span class="lbl swap">{text}</span>
                }.into_any(),
                Answer::Bad(_, text, note, detail) => view! {
                    <span class="said-m bad"><Icon d=icons::PROB/></span>
                    <span class="lbl swap">
                        <span>{text}</span>
                        {(!note.is_empty()).then(|| view! { <span class="hint">{note}</span> })}
                        {detail.map(|d| view! { <span class="hint ltr said-d">{d}</span> })}
                    </span>
                }.into_any(),
            })}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_of(json: &str) -> ConnectionTestDto {
        serde_json::from_str(json).expect("a test's answer")
    }

    #[test]
    fn the_next_step_follows_the_answer() {
        let ok = read(
            test_of(r#"{"version":1,"reachable":true,"user_known":true}"#),
            "12345",
        );
        assert!(ok == Answer::Good(w::SECURE));
        assert!(next(Some(&ok), false) == Next::SignIn);
        let away = read(
            test_of(r#"{"version":1,"reachable":false,"problem":"unreachable"}"#),
            "",
        );
        assert!(next(Some(&away), false) == Next::TestAgain);
        let cert = read(
            test_of(r#"{"version":1,"reachable":false,"problem":"certificate"}"#),
            "",
        );
        assert!(next(Some(&cert), false) == Next::Report);
        // The switch is on now: signing in is worth a try.
        assert!(next(Some(&cert), true) == Next::SignIn);
        assert!(next(None, false) == Next::SignIn);
    }

    #[test]
    fn an_unknown_number_is_named() {
        let a = read(
            test_of(r#"{"version":1,"reachable":true,"user_known":false}"#),
            " 12345 ",
        );
        let Answer::Bad(Fail::Account, text, ..) = a else {
            panic!("not about the account");
        };
        assert!(text.contains(&format::fa("12345")), "{text}");
    }
}
