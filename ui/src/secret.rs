//! The easter egg (1405/08/23): ↑ ↑ ↓ ↓ ← → ← → on the arrow keys, anywhere but in a text
//! field, opens the secret room: the notification sound (six built in, or the user's own file).
//! The app's color is picked only in Settings → ظاهر (asked 1405/09/11). From the fifth key, a
//! row of arrows at the foot of the window lights up
//! as it is typed; the last key bursts it into pixels. Once found, Settings shows the way in too.
//! The keys are never swallowed (no `preventDefault`): the splitter and fields keep their arrows.

use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::api;
use crate::app::{Icon, ctx};
use crate::look::{SOUNDS, sound_name};

const CODE: [&str; 8] = [
    "ArrowUp",
    "ArrowUp",
    "ArrowDown",
    "ArrowDown",
    "ArrowLeft",
    "ArrowRight",
    "ArrowLeft",
    "ArrowRight",
];
/// How the arrows are drawn, in a right-to-left window too: the keys' own directions.
const GLYPHS: [&str; 8] = ["↑", "↑", "↓", "↓", "←", "→", "←", "→"];

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

/// Whether the secret room was found on this computer (remembered in this browser only).
pub fn found() -> bool {
    storage()
        .and_then(|s| s.get_item("secret").ok().flatten())
        .is_some_and(|v| v == "1")
}

/// Opens the secret room (Settings' way in, once it was found).
pub fn open() {
    ctx().secret.set(true);
}

/// How much of the code `keys` ends with: the longest start of `CODE` that is its tail.
fn matched(keys: &[String]) -> usize {
    (1..=CODE.len().min(keys.len()))
        .rev()
        .find(|&n| {
            keys[keys.len() - n..]
                .iter()
                .zip(&CODE[..n])
                .all(|(k, c)| k == c)
        })
        .unwrap_or(0)
}

/// Whether a key press is typing (a text field, a select, an editable element).
fn typing(e: &leptos::ev::KeyboardEvent) -> bool {
    use wasm_bindgen::JsCast;
    let Some(el) = e
        .target()
        .and_then(|t| t.dyn_into::<web_sys::HtmlElement>().ok())
    else {
        return false;
    };
    matches!(el.tag_name().as_str(), "INPUT" | "TEXTAREA" | "SELECT") || el.is_content_editable()
}

/// Icons for the sounds: a clock, a coin, «!», a key, a star, a lotus; a note for a file.
fn sound_icon(id: &str) -> &'static str {
    match id {
        "punch" => "M12 7v5l3 2M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0z",
        "coin" => {
            "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM14.5 9h-3.2a1.8 1.8 0 0 0 0 3.6h1.4a1.8 1.8 0 0 1 0 3.6H9.5M12 7.5V9M12 16.2v1.3"
        }
        "alert" => "M12 4.5v10M12 18.6v.4",
        "secret" => "M14.5 9.5a4.5 4.5 0 1 1-9 0 4.5 4.5 0 0 1 9 0zM13.2 12.7l6.8 6.8M17 16.5l2-2",
        "powerup" => "M12 3l2.6 5.6 6.1.7-4.5 4.2 1.2 6L12 16.5l-5.4 3 1.2-6-4.5-4.2 6.1-.7z",
        "lotus" => {
            "M12 19c-4 0-7-3-7-7 3 0 5 1.5 7 4 2-2.5 4-4 7-4 0 4-3 7-7 7zM12 16c-1.6-2-2.2-4.5 0-8.5 2.2 4 1.6 6.5 0 8.5z"
        }
        _ => {
            "M9 18V6l10-2v12M9 18a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0zM19 16a2.5 2.5 0 1 1-5 0 2.5 2.5 0 0 1 5 0z"
        }
    }
}

const ICON_PLAY: &str = "M8 5.5v13l10.5-6.5z";

/// Mounted once for the whole app: listens for the code and shows the room.
#[component]
pub fn SecretRoom() -> impl IntoView {
    let c = ctx();
    let keys = StoredValue::new(Vec::<String>::new());
    // How much of the code is typed, while it shows (from halfway).
    let progress = RwSignal::new(0usize);
    let burst = RwSignal::new(false);
    // Bumped on each key, so only the last key's timer hides the arrows.
    let key_gen = StoredValue::new(0u32);
    let _keys = window_event_listener(leptos::ev::keydown, move |e| {
        if e.repeat() || c.secret.get_untracked() {
            return;
        }
        if typing(&e) || e.ctrl_key() || e.alt_key() || e.meta_key() {
            keys.update_value(Vec::clear);
            progress.set(0);
            return;
        }
        keys.update_value(|k| {
            k.push(e.key());
            if k.len() > CODE.len() {
                k.remove(0);
            }
        });
        let n = keys.with_value(|k| matched(k));
        key_gen.update_value(|g| *g += 1);
        let mine = key_gen.get_value();
        if n == CODE.len() {
            keys.update_value(Vec::clear);
            progress.set(n);
            burst.set(true);
            if let Some(s) = storage() {
                let _ = s.set_item("secret", "1");
            }
            c.secret_found.set(true);
            set_timeout(
                move || {
                    c.secret.set(true);
                    progress.try_set(0);
                    burst.try_set(false);
                },
                std::time::Duration::from_millis(520),
            );
            return;
        }
        // From the fifth key (↑ ↑ ↓ ↓ ←): scrolling with ↑ and ↓ alone never shows it.
        progress.set(if n >= 5 { n } else { 0 });
        set_timeout(
            move || {
                if key_gen.try_get_value() == Some(mine) {
                    progress.try_set(0);
                }
            },
            std::time::Duration::from_millis(1600),
        );
    });

    view! {
        {move || (progress.get() > 0).then(|| view! {
            <div class="konami" class:burst=move || burst.get() aria-hidden="true">
                {GLYPHS.iter().enumerate().map(|(i, g)| view! {
                    <span class="kk" class:lit=move || i < progress.get() style=format!("--i: {i}")>{*g}</span>
                }).collect_view()}
            </div>
        })}
        {move || c.secret.get().then(|| view! { <Room/> })}
    }
}

/// The room itself.
#[component]
fn Room() -> impl IntoView {
    let c = ctx();
    let close = move || c.secret.set(false);
    let _esc = window_event_listener(leptos::ev::keydown, move |e| {
        if e.key() == "Escape" {
            close();
        }
    });
    let sheet = NodeRef::<leptos::html::Div>::new();
    Effect::new(move |_| {
        if let Some(el) = sheet.get() {
            let _ = el.focus();
        }
    });
    let trap = move |e: leptos::ev::KeyboardEvent| {
        if e.key() == "Tab"
            && let Some(el) = sheet.get_untracked()
        {
            crate::send::keep_focus_in(&el, &e);
        }
    };
    let status = move || match c.status.get() {
        Some(Ok(s)) => Some(s),
        _ => None,
    };
    let chosen = move || status().map_or_else(|| "punch".to_string(), |s| s.sound);
    let custom = move || status().and_then(|s| s.custom_sound_name);
    let sound_on = move || status().is_some_and(|s| s.notify_sound);
    let error = RwSignal::new(None::<String>);
    // The sound playing, so its button shows bars for a moment.
    let playing = RwSignal::new(None::<String>);
    let play_gen = StoredValue::new(0u32);
    let show_playing = move |id: &str| {
        playing.set(Some(id.to_string()));
        play_gen.update_value(|g| *g += 1);
        let mine = play_gen.get_value();
        set_timeout(
            move || {
                if play_gen.try_get_value() == Some(mine) {
                    playing.try_set(None);
                }
            },
            std::time::Duration::from_millis(1100),
        );
    };
    let choose = move |id: &'static str| {
        show_playing(id);
        spawn_local(async move {
            match api::set_sound(id).await {
                Ok(s) => {
                    c.status.set(Some(Ok(s)));
                    error.try_set(None);
                }
                Err(e) => {
                    error.try_set(Some(api::error_text(&e)));
                }
            }
        });
    };
    let hear = move |id: &'static str| {
        show_playing(id);
        spawn_local(async move {
            let _ = api::play_sound_id(id).await;
        });
    };
    let pick = move |_| {
        spawn_local(async move {
            match api::pick_sound().await {
                Ok(Some(s)) => {
                    c.status.set(Some(Ok(s)));
                    error.try_set(None);
                    show_playing("custom");
                }
                Ok(None) => {}
                Err(e) => {
                    error.try_set(Some(api::error_text(&e)));
                }
            }
        });
    };
    let turn_on = move |_| {
        spawn_local(async move {
            if let Ok(s) = api::set_notify_sound(true).await {
                c.status.set(Some(Ok(s)));
            }
        });
    };
    // Pixels flying out as the room opens.
    let pixels: Vec<(i32, i32, &str)> = (0..28)
        .map(|i| {
            let a = (i as f64) / 28.0 * std::f64::consts::TAU;
            let r = 150.0 + f64::from((i * 37) % 70);
            let color = [
                "var(--accent)",
                "#ffcc00",
                "#30d158",
                "#ff375f",
                "#40c8e0",
                "#bf5af2",
            ][i as usize % 6];
            ((a.cos() * r) as i32, (a.sin() * r * 0.7) as i32, color)
        })
        .collect();

    let row = move |id: &'static str, name: &'static str, line: &'static str, n: usize| {
        let on = move || chosen() == id;
        view! {
            <div class="snd" class:on=on style=format!("--i: {n}")>
                <button type="button" class="snd-pick" role="radio" aria-checked=move || on().to_string()
                    on:click=move |_| choose(id)>
                    <span class="snd-ico"><Icon d=sound_icon(id)/></span>
                    <span class="snd-text"><span class="snd-name">{name}</span><span class="sub">{line}</span></span>
                    <span class="snd-radio" aria-hidden="true"></span>
                </button>
                <button type="button" class="tbb snd-play" class:playing=move || playing.get().as_deref() == Some(id)
                    aria-label=format!("پخش {name}") title="پخش"
                    on:click=move |_| hear(id)>
                    <Icon d=ICON_PLAY/>
                    <span class="eq" aria-hidden="true"><i></i><i></i><i></i></span>
                </button>
            </div>
        }
    };

    view! {
        <div class="modal-bg secret-bg" on:click=move |_| close()>
            <div class="secret-burst" aria-hidden="true">
                {pixels.into_iter().enumerate().map(|(i, (x, y, color))| view! {
                    <span style=format!("--x: {x}px; --y: {y}px; --c: {color}; --i: {}", i % 7)></span>
                }).collect_view()}
            </div>
            <div class="modal secret" role="dialog" aria-modal="true" aria-labelledby="secret-title"
                tabindex="-1" node_ref=sheet on:keydown=trap on:click=|e| e.stop_propagation()>
                <header class="secret-head">
                    <span class="secret-badge">"راز پیدا شد!"</span>
                    <h2 id="secret-title" class="secret-title">"اتاق مخفی شناور"</h2>
                    <p class="sub">"صدای اعلان‌ها را به سلیقه خودت عوض کن. ظاهر و رنگ برنامه در «تنظیمات ← ظاهر ← سبک» است."</p>
                </header>
                <section class="stack" style="gap: 8px">
                    <div class="cap">"صدای اعلان"</div>
                    {move || (!sound_on()).then(|| view! {
                        <div class="banner warn">
                            <span>"صدای اعلان‌ها خاموش است؛ صدایی که انتخاب کنی فقط با روشن بودنش پخش می‌شود."</span>
                            <button class="btn" type="button" on:click=turn_on>"روشنش کن"</button>
                        </div>
                    })}
                    <div class="grp sounds" role="radiogroup" aria-label="صدای اعلان">
                        {SOUNDS.into_iter().enumerate().map(|(n, (id, name, line))| row(id, name, line, n)).collect_view()}
                        <div class="snd" class:on=move || chosen() == "custom" style="--i: 6">
                            <button type="button" class="snd-pick" role="radio" aria-checked=move || (chosen() == "custom").to_string()
                                on:click=move |e| if custom().is_some() { choose("custom") } else { pick(e) }>
                                <span class="snd-ico"><Icon d=sound_icon("custom")/></span>
                                <span class="snd-text">
                                    <span class="snd-name">{sound_name("custom")}</span>
                                    <span class="sub" class:ltr-name=move || custom().is_some()>{move || custom().unwrap_or_else(|| "فایل MP3، WAV، OGG یا FLAC؛ تا ۱۰ ثانیه‌اش پخش می‌شود".into())}</span>
                                </span>
                                <span class="snd-radio" aria-hidden="true"></span>
                            </button>
                            {move || custom().is_some().then(|| view! {
                                <button type="button" class="tbb snd-play" class:playing=move || playing.get().as_deref() == Some("custom")
                                    aria-label="پخش فایل خودت" title="پخش" on:click=move |_| hear("custom")>
                                    <Icon d=ICON_PLAY/>
                                    <span class="eq" aria-hidden="true"><i></i><i></i><i></i></span>
                                </button>
                            })}
                            <button type="button" class="btn sm" on:click=pick>
                                {move || if custom().is_some() { "فایل دیگر…" } else { "انتخاب فایل…" }}
                            </button>
                        </div>
                    </div>
                    {move || error.get().map(|e| view! { <div class="banner" role="alert">{e}</div> })}
                    <p class="sub" style="font-size: 12px; margin: 0">"بلندی صدا در «تنظیمات ← اعلان و صدا» است."</p>
                </section>
                <section class="stack" style="gap: 8px">
                    <div class="cap">"پیش‌نمایش تولد"</div>
                    <div class="row" style="gap: 8px; flex-wrap: wrap">
                        <button class="btn" type="button" on:click=move |_| {
                            let name = ctx().status.get_untracked().and_then(|s| s.ok()).and_then(|s| s.full_name);
                            crate::party::show(crate::party::Open::Mine { turns: Some(25), name });
                        }>"تولد من"</button>
                        <button class="btn" type="button" on:click=move |_| {
                            let me = ctx().status.get_untracked().and_then(|s| s.ok()).and_then(|s| s.full_name);
                            crate::party::show(crate::party::Open::Theirs { names: vec!["همکار نمونه".into()], me });
                        }>"تولد همکار"</button>
                    </div>
                    <p class="sub" style="font-size: 12px; margin: 0">"اگر تولد در سامانه جدید درست نمی‌آید، از این‌جا پیش‌نمایشش را ببین."</p>
                </section>
                <footer class="secret-foot">
                    <span class="sub">"هر وقت خواستی برگرد: " <span class="keys ltr">"↑ ↑ ↓ ↓ ← → ← →"</span></span>
                    <button class="btn pri" type="button" on:click=move |_| close()>"تمام"</button>
                </footer>
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(k: &[&str]) -> Vec<String> {
        k.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn the_code_is_matched_from_any_point() {
        assert_eq!(matched(&keys(&[])), 0);
        assert_eq!(matched(&keys(&["ArrowUp"])), 1);
        assert_eq!(
            matched(&keys(&["ArrowUp", "ArrowUp", "ArrowUp"])),
            2,
            "a third ↑ still leaves ↑ ↑"
        );
        assert_eq!(
            matched(&keys(&["ArrowLeft", "ArrowUp", "ArrowUp", "ArrowDown"])),
            3
        );
        assert_eq!(matched(&keys(&["ArrowUp", "ArrowUp", "ArrowDown", "x"])), 0);
        assert_eq!(matched(&keys(&CODE)), 8);
    }
}
