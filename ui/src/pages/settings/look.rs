//! «ظاهر و شروع»: the theme, the skin as a picture of each, what moves and what is glass, and how
//! Shenavar starts.

use leptos::prelude::*;
use text::settings as words;

use super::layout::Startup;
use super::{Label, SwitchRow, hint};
use crate::app::{self, ctx};
use crate::fields::Slide;
use crate::fold::Fold;

/// A skin's colors in its little picture: the page, the card, a line, the bar and what is done of it.
pub fn colors(skin: &str) -> [&'static str; 5] {
    match skin {
        app::CLEAR => ["#bcd3e6", "#e4eef6", "#26323a", "#a9cfe2", "#2169dc"],
        "lotus" => ["#fdf0f5", "#ffffff", "#26323a", "#f0bcd3", "#b83272"],
        "violet" => ["#f3f0fd", "#ffffff", "#26323a", "#cdc0f5", "#6a48d8"],
        "green" => ["#edf7f1", "#ffffff", "#26323a", "#b3dcc5", "#12784a"],
        "spring" => ["#f1f9ee", "#ffffff", "#26323a", "#f4bfd2", "#3c8a3f"],
        "summer" => ["#fff3df", "#ffffff", "#26323a", "#9bd4e6", "#c06a06"],
        "fall" => ["#fff6e8", "#ffffff", "#26323a", "#e8bd8b", "#b0561a"],
        "winter" => ["#f6faff", "#ffffff", "#26323a", "#bcd8f1", "#1f69ba"],
        "xmas" => ["#f7f1ea", "#ffffff", "#26323a", "#a8cfb1", "#b3261e"],
        "love" => ["#fff0f2", "#ffffff", "#26323a", "#f7b6c3", "#c42347"],
        "sparkle" => ["#fff0fa", "#ffffff", "#26323a", "#f6b9e2", "#c22d92"],
        "chromehearts" => ["#ececee", "#ffffff", "#26323a", "#b9b9c2", "#3a3a40"],
        "gta6" => ["#2a1547", "#20163c", "#f8effc", "#6b2560", "#d63f8a"],
        "win98" => ["#c0c0c0", "#ffffff", "#26323a", "#008080", "#000080"],
        "winxp" => ["#ece9d8", "#ffffff", "#26323a", "#7db852", "#245edb"],
        "win7" => ["#e6f1fa", "#ffffff", "#26323a", "#a5cde6", "#2f7fb8"],
        "terminal" => ["#0a120c", "#112016", "#9be8b0", "#143d20", "#2f9e4f"],
        _ => ["#f1f1f2", "#ffffff", "#26323a", "#a9cfe2", "#2169dc"],
    }
}

/// A skin in small: its page, a card on it and a bar in its accent.
pub fn picture(skin: &str) -> impl IntoView + use<> {
    let [page, card, line, bar, done] = colors(skin);
    view! {
        <svg viewBox="0 0 104 58" aria-hidden="true">
            <rect width="104" height="58" fill=page></rect>
            <rect x="10" y="12" width="84" height="34" rx="8" fill=card></rect>
            <rect x="18" y="21" width="42" height="5" rx="2.5" fill=line opacity=".75"></rect>
            <rect x="18" y="33" width="68" height="6" rx="3" fill=bar></rect>
            <rect class="skin-bar" x="40" y="33" width="46" height="6" rx="3" fill=done></rect>
        </svg>
    }
}

/// How many skins are there at once; the rest are under a line of their own.
const FRONT: usize = 4;

/// The skins at once and the ones folded away: the first few, and the chosen one if it isn't among them.
fn front(chosen: &str) -> (Vec<usize>, Vec<usize>) {
    let at = app::SKINS.iter().position(|(k, ..)| *k == chosen);
    let mut first: Vec<usize> = (0..FRONT).collect();
    if let Some(at) = at.filter(|a| *a >= FRONT) {
        first[FRONT - 1] = at;
    }
    let rest = (0..app::SKINS.len())
        .filter(|i| !first.contains(i))
        .collect();
    (first, rest)
}

/// The skins, each its picture and name: a choice of one, so arrows go through them. All eighteen at once were
/// the first thing one met here (1405/10/08).
#[component]
fn Skins() -> impl IntoView {
    let c = ctx();
    let start = expect_context::<Startup>();
    let open = RwSignal::new(false);
    // As it was when the rest were folded: what is chosen among them moves up only once they are folded again.
    let order = RwSignal::new(front(&c.skin.get_untracked()));
    let choose = move |key: &'static str| {
        let before = c.skin.get_untracked();
        if before != key {
            app::set_skin(key);
            c.skin.set(key.into());
            // The window itself has to be see-through for one of them.
            if key == app::CLEAR || before == app::CLEAR {
                start.set_clear(key == app::CLEAR);
            }
        }
    };
    let step = move |e: leptos::ev::KeyboardEvent| {
        let by: isize = match e.key().as_str() {
            // Right to left: the next one is on the left.
            "ArrowLeft" | "ArrowDown" => 1,
            "ArrowRight" | "ArrowUp" => -1,
            _ => return,
        };
        e.prevent_default();
        let (mut shown, rest) = order.get_untracked();
        if open.get_untracked() {
            shown.extend(rest);
        }
        let now = c.skin.get_untracked();
        let at = shown
            .iter()
            .position(|i| app::SKINS[*i].0 == now)
            .unwrap_or(0) as isize;
        let (key, ..) = app::SKINS[shown[(at + by).rem_euclid(shown.len() as isize) as usize]];
        choose(key);
        if let Some(el) = document().get_element_by_id(&format!("skin-{key}")) {
            use wasm_bindgen::JsCast;
            let _ = el.unchecked_into::<web_sys::HtmlElement>().focus();
        }
    };
    let one = move |i: usize| {
        let (key, name, note) = app::SKINS[i];
        let on = move || c.skin.with(|s| s == key);
        view! {
            <button class="skin" type="button" role="radio" id=format!("skin-{key}") title=note
                aria-checked=move || on().to_string() tabindex=move || if on() { "0" } else { "-1" }
                on:click=move |_| choose(key)>
                {picture(key)}
                <span>{name}</span>
            </button>
        }
    };
    view! {
        <div class="skins-all" role="radiogroup" aria-label=words::look::SKIN on:keydown=step>
            <div class="row skins-row">
                <span>{words::look::SKIN}</span>
                <div class="skins"><For each=move || order.get().0 key=|i| *i children=one/></div>
            </div>
            <Fold open=open title=Signal::derive(move || if open.get() {
                    words::look::SKINS_LESS.to_string()
                } else {
                    words::look::skins_more(crate::format::num(app::SKINS.len() - FRONT))
                })
                on_toggle=Callback::new(move |now: bool| if !now {
                    order.set(front(&c.skin.get_untracked()));
                })>
                <div class="skins rest"><For each=move || order.get().1 key=|i| *i children=one/></div>
            </Fold>
        </div>
    }
}

/// A slider of the look between two words, and a corner or a pane that shows what it does.
#[component]
pub fn Shape(
    id: &'static str,
    key: &'static str,
    name: &'static str,
    ends: (&'static str, &'static str),
    range: (u16, u16),
    value: RwSignal<u16>,
    /// Why it can't be moved now: said under its name.
    #[prop(into, optional)]
    off: Signal<Option<&'static str>>,
    /// What to know of it otherwise.
    #[prop(optional)]
    hint: &'static str,
) -> impl IntoView {
    let percent = |v: u16| words::look::percent(crate::format::num(v));
    view! {
        <div class="row shape" class:off=move || off.get().is_some()>
            <span class="shape-n"><i class=format!("shape-{key}") aria-hidden="true"></i>
                <Label text=name hint=Signal::derive(move || off.get().unwrap_or(hint).to_string())/></span>
            <b class="shape-v">{move || percent(value.get())}</b>
            <span class="shape-s"><span class="sub">{ends.0}</span>
                <Slide id=id label=name range=range step=5 value=value say=percent
                    on_input=move |v: u16| app::set_look_number(key, v) disabled=Signal::derive(move || off.get().is_some())/>
                <span class="sub">{ends.1}</span></span>
        </div>
    }
}

#[component]
pub fn Look() -> impl IntoView {
    let c = ctx();
    let start = expect_context::<Startup>();
    let theme = RwSignal::new(app::saved_theme());
    let (glass, radius, see) = (
        RwSignal::new(app::saved_glass()),
        RwSignal::new(app::saved_radius()),
        RwSignal::new(app::saved_see()),
    );
    let no_glass = Signal::derive(move || {
        (!c.skin.with(|s| app::has_glass(s))).then_some(words::look::GLASS_NONE)
    });
    let clear = Memo::new(move |_| c.skin.with(|s| s == app::CLEAR));
    let theme_btn = move |value: &'static str, label: &'static str| {
        view! {
            <button type="button" aria-pressed=move || (theme.get() == value).to_string()
                on:click=move |_| { app::set_theme(value); theme.set(value.into()); }>{label}</button>
        }
    };
    view! {
        <div class="set-col">
            <div class="grp">
                <div class="row">
                    <Label text=words::look::THEME hint=hint(words::look::THEME_NOTE)/>
                    <span class="seg" role="group" aria-label=words::look::THEME>
                        {theme_btn("auto", words::look::AUTO)}
                        {theme_btn("light", words::look::LIGHT)}
                        {theme_btn("dark", words::look::DARK)}
                    </span>
                </div>
                <Skins/>
                <Show when=move || clear.get()>
                    <Show when=move || start.to_reopen().get()>
                        <div class="row arrive">
                            <span class="sub">{words::look::REOPEN_NOTE}</span>
                            <button class="btn" type="button" on:click=move |_| leptos::task::spawn_local(async move {
                                if let Err(e) = crate::api::reopen().await {
                                    app::toast_to(c.toast, crate::api::error_text(&e));
                                }
                            })>{words::look::REOPEN}</button>
                        </div>
                    </Show>
                    <Shape id="look-see" key="see" name=words::look::SEE ends=(words::look::SEE_LESS, words::look::SEE_MORE) range=app::SEE value=see/>
                </Show>
            </div>
        </div>
        <div class="set-col">
            <section>
                <h2 class="cap">{words::look::SHAPE}</h2>
                <div class="grp">
                    <Show when=move || no_glass.get().is_none()>
                        <div class="row try-row"><crate::glass::GlassTry amount=glass/></div>
                    </Show>
                    <Shape id="look-glass" key="glass" name=words::look::GLASS ends=(words::look::GLASS_FROSTED, words::look::GLASS_CLEAR) range=app::GLASS value=glass off=no_glass hint=words::look::GLASS_LOW/>
                    <Shape id="look-radius" key="radius" name=words::look::RADIUS ends=(words::look::RADIUS_SQUARE, words::look::RADIUS_ROUND) range=app::RADIUS value=radius/>
                    <SwitchRow text=words::look::MOTION hint=hint(words::look::MOTION_NOTE) on=c.motion
                        set=move |on: bool| {
                            app::set_motion(on);
                            c.motion.set(on);
                        }/>
                </div>
            </section>
            <section>
                <h2 class="cap">{words::window::START}</h2>
                <div class="grp">
                    <SwitchRow text=words::window::AUTOSTART on=start.at_login() disabled=start.waiting()
                        set=move |on: bool| start.set_login(on)/>
                    <SwitchRow text=words::window::STAY hint=start.no_tray() on=start.stays() disabled=start.trayless()
                        set=move |on: bool| start.set_stay(on)/>
                </div>
            </section>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_few_skins_at_once_and_the_chosen_one_always() {
        for (key, ..) in app::SKINS {
            let (first, rest) = front(key);
            assert_eq!(first.len(), FRONT);
            assert!(first.iter().any(|i| app::SKINS[*i].0 == key), "{key}");
            let mut all = [first, rest].concat();
            all.sort_unstable();
            assert_eq!(all, (0..app::SKINS.len()).collect::<Vec<_>>());
        }
    }

    #[test]
    fn every_skin_has_its_own_picture() {
        let mut seen: Vec<_> = app::SKINS.iter().map(|(k, ..)| colors(k)).collect();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), app::SKINS.len());
    }
}
