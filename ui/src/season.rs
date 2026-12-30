//! The winter skin's snow, the fall skin's leaves and the Xmas skin's snow, lights and sparkles
//! (asked 1405/08/27), and the chrome hearts of «کروم هارتز» (1405/09/11, the sparkles' layer
//! with its spans drawn as hearts): decorative layers behind the page that move on their own.
//! They are always in the tree, and `ui/style.css` shows each only for its own skin
//! (`data-skin="winter"` / `"fall"` / `"xmas"` / `"sparkle"` / `"chromehearts"`), so the skin
//! list's live preview and the cross-fade need no signal, and a hidden layer (`display: none`)
//! costs no animation. Settings' «پس‌زمینه‌ی متحرک» switch (`data-motion="off"`) stops them all
//! where they are.
//!
//! The pieces are placed here and moved by CSS: each `<i>` carries its own numbers as custom
//! properties (column, size, speed, phase, sway), so no script runs per frame. The generator is
//! deterministic (a small xorshift), so every start looks the same and nothing needs a random crate.

use leptos::prelude::*;

/// Flakes and leaves on screen at once. Few and slow: it is a backdrop, not a feature.
const FLAKES: usize = 22;
const LEAVES: usize = 15;
/// Leaf shapes and colors `ui/style.css` draws (`.lf-a`/`.lf-b`, `.c1`…`.c5`).
const LEAF_SHAPES: u32 = 2;
const LEAF_COLORS: u32 = 5;

/// The skins that have moving things (`.sfx` layers in `ui/style.css`): the switch in Settings
/// only shows while one of them is chosen. «کروم هارتز» reuses the sparkles' layer as chrome hearts.
pub const MOVING_SKINS: [&str; 5] = ["fall", "winter", "xmas", "sparkle", "chromehearts"];

pub fn skin_moves(skin: &str) -> bool {
    MOVING_SKINS.contains(&skin)
}

/// The saved «پس‌زمینه‌ی متحرک» choice: on unless it was switched off.
pub fn motion_from(stored: Option<&str>) -> bool {
    stored != Some("off")
}

/// Xmas lights hang in swags across the top of the window: `SWAGS` of them, `BULBS` along each
/// (as a share of the swag's width), sagging `SAG` px at the middle from a wire at `WIRE_Y` px.
const SWAGS: usize = 8;
const BULBS: [f32; 3] = [0.18, 0.5, 0.82];
const SAG: f32 = 9.0;
const WIRE_Y: f32 = 2.0;
const BULB_COLORS: [&str; 4] = ["#ff4b3e", "#3ddc84", "#ffd23f", "#4aa8ff"];
/// Sparkles that twinkle where they are (the Xmas gold ones, «پینک اسپارکل»'s pink stars and
/// «کروم هارتز»' chrome hearts; each skin sizes them in `ui/style.css`).
const STARS: usize = 24;

/// xorshift32: deterministic, and enough for scattering a few dozen pieces.
struct Rng(u32);

impl Rng {
    fn new(seed: u32) -> Self {
        Self(seed.max(1))
    }

    fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }

    /// A number in `[0, 1)`.
    fn unit(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 / (1u32 << 24) as f32
    }

    fn range(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.unit()
    }
}

/// One piece's numbers, as the custom properties its CSS reads.
#[derive(Debug, Clone, PartialEq)]
struct Piece {
    /// Column in percent of the window's width.
    x: f32,
    /// Size in px.
    size: f32,
    /// Seconds for one fall.
    fall: f32,
    /// A negative delay, so it starts part-way down instead of all at the top.
    phase: f32,
    /// How far it sways, px each side.
    sway: f32,
    /// Seconds for one sway.
    sway_t: f32,
    /// Opacity.
    alpha: f32,
    /// Where it rests when motion is reduced, in percent of the window's height.
    rest: f32,
    /// Leaves only: seconds for one tumble, and its starting angle in degrees.
    tumble: f32,
    angle: f32,
    /// Leaves only: which shape and color.
    shape: u32,
    color: u32,
}

impl Piece {
    fn style(&self) -> String {
        format!(
            "--x:{:.1}%;--s:{:.1}px;--d:{:.1}s;--l:-{:.1}s;--sw:{:.0}px;--st:{:.1}s;--o:{:.2};--p:{:.0};--tt:{:.1}s;--a:{:.0}deg",
            self.x,
            self.size,
            self.fall,
            self.phase,
            self.sway,
            self.sway_t,
            self.alpha,
            self.rest,
            self.tumble,
            self.angle
        )
    }

    fn class(&self, leaf: bool) -> String {
        if leaf {
            let shape = if self.shape == 0 { "lf-a" } else { "lf-b" };
            format!("{shape} c{}", self.color + 1)
        } else {
            String::new()
        }
    }
}

/// Spreads `n` pieces over the width (one per slot, jittered inside it) so they never bunch.
/// Bigger snow falls faster and is brighter (it is nearer); leaves drift slower and sway wider.
fn pieces(n: usize, leaf: bool, seed: u32) -> Vec<Piece> {
    let mut rng = Rng::new(seed);
    (0..n)
        .map(|i| {
            let x = (i as f32 + rng.range(0.1, 0.9)) / n as f32 * 100.0;
            let (size, fall) = if leaf {
                let size = rng.range(16.0, 30.0);
                (size, rng.range(15.0, 30.0))
            } else {
                let size = rng.range(2.5, 7.0);
                // Larger = nearer = faster: 7px about 10 s, 2.5px about 24 s.
                (size, 26.0 - size * 2.2 + rng.range(-2.0, 3.0))
            };
            let alpha = if leaf {
                rng.range(0.5, 0.85)
            } else {
                0.45 + (size - 2.5) / 4.5 * 0.45
            };
            Piece {
                x,
                size,
                fall,
                phase: rng.range(0.0, fall),
                sway: if leaf {
                    rng.range(30.0, 90.0)
                } else {
                    rng.range(8.0, 26.0)
                },
                sway_t: if leaf {
                    rng.range(2.6, 5.0)
                } else {
                    rng.range(3.5, 7.0)
                },
                alpha,
                rest: rng.range(2.0, 98.0),
                tumble: rng.range(2.2, 4.2),
                angle: rng.range(-60.0, 60.0),
                shape: rng.next_u32() % LEAF_SHAPES,
                color: rng.next_u32() % LEAF_COLORS,
            }
        })
        .collect()
}

/// One bulb of the Xmas lights.
#[derive(Debug, Clone, PartialEq)]
struct Bulb {
    /// Percent of the window's width.
    x: f32,
    /// px below the top, on the wire's sag at that x.
    y: f32,
    color: &'static str,
    /// Seconds for one flicker, and a negative delay so the bulbs aren't in step.
    twinkle: f32,
    phase: f32,
}

fn bulbs() -> Vec<Bulb> {
    let mut rng = Rng::new(0x1c0_1405);
    let mut out = Vec::with_capacity(SWAGS * BULBS.len());
    for s in 0..SWAGS {
        for (k, t) in BULBS.iter().enumerate() {
            out.push(Bulb {
                x: (s as f32 + t) / SWAGS as f32 * 100.0,
                // A quadratic swag: y = wire + 4·sag·t·(1 − t), lowest in the middle.
                y: WIRE_Y + 4.0 * SAG * t * (1.0 - t),
                color: BULB_COLORS[(s * BULBS.len() + k) % BULB_COLORS.len()],
                twinkle: rng.range(1.2, 2.8),
                phase: rng.range(0.0, 3.0),
            });
        }
    }
    out
}

/// The wire, as the same swags the bulbs hang on (the SVG is 100 wide, so x is in percent).
fn wire() -> String {
    let w = 100.0 / SWAGS as f32;
    let mut d = format!("M0 {WIRE_Y}");
    for s in 0..SWAGS {
        let end = (s + 1) as f32 * w;
        d += &format!(
            " Q{:.2} {:.1} {end:.2} {WIRE_Y}",
            end - w / 2.0,
            WIRE_Y + 2.0 * SAG
        );
    }
    d
}

/// A gold sparkle.
#[derive(Debug, Clone, PartialEq)]
struct Star {
    x: f32,
    y: f32,
    size: f32,
    twinkle: f32,
    phase: f32,
    /// «کروم هارتز» draws this one as a cross instead of a heart (`ui/style.css`); every other
    /// layer ignores the class (asked 1405/09/11).
    cross: bool,
}

fn stars() -> Vec<Star> {
    let mut rng = Rng::new(0x57a7_1405);
    (0..STARS)
        .map(|i| Star {
            x: (i as f32 + rng.range(0.15, 0.85)) / STARS as f32 * 100.0,
            // Below the lights and above the foot of the window.
            y: rng.range(12.0, 92.0),
            size: rng.range(9.0, 17.0),
            twinkle: rng.range(2.4, 5.0),
            phase: rng.range(0.0, 5.0),
            cross: i % 3 == 1,
        })
        .collect()
}

fn lights_layer() -> impl IntoView {
    let bulbs = bulbs()
        .into_iter()
        .map(|b| {
            let style = format!(
                "--x:{:.1}%;--y:{:.1}px;--c:{};--t:{:.1}s;--l:-{:.1}s",
                b.x, b.y, b.color, b.twinkle, b.phase
            );
            view! { <span style=style></span> }
        })
        .collect_view();
    view! {
        <svg viewBox="0 0 100 40" preserveAspectRatio="none"><path d=wire()/></svg>
        {bulbs}
    }
}

fn stars_layer() -> impl IntoView {
    stars()
        .into_iter()
        .map(|s| {
            let style = format!(
                "--x:{:.1}%;--y:{:.1}%;--s:{:.0}px;--t:{:.1}s;--l:-{:.1}s",
                s.x, s.y, s.size, s.twinkle, s.phase
            );
            view! { <span class=if s.cross { "cross" } else { "" } style=style></span> }
        })
        .collect_view()
}

fn layer(items: Vec<Piece>, leaf: bool) -> impl IntoView {
    items
        .into_iter()
        .map(|p| {
            // A flake falls and sways as one thing (`transform` and `translate`): with a box for each, the snow was
            // sixty layers, and half the frames a day's sheet lost as it opened (1405/10/08). A leaf turns too.
            let sway = leaf.then(|| view! { <b></b> });
            view! { <i class=p.class(leaf) style=p.style()>{sway}</i> }
        })
        .collect_view()
}

/// Sent on the window by `app::apply_skin` once `data-skin` has changed.
pub const SKIN_EVENT: &str = "shenavar-skin";

/// Whether a shown layer's pieces have stopped: motion is on, yet its first piece has no CSS
/// animation running. WebKit cancels a piece's animation when its layer is hidden
/// (`display: none`, another skin) and doesn't create it again when the layer shows, since the
/// piece's own `animation` never changed: winter → another skin → winter left the snow parked at
/// the top (the skin list's live preview does this on every hover). Seen in WebKitGTK 2.52.
fn stalled() -> bool {
    use wasm_bindgen::JsCast;
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
        return false;
    };
    let off = doc
        .document_element()
        .and_then(|r| r.get_attribute("data-motion"))
        .is_some_and(|m| m == "off");
    let paused = doc
        .document_element()
        .is_some_and(|r| r.class_list().contains("sfx-paused"));
    if off || paused || crate::motion::reduced() {
        return false;
    }
    let Ok(layers) = doc.query_selector_all(".sfx") else {
        return false;
    };
    (0..layers.length())
        .filter_map(|i| layers.item(i)?.dyn_into::<web_sys::HtmlElement>().ok())
        // A layer under another skin has no box.
        .filter(|l| l.client_height() > 0)
        .filter_map(|l| l.query_selector(":scope > i, :scope > span").ok().flatten())
        .any(|piece| {
            let running = js_sys::Reflect::get(&piece, &"getAnimations".into())
                .ok()
                .and_then(|f| f.dyn_into::<js_sys::Function>().ok())
                .and_then(|f| f.call0(&piece).ok())
                .map(|v| js_sys::Array::from(&v))
                .map(|a| {
                    a.iter().any(|anim| {
                        js_sys::Reflect::get(&anim, &"playState".into())
                            .ok()
                            .and_then(|s| s.as_string())
                            .is_some_and(|s| s == "running")
                    })
                });
            // No `getAnimations` (an old webview): nothing to tell, nothing to mend.
            running == Some(false)
        })
}

/// Starts every piece's animation again: `html.sfx-reset` takes their `animation-name` away
/// (`ui/style.css`), a style read makes WebKit see it, and taking the class off gives the names
/// back, which creates the animations anew. Building new elements would also do, but Leptos
/// patches a view of the same shape in place and keeps the old ones.
fn restart() {
    let Some(w) = web_sys::window() else {
        return;
    };
    let Some(doc) = w.document() else {
        return;
    };
    let Some(root) = doc.document_element() else {
        return;
    };
    let _ = root.class_list().add_1("sfx-reset");
    if let Ok(Some(piece)) = doc.query_selector(".sfx i, .sfx span")
        && let Ok(Some(style)) = w.get_computed_style(&piece)
    {
        let _ = style.get_property_value("animation-name");
    }
    let _ = root.class_list().remove_1("sfx-reset");
}

fn mend() {
    if stalled() {
        restart();
    }
}

/// Whether none of the window is on screen (minimized, or another desktop).
fn unseen() -> bool {
    web_sys::window()
        .and_then(|w| w.document())
        .is_some_and(|d| d.hidden())
}

/// `html.sfx-paused` (`ui/style.css`) holds every decorative animation where it is: nothing is
/// on screen while the window is hidden or another app has focus, and a backdrop that keeps the
/// CPU busy behind the user's other work is a bug, not a feature (asked 1405/09/11).
fn pause(paused: bool) {
    let Some(doc) = web_sys::window().and_then(|w| w.document()) else {
        return;
    };
    let Some(root) = doc.document_element() else {
        return;
    };
    let _ = if paused {
        root.class_list().add_1("sfx-paused")
    } else {
        root.class_list().remove_1("sfx-paused")
    };
}

/// The layers: snow (winter, Xmas), leaves (fall), and the Xmas lights and sparkles. Put it first
/// inside the window (`.win`), which `ui/style.css` isolates for these skins so the layers sit
/// behind the content and above the background.
///
/// Stopped pieces are started again (`mend`): checked a frame after each skin change, and
/// whenever the window gets focus or comes back into view.
#[component]
pub fn SeasonFx() -> impl IntoView {
    let on_skin = window_event_listener_untyped(SKIN_EVENT, move |_| {
        request_animation_frame(mend);
    });
    let on_focus = window_event_listener(leptos::ev::focus, move |_| {
        pause(false);
        // After the style pass that takes the pause off, so `mend` sees running animations.
        request_animation_frame(mend);
    });
    let on_blur = window_event_listener(leptos::ev::blur, move |_| pause(true));
    let on_shown = window_event_listener_untyped("visibilitychange", move |_| {
        pause(unseen());
        request_animation_frame(mend);
    });
    pause(unseen());
    on_cleanup(move || {
        on_skin.remove();
        on_focus.remove();
        on_blur.remove();
        on_shown.remove();
    });
    view! {
        <div class="sfx snow" aria-hidden="true">{layer(pieces(FLAKES, false, 0x5eed_1405), false)}</div>
        <div class="sfx leaves" aria-hidden="true">{layer(pieces(LEAVES, true, 0x0f41_1405), true)}</div>
        <div class="sfx lights" aria-hidden="true">{lights_layer()}</div>
        <div class="sfx stars" aria-hidden="true">{stars_layer()}</div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pieces_are_stable_and_inside_their_bounds() {
        let a = pieces(FLAKES, false, 7);
        assert_eq!(a, pieces(FLAKES, false, 7), "same seed, same snow");
        assert_ne!(a, pieces(FLAKES, false, 8));
        assert_eq!(a.len(), FLAKES);
        for p in &a {
            assert!((0.0..=100.0).contains(&p.x), "{p:?}");
            assert!(p.fall > 5.0 && p.fall < 40.0, "{p:?}");
            assert!((0.0..=p.fall).contains(&p.phase), "{p:?}");
            assert!((0.2..=1.0).contains(&p.alpha), "{p:?}");
        }
    }

    #[test]
    fn leaves_use_only_the_shapes_and_colors_the_css_draws() {
        for p in pieces(LEAVES, true, 11) {
            assert!(p.shape < LEAF_SHAPES && p.color < LEAF_COLORS, "{p:?}");
            assert!(p.size >= 16.0 && p.size <= 30.0, "{p:?}");
        }
    }

    #[test]
    fn only_the_skins_with_motion_show_the_switch() {
        for skin in MOVING_SKINS {
            assert!(skin_moves(skin));
            assert!(
                crate::app::SKINS.iter().any(|(k, ..)| *k == skin),
                "{skin} is not a skin"
            );
        }
        for skin in ["default", "spring", "summer", "gta6", "win98", "terminal"] {
            assert!(!skin_moves(skin), "{skin}");
        }
    }

    #[test]
    fn motion_is_on_unless_switched_off() {
        assert!(motion_from(None));
        assert!(motion_from(Some("on")));
        assert!(!motion_from(Some("off")));
    }

    #[test]
    fn the_lights_hang_on_the_wire_inside_the_window() {
        let b = bulbs();
        assert_eq!(b.len(), SWAGS * BULBS.len());
        for bulb in &b {
            assert!((0.0..=100.0).contains(&bulb.x), "{bulb:?}");
            assert!(
                bulb.y >= WIRE_Y && bulb.y <= WIRE_Y + SAG + 0.01,
                "never lower than the sag: {bulb:?}"
            );
        }
        // The wire runs from edge to edge, one swag after another.
        let d = wire();
        assert!(d.starts_with("M0 2 Q"), "{d}");
        assert!(d.ends_with("100.00 2"), "{d}");
        assert_eq!(d.matches('Q').count(), SWAGS);
    }

    #[test]
    fn the_sparkles_stay_inside_the_window() {
        let s = stars();
        assert_eq!(s.len(), STARS);
        assert_eq!(s, stars(), "same sparkles every start");
        // «کروم هارتز» draws some of them as crosses, so the layer needs both (asked 1405/09/11).
        let crosses = s.iter().filter(|star| star.cross).count();
        assert_eq!(crosses, STARS / 3, "one in three is a cross");
        assert!(
            crosses > 0 && crosses < STARS,
            "hearts and crosses together"
        );
        for star in &s {
            assert!(
                (0.0..=100.0).contains(&star.x) && (12.0..=92.0).contains(&star.y),
                "{star:?}"
            );
        }
    }

    #[test]
    fn a_pieces_columns_are_spread_over_the_width() {
        let xs: Vec<f32> = pieces(LEAVES, true, 3).iter().map(|p| p.x).collect();
        assert!(xs.windows(2).all(|w| w[0] < w[1]), "one per slot: {xs:?}");
    }
}
