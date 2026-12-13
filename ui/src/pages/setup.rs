//! Connect to the attendance system: server, personnel number, password.

use dto::{ConnectionProblem, ConnectionTestDto};
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::hooks::use_navigate;

use crate::app::{CertSwitch, CertWarning, Icon, ctx};
use crate::{api, format, report};

#[component]
pub fn Setup() -> impl IntoView {
    let c = ctx();
    let base_url = RwSignal::new(String::new());
    let username = RwSignal::new(String::new());
    let password = RwSignal::new(String::new());
    let busy = RwSignal::new(false);
    let error = RwSignal::new(None::<String>);
    // Signed in elsewhere (the new system allows one session): asks before ending that one.
    let taken = RwSignal::new(false);
    let testing = RwSignal::new(false);
    let tested = RwSignal::new(None::<Result<ConnectionTestDto, String>>);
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
        busy.set(true);
        error.set(None);
        taken.set(false);
        let navigate = navigate.clone();
        spawn_local(async move {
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
                error.set(Some(api::error_text(&e)));
                busy.set(false);
                return;
            }
            let r = api::login(&username.get_untracked(), &password.get_untracked(), force).await;
            // Kept while the user decides whether to end the other session.
            let wait = matches!(&r, Err(e) if e.code == dto::ErrorCode::SessionTaken);
            if !wait {
                password.set(String::new());
            }
            busy.set(false);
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
                Err(e) => {
                    taken.set(e.code == dto::ErrorCode::SessionTaken);
                    error.set(Some(api::error_text(&e)));
                }
            }
        });
    });

    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        attempt.run(false);
    };

    // Read-only: no password is sent, so a test never counts as a failed login.
    let test = move |_| {
        testing.set(true);
        tested.set(None);
        spawn_local(async move {
            let url = base_url.get_untracked();
            let r =
                api::connection_test(url.trim().trim_end_matches('/'), &username.get_untracked())
                    .await
                    .map_err(|e| api::error_text(&e));
            tested.set(Some(r));
            testing.set(false);
        });
    };

    let is_mock = move || {
        let u = base_url.get();
        u.contains("127.0.0.1") || u.contains("localhost")
    };

    view! {
        <div class="win setup-win">
        // The bar chosen in Settings, here too: without it an undecorated window couldn't be
        // moved or closed before signing in.
        {move || c.own_bar.get().then(|| view! { <crate::titlebar::TitleBar/> })}
        <div class="setup">
            // A slow drift of colored light behind the form (CSS only; still under reduced motion).
            <div class="setup-bg" aria-hidden="true"><i></i><i></i><i></i><i></i></div>
            // The winter and fall skins' falling snow and leaves, as on the other screens.
            <crate::season::SeasonFx/>
            // Reports before any login: "login doesn't work" is the likeliest report.
            <nav class="setup-top tbg glass" aria-label="ابزار">
                <button class="tbb" type="button" disabled=move || c.capturing.get()
                    on:click=move |_| report::open()>
                    <Icon d=report::ICON_REPORT/>"گزارش مشکل"
                </button>
                <crate::info::InfoButton fixed=&crate::info::SETUP/>
            </nav>
            <form on:submit=submit aria-label="اتصال به سامانه حضور">
                <header class="stack" style="gap: 6px">
                    <h1 class="lt">"به سامانه‌ی حضور و غیاب وصل شو"</h1>
                    <p class="sub">"نشانی سامانه و شماره پرسنلی‌ات را یک بار بنویس تا شناور از روی ترددها بگوید کِی می‌توانی بروی."</p>
                </header>
                <div>
                    <div class="cap">"سامانه"</div>
                    <div class="grp">
                        <div class="frow">
                            <label for="baseurl">"نشانی سامانه"</label>
                            <input class="input ltr" id="baseurl" type="url" required placeholder="https://"
                                prop:value=move || base_url.get() on:input=move |e| base_url.set(event_target_value(&e))/>
                        </div>
                        <div class="frow">
                            <label for="user">"شماره پرسنلی"</label>
                            <input class="input ltr" id="user" type="text" autocomplete="username" required
                                prop:value=move || username.get() on:input=move |e| username.set(event_target_value(&e))/>
                        </div>
                        <div class="frow">
                            <label for="pass">"رمز"</label>
                            <input class="input ltr" id="pass" type="password" autocomplete="current-password" required
                                prop:value=move || password.get() on:input=move |e| password.set(event_target_value(&e))/>
                        </div>
                    </div>
                    <p class="sub" style="margin-top: 8px">"رمز فقط در مخزن کلید سیستم می‌ماند؛ نه در فایل تنظیمات، نه در لاگ."</p>
                    <Show when=is_mock>
                        <p class="sub">"سرور آزمایشی: کاربرها punctual، late، early، missing، telework، multi، leaves؛ رمز demo."</p>
                    </Show>
                </div>
                {move || error.get().map(|e| view! {
                    <div class="banner" role="alert">
                        <span>{e}</span>
                        {taken.get().then(|| view! {
                            <button class="btn" type="button" disabled=move || busy.get()
                                on:click=move |_| attempt.run(true)>"ادامه و بستن نشست دیگر"</button>
                        })}
                    </div>
                })}
                {move || matches!(c.status.get(), Some(Ok(s)) if s.accept_invalid_certs).then(|| view! { <CertWarning/> })}
                {move || tested.get().map(|r| view! { <TestResult result=r user=username.get_untracked()/> })}
                {move || {
                    let cert = matches!(tested.get(), Some(Ok(t)) if t.problem == Some(ConnectionProblem::Certificate));
                    cert.then(|| view! { <div class="grp"><CertSwitch/></div> })
                }}
                <div class="acts" style="justify-content: flex-end">
                    <button class="btn" type="button" style="margin-inline-end: auto"
                        disabled=move || testing.get() on:click=test>
                        {move || if testing.get() { "در حال تست…" } else { "تست اتصال" }}
                    </button>
                    <a class="btn" href="/">"انصراف"</a>
                    <button class="btn pri" type="submit" disabled=move || busy.get()>
                        {move || if busy.get() { "در حال اتصال…" } else { "ورود" }}
                    </button>
                </div>
            </form>
        </div>
        </div>
    }
}

/// The connection test's answer, in words.
#[component]
fn TestResult(result: Result<ConnectionTestDto, String>, user: String) -> impl IntoView {
    let t = match result {
        Ok(t) => t,
        Err(e) => return view! { <div class="banner" role="alert">{e}</div> }.into_any(),
    };
    let user = format::fa(user.trim());
    let mut lines = Vec::new();
    let mut ok = t.reachable;
    if t.reachable {
        lines.push(
            if t.tls_unchecked {
                "سامانه در دسترس است (گواهی بررسی نشد)."
            } else {
                "سامانه در دسترس است؛ اتصالش هم امن است."
            }
            .to_string(),
        );
        match t.user_known {
            Some(true) => lines.push(format!("شماره پرسنلی {user} در سامانه هست.")),
            Some(false) => {
                ok = false;
                lines.push(format!("شماره پرسنلی {user} در سامانه پیدا نشد."));
            }
            None => {}
        }
    } else {
        lines.push(
            match t.problem {
                Some(ConnectionProblem::BadUrl) => "نشانی باید با https:// شروع شود.",
                Some(ConnectionProblem::Unreachable) => {
                    "به سامانه وصل نشد. نشانی را نگاه کن؛ سامانه فقط از شبکه اداره در دسترس است."
                }
                Some(ConnectionProblem::Certificate) => {
                    "گواهی امنیتی سامانه پذیرفته نشد؛ شاید منقضی شده یا عوض شده. با «گزارش مشکل» خبر بده؛ تا درست شود، گزینه زیر را روشن کن."
                }
                Some(ConnectionProblem::Server) => "سامانه خطا داد؛ کمی بعد دوباره امتحان کن.",
                Some(ConnectionProblem::NotElmo) => {
                    "این نشانی پاسخ داد، ولی صفحه ورود سامانه حضور و غیاب نیست."
                }
                Some(ConnectionProblem::Unknown) | None => "وصل نشد. نشانی و شبکه را نگاه کن.",
            }
            .to_string(),
        );
    }
    let class = if ok { "banner info" } else { "banner" };
    view! {
        <div class=class role="status" style="flex-direction: column; align-items: stretch; gap: 4px">
            {lines.into_iter().map(|l| view! { <span>{l}</span> }).collect_view()}
            {t.detail.map(|d| view! { <span class="sub ltr">{d}</span> })}
            <span class="sub">"تست اتصال رمز را نمی‌فرستد، پس ورود ناموفق ثبت نمی‌شود."</span>
        </div>
    }
    .into_any()
}
