//! Shenavar: a native window (Tauri) around the Leptos UI in `ui/`, with `AppCore` behind
//! Tauri commands and a background sync.
//!
//! Dev, against the mock:  cargo run -p mock-elmosanat -- --mode sim   then, in app/:  cargo tauri dev
//! Debug builds keep their data in target/dev-data and use the mock's clock while the server is
//! local. `SHENAVAR_DATA_DIR` and `SHENAVAR_NOW` (`system`, `auto`, "1405/07/19 14:12") override.
//! A copy with `portable.txt` beside its exe (the Windows portable zip) keeps its data in `data/` there.
//!
//! The window starts hidden and is shown in `setup`, unless the OS started the app at login
//! (`--autostart`), the user asked for a quiet start, and there is a tray to reach it from.
//! Only one instance runs: starting it again shows the window. Closing the window hides it to
//! the tray while there is one (unless turned off in Settings); the tray's «خروج از برنامه» quits.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod commands;
mod quiet;
mod reminder;
mod update;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use anyhow::Context;
use app_core::{AppCore, Clock};
use store::Paths;
use tauri::{AppHandle, Emitter, Listener, Manager};
use tauri_plugin_autostart::ManagerExt;

/// The argument the OS autostart entry passes, to tell a start at login from one by the user.
const AUTOSTART_ARG: &str = "--autostart";

/// What a fresh install of a release build talks to: the build's `SHENAVAR_DEFAULT_SERVER` (the
/// release workflow takes it from the repository variable of that name). Without one, setup asks
/// for the address with an empty field. Debug builds keep `Config`'s default, the mock.
const DEFAULT_SERVER: Option<&str> = option_env!("SHENAVAR_DEFAULT_SERVER");

/// The file beside the exe that makes this copy portable; the Windows portable zip ships it.
const PORTABLE_MARKER: &str = "portable.txt";

/// `<exe dir>/data` when the portable marker sits beside the exe.
fn portable_dir() -> Option<PathBuf> {
    let dir = std::env::current_exe().ok()?.parent()?.to_path_buf();
    dir.join(PORTABLE_MARKER)
        .is_file()
        .then(|| dir.join("data"))
}

fn paths(portable: Option<&PathBuf>) -> anyhow::Result<Paths> {
    if let Some(dir) = std::env::var_os("SHENAVAR_DATA_DIR") {
        return Ok(Paths::in_dir(&PathBuf::from(dir)));
    }
    if cfg!(debug_assertions) {
        // Never mix dev runs against the mock with the real app's files.
        let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/dev-data");
        return Ok(Paths::in_dir(&dir));
    }
    if let Some(dir) = portable {
        return Ok(Paths::in_dir(dir));
    }
    Paths::discover().context("no home directory")
}

/// What the window opens with again: its size, its place, and whether it filled the screen.
const WINDOW_KEPT: tauri_plugin_window_state::StateFlags =
    tauri_plugin_window_state::StateFlags::SIZE
        .union(tauri_plugin_window_state::StateFlags::POSITION)
        .union(tauri_plugin_window_state::StateFlags::MAXIMIZED);

/// Syncs every `poll_minutes` while logged in; the UI refetches on `synced`. Optionally
/// notifies when syncing starts failing, and, once the system is reachable again (or first,
/// after the app starts), of remote days noted here but not yet entered there.
async fn poll(app: Arc<AppCore>, handle: AppHandle) {
    let mut failing = false;
    let mut reached = false;
    let accepted = Arc::new(tokio::sync::Notify::new());
    {
        let accepted = accepted.clone();
        handle.listen("disclaimer-accepted", move |_| accepted.notify_one());
    }
    loop {
        // Nothing syncs or notifies until the disclaimer is accepted (asked 1405/09/25).
        if !app.disclaimer_accepted().await {
            accepted.notified().await;
            continue;
        }
        if app.status().await.is_ok_and(|s| s.logged_in) {
            let error = app.sync().await.err().map(|e| e.code());
            let _ = handle.emit("synced", ());
            let config = app.config().await;
            if let Some(body) = reminder::sync_failure_notice(failing, error)
                && config.notify_sync_failure
            {
                let kept = reminder::Kept::new(
                    dto::NoticeKind::SyncFailed,
                    text::notice::list::SYNC_FAILED,
                    "",
                );
                reminder::keep(&handle, vec![kept]).await;
                reminder::notify(&handle, text::notice::sync::TITLE, body);
            }
            if error.is_none() && (!reached || failing) && config.notify_remote {
                match app.remote_not_entered().await {
                    Ok(days) => {
                        if let Some(body) = reminder::remote_notice(&days) {
                            let kept = days
                                .iter()
                                .map(|(d, _)| reminder::Kept {
                                    about: Some(*d),
                                    ..reminder::Kept::new(
                                        dto::NoticeKind::Remote,
                                        text::common::day_kind::TELEWORK,
                                        text::notice::list::REMOTE,
                                    )
                                })
                                .collect();
                            reminder::keep(&handle, kept).await;
                            reminder::notify(&handle, text::notice::remote::TITLE, &body);
                        }
                    }
                    Err(e) => tracing::warn!(error = %e, "remote days not checked"),
                }
            }
            for d in app.take_note_differs() {
                let (title, body) = reminder::differs_notice(&d);
                let kept = reminder::Kept::new(dto::NoticeKind::NoteDiffers, &title, &body);
                let kept = reminder::Kept {
                    about: Some(d.date),
                    ..kept
                };
                reminder::keep(&handle, vec![kept]).await;
                reminder::notify(&handle, &title, &body);
            }
            let decided = app.take_decisions();
            if config.notify_decisions
                && let Some((title, body)) = reminder::decisions_notice(&decided)
            {
                reminder::keep(&handle, reminder::decisions_kept(&decided)).await;
                reminder::notify(&handle, &title, &body);
            }
            reached |= error.is_none();
            failing = error.is_some();
        }
        let minutes = app.config().await.poll_minutes.max(1);
        tokio::time::sleep(Duration::from_secs(u64::from(minutes) * 60)).await;
    }
}

/// Listens for the linked phones, and has every screen read again when one brought something.
async fn links(app: Arc<AppCore>, handle: AppHandle) {
    app.links_open(true).await;
    loop {
        app.link_changed().await;
        let _ = handle.emit("changed", ());
    }
}

fn main() -> anyhow::Result<()> {
    let portable = portable_dir();
    let paths = paths(portable.as_ref())?;
    let log_dir = app_core::logging::log_dir(&paths);
    let _guard = app_core::logging::init(&log_dir).context("logging")?;

    let mut config = store::Config::load_or_default(&paths.config)?;
    if !paths.config.exists() && !cfg!(debug_assertions) {
        config.base_url = DEFAULT_SERVER.unwrap_or_default().into();
        config.save(&paths.config)?;
    }
    let now = std::env::var("SHENAVAR_NOW").unwrap_or_else(|_| {
        if cfg!(debug_assertions) {
            "auto"
        } else {
            "system"
        }
        .into()
    });
    let clock = Clock::choose(&now, &config.base_url)
        .context("SHENAVAR_NOW: expected system, auto or \"1405/07/19 14:12\"")?;

    let app = Arc::new(tauri::async_runtime::block_on(AppCore::open(
        paths.clone(),
        clock,
    ))?);
    tracing::info!(
        base_url = config.base_url,
        ?clock,
        portable = portable.is_some(),
        data = %paths.db.parent().unwrap_or(&paths.db).display(),
        "shenavar starting"
    );

    let at_login = std::env::args().any(|a| a == AUTOSTART_ARG);
    let poller = app.clone();
    let reminders = app.clone();
    let linked = app.clone();
    tauri::Builder::default()
        // First, so a second launch only shows this one's window.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            reminder::show_window(app)
        }))
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .arg(AUTOSTART_ARG)
                .build(),
        )
        .plugin(tauri_plugin_notification::init())
        // The window opens as large as it was left, where it was. Whether it opens at all, and its bar, are ours.
        .plugin({
            use tauri_plugin_window_state::Builder;
            let file = paths.config.with_file_name("window.json");
            Builder::new()
                .with_state_flags(WINDOW_KEPT)
                .with_filename(file.to_string_lossy())
                .build()
        })
        // The save and open dialogs for Excel (`commands::export_range`, `commands::pick_excel`); asked from Rust only.
        .plugin(tauri_plugin_dialog::init())
        // Updates from the private releases repo (`update.rs`; the key and address in tauri.conf.json).
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(update::Updater::new(portable.is_some()))
        .manage(commands::Shell {
            app,
            log_dir,
            shot: Default::default(),
            tray: Default::default(),
            sound: config.notify_sound.into(),
            quiet: config.do_not_disturb.into(),
            volume: config.sound_volume.clamp(1, 100).into(),
            tune: Default::default(),
            close_to_tray: config.close_to_tray.into(),
            shown: Default::default(),
            clear: config.clear_window,
            picked: Default::default(),
            clipboard: Default::default(),
        })
        .on_window_event(|window, event| {
            // Only the main window: the widget is its own window (its «×» hides it from the page).
            if window.label() != "main" {
                return;
            }
            // Its size and place are written as it is left, not only as Shenavar exits: the computer is
            // often shut down with it in the tray, which ends it with no exit of its own.
            if matches!(
                event,
                tauri::WindowEvent::CloseRequested { .. } | tauri::WindowEvent::Focused(false)
            ) {
                use tauri_plugin_window_state::AppHandleExt;
                if let Err(e) = window.app_handle().save_window_state(WINDOW_KEPT) {
                    tracing::debug!(error = %e, "window size not kept");
                }
            }
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                let shell = window.state::<commands::Shell>();
                let ordering = std::sync::atomic::Ordering::Relaxed;
                if shell.tray.load(ordering) && shell.close_to_tray.load(ordering) {
                    api.prevent_close();
                    reminder::hide_to_tray(window.app_handle());
                }
            }
        })
        .setup(move |tauri_app| {
            let handle = tauri_app.handle().clone();
            if portable.is_some() {
                // The login entry holds the exe's path, stale once the folder moves (another drive letter).
                let launch = handle.autolaunch();
                if launch.is_enabled().unwrap_or(false)
                    && let Err(e) = launch.enable()
                {
                    tracing::warn!(error = %e, "autostart entry not refreshed");
                }
            }
            tauri::async_runtime::spawn(poll(poller, handle.clone()));
            tauri::async_runtime::spawn(links(linked, handle.clone()));
            tauri::async_runtime::spawn(update::run(handle.clone()));
            // A missing tray (no AppIndicator support) must not stop the app.
            let tray = match reminder::build(&handle, reminders.clone()) {
                Ok(tray) => {
                    tauri::async_runtime::spawn(reminder::run(reminders, handle.clone(), tray));
                    true
                }
                Err(e) => {
                    tracing::warn!(error = %e, "no tray");
                    false
                }
            };
            let shell = tauri_app.state::<commands::Shell>();
            shell.tray.store(tray, std::sync::atomic::Ordering::Relaxed);
            // The sound chosen in the secret room (the punch clock unless one was).
            *shell.tune.lock().expect("not poisoned") =
                shell.sound_for(&config.sound, config.custom_sound.as_deref());
            commands::open_main(&handle, config.clear_window)?;
            // The bar chosen, before the window is first shown: it never changes under the user's eyes.
            let own_bar = config.title_bar == store::TitleBar::Shenavar;
            if let Err(e) = commands::apply_title_bar(&handle, own_bar) {
                tracing::warn!(error = %e, own_bar, "title bar not applied");
            }
            // A disclaimer still to accept always shows the window: nothing runs until it is.
            let quiet = at_login
                && config.start_hidden
                && tray
                && config.disclaimer_accepted >= dto::DISCLAIMER_REVISION;
            tracing::info!(at_login, quiet, "window");
            if !quiet {
                reminder::show_window(&handle);
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::status,
            commands::login,
            commands::logout,
            commands::pair_start,
            commands::pair_status,
            commands::pair_stop,
            commands::links,
            commands::unlink,
            update::update_status,
            update::update_check,
            update::update_install,
            commands::sync,
            commands::set_base_url,
            commands::connection_test,
            commands::set_accept_invalid_certs,
            commands::today,
            commands::toggle_widget,
            commands::show_main,
            commands::set_title_bar,
            commands::set_typed_arrival,
            commands::note,
            commands::note_side,
            commands::preview_note,
            commands::set_day_note,
            commands::set_skipped,
            commands::set_remote_day,
            commands::notices,
            commands::read_notices,
            commands::note_now,
            commands::set_tour_seen,
            commands::accept_disclaimer,
            commands::simulate_day,
            commands::quit,
            commands::set_clear_window,
            commands::reopen,
            commands::read_clipboard,
            commands::write_clipboard,
            commands::set_remote,
            commands::help,
            commands::profile,
            commands::simulate,
            commands::set_notifications,
            commands::set_do_not_disturb,
            commands::ping,
            commands::device_quiet,
            commands::set_period_start_day,
            commands::rules,
            commands::set_rules,
            commands::set_utc_offset,
            commands::notify_send_done,
            commands::set_women_day,
            commands::set_notify_options,
            commands::set_notify_birthdays,
            commands::set_birthday_options,
            commands::set_birthday_popup,
            commands::set_quick_times,
            commands::set_request_reason,
            commands::set_close_other_session,
            commands::set_remote_as_mission,
            commands::quick_fill,
            commands::preview_requests,
            commands::set_notify_sound,
            commands::play_sound,
            commands::set_sound_volume,
            commands::set_sound,
            commands::women_day_due,
            commands::close_women_day,
            commands::pick_sound,
            commands::set_notify_decisions,
            commands::set_poll_minutes,
            commands::startup,
            commands::set_startup,
            commands::set_close_to_tray,
            commands::month,
            commands::day,
            commands::issues,
            commands::leaves,
            commands::submit,
            commands::about,
            commands::export_month,
            commands::export_range,
            commands::save_period_report,
            commands::pick_excel,
            commands::import_preview,
            commands::import_apply,
            commands::open_contact,
            commands::reveal_own,
            commands::capture_window,
            commands::discard_screenshot,
            commands::report,
        ])
        .build(tauri::generate_context!())
        .context("tauri")?
        .run(|app, event| {
            // arboard asks for its clipboard to be dropped before the process ends.
            if let tauri::RunEvent::Exit = event {
                app.state::<commands::Shell>().drop_clipboard();
            }
            // macOS: clicking the Dock icon while the window is hidden in the tray.
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = event {
                reminder::show_window(app);
            }
        });
    Ok(())
}
