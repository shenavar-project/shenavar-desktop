//! Typed fields for dates and clock times: a Jalali date with a month to pick it from, and a
//! clock that puts in its own `:`. Both still take what is typed (Persian digits too), and the
//! screens parse it as before (`format::parse_jalali`, `noted::parse_clock`).

use domain::{Date, JalaliDate, Weekday};
use leptos::prelude::*;
use text::fields as words;
use wasm_bindgen::JsCast;

use crate::app::{Icon, ctx};
use crate::format::{WEEK_HEADER, fa, jalali_path, latin, month_name, num, parse_jalali, week_col};

/// As drawn, not as text (`‹ ›` mirror in right-to-left): "before" points right.
const ICON_PREV: &str = "M9 6l6 6-6 6";
const ICON_NEXT: &str = "M15 6l-6 6 6 6";

/// What a clock field shows for `typed`: at most four digits, with the `:` put in once the hour
/// is whole (two digits, or one that can't begin an hour of two: ۳ to ۹, or ۲ before ۴ to ۹).
/// `erasing`: the user is deleting, so a `:` they just erased isn't put back. Persian digits
/// stay Persian.
pub fn clock_text(typed: &str, erasing: bool) -> String {
    let persian = latin(typed) != typed;
    let s = latin(typed);
    let digits =
        |x: &str, n: usize| -> String { x.chars().filter(char::is_ascii_digit).take(n).collect() };
    let (hour, minute, colon) = match s.split_once(':') {
        Some((h, m)) => (digits(h, 2), digits(m, 2), true),
        None => {
            let d = digits(&s, 4);
            let two = !d.starts_with(|c: char| c > '2')
                && d.get(..2)
                    .is_none_or(|h| h.parse::<u32>().is_ok_and(|h| h < 24));
            let at = if two { 2 } else { 1 }.min(d.len());
            let whole = d.len() > at || (two && d.len() == 2) || (!two && !d.is_empty());
            (d[..at].to_string(), d[at..].to_string(), whole)
        }
    };
    let out = if !minute.is_empty() {
        format!("{hour}:{minute}")
    } else if colon && !hour.is_empty() && !erasing {
        format!("{hour}:")
    } else {
        hour
    };
    if persian { fa(&out) } else { out }
}

/// Calls `dismiss` when the mouse is pressed anywhere but inside `root` while `is_open` says the
/// popup is showing. One listener on the window, removed with the component that asked for it.
/// (Not a full-window backdrop: a sidebar's or dialog's `backdrop-filter` would confine it.)
pub fn on_outside_press(
    root: NodeRef<leptos::html::Span>,
    is_open: impl Fn() -> bool + 'static,
    dismiss: impl Fn() + 'static,
) {
    let handle = window_event_listener(leptos::ev::mousedown, move |e| {
        if !is_open() {
            return;
        }
        let inside = root.get_untracked().is_some_and(|r| {
            let node = e.target().and_then(|t| t.dyn_into::<web_sys::Node>().ok());
            r.contains(node.as_ref())
        });
        if !inside {
            dismiss();
        }
    });
    on_cleanup(move || handle.remove());
}

/// A clock time typed as `۰۸:۳۰`; the `:` comes by itself.
#[component]
pub fn ClockInput(
    #[prop(into)] id: String,
    value: RwSignal<String>,
    #[prop(optional)] placeholder: &'static str,
    /// For a field without a visible `<label for>`.
    #[prop(optional)]
    label: Option<String>,
    #[prop(into, optional)] disabled: Signal<bool>,
) -> impl IntoView {
    let on_input = move |e: leptos::ev::Event| {
        let typed = event_target_value(&e);
        let erasing = typed.chars().count() < value.get_untracked().chars().count();
        let shown = clock_text(&typed, erasing);
        if shown != typed
            && let Some(input) = e
                .target()
                .and_then(|t| t.dyn_into::<web_sys::HtmlInputElement>().ok())
        {
            input.set_value(&shown);
        }
        value.set(shown);
    };
    view! {
        <input id=id class="input ltr clockf" type="text" inputmode="numeric" maxlength="5"
            autocomplete="off" placeholder=placeholder aria-label=label
            disabled=move || disabled.get()
            prop:value=move || value.get() on:input=on_input/>
    }
}

/// A short whole number (a day, a period, a year), typed in either digit set and shown in
/// Persian; anything else typed is dropped. `value` holds what is shown (`format::latin` reads
/// it back). `on_change` runs when the field is left or Enter is pressed.
#[component]
pub fn NumberInput(
    #[prop(into)] id: String,
    value: RwSignal<String>,
    maxlength: usize,
    /// For a field without a visible `<label for>`.
    #[prop(optional)]
    label: Option<String>,
    #[prop(into, optional)] on_change: Option<Callback<()>>,
) -> impl IntoView {
    let on_input = move |e: leptos::ev::Event| {
        let digits: String = latin(&event_target_value(&e))
            .chars()
            .filter(char::is_ascii_digit)
            .collect();
        let shown = fa(&digits);
        event_target::<web_sys::HtmlInputElement>(&e).set_value(&shown);
        value.set(shown);
    };
    view! {
        <input id=id class="input ltr numf" type="text" inputmode="numeric" maxlength=maxlength.to_string()
            autocomplete="off" aria-label=label
            prop:value=move || value.get() on:input=on_input
            on:change=move |_| { if let Some(cb) = on_change { cb.run(()); } }/>
    }
}

/// A Jalali date, typed (`۱۴۰۵/۰۷/۲۲`) or picked from a month (or a pay period, when
/// `period_start_day > 1`): a click opens it on the typed date's period/month (or today's),
/// Saturday first, with days off and holidays marked. At rest it reads «شنبه ۱۱ مهر».
#[component]
pub fn DateInput(
    id: &'static str,
    value: RwSignal<String>,
    #[prop(optional)] placeholder: &'static str,
    /// Always as digits («۱۴۰۵/۰۷/۰۱»): one end of a range, where the year counts.
    #[prop(optional)]
    digits: bool,
    /// For a field without a visible `<label for>`.
    #[prop(optional, into)]
    label: Option<String>,
) -> impl IntoView {
    let c = ctx();
    let today = move || match c.status.get_untracked() {
        Some(Ok(s)) => Some(s.today),
        _ => None,
    };
    let start_day = move || match c.status.get_untracked() {
        Some(Ok(s)) => s.period_start_day.clamp(1, domain::MAX_PERIOD_START),
        _ => 1,
    };
    let open = RwSignal::new(false);
    // The period shown, by the Jalali month it ends in `(year, month)`.
    let shown = RwSignal::new((1405, 1u8));
    let root = NodeRef::<leptos::html::Span>::new();
    let show = move || {
        if !open.get_untracked() {
            let at = parse_jalali(&value.get_untracked()).or_else(today);
            if let Some(d) = at {
                let sd = start_day();
                let (y, m) = d.period(sd);
                shown.set((y, m));
            }
        }
        open.set(true);
    };
    let toggle = move |_: leptos::ev::MouseEvent| show();
    on_outside_press(root, move || open.get_untracked(), move || open.set(false));
    let pick = move |d: Date| {
        value.set(fa(&jalali_path(d.jalali())));
        open.set(false);
    };
    let step = move |by: i32| {
        shown.update(|(y, m)| {
            let n = *y * 12 + i32::from(*m) - 1 + by;
            *y = n.div_euclid(12);
            *m = (n.rem_euclid(12) + 1) as u8;
        });
    };
    let range = Memo::new(move |_| {
        let (y, m) = shown.get();
        domain::DateRange::period(y, m, start_day())
    });
    let month = move || {
        let Some(r) = range.get() else {
            return ().into_any();
        };
        let picked = parse_jalali(&value.get()).map(Date::jalali);
        let today = today();
        let Some(first) = r.days().next() else {
            return ().into_any();
        };
        let lead = week_col(first.weekday());
        let days = r
            .days()
            .map(move |date| day_button(date, picked, today, pick, start_day() > 1));
        view! {
            {(0..lead).map(|_| view! { <span></span> }).collect_view()}
            {days.collect_view()}
        }
        .into_any()
    };
    let title = Memo::new(move |_| {
        let (y, m) = shown.get();
        let Some(r) = range.get() else {
            return (String::new(), None);
        };
        if start_day() == 1 {
            (format!("{} {}", month_name(m), num(y)), None)
        } else {
            let label = domain::JalaliDate {
                year: y,
                month: m,
                day: 1,
            };
            (
                crate::format::period_title(label, r),
                Some(crate::format::range_text(r)),
            )
        }
    });
    let picker = NodeRef::<leptos::html::Div>::new();
    // At rest it reads as a day («شنبه ۱۱ مهر»); while it is being typed in, as the date itself.
    let typing = RwSignal::new(false);
    let shown_text = move || {
        let v = value.get();
        if digits || typing.get() {
            return v;
        }
        match parse_jalali(&v) {
            Some(d) => {
                let name = crate::format::weekday_day(d);
                let year = d.jalali().year;
                if today().is_none_or(|t| t.jalali().year == year) {
                    name
                } else {
                    format!("{name} {}", num(year))
                }
            }
            None => v,
        }
    };
    let input = NodeRef::<leptos::html::Input>::new();
    Effect::new(move |_| {
        let Some(el) = picker.get() else {
            return;
        };
        let el: &web_sys::HtmlElement = &el;
        let (Some(b), Some(w)) = (input.get_untracked(), web_sys::window()) else {
            return;
        };
        if el.show_popover().is_err() {
            let _ = el.remove_attribute("popover");
            return;
        }
        let rect = b.get_bounding_client_rect();
        let size = |v: Result<wasm_bindgen::JsValue, _>| v.ok().and_then(|v| v.as_f64());
        let view = (
            size(w.inner_width()).unwrap_or(1200.0),
            size(w.inner_height()).unwrap_or(800.0),
        );
        let rtl = w
            .get_computed_style(&b)
            .ok()
            .flatten()
            .and_then(|st| st.get_property_value("direction").ok())
            .is_none_or(|d| d != "ltr");
        let f = float_place(
            (rect.left(), rect.top(), rect.right(), rect.bottom()),
            (
                f64::from(el.offset_width()).max(280.0),
                f64::from(el.offset_height()).max(320.0),
            ),
            view,
            rtl,
        );
        let _ = el.set_attribute(
            "style",
            &format!(
                "inset: auto; top: {}px; left: {}px; max-height: {}px",
                f.top, f.left, f.max_h
            ),
        );
    });
    view! {
        <span class="datef" node_ref=root
            on:keydown=move |e| if e.key() == "Escape" && open.get_untracked() { e.stop_propagation(); open.set(false); }>
            <input node_ref=input id=id class="input" class:ltr=move || digits || typing.get() aria-label=label type="text" inputmode="numeric"
                autocomplete="off" placeholder=placeholder aria-haspopup="dialog" aria-expanded=move || open.get().to_string()
                prop:value=shown_text on:input=move |e| value.set(event_target_value(&e))
                on:focus=move |_| typing.set(true) on:blur=move |_| typing.set(false)
                on:click=move |e| if !open.get_untracked() { toggle(e) }
                on:keydown=move |e| match e.key().as_str() {
                    "ArrowDown" if !open.get_untracked() => { e.prevent_default(); show(); }
                    "Enter" | "Tab" => open.set(false),
                    _ => {}
                }/>
            <Show when=move || open.get()>
                <div node_ref=picker popover="manual" class="picker glass" role="dialog" aria-label=text::calendar::TITLE>
                    <div class="picker-head">
                        <button class="tbb" type="button" aria-label=move || if start_day() == 1 { text::calendar::nav::PREVIOUS } else { words::PREVIOUS_PERIOD } on:click=move |_| step(-1)><Icon d=ICON_PREV/></button>
                        <span class="picker-title">
                            <span>{move || title.get().0}</span>
                            {move || title.get().1.map(|s| view! { <span class="picker-sub">{s}</span> })}
                        </span>
                        <button class="tbb" type="button" aria-label=move || if start_day() == 1 { text::calendar::nav::NEXT } else { words::NEXT_PERIOD } on:click=move |_| step(1)><Icon d=ICON_NEXT/></button>
                    </div>
                    <div class="picker-grid">
                        {WEEK_HEADER.iter().map(|w| view! { <span class="picker-wd" title=*w>{w.chars().next().map(String::from)}</span> }).collect_view()}
                        {month}
                    </div>
                    {move || today().map(|t| view! {
                        <button class="btn picker-today" type="button" on:click=move |_| pick(t)>{text::calendar::nav::TODAY}</button>
                    })}
                </div>
            </Show>
        </span>
    }
}

fn day_button(
    date: Date,
    picked: Option<JalaliDate>,
    today: Option<Date>,
    pick: impl Fn(Date) + Copy + 'static,
    show_month: bool,
) -> impl IntoView {
    let j = date.jalali();
    let holiday = domain::holidays::name(date);
    let mut cls = String::from("picker-day");
    if matches!(date.weekday(), Weekday::Thursday | Weekday::Friday) {
        cls.push_str(" off");
    }
    if holiday.is_some() {
        cls.push_str(" holiday");
    }
    if today == Some(date) {
        cls.push_str(" today");
    }
    let is_picked = picked == Some(j);
    if is_picked {
        cls.push_str(" sel");
    }
    let label = if show_month && j.day == 1 {
        format!("{} {}", num(j.day), month_name(j.month))
    } else {
        num(j.day)
    };
    view! {
        <button type="button" class=cls title=holiday aria-pressed=is_picked.to_string()
            on:click=move |_| pick(date)>{label}</button>
    }
}

#[cfg(test)]
mod tests {
    use super::{Float, clock_text, float_place, next_match, step};

    fn labels(l: &[&str]) -> Vec<String> {
        l.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_floating_list_opens_below_its_button_from_the_reading_edge() {
        // Right to left: the list's right edge meets the button's.
        let f = float_place(
            (100.0, 200.0, 260.0, 232.0),
            (180.0, 150.0),
            (1000.0, 800.0),
            true,
        );
        assert_eq!(
            f,
            Float {
                left: 80.0,
                top: 237.0,
                up: false,
                max_h: 288.0
            }
        );
        // Left to right: the left edges meet.
        let f = float_place(
            (100.0, 200.0, 260.0, 232.0),
            (180.0, 150.0),
            (1000.0, 800.0),
            false,
        );
        assert_eq!(f.left, 100.0);
    }

    #[test]
    fn a_floating_list_flips_above_near_the_windows_foot() {
        let f = float_place(
            (100.0, 700.0, 260.0, 732.0),
            (180.0, 150.0),
            (1000.0, 800.0),
            true,
        );
        assert_eq!(
            f,
            Float {
                left: 80.0,
                top: 545.0,
                up: true,
                max_h: 288.0
            }
        );
    }

    #[test]
    fn a_floating_list_too_tall_for_either_side_takes_the_roomier_one_and_scrolls() {
        // 135 below, 107 above: below, cut to what fits.
        let f = float_place(
            (100.0, 120.0, 260.0, 152.0),
            (180.0, 250.0),
            (1000.0, 300.0),
            true,
        );
        assert_eq!(
            f,
            Float {
                left: 80.0,
                top: 157.0,
                up: false,
                max_h: 135.0
            }
        );
        // 55 below, 187 above: above, its top on the margin.
        let f = float_place(
            (100.0, 200.0, 260.0, 232.0),
            (180.0, 250.0),
            (1000.0, 300.0),
            true,
        );
        assert_eq!(
            f,
            Float {
                left: 80.0,
                top: 8.0,
                up: true,
                max_h: 187.0
            }
        );
    }

    #[test]
    fn a_floating_list_stays_inside_the_window_sideways() {
        let f = float_place(
            (40.0, 200.0, 150.0, 232.0),
            (200.0, 100.0),
            (1000.0, 800.0),
            true,
        );
        assert_eq!(f.left, 8.0);
        let f = float_place(
            (900.0, 200.0, 960.0, 232.0),
            (200.0, 100.0),
            (1000.0, 800.0),
            false,
        );
        assert_eq!(f.left, 792.0);
    }

    #[test]
    fn a_typed_letter_finds_the_next_word_that_begins_with_it() {
        let l = labels(&["هر ۵ دقیقه", "هر ۱۰ دقیقه", "هر ۱۵ دقیقه", "خاموش"]);
        // Digits fold: ASCII finds Persian, and a word anywhere in the label counts.
        assert_eq!(next_match(&l, 0, "1"), Some(1));
        assert_eq!(next_match(&l, 1, "1"), Some(2));
        assert_eq!(next_match(&l, 2, "1"), Some(1));
        // A longer prefix stays on the current row while it fits, else moves.
        assert_eq!(next_match(&l, 1, "15"), Some(2));
        assert_eq!(next_match(&l, 0, "خا"), Some(3));
        assert_eq!(next_match(&l, 0, "zz"), None);
        assert_eq!(next_match(&l, 0, ""), None);
        assert_eq!(next_match(&[], 0, "a"), None);
    }

    #[test]
    fn arrows_stop_at_the_ends() {
        assert_eq!(step(0, 4, -1), 0);
        assert_eq!(step(3, 4, 1), 3);
        assert_eq!(step(1, 4, 1), 2);
        assert_eq!(step(0, 0, 1), 0);
    }

    #[test]
    fn the_colon_comes_by_itself() {
        let typing = |keys: &str| {
            let mut v = String::new();
            for c in keys.chars() {
                v.push(c);
                v = clock_text(&v, false);
            }
            v
        };
        assert_eq!(typing("0830"), "08:30");
        assert_eq!(typing("08"), "08:");
        assert_eq!(typing("1745"), "17:45");
        // An hour of one digit: nothing above ۲ begins one of two, nor ۲۴ and up.
        assert_eq!(typing("830"), "8:30");
        assert_eq!(typing("8"), "8:");
        assert_eq!(typing("245"), "2:45");
        assert_eq!(typing("1"), "1");
        // Typed by hand, the colon is kept; extra digits and other keys are dropped.
        assert_eq!(typing("8:5"), "8:5");
        assert_eq!(typing("08:300"), "08:30");
        assert_eq!(typing("0a8"), "08:");
        assert_eq!(typing("۰۸۳۰"), "۰۸:۳۰");
    }

    #[test]
    fn erasing_the_colon_keeps_it_erased() {
        assert_eq!(clock_text("08", true), "08");
        assert_eq!(clock_text("08:3", true), "08:3");
        assert_eq!(clock_text("0", true), "0");
        assert_eq!(clock_text("", true), "");
    }
}

/// An on/off switch: a glass tube whose color follows the bead across (`.sw`, ui/css/controls.css).
#[component]
pub fn Switch(
    #[prop(into)] on: Signal<bool>,
    label: &'static str,
    #[prop(into)] set: Callback<bool>,
    #[prop(into, optional)] disabled: Signal<bool>,
) -> impl IntoView {
    view! {
        <button class="sw" type="button" role="switch" aria-label=label
            aria-checked=move || on.get().to_string()
            disabled=move || disabled.get()
            on:click=move |_| set.run(!on.get_untracked())><span class="kn"></span></button>
    }
}

/// One row of a [`Select`].
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub value: String,
    pub label: String,
    /// A quieter second line: what choosing it means.
    pub hint: Option<String>,
}

impl Choice {
    pub fn new(value: impl ToString, label: impl Into<String>) -> Self {
        Choice {
            value: value.to_string(),
            label: label.into(),
            hint: None,
        }
    }

    pub fn hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }
}

/// Digits and case folded, so a typed `5` finds «۵ دقیقه» and `a` finds `A`.
fn fold(s: &str) -> String {
    latin(s).to_lowercase()
}

/// The row a typed prefix jumps to: the next label (after `from`, wrapping) in which a word begins
/// with it. One letter typed again moves on to the next match; a longer prefix keeps the current
/// row when it still fits.
fn next_match(labels: &[String], from: usize, typed: &str) -> Option<usize> {
    let want = fold(typed);
    if want.is_empty() || labels.is_empty() {
        return None;
    }
    let n = labels.len();
    let skip = usize::from(want.chars().count() == 1);
    (0..n).map(|k| (from + skip + k) % n).find(|&i| {
        fold(&labels[i])
            .split_whitespace()
            .any(|w| w.starts_with(&want))
    })
}

/// A slider: a tube of glass filled up to its bead (right to left).
#[component]
pub fn Slide(
    id: &'static str,
    label: &'static str,
    range: (u16, u16),
    #[prop(default = 1)] step: u16,
    value: RwSignal<u16>,
    /// What a screen reader says of the value.
    #[prop(into)]
    say: Callback<u16, String>,
    #[prop(into)] on_input: Callback<u16>,
    #[prop(into, optional)] disabled: Signal<bool>,
) -> impl IntoView {
    let (lo, hi) = range;
    let at =
        move || f64::from(value.get().saturating_sub(lo)) / f64::from((hi - lo).max(1)) * 100.0;
    view! {
        <input id=id type="range" class="range" min=lo max=hi step=step aria-label=label
            aria-valuetext=move || say.run(value.get()) style=move || format!("--at: {:.1}%", at())
            prop:value=move || value.get().to_string() disabled=move || disabled.get()
            on:input=move |e| {
                if let Ok(v) = event_target_value(&e).parse::<u16>() {
                    value.set(v);
                    on_input.run(v);
                }
            }/>
    }
}

/// A row `by` steps from `at`, stopping at the ends (a menu doesn't wrap).
fn step(at: usize, len: usize, by: i32) -> usize {
    let last = len.saturating_sub(1) as i32;
    (at as i32 + by).clamp(0, last) as usize
}

/// Where a [`Select`]'s list goes when it floats in the top layer, in window pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Float {
    pub left: f64,
    pub top: f64,
    /// Above the button (it grows from its foot).
    pub up: bool,
    /// The list scrolls past this height.
    pub max_h: f64,
}

/// Places a list of `size` (width, height) by its button (`left, top, right, bottom`) in a window
/// of `view`: below it, or above when only there it fits, else on the roomier side, cut to fit;
/// sideways from the reading edge (`rtl`: right edges meet), kept inside the window.
pub fn float_place(
    button: (f64, f64, f64, f64),
    size: (f64, f64),
    view: (f64, f64),
    rtl: bool,
) -> Float {
    const GAP: f64 = 5.0;
    const PAD: f64 = 8.0;
    const MAX_H: f64 = 288.0;
    let ((l, t, r, b), (w, h), (vw, vh)) = (button, size, view);
    let below = (vh - PAD - (b + GAP)).max(0.0);
    let above = (t - GAP - PAD).max(0.0);
    let up = h > below && (h <= above || above > below);
    let max_h = (if up { above } else { below }).min(MAX_H);
    let top = if up { t - GAP - h.min(max_h) } else { b + GAP };
    let left = if rtl { r - w } else { l };
    let left = left.min(vw - PAD - w).max(PAD);
    Float {
        left,
        top,
        up,
        max_h,
    }
}

/// Keeps the row `opt` in view inside its list `list` (both by id).
fn reveal(list: &str, opt: &str) {
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let (Some(l), Some(o)) = (doc.get_element_by_id(list), doc.get_element_by_id(opt)) else {
        return;
    };
    let (Ok(l), Ok(o)) = (
        l.dyn_into::<web_sys::HtmlElement>(),
        o.dyn_into::<web_sys::HtmlElement>(),
    ) else {
        return;
    };
    let (top, bottom) = (o.offset_top(), o.offset_top() + o.offset_height());
    if top < l.scroll_top() {
        l.set_scroll_top(top - 5);
    } else if bottom > l.scroll_top() + l.client_height() {
        l.set_scroll_top(bottom - l.client_height() + 5);
    }
}

/// The app's drop-down: a pop-up button (the current choice and a chevron) that opens a list of
/// mutually exclusive choices, each with an optional hint. Focus stays on the button, so arrows,
/// Home/End, Enter/Space, a typed letter, Esc and Tab all work from it; a press outside closes it.
/// It opens below the button, or above when there is no room, and scrolls when the list is long.
#[component]
pub fn Select(
    #[prop(into)] id: String,
    /// What it chooses, for screen readers (the visible label is the row it sits in).
    #[prop(into)]
    label: String,
    #[prop(into)] options: Signal<Vec<Choice>>,
    #[prop(into)] value: Signal<String>,
    #[prop(into)] on_change: Callback<String>,
    /// The button's width (any CSS length); default 160px.
    #[prop(optional)]
    width: Option<&'static str>,
    /// As wide as its row.
    #[prop(optional)]
    block: bool,
    /// A pull-down button (HIG): this stays as the button's label, no row is marked, and choosing
    /// one runs its action (`on_change` gets the row's value).
    #[prop(optional)]
    menu: Option<&'static str>,
    /// With `menu`: an icon stands for the label, which is then read out only.
    #[prop(optional)]
    icon: Option<&'static str>,
    /// Called with a row's value as it is highlighted (a live preview), and with the current value
    /// again when the list closes without a choice.
    #[prop(optional)]
    on_preview: Option<Callback<String>>,
    #[prop(into, optional)] disabled: Signal<bool>,
) -> impl IntoView {
    let open = RwSignal::new(false);
    // The list easing out; it is removed when the short exit has played.
    let leaving = RwSignal::new(false);
    let up = RwSignal::new(false);
    let active = RwSignal::new(0usize);
    let typed = StoredValue::new((String::new(), 0.0f64));
    let first = StoredValue::new(true);
    // A row was chosen, so closing must not put a preview back.
    let keep = StoredValue::new(false);
    let pull = menu.is_some();
    let root = NodeRef::<leptos::html::Span>::new();
    let list = NodeRef::<leptos::html::Div>::new();
    // The list floats in the top layer (a popover), placed by its button, so no scrolling panel
    // around it (the calendar's day panel) can cut it off. False in a webview without popovers:
    // there it hangs under the button, where CSS puts it.
    let floating = RwSignal::new(false);
    let id = StoredValue::new(id);
    let label = StoredValue::new(label);
    let list_id = move || format!("{}-list", id.get_value());
    let opt_id = move |i: usize| format!("{}-o{i}", id.get_value());

    let selected = move || {
        options
            .with(|o| o.iter().position(|c| c.value == value.get_untracked()))
            .unwrap_or(0)
    };
    let preview_row = move |i: usize| {
        if let (Some(p), Some(v)) = (
            on_preview,
            options.with(|o| o.get(i).map(|c| c.value.clone())),
        ) {
            p.run(v);
        }
    };
    let close = move || {
        if !open.get_untracked() || leaving.get_untracked() {
            return;
        }
        if let Some(p) = on_preview
            && !keep.get_value()
        {
            p.run(value.get_untracked());
        }
        keep.set_value(false);
        leaving.set(true);
        set_timeout(
            move || {
                open.set(false);
                leaving.set(false);
            },
            std::time::Duration::from_millis(120),
        );
    };
    let open_list = move || {
        let n = options.with(Vec::len);
        if disabled.get_untracked() || n == 0 || open.get_untracked() {
            return;
        }
        active.set(selected());
        // Above the button when the list would run off the window's foot.
        let flip = root
            .get_untracked()
            .zip(web_sys::window())
            .is_some_and(|(r, w)| {
                let rect = r.get_bounding_client_rect();
                let h = w
                    .inner_height()
                    .ok()
                    .and_then(|v| v.as_f64())
                    .unwrap_or(800.0);
                let want = (n as f64 * 40.0).min(288.0) + 16.0;
                rect.bottom() + want > h && rect.top() > want
            });
        up.set(flip);
        leaving.set(false);
        open.set(true);
        let at = selected();
        request_animation_frame(move || reveal(&list_id(), &opt_id(at)));
    };
    let choose = move |i: usize| {
        keep.set_value(true);
        if let Some(v) = options.with(|o| o.get(i).map(|c| c.value.clone()))
            && v != value.get_untracked()
        {
            on_change.run(v);
        }
        close();
    };
    let go = move |i: usize| {
        active.set(i);
        preview_row(i);
        reveal(&list_id(), &opt_id(i));
    };
    on_outside_press(root, move || open.get_untracked(), close);

    // Shown, the list goes to the top layer and is placed by its button (`float_place`).
    Effect::new(move |_| {
        let Some(el) = list.get() else {
            return;
        };
        let el: &web_sys::HtmlElement = &el;
        let (Some(r), Some(w)) = (root.get_untracked(), web_sys::window()) else {
            return;
        };
        if el.show_popover().is_err() {
            let _ = el.remove_attribute("popover");
            floating.set(false);
            return;
        }
        floating.set(true);
        let rect = r.get_bounding_client_rect();
        let size = |v: Result<wasm_bindgen::JsValue, _>| v.ok().and_then(|v| v.as_f64());
        let view = (
            size(w.inner_width()).unwrap_or(1200.0),
            size(w.inner_height()).unwrap_or(800.0),
        );
        let rtl = w
            .get_computed_style(&r)
            .ok()
            .flatten()
            .and_then(|st| st.get_property_value("direction").ok())
            .is_none_or(|d| d != "ltr");
        // As wide as the button at least; measured once the width holds (layout size, not the
        // entrance's scale).
        let _ = el.set_attribute("style", &format!("min-width: {}px", rect.width()));
        let f = float_place(
            (rect.left(), rect.top(), rect.right(), rect.bottom()),
            (f64::from(el.offset_width()), f64::from(el.offset_height())),
            view,
            // An icon at a row's end: its list opens back over the row.
            rtl && icon.is_none(),
        );
        up.set(f.up);
        let _ = el.set_attribute(
            "style",
            &format!(
                "min-width: {}px; inset: auto; top: {}px; left: {}px; max-height: {}px",
                rect.width(),
                f.top,
                f.left,
                f.max_h
            ),
        );
        let at = active.get_untracked();
        reveal(&list_id(), &opt_id(at));
    });
    // A floating list doesn't follow its button: the page scrolling under it, or the window
    // changing size, closes it (a scroll inside the list doesn't).
    {
        let on_move = wasm_bindgen::closure::Closure::<dyn Fn(web_sys::Event)>::new(
            move |e: web_sys::Event| {
                if !open.get_untracked() || !floating.get_untracked() {
                    return;
                }
                let inside = list.get_untracked().is_some_and(|l| {
                    let node = e.target().and_then(|t| t.dyn_into::<web_sys::Node>().ok());
                    l.contains(node.as_ref())
                });
                if !inside {
                    close();
                }
            },
        );
        if let Some(w) = web_sys::window() {
            let f = on_move.as_ref().unchecked_ref();
            let _ = w.add_event_listener_with_callback_and_bool("scroll", f, true);
            let _ = w.add_event_listener_with_callback("resize", f);
        }
        let on_move = StoredValue::new_local(Some(on_move));
        on_cleanup(move || {
            on_move.try_update_value(|f| {
                if let (Some(w), Some(f)) = (web_sys::window(), f.take()) {
                    let f = f.as_ref().unchecked_ref();
                    let _ = w.remove_event_listener_with_callback_and_bool("scroll", f, true);
                    let _ = w.remove_event_listener_with_callback("resize", f);
                }
            });
        });
    }

    let on_key = move |e: web_sys::KeyboardEvent| {
        if disabled.get_untracked() {
            return;
        }
        let shown = open.get_untracked() && !leaving.get_untracked();
        let n = options.with(Vec::len);
        match e.key().as_str() {
            "ArrowDown" | "ArrowUp" => {
                e.prevent_default();
                let by = if e.key() == "ArrowDown" { 1 } else { -1 };
                if shown {
                    go(step(active.get_untracked(), n, by));
                } else {
                    open_list();
                }
            }
            "Home" | "End" if shown => {
                e.prevent_default();
                go(if e.key() == "Home" {
                    0
                } else {
                    n.saturating_sub(1)
                });
            }
            "Enter" => {
                e.prevent_default();
                if shown {
                    choose(active.get_untracked());
                } else {
                    open_list();
                }
            }
            // Space acts when it is let go (a button's own click would come from keyup).
            " " => e.prevent_default(),
            "Escape" if open.get_untracked() => {
                e.prevent_default();
                e.stop_propagation();
                close();
            }
            "Tab" => close(),
            k if k.chars().count() == 1 && !(e.ctrl_key() || e.meta_key() || e.alt_key()) => {
                let now = js_sys::Date::now();
                let (mut buf, at) = typed.get_value();
                if now - at > 700.0 {
                    buf.clear();
                }
                buf.push_str(k);
                typed.set_value((buf.clone(), now));
                let labels: Vec<String> =
                    options.with(|o| o.iter().map(|c| c.label.clone()).collect());
                let from = if shown {
                    active.get_untracked()
                } else {
                    selected()
                };
                if let Some(i) = next_match(&labels, from, &buf) {
                    if shown { go(i) } else { choose(i) }
                }
            }
            _ => {}
        }
    };
    let on_key_up = move |e: web_sys::KeyboardEvent| {
        if e.key() == " " && !disabled.get_untracked() {
            e.prevent_default();
            if open.get_untracked() && !leaving.get_untracked() {
                choose(active.get_untracked());
            } else {
                open_list();
            }
        }
    };
    let toggle = move |_| {
        if open.get_untracked() {
            close()
        } else {
            open_list()
        }
    };

    let shown_value = move || {
        let swap = !first.get_value();
        first.set_value(false);
        if let Some(label) = menu {
            if let Some(d) = icon {
                return view! { <crate::app::Icon d=d/> }.into_any();
            }
            return view! { <span class="sel-val">{label}</span> }.into_any();
        }
        let text = options
            .with(|o| {
                o.iter()
                    .find(|c| c.value == value.get())
                    .map(|c| c.label.clone())
            })
            .unwrap_or_else(|| "—".into());
        view! { <span class="sel-val" class:swap=swap>{text}</span> }.into_any()
    };
    let rows = move || {
        options
            .get()
            .into_iter()
            .enumerate()
            .map(|(i, c)| {
                let v = c.value.clone();
                view! {
                    <div id=opt_id(i) class="sel-opt" role=if pull { "menuitem" } else { "option" } style=format!("--i: {i}")
                        class:act=move || active.get() == i
                        aria-selected=move || (!pull).then(|| (value.get() == v).to_string())
                        on:mousemove=move |_| if active.get_untracked() != i {
                            active.set(i);
                            preview_row(i);
                        }
                        on:click=move |_| choose(i)>
                        <svg class="sel-ck" viewBox="0 0 24 24" aria-hidden="true">
                            <path pathLength="20" d="M5 12.5l4.5 4.5L19 7.5"></path>
                        </svg>
                        <span class="sel-txt">
                            <span class="sel-l">{c.label}</span>
                            {c.hint.map(|h| view! { <span class="sel-h">{h}</span> })}
                        </span>
                    </div>
                }
            })
            .collect_view()
    };
    view! {
        <span class="sel" node_ref=root class:open=move || open.get() && !leaving.get() class:block=block
            style=width.map(|w| format!("--sel-w: {w}"))>
            <button id=id.get_value() class=if icon.is_some() { "ibtn plain sel-dots" } else if pull { "btn sel-menu" } else { "input sel-btn" } type="button"
                role=if pull { "button" } else { "combobox" }
                aria-haspopup=if pull { "menu" } else { "listbox" } aria-label=label.get_value()
                aria-expanded=move || open.get().to_string()
                aria-controls=list_id()
                aria-activedescendant=move || open.get().then(|| opt_id(active.get()))
                disabled=move || disabled.get()
                on:click=toggle on:keydown=on_key on:keyup=on_key_up>
                {shown_value}
                {icon.is_none().then(|| view! {
                    <svg class="ico sel-chev" viewBox="0 0 24 24" aria-hidden="true">
                        <path d="M6 9.5l6 5.5 6-5.5"></path>
                    </svg>
                })}
            </button>
            <Show when=move || open.get()>
                <div id=list_id() node_ref=list popover="manual" class="sel-list glass" class:up=move || up.get()
                    class:leaving=move || leaving.get()
                    class:pull=pull role=if pull { "menu" } else { "listbox" } aria-label=label.get_value()
                    on:mousedown=|e| e.prevent_default()>
                    {rows}
                </div>
            </Show>
        </span>
    }
}
