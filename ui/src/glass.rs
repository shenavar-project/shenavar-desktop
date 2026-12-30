//! What the glass needs around it: the page's ground (`Sea`), the filters that bend it at a pane's
//! edge (`Lens`), and the app's mark drawn in layers (`Logo`). The panes themselves are
//! plain CSS (`ui/css/glass.css`).

use std::f64::consts::PI;
use std::fmt::Write;

use leptos::prelude::*;

/// The panes' glass, tried on a week of days: the real pane at the amount set, which goes where the pointer is
/// (Settings' look, the slides). It says the amount it is at.
#[component]
pub fn GlassTry(#[prop(into)] amount: Signal<u16>) -> impl IntoView {
    use wasm_bindgen::JsCast;
    const DAYS: [(&str, u32); 7] = [
        ("", 11),
        ("f-tele", 12),
        ("f-bad", 13),
        ("", 14),
        ("f-leave", 15),
        ("f-off", 16),
        ("f-off", 17),
    ];
    // How far the pane is from the middle, in pixels.
    let at = RwSignal::new(0.0);
    let follow = move |e: leptos::ev::PointerEvent| {
        let Some(el) = e
            .current_target()
            .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
        else {
            return;
        };
        let r = el.get_bounding_client_rect();
        // Half of the pane, and the room it keeps to the ends.
        let most = (r.width() / 2.0 - 78.0).max(0.0);
        at.set((f64::from(e.client_x()) - r.left() - r.width() / 2.0).clamp(-most, most));
    };
    view! {
        <div class="glass-try" aria-hidden="true" on:pointermove=follow>
            <div class="try-days">
                {DAYS.into_iter().map(|(fill, day)| view! {
                    <i class=fill><b>{crate::format::num(day)}</b><span></span></i>
                }).collect_view()}
            </div>
            <div class="try-pane" style=move || format!("transform: translateX({:.0}px)", at.get())>
                <span class="glass">{move || text::settings::look::percent(crate::format::num(amount.get()))}</span>
            </div>
        </div>
    }
}

/// One wave: its height on the page, how far it rises, its length, where it starts.
type Wave = (f64, f64, f64, f64);

/// The crest from `x = 0` to `w`.
fn crest(w: f64, (y, rise, len, phase): Wave) -> String {
    let at = |x: f64| y + rise * (x / len * 2.0 * PI + phase).sin();
    let mut d = String::new();
    let mut x = 0.0;
    while x < w {
        let _ = write!(d, "{}{x:.1} {:.1}", if x == 0.0 { 'M' } else { 'L' }, at(x));
        x += len / 16.0;
    }
    let _ = write!(d, "L{w:.1} {:.1}", at(w));
    d
}

/// Water in the page's own gray: each wave is lit on its crest and fades below it. Written as text:
/// Leptos wraps a gradient's `<stop>`s in `<g>`, and a gradient without stops of its own paints nothing.
fn water(name: &str, w: f64, waves: &[Wave]) -> String {
    let mut out = String::new();
    for (k, &wave) in waves.iter().enumerate() {
        let (y, rise, ..) = wave;
        let line = crest(w, wave);
        let (top, foot) = (y - rise, y + rise + 150.0);
        let _ = write!(
            out,
            r#"<defs><linearGradient id="sea-{name}-{k}" gradientUnits="userSpaceOnUse" x1="0" x2="0" y1="{top:.1}" y2="{foot:.1}"><stop offset="0"/><stop offset="1"/></linearGradient></defs><path d="{line}V{foot:.1}H0Z" fill="url(#sea-{name}-{k})"/><path class="crest" d="{line}"/>"#
        );
    }
    out
}

/// The page's ground, the same behind every screen: a plain color, or what the skin draws there.
/// `waves` is the first run's, where the app says its name: behind every page they were a pattern under
/// the words, and painted again under each pane of glass (taken out 1405/10/08).
#[component]
pub fn Sea(#[prop(optional)] waves: bool) -> impl IntoView {
    view! {
        <div class="sea" aria-hidden="true">
            {waves.then(|| view! {
                <svg class="sea-top" viewBox="0 0 1240 420" preserveAspectRatio="xMidYMin slice"
                    inner_html=water("top", 1240.0, &[(34.0, 20.0, 700.0, 5.834)])></svg>
                <svg class="sea-foot" viewBox="0 0 1240 420" preserveAspectRatio="xMidYMax slice"
                    inner_html=water("foot", 1240.0, &[(364.0, 15.0, 700.0, 0.2)])></svg>
            })}
        </div>
    }
}

/// The filters `ui/css/glass.css` names (`#lens-…`), made by `scripts/make-glass-lens.py`.
#[component]
pub fn Lens() -> impl IntoView {
    view! {
        <svg aria-hidden="true" width="0" height="0" style="position: absolute" inner_html=include_str!("lens.svg")></svg>
    }
}

/// The app's mark in layers: colored glass, two sheets of water, and the clock floating on them.
#[component]
pub fn Logo(#[prop(default = 26)] size: u16) -> impl IntoView {
    const SHEET: &str = "q1.625-1.9 3.25 0t3.25 0t3.25 0t3.25 0t3.25 0t3.25 0t3.25 0t3.25 0t3.25 0t3.25 0t3.25 0t3.25 0V28H-6.5z";
    view! {
        <span class="ig logo" aria-hidden="true" style=format!("--ic: var(--w1); --iz: {size}px; border-radius: {}px", size / 4)>
            <svg viewBox="0 0 26 26" width=size.to_string() height=size.to_string()>
                <path class="logo-w1" d=format!("M-6.5 17.6{SHEET}") fill="#fff" fill-opacity=".16"></path>
                <path class="logo-w2" d=format!("M-6.5 20.4{SHEET}") fill="#fff" fill-opacity=".24"></path>
                <g class="logo-float">
                    <circle cx="13" cy="10.5" r="5.6" fill="#fff" fill-opacity=".24" stroke="#fff" stroke-width="2"></circle>
                    <path class="logo-hands" d="M13 7.5v3l2 1" fill="none" stroke="#fff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"></path>
                </g>
                <path d="M6 20q2.3-2 4.6 0t4.6 0t4.6 0" fill="none" stroke="#fff" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round"></path>
            </svg>
        </span>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_crest_runs_the_whole_width() {
        let d = crest(238.0, (300.0, 15.0, 430.0, 0.6));
        assert!(d.starts_with("M0.0 308.5"), "{d}");
        assert!(d.contains("L238.0 "), "{d}");
    }
}
