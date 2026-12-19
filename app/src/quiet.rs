//! The computer's own Do Not Disturb, for the profile's dot (asked 1405/09/28; the spec is the
//! phone repo's `docs/specs/2026-12-19-presence-dot-design.md`). Shown only: the system silences
//! its notifications by itself, and Shenavar changes nothing there. Read where there is a way to:
//! on Linux the running notification server's own state ([`device`]: dunst, mako, swaync, GNOME,
//! KDE Plasma), on Windows notifications turned off for all apps. Windows' Focus Assist and
//! Do Not Disturb, and macOS's Focus, have no public way to be read: false there.

/// Whether the computer's Do Not Disturb is on, as far as it can be told. Runs a command or two:
/// call it off the async threads. On Linux, whichever notification server runs is asked in its
/// own way (its name from `GetServerInformation`): dunst's pause, mako's `do-not-disturb` mode,
/// SwayNotificationCenter's DND, GNOME's «Do Not Disturb» (`show-banners` off), else the
/// notification spec's `Inhibited` property (KDE Plasma).
#[cfg(target_os = "linux")]
pub fn device() -> bool {
    match server().as_deref() {
        Some("dunst") => said("dunstctl", &["is-paused"]).is_some_and(|o| o == "true"),
        Some("mako") => said("makoctl", &["mode"])
            .is_some_and(|o| o.lines().any(|l| l.trim() == "do-not-disturb")),
        Some(s) if s.starts_with("SwayNotificationCenter") || s == "swaync" => {
            said("swaync-client", &["-D"]).is_some_and(|o| o == "true")
        }
        Some("gnome-shell") | None => said(
            "gsettings",
            &["get", "org.gnome.desktop.notifications", "show-banners"],
        )
        .is_some_and(|o| o == "false"),
        Some(_) => said(
            "gdbus",
            &[
                "call",
                "--session",
                "--dest",
                "org.freedesktop.Notifications",
                "--object-path",
                "/org/freedesktop/Notifications",
                "--method",
                "org.freedesktop.DBus.Properties.Get",
                "org.freedesktop.Notifications",
                "Inhibited",
            ],
        )
        // `(<true>,)`
        .is_some_and(|o| o.contains("true")),
    }
}

/// The notification server's name: `('dunst', 'knopwob', '1.12.2', '1.2')` → `dunst`.
#[cfg(target_os = "linux")]
fn server() -> Option<String> {
    let out = said(
        "gdbus",
        &[
            "call",
            "--session",
            "--dest",
            "org.freedesktop.Notifications",
            "--object-path",
            "/org/freedesktop/Notifications",
            "--method",
            "org.freedesktop.Notifications.GetServerInformation",
        ],
    )?;
    server_name(&out)
}

#[cfg(target_os = "linux")]
fn server_name(out: &str) -> Option<String> {
    let rest = &out[out.find('\'')? + 1..];
    Some(rest[..rest.find('\'')?].to_string())
}

/// What a command printed, trimmed, when it ran and succeeded.
#[cfg(target_os = "linux")]
fn said(program: &str, args: &[&str]) -> Option<String> {
    let o = std::process::Command::new(program)
        .args(args)
        .output()
        .ok()?;
    o.status
        .success()
        .then(|| String::from_utf8_lossy(&o.stdout).trim().to_string())
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    #[test]
    fn the_server_is_named_first() {
        assert_eq!(
            super::server_name("('dunst', 'knopwob', '1.12.2 (2025-03-05)', '1.2')").as_deref(),
            Some("dunst")
        );
        assert_eq!(super::server_name("()"), None);
    }
}

#[cfg(windows)]
pub fn device() -> bool {
    use std::os::windows::process::CommandExt;
    use std::process::Command;
    // No console window flashing up for it.
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    Command::new("reg")
        .args([
            "query",
            r"HKCU\Software\Microsoft\Windows\CurrentVersion\Notifications\Settings",
            "/v",
            "NOC_GLOBAL_SETTING_TOASTS_ENABLED",
        ])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .is_ok_and(|o| {
            o.status.success()
                && String::from_utf8_lossy(&o.stdout)
                    .split_whitespace()
                    .last()
                    .is_some_and(|v| v == "0x0")
        })
}

#[cfg(not(any(target_os = "linux", windows)))]
pub fn device() -> bool {
    false
}
