//! Motion that CSS can't do alone: numbers counting up, the window fading before it hides to
//! the tray. CSS animations stop under `prefers-reduced-motion` (ui/style.css); these check it
//! themselves.

use std::time::Duration;

use domain::Minutes;
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::api;

/// The user asked the OS for less motion.
pub fn reduced() -> bool {
    web_sys::window()
        .and_then(|w| {
            w.match_media("(prefers-reduced-motion: reduce)")
                .ok()
                .flatten()
        })
        .is_some_and(|m| m.matches())
}

/// How long things take, everywhere: a press, a color, a thing that moves or folds, and the few large ones. The
/// calendar's own moves (a month, a day's sheet) take `T3`: at `T4` they were slow (1405/10/09). The style sheets have
/// the same four as `--t1` … `--t4` (ui/css/tokens.css), and `ui/tests/rhythm.rs` keeps the two together and every
/// other number out (there were seventy, 1405/10/08).
pub const T1: u64 = 120;
pub const T2: u64 = 180;
pub const T3: u64 = 280;
pub const T4: u64 = 440;
/// What comes, folds or answers a press (`--ease-out`), what springs a hair past its place (`--sp`), and what goes far:
/// a day into its sheet, a month, the calendar making room (`--ease-move`). That one is a spring without the bounce: it
/// sets off gently, where `EASE` is most of the way there in three frames.
pub const EASE: &str = "cubic-bezier(.22, .9, .24, 1)";
pub const MOVE: &str = "cubic-bezier(.2, .15, .2, 1)";
pub const SPRING: &str = "cubic-bezier(.3, 1.3, .5, 1)";

/// `T1` … `T4` as a timer waits for it: not at all under reduced motion.
pub fn time(ms: u64) -> Duration {
    if reduced() {
        Duration::ZERO
    } else {
        Duration::from_millis(ms)
    }
}

/// How long a number takes to count up.
const COUNT: Duration = Duration::from_millis(700);

/// Calls `step` with 0 to 1, eased, once for each frame the screen draws, until it is there; what comes
/// back stops it. A timer of 16 ms ran beside the screen's frames, so some drew two steps and some none
/// (1405/10/08).
fn run(step: impl Fn(f64) + 'static) -> impl Fn() + Clone + Send + Sync + 'static {
    let on = StoredValue::new(true);
    let start = js_sys::Date::now();
    fn frame(on: StoredValue<bool>, start: f64, step: impl Fn(f64) + 'static) {
        request_animation_frame(move || {
            if on.try_get_value() != Some(true) {
                return;
            }
            let t = ((js_sys::Date::now() - start) / COUNT.as_millis() as f64).min(1.0);
            // Ease out: fast at first, settling on the value.
            step(1.0 - (1.0 - t).powi(3));
            if t < 1.0 {
                frame(on, start, step);
            }
        });
    }
    frame(on, start, step);
    move || {
        on.try_set_value(false);
    }
}

/// What a figure shows on the way from `from` to `to`; exactly `to` at the end.
fn between(from: Minutes, to: Minutes, t: f64) -> Minutes {
    if t >= 1.0 {
        return to;
    }
    Minutes(from.0 + (f64::from(to.0 - from.0) * t).round() as i32)
}

/// `value` as `fmt` shows it, counting up from zero when `animate` (the first time a screen
/// shows it, not after every sync). Every frame is a real `Minutes`, formatted the usual way;
/// the final frame is exactly `value`.
pub fn count_up(value: Minutes, fmt: fn(Minutes) -> String, animate: bool) -> impl IntoView {
    if !animate || value == Minutes::ZERO || reduced() {
        return fmt(value).into_any();
    }
    let shown = RwSignal::new(Minutes::ZERO);
    on_cleanup(run(move |t| {
        shown.try_set(between(Minutes::ZERO, value, t));
    }));
    (move || fmt(shown.get())).into_any()
}

/// A figure that counts to its new value from what it said before; it stands still until it changes. Every frame is a real `Minutes`, and the last is exactly the value.
#[component]
pub fn Count(#[prop(into)] value: Signal<Minutes>, fmt: fn(Minutes) -> String) -> impl IntoView {
    let still = reduced();
    let shown = RwSignal::new(value.get_untracked());
    Effect::new(move |_| {
        let to = value.get();
        let from = shown.get_untracked();
        if still || from == to {
            shown.set(to);
            return;
        }
        // A new value, or the screen going, stops the count it was in.
        on_cleanup(run(move |t| {
            shown.try_set(between(from, to, t));
        }));
    });
    move || fmt(shown.get())
}

/// Fades the page out while the app hides the window to the tray, and back in when it is
/// shown: `data-win` on the root element (`html[data-win]` in ui/style.css).
pub fn follow_window() {
    let set = |v: Option<&str>| {
        let Some(root) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.document_element())
        else {
            return;
        };
        let _ = match v {
            Some(v) => root.set_attribute("data-win", v),
            None => root.remove_attribute("data-win"),
        };
    };
    spawn_local(api::on_event("window-hiding", move |_| {
        set(Some("leaving"))
    }));
    spawn_local(api::on_event("window-shown", move |_| {
        set(Some("arriving"));
        set_timeout(
            move || {
                let arriving = web_sys::window()
                    .and_then(|w| w.document())
                    .and_then(|d| d.document_element())
                    .and_then(|r| r.get_attribute("data-win"));
                if arriving.as_deref() == Some("arriving") {
                    set(None);
                }
            },
            Duration::from_millis(400),
        );
    }));
}

/// WebKitGTK gives a layer's memory back only while it draws: three seconds after the layer was last used, at the next
/// frame. A page that has come to rest draws none, so what the last few screens were drawn on stayed for good (1523 MB
/// of graphics memory where 591 are needed, and that is the computer's own memory on most laptops; 1.1.1 had a dot that
/// went on moving, and so never kept it, 1405/10/08). So a little after the last thing the user did, one pixel is
/// drawn again a few times.
pub fn follow_rest() {
    let linux = web_sys::window()
        .and_then(|w| w.navigator().user_agent().ok())
        .is_some_and(|a| a.contains("Linux"));
    let Some(body) = document().body().filter(|_| linux) else {
        return;
    };
    let Ok(dot) = document().create_element("i") else {
        return;
    };
    let _ = dot.set_attribute("class", "rest-dot");
    let _ = dot.set_attribute("aria-hidden", "true");
    let _ = body.append_child(&dot);
    // One timer, and only while there is something to wait for: a turn of the wheel only says that it was turned.
    let last = StoredValue::new(js_sys::Date::now());
    let waits = StoredValue::new(false);
    let wake = move || {
        last.set_value(js_sys::Date::now());
        if !waits.get_value() {
            waits.set_value(true);
            rest(dot.clone(), last, waits);
        }
    };
    wake();
    for what in ["pointerup", "keyup", "wheel", "focus"] {
        let wake = wake.clone();
        window_event_listener_untyped(what, move |_| wake());
    }
}

/// When the quiet is long enough for a layer to be let go, and when all are.
const QUIET: std::ops::Range<f64> = 3200.0..9000.0;

fn rest(dot: web_sys::Element, last: StoredValue<f64>, waits: StoredValue<bool>) {
    set_timeout(
        move || {
            let quiet = js_sys::Date::now() - last.get_value();
            if quiet >= QUIET.end {
                waits.set_value(false);
                return;
            }
            if quiet >= QUIET.start {
                let _ = dot.toggle_attribute("data-on");
            }
            rest(dot, last, waits);
        },
        Duration::from_millis(900),
    );
}

/// `data-scrolled` on the root element while the page is scrolled off its top: the toolbar's soft edge
/// (`.edge`, ui/css/shell.css) shows only then.
pub fn follow_scroll() {
    let on = StoredValue::new(false);
    let measure = move || {
        let past = web_sys::window().is_some_and(|w| w.scroll_y().is_ok_and(|y| y > 6.0));
        if on.get_value() == past {
            return;
        }
        on.set_value(past);
        if let Some(root) = document().document_element() {
            let _ = root.toggle_attribute_with_force("data-scrolled", past);
        }
    };
    let scroll = window_event_listener(leptos::ev::scroll, move |_| measure());
    on_cleanup(move || scroll.remove());
}

/// Where the pointer is on a small pane of glass (`--mx`, `--my`, ui/css/glass.css): the pane throws its light
/// back there. One listener for the whole window; nothing is written while the pointer is off the panes.
pub fn follow_light() {
    use wasm_bindgen::JsCast;
    let light = window_event_listener(leptos::ev::pointermove, move |e| {
        let Some(pane) = e
            .target()
            .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
            .and_then(|t| t.closest(".pane-36").ok().flatten())
            .and_then(|p| p.dyn_into::<web_sys::HtmlElement>().ok())
        else {
            return;
        };
        let at = pane.get_bounding_client_rect();
        let (x, y) = (
            f64::from(e.client_x()) - at.left(),
            f64::from(e.client_y()) - at.top(),
        );
        let _ = pane.style().set_property("--mx", &format!("{x:.0}px"));
        let _ = pane.style().set_property("--my", &format!("{y:.0}px"));
    });
    let press = window_event_listener(leptos::ev::pointerdown, move |e| {
        let (x, y) = (f64::from(e.client_x()), f64::from(e.client_y()));
        PRESSED.with(|p| p.set(Some((x, y, js_sys::Date::now()))));
        if reduced() || e.button() != 0 {
            return;
        }
        let pane = e
            .target()
            .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
            .and_then(|t| t.closest(PANES).ok().flatten());
        if let Some(pane) = pane {
            glow(&pane, x, y, "lit");
            // It reaches the capsules beside this one, from the side it comes from.
            for next in [pane.previous_element_sibling(), pane.next_element_sibling()] {
                if let Some(next) = next.filter(|n| n.class_list().contains("pane-36")) {
                    glow(&next, x, y, "lit far");
                }
            }
        }
    });
    on_cleanup(move || {
        light.remove();
        press.remove();
    });
}

/// The panes a press lights up from within.
const PANES: &str = ".pane-36, .side.glass";

/// How long the light of a press stays (`lit`, ui/css/glass.css).
const GLOW: Duration = Duration::from_millis(640);

/// Light in `pane`, spreading from the window's point `x`, `y`: a layer of its own, gone when it has spread.
fn glow(pane: &web_sys::Element, x: f64, y: f64, class: &str) {
    let doc = document();
    let (Ok(skin), Ok(light)) = (doc.create_element("i"), doc.create_element("b")) else {
        return;
    };
    let at = pane.get_bounding_client_rect();
    let left = (x - at.left()).clamp(0.0, at.width());
    let top = (y - at.top()).clamp(0.0, at.height());
    skin.set_class_name(class);
    let _ = skin.set_attribute("aria-hidden", "true");
    let _ = light.set_attribute("style", &format!("left: {left:.0}px; top: {top:.0}px"));
    let _ = skin.append_child(&light);
    let _ = pane.append_child(&skin);
    set_timeout(move || skin.remove(), GLOW);
}

thread_local! {
    /// Where the last press was in the window, and when.
    static PRESSED: std::cell::Cell<Option<(f64, f64, f64)>> = const { std::cell::Cell::new(None) };
}

/// Where a pane that opens now comes from (`--from`): the press that opened it, so it comes out of what was pressed.
/// Nothing when no press did (a key, a notification).
pub fn from_press(pane: &web_sys::HtmlElement) {
    let Some((x, y, when)) = PRESSED.with(std::cell::Cell::get) else {
        return;
    };
    if js_sys::Date::now() - when > 700.0 {
        return;
    }
    // Where it lies, not where its opening has it now.
    let mut at = (0.0, 0.0);
    let mut up = Some(pane.clone());
    while let Some(e) = up {
        at.0 += f64::from(e.offset_left());
        at.1 += f64::from(e.offset_top());
        up = e
            .offset_parent()
            .and_then(|p| wasm_bindgen::JsCast::dyn_into::<web_sys::HtmlElement>(p).ok());
    }
    let _ = pane
        .style()
        .set_property("--from", &format!("{:.0}px {:.0}px", x - at.0, y - at.1));
}

/// One of a few, chosen: the thumb of a `.seg` (or of the toolbar's `.tb-tabs`) slides from the
/// choice before to the new one. The pressed button draws the thumb itself (its `::before`), so
/// this only says where it comes from (`--fx`, `--fs`) and restarts its animation
/// (`.glide-a`/`.glide-b`, ui/css/controls.css). One observer for the whole window: a screen's
/// segments get it without asking.
pub fn follow_presses() {
    use wasm_bindgen::JsCast;
    use wasm_bindgen::closure::Closure;
    if reduced() {
        return;
    }
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let seen = Closure::<dyn FnMut(js_sys::Array)>::new(move |records: js_sys::Array| {
        for r in records.iter() {
            let r: web_sys::MutationRecord = r.unchecked_into();
            let Some(el) = r
                .target()
                .and_then(|t| t.dyn_into::<web_sys::HtmlElement>().ok())
            else {
                continue;
            };
            let name = r.attribute_name().unwrap_or_default();
            if el.get_attribute(&name).as_deref() != Some("true") {
                continue;
            }
            let Some(group) = el.closest(".seg, .tb-tabs").ok().flatten() else {
                continue;
            };
            // The one let go in the same change: the thumb was there.
            let Some(from) = records.iter().find_map(|o| {
                let o: web_sys::MutationRecord = o.unchecked_into();
                let t = o.target()?.dyn_into::<web_sys::HtmlElement>().ok()?;
                (t != el
                    && o.old_value().as_deref() == Some("true")
                    && t.get_attribute(&name).as_deref() != Some("true")
                    && group.contains(Some(&t)))
                .then_some(t)
            }) else {
                continue;
            };
            // A second row (`.seg.wrap`) has no straight way over: the thumb just fades.
            let width = f64::from(el.offset_width());
            if width == 0.0 || (el.offset_top() - from.offset_top()).abs() > 2 {
                continue;
            }
            let style = el.style();
            let _ = style.set_property(
                "--fx",
                &format!("{}px", from.offset_left() - el.offset_left()),
            );
            let _ = style.set_property(
                "--fs",
                &format!("{:.3}", f64::from(from.offset_width()) / width),
            );
            let list = el.class_list();
            let (now, before) = if list.contains("glide-a") {
                ("glide-b", "glide-a")
            } else {
                ("glide-a", "glide-b")
            };
            let _ = list.remove_1(before);
            let _ = list.add_1(now);
        }
    });
    if let Ok(o) = web_sys::MutationObserver::new(seen.as_ref().unchecked_ref()) {
        let how = web_sys::MutationObserverInit::new();
        how.set_subtree(true);
        how.set_attribute_old_value(true);
        how.set_attribute_filter(&js_sys::Array::of2(
            &"aria-pressed".into(),
            &"aria-selected".into(),
        ));
        let _ = o.observe_with_options(&doc, &how);
    }
    // As long as the window.
    seen.forget();
}

/// `value`, the new one rising in as the old one goes, each time it changes (`.swap`,
/// ui/css/controls.css).
#[component]
pub fn Swap(#[prop(into)] value: Signal<String>) -> impl IntoView {
    view! {
        <For each=move || [value.get()] key=|v| v.clone()
            children=|v| view! { <span class="swap">{v}</span> }/>
    }
}

/// `src` once it has rested for `ms`: what is typed is judged, and asked about, when the hand stops.
pub fn calm<T: Clone + PartialEq + Send + Sync + 'static>(src: Memo<T>, ms: u64) -> Signal<T> {
    let out = RwSignal::new(src.get_untracked());
    let timer = StoredValue::new(None::<TimeoutHandle>);
    let stop = move || {
        if let Some(Some(t)) = timer.try_update_value(Option::take) {
            t.clear();
        }
    };
    Effect::new(move |_| {
        let v = src.get();
        stop();
        if out.get_untracked() == v {
            return;
        }
        let t = set_timeout_with_handle(
            move || {
                out.try_set(v);
            },
            Duration::from_millis(ms),
        );
        timer.set_value(t.ok());
    });
    on_cleanup(stop);
    out.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_count_ends_on_its_value() {
        let (a, b) = (Minutes(-540), Minutes(35));
        assert_eq!(between(a, b, 0.0), a);
        assert_eq!(between(a, b, 1.0), b);
        assert!((a..b).contains(&between(a, b, 0.5)));
    }
}
