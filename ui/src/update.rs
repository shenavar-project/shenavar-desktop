//! The update found by the app (`app/src/update.rs`): a pill at the window's foot, a sheet with the
//! version's changelog and «به‌روزرسانی و شروع دوباره», and the rows of Settings and About. The app checks by itself
//! (30 s after start, then every 6 hours) and sends `update` whenever what it knows changes; this
//! side only reads `update_status` then. «بعداً» hides the pill until the next start.

use dto::{UpdateDto, UpdatePhase};
use leptos::prelude::*;
use leptos::task::spawn_local;
use text::update as words;

use crate::api;
use crate::app::{Icon, ctx};
use crate::changelog::parse;
use crate::dialog::{Dialog, Shut};
use crate::format::fa;

const ICON_DOWN: &str = "M12 4v11M7 10l5 5 5-5M5 20h14";

/// What the window knows about updates, shared by the pill, the sheet, Settings and About.
#[derive(Clone, Copy)]
pub struct Updates {
    pub info: RwSignal<Option<UpdateDto>>,
    /// The sheet is open.
    pub open: RwSignal<bool>,
    /// The version «بعداً» put away (the pill stays hidden for it until the next start).
    pub later: RwSignal<Option<String>>,
    /// A check asked from Settings or About is running.
    pub asking: RwSignal<bool>,
    /// The last check asked from Settings or About, or the install, failed with this.
    pub error: RwSignal<Option<String>>,
}

impl Updates {
    pub fn new() -> Self {
        Self {
            info: RwSignal::new(None),
            open: RwSignal::new(false),
            later: RwSignal::new(None),
            asking: RwSignal::new(false),
            error: RwSignal::new(None),
        }
    }

    /// Reads what the app knows (no network).
    pub fn refresh(self) {
        spawn_local(async move {
            if let Ok(u) = api::update_status().await {
                self.info.try_set(Some(u));
            }
        });
    }

    /// Asks the releases repo now (Settings' and About's button); the answer lands in `info`.
    pub fn check(self) {
        if self.asking.get_untracked() {
            return;
        }
        self.asking.set(true);
        self.error.set(None);
        spawn_local(async move {
            match api::update_check().await {
                Ok(u) => {
                    self.error.try_set(u.error.clone());
                    self.info.try_set(Some(u));
                }
                Err(e) => {
                    self.error.try_set(Some(said(&e)));
                }
            }
            self.asking.try_set(false);
        });
    }

    /// Downloads, installs and restarts; progress comes as `update` events.
    pub fn install(self) {
        self.error.set(None);
        spawn_local(async move {
            if let Err(e) = api::update_install().await {
                self.error.try_set(Some(said(&e)));
            }
            self.refresh();
        });
    }

    fn found(self) -> Option<dto::UpdateInfoDto> {
        self.info
            .with(|i| i.as_ref().and_then(|u| u.available.clone()))
    }
}

impl Default for Updates {
    fn default() -> Self {
        Self::new()
    }
}

/// The updater's own errors are already the user's Persian (`app/src/update.rs::message`), so they
/// show as they are, not as an internal error that asks for a problem report.
fn said(e: &dto::ErrorDto) -> String {
    if e.code == dto::ErrorCode::Internal && !e.message.is_empty() {
        e.message.clone()
    } else {
        api::error_text(e)
    }
}

/// Bytes as whole megabytes, in Persian digits (rounded; never "۰" of something).
fn mb(bytes: u64) -> String {
    const MB: u64 = 1024 * 1024;
    let whole = (bytes + MB / 2) / MB;
    fa(&(if bytes > 0 { whole.max(1) } else { 0 }).to_string())
}

/// The download's share done, 0–100, when the size is known.
fn percent(u: &UpdateDto) -> Option<u64> {
    u.total
        .filter(|t| *t > 0)
        .map(|t| u.downloaded.min(t) * 100 / t)
}

fn progress_text(u: &UpdateDto) -> String {
    match u.phase {
        UpdatePhase::Installing => words::progress::INSTALLING.into(),
        _ => match u.total {
            Some(t) if t > 0 => words::progress::DownloadedOf {
                done: mb(u.downloaded),
                total: mb(t),
            }
            .to_string(),
            _ => words::progress::received(mb(u.downloaded)),
        },
    }
}

/// The pill at the window's foot: a newer version (opens the sheet), or its download going on.
#[component]
pub fn UpdatePill() -> impl IntoView {
    let c = ctx();
    let u = c.updates;
    u.refresh();
    spawn_local(api::on_event("update", move |_| u.refresh()));
    move || {
        let info = u.info.get()?;
        let found = info.available.clone()?;
        let busy = matches!(
            info.phase,
            UpdatePhase::Downloading | UpdatePhase::Installing
        );
        if u.open.get()
            || (!busy
                && u.later
                    .with(|l| l.as_deref() == Some(found.version.as_str())))
        {
            return None;
        }
        let version = found.version.clone();
        let line = if busy {
            words::progress::receiving(fa(&found.version))
        } else {
            text::today::alerts::update(fa(&found.version))
        };
        let width = percent(&info).unwrap_or(8);
        Some(view! {
            <div class="send-pill upd-pill" class:busy=busy role="status" aria-live="polite">
                <button class="send-pill-main" type="button" on:click=move |_| u.open.set(true)
                    title=words::pill::TIP>
                    <span class="upd-badge" aria-hidden="true"><Icon d=ICON_DOWN/></span>
                    <span class="send-pill-t">
                        <span>{line}</span>
                        {if busy {
                            view! {
                                <span class="pill-bar"><span style=format!("width: {width}%")></span></span>
                            }.into_any()
                        } else {
                            view! { <span class="upd-sub">{words::pill::TIP_SHORT}</span> }.into_any()
                        }}
                    </span>
                </button>
                {(!busy).then(|| view! {
                    <button class="icon-btn upd-x" type="button" title=text::today::alerts::LATER aria-label=text::today::alerts::LATER
                        on:click=move |_| u.later.set(Some(version.clone()))>
                        <Icon d=crate::icons::X/>
                    </button>
                })}
            </div>
        })
    }
}

/// Where an update is, as its sheet shows it.
#[derive(Clone, PartialEq)]
enum Stage {
    /// Found: what is new, and the button.
    Ready,
    Downloading,
    Installing,
    Failed(String),
}

fn stage(info: Option<&UpdateDto>, error: Option<String>) -> Stage {
    match info.map(|i| i.phase).unwrap_or_default() {
        UpdatePhase::Downloading => Stage::Downloading,
        UpdatePhase::Installing => Stage::Installing,
        _ => match error.or_else(|| info.and_then(|i| i.error.clone())) {
            Some(e) => Stage::Failed(e),
            None => Stage::Ready,
        },
    }
}

/// The sheet: what the version brings, then its download, its installation, or what went wrong,
/// with the one thing to do next.
#[component]
pub fn UpdateSheet() -> impl IntoView {
    let c = ctx();
    let u = c.updates;
    // Its frame stays while the download reports: only what changed inside it is drawn anew.
    let shown = Memo::new(move |_| u.open.get().then(|| u.found()).flatten());
    move || {
        let found = shown.get()?;
        let shut = Shut::new(move || u.open.set(false));
        let at = Memo::new(move |_| u.info.with(|i| stage(i.as_ref(), u.error.get())));
        let info = move || u.info.get_untracked().unwrap_or_default();
        let version = StoredValue::new(found.version.clone());
        let title = text::settings::sync::version_n(fa(&found.version));
        let notes = StoredValue::new(
            parse(&format!("## {}\n{}", found.version, found.notes))
                .into_iter()
                .next(),
        );
        // «بعداً» puts the pill away until the next start, as the pill's ×.
        let later = move || {
            u.later.set(Some(version.get_value()));
            u.error.set(None);
            shut.close();
        };
        let body = move || {
            match at.get() {
            Stage::Ready => {
                let i = info();
                view! {
                    <p class="sub">{words::sheet::current(fa(&i.current))}</p>
                    {notes.get_value().map(|r| view! {
                        <div class="grp upd-notes">{crate::pages::changes::groups(r, true)}</div>
                    })}
                    {if !i.can_install {
                        view! { <p class="sub">{words::sheet::MANUAL}</p> }.into_any()
                    } else if i.asks_password {
                        view! { <p class="sub">{words::sheet::NEEDS_PASSWORD}</p> }.into_any()
                    } else {
                        ().into_any()
                    }}
                }
                .into_any()
            }
            Stage::Downloading => view! {
                <div class="upd-down">
                    <div class="upd-line">
                        <span>{words::progress::receiving(fa(&version.get_value()))}</span>
                        <span class="sub">{move || u.info.with(|i| i.as_ref().map(progress_text))}</span>
                    </div>
                    <Bar u/>
                    <p class="sub">{words::sheet::THEN}</p>
                </div>
            }
            .into_any(),
            Stage::Installing => view! {
                <div class="grp"><div class="row said">
                    <span class="said-m"><span class="spin" aria-hidden="true"></span></span>
                    <span class="lbl" role="status">{words::progress::INSTALLING}</span>
                </div></div>
                <p class="sub">{if info().asks_password { words::sheet::THEN_PASSWORD } else { words::sheet::THEN_RESTART }}</p>
            }
            .into_any(),
            Stage::Failed(e) => view! {
                <div class="grp"><div class="row said" role="alert">
                    <span class="said-m bad"><Icon d=crate::icons::PROB/></span>
                    <span class="lbl">{e}</span>
                </div></div>
            }
            .into_any(),
        }
        };
        let foot = move || {
            match at.get() {
            Stage::Ready if info().can_install => view! {
                <button class="btn lg pri grow" type="button" data-focus="" on:click=move |_| u.install()>{words::sheet::RESTART}</button>
                <button class="btn lg" type="button" on:click=move |_| later()>{text::today::alerts::LATER}</button>
            }
            .into_any(),
            // Its signature isn't Shenavar's: trying again brings the same file.
            Stage::Failed(e) if e == words::failed::SIGNATURE => view! {
                <button class="btn lg pri grow" type="button" on:click=move |_| shut.then(move || crate::report::open_in(c))>{text::settings::sync::REPORT}</button>
                <button class="btn lg" type="button" on:click=move |_| later()>{text::day::CLOSE}</button>
            }
            .into_any(),
            Stage::Failed(_) => view! {
                <button class="btn lg pri grow" type="button" on:click=move |_| u.install()>{words::sheet::AGAIN}</button>
                <button class="btn lg" type="button" on:click=move |_| later()>{text::today::alerts::LATER}</button>
            }
            .into_any(),
            _ => view! {
                <button class="btn lg" type="button" on:click=move |_| shut.close()>{text::day::CLOSE}</button>
            }
            .into_any(),
        }
        };
        Some(view! {
            <Dialog title=title shut=shut width=480 class="upd" foot=Box::new(move || foot.into_any())>
                {body}
            </Dialog>
        })
    }
}

/// The download's bar; without a size it runs to and fro.
#[component]
fn Bar(u: Updates) -> impl IntoView {
    let width = Memo::new(move |_| u.info.with(|i| i.as_ref().and_then(percent)));
    view! {
        <div class="tube going" class:indeterminate=move || width.get().is_none() role="progressbar"
            aria-label=words::settings::DOWNLOAD aria-valuemin="0" aria-valuemax="100"
            aria-valuenow=move || width.get().map(|w| w.to_string())>
            <span style=move || format!("width: {}%", width.get().unwrap_or(30))></span>
        </div>
    }
}

/// The «به‌روزرسانی» rows of Settings (asked 1405/09/18: "a button in the settings for check the update
/// and download it") and About: this version and its state, «بررسی به‌روزرسانی», then «دانلود و نصب»
/// with the download's progress in place, «تازه‌ها» for the found version's sheet, and what went wrong.
#[component]
pub fn UpdateRows() -> impl IntoView {
    let c = ctx();
    let u = c.updates;
    move || {
        let Some(info) = u.info.get() else {
            return view! { <div class="row"><span class="sub">{words::settings::LOADING}</span></div> }
                .into_any();
        };
        let current = text::settings::sync::version_n(fa(&info.current));
        if !info.enabled {
            return view! {
                <div class="row">
                    <span class="lbl">
                        <span>{current}</span>
                        <span class="hint">{words::settings::LOCAL_BUILD}</span>
                    </span>
                </div>
            }
            .into_any();
        }
        let found = info.available.clone();
        let busy = matches!(
            info.phase,
            UpdatePhase::Downloading | UpdatePhase::Installing
        );
        // The row's title is the state (the version itself is in the row above, in Settings and About).
        let (title, class) = match &found {
            Some(f) => (text::today::alerts::update(fa(&f.version)), "upd-state new"),
            None if info.up_to_date => (words::settings::LATEST.to_string(), "upd-state ok"),
            None => (words::settings::have(current), ""),
        };
        let hint = match &found {
            Some(_) if info.can_install && info.asks_password => words::settings::HOW_PASSWORD,
            Some(_) if info.can_install => words::settings::HOW,
            Some(_) => words::settings::MANUAL,
            None if info.up_to_date => words::settings::NEWEST,
            None => words::settings::AUTO,
        };
        let acts = match (&found, busy) {
            (Some(_), true) => view! {
                <button class="btn pri" type="button" disabled>
                    {if info.phase == UpdatePhase::Installing { words::progress::INSTALLING } else { words::progress::DOWNLOADING }}
                </button>
            }
            .into_any(),
            (Some(_), false) => view! {
                <button class="btn" type="button" on:click=move |_| u.open.set(true)>{words::settings::NEWS}</button>
                {info.can_install.then(|| view! {
                    <button class="btn pri" type="button" on:click=move |_| u.install()>{words::sheet::INSTALL}</button>
                })}
            }
            .into_any(),
            (None, _) => view! {
                <button class="btn" type="button" disabled=move || u.asking.get() on:click=move |_| u.check()>
                    {move || if u.asking.get() { text::send::button::CHECKING } else { words::settings::CHECK }}
                </button>
            }
            .into_any(),
        };
        let error = u.error.get();
        view! {
            <div class="row upd-row">
                <span class="lbl">
                    <span class=class>{title}</span>
                    <span class="hint">{hint}</span>
                </span>
                <span class="acts">{acts}</span>
            </div>
            {busy.then(|| view! {
                <div class="row block upd-down">
                    <Bar u/>
                    <span class="sub">{progress_text(&info)}</span>
                </div>
            })}
            {error.map(|e| view! { <div class="row"><span class="upd-error" role="alert">{e}</span></div> })}
        }
        .into_any()
    }
}

/// A version is out and not installing: Settings' tab that holds the rows wears a dot.
pub fn waiting(u: Updates) -> bool {
    u.info.with(|i| {
        i.as_ref().is_some_and(|i| {
            i.available.is_some()
                && !matches!(i.phase, UpdatePhase::Downloading | UpdatePhase::Installing)
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_read_in_megabytes() {
        assert_eq!(mb(0), "۰");
        assert_eq!(mb(200_000), "۱");
        assert_eq!(mb(12 * 1024 * 1024 + 9), "۱۲");
    }

    #[test]
    fn the_sheet_follows_the_phase() {
        let mut u = UpdateDto::default();
        assert!(stage(Some(&u), None) == Stage::Ready);
        assert!(stage(Some(&u), Some("e".into())) == Stage::Failed("e".into()));
        // An error of the last try is over once a new one runs.
        u.phase = UpdatePhase::Downloading;
        assert!(stage(Some(&u), Some("e".into())) == Stage::Downloading);
        u.phase = UpdatePhase::Installing;
        assert!(stage(Some(&u), None) == Stage::Installing);
    }

    #[test]
    fn percent_needs_a_size() {
        let mut u = UpdateDto {
            downloaded: 50,
            ..UpdateDto::default()
        };
        assert_eq!(percent(&u), None);
        u.total = Some(200);
        assert_eq!(percent(&u), Some(25));
        u.downloaded = 500;
        assert_eq!(percent(&u), Some(100));
    }
}
