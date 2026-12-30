//! The slides (asked 1405/08/30, "like when you freshly install Telegram"): a welcome after the
//! first login, and this version's news («تازه‌ها») once after an update. Hand-picked, a phrase and a
//! small live "try it" each; skipped with Esc or «رد کردن», shown again from «تغییرات» (news) and Help
//! (welcome). Config `tour_seen` keeps the version whose slides were closed.
//!
//! `NEWS` is this build's highlights and `NEWS_FOR` the version they are for: at release, set it
//! to the new version with that version's slides (or empty `NEWS`). A test fails once the app's
//! version passes it, so old news never come back dressed as new. The first one says what isn't
//! where it was ([`MOVES`]), since that is what sends people looking.

use leptos::prelude::*;
use leptos::task::spawn_local;
use text::tour as words;
use wasm_bindgen::JsCast;

use crate::api;
use crate::app::ctx;
use crate::dialog::{Dialog, Shut};
use crate::fields::{ClockInput, Slide as Slider};
use crate::format::{clock, num, weekday_day};
use crate::icons::{self, Icon};
use crate::motion::Swap;
use crate::shots::Shots;

/// Which slides.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Welcome,
    News,
}

/// A slide's live "try it".
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Try {
    /// Pick an arrival time; the exit with no deficit comes from `api::simulate`.
    Exit,
    /// Sample calendar cells in the status colors; pressing one says what it means.
    Cells,
    /// A sample day with its exit missing, and the time «ثبت سریع» would propose. Calls nothing.
    Quick,
    /// The skins, applied for real.
    Skins,
    /// What moved, in two pictures: the version before, and this one.
    Moves,
    /// Seven days that turn from cells into rows into bars.
    Views,
    /// A sample day to right-click; a sample menu opens in the slide.
    RightClick,
    /// How round the corners are, applied for real.
    Corners,
}

#[derive(Debug, Clone, Copy)]
pub struct Slide {
    pub title: &'static str,
    pub body: &'static str,
    pub try_it: Try,
    /// A link that closes the slides and goes somewhere.
    pub open: Option<(&'static str, &'static str)>,
}

/// What Shenavar does, after the first login.
pub const WELCOME: &[Slide] = &[
    Slide {
        title: words::steps::LEAVE_TITLE,
        body: words::steps::LEAVE,
        try_it: Try::Exit,
        open: None,
    },
    Slide {
        title: words::steps::CALENDAR_TITLE,
        body: words::steps::CALENDAR,
        try_it: Try::Cells,
        open: Some((words::slide::CALENDAR_LINK, "/month")),
    },
    Slide {
        title: words::steps::PROBLEMS_TITLE,
        body: words::steps::PROBLEMS,
        try_it: Try::Quick,
        open: Some((text::balance::unsettled::SEE_PROBLEMS, "/issues")),
    },
    Slide {
        title: words::steps::YOURS_TITLE,
        body: words::steps::YOURS,
        try_it: Try::Skins,
        open: None,
    },
];

/// The version `NEWS` is for: the next one, whose slides these are.
pub const NEWS_FOR: &str = "1.2.0";

/// This version's highlights.
pub const NEWS: &[Slide] = &[
    Slide {
        title: words::fresh::MOVED_TITLE,
        body: words::fresh::MOVED,
        try_it: Try::Moves,
        open: Some((words::fresh::LAYOUT_LINK, "/settings")),
    },
    Slide {
        title: words::fresh::VIEWS_TITLE,
        body: words::fresh::VIEWS,
        try_it: Try::Views,
        open: Some((words::slide::CALENDAR_LINK, "/month")),
    },
    Slide {
        title: words::fresh::MENU_TITLE,
        body: words::fresh::MENU,
        try_it: Try::RightClick,
        open: None,
    },
    Slide {
        title: words::fresh::LOOK_TITLE,
        body: words::fresh::LOOK,
        try_it: Try::Corners,
        open: Some((words::fresh::LOOK_LINK, "/settings")),
    },
];

/// A thing that isn't where it was in the version before.
#[derive(Debug, Clone, Copy)]
pub struct Move {
    /// Its pictures (`shots`).
    pub pic: &'static str,
    pub name: &'static str,
    pub from: &'static str,
    pub to: &'static str,
    /// The way there.
    pub path: Option<&'static str>,
}

pub const MOVES: &[Move] = {
    use words::moved as w;
    const fn moved(
        pic: &'static str,
        name: &'static str,
        from: &'static str,
        to: &'static str,
        path: Option<&'static str>,
    ) -> Move {
        Move {
            pic,
            name,
            from,
            to,
            path,
        }
    }
    const BARS: Option<&str> = Some("/month?view=bars");
    &[
        moved(
            "problems",
            text::issues::TITLE,
            w::SIDE,
            w::OVER_CALENDAR,
            Some("/month"),
        ),
        moved(
            "requests",
            text::requests::TITLE,
            w::SIDE,
            w::OVER_CALENDAR,
            Some("/month"),
        ),
        moved(
            "reports",
            w::REPORTS,
            w::SIDE,
            w::OVER_CALENDAR,
            Some("/month"),
        ),
        moved("views", w::VIEWS, w::TOP_BAR, w::VIEWS_TO, Some("/month")),
        moved("balance", w::BALANCE, w::BALANCE_PAGE, w::BALANCE_TO, BARS),
        moved("sums", w::SUMS, w::BALANCE_PAGE, w::SUMS_TO, Some("/month")),
        moved("ring", w::RING, w::RING_FROM, w::RING_TO, Some("/")),
        moved("info", w::NOTE, w::NOTE_FROM, w::NOTE_TO, None),
        moved(
            "sample",
            w::SAMPLE_DAY,
            w::SAMPLE_DAY_FROM,
            w::SAMPLE_DAY_TO,
            Some("/simulator"),
        ),
        moved(
            "lab",
            w::LAYOUT,
            w::LAYOUT_FROM,
            w::LAYOUT_TO,
            Some("/settings"),
        ),
    ]
};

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
const SKIN_CHOICES: [&str; 6] = ["default", "fall", "gta6", "winter", "lotus", "terminal"];

#[component]
fn SkinChips() -> impl IntoView {
    let c = ctx();
    view! {
        <div class="tour-skins" role="group" aria-label=text::settings::look::SKIN>
            {SKIN_CHOICES.iter().filter_map(|k| crate::app::SKINS.iter().find(|(s, ..)| s == k)).enumerate().map(|(i, (key, name, _))| {
                let key = *key;
                let on = move || c.skin.with(|s| s == key);
                view! {
                    <button class="skin" type="button" role="radio" aria-checked=move || on().to_string()
                        style=format!("--i: {i}") on:click=move |_| {
                            // The window itself stops being see-through with the clear look.
                            if c.skin.with_untracked(|s| s == crate::app::CLEAR) {
                                spawn_local(async { let _ = api::set_clear_window(false).await; });
                            }
                            crate::app::set_skin(key);
                            c.skin.set(key.to_string());
                        }>
                        {crate::pages::settings::skin_picture(key)}
                        <span>{*name}</span>
                    </button>
                }
            }).collect_view()}
        </div>
        <p class="sub">{words::steps::LOOK_NOTE}</p>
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
    let (lo, hi, start, departure) = policy.map_or((450, 660, 500, 1020), |p| {
        let lo = p.count_from.0.max(p.float_start.0 - 60);
        let hi = (p.core_start.0 + 60).min(p.count_until.0);
        (lo, hi, (p.float_start.0 + 20).clamp(lo, hi), p.float_end.0)
    });
    let at = RwSignal::new(start as u16);
    let result = RwSignal::new(None::<Result<Option<domain::Minutes>, ()>>);
    Effect::new(move |_| {
        let a = i32::from(at.get());
        spawn_local(async move {
            let r = api::simulate(a, departure.max(a + 1)).await;
            // Only the latest answer, if the slider moved on meanwhile.
            if at.try_get_untracked().map(i32::from) == Some(a) {
                result.try_set(Some(r.map(|s| s.earliest_exit).map_err(|_| ())));
            }
        });
    });
    let says = |m: u16| clock(domain::Minutes(i32::from(m)));
    let line = Signal::derive(move || match result.get() {
        Some(Ok(Some(t))) => text::today::headline::leave_at(clock(t)),
        Some(Ok(None)) => words::sample::NO_ZERO.to_string(),
        Some(Err(())) => words::sample::UNKNOWN.to_string(),
        None => String::new(),
    });
    view! {
        <div class="grp tour-exit">
            <div class="tour-exit-row">
                <label for="tour-arrive">{text::common::punch::ENTRY}</label>
                <b class="tour-pill">{move || says(at.get())}</b>
            </div>
            <div class="hour-s">
                <span class="sub">{says(lo as u16)}</span>
                <Slider id="tour-arrive" label=text::common::punch::ENTRY range=(lo as u16, hi as u16) step=5 value=at say=says on_input=|_| ()/>
                <span class="sub">{says(hi as u16)}</span>
            </div>
            <p class="tour-exit-out" aria-live="polite">{move || line.get()}</p>
        </div>
    }
}

#[component]
fn CellsTry() -> impl IntoView {
    use text::calendar::cell as t;
    // Five days of one week: the number, the cell's look, its lines and what it means.
    const CELLS: [(u8, &str, &str, &str, &str); 5] = [
        (
            11,
            "cell f-bad loud",
            "0:00",
            text::calendar::legend::DEFICIT,
            words::steps::DAY_DEFICIT,
        ),
        (12, "cell f-leave", "", t::LEAVE, words::steps::DAY_LEAVE),
        (13, "cell", "9:00", "", words::steps::DAY_COMPLETE),
        (
            14,
            "cell f-tele h-note",
            "9:00",
            "",
            words::steps::DAY_REMOTE,
        ),
        (15, "cell", "9:00", "", words::steps::DAY_COMPLETE),
    ];
    let picked = RwSignal::new(2usize);
    let day = move |i: usize| {
        domain::Date::from_jalali(1405, 7, CELLS[i].0)
            .map(weekday_day)
            .unwrap_or_default()
    };
    let title = Signal::derive(move || day(picked.get()));
    let means = Signal::derive(move || CELLS[picked.get()].4.to_string());
    view! {
        <div class="grp tour-cells" role="group" aria-label=words::sample::DAYS>
            {CELLS.iter().enumerate().map(|(i, (n, class, hours, word, _))| view! {
                <button class=*class class:sel=move || picked.get() == i type="button" style=format!("--i: {i}")
                    aria-pressed=move || (picked.get() == i).to_string()
                    on:click=move |_| picked.set(i)>
                    <span class="num">{num(n)}</span>
                    {(!hours.is_empty()).then(|| view! { <span class="ln big">{crate::format::fa(hours)}</span> })}
                    {(!word.is_empty()).then(|| view! { <span class="ln word" class:bad=i == 0>{*word}</span> })}
                    {(i == 3).then(|| view! { <span class="memo"><Icon d=icons::MEMO/></span> })}
                </button>
            }).collect_view()}
        </div>
        <div class="grp"><div class="row tour-day" aria-live="polite">
            <span class="lbl"><b><Swap value=title/></b><span class="hint"><Swap value=means/></span></span>
        </div></div>
    }
}

#[component]
fn QuickTry() -> impl IntoView {
    // The proposal comes a moment later, as the button would bring it.
    let at = RwSignal::new(String::new());
    let come = set_timeout_with_handle(
        move || {
            at.try_set(clock(domain::Minutes(17 * 60 + 5)));
        },
        std::time::Duration::from_millis(720),
    )
    .ok();
    on_cleanup(move || {
        if let Some(h) = come {
            h.clear();
        }
    });
    let day = domain::Date::from_jalali(1405, 7, 6)
        .map(weekday_day)
        .unwrap_or_default();
    view! {
        <div class="grp tour-quick">
            <div class="row tour-quick-h"><b>{day}</b></div>
            <div class="row"><span>{text::common::punch::ENTRY}</span><b>{clock(domain::Minutes(8 * 60 + 5))}</b></div>
            <div class="row">
                <label for="tour-quick-at" class="tour-bolt"><Icon d=icons::BOLT/>{words::steps::EXIT_PROPOSED}</label>
                <span class="tour-at" class:came=move || at.with(|a| !a.is_empty())>
                    <ClockInput id="tour-quick-at" value=at placeholder="–"/>
                </span>
            </div>
        </div>
        <p class="sub">{words::sample::QUICK_NOTE}</p>
    }
}

/// Its old place, struck through, and the new one arriving beside it.
#[component]
fn MovesTry(go: Callback<&'static str>) -> impl IntoView {
    let at = RwSignal::new(0usize);
    view! {
        <div class="tour-moves">
            <For each=move || [at.get()] key=|i| *i children=move |i| {
                let m = MOVES[i];
                view! {
                    <div class="stack">
                        <Shots name=m.pic from=m.from.to_string() to=m.to.to_string()/>
                        {m.path.map(|path| view! {
                            <button class="link" type="button" on:click=move |_| go.run(path)>{words::moved::SHOW}</button>
                        })}
                    </div>
                }
            }/>
            <span class="chips" role="group" aria-label=words::fresh::MOVED_TITLE>
                {MOVES.iter().enumerate().map(|(i, m)| view! {
                    <button class="chipb" type="button" style=format!("--i: {i}") aria-pressed=move || (at.get() == i).to_string()
                        on:click=move |_| at.set(i)>{m.name}</button>
                }).collect_view()}
            </span>
        </div>
    }
}

/// A day of the sample week in each layout: left, top, width and height in percent.
fn spot(view: usize, i: usize, worked: f64) -> [f64; 4] {
    let n = i as f64;
    match view {
        // Cells, four and three, from the right.
        0 => {
            let (row, col) = ((i / 4) as f64, (i % 4) as f64);
            [76.0 - col * 25.0, row * 52.0, 23.0, 46.0]
        }
        1 => [0.0, n * 14.6, 100.0, 12.0],
        _ => [88.0 - n * 14.3, 100.0 - worked, 9.0, worked],
    }
}

#[component]
fn ViewsTry() -> impl IntoView {
    const DAYS: [(&str, f64); 7] = [
        ("", 88.0),
        ("f-bad", 42.0),
        ("", 96.0),
        ("f-tele", 88.0),
        ("f-leave", 88.0),
        ("", 74.0),
        ("f-off", 8.0),
    ];
    let names = [
        (words::fresh::GRID, icons::GRID),
        (words::fresh::TABLE, icons::ROWS),
        (words::fresh::BARS, icons::BAL),
    ];
    let view = RwSignal::new(0usize);
    // Goes round by itself until it is touched.
    let touched = StoredValue::new(false);
    let turn = set_interval_with_handle(
        move || {
            if !touched.try_get_value().unwrap_or(true) && !crate::motion::reduced() {
                view.try_update(|v| *v = (*v + 1) % 3);
            }
        },
        std::time::Duration::from_millis(1900),
    )
    .ok();
    on_cleanup(move || {
        if let Some(h) = turn {
            h.clear();
        }
    });
    view! {
        <div class="tour-views">
            <span class="seg" role="group" aria-label=words::fresh::VIEWS_TITLE>
                {names.into_iter().enumerate().map(|(i, (name, icon))| view! {
                    <button type="button" aria-pressed=move || (view.get() == i).to_string()
                        on:click=move |_| { touched.set_value(true); view.set(i) }><Icon d=icon/>{name}</button>
                }).collect_view()}
            </span>
            <div class="grp tour-stage" aria-hidden="true"><div>
                {DAYS.into_iter().enumerate().map(|(i, (fill, worked))| view! {
                    <i class=fill style=move || {
                        let [l, t, w, h] = spot(view.get(), i, worked);
                        format!("--i: {i}; left: {l:.1}%; top: {t:.1}%; width: {w:.1}%; height: {h:.1}%")
                    }></i>
                }).collect_view()}
            </div></div>
        </div>
    }
}

/// The amount of glass and the corners' roundness, on the whole window as they move.
#[component]
fn CornersTry() -> impl IntoView {
    use crate::pages::settings::look::Shape;
    use text::settings::look as t;
    let (glass, radius) = (
        RwSignal::new(crate::app::saved_glass()),
        RwSignal::new(crate::app::saved_radius()),
    );
    view! {
        <div class="grp">
            <div class="row try-row"><crate::glass::GlassTry amount=glass/></div>
            <Shape id="tour-glass" key="glass" name=t::GLASS ends=(t::GLASS_FROSTED, t::GLASS_CLEAR) range=crate::app::GLASS value=glass/>
            <Shape id="tour-radius" key="radius" name=t::RADIUS ends=(t::RADIUS_SQUARE, t::RADIUS_ROUND) range=crate::app::RADIUS value=radius/>
        </div>
        <p class="sub">{words::fresh::LOOK_NOTE}</p>
    }
}

#[component]
fn RightClickTry() -> impl IntoView {
    let open = RwSignal::new(false);
    // Shown once by itself, then it is the reader's.
    let show = set_timeout_with_handle(
        move || {
            open.try_set(true);
        },
        std::time::Duration::from_millis(900),
    )
    .ok();
    on_cleanup(move || {
        if let Some(h) = show {
            h.clear();
        }
    });
    let toggle = move || open.update(|o| *o = !*o);
    view! {
        <div class="tour-rc">
            // Its own right-click: the real menu stays out of the slides (it would offer only copy
            // behind a dialog). Not delegated, so stopping it here keeps it from the window.
            <div class="grp tour-rc-day" tabindex="0" role="button" aria-haspopup="menu"
                aria-label=words::sample::MENU_DAY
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
                <span class="num">{num(12)}</span>
                <span class="tour-rc-l">{words::sample::DAY}</span>
                <span class="sub">{words::sample::RIGHT_CLICK}</span>
            </div>
            <Show when=move || open.get()>
                <div class="cm glass tour-cm" role="menu" aria-label=words::sample::MENU>
                    <div class="cm-head" role="presentation">{words::sample::DAY}</div>
                    {[(icons::CAL, text::day::TITLE), (icons::LEAVE, words::sample::MENU_DAILY), (icons::TODAY, words::sample::MENU_ENTRY), (icons::INFO, text::menu::ABOUT_SCREEN)]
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

fn try_view(t: Try, go: Callback<&'static str>) -> AnyView {
    match t {
        Try::Exit => view! { <ExitTry/> }.into_any(),
        Try::Cells => view! { <CellsTry/> }.into_any(),
        Try::Quick => view! { <QuickTry/> }.into_any(),
        Try::Skins => view! { <SkinChips/> }.into_any(),
        Try::Moves => view! { <MovesTry go/> }.into_any(),
        Try::Views => view! { <ViewsTry/> }.into_any(),
        Try::RightClick => view! { <RightClickTry/> }.into_any(),
        Try::Corners => view! { <CornersTry/> }.into_any(),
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
    // Asked once per run: a closed tour isn't reopened by a later status.
    let decided = StoredValue::new(false);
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

    let shut = Shut::new(move || {
        let (tour, status) = (c.tour, c.status);
        let version = status
            .get_untracked()
            .and_then(Result::ok)
            .map(|s| s.app_version)
            .unwrap_or_else(|| env!("CARGO_PKG_VERSION").to_string());
        tour.try_set(None);
        spawn_local(async move {
            if let Ok(s) = api::set_tour_seen(&version).await {
                status.try_set(Some(Ok(s)));
            }
        });
    });
    let count = move || c.tour.get_untracked().map_or(0, |k| slides(k).len());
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
            shut.close();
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
    // Opened: from the first slide.
    Effect::new(move |_| {
        if c.tour.with(Option::is_some) {
            at.set(0);
            dir.set(1);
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
            // The dialog's own.
            "Escape" | "Tab" => return,
            // A right-to-left window: the next slide is to the left.
            "ArrowLeft" if !in_field => next(),
            "ArrowRight" if !in_field => prev(),
            "Home" if !in_field => go(0),
            "End" if !in_field => go(count().saturating_sub(1)),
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
    let goes = StoredValue::new_local(navigate);
    let leave_to = Callback::new(move |to: &'static str| {
        shut.then(move || goes.with_value(|n| n(to, Default::default())));
    });

    move || {
        let kind = c.tour.get()?;
        let list = slides(kind);
        let welcome = kind == Kind::Welcome;
        let title = Signal::derive(move || list[at.get().min(list.len() - 1)].title.to_string());
        let last = move || at.get() + 1 >= list.len();
        Some(view! {
            <Dialog title=title shut=shut width=600 class="tour" on_key=on_key
                foot=Box::new(move || view! {
                    <button class="btn lg pri grow" type="button" data-focus="" on:click=move |_| next()>
                        <Swap value=Signal::derive(move || if !last() { words::sheet::NEXT } else if welcome { words::sheet::START } else { words::sheet::DONE }.to_string())/>
                    </button>
                    <Show when=move || { at.get() > 0 }>
                        <button class="btn lg arrive" type="button" on:click=move |_| prev()>{words::sheet::PREVIOUS}</button>
                    </Show>
                    <Show when=move || !last()>
                        <button class="btn lg" type="button" on:click=move |_| shut.close()>{words::sheet::SKIP}</button>
                    </Show>
                }.into_any())>
                <div class="tour-in">
                    {move || {
                        let s = list[at.get().min(list.len() - 1)];
                        view! {
                            <div class="tour-slide" class:back=move || dir.get_untracked() < 0 aria-live="polite"
                                on:pointerdown=move |e: web_sys::PointerEvent| {
                                    let on_control = e.target().and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                                        .is_some_and(|el| el.closest("input, button, [role=button], [role=combobox]").ok().flatten().is_some());
                                    drag.set_value((!on_control).then(|| f64::from(e.client_x())));
                                }
                                on:pointerup=move |e: web_sys::PointerEvent| {
                                    if let Some(x0) = drag.get_value() {
                                        drag.set_value(None);
                                        let dx = f64::from(e.client_x()) - x0;
                                        // Dragged to the right: the next one (right to left).
                                        if dx > 60.0 && !last() { next() } else if dx < -60.0 { prev() }
                                    }
                                }>
                                <p class="tour-body">
                                    <span>{s.body}</span>
                                    {s.open.map(|(label, to)| view! {
                                        <button class="link" type="button" on:click=move |_| leave_to.run(to)>{label}</button>
                                    })}
                                </p>
                                {try_view(s.try_it, leave_to)}
                            </div>
                        }
                    }}
                    <div class="tour-dots" role="tablist" aria-label=words::sheet::SLIDES>
                        {(0..list.len()).map(|i| view! {
                            <button class="tour-dot" type="button" role="tab"
                                aria-selected=move || (at.get() == i).to_string()
                                aria-label=words::sheet::SlideOf { n: num(i + 1), count: num(list.len()) }.to_string()
                                on:click=move |_| go(i)></button>
                        }).collect_view()}
                    </div>
                </div>
            </Dialog>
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
    fn what_moved_says_both_places() {
        for m in MOVES {
            assert!(m.from != m.to, "{m:?}");
            assert!(m.path.is_none_or(|p| p.starts_with('/')), "{m:?}");
            assert!(crate::shots::NAMES.contains(&m.pic), "{m:?}");
        }
    }

    #[test]
    fn a_day_stays_on_the_stage_in_every_layout() {
        for view in 0..3 {
            for i in 0..7 {
                let [l, t, w, h] = spot(view, i, 96.0);
                assert!(l >= 0.0 && l + w <= 100.5, "{view} {i}: {l} {w}");
                assert!(t >= 0.0 && t + h <= 100.5, "{view} {i}: {t} {h}");
            }
        }
    }

    #[test]
    fn versions_compare_by_number() {
        assert!(semver("0.10.0") > semver("0.9.3"));
        assert_eq!(semver("1.2"), (1, 2, 0));
    }
}
