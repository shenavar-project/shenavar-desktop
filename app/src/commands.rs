//! Tauri commands over `AppCore`, one per UI call (`ui/src/api.rs`). Every result is a `dto`
//! type; every error an `ErrorDto`. Argument names are snake_case on both sides. The login
//! password, the report note and the screenshot are never logged.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use app_core::service::parse_date;
use app_core::{AppCore, AppError};
use base64::Engine;
use dto::{
    DayDetailDto, DiagnosticsDto, ErrorDto, IssuesDto, LeavesDto, MonthDto, NotedNowDto,
    ScreenshotDto, StatusDto, TodayDto,
};
use tauri::{AppHandle, Emitter, Manager, State, Webview};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_dialog::DialogExt;

pub struct Shell {
    pub app: Arc<AppCore>,
    pub log_dir: PathBuf,
    /// The window picture taken for the report dialog that is open, until it is sent or closed.
    pub shot: Mutex<Option<Vec<u8>>>,
    /// The tray icon was built (set once, in `setup`).
    pub tray: AtomicBool,
    /// Notifications play the punch clock (config `notify_sound`, kept here for `notify`).
    pub sound: AtomicBool,
    /// «مزاحم نشو» (config `do_not_disturb`, kept here for `notify`): no notification shows.
    pub quiet: AtomicBool,
    /// …at this volume, percent (config `sound_volume`).
    pub volume: AtomicU8,
    /// …this sound (config `sound`, `custom_sound`).
    pub tune: Mutex<sound::Sound>,
    /// Closing the window hides it to the tray (config `close_to_tray`, read in the close handler).
    pub close_to_tray: AtomicBool,
    /// Bumped each time the window is shown, so a hide still fading out knows to stop.
    pub shown: AtomicU64,
    /// This session's windows are see-through (config `clear_window` when it started: `see_through`).
    pub clear: bool,
    /// The workbook picked for import (`pick_excel`), kept here under its token so the UI
    /// names it instead of sending its bytes with every preview. Only the last one is kept.
    pub picked: Mutex<Option<(u32, Arc<Vec<u8>>)>>,
    /// The clipboard, opened on first use by the right-click menu (`read_clipboard`). Kept open:
    /// on Linux what this app copied stays on the clipboard only while it is.
    pub clipboard: Mutex<Option<arboard::Clipboard>>,
}

impl Shell {
    /// Runs `f` on the clipboard, opening it the first time.
    fn with_clipboard<T>(
        &self,
        f: impl FnOnce(&mut arboard::Clipboard) -> Result<T, arboard::Error>,
    ) -> Result<T, arboard::Error> {
        let mut held = self.clipboard.lock().expect("not poisoned");
        if held.is_none() {
            *held = Some(arboard::Clipboard::new()?);
        }
        f(held.as_mut().expect("just opened"))
    }

    /// Closes the clipboard (at exit, as arboard asks).
    pub fn drop_clipboard(&self) {
        if let Ok(mut held) = self.clipboard.lock() {
            held.take();
        }
    }

    /// The picked workbook `token` names, or `bytes` as given (older callers).
    fn workbook(&self, token: Option<u32>, bytes: Option<Vec<u8>>) -> Res<Arc<Vec<u8>>> {
        match token {
            Some(t) => self
                .picked
                .lock()
                .expect("not poisoned")
                .as_ref()
                .filter(|(k, _)| *k == t)
                .map(|(_, b)| b.clone())
                .ok_or_else(|| ErrorDto {
                    version: dto::DTO_VERSION,
                    code: dto::ErrorCode::BadRequest,
                    message: text::files::problem::GONE.into(),
                }),
            None => Ok(Arc::new(bytes.unwrap_or_default())),
        }
    }
}

impl Shell {
    /// Where the sound file goes for the players that need one: next to the database.
    pub fn sound_dir(&self) -> PathBuf {
        let db = &self.app.paths().db;
        db.parent()
            .map_or_else(|| PathBuf::from("."), PathBuf::from)
    }

    /// Where the user's own sounds are kept, converted (`sound::import`).
    pub fn custom_dir(&self) -> PathBuf {
        self.sound_dir().join("sounds")
    }

    /// The sound `id` names (a built-in one, or `custom` for the user's file `custom`), falling
    /// back to the punch clock.
    pub fn sound_for(&self, id: &str, custom: Option<&str>) -> sound::Sound {
        match (sound::Preset::from_id(id), custom) {
            (Some(p), _) => sound::Sound::Preset(p),
            (None, Some(file)) if id == "custom" => {
                sound::Sound::Custom(self.custom_dir().join(file))
            }
            _ => sound::Sound::default(),
        }
    }

    /// Plays `sound` at the chosen volume.
    pub fn play(&self, sound: &sound::Sound) {
        sound::play(
            &self.sound_dir(),
            sound,
            self.volume.load(Ordering::Relaxed),
        );
    }

    /// The sound notifications play now.
    pub fn tune(&self) -> sound::Sound {
        self.tune.lock().expect("not poisoned").clone()
    }
}

type Res<T> = Result<T, ErrorDto>;

fn dto(e: AppError) -> ErrorDto {
    e.to_dto()
}

fn internal(message: impl Into<String>) -> ErrorDto {
    ErrorDto {
        version: dto::DTO_VERSION,
        code: dto::ErrorCode::Internal,
        message: message.into(),
    }
}

#[tauri::command(rename_all = "snake_case")]
pub async fn status(s: State<'_, Shell>) -> Res<StatusDto> {
    s.app.status().await.map_err(dto)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn login(
    s: State<'_, Shell>,
    username: String,
    password: String,
    force: Option<bool>,
) -> Res<StatusDto> {
    s.app
        .login_with(&username, &password, force.unwrap_or(false))
        .await
        .map_err(dto)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn logout(s: State<'_, Shell>) -> Res<StatusDto> {
    s.app.logout().await.map_err(dto)?;
    s.app.status().await.map_err(dto)
}

/// A QR code that signs the user's phone in (Settings → حساب). The desktop listens on the LAN
/// until one phone takes it or it expires; the code holds a one-time key, never the password.
#[tauri::command(rename_all = "snake_case")]
pub async fn pair_start(s: State<'_, Shell>) -> Res<dto::PairOfferDto> {
    s.app.pair_start().await.map_err(dto)
}

#[tauri::command(rename_all = "snake_case")]
pub fn pair_status(s: State<'_, Shell>) -> dto::PairStatusDto {
    s.app.pair_status()
}

#[tauri::command(rename_all = "snake_case")]
pub fn pair_stop(s: State<'_, Shell>) {
    s.app.pair_stop();
}

/// The phones that keep the same notes over the LAN (`AppCore::links_open` listens for them).
#[tauri::command(rename_all = "snake_case")]
pub fn links(s: State<'_, Shell>) -> dto::LinksDto {
    s.app.links()
}

/// Ends the link with one phone; what it already has stays there.
#[tauri::command(rename_all = "snake_case")]
pub async fn unlink(s: State<'_, Shell>, id: String) -> Res<dto::LinksDto> {
    s.app.unlink(&id).await.map_err(dto)
}

/// A failed sync is reported in `last_error`; the cache is unchanged.
#[tauri::command(rename_all = "snake_case")]
pub async fn sync(s: State<'_, Shell>) -> Res<StatusDto> {
    // Nothing is read from the system until the disclaimer is accepted (asked 1405/09/25).
    if s.app.disclaimer_accepted().await {
        let _ = s.app.sync().await;
    }
    s.app.status().await.map_err(dto)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn connection_test(
    s: State<'_, Shell>,
    base_url: String,
    username: String,
) -> Res<dto::ConnectionTestDto> {
    Ok(s.app.connection_test(&base_url, &username).await)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn set_base_url(s: State<'_, Shell>, base_url: String) -> Res<StatusDto> {
    s.app.set_base_url(&base_url).await.map_err(dto)?;
    s.app.status().await.map_err(dto)
}

/// Opens the widget window (`ui::widget`), or puts it away: the title bar's button and the tray's
/// «ویجت امروز».
#[tauri::command]
pub async fn toggle_widget(app: AppHandle, s: State<'_, Shell>) -> Res<()> {
    // Today's figures stay out of view until the disclaimer is accepted (our title bar's panes
    // button is there on the disclaimer too).
    if s.app.disclaimer_accepted().await {
        crate::reminder::toggle_widget(&app);
    }
    Ok(())
}

/// The widget's «باز» button: the main window comes forward, back from the tray too.
#[tauri::command]
pub fn show_main(app: AppHandle) {
    crate::reminder::show_window(&app);
}

/// Gives the main window to Shenavar's title bar (`ours`: `ui::titlebar` draws it) or to the
/// system's. Windows and Linux take the decorations off or put them back; macOS keeps its traffic
/// lights either way and lays the page under them (`Overlay`) or below its own bar (`Visible`).
/// `main` calls it before the window is first shown, so it opens with the right bar.
pub fn apply_title_bar(app: &AppHandle, ours: bool) -> tauri::Result<()> {
    let Some(win) = app.get_webview_window("main") else {
        return Ok(());
    };
    #[cfg(target_os = "macos")]
    win.set_title_bar_style(if ours {
        tauri::TitleBarStyle::Overlay
    } else {
        tauri::TitleBarStyle::Visible
    })?;
    #[cfg(not(target_os = "macos"))]
    win.set_decorations(!ours)?;
    Ok(())
}

/// The main window, as tauri.conf.json describes it. With the look «شفاف» (`clear`) the desktop shows
/// through it, blurred where the system can do that (acrylic on Windows, vibrancy on macOS; on Linux it is
/// up to the compositor). A window is see-through from its start or never, so another choice waits for the
/// next one (`reopen`).
pub fn open_main(app: &AppHandle, clear: bool) -> tauri::Result<()> {
    let config = app
        .config()
        .app
        .windows
        .first()
        .cloned()
        .unwrap_or_default();
    see_through(
        tauri::WebviewWindowBuilder::from_config(app, &config)?,
        clear,
    )
    .build()?;
    Ok(())
}

/// Makes a window of ours see-through, and tells its page (`ui::app::apply_clear`).
pub fn see_through<'a, M: Manager<tauri::Wry>>(
    window: tauri::WebviewWindowBuilder<'a, tauri::Wry, M>,
    clear: bool,
) -> tauri::WebviewWindowBuilder<'a, tauri::Wry, M> {
    if !clear {
        return window;
    }
    let window = window
        .transparent(true)
        .initialization_script("window.__SHENAVAR_CLEAR__ = true;");
    #[cfg(any(windows, target_os = "macos"))]
    let window = {
        use tauri::window::{Effect, EffectsBuilder};
        #[cfg(windows)]
        let effect = Effect::Acrylic;
        #[cfg(target_os = "macos")]
        let effect = Effect::UnderWindowBackground;
        window.effects(EffectsBuilder::new().effect(effect).build())
    };
    window
}

/// The look «شفاف» was picked (`on`), or another one: how the window opens from the next start on.
#[tauri::command(rename_all = "snake_case")]
pub async fn set_clear_window(
    app: AppHandle,
    s: State<'_, Shell>,
    on: bool,
) -> Res<dto::StartupDto> {
    s.app.set_clear_window(on).await.map_err(dto)?;
    startup_dto(&app, &s).await
}

/// Closes Shenavar and opens it again, for what only a new window can have.
#[tauri::command]
pub fn reopen(app: AppHandle) {
    tracing::info!("reopening");
    // A whole exit first (`restart` on this thread would skip it): the window's size is written there.
    app.request_restart();
}

/// Settings → «نوار عنوان»: Shenavar's bar (`ours`) or the system's, at once and from now on.
#[tauri::command(rename_all = "snake_case")]
pub async fn set_title_bar(
    app: AppHandle,
    s: State<'_, Shell>,
    ours: bool,
) -> Res<dto::StartupDto> {
    s.app.set_title_bar(ours).await.map_err(dto)?;
    apply_title_bar(&app, ours).map_err(|e| internal(e.to_string()))?;
    tracing::info!(ours, "title bar set");
    startup_dto(&app, &s).await
}

#[tauri::command(rename_all = "snake_case")]
pub async fn today(s: State<'_, Shell>) -> Res<TodayDto> {
    s.app.today().await.map_err(dto)
}

async fn startup_dto(app: &AppHandle, s: &Shell) -> Res<dto::StartupDto> {
    Ok(dto::StartupDto {
        version: dto::DTO_VERSION,
        at_login: app
            .autolaunch()
            .is_enabled()
            .map_err(|e| internal(e.to_string()))?,
        hidden: s.app.config().await.start_hidden,
        tray: s.tray.load(Ordering::Relaxed),
        close_to_tray: s.close_to_tray.load(Ordering::Relaxed),
        own_title_bar: s.app.config().await.title_bar == store::TitleBar::Shenavar,
        clear_window: s.app.config().await.clear_window,
        clear_now: s.clear,
    })
}

/// Whether closing the window keeps Shenavar running in the tray.
#[tauri::command(rename_all = "snake_case")]
pub async fn set_close_to_tray(
    app: AppHandle,
    s: State<'_, Shell>,
    on: bool,
) -> Res<dto::StartupDto> {
    s.app.set_close_to_tray(on).await.map_err(dto)?;
    s.close_to_tray.store(on, Ordering::Relaxed);
    tracing::info!(on, "close to tray set");
    startup_dto(&app, &s).await
}

/// Whether Shenavar starts at login (the OS entry is the record), and quietly.
#[tauri::command(rename_all = "snake_case")]
pub async fn startup(app: AppHandle, s: State<'_, Shell>) -> Res<dto::StartupDto> {
    startup_dto(&app, &s).await
}

/// Adds or removes the OS autostart entry; `hidden` keeps such a start in the tray.
#[tauri::command(rename_all = "snake_case")]
pub async fn set_startup(
    app: AppHandle,
    s: State<'_, Shell>,
    at_login: bool,
    hidden: bool,
) -> Res<dto::StartupDto> {
    let launch = app.autolaunch();
    let fail = |e: tauri_plugin_autostart::Error| internal(e.to_string());
    // Only change what differs: removing an entry that isn't there can fail on some systems.
    if launch.is_enabled().map_err(fail)? != at_login {
        if at_login {
            launch.enable().map_err(fail)?;
        } else {
            launch.disable().map_err(fail)?;
        }
    }
    s.app.set_start_hidden(hidden).await.map_err(dto)?;
    tracing::info!(at_login, hidden, "startup set");
    startup_dto(&app, &s).await
}

/// A heads-up `before_minutes` ahead of the leave time (0 = none); a notice when syncing fails.
#[tauri::command(rename_all = "snake_case")]
pub async fn set_notify_options(
    s: State<'_, Shell>,
    before_minutes: u32,
    sync_failure: bool,
) -> Res<StatusDto> {
    s.app
        .set_notify_options(before_minutes, sync_failure)
        .await
        .map_err(dto)
}

/// The rules in effect and `policy.toml`'s (Settings «قوانین»).
#[tauri::command(rename_all = "snake_case")]
pub async fn rules(s: State<'_, Shell>) -> Res<dto::RulesDto> {
    Ok(s.app.rules().await)
}

/// Takes `rules` as the rules in effect (only what differs from `policy.toml` is kept).
#[tauri::command(rename_all = "snake_case")]
pub async fn set_rules(
    app: AppHandle,
    s: State<'_, Shell>,
    rules: dto::RuleSetDto,
) -> Res<dto::RulesDto> {
    let r = s.app.set_rules(&rules).await.map_err(dto)?;
    // Every figure may have changed, the tray's exit time too.
    let _ = app.emit("changed", ());
    Ok(r)
}

/// A batch sent in the background finished: a native notification with its result, unless the
/// window is in view (the pill there says it already). Never sends anything.
#[tauri::command(rename_all = "snake_case")]
pub async fn notify_send_done(app: AppHandle, title: String, body: String) -> Res<()> {
    // The answer to the user's own sending: shown under «مزاحم نشو» too.
    if !in_view(&app) {
        crate::reminder::tell(&app, &title, &body);
    }
    Ok(())
}

/// The main window is shown, focused and not minimized: what it says needs no notification.
pub fn in_view(app: &AppHandle) -> bool {
    app.get_webview_window("main").is_some_and(|w| {
        w.is_visible().unwrap_or(false)
            && w.is_focused().unwrap_or(false)
            && !w.is_minimized().unwrap_or(false)
    })
}

/// The clock's offset from UTC in minutes, or `None` for the computer's time zone.
#[tauri::command(rename_all = "snake_case")]
pub async fn set_utc_offset(
    app: AppHandle,
    s: State<'_, Shell>,
    minutes: Option<i32>,
) -> Res<StatusDto> {
    let r = s.app.set_utc_offset(minutes).await.map_err(dto)?;
    // Today's times and the tray's clock move with it.
    let _ = app.emit("changed", ());
    Ok(r)
}

/// The women's day off: whether it applies, whether to remind of it, and how many days before
/// the period's end.
#[tauri::command(rename_all = "snake_case")]
pub async fn set_women_day(
    s: State<'_, Shell>,
    on: bool,
    notify: bool,
    days_before: u32,
) -> Res<StatusDto> {
    s.app
        .set_women_day(on, notify, days_before)
        .await
        .map_err(dto)
}

/// Periods start on this day of the month (1..=29; 21 = the system's pay period).
#[tauri::command(rename_all = "snake_case")]
pub async fn set_period_start_day(s: State<'_, Shell>, day: u8) -> Res<StatusDto> {
    s.app.set_period_start_day(day).await.map_err(dto)
}

/// Whether to notify of colleagues' birthdays (on the day, and ahead for remembered ones).
#[tauri::command(rename_all = "snake_case")]
pub async fn set_notify_birthdays(s: State<'_, Shell>, on: bool) -> Res<StatusDto> {
    s.app.set_notify_birthdays(on).await.map_err(dto)
}

/// Whether the colleagues' birthday card opens by itself (config `birthday_popup`).
#[tauri::command(rename_all = "snake_case")]
pub async fn set_birthday_popup(s: State<'_, Shell>, on: bool) -> Res<StatusDto> {
    s.app.set_birthday_popup(on).await.map_err(dto)
}

/// Days ahead to remind of a colleague's birthday (0 = on the day), and the user's own.
#[tauri::command(rename_all = "snake_case")]
pub async fn set_birthday_options(
    s: State<'_, Shell>,
    days_before: u32,
    own: bool,
) -> Res<StatusDto> {
    s.app
        .set_birthday_options(days_before, own)
        .await
        .map_err(dto)
}

/// «ثبت سریع»'s entry and exit for a day with no times.
#[tauri::command(rename_all = "snake_case")]
pub async fn set_quick_times(s: State<'_, Shell>, entry: i32, exit: i32) -> Res<StatusDto> {
    s.app
        .set_quick_times(domain::Minutes(entry), domain::Minutes(exit))
        .await
        .map_err(dto)
}

/// Whether signing in ends the user's session elsewhere instead of asking.
#[tauri::command(rename_all = "snake_case")]
pub async fn set_close_other_session(s: State<'_, Shell>, on: bool) -> Res<StatusDto> {
    s.app.set_close_other_session(on).await.map_err(dto)
}

/// Whether a remote day goes to the new system as a mission rather than its entry and exit.
#[tauri::command(rename_all = "snake_case")]
pub async fn set_remote_as_mission(s: State<'_, Shell>, on: bool) -> Res<StatusDto> {
    s.app.set_remote_as_mission(on).await.map_err(dto)
}

/// The reason put on every manual punch request (empty: the default).
#[tauri::command(rename_all = "snake_case")]
pub async fn set_request_reason(s: State<'_, Shell>, text: String) -> Res<StatusDto> {
    s.app.set_request_reason(&text).await.map_err(dto)
}

/// «ثبت سریع» for a period: proposals for the confirm dialog, nothing sent.
#[tauri::command(rename_all = "snake_case")]
pub async fn quick_fill(s: State<'_, Shell>, year: i32, month: u8) -> Res<dto::QuickFillDto> {
    s.app.quick_fill(year, month).await.map_err(dto)
}

/// What a list of requests would do once in the system (the confirm dialog, before sending).
#[tauri::command(rename_all = "snake_case")]
pub async fn preview_requests(
    s: State<'_, Shell>,
    requests: Vec<dto::RequestDto>,
    strict: bool,
) -> Res<dto::RequestPreviewDto> {
    s.app.preview_requests(&requests, strict).await.map_err(dto)
}

/// Whether notifications sound like a punch clock.
#[tauri::command(rename_all = "snake_case")]
pub async fn set_notify_sound(s: State<'_, Shell>, on: bool) -> Res<StatusDto> {
    let status = s.app.set_notify_sound(on).await.map_err(dto)?;
    s.sound.store(on, Ordering::Relaxed);
    Ok(status)
}

/// Whether to notify when the system approves or rejects a request.
#[tauri::command(rename_all = "snake_case")]
pub async fn set_accept_invalid_certs(s: State<'_, Shell>, on: bool) -> Res<StatusDto> {
    s.app.set_accept_invalid_certs(on).await.map_err(dto)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn set_notify_decisions(s: State<'_, Shell>, on: bool) -> Res<StatusDto> {
    s.app.set_notify_decisions(on).await.map_err(dto)
}

/// Plays a notification sound once, to hear it: `id` (a built-in one, or `custom`), or the one
/// chosen.
#[tauri::command(rename_all = "snake_case")]
pub async fn play_sound(s: State<'_, Shell>, id: Option<String>) -> Res<()> {
    let tune = match id {
        Some(id) => {
            let custom = s.app.config().await.custom_sound;
            s.sound_for(&id, custom.as_deref())
        }
        None => s.tune(),
    };
    s.play(&tune);
    Ok(())
}

/// The lotus popup's reminder, when the women's day is still to take and the period ends soon.
#[tauri::command(rename_all = "snake_case")]
pub async fn women_day_due(s: State<'_, Shell>) -> Res<Option<dto::WomenDayDto>> {
    s.app.women_day_due().await.map_err(dto)
}

/// The lotus popup was closed for the period `key` names.
#[tauri::command(rename_all = "snake_case")]
pub async fn close_women_day(s: State<'_, Shell>, key: String) -> Res<()> {
    s.app.close_women_day(&key).await.map_err(dto)
}

/// Chooses the sound notifications play (the secret room): a built-in one, or `custom`.
#[tauri::command(rename_all = "snake_case")]
pub async fn set_sound(s: State<'_, Shell>, id: String) -> Res<StatusDto> {
    let status = s.app.set_sound(&id).await.map_err(dto)?;
    let custom = s.app.config().await.custom_sound;
    let tune = s.sound_for(&id, custom.as_deref());
    *s.tune.lock().expect("not poisoned") = tune.clone();
    s.play(&tune);
    Ok(status)
}

/// The extensions of the sound files the secret room takes (`sound::import`).
const SOUND_EXTENSIONS: [&str; 9] = [
    "mp3", "wav", "ogg", "oga", "flac", "m4a", "aac", "aif", "aiff",
];

/// Asks for a sound file (the system's open dialog, sound files only), converts it to WAV, keeps
/// it in `<data dir>/sounds/` and chooses it; then plays it. `None` when the dialog is closed.
#[tauri::command(rename_all = "snake_case")]
pub async fn pick_sound(app: AppHandle, s: State<'_, Shell>) -> Res<Option<StatusDto>> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let mut dialog = app
        .dialog()
        .file()
        .set_title(text::files::dialog::PICK_SOUND)
        .add_filter(text::files::dialog::SOUND, &SOUND_EXTENSIONS);
    if let Some(dir) = dirs_music() {
        dialog = dialog.set_directory(dir);
    }
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    dialog.pick_file(move |picked| {
        let _ = tx.send(picked);
    });
    let Some(picked) = rx.await.ok().flatten() else {
        return Ok(None);
    };
    let path = picked
        .into_path()
        .map_err(|e| internal(format!("the picked file has no path: {e}")))?;
    let bad = |message: &str| ErrorDto {
        version: dto::DTO_VERSION,
        code: dto::ErrorCode::BadRequest,
        message: message.into(),
    };
    let name = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let extension = path.extension().map(|e| e.to_string_lossy().to_lowercase());
    let custom_dir = s.custom_dir();
    let sound_dir = s.sound_dir();
    let file = tokio::task::spawn_blocking(
        move || -> Result<Result<String, &'static str>, std::io::Error> {
            if std::fs::metadata(&path)?.len() > sound::MAX_IMPORT_BYTES as u64 {
                return Ok(Err(text::files::problem::SOUND_TOO_BIG));
            }
            let bytes = std::fs::read(&path)?;
            let wav = match sound::import(&bytes, extension.as_deref()) {
                Ok(w) => w,
                Err(sound::ImportError::Silent) => {
                    return Ok(Err(text::files::problem::NO_SOUND));
                }
                Err(sound::ImportError::TooBig) => {
                    return Ok(Err(text::files::problem::SOUND_TOO_BIG));
                }
                Err(sound::ImportError::Unreadable(e)) => {
                    tracing::warn!(error = %e, "sound file not read");
                    return Ok(Err(text::files::problem::SOUND_UNREAD));
                }
            };
            let file = sound::custom_name(&wav);
            std::fs::create_dir_all(&custom_dir)?;
            let tmp = custom_dir.join(format!("{file}.tmp"));
            std::fs::write(&tmp, &wav)?;
            std::fs::rename(&tmp, custom_dir.join(&file))?;
            // The sound picked before, and its copies at each volume, aren't needed any more.
            let stem = file.trim_end_matches(".wav");
            for dir in [&custom_dir, &sound_dir] {
                for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
                    let n = entry.file_name().to_string_lossy().into_owned();
                    if n.starts_with("custom-") && n.ends_with(".wav") && !n.starts_with(stem) {
                        let _ = std::fs::remove_file(entry.path());
                    }
                }
            }
            Ok(Ok(file))
        },
    )
    .await
    .map_err(|e| internal(e.to_string()))?
    .map_err(|e| internal(format!("keeping the sound: {e}")))?
    .map_err(bad)?;
    let status = s.app.set_custom_sound(&file, &name).await.map_err(dto)?;
    let tune = sound::Sound::Custom(s.custom_dir().join(&file));
    *s.tune.lock().expect("not poisoned") = tune.clone();
    s.play(&tune);
    Ok(Some(status))
}

/// The user's music folder, where a sound file most likely is.
fn dirs_music() -> Option<PathBuf> {
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })?;
    let music = PathBuf::from(home).join("Music");
    music.is_dir().then_some(music)
}

/// The punch clock's loudness, percent.
#[tauri::command(rename_all = "snake_case")]
pub async fn set_sound_volume(s: State<'_, Shell>, percent: u8) -> Res<StatusDto> {
    let status = s.app.set_sound_volume(percent).await.map_err(dto)?;
    s.volume.store(percent, Ordering::Relaxed);
    Ok(status)
}

/// Minutes between background syncs.
#[tauri::command(rename_all = "snake_case")]
pub async fn set_poll_minutes(s: State<'_, Shell>, minutes: u32) -> Res<StatusDto> {
    s.app.set_poll_minutes(minutes).await.map_err(dto)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn set_notifications(s: State<'_, Shell>, on: bool) -> Res<StatusDto> {
    s.app.set_notifications(on).await.map_err(dto)
}

/// «مزاحم نشو» (asked 1405/09/28): the core keeps it; `reminder::notify` holds every notification
/// back while it is on, and the profile's dot is red.
#[tauri::command(rename_all = "snake_case")]
pub async fn set_do_not_disturb(app: AppHandle, s: State<'_, Shell>, on: bool) -> Res<StatusDto> {
    let status = s.app.set_do_not_disturb(on).await.map_err(dto)?;
    s.quiet.store(on, Ordering::Relaxed);
    // The tray's tick follows.
    let _ = app.emit("quiet-changed", ());
    Ok(status)
}

/// Whether the system answers now, without signing in (the profile's dot, between syncs).
#[tauri::command]
pub async fn ping(s: State<'_, Shell>) -> Res<StatusDto> {
    s.app.ping().await.map_err(dto)
}

/// The computer's own Do Not Disturb, where it can be read (`quiet::device`): the dot only.
#[tauri::command]
pub async fn device_quiet() -> bool {
    tauri::async_runtime::spawn_blocking(crate::quiet::device)
        .await
        .unwrap_or(false)
}

/// `at`: minutes since midnight, or `None` to forget the typed arrival.
#[tauri::command(rename_all = "snake_case")]
pub async fn set_typed_arrival(
    app: AppHandle,
    s: State<'_, Shell>,
    at: Option<i32>,
) -> Res<TodayDto> {
    let today = s
        .app
        .set_typed_arrival(at.map(domain::Minutes))
        .await
        .map_err(dto)?;
    let _ = app.emit("changed", ());
    Ok(today)
}

/// Notes now as today's arrival (`arrival`) or departure, as the tray's «ورودم: الان» does, for
/// the window's right-click menu. Local only, never sent. When it can't, says why (the tray's
/// own reasons) instead of failing.
#[tauri::command(rename_all = "snake_case")]
pub async fn note_now(app: AppHandle, s: State<'_, Shell>, arrival: bool) -> Res<NotedNowDto> {
    if !s.app.disclaimer_accepted().await {
        return Ok(NotedNowDto {
            version: dto::DTO_VERSION,
            noted: false,
            text: text::errors::phone_note::ACCEPT_FIRST.into(),
        });
    }
    let kind = if arrival {
        domain::PunchKind::In
    } else {
        domain::PunchKind::Out
    };
    let today = s.app.today().await.map_err(dto)?;
    if let Some(why) = crate::reminder::cannot_note(kind, &today) {
        return Ok(NotedNowDto {
            version: dto::DTO_VERSION,
            noted: false,
            text: why.to_string(),
        });
    }
    let today = s.app.note_now(kind).await.map_err(dto)?;
    let _ = app.emit("changed", ());
    Ok(NotedNowDto {
        version: dto::DTO_VERSION,
        noted: true,
        text: crate::reminder::noted_line(kind, &today),
    })
}

/// The disclaimer of `revision` was accepted (config `disclaimer_accepted`): the window opens up,
/// and syncing and notifications start.
#[tauri::command]
pub async fn accept_disclaimer(
    s: State<'_, Shell>,
    app: AppHandle,
    revision: u32,
) -> Res<StatusDto> {
    let status = s.app.accept_disclaimer(revision).await.map_err(dto)?;
    // The poll loop waited for it: sync now rather than at its next turn.
    let _ = app.emit("disclaimer-accepted", ());
    Ok(status)
}

/// The disclaimer was declined: Shenavar can't be used without it, so it quits.
#[tauri::command]
pub fn quit(app: AppHandle) {
    app.exit(0);
}

/// The welcome or news slides of app version `version` were closed (config `tour_seen`).
#[tauri::command(rename_all = "snake_case")]
pub async fn set_tour_seen(s: State<'_, Shell>, version: String) -> Res<StatusDto> {
    s.app.set_tour_seen(version).await.map_err(dto)
}

/// The clipboard's text, for the right-click menu's «چسباندن» (the webview won't let a page
/// read it). Read from Rust, so the page needs no clipboard permission. Never on the main
/// thread: on Linux, reading what this app's own webview copied would wait on itself.
#[tauri::command(rename_all = "snake_case")]
pub async fn read_clipboard(s: State<'_, Shell>) -> Res<String> {
    match s.with_clipboard(|c| c.get_text()) {
        Ok(text) => Ok(text),
        // Empty, or an image: nothing to paste.
        Err(arboard::Error::ContentNotAvailable) => Ok(String::new()),
        Err(e) => Err(internal(format!("clipboard: {e}"))),
    }
}

/// Puts `text` on the clipboard: the right-click menu's «کپی» and «برش».
#[tauri::command(rename_all = "snake_case")]
pub async fn write_clipboard(s: State<'_, Shell>, text: String) -> Res<()> {
    s.with_clipboard(|c| c.set_text(text))
        .map_err(|e| internal(format!("clipboard: {e}")))
}

/// The arrival and departure noted for `date` (any day up to today); minutes since midnight,
/// both `None` to forget them. Local only, never sent.
#[tauri::command(rename_all = "snake_case")]
pub async fn note(
    app: AppHandle,
    s: State<'_, Shell>,
    date: String,
    arrival: Option<i32>,
    departure: Option<i32>,
) -> Res<DayDetailDto> {
    let date = parse_date(&date).map_err(dto)?;
    let day = s
        .app
        .note(
            date,
            arrival.map(domain::Minutes),
            departure.map(domain::Minutes),
        )
        .await
        .map_err(dto)?;
    // The tray shows today's exit time.
    let _ = app.emit("changed", ());
    Ok(day)
}

/// One noted time of `date` alone, `None` to forget it; the other stays as the core has it, which a linked phone
/// may have changed since the window was opened. Local only, never sent.
#[tauri::command(rename_all = "snake_case")]
pub async fn note_side(
    app: AppHandle,
    s: State<'_, Shell>,
    date: String,
    arrival: bool,
    at: Option<i32>,
) -> Res<DayDetailDto> {
    let date = parse_date(&date).map_err(dto)?;
    let kind = if arrival {
        domain::PunchKind::In
    } else {
        domain::PunchKind::Out
    };
    let day = s
        .app
        .note_side(date, kind, at.map(domain::Minutes))
        .await
        .map_err(dto)?;
    let _ = app.emit("changed", ());
    Ok(day)
}

/// What `date` would say with these times noted; nothing is kept.
#[tauri::command(rename_all = "snake_case")]
pub async fn preview_note(
    s: State<'_, Shell>,
    date: String,
    arrival: Option<i32>,
    departure: Option<i32>,
) -> Res<dto::NotePreviewDto> {
    let date = parse_date(&date).map_err(dto)?;
    s.app
        .preview_note(
            date,
            arrival.map(domain::Minutes),
            departure.map(domain::Minutes),
        )
        .await
        .map_err(dto)
}

/// Keeps the user's own note on `date`, or forgets it when it is blank.
#[tauri::command(rename_all = "snake_case")]
pub async fn set_day_note(s: State<'_, Shell>, date: String, text: String) -> Res<DayDetailDto> {
    let date = parse_date(&date).map_err(dto)?;
    s.app.set_day_note(date, &text).await.map_err(dto)
}

/// Leaves these days out of the balance, or puts them back. Every screen reads again.
#[tauri::command(rename_all = "snake_case")]
pub async fn set_skipped(
    app: AppHandle,
    s: State<'_, Shell>,
    dates: Vec<String>,
    skipped: bool,
) -> Res<()> {
    let dates = dates
        .iter()
        .map(|d| parse_date(d))
        .collect::<Result<Vec<_>, _>>()
        .map_err(dto)?;
    s.app.set_skipped(&dates, skipped).await.map_err(dto)?;
    let _ = app.emit("changed", ());
    Ok(())
}

/// The notifications given, newest first (the bell on Today).
#[tauri::command(rename_all = "snake_case")]
pub async fn notices(s: State<'_, Shell>) -> Res<dto::NoticesDto> {
    s.app.notices().await.map_err(dto)
}

/// Marks one notification read, or all of them.
#[tauri::command(rename_all = "snake_case")]
pub async fn read_notices(s: State<'_, Shell>, id: Option<i64>) -> Res<dto::NoticesDto> {
    s.app.read_notices(id).await.map_err(dto)
}

/// Remote days: the weekdays and the reminder. The one-off dates stay as they are (`set_remote_day`).
#[tauri::command(rename_all = "snake_case")]
pub async fn set_remote(
    s: State<'_, Shell>,
    weekdays: Vec<domain::Weekday>,
    remind: bool,
) -> Res<StatusDto> {
    s.app.set_remote(weekdays, None, remind).await.map_err(dto)
}

/// One work day remote, or at the office, whatever its weekday says.
#[tauri::command(rename_all = "snake_case")]
pub async fn set_remote_day(
    app: AppHandle,
    s: State<'_, Shell>,
    date: String,
    remote: bool,
) -> Res<StatusDto> {
    let date = parse_date(&date).map_err(dto)?;
    let status = s.app.set_remote_day(date, remote).await.map_err(dto)?;
    let _ = app.emit("changed", ());
    Ok(status)
}

/// Today imagined with `arrival` and `departure` (minutes since midnight): the simulator.
#[tauri::command(rename_all = "snake_case")]
pub async fn simulate(
    s: State<'_, Shell>,
    arrival: i32,
    departure: i32,
) -> Res<dto::SimulationDto> {
    s.app
        .simulate(domain::Minutes(arrival), domain::Minutes(departure))
        .await
        .map_err(dto)
}

/// A whole imagined day today: stays, hourly leaves or a whole-day leave (the simulator).
#[tauri::command(rename_all = "snake_case")]
pub async fn simulate_day(s: State<'_, Shell>, day: dto::SimDayDto) -> Res<dto::SimulationDto> {
    s.app.simulate_day(day).await.map_err(dto)
}

/// The help screen: the rules in effect and the required examples worked through them.
#[tauri::command(rename_all = "snake_case")]
pub async fn help(s: State<'_, Shell>) -> Res<dto::HelpDto> {
    Ok(s.app.help().await)
}

/// The user's details from the server's profile page, and today's birthdays.
#[tauri::command(rename_all = "snake_case")]
pub async fn profile(s: State<'_, Shell>) -> Res<dto::ProfileDto> {
    s.app.profile().await.map_err(dto)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn month(s: State<'_, Shell>, year: i32, month: u8) -> Res<MonthDto> {
    s.app.month(year, month).await.map_err(dto)
}

/// `date`: Jalali `1405/07/19` or ISO `2026-10-11`.
#[tauri::command(rename_all = "snake_case")]
pub async fn day(s: State<'_, Shell>, date: String) -> Res<DayDetailDto> {
    let date = parse_date(&date).map_err(dto)?;
    s.app.day(date).await.map_err(dto)
}

/// `from`..`to`, default the current period.
#[tauri::command(rename_all = "snake_case")]
pub async fn issues(
    s: State<'_, Shell>,
    from: Option<String>,
    to: Option<String>,
) -> Res<IssuesDto> {
    let range = s
        .app
        .range(from.as_deref(), to.as_deref())
        .await
        .map_err(dto)?;
    s.app.issues(range).await.map_err(dto)
}

/// `from`..`to`, default the current period.
#[tauri::command(rename_all = "snake_case")]
pub async fn leaves(
    s: State<'_, Shell>,
    from: Option<String>,
    to: Option<String>,
) -> Res<LeavesDto> {
    let range = s
        .app
        .range(from.as_deref(), to.as_deref())
        .await
        .map_err(dto)?;
    s.app.leaves(range).await.map_err(dto)
}

/// Sends one request to the system, exactly as the user confirmed it in the UI's dialog. The
/// only path to `submit`: nothing else in the app sends requests.
#[tauri::command(rename_all = "snake_case")]
pub async fn submit(
    app: AppHandle,
    s: State<'_, Shell>,
    req: dto::RequestDto,
) -> Res<dto::SubmitDto> {
    let r = s.app.submit_dto(&req).await.map_err(dto);
    // The tray's exit time may change (a manual punch for today).
    let _ = app.emit("changed", ());
    r
}

/// What the save dialog shows: its title, the name of the file type it lists, and that type's
/// extension (without the dot).
struct SaveAs {
    title: &'static str,
    label: &'static str,
    extension: &'static str,
}

const SAVE_REPORT: SaveAs = SaveAs {
    title: text::files::dialog::SAVE_REPORT,
    label: text::files::dialog::ZIP,
    extension: "zip",
};

const SAVE_EXCEL: SaveAs = SaveAs {
    title: text::files::dialog::SAVE_EXCEL,
    label: text::files::dialog::EXCEL_XLSX,
    extension: "xlsx",
};

/// Asks where to save a file: the system's save dialog, in `dir`, with `name` for the user to
/// change and only files of `what`'s type listed. `None` when it is closed without saving. The
/// extension is added when the user leaves it off (GTK doesn't).
async fn ask_save_path(
    app: &AppHandle,
    dir: PathBuf,
    name: String,
    what: &SaveAs,
) -> Option<PathBuf> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let mut dialog = app
        .dialog()
        .file()
        .set_title(what.title)
        .set_directory(dir)
        .set_file_name(name)
        .add_filter(what.label, &[what.extension]);
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    dialog.save_file(move |picked| {
        let _ = tx.send(picked);
    });
    let path = rx.await.ok()??.into_path().ok()?;
    Some(with_extension(path, what.extension))
}

/// `path`, ending in `.extension` (appended, so `report.v2` becomes `report.v2.xlsx`).
fn with_extension(path: PathBuf, extension: &str) -> PathBuf {
    if path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(extension))
    {
        return path;
    }
    let mut name = path.into_os_string();
    name.push(".");
    name.push(extension);
    PathBuf::from(name)
}

fn exported(path: &std::path::Path) -> dto::ExportDto {
    dto::ExportDto {
        version: dto::DTO_VERSION,
        path: path.display().to_string(),
        shown: false,
        cancelled: false,
    }
}

fn not_exported() -> dto::ExportDto {
    dto::ExportDto {
        version: dto::DTO_VERSION,
        path: String::new(),
        shown: false,
        cancelled: true,
    }
}

/// Writes the month to Excel where the user chooses (the save dialog opens in Downloads, with a
/// name to change). Nothing is written when the dialog is closed.
#[tauri::command(rename_all = "snake_case")]
pub async fn export_month(
    app: AppHandle,
    s: State<'_, Shell>,
    year: i32,
    month: u8,
) -> Res<dto::ExportDto> {
    // Refuses a bad month before asking for a place.
    s.app.period_range(year, month).await.map_err(dto)?;
    let dir = app_core::diagnostics::out_dir(&s.log_dir);
    let name = app_core::service::month_file(year, month);
    let Some(path) = ask_save_path(&app, dir, name, &SAVE_EXCEL).await else {
        return Ok(not_exported());
    };
    let path = s
        .app
        .export_month_to(year, month, &path)
        .await
        .map_err(dto)?;
    Ok(exported(&path))
}

/// Writes `from`..`to` (Jalali `1405/07/01` or ISO, at most a year) to Excel where the user
/// chooses, with the summary and the sheets asked for.
#[tauri::command(rename_all = "snake_case")]
pub async fn export_range(
    app: AppHandle,
    s: State<'_, Shell>,
    from: String,
    to: String,
    sheets: dto::ExportSheets,
) -> Res<dto::ExportDto> {
    let range = s.app.range(Some(&from), Some(&to)).await.map_err(dto)?;
    let dir = app_core::diagnostics::out_dir(&s.log_dir);
    let name = app_core::service::range_file(range);
    let Some(path) = ask_save_path(&app, dir, name, &SAVE_EXCEL).await else {
        return Ok(not_exported());
    };
    let path = s
        .app
        .export_range_to(range, sheets, &path)
        .await
        .map_err(dto)?;
    Ok(exported(&path))
}

/// The system's own report of a pay period (the print-out its period page opens), saved where
/// the user chooses: the report is fetched first (a server that can't be reached shouldn't ask
/// for a place), then the save dialog opens in Downloads with the name to change. Nothing is
/// written when the dialog is closed.
#[tauri::command(rename_all = "snake_case")]
pub async fn save_period_report(
    app: AppHandle,
    s: State<'_, Shell>,
    year: i32,
    period: u8,
    format: dto::ReportFormat,
) -> Res<dto::ExportDto> {
    let bytes = s
        .app
        .period_report(year, period, format)
        .await
        .map_err(dto)?;
    let dir = app_core::diagnostics::out_dir(&s.log_dir);
    let name = app_core::service::report_file(year, period, format);
    let what = match format {
        dto::ReportFormat::Pdf => SaveAs {
            title: text::files::dialog::SAVE_SYSTEM_REPORT,
            label: text::files::dialog::PDF,
            extension: "pdf",
        },
        dto::ReportFormat::Word => SaveAs {
            title: text::files::dialog::SAVE_SYSTEM_REPORT,
            label: text::files::dialog::WORD,
            extension: "docx",
        },
    };
    let Some(path) = ask_save_path(&app, dir, name, &what).await else {
        return Ok(not_exported());
    };
    let to = path.clone();
    tokio::task::spawn_blocking(move || std::fs::write(&to, bytes))
        .await
        .map_err(|e| internal(e.to_string()))?
        .map_err(|e| internal(format!("writing {}: {e}", path.display())))?;
    Ok(exported(&path))
}

/// The extensions of the workbooks the import reads (`io::table::read`).
const EXCEL_EXTENSIONS: [&str; 5] = ["xlsx", "xlsm", "xls", "xlsb", "ods"];

/// The biggest workbook the import takes (the same limit as `import_preview`).
const MAX_IMPORT_BYTES: u64 = app_core::service::IMPORT_MAX_BYTES as u64;

fn is_excel_name(path: &std::path::Path) -> bool {
    path.extension()
        .is_some_and(|e| EXCEL_EXTENSIONS.iter().any(|x| e.eq_ignore_ascii_case(x)))
}

/// Asks for an Excel file: the system's open dialog, showing only workbooks, and reads it.
/// `None` when it is closed without a file. A file that isn't a workbook (typed in by name) or
/// is too big is refused here, in Persian, before anything reads it.
#[tauri::command(rename_all = "snake_case")]
pub async fn pick_excel(app: AppHandle, s: State<'_, Shell>) -> Res<Option<dto::PickedFileDto>> {
    let dir = app_core::diagnostics::out_dir(&s.log_dir);
    let (tx, rx) = tokio::sync::oneshot::channel();
    let mut dialog = app
        .dialog()
        .file()
        .set_title(text::files::dialog::PICK_EXCEL)
        .set_directory(dir)
        .add_filter(text::files::dialog::EXCEL, &EXCEL_EXTENSIONS);
    if let Some(window) = app.get_webview_window("main") {
        dialog = dialog.set_parent(&window);
    }
    dialog.pick_file(move |picked| {
        let _ = tx.send(picked);
    });
    let Some(picked) = rx.await.ok().flatten() else {
        return Ok(None);
    };
    let path = picked
        .into_path()
        .map_err(|e| internal(format!("the picked file has no path: {e}")))?;
    let bad = |message: &str| ErrorDto {
        version: dto::DTO_VERSION,
        code: dto::ErrorCode::BadRequest,
        message: message.into(),
    };
    if !is_excel_name(&path) {
        return Err(bad(text::files::problem::NOT_EXCEL));
    }
    let name = path
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let bytes = tokio::task::spawn_blocking(move || {
        let size = std::fs::metadata(&path)?.len();
        if size > MAX_IMPORT_BYTES {
            return Ok(Err(()));
        }
        std::fs::read(&path).map(Ok)
    })
    .await
    .map_err(|e| internal(e.to_string()))?
    .map_err(|e| internal(format!("reading the file: {e}")))?
    .map_err(|()| bad(text::files::problem::EXCEL_TOO_BIG))?;
    // Only the sheet names now; rows are read once a sheet is chosen (`import_preview`).
    let sheets = s.app.import_sheets(&bytes).map_err(dto)?;
    let mut picked = s.picked.lock().expect("not poisoned");
    let token = picked.as_ref().map_or(1, |(t, _)| t.wrapping_add(1));
    *picked = Some((token, Arc::new(bytes)));
    Ok(Some(dto::PickedFileDto {
        version: dto::DTO_VERSION,
        name,
        bytes: Vec::new(),
        token: Some(token),
        sheets,
    }))
}

/// A workbook the user picked, read for import: what each row would do. Stores nothing.
#[tauri::command(rename_all = "snake_case")]
pub async fn import_preview(
    s: State<'_, Shell>,
    token: Option<u32>,
    bytes: Option<Vec<u8>>,
    sheet: Option<String>,
    mapping: Option<dto::ImportMapping>,
) -> Res<dto::ImportPreviewDto> {
    let bytes = s.workbook(token, bytes)?;
    s.app
        .import_preview(&bytes, sheet.as_deref(), mapping)
        .await
        .map_err(dto)
}

/// Imports the rows `import_preview` judged importable, as noted times (local only, never
/// sent to the system).
#[tauri::command(rename_all = "snake_case")]
pub async fn import_apply(
    app: AppHandle,
    s: State<'_, Shell>,
    token: Option<u32>,
    bytes: Option<Vec<u8>>,
    sheet: Option<String>,
    mapping: Option<dto::ImportMapping>,
) -> Res<dto::ImportResultDto> {
    let bytes = s.workbook(token, bytes)?;
    let r = s
        .app
        .import_apply(&bytes, sheet.as_deref(), mapping)
        .await
        .map_err(dto)?;
    // Today's noted times may have changed (the tray shows its exit time).
    let _ = app.emit("changed", ());
    Ok(r)
}

#[tauri::command(rename_all = "snake_case")]
pub async fn about(s: State<'_, Shell>) -> Res<dto::AboutDto> {
    let config = s.app.config().await;
    let paths = s.app.paths();
    Ok(dto::AboutDto {
        version: dto::DTO_VERSION,
        app_version: env!("CARGO_PKG_VERSION").into(),
        os: std::env::consts::OS.into(),
        contact_email: config.diagnostics_email,
        contact_github: app_core::diagnostics::AUTHOR_URL.into(),
        config_file: paths.config.display().to_string(),
        data_file: paths.db.display().to_string(),
        log_dir: s.log_dir.display().to_string(),
    })
}

/// Opens the developer's GitHub page, or a report's e-mail from the config (the page can't name
/// any other address). Returns whether something opened.
#[tauri::command(rename_all = "snake_case")]
pub async fn open_contact(s: State<'_, Shell>, via: dto::ReportVia) -> Res<bool> {
    let config = s.app.config().await;
    let url = match via {
        dto::ReportVia::GitHub => app_core::diagnostics::AUTHOR_URL.into(),
        _ => format!("mailto:{}", config.diagnostics_email),
    };
    Ok(
        tokio::task::spawn_blocking(move || app_core::diagnostics::open_url(&url))
            .await
            .unwrap_or(false),
    )
}

/// Shows one of the app's own files in the file manager. Returns whether something opened.
#[tauri::command(rename_all = "snake_case")]
pub async fn reveal_own(s: State<'_, Shell>, which: dto::OwnFile) -> Res<bool> {
    let paths = s.app.paths();
    let file = match which {
        dto::OwnFile::Settings => paths.config.clone(),
        dto::OwnFile::Data => paths.db.clone(),
        // A name inside it: the folder opens, not the one it is in.
        dto::OwnFile::Logs => s.log_dir.join("."),
    };
    Ok(
        tokio::task::spawn_blocking(move || app_core::diagnostics::reveal(&file))
            .await
            .unwrap_or(false),
    )
}

/// Pictures the window as it is now (before the report dialog opens) and keeps it for
/// `report`. Returns it for the dialog's preview.
#[tauri::command(rename_all = "snake_case")]
pub async fn capture_window(s: State<'_, Shell>, webview: Webview) -> Res<ScreenshotDto> {
    let (tx, rx) = tokio::sync::oneshot::channel();
    let done: webshot::Done = Box::new(move |r| {
        let _ = tx.send(r);
    });
    webview
        .with_webview(move |w| {
            #[cfg(target_os = "linux")]
            webshot::capture(&w.inner(), done);
            #[cfg(windows)]
            webshot::capture(&w.controller(), done);
            // SAFETY: Tauri's own WKWebView, and `with_webview` runs on the main thread.
            #[cfg(target_os = "macos")]
            unsafe {
                webshot::capture(w.inner(), done)
            };
            #[cfg(not(any(target_os = "linux", windows, target_os = "macos")))]
            {
                let _ = w;
                done(Err("not supported on this system".into()));
            }
        })
        .map_err(|e| internal(e.to_string()))?;
    let png = tokio::time::timeout(Duration::from_secs(5), rx)
        .await
        .map_err(|_| internal("the window did not answer in time"))?
        .map_err(|_| internal("the window closed the request"))?
        .map_err(internal)?;
    tracing::info!(bytes = png.len(), "window captured");
    let data_url = format!(
        "data:image/png;base64,{}",
        base64::engine::general_purpose::STANDARD.encode(&png)
    );
    *s.shot.lock().expect("not poisoned") = Some(png);
    Ok(ScreenshotDto {
        version: dto::DTO_VERSION,
        data_url,
    })
}

/// The report dialog closed without sending: forget its picture.
#[tauri::command(rename_all = "snake_case")]
pub async fn discard_screenshot(s: State<'_, Shell>) -> Res<()> {
    s.shot.lock().expect("not poisoned").take();
    Ok(())
}

/// Writes the report zip (logs, attendance, the note and, if `with_screenshot`, the picture
/// from `capture_window`). `Save` (the window's choice since 1405/09/25): where the save dialog
/// says, then shown in the file manager for the user to send; closing the dialog writes nothing
/// and keeps the picture for another try. `GitHub`: a new issue. `Email`, from an older window:
/// the mail client.
#[tauri::command(rename_all = "snake_case")]
pub async fn report(
    app: AppHandle,
    s: State<'_, Shell>,
    note: String,
    screen: Option<String>,
    with_screenshot: bool,
    via: dto::ReportVia,
) -> Res<DiagnosticsDto> {
    let dest = if via == dto::ReportVia::Save {
        let dir = app_core::diagnostics::out_dir(&s.log_dir);
        let name = app_core::diagnostics::file_name(&s.app);
        let Some(dest) = ask_save_path(&app, dir, name, &SAVE_REPORT).await else {
            return Ok(DiagnosticsDto {
                version: dto::DTO_VERSION,
                path: String::new(),
                to: String::new(),
                mail_opened: false,
                screenshot: false,
                via,
                chat_opened: false,
                shown: false,
                cancelled: true,
            });
        };
        Some(dest)
    } else {
        None
    };
    let shot = s.shot.lock().expect("not poisoned").take();
    let extra = app_core::diagnostics::Extra {
        note,
        screen,
        screenshot: shot.filter(|_| with_screenshot),
        client: None,
    };
    match dest {
        Some(dest) => app_core::diagnostics::save(&s.app, &s.log_dir, extra, &dest).await,
        None => app_core::diagnostics::send(&s.app, &s.log_dir, extra, via).await,
    }
    .map_err(dto)
}

#[cfg(test)]
mod sound_tests {
    /// config.toml's sound names are the sound crate's, one for one.
    #[test]
    fn the_core_knows_every_built_in_sound() {
        let ids: Vec<&str> = sound::Preset::ALL.iter().map(|p| p.id()).collect();
        assert_eq!(ids, app_core::service::SOUNDS);
    }
}

#[cfg(test)]
mod version_tests {
    /// The window reads its version from the core's `StatusDto::app_version` (the news slides, Settings, a
    /// problem report), which is the core's own: at release, bump `core/`'s version with this one, or the news
    /// never show and a report names the wrong version.
    #[test]
    fn the_core_has_the_apps_version() {
        let core = include_str!("../../core/Cargo.toml")
            .lines()
            .find_map(|l| l.strip_prefix("version = \""))
            .and_then(|v| v.strip_suffix('"'))
            .expect("core/Cargo.toml has a [workspace.package] version");
        assert_eq!(
            core,
            env!("CARGO_PKG_VERSION"),
            "release: set core/Cargo.toml's version to the app's"
        );
    }
}
