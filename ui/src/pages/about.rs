//! «درباره», after the board About: the app's mark and this build, what Shenavar is for, the text accepted at
//! the first run, the update, this version's news, where the files are, and the developer.

use dto::{AboutDto, OwnFile, ReportVia};
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::components::A;
use text::about as words;

use crate::app::{Toolbar, ctx, fetch, show, toast};
use crate::changelog::{TEXT, parse};
use crate::fold::{Fold, Unfold};
use crate::format::fa;
use crate::icons::{self, Icon};
use crate::pages::changes::groups;
use crate::{api, disclaimer, report};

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
        <div class="body about">{show(about, view)}</div>
    }
}

fn view(a: AboutDto) -> impl IntoView {
    view! {
        <header class="about-head">
            <crate::glass::Logo size=64/>
            <div>
                <h1 class="lt">{text::common::APP_NAME}</h1>
                <p class="sub">{words::SUBTITLE}</p>
                <p class="sub">{words::page::Version { version: fa(&a.app_version), system: os_name(&a.os) }.to_string()}</p>
            </div>
        </header>
        <div class="cols even">
            <div class="set-col">{work()} {points()}</div>
            <div class="set-col">
                <section>
                    <h2 class="cap">{text::settings::sync::UPDATE}</h2>
                    <div class="grp"><crate::update::UpdateRows/></div>
                </section>
                {news(&a.app_version)}
                {files(&a)}
                {links()}
            </div>
        </div>
    }
}

/// What it is for: each line opens the screen that answers it.
fn work() -> impl IntoView {
    use words::page as w;
    let rows = [
        ("/", icons::TODAY, w::WORK_LEAVE),
        ("/month?view=bars", icons::BAL, w::WORK_BALANCE),
        ("/issues", icons::PROB, w::WORK_PROBLEMS),
    ];
    view! {
        <section>
            <h2 class="cap">{w::WORK}</h2>
            <div class="grp">
                {rows.map(|(to, icon, t)| view! {
                    <A href=to attr:class="row row-btn go">
                        <span class="st"><Icon d=icon/>{t}</span><Icon d=icons::NEXT/>
                    </A>
                }).collect_view()}
            </div>
            <p class="under">{w::PRIVACY}</p>
        </section>
    }
}

/// The disclaimer (asked 1405/09/25, to read again): three points in a line each, and under them the whole text
/// that was accepted, word for word.
fn points() -> impl IntoView {
    use text::disclaimer::{point, short};
    let open = RwSignal::new(false);
    let rows = [
        (point::INDEPENDENT_TITLE, short::INDEPENDENT),
        (point::ERRORS_TITLE, short::ERRORS),
        (point::REFERENCE_TITLE, short::REFERENCE),
    ];
    view! {
        <section>
            <h2 class="cap">{disclaimer::TITLE}</h2>
            <div class="grp">
                <Unfold open=Signal::derive(move || !open.get())>
                    {rows.map(|(b, t)| view! {
                        <div class="row"><span class="lbl"><b>{b}</b><span class="hint">{t}</span></span></div>
                    }).collect_view()}
                </Unfold>
                <Fold open title=Signal::derive(move || {
                    if open.get() { words::page::POINTS_CLOSE } else { words::page::POINTS }.to_string()
                })>
                    <div class="points-all"><disclaimer::Points/></div>
                </Fold>
            </div>
        </section>
    }
}

/// This build's entry of the changelog; before a release, the newest one.
fn news(version: &str) -> impl IntoView + use<> {
    let all = parse(TEXT);
    let this = all
        .iter()
        .find(|r| r.title.starts_with(version))
        .or(all.first())
        .cloned();
    view! {
        <section>
            <h2 class="cap">{text::tour::sheet::THIS_VERSION}</h2>
            <div class="grp">
                {this.map(|r| {
                    // A short one is read at once; a long one by its groups' names.
                    let few = r.groups.iter().map(|g| g.items.len()).sum::<usize>() <= 3;
                    groups(r, few)
                })}
                <A href="/changes" attr:class="row row-btn go"><span>{words::links::ALL_CHANGES}</span><Icon d=icons::NEXT/></A>
            </div>
        </section>
    }
}

/// Where the app keeps its files: each opens in the file manager.
fn files(a: &AboutDto) -> impl IntoView + use<> {
    use words::files as w;
    let rows = [
        (
            text::settings::TITLE,
            a.config_file.clone(),
            OwnFile::Settings,
        ),
        (w::DATA, a.data_file.clone(), OwnFile::Data),
        (w::LOGS, a.log_dir.clone(), OwnFile::Logs),
    ];
    view! {
        <section>
            <h2 class="cap">{w::TITLE}</h2>
            <div class="grp">
                {rows.map(|(name, path, which)| {
                    let tip = path.clone();
                    view! {
                        <div class="row">
                            <span title=tip>{name}</span>
                            <button class="btn sm" type="button" aria-label=format!("{} {name}", words::links::OPEN)
                                on:click=move |_| {
                                    let path = path.clone();
                                    spawn_local(async move {
                                        if api::reveal_own(which).await != Ok(true) {
                                            toast(words::page::not_opened(path));
                                        }
                                    });
                                }>{words::links::OPEN}</button>
                        </div>
                    }
                }).collect_view()}
            </div>
        </section>
    }
}

fn links() -> impl IntoView {
    use words::page as w;
    let c = ctx();
    view! {
        <section>
            <h2 class="cap">{w::LINKS}</h2>
            <div class="grp">
                <button class="row row-btn go" type="button" on:click=move |_| spawn_local(async move {
                    let _ = api::open_contact(ReportVia::GitHub).await;
                })><span>{words::links::MAKER}</span><Icon d=icons::NEXT/></button>
                <button class="row row-btn go" type="button" disabled=move || c.capturing.get()
                    on:click=move |_| report::open()><span>{text::settings::sync::REPORT}</span><Icon d=icons::NEXT/></button>
                <div class="row"><span class="lbl"><span>{w::MADE}</span><span class="hint">{w::FONT}</span></span></div>
            </div>
        </section>
    }
}
