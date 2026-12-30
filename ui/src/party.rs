//! Birthdays (asked 1405/08/30): on the user's own, a celebration over the whole window (confetti,
//! balloons, a cake whose candles they blow out, fireworks); on a colleague's, a card with a
//! ready greeting signed with the user's name to copy (Shenavar can't message colleagues).
//! Once a day each by itself (localStorage `party`), never over another dialog; Today's birthday
//! line opens it again.

use leptos::prelude::*;
use leptos::task::spawn_local;
use text::party as words;
use wasm_bindgen::JsCast;

use crate::api;
use crate::app::{Icon, ctx, fetch};
use crate::format::{fa, num};
use crate::motion::Swap;

/// What is celebrated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Open {
    /// The user's own birthday: their name, and the age they turn when known.
    Mine {
        name: Option<String>,
        turns: Option<u32>,
    },
    /// Colleagues' birthdays today, and the user's name to sign the greetings with.
    Theirs {
        names: Vec<String>,
        me: Option<String>,
    },
}

/// Which one opens by itself now, given what was shown today (`shown`, as kept: `date:flags`).
/// `own_on`/`theirs_on`: Settings' switches «تولد خودم» (`notify_own_birthday`) and «کارت تولد
/// همکاران» (`birthday_popup`); off, it doesn't open by itself (Today's line still opens it).
pub fn due(
    (mine, own_on): (bool, bool),
    (theirs, theirs_on): (bool, bool),
    shown: &str,
    today: &str,
) -> Option<char> {
    let (mine, theirs) = (mine && own_on, theirs && theirs_on);
    let flags = shown
        .strip_prefix(today)
        .and_then(|r| r.strip_prefix(':'))
        .unwrap_or("");
    if mine && !flags.contains('m') {
        Some('m')
    } else if theirs && !flags.contains('t') {
        Some('t')
    } else {
        None
    }
}

/// `shown` with `flag` added for `today` (another day's flags are dropped).
pub fn mark(shown: &str, today: &str, flag: char) -> String {
    let flags = shown
        .strip_prefix(today)
        .and_then(|r| r.strip_prefix(':'))
        .unwrap_or("");
    let mut f: String = flags.chars().filter(|c| *c != flag).collect();
    f.push(flag);
    format!("{today}:{f}")
}

/// The greeting the user can send a colleague, signed with their name when known.
pub fn greeting(name: &str, me: Option<&str>) -> String {
    let mut text = words::card::greeting(name);
    if let Some(me) = me.filter(|m| !m.trim().is_empty()) {
        text.push('\n');
        text.push_str(me.trim());
    }
    text
}

/// The name in the title: the whole name, or its first word when it is long.
pub fn title_name(full: &str) -> String {
    let full = full.trim();
    if full.chars().count() <= 22 {
        full.to_string()
    } else {
        full.split_whitespace().next().unwrap_or(full).to_string()
    }
}

/// What a profile celebrates today, the user's own first.
pub fn of_profile(p: &dto::ProfileDto) -> (Option<Open>, Option<Open>) {
    let mine = crate::profile::mine_today(p).then(|| Open::Mine {
        name: p.full_name.clone(),
        turns: p.turns,
    });
    let others = crate::profile::colleagues(p);
    let theirs = (!others.is_empty()).then(|| Open::Theirs {
        names: others,
        me: p.full_name.clone(),
    });
    (mine, theirs)
}

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

fn shown() -> String {
    storage()
        .and_then(|s| s.get_item("party").ok().flatten())
        .unwrap_or_default()
}

fn remember(today: &str, flag: char) {
    if let Some(s) = storage() {
        let _ = s.set_item("party", &mark(&shown(), today, flag));
    }
}

/// The flag `party` keeps for a celebration once it has been shown today.
pub fn flag(o: &Open) -> char {
    match o {
        Open::Mine { .. } => 'm',
        Open::Theirs { .. } => 't',
    }
}

/// Opens a celebration by hand (Today's birthday line). It counts as shown today, so it doesn't
/// open again by itself that day (say when «کارت تولد همکاران» is turned on afterwards).
pub fn show(o: Open) {
    let c = ctx();
    if let Some(Ok(s)) = c.status.get_untracked() {
        remember(&s.today.to_string(), flag(&o));
    }
    c.party.set(Some(o));
}

/// A small deterministic generator, so the confetti is laid out the same each time (as the
/// seasons' snow is).
struct Rng(u32);

impl Rng {
    fn next(&mut self) -> f64 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        f64::from(x % 10_000) / 10_000.0
    }
    fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo) * self.next()
    }
}

/// Party colors: decoration only (no status color means anything here).
const COLORS: [&str; 7] = [
    "#ff5c8a", "#ffc93c", "#4cc9f0", "#7bd389", "#b388ff", "#ff8a3d", "#ffffff",
];

/// Confetti thrown from both lower corners (`wave` reseeds a second throw).
fn burst(count: usize, wave: u32) -> impl IntoView {
    let mut r = Rng(0x9e37_79b9 ^ wave.wrapping_mul(2_654_435_761));
    (0..count)
        .map(|i| {
            let left = i % 2 == 0;
            let x = if left { r.range(-2.0, 6.0) } else { r.range(94.0, 102.0) };
            let dx = if left { r.range(8.0, 60.0) } else { -r.range(8.0, 60.0) };
            let style = format!(
                "--x: {x:.1}%; --dx: {dx:.1}vw; --dy: {:.1}vh; --r: {:.0}deg; --d: {:.2}s; --delay: {:.2}s; --c: {}; --w: {:.0}px",
                -r.range(45.0, 85.0),
                r.range(360.0, 1080.0),
                r.range(2.2, 3.4),
                r.range(0.0, 0.35),
                COLORS[(r.next() * COLORS.len() as f64) as usize % COLORS.len()],
                r.range(6.0, 11.0),
            );
            view! { <i class="cf burst" class:round=i % 5 == 0 style=style></i> }
        })
        .collect_view()
}

/// Confetti drifting down, on and on.
fn rain(count: usize) -> impl IntoView {
    let mut r = Rng(0x1234_5678);
    (0..count)
        .map(|i| {
            let style = format!(
                "--x: {:.1}%; --dx: {:.1}vw; --r: {:.0}deg; --d: {:.2}s; --delay: {:.2}s; --c: {}; --w: {:.0}px",
                r.range(0.0, 100.0),
                r.range(-8.0, 8.0),
                r.range(360.0, 900.0),
                r.range(6.0, 11.0),
                r.range(1.2, 9.0),
                COLORS[(r.next() * COLORS.len() as f64) as usize % COLORS.len()],
                r.range(5.0, 9.0),
            );
            view! { <i class="cf rain" class:round=i % 4 == 0 style=style></i> }
        })
        .collect_view()
}

/// Balloons rising from the foot of the window, each swaying.
fn balloons(count: usize, seed: u32) -> impl IntoView {
    let mut r = Rng(seed);
    (0..count)
        .map(|i| {
            let style = format!(
                "--x: {:.1}%; --d: {:.1}s; --delay: {:.1}s; --c: {}; --s: {:.2}",
                (i as f64 + r.range(0.1, 0.9)) * 100.0 / count as f64,
                r.range(9.0, 14.0),
                r.range(0.0, 4.0),
                COLORS[i % (COLORS.len() - 1)],
                r.range(0.75, 1.15),
            );
            view! {
                <span class="bl" style=style>
                    <svg viewBox="0 0 60 120" aria-hidden="true">
                        <path class="bl-string" d="M30 74c-6 10 6 18 0 28s6 14 0 18"></path>
                        <path class="bl-knot" d="M26 74h8l-4 6z"></path>
                        <ellipse class="bl-body" cx="30" cy="38" rx="24" ry="30"></ellipse>
                        <ellipse class="bl-shine" cx="21" cy="26" rx="5" ry="9"></ellipse>
                    </svg>
                </span>
            }
        })
        .collect_view()
}

/// A firework at (`x`%, `y`%) of the window: sparks flying out in a ring.
fn firework(
    x: f64,
    y: f64,
    delay: f64,
    color: &'static str,
    sparks: usize,
    small: bool,
) -> impl IntoView {
    let style = format!("--x: {x:.1}%; --y: {y:.1}%; --delay: {delay:.2}s; --c: {color}");
    view! {
        <span class="fw" class:small=small style=style>
            <span class="fw-flash"></span>
            {(0..sparks).map(|i| {
                let a = 360.0 * i as f64 / sparks as f64;
                view! { <i class="sp" style=format!("--a: {a:.0}deg")></i> }
            }).collect_view()}
            // A second, shorter ring between the first one's sparks.
            {(!small).then(|| (0..sparks / 2).map(|i| {
                let a = 360.0 * (i as f64 + 0.5) / (sparks / 2) as f64;
                view! { <i class="sp in" style=format!("--a: {a:.0}deg")></i> }
            }).collect_view())}
        </span>
    }
}

/// The cake: two tiers, drips and sprinkles; the age's digits as candles when known, else three.
fn cake(turns: Option<u32>, blown: RwSignal<bool>) -> impl IntoView {
    let digits: Vec<String> = turns
        .filter(|n| (1..100).contains(n))
        .map(|n| fa(&n.to_string()).chars().map(String::from).collect())
        .unwrap_or_default();
    // Where each candle stands (its flame on top).
    let spots: Vec<f64> = if digits.is_empty() {
        vec![86.0, 110.0, 134.0]
    } else {
        let n = digits.len() as f64;
        (0..digits.len())
            .map(|i| 110.0 + (i as f64 - (n - 1.0) / 2.0) * 40.0)
            .collect()
    };
    let flame_y = if digits.is_empty() { 22.0 } else { 6.0 };
    let candles = if digits.is_empty() {
        spots
            .iter()
            .map(|x| {
                view! {
                    <g class="candle">
                        <rect x=x - 4.0 y="30" width="8" height="34" rx="3"></rect>
                        <path class="candle-stripe" d=format!("M{} 36l8 -4M{} 46l8 -4M{} 56l8 -4", x - 4.0, x - 4.0, x - 4.0)></path>
                    </g>
                }
                .into_any()
            })
            .collect_view()
            .into_any()
    } else {
        digits
            .iter()
            .zip(spots.iter())
            .map(|(d, x)| {
                view! { <text class="candle-digit" x=*x y="64" text-anchor="middle">{d.clone()}</text> }.into_any()
            })
            .collect_view()
            .into_any()
    };
    view! {
        <svg class="party-cake" class:blown=move || blown.get() viewBox="0 0 220 180" aria-hidden="true">
            <defs>
                <radialGradient id="flame-g" cx="50%" cy="70%" r="60%">
                    <stop offset="0%" stop-color="#fff7c2"></stop>
                    <stop offset="45%" stop-color="#ffd23f"></stop>
                    <stop offset="100%" stop-color="#ff7a1a"></stop>
                </radialGradient>
            </defs>
            <ellipse class="cake-plate" cx="110" cy="166" rx="98" ry="10"></ellipse>
            <rect class="cake-sponge" x="28" y="104" width="164" height="60" rx="12"></rect>
            <path class="cake-cream" d="M28 116q0-12 12-12h140q12 0 12 12v6c-8 0-8 10-16 10s-8-12-16-12-8 14-16 14-8-12-16-12-8 10-16 10-8-14-16-14-8 12-16 12-8-10-16-10-8 12-16 12-8-8-16-8z"></path>
            <rect class="cake-sponge top" x="54" y="64" width="112" height="44" rx="10"></rect>
            <path class="cake-cream top" d="M54 74q0-10 10-10h92q10 0 10 10v4c-7 0-7 9-14 9s-7-10-14-10-7 12-14 12-7-10-14-10-7 9-14 9-7-12-14-12-7 10-14 10-7-8-14-8z"></path>
            {[(44.0, 140.0, 0), (70.0, 150.0, 1), (98.0, 138.0, 2), (126.0, 152.0, 3), (152.0, 140.0, 4), (176.0, 150.0, 5), (78.0, 96.0, 2), (104.0, 100.0, 0), (136.0, 94.0, 1), (150.0, 102.0, 4)]
                .into_iter().map(|(x, y, c)| view! {
                    <rect class="sprinkle" x=x y=y width="7" height="2.6" rx="1.3"
                        transform=format!("rotate({} {x} {y})", (x as i32 * 7) % 70 - 35) fill=COLORS[c]></rect>
                }).collect_view()}
            {candles}
            {spots.iter().map(|x| view! {
                <g class="flame" style=format!("transform-origin: {x}px {}px", flame_y + 14.0)>
                    <circle class="flame-glow" cx=*x cy=flame_y + 6.0 r="13"></circle>
                    <path fill="url(#flame-g)" d=format!("M{x} {}c6 7 7 11 0 16c-7-5-6-9 0-16z", flame_y)></path>
                </g>
                <path class="smoke" d=format!("M{x} {}c-4-6 4-10 0-16s4-10 0-14", flame_y + 12.0)></path>
            }).collect_view()}
        </svg>
    }
}

/// Mounted once for the whole app: opens a celebration when one is due, and shows it.
#[component]
pub fn Party() -> impl IntoView {
    let c = ctx();
    let profile = fetch(api::profile);
    let blown = RwSignal::new(false);
    let leaving = RwSignal::new(false);
    let pops = RwSignal::new(Vec::<(u32, f64, f64)>::new());
    let pop_n = StoredValue::new(0u32);
    let copied = RwSignal::new(None::<usize>);
    let card = NodeRef::<leptos::html::Div>::new();

    // Due today and nothing else open (the slides, the lotus, a dialog): open it.
    Effect::new(move |_| {
        let busy = (c.send.with(Option::is_some) && !c.send_away.get())
            || c.report.with(Option::is_some)
            || c.lotus.with(Option::is_some)
            || c.secret.get()
            || c.tour.with(Option::is_some)
            || c.party.with(Option::is_some);
        let (Some(Ok(p)), Some(Ok(s))) = (profile.get(), c.status.get()) else {
            return;
        };
        if busy || s.username.is_none() {
            return;
        }
        // The slides first: while they are due this run, wait (they set `tour_seen` on closing).
        let joined = c.joined.get();
        if crate::tour::due(&s.app_version, s.tour_seen.as_deref(), joined)
            .is_some_and(|k| k.is_some())
        {
            return;
        }
        let today = s.today.to_string();
        let (mine, theirs) = of_profile(&p);
        let open = match due(
            (mine.is_some(), s.notify_own_birthday),
            (theirs.is_some(), s.birthday_popup),
            &shown(),
            &today,
        ) {
            Some('m') => mine,
            Some('t') => theirs,
            _ => None,
        };
        if let Some(o) = open {
            remember(&today, flag(&o));
            c.party.set(Some(o));
        }
    });
    // Each opening starts afresh, focus on its main button.
    Effect::new(move |_| {
        if c.party.with(Option::is_some) {
            blown.set(false);
            copied.set(None);
            pops.set(Vec::new());
            request_animation_frame(move || {
                if let Some(el) = card.get_untracked() {
                    let main = el
                        .query_selector(".btn.pri")
                        .ok()
                        .flatten()
                        .and_then(|b| b.dyn_into::<web_sys::HtmlElement>().ok());
                    let _ = main.map_or_else(|| el.focus(), |b| b.focus());
                }
            });
        }
    });

    let close = move || {
        if leaving.get_untracked() {
            return;
        }
        leaving.set(true);
        let party = c.party;
        set_timeout(
            move || {
                party.try_set(None);
                leaving.try_set(false);
            },
            std::time::Duration::from_millis(260),
        );
    };
    let blow = move || {
        if blown.get_untracked() {
            return;
        }
        blown.set(true);
        if matches!(c.status.get_untracked(), Some(Ok(s)) if s.notify_sound) {
            spawn_local(async {
                let _ = api::play_sound_id("powerup").await;
            });
        }
    };
    // A press off the card throws a little confetti there.
    let pop_at = move |e: web_sys::MouseEvent| {
        let on_bg = e
            .target()
            .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
            .is_some_and(|el| el.class_list().contains("party-bg"));
        if !on_bg {
            return;
        }
        let w = web_sys::window();
        let size = |v: Option<Result<wasm_bindgen::JsValue, wasm_bindgen::JsValue>>| {
            v.and_then(Result::ok)
                .and_then(|v| v.as_f64())
                .unwrap_or(1.0)
        };
        let vw = size(w.as_ref().map(web_sys::Window::inner_width));
        let vh = size(w.as_ref().map(web_sys::Window::inner_height));
        let n = pop_n.get_value();
        pop_n.set_value(n + 1);
        let x = f64::from(e.client_x()) * 100.0 / vw;
        let y = f64::from(e.client_y()) * 100.0 / vh;
        pops.update(|p| p.push((n, x, y)));
        set_timeout(
            move || {
                pops.try_update(|p| p.retain(|(m, ..)| *m != n));
            },
            std::time::Duration::from_millis(1300),
        );
    };
    let on_key = move |e: web_sys::KeyboardEvent| {
        match e.key().as_str() {
            "Escape" => {
                e.prevent_default();
                close();
            }
            "Tab" => {
                if let Some(el) = card.get_untracked() {
                    crate::send::keep_focus_in(&el, &e);
                }
            }
            _ => {}
        }
        // Nothing acts behind it (F1, Ctrl+,, the secret arrows).
        e.stop_propagation();
    };
    let copy = move |i: usize, text: String| {
        let toast = c.toast;
        spawn_local(async move {
            match api::write_clipboard(&text).await {
                Ok(()) => {
                    copied.try_set(Some(i));
                    set_timeout(
                        move || {
                            if copied.try_get_untracked().flatten() == Some(i) {
                                copied.try_set(None);
                            }
                        },
                        std::time::Duration::from_millis(1800),
                    );
                }
                Err(_) => crate::app::toast_to(toast, words::card::COPY_FAILED),
            }
        });
    };

    let x = move || {
        view! {
            <button class="btn round" type="button" aria-label=text::day::CLOSE title=text::day::CLOSE on:click=move |_| close()>
                <Icon d=crate::icons::X/>
            </button>
        }
    };
    move || {
        let open = c.party.get()?;
        let mine = matches!(open, Open::Mine { .. });
        let card_view = match open {
            Open::Mine { name, turns } => {
                let title = match name.as_deref().map(title_name) {
                    Some(n) => words::own::title(n),
                    None => text::today::alerts::BIRTHDAY.to_string(),
                };
                let words: Vec<String> = title.split(' ').map(String::from).collect();
                let age = match turns {
                    Some(n) => words::own::wish_age(num(n)),
                    None => words::own::WISH.to_string(),
                };
                view! {
                    <header class="mhead">
                        <h2 id="party-title" class="mt">
                            {words.into_iter().enumerate().map(|(i, w)| view! {
                                <span class="party-w" style=format!("--i: {i}")>{w}</span>" "
                            }).collect_view()}
                        </h2>
                        {x()}
                    </header>
                    <button class="party-cake-btn" type="button" aria-label=words::own::BLOW_LABEL
                        on:click=move |_| blow()>
                        {cake(turns, blown)}
                    </button>
                    <p class="party-sub">{age}</p>
                    <p class="party-hint" aria-live="polite">
                        {move || if blown.get() {
                            view! { <span class="party-wish">{words::own::BLOWN}</span> }.into_any()
                        } else {
                            view! { <span>{words::own::BLOW_NOTE}</span> }.into_any()
                        }}
                    </p>
                    <footer class="mfoot">
                        <Show when=move || !blown.get()>
                            <button class="btn lg pri grow" type="button" on:click=move |_| blow()>{words::own::BLOW}</button>
                        </Show>
                        <button class="btn lg" class:pri=move || blown.get() class:grow=move || blown.get() type="button" on:click=move |_| close()>{words::own::THANKS}</button>
                    </footer>
                }
                .into_any()
            }
            Open::Theirs { names, me } => {
                let who = names.join(text::common::LIST_AND);
                let one = names.len() == 1;
                let texts: Vec<String> = names.iter().map(|n| greeting(n, me.as_deref())).collect();
                let first = StoredValue::new(texts[0].clone());
                let label = move |i: usize| {
                    if copied.get() == Some(i) {
                        words::card::COPIED
                    } else {
                        words::card::COPY
                    }
                };
                view! {
                    <header class="mhead">
                        <h2 id="party-title" class="mt"><span class="party-gift" aria-hidden="true"><Icon d=crate::icons::CAKE/></span>
                            {text::profile::birthday::of(who)}</h2>
                        {x()}
                    </header>
                    <p class="sub">{words::card::READY}</p>
                    <div class="party-msgs">
                        {texts.into_iter().enumerate().map(|(i, text)| {
                            let shown_text = text.clone();
                            view! {
                                <div class="grp party-msg" style=format!("--i: {i}")>
                                    <p class="copyable">{shown_text}</p>
                                    // Several people: each message has its own button.
                                    {(!one).then(|| view! {
                                        <button class="btn sm" type="button" class:done=move || copied.get() == Some(i)
                                            on:click=move |_| copy(i, text.clone())>{move || label(i)}</button>
                                    })}
                                </div>
                            }
                        }).collect_view()}
                    </div>
                    <footer class="mfoot">
                        {one.then(|| view! {
                            <button class="btn lg pri grow" type="button" class:done=move || copied.get() == Some(0)
                                on:click=move |_| copy(0, first.get_value())>
                                {move || (copied.get() == Some(0)).then(|| view! { <Icon d=crate::icons::CHECK/> })}
                                <Swap value=Signal::derive(move || label(0).to_string())/>
                            </button>
                        })}
                        <button class="btn lg" class:pri=!one class:grow=!one type="button" on:click=move |_| close()>{text::day::CLOSE}</button>
                    </footer>
                }
                .into_any()
            }
        };
        Some(view! {
            <div class="modal-bg party-bg" class:leaving=move || leaving.get() on:click=pop_at>
                <div class="party-sky" aria-hidden="true">
                    <span class="party-glow"></span>
                    {if mine {
                        view! { {burst(72, 1)} {rain(36)} {balloons(7, 0x0bad_cafe)} }.into_any()
                    } else {
                        view! { {burst(36, 2)} {balloons(4, 0x5eed_1e55)} }.into_any()
                    }}
                    <Show when=move || blown.get()>
                        {burst(72, 3)}
                        {firework(20.0, 24.0, 0.05, "#ffc93c", 22, false)}
                        {firework(50.0, 13.0, 0.35, "#ff5c8a", 24, false)}
                        {firework(80.0, 26.0, 0.65, "#4cc9f0", 22, false)}
                        {firework(31.0, 44.0, 1.0, "#7bd389", 20, false)}
                        {firework(69.0, 42.0, 1.3, "#b388ff", 20, false)}
                    </Show>
                    {move || pops.get().into_iter().map(|(n, x, y)| {
                        firework(x, y, 0.0, COLORS[n as usize % COLORS.len()], 14, true)
                    }).collect_view()}
                </div>
                <div class="modal party-card" class:theirs=!mine role="dialog" aria-modal="true"
                    aria-labelledby="party-title" tabindex="-1" node_ref=card on:keydown=on_key>
                    {card_view}
                </div>
            </div>
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_shows_once_a_day_the_users_own_first() {
        let today = "2026-11-21";
        let on = |b| (b, true);
        assert_eq!(due(on(true), on(true), "", today), Some('m'));
        let s = mark("", today, 'm');
        assert_eq!(s, "2026-11-21:m");
        assert_eq!(due(on(true), on(true), &s, today), Some('t'));
        let s = mark(&s, today, 't');
        assert_eq!(due(on(true), on(true), &s, today), None);
        // Yesterday's marks don't count today.
        assert_eq!(due(on(true), on(false), "2026-11-20:mt", today), Some('m'));
        assert_eq!(mark("2026-11-20:mt", today, 't'), "2026-11-21:t");
        assert_eq!(due(on(false), on(false), "", today), None);
    }

    #[test]
    fn the_birthday_switches_keep_it_from_opening_by_itself() {
        let today = "2026-11-21";
        // Own birthday reminder off: straight to the colleagues' card.
        assert_eq!(due((true, false), (true, true), "", today), Some('t'));
        // Colleagues' birthdays off too: nothing opens by itself.
        assert_eq!(due((true, false), (true, false), "", today), None);
    }

    #[test]
    fn opened_by_hand_it_doesnt_open_again_by_itself() {
        let today = "2026-11-21";
        let theirs = Open::Theirs {
            names: vec!["همکار".into()],
            me: None,
        };
        // Seen from Today's line while the card's switch was off, then the switch turned on.
        let s = mark("", today, flag(&theirs));
        assert_eq!(due((false, true), (true, true), &s, today), None);
        let mine = Open::Mine {
            name: None,
            turns: None,
        };
        assert_eq!(flag(&mine), 'm');
        assert_eq!(
            due((true, true), (false, true), &mark("", today, 'm'), today),
            None
        );
    }

    #[test]
    fn the_greeting_is_signed_when_the_name_is_known() {
        let g = greeting("کاربر وقت‌شناس", Some("کاربر دورکار"));
        assert!(g.starts_with("تولدت مبارک کاربر وقت‌شناس عزیز!"), "{g}");
        assert!(g.ends_with("\nکاربر دورکار"), "{g}");
        let unsigned = greeting("همکار", None);
        assert_eq!(unsigned.lines().count(), 2);
        assert_eq!(greeting("همکار", Some("  ")).lines().count(), 2);
    }

    #[test]
    fn a_long_name_is_shortened_in_the_title() {
        assert_eq!(title_name("کاربر دورکار"), "کاربر دورکار");
        assert_eq!(
            title_name("سیدمحمدحسین میرعمادی‌نژاد اصفهانی"),
            "سیدمحمدحسین"
        );
    }
}
