//! The window's title bar, in the app's colors, with «شناور» centered (like Chrome and
//! Telegram). Settings → «نوار عنوان» chooses it or the system's (config `title_bar`, the
//! system's by default); the app applies the choice before the window is first shown
//! (`commands::apply_title_bar`), and `Shell` draws this bar only while it is chosen. On Windows
//! and Linux the window is then undecorated and this bar owns the controls; on macOS the native
//! traffic lights sit over it (`TitleBarStyle::Overlay`) and the system writes the title.
//!
//! Dragging is Tauri's own `data-tauri-drag-region` (a double-click maximizes), on the bar and
//! its title only: never a second `startDragging` of ours on top, which made the drag stutter.

use leptos::prelude::*;
use leptos::task::spawn_local;
use text::titlebar as words;
use wasm_bindgen::JsCast;

use crate::app::Icon;

const ICON_MIN: &str = "M5 12h14";
const ICON_MAX: &str = "M5 5h14v14H5z";
const ICON_RESTORE: &str = "M8 8V5h11v11h-3M5 8h11v11H5z";
const ICON_CLOSE: &str = "M6 6l12 12M18 6l-12 12";
/// Two panes of different sizes: the widget window.
pub(crate) const ICON_WIDGET: &str = "M4 4h9v9H4zM15 11h5v9h-5z";

/// This browser's copy of the choice, so the page's first frame already has the right bar.
const SHOWN: &str = "title-bar-own";

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

/// Whether the bar was ours when the page last knew.
pub fn shown_last() -> bool {
    storage()
        .and_then(|s| s.get_item(SHOWN).ok().flatten())
        .is_some_and(|v| v == "on")
}

/// Keeps `own` and this browser's copy equal to the choice.
pub fn remember(own: RwSignal<bool>, ours: bool) {
    own.set(ours);
    if let Some(s) = storage() {
        let _ = if ours {
            s.set_item(SHOWN, "on")
        } else {
            s.remove_item(SHOWN)
        };
    }
}

/// At start: reads the choice from the app, after moving over one left on in the old
/// experiment (Settings → «آزمایشی» → «نوار عنوان شناور», until 0.6.0). Outside the app
/// nothing answers and the page keeps what it had.
pub fn follow(own: RwSignal<bool>) {
    spawn_local(async move {
        let old = storage().and_then(|s| {
            let on = s.get_item(crate::exp::OLD_TITLEBAR).ok().flatten()? == "on";
            let _ = s.remove_item(crate::exp::OLD_TITLEBAR);
            Some(on)
        });
        let now = if old == Some(true) {
            crate::api::set_title_bar(true).await
        } else {
            crate::api::startup().await
        };
        if let Ok(st) = now {
            remember(own, st.own_title_bar);
        }
    });
}

fn is_mac() -> bool {
    web_sys::window()
        .and_then(|w| w.navigator().platform().ok())
        .is_some_and(|p| p.to_lowercase().contains("mac"))
}

fn tauri_window() -> Option<js_sys::Object> {
    let w = web_sys::window()?;
    let tauri = js_sys::Reflect::get(&w, &"__TAURI__".into()).ok()?;
    let win_mod = js_sys::Reflect::get(&tauri, &"window".into()).ok()?;
    let get = js_sys::Reflect::get(&win_mod, &"getCurrentWindow".into()).ok()?;
    let get: js_sys::Function = get.dyn_into().ok()?;
    get.call0(&win_mod).ok()?.dyn_into().ok()
}

fn call0(obj: &js_sys::Object, name: &str) {
    let Ok(f) = js_sys::Reflect::get(obj, &name.into()) else {
        return;
    };
    let Ok(f): Result<js_sys::Function, _> = f.dyn_into() else {
        return;
    };
    let _ = f.call0(obj);
}

/// Closes the window, as its own button does: into the tray where that is on.
pub fn close_window() {
    if let Some(win) = tauri_window() {
        call0(&win, "close");
    }
}

#[component]
pub fn TitleBar() -> impl IntoView {
    // What sticks to the window's top starts under the bar (`--bar-h`, ui/css/tokens.css).
    if let Some(root) = document().document_element() {
        let _ = root.set_attribute("data-own-bar", "");
    }
    on_cleanup(|| {
        if let Some(root) = document().document_element() {
            let _ = root.remove_attribute("data-own-bar");
        }
    });
    let mac = is_mac();
    let maximized = RwSignal::new(false);
    // The see-through window has round corners, but not while it fills the screen (ui/css/skins.css).
    Effect::new(move |_| {
        if let Some(root) = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.document_element())
        {
            let _ = root.toggle_attribute_with_force("data-full", maximized.get());
        }
    });
    // Poll maximized state on resize.
    if let Some(w) = web_sys::window() {
        let on_resize = wasm_bindgen::closure::Closure::<dyn Fn()>::new(move || {
            if let Some(win) = tauri_window() {
                let Ok(f) = js_sys::Reflect::get(&win, &"isMaximized".into()) else {
                    return;
                };
                let Ok(f): Result<js_sys::Function, _> = f.dyn_into() else {
                    return;
                };
                let Ok(p) = f.call0(&win) else {
                    return;
                };
                let Ok(p): Result<js_sys::Promise, _> = p.dyn_into() else {
                    return;
                };
                let cb = wasm_bindgen::closure::Closure::<dyn FnMut(wasm_bindgen::JsValue)>::new(
                    move |v: wasm_bindgen::JsValue| {
                        maximized.set(v.as_bool().unwrap_or(false));
                    },
                );
                let _ = p.then(&cb);
                cb.forget();
            }
        });
        w.set_onresize(Some(on_resize.as_ref().unchecked_ref()));
        on_resize.forget();
    }
    let min = move |_| {
        if let Some(win) = tauri_window() {
            call0(&win, "minimize");
        }
    };
    let toggle = move |_| {
        if let Some(win) = tauri_window() {
            call0(&win, "toggleMaximize");
        }
    };
    let close = move |_| close_window();
    view! {
        <div class="titlebar" class:mac=mac data-tauri-drag-region="true">
            <div class="tb-side" data-tauri-drag-region="true"></div>
            // On macOS the system writes the window's title here itself.
            <div class="tb-title" data-tauri-drag-region="true">{(!mac).then_some(text::common::APP_NAME)}</div>
            <div class="tb-controls">
                <button class="tb-btn" type="button" aria-label=text::today::WIDGET title=text::today::WIDGET
                    on:click=|_| leptos::task::spawn_local(async { let _ = crate::api::toggle_widget().await; })
                    on:mousedown=|e: leptos::ev::MouseEvent| e.stop_propagation()><Icon d=ICON_WIDGET/></button>
                <Show when=move || !mac>
                    <button class="tb-btn" type="button" aria-label=words::MINIMIZE on:click=min on:mousedown=|e: leptos::ev::MouseEvent| e.stop_propagation()><Icon d=ICON_MIN/></button>
                    <button class="tb-btn" type="button" aria-label=move || if maximized.get() { words::RESTORE } else { words::MAXIMIZE } on:click=toggle on:mousedown=|e: leptos::ev::MouseEvent| e.stop_propagation()>
                        <Icon d=if maximized.get() { ICON_RESTORE } else { ICON_MAX }/>
                    </button>
                    <button class="tb-btn close" type="button" aria-label=text::day::CLOSE on:click=close on:mousedown=|e: leptos::ev::MouseEvent| e.stop_propagation()><Icon d=ICON_CLOSE/></button>
                </Show>
            </div>
        </div>
    }
}
