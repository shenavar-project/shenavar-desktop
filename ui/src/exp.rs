//! Experimental features (Settings → «آزمایشی»): things that aren't settled yet, and that the
//! user can turn on to try. Each one is remembered in this browser only, like the skin, and is
//! off unless it was switched on. `Ctx::exp` carries them, so every screen reacts at once.

/// Requests (the form and the list) live on the calendar instead of their own screen.
pub const REQUESTS: &str = "exp-requests-in-calendar";
/// Problems live on the calendar instead of their own screen.
pub const ISSUES: &str = "exp-issues-in-calendar";
/// The sidebar's Excel (Reports) link goes; the calendar's own Excel icon still opens it.
pub const EXCEL: &str = "exp-excel-hidden";
/// Where the title bar's experiment was kept, until it became a setting (`titlebar::adopt_old`).
pub const OLD_TITLEBAR: &str = "exp-shenavar-titlebar";

/// What is on, as every screen reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Exp {
    pub requests_in_calendar: bool,
    pub issues_in_calendar: bool,
    pub excel_hidden: bool,
}

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

/// Whether `key` was switched on (and not switched off again).
pub fn saved(key: &str) -> bool {
    storage()
        .and_then(|s| s.get_item(key).ok().flatten())
        .is_some_and(|v| v == "on")
}

/// Remembers `key`; off removes it, so a fresh install has nothing stored.
pub fn set(key: &str, on: bool) {
    if let Some(s) = storage() {
        let _ = if on {
            s.set_item(key, "on")
        } else {
            s.remove_item(key)
        };
    }
}

impl Exp {
    pub fn load() -> Exp {
        Exp {
            requests_in_calendar: saved(REQUESTS),
            issues_in_calendar: saved(ISSUES),
            excel_hidden: saved(EXCEL),
        }
    }

    /// How many are on (Settings' headline).
    pub fn count(self) -> u8 {
        u8::from(self.requests_in_calendar)
            + u8::from(self.issues_in_calendar)
            + u8::from(self.excel_hidden)
    }
}
