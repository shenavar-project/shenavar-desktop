//! «درباره»: what Shenavar is, this build, how to reach the developer, where the files are.

use dto::{AboutDto, ReportVia};
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::components::A;
use text::about as words;

use crate::app::{Toolbar, ctx, fetch, show};
use crate::changelog::{TEXT, parse};
use crate::format::fa;
use crate::{api, report};

fn os_name(os: &str) -> &'static str {
    match os {
        "windows" => words::system::WINDOWS,
        "macos" => words::system::MAC,
        "linux" => words::system::LINUX,
        _ => "",
    }
}

#[component]
pub fn About() -> impl IntoView {
    let about = fetch(api::about);
    view! {
        <Toolbar title=text::settings::more::ABOUT.into()/>
        <div class="body">{show(about, view)}</div>
    }
}

fn view(a: AboutDto) -> impl IntoView {
    let c = ctx();
    let contact = |via: ReportVia| {
        move |_| {
            spawn_local(async move {
                let _ = api::open_contact(via).await;
            });
        }
    };
    // This build's entry; before a release, the newest one («نسخه بعد»).
    let releases = parse(TEXT);
    let latest = releases
        .iter()
        .find(|r| r.title.starts_with(&a.app_version))
        .or(releases.first())
        .cloned();
    view! {
        <header class="about-head">
            <img src="/assets/icon.png" alt="" width="72" height="72"/>
            <div class="stack" style="gap: 2px">
                <h1 class="lt">{text::day::timeline::FLOAT}</h1>
                <p class="sub">{words::SUBTITLE}</p>
                <p class="sub">{words::Version { version: fa(&a.app_version), system: os_name(&a.os) }.to_string()}</p>
            </div>
        </header>
        <section class="cols even">
            <div class="stack">
                <section>
                    <div class="cap">{words::what::TITLE}</div>
                    <div class="grp">
                        <div class="row"><span>{words::what::LEAVE}</span></div>
                        <div class="row"><span>{words::what::BALANCE}</span></div>
                        <div class="row"><span>{words::what::FIX}</span></div>
                        <div class="row"><span class="sub">{words::what::NOTE}</span></div>
                    </div>
                </section>
                // The disclaimer accepted at the first run (asked 1405/09/25), to read again.
                <section>
                    <div class="cap">{crate::disclaimer::TITLE}</div>
                    <div class="grp" style="padding: 14px">
                        <crate::disclaimer::Points/>
                    </div>
                </section>
                <section>
                    <div class="cap">{words::links::MAKER}</div>
                    <div class="grp">
                        <div class="row">
                            <span class="k">"GitHub"</span>
                            <span class="acts">
                                <span class="ltr">{a.contact_github.trim_start_matches("https://github.com/").to_string()}</span>
                                <button class="btn" type="button" on:click=contact(ReportVia::GitHub)>{words::links::OPEN}</button>
                            </span>
                        </div>
                        <div class="row">
                            <span class="k">{words::links::TROUBLE}</span>
                            <button class="btn pri" type="button" disabled=move || c.capturing.get()
                                on:click=move |_| report::open()>{text::settings::sync::REPORT_BUTTON}</button>
                        </div>
                    </div>
                </section>
            </div>
            <div class="stack">
                <section>
                    <div class="cap">{text::settings::sync::UPDATE}</div>
                    <div class="grp"><crate::update::UpdateRows/></div>
                </section>
                <section>
                    <div class="cap">
                        <span>{text::tour::sheet::THIS_VERSION}</span>
                        <A href="/changes">{words::links::ALL_CHANGES}</A>
                    </div>
                    {latest.map(crate::pages::changes::release)}
                </section>
                <section>
                    <div class="cap">{words::files::TITLE}</div>
                    <div class="grp">
                        <div class="row"><span class="k">{text::settings::TITLE}</span><span class="ltr" style="font-size: 12px">{a.config_file}</span></div>
                        <div class="row"><span class="k">{words::files::DATA}</span><span class="ltr" style="font-size: 12px">{a.data_file}</span></div>
                        <div class="row"><span class="k">{words::files::LOGS}</span><span class="ltr" style="font-size: 12px">{a.log_dir}</span></div>
                    </div>
                </section>
                <section>
                    <div class="cap">{words::made::TITLE}</div>
                    <div class="grp">
                        <div class="row"><span>{words::made::TEXT}</span></div>
                    </div>
                </section>
            </div>
        </section>
    }
}
