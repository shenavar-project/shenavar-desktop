//! The window: sidebar, routes and the state every screen shares.

use dto::{ErrorDto, StatusDto};
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::components::{A, Outlet, ParentRoute, Route, Router, Routes};
use leptos_router::path;

use crate::{api, format, pages, report, send};

/// Shared by every screen. Bumping `epoch` refetches everything (after a sync or login).
#[derive(Clone, Copy)]
pub struct Ctx {
    pub epoch: RwSignal<u32>,
    pub status: LocalResource<Result<StatusDto, ErrorDto>>,
    pub syncing: RwSignal<bool>,
    /// The report dialog, while open (`report::open`).
    pub report: RwSignal<Option<report::Open>>,
    /// Picturing the window for a report.
    pub capturing: RwSignal<bool>,
    /// The confirm dialog for requests to the system, while open (`send::confirm`).
    pub send: RwSignal<Option<send::Batch>>,
    /// The confirm dialog keeps sending with its sheet put away («ادامه در پس‌زمینه»): only
    /// its pill shows, and the window can be used meanwhile.
    pub send_away: RwSignal<bool>,
    /// The confirm dialog is sending right now.
    pub send_busy: RwSignal<bool>,
    /// Bumped when a new batch replaces a finished one put away, so the dialog starts afresh.
    pub send_gen: RwSignal<u32>,
    /// Requests put aside on the Requests page («افزودن به صف»), sent together with «ارسال صف».
    pub queue: RwSignal<Vec<send::Queued>>,
    /// The screens visited in this window, oldest first, the current one last (`follow_trail`):
    /// the toolbar's back button goes to the one before.
    pub trail: RwSignal<Vec<String>>,
    /// A short message at the foot of the window (`toast`), with a number so a new one restarts
    /// its timer.
    pub toast: RwSignal<Option<(u32, String)>>,
    /// The lotus popup, while open (`lotus::LotusPopup`).
    pub lotus: RwSignal<Option<crate::lotus::Open>>,
    /// The secret room is open (`secret::SecretRoom`).
    pub secret: RwSignal<bool>,
    /// …and was found on this computer, so Settings shows the way in.
    pub secret_found: RwSignal<bool>,
    /// The experimental features that are on (`exp::Exp`, Settings → «آزمایشی»).
    pub exp: RwSignal<crate::exp::Exp>,
    /// The window wears Shenavar's title bar (config `title_bar`, Settings → «نوار عنوان»).
    pub own_bar: RwSignal<bool>,
    /// The skin (`saved_skin`), the app's whole look.
    pub skin: RwSignal<String>,
    /// The skins' moving background (snow, leaves, lights) is on (`saved_motion`).
    pub motion: RwSignal<bool>,
    /// Bumped to open this screen's «i» note from elsewhere (the right-click menu).
    pub info_ask: RwSignal<u32>,
    /// The slides, while open (`tour::Tour`): the welcome or this version's news.
    pub tour: RwSignal<Option<crate::tour::Kind>>,
    /// This window logged in from Setup (a first login shows the welcome).
    pub joined: RwSignal<bool>,
    /// A birthday celebration, while open (`party::Party`).
    pub party: RwSignal<Option<crate::party::Open>>,
    /// The computer's own Do Not Disturb is on, where it can be read (`profile::Who` asks).
    pub device_quiet: RwSignal<bool>,
    /// «ورود در گوشی»: the QR code that signs the phone in, while shown (`pair::PairDialog`).
    pub pair: RwSignal<bool>,
    /// The updater's state, its pill and sheet (`update::Updates`).
    pub updates: crate::update::Updates,
}

/// Shows `text` briefly at the foot of the window.
pub fn toast(text: impl Into<String>) {
    toast_to(ctx().toast, text);
}

/// `toast`, with the signal taken beforehand: for a `spawn_local` task, where `ctx()` panics.
pub fn toast_to(t: RwSignal<Option<(u32, String)>>, text: impl Into<String>) {
    let n = t.get_untracked().map_or(0, |(n, _)| n + 1);
    t.set(Some((n, text.into())));
    set_timeout(
        move || {
            if t.try_get_untracked().flatten().is_some_and(|(m, _)| m == n) {
                t.try_set(None);
            }
        },
        std::time::Duration::from_millis(4200),
    );
}

/// The message `toast` shows.
#[component]
fn Toast() -> impl IntoView {
    let t = ctx().toast;
    move || {
        t.get().map(|(n, text)| {
            view! {
                <div class="toast" role="status" data-n=n.to_string()>
                    <span>{text}</span>
                    <button class="ibtn" type="button" aria-label="بستن" on:click=move |_| t.set(None)>
                        <Icon d="M6 6l12 12M18 6L6 18"/>
                    </button>
                </div>
            }
        })
    }
}

/// Call it while a component or event handler runs, never inside a `spawn_local` task:
/// `leptos::task::spawn_local` doesn't carry the reactive owner, so the lookup panics there
/// and the rest of the task is lost. Take the `Ctx` (it's `Copy`) before spawning.
pub fn ctx() -> Ctx {
    expect_context::<Ctx>()
}

impl Ctx {
    /// Refetches every screen's data.
    pub fn refresh(self) {
        self.epoch.update(|e| *e += 1);
    }
}

/// The period today is in (the Jalali month, or the pay period ending in it), as `(year, month)`.
pub fn current_period(s: &StatusDto) -> (i32, u8) {
    s.period.map_or_else(
        || {
            let j = s.today.jalali();
            (j.year, j.month)
        },
        |p| (p.year, p.month),
    )
}

/// Runs `load()` and reruns it whenever the epoch, or a signal `load` reads before its first
/// `.await`, changes.
pub fn fetch<T, F, Fut>(load: F) -> LocalResource<Result<T, ErrorDto>>
where
    T: Clone + 'static,
    F: Fn() -> Fut + 'static,
    Fut: Future<Output = Result<T, ErrorDto>> + 'static,
{
    let epoch = ctx().epoch;
    LocalResource::new(move || {
        epoch.track();
        load()
    })
}

/// Renders a resource: loading, error banner, or `f(value)`.
pub fn show<T, V>(
    r: LocalResource<Result<T, ErrorDto>>,
    f: impl Fn(T) -> V + Send + Sync + 'static,
) -> impl IntoView
where
    T: Clone + Send + Sync + 'static,
    V: IntoView + 'static,
{
    show_first(r, move |v, _| f(v))
}

/// `show`, also telling `f` whether this is the first time the screen shows its data. Only
/// then do its parts rise in one after another (`.reveal`) and its numbers and charts animate:
/// the refresh after every sync re-renders the same view, and must not replay them.
pub fn show_first<T, V>(
    r: LocalResource<Result<T, ErrorDto>>,
    f: impl Fn(T, bool) -> V + Send + Sync + 'static,
) -> impl IntoView
where
    T: Clone + Send + Sync + 'static,
    V: IntoView + 'static,
{
    let first = StoredValue::new(true);
    move || match r.get() {
        None => view! { <p class="sub">"در حال بارگذاری…"</p> }.into_any(),
        Some(Ok(v)) => {
            let is_first = first.get_value();
            first.set_value(false);
            // `display: contents`: the parts stay children of `.body`'s layout.
            view! { <div class=if is_first { "contents reveal" } else { "contents" }>{f(v, is_first)}</div> }
                .into_any()
        }
        Some(Err(e)) => {
            view! { <div class="banner" role="alert">{api::error_text(&e)}</div> }.into_any()
        }
    }
}

/// Syncs now; the status (and every screen) refreshes when done.
pub fn sync_now() {
    let c = ctx();
    if c.syncing.get_untracked() {
        return;
    }
    c.syncing.set(true);
    spawn_local(async move {
        let _ = api::sync().await;
        c.syncing.set(false);
        c.refresh();
    });
}

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

/// The calendar's layout: its days one under another instead of the month grid. Remembered in
/// this browser only, like the skin; the grid unless the rows were picked.
pub fn saved_calendar_rows() -> bool {
    storage()
        .and_then(|s| s.get_item("cal_rows").ok().flatten())
        .is_some_and(|v| v == "rows")
}

pub fn set_calendar_rows(rows: bool) {
    if let Some(s) = storage() {
        let _ = if rows {
            s.set_item("cal_rows", "rows")
        } else {
            s.remove_item("cal_rows")
        };
    }
}

/// Whether a section of the day panel is open. Remembered in this browser only; `system` is
/// closed by default, the others open.
pub fn saved_day_section(name: &str) -> bool {
    match storage().and_then(|s| s.get_item(&format!("day_sec_{name}")).ok().flatten()) {
        Some(v) => v == "open",
        None => name != "system",
    }
}

pub fn set_day_section(name: &str, open: bool) {
    if let Some(s) = storage() {
        let _ = if open {
            s.set_item(&format!("day_sec_{name}"), "open")
        } else {
            s.set_item(&format!("day_sec_{name}"), "closed")
        };
    }
}

/// `auto`, `light` or `dark`, remembered in this browser only.
pub fn saved_theme() -> String {
    storage()
        .and_then(|s| s.get_item("theme").ok().flatten())
        .unwrap_or_else(|| "auto".into())
}

pub fn set_theme(theme: &str) {
    if let Some(s) = storage() {
        let _ = s.set_item("theme", theme);
    }
    cross_fade();
    apply_saved_theme();
}

/// The skins (whole looks), as `data-skin` names them (ui/style.css), with their Persian names
/// and a line about each. The first is the default. A skin only restyles surfaces: status
/// colors are the same in every one, and no asset, logo or font of the games or systems they
/// nod to is used, only their colors and shapes.
pub const SKINS: [(&str, &str, &str); 17] = [
    (
        "default",
        "پیش‌فرض",
        "شیشه‌ای، روشن یا تیره؛ همان که همیشه بود",
    ),
    (
        "lotus",
        "نیلوفری",
        "همان ظاهر پیش‌فرض، در نیلوفری؛ روزش صورتی و شبش روشن‌تر",
    ),
    (
        "violet",
        "بنفش",
        "همان ظاهر پیش‌فرض، در بنفش؛ روزش بنفش و شبش روشن‌تر",
    ),
    ("green", "سبز ساده", "همان ظاهر پیش‌فرض، در سبز؛ آرام و ساده"),
    ("spring", "بهار", "سبز تازه و شکوفه صورتی؛ شب‌هایش جنگلی"),
    (
        "summer",
        "تابستان",
        "آسمان روشن، شن گرم و نارنجی خورشید؛ شب‌هایش دریایی",
    ),
    (
        "fall",
        "پاییز",
        "کرم و مسی، با برگ‌هایی که می‌ریزند؛ شب‌هایش قهوه‌ای",
    ),
    (
        "winter",
        "زمستان",
        "یخی و روشن، با برفی که می‌بارد؛ شب‌هایش آبی سرد",
    ),
    (
        "xmas",
        "کریسمس",
        "قرمز و سبز کاج، با برف و چراغ‌های رنگی؛ شب‌هایش سبز تیره",
    ),
    (
        "love",
        "عشق",
        "صورتی و سرخ گرم، با حال‌وهوای عاشقانه؛ شب‌هایش شرابی",
    ),
    (
        "sparkle",
        "پینک اسپارکل",
        "صورتی درخشان با ستاره‌هایی که می‌درخشند؛ شب‌هایش بنفش تیره",
    ),
    (
        "chromehearts",
        "کروم هارتز",
        "سیاه و نقره‌ای کرومی، با کنتراست تند؛ روزش روشن و فلزی",
    ),
    (
        "gta6",
        "غروب شهر",
        "به سبک GTA VI: شب بنفش با درخشش گرم غروب؛ روزش پاستلی",
    ),
    (
        "win98",
        "ویندوز ۹۸",
        "خاکستری برجسته و میز کار فیروزه‌ای؛ تیره‌اش طرح «کنتراست بالا»",
    ),
    (
        "winxp",
        "ویندوز XP",
        "قالب Luna با نوار عنوان آبی و دکمه سبز «شروع»؛ تیره‌اش Royale Noir",
    ),
    (
        "win7",
        "ویندوز ۷",
        "شیشه Aero با دکمه‌های براق؛ تیره‌اش شیشه دودی",
    ),
    (
        "terminal",
        "ترمینال",
        "حروف سبز فسفری روی صفحه سیاه؛ روزش کاغذ چاپگر نقطه‌ای",
    ),
];

/// The skin, remembered in this browser only (like the theme and the accent).
pub fn saved_skin() -> String {
    storage()
        .and_then(|s| s.get_item("skin").ok().flatten())
        .filter(|k| SKINS.iter().any(|(s, ..)| s == k))
        .unwrap_or_else(|| "default".into())
}

pub fn set_skin(skin: &str) {
    if let Some(s) = storage() {
        let _ = s.set_item("skin", skin);
    }
    cross_fade();
    apply_saved_skin();
}

pub fn apply_saved_skin() {
    apply_skin(&saved_skin());
    apply_saved_motion();
}

/// Whether the skins' moving background (snow, leaves, lights) is on: remembered in this
/// browser only, like the skin. On unless it was switched off.
pub fn saved_motion() -> bool {
    crate::season::motion_from(
        storage()
            .and_then(|s| s.get_item("motion").ok().flatten())
            .as_deref(),
    )
}

pub fn set_motion(on: bool) {
    if let Some(s) = storage() {
        let _ = if on {
            s.remove_item("motion")
        } else {
            s.set_item("motion", "off")
        };
    }
    apply_saved_motion();
}

/// `data-motion="off"` on the root stops every `.sfx` piece where it is (ui/style.css).
pub fn apply_saved_motion() {
    let Some(root) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.document_element())
    else {
        return;
    };
    if saved_motion() {
        let _ = root.remove_attribute("data-motion");
    } else {
        let _ = root.set_attribute("data-motion", "off");
    }
}

/// Shows `skin` without keeping it (the skin list's live preview). The saved one comes back when
/// the list closes without a choice (`apply_saved_skin`, or this with the saved name).
pub fn preview_skin(skin: &str) {
    if SKINS.iter().any(|(k, ..)| *k == skin) {
        cross_fade();
        apply_skin(skin);
    }
}

fn apply_skin(skin: &str) {
    let Some(root) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.document_element())
    else {
        return;
    };
    match skin {
        "default" => {
            let _ = root.remove_attribute("data-skin");
        }
        s => {
            let _ = root.set_attribute("data-skin", s);
        }
    }
    // The moving backgrounds restart their pieces if showing again stopped them
    // (`season::SeasonFx`).
    if let (Some(w), Ok(e)) = (
        web_sys::window(),
        web_sys::Event::new(crate::season::SKIN_EVENT),
    ) {
        let _ = w.dispatch_event(&e);
    }
}

/// Colors cross-fade for a moment (`html.theme-fade`) while the theme or accent changes.
fn cross_fade() {
    let Some(root) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.document_element())
    else {
        return;
    };
    let _ = root.class_list().add_1("theme-fade");
    set_timeout(
        move || {
            let _ = root.class_list().remove_1("theme-fade");
        },
        std::time::Duration::from_millis(650),
    );
}

pub fn apply_saved_theme() {
    let Some(root) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.document_element())
    else {
        return;
    };
    match saved_theme().as_str() {
        t @ ("light" | "dark") => {
            let _ = root.set_attribute("data-theme", t);
        }
        _ => {
            let _ = root.remove_attribute("data-theme");
        }
    }
    apply_mode();
}

/// Whether the computer asks for dark (`prefers-color-scheme`).
fn system_is_dark() -> bool {
    web_sys::window()
        .and_then(|w| w.match_media("(prefers-color-scheme: dark)").ok().flatten())
        .is_some_and(|m| m.matches())
}

/// Sets `data-mode` (`light` or `dark`) on the root: what the theme setting means right now,
/// «خودکار» following the computer. The skins are written per mode (ui/style.css), so each has a
/// light and a dark look.
pub fn apply_mode() {
    let Some(root) = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.document_element())
    else {
        return;
    };
    let dark = match saved_theme().as_str() {
        "dark" => true,
        "light" => false,
        _ => system_is_dark(),
    };
    let _ = root.set_attribute("data-mode", if dark { "dark" } else { "light" });
}

/// Keeps `data-mode` right while the theme is «خودکار» and the computer switches between light
/// and dark. Once, at startup.
pub fn watch_system_mode() {
    use wasm_bindgen::JsCast;
    let Some(query) = web_sys::window()
        .and_then(|w| w.match_media("(prefers-color-scheme: dark)").ok().flatten())
    else {
        return;
    };
    let on_change = wasm_bindgen::closure::Closure::<dyn Fn()>::new(|| {
        if saved_theme() == "auto" {
            cross_fade();
            apply_mode();
        }
    });
    query.set_onchange(Some(on_change.as_ref().unchecked_ref()));
    // Lives as long as the window.
    on_change.forget();
}

pub const ICON_TODAY: &str = "M12 7v5l3 2M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0z";
pub const ICON_CAL: &str = "M4 5h16v15H4zM4 9.5h16M8.5 3v4M15.5 3v4";
pub const ICON_PROB: &str = "M12 3.5l9 16H3zM12 10v4M12 16.8v.2";
pub const ICON_LEAVE: &str = "M3.5 12a8.5 8.5 0 0 1 17 0zM12 12v6.5a2 2 0 0 1-4 0";
/// A sheet: a table with a header row and a column.
pub const ICON_XLS: &str = "M4 4h16v16H4zM4 9h16M4 14.5h16M10 9v11";
/// The balance: bars of different heights on a baseline.
pub const ICON_BAL: &str = "M5 20v-8M11 20V5M17 20V9M3 20h18";
/// Three lines of different lengths: the right-click menu (the slides and Help draw it).
pub const ICON_MENU: &str = "M4 6h16M4 12h11M4 18h14";
pub const ICON_HELP: &str = "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM9.5 9.5a2.5 2.5 0 1 1 3.5 2.3c-.6.3-1 .9-1 1.6v.6M12 16.8v.2";
pub const ICON_INFO: &str = "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM12 8h.01M12 11v5";
/// A gear of eight teeth around a hub (it was a sun-like dial; 1405/09/07).
pub const ICON_SET: &str = "M10.4 4.57L10.77 2.28H13.23L13.6 4.57L16.12 5.62L18.01 4.26L19.74 5.99L18.38 7.88L19.43 10.4L21.72 10.77V13.23L19.43 13.6L18.38 16.12L19.74 18.01L18.01 19.74L16.12 18.38L13.6 19.43L13.23 21.72H10.77L10.4 19.43L7.88 18.38L5.99 19.74L4.26 18.01L5.62 16.12L4.57 13.6L2.28 13.23V10.77L4.57 10.4L5.62 7.88L4.26 5.99L5.99 4.26L7.88 5.62zM12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6z";
/// An arrow pointing right: "back" in a right-to-left window.
pub const ICON_BACK: &str = "M5 12h14M13 6l6 6-6 6";
/// تراز's symbols: a deficit, overtime, even, not started, the extra a day, a closed period, work.
pub const ICON_DOWN: &str = "M12 5v14M6 13l6 6 6-6";
pub const ICON_UP: &str = "M12 19V5M6 11l6-6 6 6";
pub const ICON_CHECK: &str = "M5 12.5l4.5 4.5L19 7.5";
pub const ICON_WAIT: &str = "M7 3h10M7 21h10M8 3v2a4 4 0 0 0 1.8 3.3L12 10l2.2-1.7A4 4 0 0 0 16 5V3M8 21v-2a4 4 0 0 1 1.8-3.3L12 14l2.2 1.7A4 4 0 0 1 16 19v2";
/// Two arrows, one each way: a punch recorded the other way round (1405/09/25).
pub const ICON_SWAP: &str = "M4 8h15M15 4l4 4-4 4M20 16H5M9 12l-4 4 4 4";
/// A triangle with a mark: a warning (the phone's `exclamationmark_triangle`).
pub const ICON_WARN: &str = "M12 4l9 16H3zM12 10v4.5M12 17.2v.3";
pub const ICON_TIMER: &str = "M12 21a8 8 0 1 0 0-16 8 8 0 0 0 0 16zM12 9v4l2.5 1.5M10 2h4";
pub const ICON_LOCK: &str = "M6 11h12v10H6zM8.5 11V7.5a3.5 3.5 0 0 1 7 0V11";
pub const ICON_WORK: &str = "M3.5 8h17v12h-17zM9 8V5.5h6V8M3.5 13h17";
pub const ICON_SYNC: &str = "M20 11a8 8 0 0 0-14.6-4.5M4 4v3h3M4 13a8 8 0 0 0 14.6 4.5M20 20v-3h-3";

#[component]
pub fn Icon(d: &'static str) -> impl IntoView {
    view! {
        <svg class="ico" viewBox="0 0 24 24" aria-hidden="true">
            <path d=d></path>
        </svg>
    }
}

#[component]
fn NavLink(
    href: String,
    icon: &'static str,
    label: &'static str,
    #[prop(optional)] badge: Option<Signal<String>>,
    /// The badge in the accent: a count of waiting work (the queue), not of problems.
    #[prop(optional)]
    accent: bool,
    /// A count of problems: red while one of them leaves a figure wrong, else yellow
    /// ([`open_problems`]).
    #[prop(optional)]
    critical: Option<Signal<bool>>,
) -> impl IntoView {
    view! {
        <A href=href attr:class="nav">
            <Icon d=icon/>
            <span class="grow">{label}</span>
            // Drawn again when the count changes, so it pops in again.
            {badge.map(|b| move || {
                let v = b.get();
                (!v.is_empty()).then(|| {
                    let (class, title) = match critical.map(|c| c.get()) {
                        _ if accent => ("badge accent", None),
                        Some(true) => ("badge crit", Some(PROBLEMS_CRITICAL)),
                        Some(false) => ("badge warn", Some(PROBLEMS_WARN)),
                        None => ("badge", None),
                    };
                    view! { <span class=class title=title>{v}</span> }
                })
            })}
        </A>
    }
}

/// The badges' words for their color (1405/09/25).
pub const PROBLEMS_CRITICAL: &str = "دست‌کم یکی از این مشکل‌ها حساب را ناقص یا نادرست نگه می‌دارد";
pub const PROBLEMS_WARN: &str = "فقط هشدارند؛ حساب را عوض نمی‌کنند";

/// The period's open problems (a request waiting for approval aside): how many, and whether one
/// leaves a figure wrong until it is fixed (`IssueKind::critical`). The badges are red for that,
/// yellow for warnings only (asked 1405/09/25).
pub fn open_problems(i: &dto::IssuesDto) -> (usize, bool) {
    i.issues
        .iter()
        .filter(|x| x.kind != dto::IssueKind::PendingRequest)
        .fold((0, false), |(n, c), x| (n + 1, c || x.kind.critical()))
}

#[component]
fn Sidebar() -> impl IntoView {
    let c = ctx();
    let location = leptos_router::hooks::use_location();
    // The sidebar stays across screens: recount on each screen change too, as a request sent
    // or a time noted there may have settled an issue.
    let issues = fetch(move || {
        location.pathname.track();
        api::issues()
    });
    let queued = Signal::derive(move || match send::queued(c) {
        0 => String::new(),
        n => format::num(n),
    });
    let problems = Signal::derive(move || match issues.get() {
        Some(Ok(i)) => open_problems(&i),
        _ => (0, false),
    });
    let open_issues = Signal::derive(move || match problems.get().0 {
        0 => String::new(),
        n => format::num(n),
    });
    let critical = Signal::derive(move || problems.get().1);
    // With Problems in the calendar (Settings → «آزمایشی»), their count rides on the calendar's
    // item, which is where they open now (asked 1405/09/25).
    let calendar_issues = Signal::derive(move || {
        if c.exp.get().issues_in_calendar {
            open_issues.get()
        } else {
            String::new()
        }
    });
    let month_href = move || match c.status.get() {
        Some(Ok(s)) => {
            let (y, m) = current_period(&s);
            format!("/month/{y}/{m}")
        }
        _ => "/month".into(),
    };
    let by_period = move || matches!(c.status.get(), Some(Ok(s)) if s.period_start_day > 1);
    // The selection is one pill that slides to the current screen's link (none on screens
    // without one, like a day's page). It jumps into place the first time, then glides.
    let side = NodeRef::<leptos::html::Aside>::new();
    let pill = RwSignal::new(None::<(i32, i32)>);
    // Where it last was: hidden, it stays there, so the next link it goes to is reached from there.
    let last = StoredValue::new((0, 30));
    let glide = RwSignal::new(false);
    Effect::new(move |_| {
        location.pathname.track();
        c.status.track(); // the month links' targets come from it
        request_animation_frame(move || {
            let at = side.get_untracked().and_then(|s| {
                let a = s
                    .query_selector(".nav[aria-current=\"page\"]")
                    .ok()
                    .flatten()?;
                let a: web_sys::HtmlElement = wasm_bindgen::JsCast::dyn_into(a).ok()?;
                Some((a.offset_top(), a.offset_height()))
            });
            let placed = pill.get_untracked().is_some();
            pill.set(at);
            if placed && !glide.get_untracked() {
                glide.set(true);
            }
        });
    });
    let pill_style = move || {
        let (at, shown) = match pill.get() {
            Some(at) => {
                last.set_value(at);
                (at, true)
            }
            None => (last.get_value(), false),
        };
        format!(
            "transform: translateY({}px); height: {}px; opacity: {}",
            at.0,
            at.1,
            u8::from(shown)
        )
    };
    view! {
        <aside class="side glass" class:has-pill=move || pill.get().is_some() aria-label="نوار کناری" node_ref=side>
            <span class=move || if glide.get() { "nav-pill glide" } else { "nav-pill" } style=pill_style aria-hidden="true"></span>
            <div class="brand">
                "شناور" <small>"حضور و غیاب"</small>
                // The build this window is, at the far end of the row: «درباره» spells it out.
                <small class="ver" title=format!("نسخه {}", format::fa(env!("CARGO_PKG_VERSION")))>
                    {format::fa(env!("CARGO_PKG_VERSION"))}
                </small>
            </div>
            <span class="sect">"کارکرد"</span>
            <NavLink href="/".into() icon=ICON_TODAY label="امروز"/>
            {move || view! {
                <NavLink href=month_href() icon=ICON_CAL label=if by_period() { "تقویم دوره" } else { "تقویم ماه" }
                    badge=calendar_issues critical=critical/>
            }}
            // «آزمایشی» (Settings) can take Problems and Requests into the calendar, off this bar.
            {move || (!c.exp.get().issues_in_calendar).then(|| view! {
                <NavLink href="/issues".into() icon=ICON_PROB label="مشکلات" badge=open_issues critical=critical/>
            })}
            <span class="sect">"ابزار"</span>
            // «افزودن به صف»: the requests waiting, on the item that leads to the queue (asked 1405/09/17).
            {move || (!c.exp.get().requests_in_calendar).then(|| view! {
                <NavLink href="/requests".into() icon=ICON_LEAVE label="درخواست‌ها" badge=queued accent=true/>
            })}
            // «آزمایشی» can take this one off the bar too; the calendar's toolbar keeps an
            // Excel icon that opens the same screen.
            {move || (!c.exp.get().excel_hidden).then(|| view! {
                <NavLink href="/reports".into() icon=ICON_XLS label="گزارش‌ها و اکسل"/>
            })}
            <NavLink href="/settings".into() icon=ICON_SET label="تنظیمات"/>
            <NavLink href="/help".into() icon=ICON_HELP label="راهنما"/>
            <NavLink href="/about".into() icon=ICON_INFO label="درباره"/>
            <div style="flex: 1"></div>
            <crate::profile::Who/>
        </aside>
    }
}

/// Keeps `Ctx::trail` as the window moves between screens: a step to the screen before the
/// current one is taken as going back (the back button, or the mouse's back key), anything else
/// as going forward.
fn follow_trail() {
    let trail = ctx().trail;
    let location = leptos_router::hooks::use_location();
    Effect::new(move |_| {
        let here = format!("{}{}", location.pathname.get(), location.search.get());
        trail.update(|t| {
            if t.last() == Some(&here) {
                return;
            }
            if t.len() >= 2 && t[t.len() - 2] == here {
                t.pop();
            } else {
                t.push(here);
            }
        });
    });
}

/// Back to the screen before, on every screen; dimmed on the first one this window showed.
#[component]
fn BackButton() -> impl IntoView {
    let trail = ctx().trail;
    let none = move || trail.with(|t| t.len() < 2);
    let back = move |_| {
        if let Some(h) = web_sys::window().and_then(|w| w.history().ok()) {
            let _ = h.back();
        }
    };
    view! {
        <button class="tbb back" type="button" aria-label="بازگشت" title="بازگشت"
            disabled=none on:click=back>
            <Icon d=ICON_BACK/>
        </button>
    }
}

/// The toolbar at the top of every screen: back, title, and a sync button. `lead` is a group of
/// its own before the buttons (a screen's tabs or filter, as the artboards draw them).
#[component]
pub fn Toolbar(
    title: String,
    #[prop(optional)] lead: Option<Children>,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    let c = ctx();
    view! {
        <div class="tb">
            <span class="tb-start">
                <BackButton/>
                <span class="tbt">{title}</span>
            </span>
            <span class="tb-end">
            {lead.map(|l| view! { <div class="tbg glass tb-lead">{l()}</div> })}
            <div class="tbg glass">
                {children.map(|ch| view! { {ch()} <span class="tb-div" aria-hidden="true"></span> })}
                <report::ReportButton/>
                <button class="tbb" type="button" aria-label="همگام‌سازی" title="همگام‌سازی"
                    disabled=move || c.syncing.get() class:turning=move || c.syncing.get()
                    on:click=move |_| sync_now()>
                    <Icon d=ICON_SYNC/>
                    {move || if c.syncing.get() { "در حال همگام‌سازی…" } else { "" }}
                </button>
                <crate::info::InfoButton/>
            </div>
            </span>
        </div>
    }
}

/// Banners every screen shows: logged out, last sync error.
#[component]
fn StatusBanners() -> impl IntoView {
    let c = ctx();
    // The sync error the user closed: it stays closed until a different one comes. Closing eases
    // the banner away first.
    let closed = RwSignal::new(None::<String>);
    let leaving = RwSignal::new(false);
    move || {
        match c.status.get() {
        Some(Ok(s)) => {
            let logged_out = (!s.logged_in).then(|| view! {
                <div class="banner warn">
                    <span>"هنوز وارد نشده‌ای؛ این‌ها داده‌های آخرین همگام‌سازی است."</span>
                    <A href="/setup" attr:class="btn">"ورود…"</A>
                </div>
            });
            let error = s
                .last_error
                .clone()
                .filter(|e| closed.with(|c| c.as_ref() != Some(e)))
                .map(|e| {
                    let this = e.clone();
                    view! {
                        <div class="banner" class:leaving=move || leaving.get() role="alert">
                            <span class="banner-text">"همگام‌سازی قبلی به خطا خورد: " <span class="ltr">{e}</span></span>
                            <A href="/settings" attr:class="btn">"ارسال گزارش…"</A>
                            <button class="banner-x" type="button" aria-label="بستن" title="بستن"
                                on:click=move |_| {
                                    leaving.set(true);
                                    let this = this.clone();
                                    set_timeout(move || {
                                        closed.set(Some(this));
                                        leaving.set(false);
                                    }, std::time::Duration::from_millis(190));
                                }>
                                <Icon d="M6 6l12 12M18 6L6 18"/>
                            </button>
                        </div>
                    }
                });
            let unchecked = s.accept_invalid_certs.then(|| view! { <CertWarning/> });
            view! { <div class="stack" style="padding: 0 28px; gap: 8px">{unchecked}{logged_out}{error}</div> }.into_any()
        }
        Some(Err(e)) => view! {
            <div style="padding: 0 28px"><div class="banner" role="alert">{api::error_text(&e)}</div></div>
        }.into_any(),
        None => ().into_any(),
    }
    }
}

/// Shown on every screen (and Setup) while certificates are accepted unchecked.
#[component]
pub fn CertWarning() -> impl IntoView {
    view! {
        <div class="banner warn" role="alert">
            <span>"گواهی امنیتی سامانه بررسی نمی‌شود؛ هر کسی که در مسیر شبکه بنشیند می‌تواند خودش را جای سامانه جا بزند و رمزت را ببیند. وقتی لازم نداری، خاموشش کن."</span>
            <A href="/settings" attr:class="btn">"تنظیمات"</A>
        </div>
    }
}

/// The Settings switch for unchecked certificates, as one row (Settings, and Setup when the
/// connection test finds a certificate problem).
#[component]
pub fn CertSwitch() -> impl IntoView {
    let c = ctx();
    let on = move || matches!(c.status.get(), Some(Ok(s)) if s.accept_invalid_certs);
    let set = move |v: bool| {
        spawn_local(async move {
            if let Ok(s) = api::set_accept_invalid_certs(v).await {
                c.status.set(Some(Ok(s)));
            }
        });
    };
    view! {
        <div class="row">
            <span style="display: flex; flex-direction: column; gap: 2px">
                <span>"پذیرفتن گواهی بدون بررسی"</span>
                <span class="sub" style="font-size: 12px">"برای وقتی که گواهی سامانه منقضی یا نامعتبر است. تا روشن است، هر کسی که در مسیر شبکه (وای‌فای، VPN، پروکسی) بنشیند می‌تواند خودش را جای سامانه جا بزند و رمزت را ببیند؛ گواهی که درست شد، خاموشش کن."</span>
            </span>
            <crate::fields::Switch on=Signal::derive(on) label="پذیرفتن گواهی بدون بررسی" set=set/>
        </div>
    }
}

#[component]
pub fn App() -> impl IntoView {
    let epoch = RwSignal::new(0u32);
    let status = LocalResource::new(move || {
        epoch.track();
        api::status()
    });
    provide_context(Ctx {
        epoch,
        status,
        syncing: RwSignal::new(false),
        report: RwSignal::new(None),
        capturing: RwSignal::new(false),
        send: RwSignal::new(None),
        send_away: RwSignal::new(false),
        send_busy: RwSignal::new(false),
        send_gen: RwSignal::new(0),
        queue: RwSignal::new(Vec::new()),
        trail: RwSignal::new(Vec::new()),
        toast: RwSignal::new(None),
        lotus: RwSignal::new(None),
        pair: RwSignal::new(false),
        updates: crate::update::Updates::new(),
        secret: RwSignal::new(false),
        secret_found: RwSignal::new(crate::secret::found()),
        exp: RwSignal::new(crate::exp::Exp::load()),
        own_bar: RwSignal::new(crate::titlebar::shown_last()),
        skin: RwSignal::new(saved_skin()),
        motion: RwSignal::new(saved_motion()),
        info_ask: RwSignal::new(0),
        tour: RwSignal::new(None),
        joined: RwSignal::new(false),
        party: RwSignal::new(None),
        device_quiet: RwSignal::new(false),
    });
    // The app syncs in the background too, and the tray notes times: show what they brought.
    spawn_local(api::on_event("synced", move |_| epoch.update(|e| *e += 1)));
    spawn_local(api::on_event("changed", move |_| epoch.update(|e| *e += 1)));
    crate::motion::follow_window();
    // The window already has the bar chosen (the app applies it before showing it); the page
    // only learns which, and moves over a choice left in the old experiment.
    crate::titlebar::follow(ctx().own_bar);
    let c = ctx();
    // The disclaimer comes before everything, the login included (asked 1405/09/25): `Some(true)`
    // while it waits to be accepted. Set only when it changes, so a refetched status doesn't
    // rebuild the screens; a status that fails doesn't lock the user out.
    let gate = RwSignal::new(None::<bool>);
    Effect::new(move |_| {
        let next = match c.status.get() {
            Some(Ok(s)) => Some(!s.disclaimer_accepted),
            Some(Err(_)) if gate.get_untracked().is_none() => Some(false),
            _ => return,
        };
        if gate.get_untracked() != next {
            gate.set(next);
        }
    });
    // While a dialog is open the page behind it doesn't scroll; the dialog does.
    Effect::new(move |_| {
        // A sending put away in the background doesn't lock the page.
        let open = gate.get() == Some(true)
            || (c.send.with(Option::is_some) && !c.send_away.get())
            || c.report.with(Option::is_some)
            || c.lotus.with(Option::is_some)
            || c.secret.get()
            || c.tour.with(Option::is_some)
            || c.party.with(Option::is_some)
            || c.pair.get()
            || c.updates.open.get();
        if let Some(root) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.document_element())
        {
            let list = root.class_list();
            let _ = if open {
                list.add_1("modal-open")
            } else {
                list.remove_1("modal-open")
            };
        }
    });

    view! {
        <Router>
            {move || match gate.get() {
                None => ().into_any(),
                // Only the disclaimer, and the right-click menu's edit rows behind it.
                Some(true) => view! {
                    <crate::disclaimer::Gate/>
                    <Toast/>
                    <crate::ctxmenu::ContextMenu/>
                }.into_any(),
                Some(false) => view! { <Screens/> }.into_any(),
            }}
        </Router>
    }
}

/// Every screen and dialog, once the disclaimer is accepted.
#[component]
fn Screens() -> impl IntoView {
    view! {
            <Routes fallback=|| view! { <p class="empty-state">"این صفحه پیدا نشد. " <A href="/">"برگرد به امروز"</A></p> }>
                <Route path=path!("/setup") view=pages::setup::Setup/>
                // One Shell for every screen: the sidebar stays while the content changes.
                <ParentRoute path=path!("") view=Shell>
                    <Route path=path!("") view=pages::today::Today/>
                    // The calendar and a day's details beside it are one screen: it stays while
                    // the day changes (`Month` reads the path itself).
                    <ParentRoute path=path!("") view=pages::month::Month>
                        <Route path=path!("month") view=|| ()/>
                        <Route path=path!("month/:y/:m") view=|| ()/>
                        <Route path=path!("day/:y/:m/:d") view=|| ()/>
                    </ParentRoute>
                    <Route path=path!("reports") view=pages::reports::Reports/>
                    <Route path=path!("balance") view=pages::balance::Balance/>
                    <Route path=path!("balance/:y/:m") view=pages::balance::Balance/>
                    <Route path=path!("issues") view=pages::issues::Issues/>
                    <Route path=path!("requests") view=pages::leaves::Requests/>
                    // The period's requests, a page of their own (the form's toolbar icon).
                    <Route path=path!("requests/list") view=pages::leaves::RequestList/>
                    <Route path=path!("leaves") view=pages::leaves::RequestList/>
                    <Route path=path!("settings") view=pages::settings::Settings/>
                    <Route path=path!("about") view=pages::about::About/>
                    <Route path=path!("help") view=pages::help::Help/>
                    // The simulator now lives in Help («امتحان کن»).
                    <Route path=path!("simulator") view=|| view! { <leptos_router::components::Redirect path="/help#try"/> }/>
                    <Route path=path!("changes") view=pages::changes::Changes/>
                </ParentRoute>
            </Routes>
            <report::ReportDialog/>
            <send::SendDialog/>
            <send::QueuePill/>
            <crate::update::UpdatePill/>
            <crate::update::UpdateSheet/>
            <crate::lotus::LotusPopup/>
            <crate::pair::PairDialog/>
            <crate::tour::Tour/>
            <crate::party::Party/>
            <crate::secret::SecretRoom/>
            <Toast/>
            <crate::ctxmenu::ContextMenu/>
            <OpenToday/>
            <SettingsShortcut/>
    }
}

/// `Ctrl+,` (`⌘,` on a Mac) opens Settings, the way every desktop app's settings open.
#[component]
fn SettingsShortcut() -> impl IntoView {
    let navigate = leptos_router::hooks::use_navigate();
    let handle = leptos::prelude::window_event_listener(leptos::ev::keydown, move |e| {
        if (e.ctrl_key() || e.meta_key()) && e.key() == "," {
            e.prevent_default();
            navigate("/settings", Default::default());
        }
    });
    on_cleanup(move || handle.remove());
}

/// The tray's «ساعت دیگری…» opens the window on Today, where any time can be typed.
#[component]
fn OpenToday() -> impl IntoView {
    let navigate = leptos_router::hooks::use_navigate();
    spawn_local(api::on_event("open-today", move |_| {
        navigate("/", Default::default())
    }));
}

/// Sidebar + the current screen. Sends a first-time (or logged-out) user, with no account, to setup.
#[component]
fn Shell() -> impl IntoView {
    let c = ctx();
    let navigate = leptos_router::hooks::use_navigate();
    follow_trail();
    Effect::new(move |_| {
        if let Some(Ok(s)) = c.status.get()
            && s.username.is_none()
        {
            navigate("/setup", Default::default());
        }
    });
    view! {
        <div class="win">
            // Our own bar when Settings → «نوار عنوان» chose it; else the system draws one.
            {move || c.own_bar.get().then(|| view! { <crate::titlebar::TitleBar/> })}
            <div class="win-body">
                // Winter's snow and fall's leaves: behind the page, shown only for those skins.
                <crate::season::SeasonFx/>
                <Sidebar/>
                <main class="main">
                    <StatusBanners/>
                    <Outlet/>
                </main>
            </div>
        </div>
    }
}
