//! The slides (asked 1405/08/30, "like when you freshly install Telegram"): a welcome after the
//! first login, and this version's news («تازه‌ها») once after an update. Hand-picked, each with a
//! small live "try it"; skipped with Esc or «رد کردن», shown again from «تغییرات» (news) and Help
//! (welcome). Config `tour_seen` keeps the version whose slides were closed.
//!
//! `NEWS` is this build's highlights and `NEWS_FOR` the version they are for: at release, set it
//! to the new version with that version's slides (or empty `NEWS`). A test fails once the app's
//! version passes it, so old news never come back dressed as new.

use leptos::prelude::*;
use leptos::task::spawn_local;
use wasm_bindgen::JsCast;

use crate::api;
use crate::app::{
    ICON_BAL, ICON_CAL, ICON_INFO, ICON_LEAVE, ICON_MENU, ICON_SET, ICON_TODAY, Icon, ctx,
};
use crate::fields::{Choice, Select};
use crate::format::{clock, num};

/// Which slides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Welcome,
    News,
}

/// A slide's live "try it".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Try {
    None,
    /// Pick an arrival time; the exit with no deficit comes from `api::simulate`.
    Exit,
    /// Sample calendar cells in the status colors; pressing one says what it means.
    Cells,
    /// A sample «ثبت سریع» that ticks made-up rows in. Calls nothing.
    Quick,
    /// The skins as chips, applied for real.
    Skins,
    /// A sample day to right-click; a sample menu opens in the slide.
    RightClick,
    /// A sample «i» that opens a sample note.
    Note,
    /// The whole-day leave kinds in a real `Select`; choosing changes nothing.
    Leave,
}

#[derive(Debug, Clone, Copy)]
pub struct Slide {
    pub icon: &'static str,
    /// Small icons floating around it.
    pub chips: [&'static str; 3],
    pub title: &'static str,
    pub body: &'static str,
    pub try_it: Try,
    /// A link under it that closes the slides and opens the feature: label, route.
    pub open: Option<(&'static str, &'static str)>,
}

const ICON_IN: &str = "M14 4h5v16h-5M3 12h11M10 8l4 4-4 4";
const ICON_OUT: &str = "M10 4H5v16h5M9 12h12M17 8l4 4-4 4";
const ICON_PALETTE: &str = "M12 3a9 9 0 1 0 0 18c1.1 0 1.6-.8 1.6-1.6 0-1.1-.9-1.5-.9-2.4 0-1 .8-1.7 1.7-1.7H17a4 4 0 0 0 4-4C21 6.6 17 3 12 3zM7.5 12h.01M9.5 7.8h.01M14.5 7.8h.01";
const ICON_SNOW: &str =
    "M12 3v18M4.2 7.5l15.6 9M4.2 16.5l15.6-9M9.5 4.5L12 7l2.5-2.5M9.5 19.5L12 17l2.5 2.5";
const ICON_LINK: &str = "M10 14a4 4 0 0 0 5.7 0l3-3a4 4 0 0 0-5.7-5.7l-1 1M14 10a4 4 0 0 0-5.7 0l-3 3a4 4 0 0 0 5.7 5.7l1-1";
const ICON_CHECK: &str = "M5 12.5l4.5 4.5L19 7.5";
const ICON_SPARK: &str = "M12 3l1.8 5.2L19 10l-5.2 1.8L12 17l-1.8-5.2L5 10l5.2-1.8zM19 16l.8 2.2L22 19l-2.2.8L19 22l-.8-2.2L16 19l2.2-.8z";
const ICON_QUICK: &str = crate::quick::ICON_QUICK;
const ICON_FLAG: &str = crate::report::ICON_REPORT;
const ICON_QR: &str = "M4 4h6v6H4zM14 4h6v6h-6zM4 14h6v6H4zM14 14h2v2h-2zM18 14h2v2h-2zM14 18h2v2h-2zM18 18h2v2h-2zM6.5 6.5h1v1h-1zM16.5 6.5h1v1h-1zM6.5 16.5h1v1h-1z";
const ICON_DOWN: &str = "M12 4v11M7 10l5 5 5-5M5 20h14";

/// What Shenavar does, after the first login.
pub const WELCOME: &[Slide] = &[
    Slide {
        icon: ICON_TODAY,
        chips: [ICON_IN, ICON_OUT, ICON_BAL],
        title: "کی می‌توانی بروی؟",
        body: "شناور ترددهایت را از سامانه می‌خواند و می‌گوید امروز کی بروی که کسری نخوری.",
        try_it: Try::Exit,
        open: None,
    },
    Slide {
        icon: ICON_CAL,
        chips: [ICON_CHECK, ICON_LEAVE, ICON_BAL],
        title: "تقویم و تراز",
        body: "هر روز رنگ وضعیتش را دارد، و تراز دوره کسری و اضافه‌کار را با هم حساب می‌کند.",
        try_it: Try::Cells,
        open: Some(("دیدن تقویم", "/month")),
    },
    Slide {
        icon: ICON_QUICK,
        chips: [ICON_CHECK, ICON_IN, ICON_OUT],
        title: "مشکلات و ثبت سریع",
        body: "ترددهای جاافتاده در «مشکلات» جمع می‌شوند. «ثبت سریع» ساعت‌های خالی را پیشنهاد می‌دهد؛ تو می‌بینی، عوض می‌کنی و می‌فرستی.",
        try_it: Try::Quick,
        open: Some(("دیدن مشکلات", "/issues")),
    },
    Slide {
        icon: ICON_PALETTE,
        chips: [ICON_SNOW, ICON_INFO, ICON_FLAG],
        title: "مال خودت کن",
        body: "سبک برنامه را انتخاب کن. هر صفحه با F1 یادداشتی کوتاه دارد، و «گزارش مشکل» همیشه بالای صفحه است.",
        try_it: Try::Skins,
        open: None,
    },
];

/// The version `NEWS` is for.
pub const NEWS_FOR: &str = "0.6.0";

/// This version's highlights.
pub const NEWS: &[Slide] = &[
    Slide {
        icon: crate::titlebar::ICON_WIDGET,
        chips: [ICON_TODAY, ICON_BAL, ICON_OUT],
        title: "ویجت روی میزکار",
        body: "پنجره‌ای کوچک و همیشه‌رو: ساعت رفتن امروز، کارکرد تا این لحظه و تراز دوره. از دکمه‌ی بالای «امروز» یا منوی نوار سیستم بازش کن.",
        try_it: Try::None,
        open: Some(("رفتن به امروز", "/")),
    },
    Slide {
        icon: crate::pages::month::ICON_ROWS,
        chips: [ICON_CAL, ICON_CHECK, ICON_SPARK],
        title: "تقویم جدولی",
        body: "روزها را مثل اکسل زیر هم ببین، با ورود، خروج، کارکرد و نتیجه. جستجو کن یا با «کسری، ناقص، مرخصی…» صافی بزن.",
        try_it: Try::None,
        open: Some(("دیدن تقویم", "/month")),
    },
    Slide {
        icon: ICON_QR,
        chips: [ICON_LINK, ICON_CHECK, ICON_SET],
        title: "ورود گوشی با کد QR",
        body: "در تنظیمات کد را بساز و با شناور گوشی اسکنش کن تا با همین حساب وارد شود. گوشی و رایانه باید روی یک شبکه باشند.",
        try_it: Try::None,
        open: Some(("ساختن کد در تنظیمات", "/settings")),
    },
    Slide {
        icon: ICON_DOWN,
        chips: [ICON_CHECK, ICON_SPARK, ICON_SET],
        title: "به‌روزرسانی در برنامه",
        body: "نسخه‌ی تازه که بیاید، پایین پنجره خبر می‌دهد. در تنظیمات هم «بررسی به‌روزرسانی» و «دانلود و نصب» هست.",
        try_it: Try::None,
        open: Some(("به‌روزرسانی در تنظیمات", "/settings")),
    },
    Slide {
        icon: ICON_SPARK,
        chips: [ICON_CAL, ICON_MENU, ICON_SET],
        title: "چیزهای آزمایشی",
        body: "در تنظیمات ← «آزمایشی» درخواست‌ها و مشکلات را به تقویم ببر یا اکسل را از نوار کنار بردار. همه پیش‌فرض خاموش‌اند.",
        try_it: Try::None,
        open: Some(("دیدن آزمایشی‌ها", "/settings")),
    },
];

pub fn slides(kind: Kind) -> &'static [Slide] {
    match kind {
        Kind::Welcome => WELCOME,
        Kind::News => NEWS,
    }
}

/// Which slides open by themselves, if any. `joined`: this window logged in from Setup.
/// `Some(None)`: nothing to show for this version, but mark it seen.
pub fn due(version: &str, seen: Option<&str>, joined: bool) -> Option<Option<Kind>> {
    if seen == Some(version) {
        return None;
    }
    if joined && seen.is_none() {
        return Some(Some(Kind::Welcome));
    }
    if version == NEWS_FOR && !NEWS.is_empty() {
        return Some(Some(Kind::News));
    }
    Some(None)
}

/// `0.5.0` → (0, 5, 0). For the test that keeps `NEWS_FOR` from going stale.
#[cfg(test)]
fn semver(v: &str) -> (u32, u32, u32) {
    let mut p = v.split('.').map(|n| n.parse().unwrap_or(0));
    (
        p.next().unwrap_or(0),
        p.next().unwrap_or(0),
        p.next().unwrap_or(0),
    )
}

/// Opens `kind`'s slides (Help, «تغییرات»).
pub fn open(kind: Kind) {
    ctx().tour.set(Some(kind));
}

/// The skins the slides offer (the rest are in Settings).
const SKIN_CHOICES: [&str; 6] = ["default", "fall", "winter", "xmas", "win98", "terminal"];

#[component]
fn SkinChips() -> impl IntoView {
    let c = ctx();
    view! {
        <div class="tour-skins" role="group" aria-label="سبک برنامه">
            {SKIN_CHOICES.iter().filter_map(|k| crate::app::SKINS.iter().find(|(s, ..)| s == k)).enumerate().map(|(i, (key, name, _))| {
                let key = *key;
                view! {
                    <button class="tour-chipbtn" type="button" style=format!("--i: {i}")
                        aria-pressed=move || (c.skin.get() == key).to_string()
                        on:click=move |_| {
                            crate::app::set_skin(key);
                            c.skin.set(key.to_string());
                        }>
                        <span class=format!("tour-swatch sw-{key}")></span>{*name}
                    </button>
                }
            }).collect_view()}
        </div>
        <p class="tour-hint">"انتخابت می‌ماند؛ در تنظیمات ← ظاهر عوضش کن."</p>
    }
}

#[component]
fn ExitTry() -> impl IntoView {
    let c = ctx();
    let policy = c
        .status
        .get_untracked()
        .and_then(Result::ok)
        .and_then(|s| s.policy);
    // From the window's start (or an hour before the floating entry) to an hour past the core
    // start, where zero is out of reach.
    let (lo, hi, start, departure) = policy.map_or((450, 660, 510, 1020), |p| {
        let lo = p.count_from.0.max(p.float_start.0 - 60);
        let hi = (p.core_start.0 + 60).min(p.count_until.0);
        (lo, hi, (p.float_start.0 + 30).clamp(lo, hi), p.float_end.0)
    });
    let at = RwSignal::new(start);
    let result = RwSignal::new(None::<Result<Option<domain::Minutes>, ()>>);
    Effect::new(move |_| {
        let a = at.get();
        spawn_local(async move {
            let r = api::simulate(a, departure.max(a + 1)).await;
            // Only the latest answer, if the slider moved on meanwhile.
            if at.try_get_untracked() == Some(a) {
                result.try_set(Some(r.map(|s| s.earliest_exit).map_err(|_| ())));
            }
        });
    });
    view! {
        <div class="tour-exit">
            <label class="tour-exit-row" for="tour-arrive">
                <span>"اگر برسی"</span>
                <b class="ltr">{move || clock(domain::Minutes(at.get()))}</b>
            </label>
            <input id="tour-arrive" class="range tour-range" type="range" min=lo max=hi step="5"
                prop:value=move || at.get().to_string()
                on:input=move |e| if let Ok(v) = event_target_value(&e).parse() { at.set(v) }/>
            <p class="tour-exit-out" aria-live="polite">
                {move || match result.get() {
                    Some(Ok(Some(t))) => view! { <span>"بدون کسری می‌توانی بروی: "<b class="ltr">{clock(t)}</b></span> }.into_any(),
                    Some(Ok(None)) => view! { <span>"با این ورود، امروز به صفر نمی‌رسد."</span> }.into_any(),
                    Some(Err(())) => view! { <span class="sub">"حسابش الان در دسترس نیست."</span> }.into_any(),
                    None => view! { <span class="sub">"…"</span> }.into_any(),
                }}
            </p>
        </div>
    }
}

#[component]
fn CellsTry() -> impl IntoView {
    const CELLS: [(&str, &str, &str); 5] = [
        ("approved", "کامل", "روز کامل است؛ کسری ندارد."),
        (
            "deficit",
            "کسری",
            "کمتر از ساعت لازم ماندی؛ از تراز کم می‌شود.",
        ),
        ("leave", "مرخصی", "مرخصی گرفتی؛ آن ساعت‌ها حضور حساب می‌شوند."),
        (
            "telework",
            "دورکاری",
            "ساعت‌ها را خودت یادداشت می‌کنی و بعد به سامانه می‌فرستی.",
        ),
        ("holiday", "تعطیل", "روز کاری نیست و حساب نمی‌شود."),
    ];
    let picked = RwSignal::new(None::<usize>);
    view! {
        <div class="tour-cells" role="group" aria-label="نمونه روزها">
            {CELLS.iter().enumerate().map(|(i, (cls, label, _))| view! {
                <button class="tour-cell" type="button" style=format!("--i: {i}")
                    aria-pressed=move || (picked.get() == Some(i)).to_string()
                    on:click=move |_| picked.set(Some(i))>
                    <span class="num">{num(i + 3)}</span>
                    <span class=format!("dot {cls}")></span>
                    <span class="tour-cell-l">{*label}</span>
                </button>
            }).collect_view()}
        </div>
        <p class="tour-hint" aria-live="polite">
            {move || match picked.get() {
                Some(i) => view! { <span class="tour-swap" data-k=i.to_string()>{CELLS[i].2}</span> }.into_any(),
                None => view! { <span>"روی یک روز بزن."</span> }.into_any(),
            }}
        </p>
    }
}

#[component]
fn QuickTry() -> impl IntoView {
    const ROWS: [&str; 3] = ["شنبه: ورود و خروج", "دوشنبه: خروج", "چهارشنبه: ورود"];
    let shown = RwSignal::new(0usize);
    let run = move |_| {
        shown.set(0);
        for n in 1..=ROWS.len() + 1 {
            set_timeout(
                move || {
                    shown.try_set(n);
                },
                std::time::Duration::from_millis(220 * n as u64),
            );
        }
    };
    view! {
        <div class="tour-quick">
            <button class="btn pri quick" type="button" on:click=run>
                <Icon d=ICON_QUICK/>"ثبت سریع (نمونه)"
            </button>
            <ul class="tour-quick-rows">
                {ROWS.iter().enumerate().map(|(i, r)| view! {
                    <li class:on=move || { shown.get() > i }>
                        <svg class="tour-tick" viewBox="0 0 24 24" aria-hidden="true"><path pathLength="1" d=ICON_CHECK></path></svg>
                        {*r}
                    </li>
                }).collect_view()}
            </ul>
        </div>
        <p class="tour-hint later" class:tour-show=move || { shown.get() > ROWS.len() }>
            "تا خودت تأیید نکنی، چیزی به سامانه نمی‌رود."
        </p>
    }
}

#[component]
fn RightClickTry() -> impl IntoView {
    let open = RwSignal::new(false);
    let toggle = move || open.update(|o| *o = !*o);
    view! {
        <div class="tour-rc">
            // Its own right-click: the real menu stays out of the slides (it would offer only copy
            // behind a dialog). Not delegated, so stopping it here keeps it from the window.
            <div class="tour-rc-day" tabindex="0" role="button" aria-haspopup="menu"
                aria-label="نمونه روز؛ کلیک راست کن"
                on:contextmenu=move |e: web_sys::MouseEvent| {
                    e.prevent_default();
                    e.stop_propagation();
                    open.set(true);
                }
                on:keydown=move |e: web_sys::KeyboardEvent| {
                    if matches!(e.key().as_str(), "Enter" | " " | "ContextMenu") {
                        e.prevent_default();
                        e.stop_propagation();
                        toggle();
                    }
                }
                on:click=move |_| toggle()>
                <span class="num">"۱۲"</span>
                <span class="tour-rc-l">"دوشنبه ۱۲ آبان"</span>
                <span class="sub">"کلیک راست کن"</span>
            </div>
            <Show when=move || open.get()>
                <div class="cm tour-cm" role="menu" aria-label="نمونه منو">
                    <div class="cm-head" role="presentation">"دوشنبه ۱۲ آبان"</div>
                    {[(ICON_CAL, "جزئیات روز"), (ICON_TODAY, "ورود و خروج دستی…"), (ICON_LEAVE, "مرخصی روزانه…"), (ICON_IN, "ورودم: الان")]
                        .into_iter().enumerate().map(|(i, (icon, label))| view! {
                            <div class="cm-row" role="menuitem" style=format!("--i: {}", i + 1)
                                on:click=move |_| open.set(false)>
                                <Icon d=icon/><span class="cm-l">{label}</span>
                            </div>
                        }).collect_view()}
                </div>
            </Show>
        </div>
    }
}

#[component]
fn NoteTry() -> impl IntoView {
    let open = RwSignal::new(false);
    view! {
        <div class="tour-note">
            <button class="tbb info-btn" type="button" aria-label="نمونه یادداشت صفحه"
                aria-expanded=move || open.get().to_string()
                on:click=move |_| open.update(|o| *o = !*o)>
                <Icon d=ICON_INFO/>
                <Show when=move || !open.get()><span class="info-dot"></span></Show>
            </button>
            <Show when=move || open.get()>
                <div class="tour-note-pop" role="note">
                    <b>"تقویم"</b>
                    <span>"هر خانه یک روز است: رنگ نقطه وضعیتش را می‌گوید و عدد زیرش کارکرد آن روز است."</span>
                </div>
            </Show>
        </div>
    }
}

#[component]
fn LeaveTry() -> impl IntoView {
    let c = ctx();
    let status = c.status.get_untracked().and_then(Result::ok);
    let options: Vec<Choice> = crate::pages::leaves::leave_menu(status.as_ref())
        .into_iter()
        .filter(|o| o.value != "hourly")
        .collect();
    let first = options.first().map(|o| o.value.clone()).unwrap_or_default();
    let labels: Vec<(String, String)> = options
        .iter()
        .map(|o| (o.value.clone(), o.label.clone()))
        .collect();
    let value = RwSignal::new(first);
    let chosen = RwSignal::new(false);
    view! {
        <div class="tour-leave">
            <span class="tour-chipbtn" aria-pressed="true">"مرخصی روزانه"</span>
            <Select id="tour-leave" label="نوع مرخصی" width="200px" options=options
                value=Signal::derive(move || value.get())
                on_change=Callback::new(move |v: String| {
                    value.set(v);
                    chosen.set(true);
                })/>
        </div>
        <p class="tour-hint" aria-live="polite">
            {move || {
                let v = value.get();
                if !chosen.get() {
                    return view! { <span>"فهرست را باز کن و نوعی انتخاب کن."</span> }.into_any();
                }
                let name = labels.iter().find(|(k, _)| *k == v).map(|(_, l)| l.clone()).unwrap_or_default();
                view! { <span class="tour-swap" data-k=v.clone()>"نمونه است؛ "{name}" انتخاب شد و چیزی ثبت نشد."</span> }.into_any()
            }}
        </p>
    }
}

fn try_view(t: Try) -> AnyView {
    match t {
        Try::None => ().into_any(),
        Try::Exit => view! { <ExitTry/> }.into_any(),
        Try::Cells => view! { <CellsTry/> }.into_any(),
        Try::Quick => view! { <QuickTry/> }.into_any(),
        Try::Skins => view! { <SkinChips/> }.into_any(),
        Try::RightClick => view! { <RightClickTry/> }.into_any(),
        Try::Note => view! { <NoteTry/> }.into_any(),
        Try::Leave => view! { <LeaveTry/> }.into_any(),
    }
}

/// The art: the slide's icon drawn stroke by stroke on a tinted stage, small chips floating.
fn art(s: Slide) -> impl IntoView {
    view! {
        <div class="tour-art" aria-hidden="true">
            <span class="tour-halo"></span>
            <span class="tour-halo two"></span>
            <svg class="tour-hero" viewBox="0 0 24 24"><path pathLength="1" d=s.icon></path></svg>
            {s.chips.iter().enumerate().map(|(i, d)| view! {
                <span class=format!("tour-chip c{i}")><Icon d=d/></span>
            }).collect_view()}
        </div>
    }
}

/// Mounted once for the whole app: opens the slides when they are due, and shows them.
#[component]
pub fn Tour() -> impl IntoView {
    let c = ctx();
    let navigate = leptos_router::hooks::use_navigate();
    let pathname = leptos_router::hooks::use_location().pathname;
    let at = RwSignal::new(0usize);
    // +1 forward, -1 back: which side the next slide comes in from.
    let dir = RwSignal::new(1i8);
    let leaving = RwSignal::new(false);
    // Asked once per run: a closed tour isn't reopened by a later status.
    let decided = StoredValue::new(false);
    let sheet = NodeRef::<leptos::html::Div>::new();
    let drag = StoredValue::new(None::<f64>);

    // Due? Never over another dialog (as the lotus): it waits for them to close.
    Effect::new(move |_| {
        let busy = (c.send.with(Option::is_some) && !c.send_away.get())
            || c.report.with(Option::is_some)
            || c.lotus.with(Option::is_some)
            || c.secret.get()
            || c.party.with(Option::is_some);
        let Some(Ok(s)) = c.status.get() else { return };
        let joined = c.joined.get();
        if busy || decided.get_value() || c.tour.with(Option::is_some) {
            return;
        }
        if s.username.is_none() || pathname.get() == "/setup" {
            return;
        }
        decided.set_value(true);
        match due(&s.app_version, s.tour_seen.as_deref(), joined) {
            Some(Some(kind)) => {
                at.set(0);
                c.tour.set(Some(kind));
            }
            Some(None) => {
                let version = s.app_version.clone();
                spawn_local(async move {
                    let _ = api::set_tour_seen(&version).await;
                });
            }
            None => {}
        }
    });

    let close = move || {
        if leaving.get_untracked() {
            return;
        }
        leaving.set(true);
        let (tour, status) = (c.tour, c.status);
        let version = status
            .get_untracked()
            .and_then(Result::ok)
            .map(|s| s.app_version)
            .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string());
        set_timeout(
            move || {
                tour.try_set(None);
                leaving.try_set(false);
            },
            std::time::Duration::from_millis(200),
        );
        spawn_local(async move {
            if let Ok(s) = api::set_tour_seen(&version).await {
                status.try_set(Some(Ok(s)));
            }
        });
    };
    let count = move || c.tour.get().map_or(0, |k| slides(k).len());
    let go = move |to: usize| {
        let n = count();
        if to >= n || to == at.get_untracked() {
            return;
        }
        dir.set(if to > at.get_untracked() { 1 } else { -1 });
        at.set(to);
    };
    let next = move || {
        let i = at.get_untracked();
        if i + 1 >= count() {
            close();
        } else {
            go(i + 1);
        }
    };
    let prev = move || {
        let i = at.get_untracked();
        if i > 0 {
            go(i - 1);
        }
    };
    // Opened: from the first slide, focus on its main button.
    Effect::new(move |_| {
        if c.tour.get().is_some() {
            at.set(0);
            dir.set(1);
            request_animation_frame(move || {
                if let Some(el) = sheet.get_untracked() {
                    let main = el
                        .query_selector(".tour-next")
                        .ok()
                        .flatten()
                        .and_then(|b| b.dyn_into::<web_sys::HtmlElement>().ok());
                    let _ = main.map_or_else(|| el.focus(), |b| b.focus());
                }
            });
        }
    });

    let on_key = move |e: web_sys::KeyboardEvent| {
        let in_field = e
            .target()
            .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
            .is_some_and(|el| {
                el.closest("input, [role=combobox], .tour-rc-day")
                    .ok()
                    .flatten()
                    .is_some()
            });
        match e.key().as_str() {
            "Escape" => close(),
            // A right-to-left window: the next slide is to the left.
            "ArrowLeft" if !in_field => next(),
            "ArrowRight" if !in_field => prev(),
            "Home" if !in_field => go(0),
            "End" if !in_field => go(count().saturating_sub(1)),
            "Tab" => {
                if let Some(el) = sheet.get_untracked() {
                    crate::send::keep_focus_in(&el, &e);
                }
                e.stop_propagation();
                return;
            }
            _ => {
                // The rest stay the sheet's (no F1, Ctrl+, or secret arrows behind it), except
                // what a button or field does with them itself.
                e.stop_propagation();
                return;
            }
        }
        e.prevent_default();
        e.stop_propagation();
    };

    move || {
        let kind = c.tour.get()?;
        let list = slides(kind);
        let navigate = navigate.clone();
        let welcome = kind == Kind::Welcome;
        Some(view! {
            <div class="modal-bg tour-bg" class:leaving=move || leaving.get()>
                <div class="modal tour" role="dialog" aria-modal="true" tabindex="-1" node_ref=sheet
                    aria-label=if welcome { "آشنایی با شناور" } else { "تازه‌های شناور" }
                    aria-roledescription="اسلاید"
                    on:keydown=on_key>
                    <div class="tour-top">
                        <span class="tour-kicker">{if welcome { "به شناور خوش آمدی" } else { "تازه‌های این نسخه" }}</span>
                        <button class="tour-skip" type="button" on:click=move |_| close()>"رد کردن"</button>
                    </div>
                    {move || {
                        let i = at.get();
                        let s = list[i];
                        let navigate = navigate.clone();
                        view! {
                            <div class="tour-slide" class:back=move || dir.get_untracked() < 0
                                aria-live="polite"
                                on:pointerdown=move |e: web_sys::PointerEvent| {
                                    if e.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                                        .is_some_and(|el| el.closest(".tour-art").ok().flatten().is_some()) {
                                        drag.set_value(Some(f64::from(e.client_x())));
                                    }
                                }
                                on:pointerup=move |e: web_sys::PointerEvent| {
                                    if let Some(x0) = drag.get_value() {
                                        drag.set_value(None);
                                        let dx = f64::from(e.client_x()) - x0;
                                        // Dragged to the right: the next one (right to left).
                                        if dx > 60.0 { next() } else if dx < -60.0 { prev() }
                                    }
                                }>
                                {art(s)}
                                <h2 class="tour-title">{s.title}</h2>
                                <p class="tour-body">{s.body}</p>
                                <div class="tour-try">{try_view(s.try_it)}</div>
                                // Its row is there on every slide, so the sheet keeps its height
                                // and the buttons under it stay put.
                                <div class="tour-openrow">
                                    {s.open.map(|(label, to)| view! {
                                        <button class="tour-open" type="button" on:click=move |_| {
                                            navigate(to, Default::default());
                                            close();
                                        }>{label}" ←"</button>
                                    })}
                                </div>
                            </div>
                        }
                    }}
                    <div class="tour-foot">
                        <button class="btn tour-prev" type="button"
                            class:hidden=move || at.get() == 0
                            on:click=move |_| prev()>"قبلی"</button>
                        <div class="tour-dots" role="tablist" aria-label="اسلایدها">
                            {(0..list.len()).map(|i| view! {
                                <button class="tour-dot" type="button" role="tab"
                                    aria-selected=move || (at.get() == i).to_string()
                                    aria-label=format!("اسلاید {} از {}", num(i + 1), num(list.len()))
                                    on:click=move |_| go(i)></button>
                            }).collect_view()}
                        </div>
                        <button class="btn pri tour-next" type="button" on:click=move |_| next()>
                            {move || if at.get() + 1 < list.len() { "بعدی" } else if welcome { "شروع کن" } else { "فهمیدم" }}
                        </button>
                    </div>
                </div>
            </div>
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn welcome_after_the_first_login_news_after_an_update() {
        // Seen already: nothing.
        assert_eq!(due("0.5.0", Some("0.5.0"), true), None);
        // First login on this computer: the welcome, not the news.
        assert_eq!(due(NEWS_FOR, None, true), Some(Some(Kind::Welcome)));
        // Updated (from before the slides, or an older version): the news.
        assert_eq!(due(NEWS_FOR, None, false), Some(Some(Kind::News)));
        assert_eq!(due(NEWS_FOR, Some("0.4.0"), false), Some(Some(Kind::News)));
        // Logged out and in again on Setup: still the news, not the welcome.
        assert_eq!(due(NEWS_FOR, Some("0.4.0"), true), Some(Some(Kind::News)));
        // A version with no news of its own: marked seen, nothing shown.
        assert_eq!(due("9.9.9", Some("0.4.0"), false), Some(None));
    }

    #[test]
    fn news_are_never_older_than_the_app() {
        // Release: set NEWS_FOR to the new version with its slides, or empty NEWS.
        assert!(
            semver(NEWS_FOR) >= semver(env!("CARGO_PKG_VERSION")) || NEWS.is_empty(),
            "NEWS_FOR {NEWS_FOR} is older than the app {}",
            env!("CARGO_PKG_VERSION")
        );
    }

    #[test]
    fn slides_are_few_and_short() {
        for (name, list) in [("welcome", WELCOME), ("news", NEWS)] {
            assert!((1..=5).contains(&list.len()), "{name}: {}", list.len());
            for s in list {
                assert!(
                    !s.title.is_empty() && s.title.chars().count() <= 24,
                    "{}",
                    s.title
                );
                // Two short lines at most on the sheet.
                assert!(
                    s.body.chars().count() <= 130,
                    "{}: {}",
                    s.title,
                    s.body.chars().count()
                );
                if let Some((_, to)) = s.open {
                    assert!(to.starts_with('/'), "{to}");
                }
            }
        }
    }

    #[test]
    fn versions_compare_by_number() {
        assert!(semver("0.10.0") > semver("0.9.3"));
        assert_eq!(semver("1.2"), (1, 2, 0));
    }
}
