//! The app's icons: one line-drawn set on a 24 grid, as the design system lists them (SystemIcons). One picture has one
//! meaning everywhere, so a screen takes its icon from here and never draws its own.

use leptos::prelude::*;

/// A day's own note.
pub const MEMO: &str = "M5 4h14v11l-5 5H5zM14 20v-5h5M8.5 8.5h7M8.5 12h4";
/// The punch clock.
pub const DEVICE: &str = "M6 3h12v18H6zM9 7h6v4H9zM12 15.5v.1";
/// The attendance system.
pub const SERVER: &str = "M4 5h16v6H4zM4 13h16v6H4zM8 8v.1M8 16v.1";
/// The phone.
pub const PHONE: &str = "M7 3h10v18H7zM11 18h2";
/// This computer.
pub const LAPTOP: &str = "M5 5h14v10H5zM3 19h18";
/// A person.
pub const USER: &str = "M12 4a4 4 0 1 0 0 8a4 4 0 0 0 0-8zM4 21a8 8 0 0 1 16 0";
/// A password.
pub const LOCK: &str = "M6 11h12v9H6zM9 11V8a3 3 0 0 1 6 0v3";
/// The workplace.
pub const OFFICE: &str = "M5 21V4h9v17M14 9h5v12M3 21h18M8 8h3M8 12h3M8 16h3";
/// «مزاحم نشو».
pub const MOON: &str = "M20 14.5A8.5 8.5 0 1 1 9.5 4a7 7 0 0 0 10.5 10.5z";
/// Left out of the balance.
pub const OUT_OF_BALANCE: &str = "M12 3a9 9 0 1 0 0 18a9 9 0 0 0 0-18zM7.5 12h9";
/// Notifications.
pub const BELL: &str = "M6 17V11a6 6 0 0 1 12 0v6l1.5 2h-15zM10 21.5h4";
/// A clock: today, an hour.
pub const TODAY: &str = "M12 3a9 9 0 1 0 0 18a9 9 0 0 0 0-18zM12 7v5l3 2";
/// The calendar.
pub const CAL: &str = "M4 6h16v14H4zM4 10h16M8 3v4M16 3v4";
/// Problems.
pub const PROB: &str = "M12 4l9 16H3zM12 10v4M12 17v.1";
/// Leave.
pub const LEAVE: &str = "M3 12a9 9 0 0 1 18 0zM12 12v6a2 2 0 0 0 4 0M12 3v0";
/// Excel and reports.
pub const XLS: &str = "M4 4h16v16H4zM4 9.5h16M4 15h16M10 4v16";
/// Settings.
pub const SET: &str = "M4 7h9M17 7h3M4 17h3M11 17h9M15 5v4M9 15v4";
/// Help.
pub const HELP: &str = "M12 3a9 9 0 1 0 0 18a9 9 0 0 0 0-18zM9.5 9.5a2.5 2.5 0 1 1 3.5 2.3c-.7.3-1 .8-1 1.7M12 16.8v.1";
/// About.
pub const INFO: &str = "M12 3a9 9 0 1 0 0 18a9 9 0 0 0 0-18zM12 11v5M12 8v.1";
/// The balance.
pub const BAL: &str = "M5 20v-7M12 20V5M19 20v-11";
/// Nothing here.
pub const INBOX: &str = "M4 13l3-8h10l3 8v6H4zM4 13h5l1 2h4l1-2h5";
/// Sync.
pub const SYNC: &str =
    "M20 11a8 8 0 0 0-14.5-4L4 9M4 4v5h5M4 13a8 8 0 0 0 14.5 4L20 15M20 20v-5h-5";
/// Report a problem.
pub const FLAG: &str = "M6 21V4h11l-2.5 4L17 12H6";
/// The widget.
pub const WIDGET: &str = "M4 5h9v8H4zM15 11h5v8h-9v-4";
/// Back.
pub const BACK: &str = "M5 12h14M13 6l6 6-6 6";
/// The next one (right to left).
pub const NEXT: &str = "M15 6l-6 6 6 6";
/// The one before.
pub const PREV: &str = "M9 6l6 6-6 6";
/// Close.
pub const X: &str = "M6 6l12 12M18 6L6 18";
/// Quick entry.
pub const BOLT: &str = "M13 3L5 14h6l-1 7 8-11h-6z";
/// A list.
pub const ROWS: &str = "M4 7h16M4 12h16M4 17h16";
/// Add.
pub const PLUS: &str = "M12 5v14M5 12h14";
/// A birthday.
pub const CAKE: &str =
    "M4 20h16v-8H4zM4 15c2 2 4 2 5.3 0c2 2 4 2 5.4 0c1.3 2 3 2 5.3 0M12 12V8M12 5v.1";
/// Done.
pub const CHECK: &str = "M5 12.5l4.5 4.5L19 7.500";
/// Waiting.
pub const WAIT: &str = "M7 4h10M7 20h10M8 4c0 5 8 6 8 16M16 4c0 5-8 6-8 16";
/// More.
pub const MORE: &str = "M6 12v.1M12 12v.1M18 12v.1";
/// Exchange.
pub const SWAP: &str = "M20 8H6M10 4L6 8l4 4M4 16h14M14 12l4 4-4 4";
/// Remote work.
pub const HOME: &str = "M4 11l8-7 8 7v9H4zM10 20v-5h4v5";
/// An overtime permit.
pub const OVERTIME: &str = "M20 12a8 8 0 1 1-8-8M12 8v4l3 2M18 3v6M15 6h6";
/// Edit.
pub const EDIT: &str = "M4 20h4L19 9l-4-4L4 16zM13 7l4 4";
/// Withdraw, delete.
pub const TRASH: &str = "M5 7h14M10 7V4h4v3M7 7l1 13h8l1-13";
/// The queue.
pub const STACK: &str = "M4 9l8-4 8 4-8 4zM4 13l8 4 8-4";
/// Search.
pub const SEARCH: &str = "M11 4a7 7 0 1 0 0 14a7 7 0 0 0 0-14zM16 16l4 4";
/// The month as a grid.
pub const GRID: &str = "M4 4h7v7H4zM13 4h7v7h-7zM4 13h7v7H4zM13 13h7v7h-7z";
/// Send it.
pub const SEND: &str = "M4 12l16-8-6 16-2.5-6.5z";
/// Save a file.
pub const DOWNLOAD: &str = "M12 4v11M7 10l5 5 5-5M5 20h14";
/// Choose a file.
pub const UPLOAD: &str = "M12 16V5M7 10l5-5 5 5M5 20h14";
/// Opens what is under it.
pub const DOWN: &str = "M7 10l5 5 5-5";
/// Hear it.
pub const PLAY: &str = "M8 5.5v13l10.5-6.5z";
/// Look at it.
pub const EYE: &str = "M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12zM12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6z";

/// One icon, in the color of the words beside it.
#[component]
pub fn Icon(d: &'static str) -> impl IntoView {
    view! {
        <svg class="ico" viewBox="0 0 24 24" aria-hidden="true">
            <path d=d></path>
        </svg>
    }
}

/// The closed shapes of an icon: the panes [`Duo`] fills.
fn panes(d: &str) -> String {
    d.split('M')
        .skip(1)
        .filter(|p| p.ends_with('z') && !p.contains(".1v") && !p.ends_with(".1z"))
        .map(|p| format!("M{p}"))
        .collect()
}

/// An icon in two layers: its closed shapes as a pane of clear glass, its lines on top. For the
/// screen that is open and for tiles; a plain [`Icon`] everywhere else.
#[component]
pub fn Duo(d: &'static str) -> impl IntoView {
    let p = panes(d);
    view! {
        <svg class="ico" viewBox="0 0 24 24" aria-hidden="true">
            {(!p.is_empty()).then(|| view! { <path class="pane" d=p></path> })}
            <path d=d></path>
        </svg>
    }
}

/// An icon on a tile of colored glass (`.ig`). `tone` is a color token's name without its dashes
/// (`accent`, `rejected`…).
#[component]
pub fn Tile(
    d: &'static str,
    tone: &'static str,
    #[prop(optional)] size: Option<u16>,
) -> impl IntoView {
    let size = size
        .map(|s| format!("; --iz: {s}px; --ir: {}px", s * 3 / 10))
        .unwrap_or_default();
    // Yellow and the light colors carry dark lines.
    let dark = matches!(tone, "day-leave");
    view! {
        <span class="ig" class:dark-ink=dark aria-hidden="true" style=format!("--ic: var(--tile-{tone}, var(--{tone})){size}")>
            <Duo d=d/>
        </span>
    }
}

/// A round pale one: a step's mark or a result, its glyph in the status color.
#[component]
pub fn Orb(d: &'static str, tone: &'static str, #[prop(default = 46)] size: u16) -> impl IntoView {
    view! {
        <span class="ig so" aria-hidden="true" style=format!("--tone: var(--{tone}); --iz: {size}px")>
            <Duo d=d/>
        </span>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_closed_shapes_are_filled() {
        assert_eq!(panes(LOCK), "M6 11h12v9H6z");
        assert_eq!(panes(CAL), "M4 6h16v14H4z");
        assert_eq!(panes(BACK), "");
        assert_eq!(panes(INFO), "M12 3a9 9 0 1 0 0 18a9 9 0 0 0 0-18z");
    }
}
