//! The window's layout (Settings → «چیدمان»): what lives in the calendar, and what has a place of
//! its own on the sidebar. Each choice is remembered in this browser only, like the skin, and is on
//! unless it was switched off (since the redesign, 1405/10/07; before, each was an experiment that
//! was off until tried, and off was not stored). `Ctx::exp` carries them, so every screen reacts at once.

/// Requests (the form and the list) live on the calendar instead of their own screen.
pub const REQUESTS: &str = "exp-requests-in-calendar";
/// Problems live on the calendar instead of their own screen.
pub const ISSUES: &str = "exp-issues-in-calendar";
/// The sidebar's Excel (Reports) link goes; the calendar's own Excel icon still opens it.
pub const EXCEL: &str = "exp-excel-hidden";
/// Where the title bar's experiment was kept, until it became a setting (`titlebar::adopt_old`).
pub const OLD_TITLEBAR: &str = "exp-shenavar-titlebar";

/// What is on, as every screen reads it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Exp {
    pub requests_in_calendar: bool,
    pub issues_in_calendar: bool,
    pub excel_hidden: bool,
}

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

/// Whether `key` is on: what was chosen, else on.
pub fn saved(key: &str) -> bool {
    on(storage()
        .and_then(|s| s.get_item(key).ok().flatten())
        .as_deref())
}

fn on(stored: Option<&str>) -> bool {
    stored != Some("off")
}

/// Remembers `key`, off as well as on.
pub fn set(key: &str, on: bool) {
    if let Some(s) = storage() {
        let _ = s.set_item(key, if on { "on" } else { "off" });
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

#[cfg(test)]
mod tests {
    use super::on;

    #[test]
    fn on_until_switched_off() {
        assert!(on(None));
        assert!(on(Some("on")));
        assert!(!on(Some("off")));
    }
}
