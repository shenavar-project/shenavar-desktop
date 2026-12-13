//! The update found by the app (`app/src/update.rs`): a pill at the window's foot, a sheet with the
//! version's changelog and «به‌روزرسانی و شروع دوباره», and the rows of Settings and About. The app checks by itself
//! (30 s after start, then every 6 hours) and sends `update` whenever what it knows changes; this
//! side only reads `update_status` then. «بعداً» hides the pill until the next start.

use dto::{UpdateDto, UpdatePhase};
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::api;
use crate::app::{Icon, ctx};
use crate::changelog::parse;
use crate::format::fa;

const ICON_DOWN: &str = "M12 4v11M7 10l5 5 5-5M5 20h14";
const ICON_X: &str = "M6 6l12 12M18 6L6 18";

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

    fn phase(self) -> UpdatePhase {
        self.info
            .with(|i| i.as_ref().map(|u| u.phase).unwrap_or_default())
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

/// "۱۲٫۴ مگابایت": bytes as megabytes, one decimal, in Persian digits.
fn mb(bytes: u64) -> String {
    let tenths = bytes * 10 / (1024 * 1024);
    fa(&format!("{}.{}", tenths / 10, tenths % 10)).replace('.', "٫")
}

/// The download's share done, 0–100, when the size is known.
fn percent(u: &UpdateDto) -> Option<u64> {
    u.total
        .filter(|t| *t > 0)
        .map(|t| u.downloaded.min(t) * 100 / t)
}

fn progress_text(u: &UpdateDto) -> String {
    match u.phase {
        UpdatePhase::Installing => "در حال نصب…".into(),
        _ => match u.total {
            Some(t) if t > 0 => format!("{} از {} مگابایت", mb(u.downloaded), mb(t)),
            _ => format!("{} مگابایت دریافت شد", mb(u.downloaded)),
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
            format!("در حال دریافت نسخه {}", fa(&found.version))
        } else {
            format!("نسخه {} آمده", fa(&found.version))
        };
        let width = percent(&info).unwrap_or(8);
        Some(view! {
            <div class="send-pill upd-pill" class:busy=busy role="status" aria-live="polite">
                <button class="send-pill-main" type="button" on:click=move |_| u.open.set(true)
                    title="دیدن تازه‌های نسخه و نصب آن">
                    <span class="upd-badge" aria-hidden="true"><Icon d=ICON_DOWN/></span>
                    <span class="send-pill-t">
                        <span>{line}</span>
                        {if busy {
                            view! {
                                <span class="pill-bar"><span style=format!("width: {width}%")></span></span>
                            }.into_any()
                        } else {
                            view! { <span class="upd-sub">"تازه‌ها را ببین و نصبش کن"</span> }.into_any()
                        }}
                    </span>
                </button>
                {(!busy).then(|| view! {
                    <button class="icon-btn upd-x" type="button" title="بعداً" aria-label="بعداً"
                        on:click=move |_| u.later.set(Some(version.clone()))>
                        <Icon d=ICON_X/>
                    </button>
                })}
            </div>
        })
    }
}

/// The sheet: the version's changelog, then install (or why it can't here), its progress, its error.
#[component]
pub fn UpdateSheet() -> impl IntoView {
    let c = ctx();
    let u = c.updates;
    let close = move || u.open.set(false);
    let _esc = window_event_listener(leptos::ev::keydown, move |e| {
        if e.key() == "Escape" && u.open.get_untracked() {
            close();
        }
    });
    let card = NodeRef::<leptos::html::Div>::new();
    Effect::new(move |_| {
        if let Some(el) = card.get() {
            let first = el
                .query_selector(".btn.pri")
                .ok()
                .flatten()
                .and_then(|b| wasm_bindgen::JsCast::dyn_into::<web_sys::HtmlElement>(b).ok());
            let _ = first.map_or_else(|| el.focus(), |b| b.focus());
        }
    });
    let trap = move |e: leptos::ev::KeyboardEvent| {
        if e.key() == "Tab"
            && let Some(el) = card.get_untracked()
        {
            crate::send::keep_focus_in(&el, &e);
        }
    };
    move || {
        if !u.open.get() {
            return None;
        }
        let info = u.info.get()?;
        let found = u.found()?;
        let notes = parse(&format!("## {}\n{}", found.version, found.notes))
            .into_iter()
            .next();
        let phase = u.phase();
        let busy = matches!(phase, UpdatePhase::Downloading | UpdatePhase::Installing);
        let error = u.error.get().or_else(|| info.error.clone());
        let lead = if info.can_install {
            format!(
                "نسخه {} را داری. شناور نسخه تازه را دریافت می‌کند، امضایش را بررسی می‌کند، نصبش می‌کند و دوباره باز می‌شود.",
                fa(&info.current)
            )
        } else {
            format!(
                "نسخه {} را داری و این یکی خودش به‌روز نمی‌شود (مثل نسخه قابل‌حمل ویندوز): نسخه تازه را از همان‌جایی بگیر که این را گرفتی.",
                fa(&info.current)
            )
        };
        let width = percent(&info);
        Some(view! {
            <div class="modal-bg upd-bg" on:click=move |_| close()>
                <div class="modal upd-card" role="dialog" aria-modal="true" aria-labelledby="upd-title"
                    aria-describedby="upd-lead" tabindex="-1" node_ref=card on:keydown=trap
                    on:click=|e| e.stop_propagation()>
                    <div class="upd-art" aria-hidden="true"><Icon d=ICON_DOWN/></div>
                    <h2 id="upd-title" class="upd-title">{format!("نسخه {} آمده", fa(&found.version))}</h2>
                    <p id="upd-lead" class="sub upd-lead">{lead}</p>
                    <div class="upd-notes">
                        {notes.map(|r| view! {
                            {r.note.map(|n| view! { <p class="sub">{fa(&n)}</p> })}
                            {r.groups.into_iter().map(|g| view! {
                                <div class="upd-group">
                                    <span class="v">{g.title}</span>
                                    <ul class="changes">
                                        {g.items.into_iter().map(|i| view! { <li>{fa(&i)}</li> }).collect_view()}
                                    </ul>
                                </div>
                            }).collect_view()}
                        })}
                    </div>
                    {busy.then(|| view! {
                        <div class="upd-progress" role="progressbar" aria-valuemin="0" aria-valuemax="100"
                            aria-valuenow=width.map(|w| w.to_string())>
                            <span class="pill-bar" class:indeterminate=width.is_none()>
                                <span style=format!("width: {}%", width.unwrap_or(30))></span>
                            </span>
                            <span class="sub">{progress_text(&info)}</span>
                        </div>
                    })}
                    {(info.asks_password && info.can_install && !busy).then(|| view! {
                        <p class="sub upd-hint">"برای نصب، سیستم رمز ورود رایانه را می‌پرسد."</p>
                    })}
                    {error.map(|e| view! { <p class="upd-error" role="alert">{e}</p> })}
                    <div class="upd-acts">
                        {if info.can_install {
                            view! {
                                <button class="btn" type="button" on:click={
                                    let version = found.version.clone();
                                    move |_| {
                                        // «بعداً» puts the pill away until the next start, as the pill's ×.
                                        if !busy {
                                            u.later.set(Some(version.clone()));
                                        }
                                        close();
                                    }
                                }>
                                    {if busy { "ادامه در پس‌زمینه" } else { "بعداً" }}
                                </button>
                                <button class="btn pri" type="button" disabled=busy on:click=move |_| u.install()>
                                    {match phase {
                                        UpdatePhase::Downloading => "در حال دریافت…",
                                        UpdatePhase::Installing => "در حال نصب…",
                                        _ => "به‌روزرسانی و شروع دوباره",
                                    }}
                                </button>
                            }.into_any()
                        } else {
                            view! { <button class="btn pri" type="button" on:click=move |_| close()>"باشه"</button> }.into_any()
                        }}
                    </div>
                </div>
            </div>
        })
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
            return view! { <div class="row"><span class="sub">"در حال خواندن…"</span></div> }
                .into_any();
        };
        let current = format!("نسخه {}", fa(&info.current));
        if !info.enabled {
            return view! {
                <div class="row">
                    <span class="lbl">
                        <span>{current}</span>
                        <span class="hint">"این یک ساخته‌ی محلی است و خودش به‌روزرسانی را بررسی نمی‌کند."</span>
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
            Some(f) => (format!("نسخه {} آمده", fa(&f.version)), "upd-state new"),
            None if info.up_to_date => ("به‌روز است".to_string(), "upd-state ok"),
            None => (format!("{current} را داری"), ""),
        };
        let hint = match &found {
            Some(_) if info.can_install && info.asks_password => {
                "دانلودش می‌کند، امضایش را بررسی می‌کند و نصبش می‌کند (رمز ورود رایانه را می‌پرسد)؛ بعد دوباره باز می‌شود."
            }
            Some(_) if info.can_install => {
                "دانلودش می‌کند، امضایش را بررسی می‌کند و نصبش می‌کند؛ بعد دوباره باز می‌شود."
            }
            Some(_) => {
                "این نسخه خودش به‌روز نمی‌شود (مثل نسخه قابل‌حمل): نسخه تازه را از همان‌جایی بگیر که این را گرفتی."
            }
            None if info.up_to_date => {
                "تازه‌ترین نسخه را داری. شناور هر ۶ ساعت یک بار دوباره بررسی می‌کند."
            }
            None => "شناور خودش هم هر ۶ ساعت یک بار بررسی می‌کند.",
        };
        let acts = match (&found, busy) {
            (Some(_), true) => view! {
                <button class="btn pri" type="button" disabled>
                    {if info.phase == UpdatePhase::Installing { "در حال نصب…" } else { "در حال دانلود…" }}
                </button>
            }
            .into_any(),
            (Some(_), false) => view! {
                <button class="btn" type="button" on:click=move |_| u.open.set(true)>"تازه‌ها"</button>
                {info.can_install.then(|| view! {
                    <button class="btn pri" type="button" on:click=move |_| u.install()>"دانلود و نصب"</button>
                })}
            }
            .into_any(),
            (None, _) => view! {
                <button class="btn" type="button" disabled=move || u.asking.get() on:click=move |_| u.check()>
                    {move || if u.asking.get() { "در حال بررسی…" } else { "بررسی به‌روزرسانی" }}
                </button>
            }
            .into_any(),
        };
        let width = percent(&info);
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
                <div class="row upd-row-progress">
                    <div class="upd-progress" role="progressbar" aria-valuemin="0" aria-valuemax="100"
                        aria-valuenow=width.map(|w| w.to_string()) aria-label="دانلود به‌روزرسانی">
                        <span class="pill-bar" class:indeterminate=width.is_none()>
                            <span style=format!("width: {}%", width.unwrap_or(30))></span>
                        </span>
                        <span class="sub">{progress_text(&info)}</span>
                    </div>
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
        assert_eq!(mb(0), "۰٫۰");
        assert_eq!(mb(13 * 1024 * 1024 / 2), "۶٫۵");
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
