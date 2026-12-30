//! A number picked by turning a wheel (the hour and the minute of a noted time): dragged and let
//! go with its speed, scrolled, stepped with the arrow keys, typed, or a neighbour pressed. It
//! runs round: after the last comes the first.

use leptos::ev;
use leptos::prelude::*;

use crate::format;

/// The height of one number's line; `ui/css/controls.css` draws the same (`--wh`).
const LINE: f64 = 34.0;
/// The numbers drawn on each side of the chosen one: as far as a flick may turn it.
const REACH: i32 = 9;
/// How far a flick carries on, in milliseconds of its last speed.
const GLIDE: f64 = 130.0;

/// The line a drag has reached: `start`, less the lines the finger moved down.
fn dragged(start: i32, moved: f64) -> i32 {
    start - (moved / LINE).round() as i32
}

/// The line a flick settles on, from the line under the finger and its speed (px/ms, down is more).
fn settled(at: i32, speed: f64) -> i32 {
    at - ((speed * GLIDE / LINE).round() as i32).clamp(-REACH, REACH)
}

/// The position nearest `from` that shows `value` on a wheel of `count`.
fn nearest(from: i32, value: i32, count: i32) -> i32 {
    let by = (value - from).rem_euclid(count);
    from + if by > count / 2 { by - count } else { by }
}

struct Drag {
    from_y: f64,
    from: i32,
    last: (f64, f64),
    speed: f64,
    moved: bool,
}

#[component]
pub fn Wheel(
    /// `0..count`; follows and is followed.
    value: RwSignal<i32>,
    count: i32,
    label: &'static str,
    /// Two digits always (the minute).
    #[prop(default = false)]
    pad: bool,
    /// Gets the focus as the dialog opens.
    #[prop(default = false)]
    focus: bool,
    /// Enter was pressed.
    #[prop(into)]
    done: Callback<()>,
) -> impl IntoView {
    // Never wrapped, so the strip always turns the short way.
    let pos = RwSignal::new(value.get_untracked());
    let rest = RwSignal::new(0.0_f64);
    let drag = StoredValue::new(None::<Drag>);
    let held = RwSignal::new(false);
    let typed = StoredValue::new((0.0_f64, 0_i32));
    let scrolled = StoredValue::new(0.0_f64);

    Effect::new(move |_| {
        let v = value.get();
        let at = pos.get_untracked();
        if at.rem_euclid(count) != v {
            pos.set(nearest(at, v, count));
        }
    });
    let turn_to = move |to: i32| {
        if pos.get_untracked() != to {
            pos.set(to);
            value.set(to.rem_euclid(count));
        }
    };
    let step = move |by: i32| turn_to(pos.get_untracked() + by);

    let down = move |e: ev::PointerEvent| {
        if e.button() != 0 {
            return;
        }
        let _ = event_current_target(&e).set_pointer_capture(e.pointer_id());
        drag.set_value(Some(Drag {
            from_y: f64::from(e.client_y()),
            from: pos.get_untracked(),
            last: (f64::from(e.client_y()), e.time_stamp()),
            speed: 0.0,
            moved: false,
        }));
    };
    let moving = move |e: ev::PointerEvent| {
        let y = f64::from(e.client_y());
        let mut to = None;
        drag.update_value(|d| {
            if let Some(d) = d {
                let by = y - d.from_y;
                if !d.moved && by.abs() < 4.0 {
                    return;
                }
                d.moved = true;
                let dt = e.time_stamp() - d.last.1;
                if dt > 0.0 {
                    d.speed = 0.6 * (y - d.last.0) / dt + 0.4 * d.speed;
                    d.last = (y, e.time_stamp());
                }
                let at = dragged(d.from, by);
                to = Some((at, by + f64::from(at - d.from) * LINE));
            }
        });
        if let Some((at, left)) = to {
            held.set(true);
            rest.set(left);
            turn_to(at);
        }
    };
    let up = move |e: ev::PointerEvent| {
        let mut was = None;
        drag.update_value(|d| was = d.take());
        held.set(false);
        rest.set(0.0);
        let Some(d) = was else { return };
        if d.moved {
            // Held still before letting go: no glide.
            let still = e.time_stamp() - d.last.1 > 80.0;
            turn_to(settled(
                pos.get_untracked(),
                if still { 0.0 } else { d.speed },
            ));
        } else {
            // A press on a neighbour brings it to the middle.
            let r = event_current_target(&e).get_bounding_client_rect();
            let off = f64::from(e.client_y()) - (r.top() + r.height() / 2.0);
            step((off / LINE).round() as i32);
        }
    };
    let wheel = move |e: ev::WheelEvent| {
        e.prevent_default();
        let mut by = 0;
        scrolled.update_value(|s| {
            // Lines, as some mice count, or pixels.
            *s += if e.delta_mode() == 0 {
                e.delta_y()
            } else {
                e.delta_y() * LINE
            };
            by = (*s / 40.0).trunc() as i32;
            *s -= f64::from(by) * 40.0;
        });
        if by != 0 {
            step(by.clamp(-REACH, REACH));
        }
    };
    let keys = move |e: ev::KeyboardEvent| {
        let digit = format::latin(&e.key()).parse::<i32>().ok();
        match (e.key().as_str(), digit) {
            ("ArrowDown", _) => step(1),
            ("ArrowUp", _) => step(-1),
            ("PageDown", _) => step(5),
            ("PageUp", _) => step(-5),
            ("Home", _) => turn_to(nearest(pos.get_untracked(), 0, count)),
            ("End", _) => turn_to(nearest(pos.get_untracked(), count - 1, count)),
            ("Enter", _) => done.run(()),
            (_, Some(n)) if e.key().chars().count() == 1 => {
                let now = js_sys::Date::now();
                let (at, before) = typed.get_value();
                let two = before * 10 + n;
                let v = if now - at < 1200.0 && two < count {
                    two
                } else {
                    n
                };
                typed.set_value((now, v));
                turn_to(nearest(pos.get_untracked(), v, count));
            }
            _ => return,
        }
        e.prevent_default();
    };
    let show = move |v: i32| {
        let s = if pad {
            format!("{v:02}")
        } else {
            v.to_string()
        };
        format::fa(&s)
    };
    view! {
        <div class="wheel" class:held=move || held.get() role="spinbutton" tabindex="0" aria-label=label
            data-focus=focus.then_some("")
            aria-valuemin="0" aria-valuemax=(count - 1).to_string()
            aria-valuenow=move || value.get().to_string() aria-valuetext=move || show(value.get())
            on:pointerdown=down on:pointermove=moving on:pointerup=up
            on:pointercancel=move |_| { drag.set_value(None); held.set(false); rest.set(0.0); }
            on:wheel=wheel on:keydown=keys>
            <div class="wheel-strip" style=move || format!("transform: translateY({:.1}px)", rest.get() - f64::from(pos.get()) * LINE)>
                <For each=move || { let p = pos.get(); (p - REACH - 2)..=(p + REACH + 2) } key=|n| *n
                    children=move |n| view! {
                        <span class="wheel-n" class:on=move || pos.get() == n style=format!("top: {}px", f64::from(n) * LINE)>
                            {show(n.rem_euclid(count))}
                        </span>
                    }/>
            </div>
        </div>
    }
}

/// The element the handler is on.
fn event_current_target(e: &ev::PointerEvent) -> web_sys::Element {
    use wasm_bindgen::JsCast;
    e.current_target()
        .expect("a handled event has its element")
        .unchecked_into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drag_down_goes_back() {
        assert_eq!(dragged(8, 0.0), 8);
        assert_eq!(dragged(8, 34.0), 7);
        assert_eq!(dragged(8, -70.0), 10);
    }

    #[test]
    fn a_flick_carries_on_but_not_past_what_is_drawn() {
        assert_eq!(settled(10, 0.0), 10);
        assert_eq!(settled(10, -0.8), 13);
        assert_eq!(settled(10, 50.0), 10 - REACH);
    }

    #[test]
    fn it_turns_the_short_way() {
        assert_eq!(nearest(59, 1, 60), 61);
        assert_eq!(nearest(1, 59, 60), -1);
        assert_eq!(nearest(-1, 59, 60), -1);
        assert_eq!(nearest(8, 8, 24), 8);
    }
}
