//! The window: sidebar, routes and the state every screen shares.

use dto::{ErrorDto, StatusDto};
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::components::{A, Outlet, ParentRoute, Route, Router, Routes};
use leptos_router::path;
use text::shell as words;

use crate::glass::{Lens, Logo, Sea};
use crate::icons::Duo;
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
    /// What was sent last, request by request (empty until «ارسال» is pressed): the dialog and its pill.
    pub send_states: RwSignal<Vec<send::State>>,
    /// The pill's ✕: the batch put away is done with.
    pub send_shut: RwSignal<bool>,
    /// The requests' sheet is asked for, from a pill or the confirm dialog (`pages::requests::show`); the
    /// sheet opens on it and puts this back.
    pub show_requests: RwSignal<Option<crate::pages::requests::Show>>,
    /// The queue is on the sheet now, so its pill makes way.
    pub in_queue: RwSignal<bool>,
    /// The screens visited in this window, oldest first, the current one last (`follow_trail`):
    /// the toolbar's back button goes to the one before.
    pub trail: RwSignal<Vec<String>>,
    /// A short message at the foot of the window (`toast`), with a number so a new one restarts
    /// its timer.
    pub toast: RwSignal<Option<(u32, String)>>,
    /// The button on that message, while it is the one numbered so (`toast_undo`).
    pub toast_act: RwSignal<Option<(u32, &'static str, Callback<()>)>>,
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
    /// The sync error whose banner the user closed (`StatusBanners`).
    pub closed_error: RwSignal<Option<String>>,
    /// The notifications given (`bell::Bell`); `None` until read.
    pub notices: RwSignal<Option<dto::NoticesDto>>,
    /// The computer has a network (`profile::follow_network`).
    pub network: RwSignal<bool>,
    /// The window that asks for one time of a day, while open (`noted::NoteTime`).
    pub note_time: RwSignal<Option<crate::noted::Ask>>,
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

/// `toast_to` with a button that takes the thing back, or does the next one.
pub fn toast_undo(c: Ctx, text: impl Into<String>, label: &'static str, act: Callback<()>) {
    toast_to(c.toast, text);
    if let Some((n, _)) = c.toast.get_untracked() {
        c.toast_act.set(Some((n, label, act)));
    }
}

/// The message `toast` shows.
#[component]
fn Toast() -> impl IntoView {
    let c = ctx();
    let t = c.toast;
    move || {
        t.get().map(|(n, text)| {
            // Set just after the message itself, so read as it comes.
            let act = move || {
                c.toast_act.get().filter(|a| a.0 == n).map(|(_, label, act)| view! {
                    <button class="btn sm" type="button" on:click=move |_| {
                        t.set(None);
                        act.run(());
                    }>{label}</button>
                })
            };
            view! {
                <div class="toast glass" role="status" data-n=n.to_string()>
                    <span>{text}</span>
                    {act}
                    <button class="ibtn" type="button" aria-label=text::day::CLOSE on:click=move |_| t.set(None)>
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
    show_with(
        r,
        || view! { <p class="sub">{text::calendar::state::LOADING}</p> }.into_any(),
        f,
    )
}

/// `show`, with the screen's own shapes while it loads.
pub fn show_with<T, V>(
    r: LocalResource<Result<T, ErrorDto>>,
    loading: impl Fn() -> AnyView + Send + Sync + 'static,
    f: impl Fn(T) -> V + Send + Sync + 'static,
) -> impl IntoView
where
    T: Clone + Send + Sync + 'static,
    V: IntoView + 'static,
{
    move || {
        match r.get() {
        None => loading(),
        Some(Ok(v)) => {
            // `display: contents`: the parts stay children of `.body`'s layout.
            view! { <div class="contents">{f(v)}</div> }
                .into_any()
        }
        Some(Err(e)) => {
            view! {
                <div class="banner" role="alert"><span class="ban-ic bad"><Icon d=crate::icons::PROB/></span><span>{api::error_text(&e)}</span></div>
            }
            .into_any()
        }
    }
    }
}

/// Syncs now; the status (and every screen) refreshes when done.
pub fn sync_now() {
    sync_with(ctx());
}

/// `sync_now` for a handler that has no context of its own.
pub fn sync_with(c: Ctx) {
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

/// The calendar's layouts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalendarLayout {
    /// The month's grid.
    Grid,
    /// Its days one under another.
    Rows,
    /// Its work days as tubes of hours (the balance's own screen until 1405/10/07).
    Bars,
}

impl CalendarLayout {
    /// How it is stored; the grid is the one without a word, as it was when there were two.
    fn key(self) -> Option<&'static str> {
        match self {
            CalendarLayout::Grid => None,
            CalendarLayout::Rows => Some("rows"),
            CalendarLayout::Bars => Some("bars"),
        }
    }

    fn from_key(key: Option<&str>) -> Self {
        [CalendarLayout::Rows, CalendarLayout::Bars]
            .into_iter()
            .find(|l| key.is_some() && l.key() == key)
            .unwrap_or(CalendarLayout::Grid)
    }
}

/// The layout picked last. Remembered in this browser only, like the skin; the grid until one is.
pub fn saved_calendar_layout() -> CalendarLayout {
    let key = storage().and_then(|s| s.get_item("cal_rows").ok().flatten());
    CalendarLayout::from_key(key.as_deref())
}

pub fn set_calendar_layout(layout: CalendarLayout) {
    if let Some(s) = storage() {
        let _ = match layout.key() {
            Some(k) => s.set_item("cal_rows", k),
            None => s.remove_item("cal_rows"),
        };
    }
}

/// Whether a line of the day's sheet is open (`inputs`, `system`). Remembered in this browser only;
/// closed until opened.
pub fn saved_day_section(name: &str) -> bool {
    match storage().and_then(|s| s.get_item(&format!("day_sec_{name}")).ok().flatten()) {
        Some(v) => v == "open",
        None => false,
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

/// The look the desktop shows through (`saved_see`).
pub const CLEAR: &str = "clear";

/// The skins (whole looks), as `data-skin` names them (ui/style.css), with their Persian names
/// and a line about each. The first is the default. A skin only restyles surfaces: status
/// colors are the same in every one, and no asset, logo or font of the games or systems they
/// nod to is used, only their colors and shapes.
pub const SKINS: [(&str, &str, &str); 18] = [
    (
        "default",
        text::look::skin::DEFAULT_NAME,
        text::look::skin::DEFAULT_NOTE,
    ),
    (CLEAR, text::look::skin::CLEAR, text::look::skin::CLEAR_NOTE),
    (
        "lotus",
        text::look::skin::LOTUS,
        text::look::skin::LOTUS_NOTE,
    ),
    (
        "violet",
        text::look::skin::VIOLET,
        text::look::skin::VIOLET_NOTE,
    ),
    (
        "green",
        text::look::skin::GREEN,
        text::look::skin::GREEN_NOTE,
    ),
    (
        "spring",
        text::look::skin::SPRING,
        text::look::skin::SPRING_NOTE,
    ),
    (
        "summer",
        text::look::skin::SUMMER,
        text::look::skin::SUMMER_NOTE,
    ),
    ("fall", text::look::skin::FALL, text::look::skin::FALL_NOTE),
    (
        "winter",
        text::look::skin::WINTER,
        text::look::skin::WINTER_NOTE,
    ),
    ("xmas", text::look::skin::XMAS, text::look::skin::XMAS_NOTE),
    ("love", text::look::skin::LOVE, text::look::skin::LOVE_NOTE),
    (
        "sparkle",
        text::look::skin::SPARKLE,
        text::look::skin::SPARKLE_NOTE,
    ),
    (
        "chromehearts",
        text::look::skin::CHROME,
        text::look::skin::CHROME_NOTE,
    ),
    ("gta6", text::look::skin::CITY, text::look::skin::CITY_NOTE),
    (
        "win98",
        text::look::skin::WIN98,
        text::look::skin::WIN98_NOTE,
    ),
    (
        "winxp",
        text::look::skin::WINXP,
        text::look::skin::WINXP_NOTE,
    ),
    ("win7", text::look::skin::WIN7, text::look::skin::WIN7_NOTE),
    (
        "terminal",
        text::look::skin::TERMINAL,
        text::look::skin::TERMINAL_NOTE,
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

fn saved_number(key: &str, range: std::ops::RangeInclusive<u16>, usual: u16) -> u16 {
    storage()
        .and_then(|s| s.get_item(key).ok().flatten())
        .and_then(|v| v.parse().ok())
        .map_or(usual, |v: u16| v.clamp(*range.start(), *range.end()))
}

/// How round the corners are, in percent of the look's own (`--ur`, ui/css/tokens.css): a look with
/// square corners keeps them.
pub const RADIUS: (u16, u16) = (0, 160);

pub fn saved_radius() -> u16 {
    saved_number("radius", RADIUS.0..=RADIUS.1, 100)
}

/// How much glass the panes are, in percent (`--gk`, ui/css/tokens.css): 100 clear, the usual look in the
/// middle, and at 0 nothing is blurred or bent behind them any more, for older computers («شیشه‌ی سبک» until
/// 1405/10/08, a switch of its own).
pub const GLASS: (u16, u16) = (0, 100);

pub fn saved_glass() -> u16 {
    if let Some(s) = storage()
        && let Ok(Some(old)) = s.get_item("light-glass")
    {
        let _ = s.remove_item("light-glass");
        if old == "on" {
            let _ = s.set_item("glass", "0");
        }
    }
    saved_number("glass", GLASS.0..=GLASS.1, 50)
}

/// The older systems' looks draw their own bars and menus: no glass in them to set.
pub fn has_glass(skin: &str) -> bool {
    !matches!(skin, "win98" | "winxp" | "win7" | "terminal")
}

/// How much of the desktop shows through the look «شفاف», in percent (`--see`, ui/css/skins.css). Never
/// so much that the words are lost on it.
pub const SEE: (u16, u16) = (10, 80);

pub fn saved_see() -> u16 {
    saved_number("see", SEE.0..=SEE.1, 45)
}

/// Keeps one of the look's sliders, and shows it at once.
pub fn set_look_number(key: &str, value: u16) {
    if let Some(s) = storage() {
        let _ = s.set_item(key, &value.to_string());
    }
    apply_saved_shape();
}

/// The sliders on the root, and whether this window is see-through at all (`commands::see_through`
/// says so before the page starts).
pub fn apply_saved_shape() {
    let Some(w) = web_sys::window() else {
        return;
    };
    let Some(root) = w.document().and_then(|d| d.document_element()) else {
        return;
    };
    let radius = saved_radius();
    let style = web_sys::HtmlElement::from(wasm_bindgen::JsValue::from(root.clone())).style();
    let _ = style.set_property("--ur", &format!("{}", f64::from(radius) / 100.0));
    let glass = saved_glass();
    let _ = style.set_property("--gk", &format!("{}", f64::from(glass) / 100.0));
    let _ = if glass == GLASS.0 {
        root.set_attribute("data-glass", "light")
    } else {
        root.remove_attribute("data-glass")
    };
    let _ = style.set_property("--see", &format!("{}%", saved_see()));
    // The bent edge is drawn for the usual corners only (scripts/make-glass-lens.py).
    let _ = if radius == 100 {
        root.remove_attribute("data-round")
    } else {
        root.set_attribute("data-round", "own")
    };
    if js_sys::Reflect::get(&w, &"__SHENAVAR_CLEAR__".into()).is_ok_and(|v| v.is_truthy()) {
        let _ = root.set_attribute("data-clear", "on");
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

pub use crate::icons::{
    BACK as ICON_BACK, BAL as ICON_BAL, CAL as ICON_CAL, CHECK as ICON_CHECK, HELP as ICON_HELP,
    INFO as ICON_INFO, Icon, LEAVE as ICON_LEAVE, LOCK as ICON_LOCK, PROB as ICON_PROB,
    PROB as ICON_WARN, SET as ICON_SET, SWAP as ICON_SWAP, SYNC as ICON_SYNC, TODAY as ICON_TODAY,
    WAIT as ICON_WAIT, XLS as ICON_XLS,
};
/// The right-click menu, as the slides and Help draw it.
pub const ICON_MENU: &str = "M4 6h16M4 12h11M4 18h14";
/// Below the target, above it.
pub const ICON_DOWN: &str = "M12 5v14M6 13l6 6 6-6";
pub const ICON_UP: &str = "M12 19V5M6 11l6-6 6 6";
pub const ICON_TIMER: &str = "M12 21a8 8 0 1 0 0-16 8 8 0 0 0 0 16zM12 9v4l2.5 1.5M10 2h4";
pub const ICON_WORK: &str = "M3.5 8h17v12h-17zM9 8V5.5h6V8M3.5 13h17";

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
    /// Paths that belong to it besides its own: every period, and a day's page, are the calendar.
    #[prop(optional)]
    under: &'static [&'static str],
) -> impl IntoView {
    let path = leptos_router::hooks::use_location().pathname;
    let class = move || {
        if path.with(|p| under.iter().any(|u| p.starts_with(u))) {
            "nav on"
        } else {
            "nav"
        }
    };
    view! {
        <A href=href attr:class=class>
            <Duo d=icon/>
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
pub const PROBLEMS_CRITICAL: &str = text::issues::badge::CRITICAL;
pub const PROBLEMS_WARN: &str = text::issues::badge::WARNING;

/// The period's open problems (those only told aside, `IssueKind::needs_action`): how many, and whether one
/// leaves a figure wrong until it is fixed (`IssueKind::critical`). The badges are red for that,
/// yellow for warnings only (asked 1405/09/25).
pub fn open_problems(i: &dto::IssuesDto) -> (usize, bool) {
    i.issues
        .iter()
        .filter(|x| x.kind.needs_action())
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
    // What was counted stays while it is counted again: the badge went and popped in anew on every
    // screen, and on every day of the calendar (1405/10/08).
    let problems = Memo::new(move |before: Option<&(usize, bool)>| match issues.get() {
        Some(Ok(i)) => open_problems(&i),
        _ => before.copied().unwrap_or_default(),
    });
    let open_issues = Memo::new(move |_| match problems.get().0 {
        0 => String::new(),
        n => format::num(n),
    });
    let critical = Memo::new(move |_| problems.get().1);
    // With Problems in the calendar (Settings → «چیدمان»), their count rides on the calendar's
    // item, which is where they open now (asked 1405/09/25).
    let calendar_issues = Memo::new(move |_| {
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
    // without one, like the balance). It jumps into place the first time, then glides.
    let side = NodeRef::<leptos::html::Aside>::new();
    let pill = RwSignal::new(None::<(i32, i32)>);
    // Where it last was: hidden, it stays there, so the next link it goes to is reached from there.
    let last = StoredValue::new((0, 34));
    let glide = RwSignal::new(false);
    // Which way its drop was drawn last: the other name plays it again.
    let drops = RwSignal::new(0u32);
    Effect::new(move |_| {
        location.pathname.track();
        c.status.track(); // the month links' targets come from it
        request_animation_frame(move || {
            let at = side.get_untracked().and_then(|s| {
                let a = s
                    .query_selector(".nav[aria-current=\"page\"], .nav.on")
                    .ok()
                    .flatten()?;
                let a: web_sys::HtmlElement = wasm_bindgen::JsCast::dyn_into(a).ok()?;
                Some((a.offset_top(), a.offset_height()))
            });
            let placed = pill.get_untracked().is_some();
            if placed && at.is_some() && at != pill.get_untracked() {
                drops.update(|n| *n += 1);
            }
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
        <aside class="side glass" class:has-pill=move || pill.get().is_some() aria-label=words::SIDEBAR node_ref=side>
            <span class=move || match (glide.get(), drops.get()) {
                    (false, _) => "nav-pill",
                    (true, 0) => "nav-pill glide",
                    (true, n) if n % 2 == 0 => "nav-pill glide drop-a",
                    (true, _) => "nav-pill glide drop-b",
                } style=pill_style aria-hidden="true"></span>
            <div class="brand">
                <Logo size=26/>
                <span>{text::common::APP_NAME}</span>
                // The build this window is: «درباره» spells it out.
                <span class="ver" title=text::settings::sync::version_n(format::fa(env!("CARGO_PKG_VERSION")))>
                    {format::fa(env!("CARGO_PKG_VERSION"))}
                </span>
            </div>
            <NavLink href="/".into() icon=ICON_TODAY label=text::calendar::nav::TODAY/>
            {move || view! {
                <NavLink href=month_href() icon=ICON_CAL label=if by_period() { words::CALENDAR_PERIOD } else { words::CALENDAR_MONTH }
                    badge=calendar_issues.into() critical=critical.into()
                    under=if c.exp.get().excel_hidden { &["/month", "/day", "/reports"] } else { &["/month", "/day"] }/>
            }}
            // Problems, Requests and Reports live in the calendar; «چیدمان» (Settings) can give each
            // its own place here again.
            {move || (!c.exp.get().issues_in_calendar).then(|| view! {
                <NavLink href="/issues".into() icon=ICON_PROB label=text::day::issues::TITLE badge=open_issues.into() critical=critical.into()/>
            })}
            // «افزودن به صف»: the requests waiting, on the item that leads to the queue (asked 1405/09/17).
            {move || (!c.exp.get().requests_in_calendar).then(|| view! {
                <NavLink href="/requests".into() icon=ICON_LEAVE label=text::settings::request::TITLE badge=queued accent=true/>
            })}
            {move || (!c.exp.get().excel_hidden).then(|| view! {
                <NavLink href="/reports".into() icon=ICON_XLS label=text::calendar::toolbar::REPORTS_LABEL/>
            })}
            <span class="side-line" aria-hidden="true"></span>
            <NavLink href="/settings".into() icon=ICON_SET label=text::settings::TITLE/>
            <NavLink href="/help".into() icon=ICON_HELP label=text::settings::more::HELP under=&["/help", "/simulator"]/>
            <NavLink href="/about".into() icon=ICON_INFO label=text::settings::more::ABOUT under=&["/about", "/changes"]/>
            <div style="flex: 1"></div>
            <crate::profile::Who/>
        </aside>
    }
}

/// Where a screen is on the side bar, from the top, whether or not it is shown there.
fn floor(path: &str) -> usize {
    const FLOORS: [&[&str]; 8] = [
        &["/month", "/day", "/balance"],
        &["/issues"],
        &["/requests", "/leaves"],
        &["/reports"],
        &["/settings", "/rules"],
        &["/help", "/simulator"],
        &["/about"],
        &["/changes"],
    ];
    FLOORS
        .iter()
        .position(|f| f.iter().any(|p| path.starts_with(p)))
        .map_or(0, |n| n + 1)
}

/// Keeps `Ctx::trail` as the window moves between screens: a step to the screen before the
/// current one is taken as going back (the back button, or the mouse's back key), anything else
/// as going forward.
fn follow_trail() {
    let trail = ctx().trail;
    let location = leptos_router::hooks::use_location();
    // Which way the next screen comes in (`glide::arrive`): from below when it is further down the side bar, from
    // above when it is further up.
    Effect::new(move |before: Option<usize>| {
        let now = floor(&location.pathname.get());
        if let Some(was) = before.filter(|w| *w != now)
            && let Some(root) = document().document_element()
        {
            let _ = root.set_attribute("data-way", if now > was { "down" } else { "up" });
        }
        now
    });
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
        <button class="tb-back glass pane-36" type="button" aria-label=words::BACK title=words::BACK
            disabled=none on:click=back>
            <Icon d=ICON_BACK/>
        </button>
    }
}

/// The toolbar at the top of every screen: back, the title, then the screen's own buttons, the
/// report and sync. `lead` and `mid` are capsules of their own before them (a screen's tabs, its
/// period, the calendar's words), `end` goes after sync (Today's bell).
#[component]
pub fn Toolbar(
    title: String,
    #[prop(optional)] lead: Option<Children>,
    #[prop(optional)] mid: Option<Children>,
    #[prop(optional)] children: Option<Children>,
    #[prop(optional)] end: Option<Children>,
) -> impl IntoView {
    view! {
        <div class="tb">
            <span class="tb-start">
                <BackButton/>
                <crate::info::InfoButton title/>
            </span>
            <span class="tb-end">
                {lead.map(|l| view! { <div class="tbg glass pane-36 tb-lead">{l()}</div> })}
                {mid.map(|m| view! { <div class="tbg glass pane-36 tb-mid">{m()}</div> })}
                <div class="tbg glass pane-36">
                    {children.map(|ch| view! { {ch()} <span class="tb-div" aria-hidden="true"></span> })}
                    <report::ReportButton/>
                    <SyncButton/>
                    {end.map(|e| e())}
                </div>
            </span>
        </div>
        <StatusBanners/>
    }
}

/// Reads the system again; its arrows turn while it does.
#[component]
pub fn SyncButton() -> impl IntoView {
    let c = ctx();
    let label = move || {
        if c.syncing.get() {
            text::settings::sync::RUNNING
        } else {
            text::settings::sync::BUTTON
        }
    };
    view! {
        <button class="tbb icon" type="button" aria-label=label title=label
            disabled=move || c.syncing.get() class:turning=move || c.syncing.get()
            on:click=move |_| sync_now()>
            <Icon d=ICON_SYNC/>
        </button>
    }
}

/// One line at the top of every screen: a mark, what is wrong and how old the data is, and what to
/// do about it.
#[component]
fn Notice(
    icon: &'static str,
    title: String,
    #[prop(into)] sub: String,
    /// The mark is red (a problem), gray (just so) or yellow (a warning).
    tone: &'static str,
    /// Read out at once.
    #[prop(default = false)]
    alert: bool,
    #[prop(optional)] children: Option<Children>,
) -> impl IntoView {
    view! {
        <div class="banner" role=if alert { "alert" } else { "status" }>
            <span class=format!("ban-ic {tone}") aria-hidden="true"><Icon d=icon/></span>
            <span class="two">
                <b>{title}</b>
                {(!sub.is_empty()).then(|| view! { <span class="sub">{sub.clone()}</span> })}
            </span>
            {children.map(|c| c())}
        </div>
    }
}

/// Banners every screen shows: signed out, no network, the system silent, the last sync's error.
#[component]
fn StatusBanners() -> impl IntoView {
    use words::banner as w;
    let c = ctx();
    // The sync error the user closed: it stays closed until a different one comes. Closing eases
    // the banner away first.
    let closed = c.closed_error;
    // Only what the banners say: a refresh that changes nothing here leaves them standing.
    let shown = Memo::new(move |_| match c.status.get() {
        Some(Ok(s)) => {
            let now = js_sys::Date::now();
            let age = s.last_sync.map(|t| format::ago((now / 1000.0) as i64 - t));
            let network = c.network.get();
            Some(Ok((
                s.logged_in,
                network,
                s.reachable,
                s.last_error.clone(),
                s.accept_invalid_certs,
                age,
            )))
        }
        Some(Err(e)) => Some(Err(api::error_text(&e))),
        None => None,
    });
    move || {
        let (logged_in, network, reachable, error, unchecked, age) = match shown.get() {
            Some(Ok(s)) => s,
            Some(Err(e)) => {
                return view! {
                    <div class="banners"><Notice icon=ICON_PROB title=e sub="" tone="bad" alert=true/></div>
                }
                .into_any();
            }
            None => return ().into_any(),
        };
        let data = age.map_or_else(|| w::NO_DATA.to_string(), w::data_from);
        let retry = move || {
            view! {
                <button class="btn" type="button" disabled=move || c.syncing.get() on:click=move |_| sync_now()>
                    {move || if c.syncing.get() { text::settings::sync::RUNNING } else { w::RETRY }}
                </button>
            }
        };
        let notice = if !logged_in {
            view! {
                <Notice icon=crate::icons::LOCK title=w::OUT.into() sub=data tone="">
                    <A href="/setup" attr:class="btn">{w::SIGN_IN}</A>
                </Notice>
            }
            .into_any()
        } else if !network {
            view! { <Notice icon=ICON_PROB title=w::OFFLINE.into() sub=w::offline_sub(data) tone=""/> }
                .into_any()
        } else {
            error
                .filter(|e| closed.with(|c| c.as_ref() != Some(e)))
                .map(|e| {
                    let this = e.clone();
                    // The system silent: how old the data is says more than the error's own words.
                    let (title, sub) = if reachable == Some(false) {
                        (w::NO_ANSWER, data)
                    } else {
                        (w::FAILED, e.clone())
                    };
                    view! {
                        <div class="ban-wrap" title=e>
                            <Notice icon=ICON_PROB title=title.into() sub=sub tone="bad" alert=true>
                                {retry()}
                                <button class="ibtn" type="button" aria-label=text::day::CLOSE title=text::day::CLOSE
                                    on:click=move |e| {
                                        let banner = crate::glide::holds(&e, ".ban-wrap");
                                        let around = crate::glide::Around::of(&banner.into_iter().collect::<Vec<_>>());
                                        closed.set(Some(this.clone()));
                                        around.settle();
                                    }>
                                    <Icon d=crate::icons::X/>
                                </button>
                            </Notice>
                        </div>
                    }
                })
                .into_any()
        };
        view! { <div class="banners">{unchecked.then(|| view! { <CertWarning/> })}{notice}</div> }
            .into_any()
    }
}

/// Shown on every screen (and Setup) while certificates are accepted unchecked.
#[component]
pub fn CertWarning() -> impl IntoView {
    view! {
        <Notice icon=ICON_PROB title=words::banner::CERTIFICATE.into() sub="" tone="warn" alert=true>
            <A href="/settings" attr:class="btn">{text::settings::TITLE}</A>
        </Notice>
    }
}

/// The Settings switch for unchecked certificates, as one row (Settings, and Setup when the
/// connection test finds a certificate problem).
#[component]
pub fn CertSwitch(
    /// A word before it is on (what it risks takes its place then).
    #[prop(optional)]
    note: &'static str,
) -> impl IntoView {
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
            <span class="lbl">
                <span>{text::settings::security::ACCEPT_ANY}</span>
                // What it risks, while it is on.
                {move || if on() {
                    view! { <span class="hint bad">{words::banner::CERTIFICATE_HELP}</span> }.into_any()
                } else if note.is_empty() {
                    ().into_any()
                } else {
                    view! { <span class="hint">{note}</span> }.into_any()
                }}
            </span>
            <crate::fields::Switch on=Signal::derive(on) label=text::settings::security::ACCEPT_ANY set=set/>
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
        send_states: RwSignal::new(Vec::new()),
        send_shut: RwSignal::new(false),
        show_requests: RwSignal::new(None),
        in_queue: RwSignal::new(false),
        trail: RwSignal::new(Vec::new()),
        toast: RwSignal::new(None),
        toast_act: RwSignal::new(None),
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
        closed_error: RwSignal::new(None),
        notices: RwSignal::new(None),
        network: RwSignal::new(true),
        note_time: RwSignal::new(None),
    });
    // The app syncs in the background too, and the tray notes times: show what they brought.
    spawn_local(api::on_event("synced", move |_| epoch.update(|e| *e += 1)));
    spawn_local(api::on_event("changed", move |_| epoch.update(|e| *e += 1)));
    let c = ctx();
    spawn_local(api::on_event("noticed", move |_| crate::bell::refresh(c)));
    crate::bell::refresh(c);
    crate::motion::follow_window();
    crate::motion::follow_presses();
    crate::glide::follow_rows();
    crate::motion::follow_rest();
    crate::motion::follow_scroll();
    crate::motion::follow_light();
    crate::native::settle();
    // The window already has the bar chosen (the app applies it before showing it); the page
    // only learns which, and moves over a choice left in the old experiment.
    crate::titlebar::follow(ctx().own_bar);
    let c = ctx();
    crate::profile::follow_network(c.network);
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
            || c.note_time.with(Option::is_some)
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
            <Routes fallback=|| view! { <p class="empty-state">{words::not_found::TEXT} <A href="/">{words::not_found::BACK}</A></p> }>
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
                    <Route path=path!("reports/:y/:m") view=pages::reports::Reports/>
                    // The balance is on the calendar since 1405/10/07: its bars are a layout there.
                    <Route path=path!("balance") view=ToBars/>
                    <Route path=path!("balance/:y/:m") view=ToBars/>
                    <Route path=path!("issues") view=pages::issues::Issues/>
                    <Route path=path!("requests") view=pages::requests::Requests/>
                    // The period's requests, a page of their own (the form's toolbar icon).
                    <Route path=path!("requests/list") view=pages::requests::Requests/>
                    <Route path=path!("leaves") view=pages::requests::Requests/>
                    <Route path=path!("settings") view=pages::settings::Settings/>
                    <Route path=path!("about") view=pages::about::About/>
                    <Route path=path!("help") view=pages::help::Help/>
                    <Route path=path!("simulator") view=pages::simulator::Simulator/>
                    <Route path=path!("changes") view=pages::changes::Changes/>
                </ParentRoute>
            </Routes>
            <report::ReportDialog/>
            <send::SendDialog/>
            <send::QueuePill/>
            <send::SendPill/>
            <crate::update::UpdatePill/>
            <crate::update::UpdateSheet/>
            <crate::lotus::LotusPopup/>
            <crate::pair::PairDialog/>
            <crate::noted::NoteTime/>
            <crate::tour::Tour/>
            <crate::party::Party/>
            <crate::secret::SecretRoom/>
            <Toast/>
            <crate::ctxmenu::ContextMenu/>
            <OpenToday/>
            <crate::native::WindowKeys/>
    }
}

/// `/balance…`, from before: the calendar of that period, as bars.
#[component]
fn ToBars() -> impl IntoView {
    let params = leptos_router::hooks::use_params_map().get_untracked();
    let path = match (params.get("y"), params.get("m")) {
        (Some(y), Some(m)) => format!("/month/{y}/{m}?view=bars"),
        _ => "/month?view=bars".to_string(),
    };
    let options = leptos_router::NavigateOptions {
        replace: true,
        ..Default::default()
    };
    view! { <leptos_router::components::Redirect path=path options=options/> }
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
        <div class="win" class:own-bar=move || c.own_bar.get()>
            // Our own bar when Settings → «نوار عنوان» chose it; else the system draws one.
            {move || c.own_bar.get().then(|| view! { <crate::titlebar::TitleBar/> })}
            <Sea/>
            <Lens/>
            <div class="win-body">
                // Winter's snow and fall's leaves: behind the page, shown only for those skins.
                <crate::season::SeasonFx/>
                <Sidebar/>
                <div class="edge" aria-hidden="true"></div>
                <main class="main">
                    <Outlet/>
                </main>
            </div>
        </div>
    }
}
