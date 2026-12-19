//! «درباره»: what Shenavar is, this build, how to reach the developer, where the files are.

use dto::{AboutDto, ReportVia};
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::components::A;

use crate::app::{Toolbar, ctx, fetch, show};
use crate::changelog::{TEXT, parse};
use crate::format::fa;
use crate::{api, report};

fn os_name(os: &str) -> &'static str {
    match os {
        "windows" => "ویندوز",
        "macos" => "مک",
        "linux" => "لینوکس",
        _ => "",
    }
}

#[component]
pub fn About() -> impl IntoView {
    let about = fetch(api::about);
    view! {
        <Toolbar title="درباره".into()/>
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
                <h1 class="lt">"شناور"</h1>
                <p class="sub">"همراه سامانه حضور و غیاب"</p>
                <p class="sub">{format!("نسخه {} · {}", fa(&a.app_version), os_name(&a.os))}</p>
            </div>
        </header>
        <section class="cols even">
            <div class="stack">
                <section>
                    <div class="cap">"شناور چه می‌کند"</div>
                    <div class="grp">
                        <div class="row"><span>"امروز کی بی‌کسری می‌توانم بروم؟"</span></div>
                        <div class="row"><span>"تراز این دوره چقدر است و هر عدد از کجا آمده؟"</span></div>
                        <div class="row"><span>"چه چیزی باید درست شود؟ (تردد ناقص، مرخصی نامعتبر)"</span></div>
                        <div class="row"><span class="sub">"خودش هیچ‌وقت تردد ثبت نمی‌کند؛ هر درخواست فقط با تأیید تو می‌رود. رمز فقط در مخزن کلید سیستم می‌ماند."</span></div>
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
                    <div class="cap">"سازنده"</div>
                    <div class="grp">
                        <div class="row">
                            <span class="k">"GitHub"</span>
                            <span class="acts">
                                <span class="ltr">{a.contact_github.trim_start_matches("https://github.com/").to_string()}</span>
                                <button class="btn" type="button" on:click=contact(ReportVia::GitHub)>"باز کردن"</button>
                            </span>
                        </div>
                        <div class="row">
                            <span class="k">"مشکلی دیدی؟"</span>
                            <button class="btn pri" type="button" disabled=move || c.capturing.get()
                                on:click=move |_| report::open()>"گزارش مشکل…"</button>
                        </div>
                    </div>
                </section>
            </div>
            <div class="stack">
                <section>
                    <div class="cap">"به‌روزرسانی"</div>
                    <div class="grp"><crate::update::UpdateRows/></div>
                </section>
                <section>
                    <div class="cap">
                        <span>"تازه‌های این نسخه"</span>
                        <A href="/changes">"همه تغییرات"</A>
                    </div>
                    {latest.map(crate::pages::changes::release)}
                </section>
                <section>
                    <div class="cap">"فایل‌ها روی این رایانه"</div>
                    <div class="grp">
                        <div class="row"><span class="k">"تنظیمات"</span><span class="ltr" style="font-size: 12px">{a.config_file}</span></div>
                        <div class="row"><span class="k">"داده‌ها"</span><span class="ltr" style="font-size: 12px">{a.data_file}</span></div>
                        <div class="row"><span class="k">"لاگ‌ها"</span><span class="ltr" style="font-size: 12px">{a.log_dir}</span></div>
                    </div>
                </section>
                <section>
                    <div class="cap">"ساخته شده با"</div>
                    <div class="grp">
                        <div class="row"><span>"Tauri، Leptos و Rust؛ قلم وزیرمتن (Vazirmatn، مجوز OFL)."</span></div>
                    </div>
                </section>
            </div>
        </section>
    }
}
