//! The updater (docs/updates.md). Asks `latest.json` on this repo's latest published release (the
//! endpoint in `tauri.conf.json`; the repo is public, so no token) 30 s after start and then every
//! 6 hours. Only release builds ask; a debug build asks `SHENAVAR_UPDATE_URL` when it is set. The
//! update found is kept for `update_install`, which downloads it, checks it against the updater key
//! in `tauri.conf.json`, installs it and starts the new version. The UI hears of every change as an
//! `update` event.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use dto::{ErrorCode, ErrorDto, UpdateDto, UpdateInfoDto, UpdatePhase};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};

const FIRST: Duration = Duration::from_secs(30);
const EVERY: Duration = Duration::from_secs(6 * 3600);
/// The UI rereads `update_status` on this event.
const EVENT: &str = "update";
/// Download progress is sent at most this often.
const PROGRESS_EVERY: Duration = Duration::from_millis(150);

/// Whether this build asks: a release build, or a debug build pointed at a test `latest.json`.
fn enabled() -> bool {
    !cfg!(debug_assertions) || dev_endpoint().is_some()
}

/// Debug builds only: `SHENAVAR_UPDATE_URL` points the check at another `latest.json` (a local
/// file server, plain http allowed there), to see the pill and the sheet.
fn dev_endpoint() -> Option<tauri::Url> {
    if !cfg!(debug_assertions) {
        return None;
    }
    std::env::var("SHENAVAR_UPDATE_URL").ok()?.parse().ok()
}

pub struct Updater {
    /// The Windows portable copy (its folder holds `portable.txt`): never replaced by an installer.
    portable: bool,
    /// A check is running (the schedule's or About's), so another waits for it rather than racing.
    checking: AtomicBool,
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    phase: UpdatePhase,
    found: Option<Update>,
    up_to_date: bool,
    error: Option<String>,
    downloaded: u64,
    total: Option<u64>,
}

impl Updater {
    pub fn new(portable: bool) -> Self {
        Self {
            portable,
            checking: AtomicBool::new(false),
            inner: Mutex::default(),
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn status(&self, app: &AppHandle) -> UpdateDto {
        let inner = self.lock();
        let (can_install, asks_password) = install_kind(self.portable, inner.found.as_ref());
        UpdateDto {
            version: 1,
            enabled: enabled(),
            current: app.package_info().version.to_string(),
            phase: inner.phase,
            available: inner.found.as_ref().map(|u| UpdateInfoDto {
                version: u.version.clone(),
                notes: u.body.clone().unwrap_or_default(),
                date: u.date.map(|d| d.date().to_string()),
            }),
            up_to_date: inner.up_to_date,
            can_install,
            asks_password,
            error: inner.error.clone(),
            downloaded: inner.downloaded,
            total: inner.total,
        }
    }
}

/// Whether this copy can install `update`, and whether installing asks for the system password.
/// The bundler stamps the bundle kind into the binary; a build it didn't stamp (or the portable
/// copy) only says a version is out.
fn install_kind(portable: bool, update: Option<&Update>) -> (bool, bool) {
    use tauri::utils::config::BundleType;
    if portable {
        return (false, false);
    }
    // The manifest's own entry for this kind (`linux-x86_64-deb`): without it the plugin falls
    // back to `linux-x86_64`, the AppImage, which dpkg/rpm refuse after the whole download.
    let listed = |installer: &str| {
        update.is_none_or(|u| {
            u.raw_json["platforms"]
                .as_object()
                .is_some_and(|p| p.keys().any(|k| k.ends_with(&format!("-{installer}"))))
        })
    };
    match tauri::utils::platform::bundle_type() {
        // An AppImage replaces itself, at the path it was started from.
        Some(BundleType::AppImage) => (std::env::var_os("APPIMAGE").is_some(), false),
        // dpkg -i / rpm -U, through pkexec, a password dialog and sudo, or sudo.
        Some(BundleType::Deb) => (listed("deb"), true),
        Some(BundleType::Rpm) => (listed("rpm"), true),
        Some(BundleType::Nsis | BundleType::Msi | BundleType::App) => (true, false),
        _ => (false, false),
    }
}

fn changed(app: &AppHandle) {
    let _ = app.emit(EVENT, ());
}

/// What the user reads when a check or an install fails; the detail goes to the log.
fn message(e: &tauri_plugin_updater::Error, installing: bool) -> String {
    use tauri_plugin_updater::Error as E;
    match e {
        E::Reqwest(_) | E::Network(_) => if installing {
            text::update::failed::BROKEN
        } else {
            text::update::error::OFFLINE
        }
        .into(),
        E::Minisign(_) | E::Base64(_) | E::SignatureUtf8(_) => {
            text::update::failed::SIGNATURE.into()
        }
        E::PackageInstallFailed => text::update::failed::PASSWORD.into(),
        _ if installing => text::update::failed::INSTALL.into(),
        _ => text::update::failed::CHECK.into(),
    }
}

/// Asks the latest release once. A check already running, or a download, is waited out / left alone.
async fn check(app: &AppHandle) {
    if !enabled() {
        return;
    }
    let me = app.state::<Updater>();
    if matches!(
        me.lock().phase,
        UpdatePhase::Downloading | UpdatePhase::Installing
    ) {
        return;
    }
    if me.checking.swap(true, Ordering::AcqRel) {
        while me.checking.load(Ordering::Acquire) {
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        return;
    }
    me.lock().phase = UpdatePhase::Checking;
    changed(app);
    let found = async {
        let mut builder = app.updater_builder();
        if let Some(url) = dev_endpoint() {
            builder = builder.endpoints(vec![url])?;
        }
        builder.build()?.check().await
    }
    .await;
    {
        let mut inner = me.lock();
        inner.phase = UpdatePhase::Idle;
        match found {
            Ok(Some(u)) => {
                tracing::info!(version = u.version, "update available");
                inner.found = Some(u);
                inner.up_to_date = false;
                inner.error = None;
            }
            // `ReleaseNotFound` is any answer but 2xx: GitHub's 404 while no release is published
            // (or none carries `latest.json`) is nothing newer, not a failure to report.
            Ok(None) | Err(tauri_plugin_updater::Error::ReleaseNotFound) => {
                inner.found = None;
                inner.up_to_date = true;
                inner.error = None;
            }
            Err(e) => {
                tracing::warn!(error = %e, "update check failed");
                inner.error = Some(message(&e, false));
            }
        }
    }
    me.checking.store(false, Ordering::Release);
    changed(app);
}

/// The schedule, from `setup`: 30 s after start, then every 6 hours. A version found while the
/// window is out of view is a notification, once per version (config `update_notified`).
pub async fn run(app: AppHandle) {
    if !enabled() {
        tracing::info!("this build doesn't check for updates");
        return;
    }
    tokio::time::sleep(FIRST).await;
    loop {
        check(&app).await;
        let found = app
            .state::<Updater>()
            .lock()
            .found
            .as_ref()
            .map(|u| u.version.clone());
        // Told once: under «مزاحم نشو» it waits for a check after it's off.
        if let Some(version) = found
            && !crate::commands::in_view(&app)
            && !crate::reminder::quiet(&app)
        {
            let shell = app.state::<crate::commands::Shell>();
            match shell.app.mark_update_notified(&version).await {
                Ok(true) => {
                    let of = text::notice::list::new_version(crate::reminder::fa(&version));
                    let kept = crate::reminder::Kept::new(
                        dto::NoticeKind::NewVersion,
                        text::notice::new_version::TITLE,
                        of,
                    );
                    crate::reminder::keep(&app, vec![kept]).await;
                    crate::reminder::notify(
                        &app,
                        text::notice::new_version::TITLE,
                        &text::notice::new_version::text(crate::reminder::fa(&version)),
                    )
                }
                Ok(false) => {}
                Err(e) => tracing::warn!(error = %e, "update notice not kept"),
            }
        }
        tokio::time::sleep(EVERY).await;
    }
}

/// What is known about updates (no network).
#[tauri::command(rename_all = "snake_case")]
pub fn update_status(app: AppHandle, u: State<'_, Updater>) -> UpdateDto {
    u.status(&app)
}

/// Asks the releases repo now (About's «بررسی به‌روزرسانی»).
#[tauri::command(rename_all = "snake_case")]
pub async fn update_check(app: AppHandle) -> Result<UpdateDto, ErrorDto> {
    check(&app).await;
    Ok(app.state::<Updater>().status(&app))
}

/// Downloads the version found, checks its signature, installs it and starts it. Windows exits
/// as soon as its installer starts (the installer opens the new version); macOS and Linux
/// restart here. Progress goes out as `update` events.
#[tauri::command(rename_all = "snake_case")]
pub async fn update_install(app: AppHandle) -> Result<(), ErrorDto> {
    let me = app.state::<Updater>();
    let refuse = |message: &str| ErrorDto {
        version: 1,
        code: ErrorCode::Internal,
        message: message.into(),
    };
    let update = {
        let mut inner = me.lock();
        if !install_kind(me.portable, inner.found.as_ref()).0 {
            return Err(refuse(text::update::failed::NO_SELF_UPDATE));
        }
        if matches!(
            inner.phase,
            UpdatePhase::Downloading | UpdatePhase::Installing
        ) {
            return Ok(());
        }
        let Some(update) = inner.found.clone() else {
            return Err(refuse(text::update::failed::NOTHING_FOUND));
        };
        inner.phase = UpdatePhase::Downloading;
        inner.downloaded = 0;
        inner.total = None;
        inner.error = None;
        update
    };
    changed(&app);
    tracing::info!(version = update.version, "downloading the update");
    let mut sent = Instant::now();
    let progress = app.clone();
    let finished = app.clone();
    let result = update
        .download_and_install(
            move |chunk, total| {
                let me = progress.state::<Updater>();
                {
                    let mut inner = me.lock();
                    inner.downloaded += chunk as u64;
                    inner.total = total;
                }
                if sent.elapsed() >= PROGRESS_EVERY {
                    sent = Instant::now();
                    changed(&progress);
                }
            },
            move || {
                finished.state::<Updater>().lock().phase = UpdatePhase::Installing;
                changed(&finished);
            },
        )
        .await;
    match result {
        Ok(()) => {
            tracing::info!(version = update.version, "update installed; restarting");
            app.restart()
        }
        Err(e) => {
            tracing::warn!(error = %e, "update install failed");
            let text = message(&e, true);
            {
                let mut inner = me.lock();
                inner.phase = UpdatePhase::Idle;
                inner.error = Some(text.clone());
            }
            changed(&app);
            Err(refuse(&text))
        }
    }
}
