//! What changes place, and what takes another's place. The page changes once, at a stroke; then what moved is drawn
//! where it was and goes to where it is now, and what is new lies under a picture of what was there, which fades off it.
//! Only transforms and opacity move, so the page isn't laid out or painted again on the way: a panel that pushed the
//! calendar aside a little on every frame cost half of them (measured 1405/10/07).
//!
//! Three things made the calendar's changes feel rough, and are kept out here (1405/10/08):
//!
//! - The clock ran during the long first frame, so the first the eye saw was a third of the way. Everything is held at
//!   its start until the page has drawn what changed, then starts at once and together (`begin`).
//! - What goes far on `EASE` is most of the way there in three frames. It goes on `MOVE`, which sets off gently.
//! - Something was gone before the next thing was there. Now what was there is on top until what is new shows through
//!   (`Picture`), and nothing is ever blank.
//!
//! Pressed again on its way, a thing goes on from where it is.
//!
//! The same for what opens and folds (`Around`, `fold::Unfold`) and for a row that comes (`follow_rows`).

use leptos::prelude::*;
use wasm_bindgen::prelude::*;

use std::cell::{Cell, RefCell};

use crate::motion::{EASE, MOVE, T2, T3, reduced};

#[wasm_bindgen]
extern "C" {
    /// `Element.animate`, which web-sys keeps behind a compiler flag.
    type Moves;
    #[wasm_bindgen(method, catch)]
    fn animate(this: &Moves, frames: &JsValue, how: &JsValue) -> Result<Move, JsValue>;
    #[wasm_bindgen(method, catch, js_name = getAnimations)]
    fn moves(this: &Moves) -> Result<js_sys::Array, JsValue>;

    /// One of its animations.
    #[derive(Clone)]
    type Move;
    #[wasm_bindgen(method, getter)]
    fn id(this: &Move) -> Option<String>;
    #[wasm_bindgen(method, setter)]
    fn set_id(this: &Move, id: &str);
    #[wasm_bindgen(method)]
    fn cancel(this: &Move);
    #[wasm_bindgen(method)]
    fn pause(this: &Move);
    #[wasm_bindgen(method, catch, js_name = play)]
    fn go(this: &Move) -> Result<(), JsValue>;
    #[wasm_bindgen(method, setter)]
    fn set_onfinish(this: &Move, then: &JsValue);
    #[wasm_bindgen(method, getter, js_name = playState)]
    fn state(this: &Move) -> String;
}

/// How a thing goes.
#[derive(Clone, Copy)]
struct How {
    ms: u64,
    ease: &'static str,
    /// Its turn, after the first of them.
    wait: u64,
    /// It is left at the end of it.
    stay: bool,
    part: Option<&'static str>,
}

const fn how(ms: u64, ease: &'static str) -> How {
    How {
        ms,
        ease,
        wait: 0,
        stay: false,
        part: None,
    }
}

thread_local! {
    /// What is held at its first frame (`begin`).
    static HELD: RefCell<Vec<Move>> = const { RefCell::new(Vec::new()) };
    /// Whether this runs inside a frame (`next_frame`), before it is drawn.
    static IN_FRAME: Cell<bool> = const { Cell::new(false) };
}

/// `f` before the next frame is drawn.
fn next_frame(f: impl FnOnce() + 'static) {
    request_animation_frame(move || {
        IN_FRAME.set(true);
        f();
        IN_FRAME.set(false);
    });
}

/// When all that was started together is over, and is cancelled. WebKitGTK keeps much of what an animation that has run
/// to its end was for (its element, all that is in it, and what they were drawn with), even once the page has let go of
/// it: 1.4 MB for each time the sheet opened and closed. The rest was the pictures, kept until WebKit collected them
/// (`empty`); it levels off (1405/10/09). Later than any of them ends: the sheet and the pictures are gone by then, so
/// nothing that faded off comes back.
const SPENT: std::time::Duration = std::time::Duration::from_millis(1200);

/// Holds `m` at its start until the page has drawn what changed, and lets all that is held go in the same frame.
fn begin(m: &Move) {
    m.pause();
    let first = HELD.with_borrow_mut(|held| {
        held.push(m.clone());
        held.len() == 1
    });
    if !first {
        return;
    }
    let go = || {
        let all = HELD.with_borrow_mut(std::mem::take);
        for m in &all {
            let _ = m.go();
        }
        set_timeout(
            move || {
                for m in all.iter().filter(|m| m.state() == "finished") {
                    m.cancel();
                }
            },
            SPENT,
        );
    };
    if IN_FRAME.get() {
        request_animation_frame(go);
    } else {
        // The frame that draws the change is still to come.
        request_animation_frame(move || request_animation_frame(go));
    }
}

/// `el`'s styles, each from one value to another.
fn play(el: &web_sys::Element, styles: &[(&str, &str, &str)], how: How) -> Option<Move> {
    let set = |o: &js_sys::Object, k: &str, v: JsValue| {
        let _ = js_sys::Reflect::set(o, &k.into(), &v);
    };
    let (start, end, opts) = (
        js_sys::Object::new(),
        js_sys::Object::new(),
        js_sys::Object::new(),
    );
    for &(k, from, to) in styles {
        set(&start, k, from.into());
        set(&end, k, to.into());
    }
    set(&opts, "duration", (how.ms as f64).into());
    set(&opts, "easing", how.ease.into());
    set(&opts, "delay", (how.wait as f64).into());
    let fill = if how.stay { "both" } else { "backwards" };
    set(&opts, "fill", fill.into());
    if let Some(p) = how.part {
        set(&opts, "pseudoElement", p.into());
    }
    let frames = js_sys::Array::of2(&start, &end);
    let m = el.unchecked_ref::<Moves>().animate(&frames, &opts).ok()?;
    begin(&m);
    Some(m)
}

/// `then`, once `m` is done.
fn after(m: &Move, then: impl FnOnce() + 'static) {
    m.set_onfinish(&Closure::once_into_js(then));
}

/// Ends the animations of `el` that `name` was given to, so that it stands where it belongs.
fn stop(el: &web_sys::Element, name: &str) {
    for old in el.unchecked_ref::<Moves>().moves().unwrap_or_default() {
        let old = old.unchecked_into::<Move>();
        if old.id().as_deref() == Some(name) {
            old.cancel();
        }
    }
}

/// A block this much wider or narrower than it was is drawn stretched on its way, and nobody sees it.
const NEAR: f64 = 0.08;

/// What moves as one.
const BLOCK: &str = ".cal-main";
/// What moves by itself when the block's width changes: the days, their names and the line over them.
const THINGS: &str = ".cal-main :is(.cell, .cal-days span, .vt-day, .cal-card, .cal-legend, .vt-key, .days-row, .cal-top > *, .ct-tools > *):not(.cal-leaf *)";
/// Those with a color of their own behind them (`::before`), which narrows with its day.
const FILLED: &str = r#".cal-card, .cell:is([class*="f-"], [class*="h-"])"#;
/// Those that only have that color to move: what is on them moves by itself.
const BACKED: &str = ".cal-card";
/// Those whose words start at their right edge, wherever the left one is.
const STARTS: &str = ".cal-legend, .vt-key, .days-row, .cal-top > .stack";
/// The table, and the boxes under the calendar: their columns have nowhere to come from, so their picture fades off
/// them.
const LAID: [&str; 2] = [
    ".cal-main .ct:not(.cal-leaf, .cal-leaf *)",
    ".cal-main > .sums",
];
/// The name of `Places`' animations, for the next one to find.
const GLIDING: &str = "gliding";

/// Where a thing is: its middle, its right edge and its top, and how wide and tall it is.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Place {
    middle: f64,
    right: f64,
    top: f64,
    width: f64,
    height: f64,
}

/// How far a thing was from where it is now, across (by its middle, or by its right edge) and down, and how much
/// wider; `None` when it didn't move.
fn moved(was: Place, is: Place, by_edge: bool) -> Option<(f64, f64, f64)> {
    if is.width <= 0.0 || was.width <= 0.0 {
        return None;
    }
    let x = if by_edge {
        was.right - is.right
    } else {
        was.middle - is.middle
    };
    let (y, wider) = (was.top - is.top, was.width / is.width);
    (x.abs() > 0.5 || y.abs() > 0.5 || (wider - 1.0).abs() > 0.005).then_some((x, y, wider))
}

/// Where the calendar and its days are, before the page changes.
pub struct Places {
    block: Option<(web_sys::Element, Place)>,
    things: Vec<(web_sys::Element, Place)>,
    laid: Vec<(&'static str, Picture)>,
}

fn place(el: &web_sys::Element) -> Place {
    let r = el.get_bounding_client_rect();
    Place {
        middle: r.left() + r.width() / 2.0,
        right: r.right(),
        top: r.top(),
        width: r.width(),
        height: r.height(),
    }
}

fn all(selector: &str) -> Vec<web_sys::Element> {
    let Ok(list) = document().query_selector_all(selector) else {
        return Vec::new();
    };
    (0..list.length())
        .filter_map(|n| list.item(n)?.dyn_into().ok())
        .collect()
}

/// Whether the window shows it.
fn seen(el: &web_sys::Element) -> bool {
    let tall = window_height();
    let r = el.get_bounding_client_rect();
    r.bottom() > 0.0 && r.top() < tall
}

/// Where the calendar is now. Nothing under reduced motion: nothing will move.
pub fn places() -> Places {
    let still = reduced();
    let of = |selector: &str| {
        all(selector)
            .into_iter()
            .filter(|el| !still && seen(el))
            .map(|el| {
                let at = place(&el);
                (el, at)
            })
            .collect::<Vec<_>>()
    };
    Places {
        block: of(BLOCK).pop(),
        things: of(THINGS),
        laid: LAID
            .into_iter()
            .filter_map(|on| Some((on, Picture::of(on)?)))
            .collect(),
    }
}

impl Places {
    /// Lets it go from there to where it is once the page has changed (before the next frame).
    pub fn glide(self) {
        let Some((block, was)) = self.block else {
            return;
        };
        next_frame(move || {
            let things: Vec<_> = self
                .things
                .into_iter()
                .filter(|(el, _)| el.is_connected())
                .collect();
            stop(&block, GLIDING);
            for (el, _) in &things {
                stop(el, GLIDING);
            }
            let go = |el: &web_sys::Element, from: &str, part| {
                let how = How {
                    part,
                    ..how(T3, MOVE)
                };
                if let Some(m) = play(el, &[("transform", from, "none")], how) {
                    m.set_id(GLIDING);
                }
            };
            let Some((x, y, wider)) = moved(was, place(&block), false) else {
                return;
            };
            if (wider - 1.0).abs() <= NEAR {
                let from = format!("translate({x:.1}px, {y:.1}px) scaleX({wider:.4})");
                go(&block, &from, None);
                return;
            }
            // All read first, then all moved: reading in between would lay the page out each time.
            let now: Vec<_> = things
                .into_iter()
                .filter_map(|(el, was)| {
                    let edge = el.matches(STARTS).unwrap_or(false);
                    moved(was, place(&el), edge).map(|m| (el, m))
                })
                .collect();
            for (el, (x, y, wider)) in now {
                let filled = el.matches(FILLED).unwrap_or(false);
                if el.matches(BACKED).unwrap_or(false) {
                    let from = format!("translate({x:.1}px, {y:.1}px) scaleX({wider:.4})");
                    go(&el, &from, Some("::before"));
                    continue;
                }
                go(&el, &format!("translate({x:.1}px, {y:.1}px)"), None);
                if filled && (wider - 1.0).abs() > 0.005 {
                    go(&el, &format!("scaleX({wider:.4})"), Some("::before"));
                }
            }
            for (on, old) in self.laid {
                let Some(new) = all(on).into_iter().next() else {
                    continue;
                };
                let down = place(&new).top - old.at.top;
                if down.abs() > 0.5 {
                    go(&new, &format!("translateY({:.1}px)", -down), None);
                }
                old.fade_off(&new, (0.0, down), T2);
            }
        });
    }
}

/// The ring on the chosen day comes from the day before it: the new day draws the ring itself
/// (`.sel::after`, ui/css/calendar.css), and this only says how far away it was. `from` and `to` are the
/// days' paths, as `data-day` has them.
pub fn hop(from: Option<&str>, to: &str) {
    let day = |path: &str| {
        document()
            .query_selector(&format!(".cal-main [data-day=\"{path}\"]"))
            .ok()
            .flatten()
            .and_then(|el| el.dyn_into::<web_sys::HtmlElement>().ok())
    };
    let Some(to) = day(to) else { return };
    let was = from.and_then(day);
    let style = to.style();
    let Some(was) = was.filter(|_| !reduced()) else {
        for p in ["--fx", "--fy", "--fo"] {
            let _ = style.remove_property(p);
        }
        return;
    };
    let (a, b) = (
        was.get_bounding_client_rect(),
        to.get_bounding_client_rect(),
    );
    let _ = style.set_property("--fx", &format!("{:.0}px", a.left() - b.left()));
    let _ = style.set_property("--fy", &format!("{:.0}px", a.top() - b.top()));
    let _ = style.set_property("--fo", "1");
}

/// What a period's days are in, whatever their layout: all that goes with it.
const LEAF: &str = ".cal-main :is(.cal-grid, .vts, .ct-rows):not(.cal-leaf *)";
/// The calendar's days with all that is on their card.
const LAYOUT: &str = ".cal-main > :is(.cal-card, .cal-rows)";
/// What moves on it: the table's rows, under its own still card.
const WORDS: &str = ".ct-in";

/// How a thing looked, to lie over what takes its place and fade off it.
struct Picture {
    copy: web_sys::HtmlElement,
    /// The days in it, which a script has had in its hands (`empty`).
    days: Vec<web_sys::Element>,
    at: Place,
    /// What scrolls in it, by its class, and how far it had.
    scrolled: Option<i32>,
    /// Where it was on its way when it was taken.
    going: String,
}

impl Picture {
    /// Of the first `selector` finds. `None` under reduced motion, or with nothing there.
    fn of(selector: &str) -> Option<Picture> {
        if reduced() {
            return None;
        }
        let el = all(selector).into_iter().next()?;
        let at = Some(place(&el)).filter(|p| p.width > 0.0 && p.height > 0.0)?;
        let copy = el
            .clone_node_with_deep(true)
            .ok()?
            .dyn_into::<web_sys::HtmlElement>()
            .ok()?;
        // Only its picture: not to be found as a day, pressed or read out.
        let found = copy.query_selector_all("[data-day]").ok()?;
        let days: Vec<web_sys::Element> = (0..found.length())
            .filter_map(|n| found.item(n)?.dyn_into().ok())
            .collect();
        for d in &days {
            let _ = d.remove_attribute("data-day");
        }
        let going = window()
            .get_computed_style(&moving(&el).first().cloned().unwrap_or(el.clone()))
            .ok()
            .flatten()
            .and_then(|s| s.get_property_value("transform").ok())
            .filter(|t| !t.is_empty())
            .unwrap_or_else(|| "none".into());
        let scrolled = el
            .query_selector(".panel-b")
            .ok()
            .flatten()
            .map(|b| b.scroll_top())
            .filter(|&t| t > 0);
        Some(Picture {
            copy,
            days,
            at,
            scrolled,
            going,
        })
    }

    /// Lies over `new`, in what doesn't change around it, and goes off it `by` as it fades.
    fn fade_off(self, new: &web_sys::Element, by: (f64, f64), ms: u64) {
        let Some(home) = new.closest(".cal-main, .cal-panel").ok().flatten() else {
            return;
        };
        let Some(frame) = document()
            .create_element("div")
            .ok()
            .and_then(|f| f.dyn_into::<web_sys::HtmlElement>().ok())
        else {
            return;
        };
        // The table's rows look as the width of their table says.
        let rows = self.copy.matches(".ct-rows").unwrap_or(false);
        frame.set_class_name(if rows { "cal-leaf ct" } else { "cal-leaf" });
        let _ = frame.set_attribute("inert", "");
        let _ = frame.set_attribute("aria-hidden", "true");
        let r = home.get_bounding_client_rect();
        for (k, v) in [
            ("left", self.at.middle - self.at.width / 2.0 - r.left()),
            ("top", self.at.top - r.top()),
            ("width", self.at.width),
            ("height", self.at.height),
        ] {
            let _ = frame.style().set_property(k, &format!("{v:.1}px"));
        }
        let _ = frame.append_child(&self.copy);
        // Under those still fading from the press before.
        let before = home.query_selector(":scope > .cal-leaf").ok().flatten();
        let _ = home.insert_before(&frame, before.as_deref());
        if let (Some(to), Ok(Some(b))) = (self.scrolled, frame.query_selector(".panel-b")) {
            b.set_scroll_top(to);
        }
        let to = format!("translate({:.1}px, {:.1}px)", by.0, by.1);
        let go = How {
            stay: true,
            ..how(T3, MOVE)
        };
        if by.0 != 0.0 {
            for el in moving(&self.copy) {
                play(&el, &[("transform", &self.going, &to)], go);
            }
        } else if by.1 != 0.0 {
            play(&self.copy, &[("transform", "none", &to)], go);
        }
        let gone = frame.clone();
        let leave = move || {
            gone.remove();
            empty(gone, self.copy, self.days);
        };
        match play(
            &frame,
            &[("opacity", "1", "0")],
            How {
                stay: true,
                ..how(ms, "ease")
            },
        ) {
            Some(m) => after(&m, leave),
            None => leave(),
        }
    }
}

/// Takes a picture that has left the page apart. What a script has held (the picture, each day in it) keeps all that is
/// in it until WebKit next collects its garbage, and that is rare in a small page: the memory went up by some 50 MB
/// before it did (1405/10/09). Not at once: the page's watcher (`follow_rows`) is told of what is taken out of a picture
/// that has only just gone, and what it is told keeps it as long.
fn empty(frame: web_sys::HtmlElement, copy: web_sys::HtmlElement, days: Vec<web_sys::Element>) {
    set_timeout(
        move || {
            frame.replace_children_with_node_0();
            copy.replace_children_with_node_0();
            for d in &days {
                d.replace_children_with_node_0();
            }
        },
        std::time::Duration::from_millis(50),
    );
}

/// What moves of `el`: the rows on each of its cards, or itself.
fn moving(el: &web_sys::Element) -> Vec<web_sys::Element> {
    let Ok(list) = el.query_selector_all(WORDS) else {
        return vec![el.clone()];
    };
    let words: Vec<_> = (0..list.length())
        .filter_map(|n| list.item(n)?.dyn_into().ok())
        .collect();
    if words.is_empty() {
        vec![el.clone()]
    } else {
        words
    }
}

/// How far a period goes: enough to say which way, not so far that it blurs. It went the calendar's whole width,
/// 130 px in one frame.
fn step(width: f64) -> f64 {
    (width * 0.12).clamp(56.0, 130.0)
}

/// The period being left, or the layout, as it was before the next one takes its place.
pub struct Leaf {
    was: Option<Picture>,
    /// What stands under it, which has another height to stand under now.
    under: Around,
}

/// The days of the period being left.
pub fn leaf() -> Leaf {
    Leaf {
        was: Picture::of(LEAF),
        under: Around::all(LEAF),
    }
}

/// The calendar in the layout being left.
pub fn layout() -> Leaf {
    Leaf {
        was: Picture::of(LAYOUT),
        under: Around::all(LAYOUT),
    }
}

impl Leaf {
    /// Time runs right to left: a later period (`later`) comes from the left, and this one leaves by the right.
    pub fn turn(self, later: bool) {
        // Its name comes from the same side (`.period`, ui/css/calendar.css).
        if let Some(root) = document().document_element() {
            let _ = root.set_attribute("data-turn", if later { "later" } else { "earlier" });
        }
        self.under.settle();
        let Some(old) = self.was else { return };
        next_frame(move || {
            let Some(new) = all(LEAF).into_iter().next() else {
                return;
            };
            // Cut at its card's edge while it moves (`.cal-turn`).
            let card = new.parent_element();
            let is = place(&new);
            let by = step(is.width) * if later { -1.0 } else { 1.0 };
            let from = format!("translateX({by:.0}px)");
            for el in moving(&new) {
                stop(&el, TURNING);
                let Some(m) = play(&el, &[("transform", &from, "none")], how(T3, MOVE)) else {
                    continue;
                };
                m.set_id(TURNING);
                if let Some(card) = card.clone().filter(|_| el == new) {
                    let _ = card.class_list().add_1("cal-turn");
                    let el = el.clone();
                    after(&m, move || {
                        if !busy(&el, TURNING) {
                            let _ = card.class_list().remove_1("cal-turn");
                        }
                    });
                }
            }
            old.fade_off(&new, (-by, 0.0), T2);
        });
    }

    /// Another layout is there under this one, its weeks or rows rising into place one after another.
    pub fn change(self) {
        self.under.settle();
        let Some(old) = self.was else { return };
        next_frame(move || {
            let Some(new) = all(LAYOUT).into_iter().next() else {
                return;
            };
            for (n, el) in all(RISING).iter().filter(|el| seen(el)).enumerate() {
                let up = How {
                    wait: n as u64 * 14,
                    ..how(T3, MOVE)
                };
                play(
                    el,
                    &[
                        ("transform", "translateY(22px)", "none"),
                        ("opacity", "0", "1"),
                    ],
                    up,
                );
            }
            old.fade_off(&new, (0.0, 0.0), T2);
        });
    }
}

/// What rises in a new layout. The bars grow by themselves (`bar-in`, ui/css/balance.css).
const RISING: &str = ".cal-main :is(.cal-week, .ct-in, .vt-key):not(.cal-leaf *)";
/// The name of a period's animations, for the next one to find.
const TURNING: &str = "turning";

/// Whether an animation with that name still runs on it.
fn busy(el: &web_sys::Element, name: &str) -> bool {
    el.unchecked_ref::<Moves>()
        .moves()
        .unwrap_or_default()
        .iter()
        .any(|m| m.unchecked_into::<Move>().id().as_deref() == Some(name))
}

/// A list that a filter, a search or a sort is about to change: what stays goes to its new place, what comes fades in,
/// and the picture of how it was (`over`) fades off it.
pub struct List {
    rows: &'static str,
    had: Vec<web_sys::Element>,
    around: Around,
    over: Option<(&'static str, Picture)>,
}

/// `rows` are the list's own, `beside` what stands under them.
pub fn list(rows: &'static str, beside: &'static str, over: Option<&'static str>) -> List {
    let had = if reduced() { Vec::new() } else { all(rows) };
    let around = had
        .iter()
        .cloned()
        .chain(if reduced() { Vec::new() } else { all(beside) })
        .filter(seen)
        .map(|el| {
            let top = el.get_bounding_client_rect().top();
            (el, top)
        })
        .collect();
    List {
        rows,
        had,
        around: Around(around),
        over: over.and_then(|on| Some((on, Picture::of(on)?))),
    }
}

impl List {
    pub fn settle(self) {
        if reduced() {
            return;
        }
        self.around.settle();
        next_frame(move || {
            let new = all(self.rows)
                .into_iter()
                .filter(|el| !self.had.contains(el) && seen(el));
            for (n, el) in new.enumerate() {
                let turn = How {
                    wait: n.min(10) as u64 * 18,
                    ..how(T3, EASE)
                };
                play(
                    &el,
                    &[
                        ("opacity", "0", "1"),
                        ("transform", "translateY(10px)", "none"),
                    ],
                    turn,
                );
            }
            if let Some((on, old)) = self.over
                && let Some(new) = all(on).into_iter().next()
            {
                old.fade_off(&new, (0.0, 0.0), T2);
            }
        });
    }
}

/// The day on the sheet, before another one takes its place.
pub struct Page(Option<Picture>);

const PAGE: &str = ".cal-panel > .panel-in";

pub fn page() -> Page {
    Page(Picture::of(PAGE))
}

impl Page {
    /// The next day comes in from its own side of the calendar as this one goes out by the other.
    pub fn turn(self, later: bool) {
        let Some(old) = self.0 else { return };
        next_frame(move || {
            let Some(new) = all(PAGE).into_iter().next() else {
                return;
            };
            if let Ok(Some(b)) = new.query_selector(".panel-b") {
                b.set_scroll_top(0);
            }
            let by = if later { -36.0 } else { 36.0 };
            stop(&new, TURNING);
            let from = format!("translateX({by:.0}px)");
            if let Some(m) = play(&new, &[("transform", &from, "none")], how(T3, MOVE)) {
                m.set_id(TURNING);
            }
            play(&new, &[("opacity", "0", "1")], how(T2, "ease"));
            old.fade_off(&new, (-by, 0.0), T2);
        });
    }
}

/// What a sheet comes out of: the chosen day, or the toolbar's button that opened it.
const SOURCE: &str = ".cal-main .sel[data-day], .tb-mid .tbb[aria-pressed=\"true\"]";

/// Where `el` would be drawn over `source`: the transform that puts one on the other.
fn over(el: &web_sys::Element, source: &web_sys::Element) -> Option<String> {
    let (to, from) = (
        el.get_bounding_client_rect(),
        source.get_bounding_client_rect(),
    );
    if to.width() <= 0.0 || to.height() <= 0.0 {
        return None;
    }
    Some(format!(
        "translate({:.1}px, {:.1}px) scale({:.4}, {:.4})",
        from.left() - to.left(),
        from.top() - to.top(),
        from.width() / to.width(),
        from.height() / to.height(),
    ))
}

/// The name of the sheet's own animations.
const SHEET: &str = "sheet";

/// The sheet grows out of the day it is for (or the button that opened it), before the next frame.
pub fn grow(panel: NodeRef<leptos::html::Aside>) {
    if reduced() {
        return;
    }
    next_frame(move || {
        let Some(el) = panel.get_untracked() else {
            return;
        };
        // Opened again as it was leaving: its way out would hold it at its end.
        stop(&el, SHEET);
        let Some(from) = all(SOURCE).first().and_then(|s| over(&el, s)) else {
            return;
        };
        for m in [
            play(&el, &[("transform", &from, "none")], how(T3, MOVE)),
            play(&el, &[("opacity", "0", "1")], how(T2, "ease")),
        ]
        .into_iter()
        .flatten()
        {
            m.set_id(SHEET);
        }
        // Its groups come up one after another as it opens.
        for (n, group) in all(GROUPS).iter().filter(|g| seen(g)).take(8).enumerate() {
            let turn = How {
                wait: 40 + n as u64 * 18,
                ..how(T3, EASE)
            };
            play(group, &[("transform", "translateY(18px)", "none")], turn);
        }
    });
}

/// What the sheet's words are in.
const GROUPS: &str = ".cal-panel .panel-b > :not(.contents), .cal-panel .panel-b > .contents > *";

/// It goes back into `source` (`source()`, asked while the day was still chosen).
pub fn shrink(el: &web_sys::HtmlElement, source: Option<web_sys::Element>, ms: u64) {
    if reduced() {
        return;
    }
    stop(el, SHEET);
    let to = source
        .filter(|s| s.is_connected())
        .and_then(|s| over(el, &s))
        .unwrap_or_else(|| "scale(.96)".into());
    let away = |ease| How {
        stay: true,
        ..how(ms, ease)
    };
    for m in [
        play(el, &[("transform", "none", &to)], away(MOVE)),
        play(el, &[("opacity", "1", "0")], away("ease")),
    ]
    .into_iter()
    .flatten()
    {
        m.set_id(SHEET);
    }
}

/// What the open sheet came out of.
pub fn source() -> Option<web_sys::Element> {
    all(SOURCE).into_iter().next()
}

/// Where a change of height stops being felt: what scrolls, or a window of its own.
const ENDS: &str = ".main, .panel-b, .modal, .info-pop, .notices, body";
/// The name of `Around`'s animations, for the next one to find.
const SETTLING: &str = "settling";

/// What stands around a thing that opens, folds or goes: where each is before the page changes. The page is
/// laid out once for the change; then each goes from where it was to where it is, by a transform alone. A height
/// that changed on every frame laid the whole page out each time (1405/10/08).
pub struct Around(Vec<(web_sys::Element, f64)>);

impl Around {
    /// Everything beside `things`, and beside all they are in, that the window shows or nearly.
    pub fn of(things: &[web_sys::Element]) -> Around {
        let mut found: Vec<(web_sys::Element, f64)> = Vec::new();
        if reduced() {
            return Around(found);
        }
        let tall = window_height();
        for thing in things {
            let mut at = thing.clone();
            while let Some(parent) = at.parent_element() {
                let mut kid = parent.first_element_child();
                while let Some(k) = kid {
                    kid = k.next_element_sibling();
                    if k == at
                        || things.contains(&k)
                        || k.class_list().contains("cal-leaf")
                        || found.iter().any(|f| f.0 == k)
                    {
                        continue;
                    }
                    let r = k.get_bounding_client_rect();
                    if r.height() > 0.0 && r.bottom() > -tall && r.top() < 2.0 * tall {
                        found.push((k, r.top()));
                    }
                }
                if parent.matches(ENDS).unwrap_or(true) {
                    break;
                }
                at = parent;
            }
        }
        Around(found)
    }

    /// `of` what `selector` finds.
    pub fn all(selector: &str) -> Around {
        Around::of(&all(selector))
    }

    /// Lets each go to its new place, before the next frame. Turned back on its way, a thing goes on from
    /// where it is.
    pub fn settle(self) {
        if self.0.is_empty() {
            return;
        }
        next_frame(move || {
            let things: Vec<_> = self
                .0
                .into_iter()
                .filter(|(el, _)| el.is_connected())
                .collect();
            for (el, _) in &things {
                stop(el, SETTLING);
            }
            let tall = window_height();
            // All read first, then all moved.
            let read: Vec<_> = things
                .into_iter()
                .filter_map(|(el, was)| {
                    let r = el.get_bounding_client_rect();
                    let shows = |top: f64| top < tall && top + r.height() > 0.0;
                    let by = was - r.top();
                    (r.height() > 0.0 && (shows(was) || shows(r.top()))).then_some((el, by))
                })
                .collect();
            let far: Vec<_> = read
                .iter()
                .map(|(el, by)| (el, by - carried(el, &read)))
                .filter(|(_, by)| by.abs() > 0.5)
                .collect();
            for (el, by) in far {
                slide(el, by);
            }
        });
    }
}

/// How far the nearest of `things` around `el` goes: it takes `el` along.
fn carried(el: &web_sys::Element, things: &[(web_sys::Element, f64)]) -> f64 {
    let mut at = el.parent_element();
    while let Some(parent) = at {
        if let Some((_, by)) = things.iter().find(|(t, _)| *t == parent) {
            return *by;
        }
        at = parent.parent_element();
    }
    0.0
}

/// What a press is in: the row to take out, the banner to close.
pub fn holds(e: &web_sys::MouseEvent, selector: &str) -> Option<web_sys::Element> {
    e.target()?
        .dyn_into::<web_sys::Element>()
        .ok()?
        .closest(selector)
        .ok()?
}

/// `el` from `by` below its place (above, when negative) to it.
fn slide(el: &web_sys::Element, by: f64) {
    let from = format!("translateY({by:.1}px)");
    if let Some(m) = play(el, &[("transform", &from, "none")], how(T3, EASE)) {
        m.set_id(SETTLING);
    }
}

/// A row has come: what is under it makes way by its height, and it fades in.
fn came(row: &web_sys::Element) {
    let h = row.get_bounding_client_rect().height();
    // A dialog stands in the middle: it would have to move both ways.
    if h <= 0.0 || reduced() || row.closest(".modal").ok().flatten().is_some() {
        return;
    }
    let tall = window_height();
    let mut at = row.clone();
    loop {
        let mut next = at.next_element_sibling();
        while let Some(k) = next {
            next = k.next_element_sibling();
            let r = k.get_bounding_client_rect();
            if r.height() > 0.0 && r.top() - h < tall && r.bottom() > 0.0 {
                slide(&k, -h);
            }
        }
        match at.parent_element() {
            Some(p) if !p.matches(ENDS).unwrap_or(true) => at = p,
            _ => break,
        }
    }
    play(row, &[("opacity", "0", "1")], how(T2, "ease"));
}

/// A page's content.
const PAGE_BODY: &str = ".main > .body";
/// What only holds the parts of a page: they come one after another, not it.
const HOLDS: &str = ".contents, .cols, .set-col, .set-pane, .today-cols, .today-cols > .stack, .duo, .probs-cols, .req-list, .rep-cols, .rep-side, .cal-split, .cal-main, .sums";
/// Small boxes in a row, which come one after another too.
const BOXES: &str = ".week > *";
/// How long after it opened a page is still arriving: what it reads comes a moment after it.
const ARRIVING: f64 = 700.0;

thread_local! {
    /// The page that is arriving: since when, and what of it has come.
    static ARRIVAL: RefCell<Option<(web_sys::Element, f64, Vec<web_sys::Element>)>> = const { RefCell::new(None) };
    /// The page that is there.
    static LAST: RefCell<Option<web_sys::Element>> = const { RefCell::new(None) };
}

/// The parts of a page, from the top, each row from the right.
fn parts(of: &web_sys::Element, out: &mut Vec<web_sys::Element>) {
    let mut kid = of.first_element_child();
    while let Some(k) = kid {
        kid = k.next_element_sibling();
        if k.has_attribute("hidden") || k.class_list().contains("cal-leaf") {
            continue;
        }
        if k.matches(HOLDS).unwrap_or(false) {
            parts(&k, out);
        } else {
            out.push(k);
        }
    }
}

/// A page's parts rise into place one after another, the way its link lies on the side bar (`data-way`, `app::floor`):
/// once, as the page opens. A sync, a tick of the clock or a switch that draws a part again doesn't make it arrive
/// again. Asked 1405/10/08: "add more animations, the animations is better".
fn arrive() {
    let up = document()
        .document_element()
        .and_then(|r| r.get_attribute("data-way"))
        .is_some_and(|w| w == "up");
    ARRIVAL.with_borrow_mut(|arrival| {
        let Some((body, since, came)) = arrival else {
            return;
        };
        if js_sys::Date::now() - *since > ARRIVING || !body.is_connected() {
            *arrival = None;
            return;
        }
        let mut now = Vec::new();
        parts(body, &mut now);
        let mut now: Vec<_> = now
            .into_iter()
            .filter(|el| !came.contains(el))
            .map(|el| {
                let r = el.get_bounding_client_rect();
                (el, r.top(), r.right(), r.height())
            })
            .filter(|(_, top, _, h)| *h > 0.0 && *top < window_height())
            .collect();
        now.sort_by(|a, b| {
            (a.1, -a.2)
                .partial_cmp(&(b.1, -b.2))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        for (n, (el, ..)) in now.into_iter().enumerate() {
            let wait = n.min(6) as u64 * 22;
            let from = if up {
                "translateY(-14px)"
            } else {
                "translateY(16px)"
            };
            let turn = How {
                wait,
                ..how(T3, EASE)
            };
            // Never from nothing: the page's words are there from the first frame.
            play(&el, &[("transform", from, "none")], turn);
            play(
                &el,
                &[("opacity", ".3", "1")],
                How {
                    wait,
                    ..how(T2, EASE)
                },
            );
            let boxes = el.query_selector_all(BOXES).ok();
            for b in 0..boxes.as_ref().map_or(0, |b| b.length()) {
                if let Some(Ok(el)) = boxes
                    .as_ref()
                    .and_then(|l| l.item(b))
                    .map(|b| b.dyn_into::<web_sys::Element>())
                {
                    let turn = How {
                        wait: wait + 20 + u64::from(b) * 18,
                        ..how(T3, EASE)
                    };
                    play(
                        &el,
                        &[
                            ("transform", "translateY(12px)", "none"),
                            ("opacity", "0", "1"),
                        ],
                        turn,
                    );
                }
            }
            came.push(el);
        }
    });
}

/// The rows that come by themselves when a switch or a choice asks for them, and what a button made.
const COMING: &str = ".fold-row, .rep-done";

/// Watches for them for as long as the app runs. Only a row put into a page that is there: one that comes with
/// its page is part of it.
pub fn follow_rows() {
    let Some(body) = document().body() else {
        return;
    };
    let seen = Closure::<dyn Fn(js_sys::Array)>::new(move |list: js_sys::Array| {
        if !reduced() {
            // Another page: the body is a new one, and its parts may come after it.
            let page = all(PAGE_BODY).into_iter().next();
            ARRIVAL.with_borrow_mut(|a| {
                if LAST.with_borrow(|l| *l != page) {
                    LAST.set(page.clone());
                    *a = page.map(|p| (p, js_sys::Date::now(), Vec::new()));
                }
            });
            arrive();
        }
        for change in list.iter() {
            let added = change
                .unchecked_into::<web_sys::MutationRecord>()
                .added_nodes();
            for n in 0..added.length() {
                if let Some(Ok(el)) = added.item(n).map(|n| n.dyn_into::<web_sys::Element>())
                    && el.is_connected()
                    && el.matches(COMING).unwrap_or(false)
                {
                    came(&el);
                }
            }
        }
    });
    if let Ok(watch) = web_sys::MutationObserver::new(seen.as_ref().unchecked_ref()) {
        let what = web_sys::MutationObserverInit::new();
        what.set_child_list(true);
        what.set_subtree(true);
        let _ = watch.observe_with_options(&body, &what);
        seen.forget();
    }
}

/// What a fold shows comes in as the page makes room for it.
pub fn show(el: &web_sys::Element) {
    if !reduced() {
        play(el, &[("opacity", "0", "1")], how(T2, "ease"));
    }
}

fn window_height() -> f64 {
    web_sys::window()
        .and_then(|w| w.inner_height().ok()?.as_f64())
        .unwrap_or(f64::MAX)
}

/// Keeps `el` where it is drawn now while what is around it changes: out of the row it was in, at the same
/// place and size in its parent. `let_go` puts it back.
pub fn hold(el: &web_sys::HtmlElement) {
    let Some(parent) = el.parent_element() else {
        return;
    };
    let (r, p) = (
        el.get_bounding_client_rect(),
        parent.get_bounding_client_rect(),
    );
    let style = el.style();
    for (k, v) in [
        ("left", r.left() - p.left()),
        ("top", r.top() - p.top()),
        ("width", r.width()),
        ("height", r.height()),
    ] {
        let _ = style.set_property(k, &format!("{v:.1}px"));
    }
}

pub fn let_go(el: &web_sys::HtmlElement) {
    for k in ["left", "top", "width", "height"] {
        let _ = el.style().remove_property(k);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_moved_glides() {
        let at = |middle: f64, width: f64| Place {
            middle,
            right: middle + width / 2.0,
            top: 40.0,
            width,
            height: 90.0,
        };
        assert_eq!(moved(at(100.0, 80.0), at(100.2, 80.0), false), None);
        assert_eq!(
            moved(at(300.0, 200.0), at(420.0, 160.0), false),
            Some((-120.0, 0.0, 1.25))
        );
        // One whose words start at its right edge goes by that edge.
        assert_eq!(
            moved(at(300.0, 200.0), at(320.0, 160.0), true),
            Some((0.0, 0.0, 1.25))
        );
        let lower = Place {
            top: 90.0,
            ..at(100.0, 80.0)
        };
        assert_eq!(
            moved(at(100.0, 80.0), lower, false),
            Some((0.0, -50.0, 1.0))
        );
        // Not drawn before, or now: nowhere to come from.
        assert_eq!(moved(at(0.0, 0.0), at(420.0, 160.0), false), None);
    }

    #[test]
    fn a_period_goes_a_short_way() {
        assert_eq!(step(300.0), 56.0);
        assert_eq!(step(990.0).round(), 119.0);
        assert_eq!(step(1340.0), 130.0);
    }
}
