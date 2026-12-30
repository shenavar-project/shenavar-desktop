//! Shenavar's own right-click menu (asked 1405/08/30), in place of the webview's (Back, Forward,
//! Reload, «Open Link in New Window»…). What it lists depends on what was right-clicked:
//!
//! - a text field: cut, copy, paste, select all (the clipboard is read and written by the app,
//!   `api::read_clipboard`, since the webview won't let a page paste);
//! - selected text: copy, then the rest;
//! - a calendar day (`data-day` on its cell or row): its details, its requests' forms, prefilled (in
//!   the day's own sheet, or on the Requests screen where requests have one), its note, and its two
//!   switches, remote and left out of the balance;
//! - anywhere: noting now as today's arrival or departure (like the tray), sync, the main screens,
//!   back, Help, a problem report, Settings.
//!
//! While a dialog is open only the edit items show. Nothing here sends anything: a day's request
//! items open a form, and the confirm dialog still sends. Shift + right-click shows
//! the webview's own menu (input methods, Inspect Element in a dev build). The ContextMenu key and
//! Shift+F10 open it at the focused element.

use leptos::prelude::*;
use leptos::task::spawn_local;
use text::menu as words;
use wasm_bindgen::JsCast;

use crate::api;
use crate::app::{ICON_BACK, ICON_CAL, ICON_INFO, ICON_SET, ICON_SYNC, ICON_TODAY, Icon, ctx};

/// A text field, as it was when the menu opened.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FieldState {
    /// Some of its text is selected.
    pub selected: bool,
    /// A password: its text is never copied.
    pub secret: bool,
    /// Read-only or disabled: nothing goes in or out.
    pub read_only: bool,
    pub empty: bool,
}

/// A calendar day, read from its cell's `data-day*` attributes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DayRef {
    /// `1405/08/12` (ASCII digits, as URLs take it).
    pub path: String,
    /// «سه‌شنبه ۱۲ آبان».
    pub label: String,
    /// A work day (office or remote): requests can be made for it.
    pub work: bool,
    /// It is a remote day.
    pub remote: bool,
    /// It is left out of the balance.
    pub out: bool,
}

/// What was right-clicked, and the window's state then.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Target {
    pub field: Option<FieldState>,
    /// Text selected on the page, outside a field.
    pub selected: bool,
    pub day: Option<DayRef>,
    /// The screen's route, e.g. `/month/1405/8`.
    pub path: String,
    /// A dialog is open over the page.
    pub modal: bool,
    /// There is a screen to go back to (the toolbar's back button is on).
    pub can_back: bool,
    pub syncing: bool,
    /// Signed in (not the login screen): the app's screens exist.
    pub account: bool,
    /// The sidebar's calendar link (`/month/1405/8`, the current period), so it lights up there.
    pub calendar: String,
    /// The system takes no overtime permit from Shenavar (the new one): a day offers none.
    pub no_overtime: bool,
    /// The system files a remote day as a mission (the new one): a day offers its form.
    pub mission: bool,
    /// The system offers no leave type to this account: a day offers no leave form.
    pub no_leave: bool,
    /// Settings → «آزمایشی»: the requests' forms live in the calendar's day panel, so a day's
    /// request items open the day itself with the kind asked for, not the Requests screen.
    pub exp_requests: bool,
}

/// What a row does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Act {
    Cut,
    Copy,
    Paste,
    SelectAll,
    /// Copies the page's selected text.
    CopyText,
    /// Opens a screen (a day, a prefilled form, a main screen).
    Go(String),
    Back,
    Sync,
    /// Notes now as today's arrival (`true`) or departure. Local only.
    Note(bool),
    /// Makes a day (`1405/08/12`) remote (`true`), or an office day. Local only.
    Remote(String, bool),
    /// Leaves a day out of the balance (`true`), or puts it back. Local only.
    LeaveOut(String, bool),
    /// The login screen's «i» note.
    Info,
    Report,
}

/// A keyboard shortcut shown beside a row: with Ctrl (⌘ on a Mac), or a key alone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keys {
    None,
    Ctrl(&'static str),
    Key(&'static str),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Row {
    /// The day itself, in bold: what the rows under it are for.
    Lead(Act, String),
    /// A switch of the day's own, ticked while it is on.
    Check(Act, String, bool),
    Item {
        act: Act,
        label: String,
        icon: &'static str,
        keys: Keys,
        /// Shown dimmed and skipped: it can't be done now.
        off: bool,
    },
    Sep,
}

impl Row {
    /// What choosing it does; none for a line, or a row that can't be chosen now.
    fn act(&self) -> Option<&Act> {
        match self {
            Row::Lead(act, _)
            | Row::Check(act, ..)
            | Row::Item {
                act, off: false, ..
            } => Some(act),
            _ => None,
        }
    }
}

const ICON_CUT: &str = "M6.5 9a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5zM6.5 20a2.5 2.5 0 1 0 0-5 2.5 2.5 0 0 0 0 5zM8.6 7.9L20 17M8.6 16.1L20 7";
const ICON_COPY: &str = "M9 9h11v11H9zM5 15H4V4h11v1";
const ICON_PASTE: &str = "M9 4h6v3H9zM9 5.5H5.5V21h13V5.5H15";
const ICON_ALL: &str = "M4 8V4h4M16 4h4v4M20 16v4h-4M8 20H4v-4M9 9h6v6H9z";
/// A door with an arrow going in / coming out.
const ICON_IN: &str = "M14 4h5v16h-5M3 12h11M10 8l4 4-4 4";
const ICON_OUT: &str = "M10 4H5v16h5M9 12h12M17 8l4 4-4 4";
const ICON_FLAG: &str = crate::report::ICON_REPORT;

fn item(act: Act, label: &str, icon: &'static str, keys: Keys, off: bool) -> Row {
    Row::Item {
        act,
        label: label.to_string(),
        icon,
        keys,
        off,
    }
}

/// Which main screen `path` is, so its own row is dimmed.
fn screen(path: &str) -> &'static str {
    let first = path.trim_start_matches('/').split('/').next().unwrap_or("");
    match first {
        "" => "today",
        "month" | "day" => "month",
        "balance" => "balance",
        "reports" => "reports",
        "settings" => "settings",
        "help" => "help",
        _ => "",
    }
}

/// The menu for `t`, top to bottom. Empty: no menu at all (not the webview's either).
pub fn rows(t: &Target) -> Vec<Row> {
    // In a field, only what edits it, as every field's menu does.
    if let Some(f) = t.field {
        let none = !f.selected || f.secret;
        return vec![
            item(
                Act::Cut,
                words::CUT,
                ICON_CUT,
                Keys::Ctrl("X"),
                none || f.read_only,
            ),
            item(Act::Copy, words::COPY, ICON_COPY, Keys::Ctrl("C"), none),
            item(
                Act::Paste,
                words::PASTE,
                ICON_PASTE,
                Keys::Ctrl("V"),
                f.read_only,
            ),
            item(
                Act::SelectAll,
                words::SELECT_ALL,
                ICON_ALL,
                Keys::Ctrl("A"),
                f.empty,
            ),
        ];
    }
    let mut out = Vec::new();
    if t.selected {
        out.push(item(
            Act::CopyText,
            words::COPY,
            ICON_COPY,
            Keys::Ctrl("C"),
            false,
        ));
    }
    // Behind a dialog, nothing else: a screen opened would be hidden under it.
    if t.modal {
        return out;
    }
    if !t.account {
        if !out.is_empty() {
            out.push(Row::Sep);
        }
        out.push(item(
            Act::Info,
            words::ABOUT_SCREEN,
            ICON_INFO,
            Keys::Key("F1"),
            false,
        ));
        return out;
    }
    let sep = |out: &mut Vec<Row>| {
        if !out.is_empty() {
            out.push(Row::Sep);
        }
    };
    let sync = if t.syncing {
        words::SYNCING
    } else {
        text::settings::sync::BUTTON
    };
    if let Some(d) = &t.day {
        // A day's own menu, words alone: what is on it, what can be asked for it, what only
        // Shenavar keeps of it.
        let row = |act: Act, label: &str| item(act, label, "", Keys::None, false);
        let day = |q: &str| Act::Go(format!("/day/{}{q}", d.path));
        sep(&mut out);
        out.push(Row::Lead(day(""), words::details(&d.label)));
        if d.work {
            let form = |q: &str| {
                if t.exp_requests {
                    day(&format!("?kind={q}"))
                } else {
                    Act::Go(format!("/requests?kind={q}&date={}", d.path))
                }
            };
            out.push(row(form("punch"), words::PUNCHES));
            if !t.no_leave {
                out.push(row(form("hourly"), words::HOURLY_LEAVE));
                out.push(row(form("daily"), words::DAILY_LEAVE));
            }
            if t.mission {
                out.push(row(form("mission"), words::MISSION));
            }
            if !t.no_overtime {
                out.push(row(form("overtime"), words::OVERTIME));
            }
        }
        out.push(Row::Sep);
        out.push(row(day("?note=1"), words::NOTE));
        if d.work {
            use text::day::switches as w;
            let to = |on: bool| (d.path.clone(), !on);
            let (path, on) = to(d.remote);
            out.push(Row::Check(
                Act::Remote(path, on),
                w::REMOTE.into(),
                d.remote,
            ));
            let (path, on) = to(d.out);
            out.push(Row::Check(Act::LeaveOut(path, on), w::SKIP.into(), d.out));
        }
        out.push(Row::Sep);
        out.push(item(Act::Sync, sync, "", Keys::None, t.syncing));
        return out;
    }
    sep(&mut out);
    out.push(item(
        Act::Note(true),
        words::ENTRY_NOW,
        ICON_IN,
        Keys::None,
        false,
    ));
    out.push(item(
        Act::Note(false),
        words::EXIT_NOW,
        ICON_OUT,
        Keys::None,
        false,
    ));
    out.push(item(Act::Sync, sync, ICON_SYNC, Keys::Key("F5"), t.syncing));
    out.push(Row::Sep);
    let here = screen(&t.path);
    let go = |to: &str, label: &str, icon, id: &str| {
        // As `native::WindowKeys` opens them.
        let keys = match id {
            "today" => Keys::Ctrl("1"),
            "month" => Keys::Ctrl("2"),
            "settings" => Keys::Ctrl(","),
            _ => Keys::None,
        };
        item(Act::Go(to.into()), label, icon, keys, here == id)
    };
    out.push(item(
        Act::Back,
        text::shell::BACK,
        ICON_BACK,
        Keys::None,
        !t.can_back,
    ));
    out.push(go("/", text::calendar::nav::TODAY, ICON_TODAY, "today"));
    let calendar = if t.calendar.is_empty() {
        "/month"
    } else {
        &t.calendar
    };
    out.push(go(calendar, text::calendar::TITLE, ICON_CAL, "month"));
    out.push(go(
        "/reports",
        text::calendar::toolbar::REPORTS_LABEL,
        crate::app::ICON_XLS,
        "reports",
    ));
    out.push(Row::Sep);
    out.push(item(
        Act::Go("/help".into()),
        text::settings::more::HELP,
        crate::icons::HELP,
        Keys::Key("F1"),
        here == "help",
    ));
    out.push(item(
        Act::Report,
        text::settings::sync::REPORT_BUTTON,
        ICON_FLAG,
        Keys::None,
        false,
    ));
    out.push(go("/settings", text::settings::TITLE, ICON_SET, "settings"));
    out
}

/// Where the menu goes: its top-left corner, and the corner it grows from. It opens to the left
/// of the pointer (a right-to-left window) and down, flipping where the window ends.
pub fn place(at: (f64, f64), size: (f64, f64), view: (f64, f64)) -> (f64, f64, &'static str) {
    const PAD: f64 = 8.0;
    let ((w, h), (vw, vh)) = (size, view);
    // The point itself stays off the window's edges.
    let x = at.0.clamp(PAD, (vw - PAD).max(PAD));
    let y = at.1.clamp(PAD, (vh - PAD).max(PAD));
    let leftward = x - w >= PAD;
    let left = if leftward {
        x - w
    } else {
        x.min(vw - PAD - w).max(PAD)
    };
    let downward = y + h <= vh - PAD || y - h < PAD;
    let top = if y + h <= vh - PAD {
        y
    } else if y - h >= PAD {
        y - h
    } else {
        (vh - PAD - h).max(PAD)
    };
    let origin = match (downward, leftward) {
        (true, true) => "top right",
        (true, false) => "top left",
        (false, true) => "bottom right",
        (false, false) => "bottom left",
    };
    (left, top, origin)
}

/// The next row the keys can land on from `from` (`None`: before the first), `by` ±1, wrapping.
fn next_on(rows: &[Row], from: Option<usize>, by: i32) -> Option<usize> {
    let on: Vec<usize> = rows
        .iter()
        .enumerate()
        .filter(|(_, r)| r.act().is_some())
        .map(|(i, _)| i)
        .collect();
    if on.is_empty() {
        return None;
    }
    let pos = from.and_then(|f| on.iter().position(|&i| i == f));
    let n = on.len() as i32;
    let at = match pos {
        Some(p) => (p as i32 + by).rem_euclid(n),
        None if by > 0 => 0,
        None => n - 1,
    };
    Some(on[at as usize])
}

fn is_mac() -> bool {
    web_sys::window()
        .and_then(|w| w.navigator().platform().ok())
        .is_some_and(|p| p.starts_with("Mac"))
}

fn keys_text(k: Keys, mac: bool) -> Option<String> {
    match k {
        Keys::None => None,
        Keys::Ctrl(key) if mac => Some(format!("⌘{key}")),
        Keys::Ctrl(key) => Some(format!("Ctrl+{key}")),
        Keys::Key(key) => Some(key.to_string()),
    }
}

/// The text field right-clicked, and its selection then.
#[derive(Clone)]
enum Field {
    Input(web_sys::HtmlInputElement),
    Area(web_sys::HtmlTextAreaElement),
}

impl Field {
    /// The field `el` is in, if it takes text.
    fn of(el: &web_sys::Element) -> Option<Field> {
        let f = el.closest("input, textarea").ok().flatten()?;
        if let Ok(a) = f.clone().dyn_into::<web_sys::HtmlTextAreaElement>() {
            return Some(Field::Area(a));
        }
        let i = f.dyn_into::<web_sys::HtmlInputElement>().ok()?;
        matches!(
            i.type_().as_str(),
            "" | "text" | "search" | "password" | "email" | "tel" | "url" | "number"
        )
        .then_some(Field::Input(i))
    }
    fn html(&self) -> &web_sys::HtmlElement {
        match self {
            Field::Input(i) => i,
            Field::Area(a) => a,
        }
    }
    fn value(&self) -> String {
        match self {
            Field::Input(i) => i.value(),
            Field::Area(a) => a.value(),
        }
    }
    /// Start and end of the selection, in UTF-16 units (a number field has none).
    fn range(&self) -> (u32, u32) {
        let (s, e) = match self {
            Field::Input(i) => (i.selection_start(), i.selection_end()),
            Field::Area(a) => (a.selection_start(), a.selection_end()),
        };
        let s = s.ok().flatten().unwrap_or(0);
        (s, e.ok().flatten().unwrap_or(s))
    }
    fn state(&self) -> FieldState {
        let (s, e) = self.range();
        let el = self.html();
        let read_only = el.has_attribute("readonly") || el.has_attribute("disabled");
        FieldState {
            selected: s != e,
            secret: matches!(self, Field::Input(i) if i.type_() == "password"),
            read_only,
            empty: self.value().is_empty(),
        }
    }
    /// Focus back in it with the selection it had.
    fn restore(&self, (s, e): (u32, u32)) {
        let _ = self.html().focus();
        let _ = match self {
            Field::Input(i) => i.set_selection_range(s, e),
            Field::Area(a) => a.set_selection_range(s, e),
        };
    }
    fn text(&self, (s, e): (u32, u32)) -> String {
        js_sys::JsString::from(self.value()).substring(s, e).into()
    }
    /// Puts `text` over the selection (focused, with it restored), as typing would: the field's
    /// own undo and `input` event. Falls back to replacing the range by hand.
    fn insert(&self, (s, e): (u32, u32), text: &str) {
        self.restore((s, e));
        let done = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.dyn_into::<web_sys::HtmlDocument>().ok())
            .and_then(|d| {
                let r = if text.is_empty() {
                    d.exec_command("delete")
                } else {
                    d.exec_command_with_show_ui_and_value("insertText", false, text)
                };
                r.ok()
            })
            .unwrap_or(false);
        if done {
            return;
        }
        let end = s + js_sys::JsString::from(text).length();
        let _ = match self {
            Field::Input(i) => i
                .set_range_text_with_start_and_end(text, s, e)
                .and_then(|_| i.set_selection_range(end, end)),
            Field::Area(a) => a
                .set_range_text_with_start_and_end(text, s, e)
                .and_then(|_| a.set_selection_range(end, end)),
        };
        let init = web_sys::EventInit::new();
        init.set_bubbles(true);
        if let Ok(ev) = web_sys::Event::new_with_event_init_dict("input", &init) {
            let _ = self.html().dispatch_event(&ev);
        }
    }
}

/// The DOM the menu acts on, kept while it is open (not `Send`, so local).
#[derive(Clone, Default)]
struct Grab {
    field: Option<(Field, (u32, u32))>,
    /// The page's selected text.
    text: String,
    /// Where focus was, to go back on Esc.
    focus: Option<web_sys::HtmlElement>,
}

fn element(t: Option<web_sys::EventTarget>) -> Option<web_sys::Element> {
    let t = t?;
    match t.clone().dyn_into::<web_sys::Element>() {
        Ok(e) => Some(e),
        Err(_) => t.dyn_into::<web_sys::Node>().ok()?.parent_element(),
    }
}

fn day_of(el: &web_sys::Element) -> Option<DayRef> {
    let cell = el.closest("[data-day]").ok().flatten()?;
    Some(DayRef {
        path: cell.get_attribute("data-day")?,
        label: cell.get_attribute("data-day-label").unwrap_or_default(),
        work: cell.get_attribute("data-day-work").as_deref() == Some("1"),
        remote: cell.get_attribute("data-day-remote").as_deref() == Some("1"),
        out: cell.get_attribute("data-day-out").as_deref() == Some("1"),
    })
}

fn modal_open(el: &web_sys::Element) -> bool {
    let root = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.document_element());
    root.is_some_and(|r| r.class_list().contains("modal-open"))
        || el.closest(".modal-bg").ok().flatten().is_some()
}

/// The page's selected text, unless it is in a field (that one is the field's).
fn page_selection() -> String {
    web_sys::window()
        .and_then(|w| w.get_selection().ok().flatten())
        .map(|s| String::from(s.to_string()))
        .unwrap_or_default()
        .trim()
        .to_string()
}

/// Mounted once for the whole window (beside the toast).
#[component]
pub fn ContextMenu() -> impl IntoView {
    let c = ctx();
    let navigate = leptos_router::hooks::use_navigate();
    let pathname = leptos_router::hooks::use_location().pathname;
    let open = RwSignal::new(false);
    let leaving = RwSignal::new(false);
    let list = RwSignal::new(Vec::<Row>::new());
    let active = RwSignal::new(None::<usize>);
    // The pointer, then where the menu ended up once measured.
    let at = RwSignal::new((0.0f64, 0.0f64));
    let placed = RwSignal::new(None::<(f64, f64, &'static str)>);
    let grab = StoredValue::new_local(Grab::default());
    // Bumped on each opening, so a closing still easing out doesn't close the next one.
    let opening = StoredValue::new(0u32);
    // When the keyboard opened (or closed) it, so the `contextmenu` event that may follow is
    // ignored.
    let by_key = StoredValue::new(0.0f64);
    let menu = NodeRef::<leptos::html::Div>::new();
    let mac = is_mac();

    let shut = move |restore: bool| {
        if !open.get_untracked() || leaving.get_untracked() {
            return;
        }
        if restore {
            let (focus, field) = grab.with_value(|g| (g.focus.clone(), g.field.clone()));
            if let Some(f) = focus {
                let _ = f.focus();
            }
            if let Some((field, range)) = field {
                field.restore(range);
            }
        }
        leaving.set(true);
        let mine = opening.get_value();
        set_timeout(
            move || {
                if opening.get_value() == mine {
                    open.set(false);
                    leaving.set(false);
                    placed.set(None);
                }
            },
            std::time::Duration::from_millis(120),
        );
    };

    // `keyed`: opened from the keyboard, so its first row is highlighted (as a menu does).
    let show = move |el: web_sys::Element, x: f64, y: f64, keyed: bool| {
        let doc = web_sys::window().and_then(|w| w.document());
        let focus = doc
            .as_ref()
            .and_then(|d| d.active_element())
            .and_then(|e| e.dyn_into::<web_sys::HtmlElement>().ok());
        let field = Field::of(&el);
        let text = if field.is_some() {
            String::new()
        } else {
            page_selection()
        };
        let status = c.status.get_untracked().and_then(Result::ok);
        let account = status.as_ref().is_some_and(|s| s.username.is_some());
        let calendar = status
            .as_ref()
            .map(|s| {
                let (y, m) = crate::app::current_period(s);
                format!("/month/{y}/{m}")
            })
            .unwrap_or_default();
        let path = pathname.get_untracked();
        let t = Target {
            field: field.as_ref().map(Field::state),
            selected: !text.is_empty(),
            day: day_of(&el),
            modal: modal_open(&el),
            can_back: c.trail.with_untracked(|t| t.len() >= 2),
            syncing: c.syncing.get_untracked(),
            account: account && path != "/setup",
            calendar,
            path,
            no_overtime: status.as_ref().is_some_and(|s| !s.can_overtime),
            mission: status.as_ref().is_some_and(|s| s.can_mission),
            no_leave: status
                .as_ref()
                .is_some_and(|s| crate::pages::leaves::leave_menu(Some(s)).is_empty()),
            exp_requests: c.exp.get_untracked().requests_in_calendar,
        };
        let rows = rows(&t);
        if rows.is_empty() {
            return;
        }
        opening.update_value(|g| *g += 1);
        grab.set_value(Grab {
            field: field.map(|f| {
                let r = f.range();
                (f, r)
            }),
            text,
            focus,
        });
        active.set(if keyed { next_on(&rows, None, 1) } else { None });
        list.set(rows);
        at.set((x, y));
        placed.set(None);
        leaving.set(false);
        if open.get_untracked() {
            // Open already (elsewhere): the old one goes and a new one comes in, from the
            // new spot.
            open.set(false);
            request_animation_frame(move || open.set(true));
        } else {
            open.set(true);
        }
    };

    // Measured once it is in the page, then put where it fits and given focus (for the keys).
    Effect::new(move |_| {
        let Some(m) = menu.get() else { return };
        if !open.get() {
            return;
        }
        // Its layout size: the bounding box would be the entrance's smaller, scaled one.
        let (mw, mh) = (f64::from(m.offset_width()), f64::from(m.offset_height()));
        let size = |v: Option<Result<wasm_bindgen::JsValue, wasm_bindgen::JsValue>>, or: f64| {
            v.and_then(Result::ok)
                .and_then(|v| v.as_f64())
                .unwrap_or(or)
        };
        let w = web_sys::window();
        let view = (
            size(w.as_ref().map(web_sys::Window::inner_width), 1240.0),
            size(w.as_ref().map(web_sys::Window::inner_height), 820.0),
        );
        placed.set(Some(place(at.get_untracked(), (mw, mh), view)));
        // Next frame: it is in the page and visible by then, so it can take focus.
        request_animation_frame(move || {
            if let Some(m) = menu.get_untracked() {
                let _ = m.focus();
            }
        });
    });

    let inside = move |t: Option<web_sys::EventTarget>| {
        menu.get_untracked().is_some_and(|m| {
            let node = t.and_then(|t| t.dyn_into::<web_sys::Node>().ok());
            m.contains(node.as_ref())
        })
    };
    let pointer = window_event_listener(leptos::ev::contextmenu, move |e| {
        if inside(e.target()) {
            e.prevent_default();
            return;
        }
        // The keyboard already opened (or closed) it.
        if js_sys::Date::now() - by_key.get_value() < 600.0 {
            e.prevent_default();
            return;
        }
        // Shift + right-click: the webview's own menu.
        if e.shift_key() {
            return;
        }
        e.prevent_default();
        if let Some(el) = element(e.target()) {
            show(el, f64::from(e.client_x()), f64::from(e.client_y()), false);
        }
    });
    let keys = window_event_listener(leptos::ev::keydown, move |e| {
        let menu_key = e.key() == "ContextMenu" || (e.shift_key() && e.key() == "F10");
        if !menu_key || open.get_untracked() {
            return;
        }
        e.prevent_default();
        by_key.set_value(js_sys::Date::now());
        let el = web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.active_element().or_else(|| d.body().map(Into::into)));
        if let Some(el) = el {
            // Under its start edge (the right, in this window).
            let r = el.get_bounding_client_rect();
            show(el, r.right(), r.top() + r.height().min(40.0), true);
        }
    });
    // A press elsewhere, the wheel, the window resized or left: it goes, as a menu does.
    let press = window_event_listener(leptos::ev::mousedown, move |e| {
        if !inside(e.target()) {
            shut(false);
        }
    });
    let wheel = window_event_listener(leptos::ev::wheel, move |e| {
        if !inside(e.target()) {
            shut(false);
        }
    });
    let resize = window_event_listener(leptos::ev::resize, move |_| shut(false));
    let blur = window_event_listener(leptos::ev::blur, move |_| shut(false));
    on_cleanup(move || {
        pointer.remove();
        keys.remove();
        press.remove();
        wheel.remove();
        resize.remove();
        blur.remove();
    });
    // Another screen: it was about this one.
    Effect::new(move |_| {
        pathname.track();
        shut(false);
    });

    let run = Callback::new(move |act: Act| {
        let toast = c.toast;
        let failed = move |what: &str| crate::app::toast_to(toast, what.to_string());
        let g = grab.get_value();
        match act {
            Act::Copy | Act::Cut => {
                let Some((field, range)) = g.field else {
                    return;
                };
                let text = field.text(range);
                field.restore(range);
                let cut = act == Act::Cut;
                spawn_local(async move {
                    match api::write_clipboard(&text).await {
                        Ok(()) if cut => field.insert(range, ""),
                        Ok(()) => {}
                        Err(_) => failed(words::failed::COPY),
                    }
                });
            }
            Act::Paste => {
                let Some((field, range)) = g.field else {
                    return;
                };
                field.restore(range);
                spawn_local(async move {
                    match api::read_clipboard().await {
                        Ok(text) if text.is_empty() => failed(words::failed::NOTHING_TO_PASTE),
                        Ok(text) => {
                            // A one-line field takes it on one line.
                            let text = match field {
                                Field::Input(_) => text
                                    .split(['\r', '\n'])
                                    .filter(|l| !l.is_empty())
                                    .collect::<Vec<_>>()
                                    .join(" "),
                                Field::Area(_) => text.replace("\r\n", "\n"),
                            };
                            field.insert(range, &text);
                        }
                        Err(_) => failed(words::failed::PASTE),
                    }
                });
            }
            Act::SelectAll => {
                if let Some((field, _)) = g.field {
                    let _ = field.html().focus();
                    match field {
                        Field::Input(i) => i.select(),
                        Field::Area(a) => a.select(),
                    }
                }
            }
            Act::CopyText => {
                let text = g.text;
                spawn_local(async move {
                    if api::write_clipboard(&text).await.is_err() {
                        failed(words::failed::COPY);
                    }
                });
            }
            Act::Go(to) => navigate(&to, Default::default()),
            Act::Back => {
                if let Some(h) = web_sys::window().and_then(|w| w.history().ok()) {
                    let _ = h.back();
                }
            }
            Act::Sync => crate::app::sync_now(),
            Act::Note(arrival) => spawn_local(async move {
                let text = match api::note_now(arrival).await {
                    Ok(n) if n.noted => n.text,
                    Ok(n) => words::failed::note(n.text),
                    Err(e) => api::error_text(&e),
                };
                crate::app::toast_to(toast, text);
            }),
            Act::Remote(path, on) => {
                let Some(date) = crate::format::parse_jalali(&path) else {
                    return;
                };
                spawn_local(async move {
                    if let Err(e) = api::set_remote_day(date, on).await {
                        failed(&api::error_text(&e));
                    }
                    c.refresh();
                });
            }
            Act::LeaveOut(path, on) => {
                if let Some(date) = crate::format::parse_jalali(&path) {
                    crate::pages::day::leave_out(c, date, on);
                }
            }
            Act::Info => c.info_ask.update(|n| *n += 1),
            // After the menu has gone, so the window's picture doesn't show it. In the owner,
            // since `report::open` reads the context.
            Act::Report => {
                let owner = Owner::current();
                set_timeout(
                    move || {
                        if let Some(o) = owner {
                            o.with(crate::report::open);
                        }
                    },
                    std::time::Duration::from_millis(160),
                );
            }
        }
    });
    let choose = move |i: usize| {
        let act = list.with_untracked(|l| l.get(i).and_then(Row::act).cloned());
        let Some(act) = act else { return };
        // Edits put focus back themselves; the rest leave it where the action takes it.
        shut(false);
        run.run(act);
    };

    let on_key = move |e: web_sys::KeyboardEvent| {
        let step = |from, by| list.with_untracked(|l| next_on(l, from, by));
        match e.key().as_str() {
            "ArrowDown" => active.set(step(active.get_untracked(), 1)),
            "ArrowUp" => active.set(step(active.get_untracked(), -1)),
            "Home" => active.set(step(None, 1)),
            "End" => active.set(step(None, -1)),
            "Enter" | " " => {
                if let Some(i) = active.get_untracked() {
                    choose(i);
                }
            }
            "Escape" | "Tab" => shut(true),
            // The menu key again closes it.
            "ContextMenu" | "F10" if e.key() == "ContextMenu" || e.shift_key() => {
                by_key.set_value(js_sys::Date::now());
                shut(true);
            }
            // Anything else stays the menu's: no shortcut acts behind it.
            _ => {}
        }
        e.prevent_default();
        e.stop_propagation();
    };

    let style = move || match placed.get() {
        Some((left, top, origin)) => {
            format!("left: {left}px; top: {top}px; transform-origin: {origin}")
        }
        None => "left: 0; top: 0; visibility: hidden".to_string(),
    };
    let label = move || {
        list.with(|l| {
            l.iter().find_map(|r| match r {
                Row::Lead(_, h) => Some(h.clone()),
                _ => None,
            })
        })
        .unwrap_or_else(|| words::TITLE.into())
    };
    let rows_view = move || {
        let mut n = 0usize;
        list.get()
            .into_iter()
            .enumerate()
            .map(|(i, r)| {
                let off = r.act().is_none();
                let (label, icon, keys, class, on) = match r {
                    Row::Sep => return view! { <div class="cm-sep" role="separator"></div> }.into_any(),
                    Row::Lead(_, label) => (label, "", None, "cm-row lead", None),
                    Row::Check(_, label, on) => (label, "", None, "cm-row", Some(on)),
                    Row::Item { label, icon, keys, .. } => (label, icon, keys_text(keys, mac), "cm-row", None),
                };
                n += 1;
                view! {
                    <div id=format!("cm-{i}") class=class style=format!("--i: {n}")
                        role=if on.is_some() { "menuitemcheckbox" } else { "menuitem" }
                        aria-checked=on.map(|o| o.to_string())
                        class:act=move || active.get() == Some(i) class:off=off
                        aria-disabled=off.then_some("true")
                        on:mousemove=move |_| if !off && active.get_untracked() != Some(i) { active.set(Some(i)) }
                        on:mouseleave=move |_| if active.get_untracked() == Some(i) { active.set(None) }
                        on:click=move |_| choose(i)>
                        {(!icon.is_empty()).then(|| view! { <Icon d=icon/> })}
                        <span class="cm-l">{label}</span>
                        {(on == Some(true)).then(|| view! { <span class="cm-tick"><Icon d=crate::icons::CHECK/></span> })}
                        {keys.map(|k| view! { <span class="cm-keys ltr">{k}</span> })}
                    </div>
                }
                .into_any()
            })
            .collect_view()
    };
    // Its listeners are on the menu itself (this build doesn't delegate events), so stopping a key
    // here keeps it from the window's shortcuts (F1, Ctrl+,, the secret room's arrows).
    view! {
        <Show when=move || open.get()>
            <div class="cm glass" node_ref=menu role="menu" tabindex="-1" aria-label=label
                class:leaving=move || leaving.get()
                aria-activedescendant=move || active.get().map(|i| format!("cm-{i}"))
                style=style
                // Focus and a field's selection stay where they were while a row is pressed.
                on:mousedown=|e: web_sys::MouseEvent| e.prevent_default()
                on:contextmenu=|e: web_sys::MouseEvent| {
                    e.prevent_default();
                    e.stop_propagation();
                }
                on:keydown=on_key>
                {rows_view}
            </div>
        </Show>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn acts(rows: &[Row]) -> Vec<(Act, bool)> {
        rows.iter()
            .filter_map(|r| match r {
                Row::Item { act, off, .. } => Some((act.clone(), *off)),
                Row::Lead(act, _) | Row::Check(act, ..) => Some((act.clone(), false)),
                Row::Sep => None,
            })
            .collect()
    }

    fn signed_in(path: &str) -> Target {
        Target {
            path: path.into(),
            account: true,
            can_back: true,
            ..Target::default()
        }
    }

    #[test]
    fn a_field_gets_only_its_edits() {
        let mut t = signed_in("/");
        t.field = Some(FieldState::default());
        let r = rows(&t);
        assert_eq!(
            acts(&r),
            vec![
                (Act::Cut, true),
                (Act::Copy, true),
                (Act::Paste, false),
                (Act::SelectAll, false)
            ]
        );
        t.field = Some(FieldState {
            selected: true,
            ..FieldState::default()
        });
        assert!(acts(&rows(&t)).iter().all(|(_, off)| !off));
        // A password's text never leaves it; it can still be pasted into.
        t.field = Some(FieldState {
            selected: true,
            secret: true,
            ..FieldState::default()
        });
        assert_eq!(
            acts(&rows(&t))[..3],
            [(Act::Cut, true), (Act::Copy, true), (Act::Paste, false)]
        );
        // The login screen's fields too.
        let mut setup = Target {
            path: "/setup".into(),
            field: Some(FieldState::default()),
            ..Target::default()
        };
        assert_eq!(rows(&setup).len(), 4);
        setup.field.as_mut().unwrap().read_only = true;
        assert_eq!(acts(&rows(&setup))[2], (Act::Paste, true));
    }

    #[test]
    fn a_dialog_leaves_only_copy() {
        let mut t = signed_in("/month");
        t.modal = true;
        assert!(rows(&t).is_empty(), "no screens behind a dialog");
        t.selected = true;
        assert_eq!(acts(&rows(&t)), vec![(Act::CopyText, false)]);
    }

    #[test]
    fn a_work_day_offers_its_forms_and_a_day_off_only_its_details() {
        let mut t = signed_in("/month/1405/8");
        t.day = Some(DayRef {
            path: "1405/08/12".into(),
            label: "دوشنبه ۱۲ آبان".into(),
            work: true,
            remote: true,
            out: false,
        });
        let r = rows(&t);
        assert_eq!(
            r[0],
            Row::Lead(
                Act::Go("/day/1405/08/12".into()),
                words::details("دوشنبه ۱۲ آبان")
            )
        );
        // Its own switches: remote now, so choosing it makes it an office day.
        let path = || "1405/08/12".to_string();
        let remote = text::day::switches::REMOTE.to_string();
        assert!(r.contains(&Row::Check(Act::Remote(path(), false), remote, true)));
        let out = text::day::switches::SKIP.to_string();
        assert!(r.contains(&Row::Check(Act::LeaveOut(path(), true), out, false)));
        let a = acts(&r);
        for q in ["punch", "daily", "hourly", "overtime"] {
            let to = Act::Go(format!("/requests?kind={q}&date=1405/08/12"));
            assert!(a.contains(&(to, false)), "{q}");
        }
        assert_eq!(a[0], (Act::Go("/day/1405/08/12".into()), false));
        // A system that takes no overtime permit (the new one) isn't offered one.
        t.no_overtime = true;
        let to = Act::Go("/requests?kind=overtime&date=1405/08/12".into());
        assert!(!acts(&rows(&t)).contains(&(to, false)));
        t.no_overtime = false;
        // Settings → «آزمایشی»: with the forms on the calendar, a day's items open its own panel
        // with the kind asked for.
        t.exp_requests = true;
        let a = acts(&rows(&t));
        for q in ["punch", "daily", "hourly", "overtime"] {
            let to = Act::Go(format!("/day/1405/08/12?kind={q}"));
            assert!(a.contains(&(to, false)), "{q}");
        }
        assert!(
            !a.iter()
                .any(|(act, _)| matches!(act, Act::Go(to) if to.starts_with("/requests")))
        );
        t.exp_requests = false;
        t.day.as_mut().unwrap().work = false;
        let a = acts(&rows(&t));
        assert!(
            !a.iter()
                .any(|(act, _)| matches!(act, Act::Go(to) if to.starts_with("/requests")))
        );
        // A day off keeps its note, and has no switches.
        assert!(a.contains(&(Act::Go("/day/1405/08/12?note=1".into()), false)));
        assert!(!rows(&t).iter().any(|r| matches!(r, Row::Check(..))));
    }

    #[test]
    fn the_calendars_own_row_is_dimmed_there() {
        let mut t = signed_in("/month/1405/8");
        assert!(acts(&rows(&t)).contains(&(Act::Go("/month".into()), true)));
        // The sidebar's own link when the period is known.
        t.calendar = "/month/1405/8".into();
        assert!(acts(&rows(&t)).contains(&(Act::Go("/month/1405/8".into()), true)));
    }

    #[test]
    fn anywhere_gets_today_sync_screens_and_help() {
        let mut t = signed_in("/");
        t.selected = true;
        t.can_back = false;
        t.syncing = true;
        let a = acts(&rows(&t));
        assert_eq!(a[0], (Act::CopyText, false));
        for want in [
            (Act::Note(true), false),
            (Act::Note(false), false),
            (Act::Sync, true),
            (Act::Back, true),
            (Act::Go("/".into()), true),
            (Act::Go("/reports".into()), false),
            (Act::Go("/help".into()), false),
            (Act::Report, false),
            (Act::Go("/settings".into()), false),
        ] {
            assert!(a.contains(&want), "{want:?}");
        }
        // Signed out (the login screen): only its note.
        let out = Target {
            path: "/setup".into(),
            ..Target::default()
        };
        assert_eq!(acts(&rows(&out)), vec![(Act::Info, false)]);
    }

    #[test]
    fn no_row_sends_anything() {
        // The menu only opens forms: a request goes from the confirm dialog alone.
        let mut t = signed_in("/");
        t.day = Some(DayRef {
            path: "1405/08/12".into(),
            label: String::new(),
            work: true,
            remote: false,
            out: false,
        });
        for (act, _) in acts(&rows(&t)) {
            if let Act::Go(to) = act {
                assert!(to.starts_with('/'), "{to}");
            }
        }
    }

    #[test]
    fn separators_never_lead_or_double() {
        for t in [signed_in("/"), {
            let mut t = signed_in("/");
            t.selected = true;
            t
        }] {
            let r = rows(&t);
            assert_ne!(r.first(), Some(&Row::Sep));
            assert_ne!(r.last(), Some(&Row::Sep));
            assert!(
                r.windows(2)
                    .all(|w| !(w[0] == Row::Sep && w[1] == Row::Sep))
            );
        }
    }

    #[test]
    fn it_opens_left_and_down_and_flips_at_the_edges() {
        let view = (1000.0, 700.0);
        assert_eq!(
            place((500.0, 100.0), (200.0, 300.0), view),
            (300.0, 100.0, "top right")
        );
        // Too near the left edge: it opens to the right.
        assert_eq!(
            place((100.0, 100.0), (200.0, 300.0), view),
            (100.0, 100.0, "top left")
        );
        // Too near the foot: above the pointer.
        assert_eq!(
            place((500.0, 600.0), (200.0, 300.0), view),
            (300.0, 300.0, "bottom right")
        );
        // A point on the window's edge (the keyboard, on the whole page): kept off it.
        assert_eq!(
            place((1000.0, 0.0), (200.0, 300.0), view),
            (792.0, 8.0, "top right")
        );
        // Taller than either side: as low as it fits, from the top.
        assert_eq!(
            place((500.0, 300.0), (200.0, 690.0), view),
            (300.0, 8.0, "top right")
        );
    }

    #[test]
    fn keys_skip_dimmed_rows_and_wrap() {
        let r = vec![
            Row::Sep,
            item(Act::Sync, "a", "", Keys::None, false),
            Row::Sep,
            item(Act::Back, "b", "", Keys::None, true),
            item(Act::Info, "c", "", Keys::None, false),
        ];
        assert_eq!(next_on(&r, None, 1), Some(1));
        assert_eq!(next_on(&r, Some(1), 1), Some(4));
        assert_eq!(next_on(&r, Some(4), 1), Some(1));
        assert_eq!(next_on(&r, None, -1), Some(4));
        assert_eq!(next_on(&[Row::Sep], None, 1), None);
    }

    #[test]
    fn shortcuts_read_as_on_each_system() {
        assert_eq!(keys_text(Keys::Ctrl("C"), false).as_deref(), Some("Ctrl+C"));
        assert_eq!(keys_text(Keys::Ctrl("C"), true).as_deref(), Some("⌘C"));
        assert_eq!(keys_text(Keys::Key("F1"), true).as_deref(), Some("F1"));
        assert_eq!(keys_text(Keys::None, false), None);
    }
}
