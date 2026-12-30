//! A short note on what each screen is for and how its numbers and controls work in Shenavar. It opens under
//! the screen's title: by pressing it, by F1 (the platform's help key) and from the right-click menu
//! («i» on the login screen, which has no title bar of its own). A popover (HIG › Popovers: small,
//! one at a time, closes on an outside press or Esc).
//!
//! The text is written from the rules in `CLAUDE.md` and from what the screens really show, and
//! stays short (HIG › Offering help: tied to the task at hand, no lessons on standard controls);
//! the long version is Help. A dot on the login screen's button says "not read yet", and goes once
//! the note has been opened.

use leptos::prelude::*;
use leptos_router::components::A;
use text::info as words;
use wasm_bindgen::JsCast;

use crate::app::Icon;
use crate::fields::on_outside_press;

const ICON_INFO: &str = "M12 21a9 9 0 1 0 0-18 9 9 0 0 0 0 18zM9.6 9a2.4 2.4 0 1 1 3.93 1.85c-.86.72-1.53 1.24-1.53 2.15M12 16.5h.01";

/// What one screen's note says.
#[derive(PartialEq, Eq)]
pub struct Info {
    /// Remembers that the note was read.
    pub key: &'static str,
    pub title: &'static str,
    pub lead: &'static str,
    /// A short heading and a sentence or two each.
    pub points: &'static [(&'static str, &'static str)],
    /// Keys that work on this screen, and what they do.
    pub keys: &'static [(&'static str, &'static str)],
    /// «بیشتر در راهنما» is offered where Help has more to say.
    pub help: bool,
}

static TODAY: Info = Info {
    key: "today",
    title: text::calendar::nav::TODAY,
    lead: words::today::LEAD,
    points: &[
        (words::today::LEAVE_TITLE, words::today::LEAVE),
        (words::today::CORE_TITLE, words::today::CORE),
        (words::today::MISSING_TITLE, words::today::MISSING),
    ],
    keys: &[],
    help: true,
};

static CALENDAR: Info = Info {
    key: "calendar",
    title: text::calendar::TITLE,
    lead: words::calendar::LEAD,
    points: &[
        (text::day::TITLE, words::calendar::DAY),
        (words::calendar::COLORS_TITLE, words::calendar::COLORS),
        (words::calendar::ROWS_TITLE, words::calendar::ROWS),
        (text::calendar::toolbar::QUICK, words::calendar::QUICK),
    ],
    keys: &[("← →  ↑ ↓", words::calendar::KEY_DIVIDER)],
    help: true,
};

static ISSUES: Info = Info {
    key: "issues",
    title: text::day::issues::TITLE,
    lead: words::problems::LEAD,
    points: &[
        (words::problems::WHICH_TITLE, words::problems::WHICH),
        (words::problems::NO_GUESS_TITLE, words::problems::NO_GUESS),
        (
            words::problems::NO_PUNCHES_TITLE,
            words::problems::NO_PUNCHES,
        ),
        (
            text::calendar::cell::NEEDS_LEAVE,
            words::problems::NEEDS_LEAVE,
        ),
    ],
    keys: &[],
    help: true,
};

static BALANCE: Info = Info {
    key: "balance",
    title: text::balance::TITLE,
    lead: words::balance::LEAD,
    points: &[
        (words::balance::SIGN_TITLE, words::balance::SIGN),
        (words::balance::INCOMPLETE_TITLE, words::balance::INCOMPLETE),
        (words::balance::AVERAGES_TITLE, words::balance::AVERAGES),
        (text::common::period::WORD_PERIOD, words::balance::PERIOD),
    ],
    keys: &[],
    help: true,
};

static REPORTS: Info = Info {
    key: "reports",
    title: text::calendar::toolbar::REPORTS_LABEL,
    lead: words::reports::LEAD,
    points: &[
        (text::reports::export::TITLE, words::reports::EXPORT),
        (text::reports::system::TITLE, words::reports::SYSTEM),
        (text::reports::import::TITLE, words::reports::IMPORT),
        (words::reports::SKIPPED_TITLE, words::reports::SKIPPED),
    ],
    keys: &[],
    help: false,
};

static REQUESTS: Info = Info {
    key: "requests",
    title: text::issues::group::REQUESTS,
    lead: words::requests::LEAD,
    points: &[
        (words::requests::BEFORE_TITLE, words::requests::BEFORE),
        (text::requests::kind::DAILY_LEAVE, words::requests::DAILY),
        (words::requests::QUEUE_TITLE, words::requests::QUEUE),
        (words::requests::EDIT_TITLE, words::requests::EDIT),
    ],
    keys: &[],
    help: true,
};

static SETTINGS: Info = Info {
    key: "settings",
    title: text::settings::TITLE,
    lead: words::settings::LEAD,
    points: &[
        (text::settings::tab::RULES, words::settings::RULES),
        (text::fields::SAVE, words::settings::SAVE),
        (words::settings::PASSWORD_TITLE, words::settings::PASSWORD),
        (text::settings::sync::UPDATE, words::settings::UPDATE),
    ],
    keys: &[("Ctrl ,   ⌘ ,", words::settings::KEY_OPEN)],
    help: false,
};

static SIMULATOR: Info = Info {
    key: "simulator",
    title: text::settings::more::SIMULATOR,
    lead: words::help::SIMULATOR,
    points: &[],
    keys: &[],
    help: true,
};

static HELP: Info = Info {
    key: "help",
    title: text::settings::more::HELP,
    lead: words::help::LEAD,
    points: &[
        (text::settings::more::SIMULATOR, words::help::SIMULATOR),
        (words::help::ICONS_TITLE, words::help::ICONS),
    ],
    keys: &[],
    help: false,
};

static ABOUT: Info = Info {
    key: "about",
    title: text::settings::more::ABOUT,
    lead: words::about::LEAD,
    points: &[
        (words::about::CONSENT_TITLE, words::about::CONSENT),
        (text::settings::sync::UPDATE, words::about::UPDATE),
    ],
    keys: &[],
    help: false,
};

static CHANGES: Info = Info {
    key: "changes",
    title: text::settings::sync::CHANGES,
    lead: words::changes::LEAD,
    points: &[],
    keys: &[],
    help: false,
};

/// The login screen has no toolbar; it shows the same button.
pub static SETUP: Info = Info {
    key: "setup",
    title: words::setup::TITLE,
    lead: words::setup::LEAD,
    points: &[
        (words::setup::PASSWORD_TITLE, words::setup::PASSWORD),
        (words::setup::SYSTEM_TITLE, words::setup::SYSTEM),
        (words::setup::AWAY_TITLE, words::setup::AWAY),
    ],
    keys: &[],
    help: false,
};

/// The note for the screen at `path`, if it has one.
pub fn for_path(path: &str) -> Option<&'static Info> {
    let first = path.trim_start_matches('/').split('/').next().unwrap_or("");
    Some(match first {
        "" => &TODAY,
        "month" | "day" => &CALENDAR,
        "issues" => &ISSUES,
        "balance" => &BALANCE,
        "reports" => &REPORTS,
        "requests" | "leaves" => &REQUESTS,
        "settings" => &SETTINGS,
        "help" => &HELP,
        "simulator" => &SIMULATOR,
        "about" => &ABOUT,
        "changes" => &CHANGES,
        "setup" => &SETUP,
        _ => return None,
    })
}

const SEEN: &str = "info-seen";

fn storage() -> Option<web_sys::Storage> {
    web_sys::window()?.local_storage().ok().flatten()
}

fn seen(key: &str) -> bool {
    storage()
        .and_then(|s| s.get_item(SEEN).ok().flatten())
        .is_some_and(|v| v.split(',').any(|k| k == key))
}

fn mark_seen(key: &str) {
    if let Some(s) = storage() {
        let mut all = s.get_item(SEEN).ok().flatten().unwrap_or_default();
        if !all.split(',').any(|k| k == key) {
            if !all.is_empty() {
                all.push(',');
            }
            all.push_str(key);
            let _ = s.set_item(SEEN, &all);
        }
    }
}

/// The note's text now: the calendar drawn as bars has the balance's.
fn on_screen(i: &'static Info) -> &'static Info {
    let bars = i.key == CALENDAR.key
        && document()
            .query_selector(".cal-bars")
            .ok()
            .flatten()
            .is_some();
    if bars { &BALANCE } else { i }
}

/// The note, and what opens it: the screen's `title`, or an «i». `fixed` shows one screen's note
/// whatever the route (the login screen); otherwise the route decides.
#[component]
pub fn InfoButton(
    #[prop(optional)] fixed: Option<&'static Info>,
    #[prop(optional)] title: Option<String>,
) -> impl IntoView {
    let location = leptos_router::hooks::use_location();
    let info = Memo::new(move |_| fixed.or_else(|| for_path(&location.pathname.get())));
    let title = StoredValue::new(title);
    let open = RwSignal::new(false);
    let leaving = RwSignal::new(false);
    let unread = RwSignal::new(false);
    let root = NodeRef::<leptos::html::Span>::new();

    let close = move || {
        if !open.get_untracked() || leaving.get_untracked() {
            return;
        }
        leaving.set(true);
        set_timeout(
            move || {
                open.set(false);
                leaving.set(false);
            },
            std::time::Duration::from_millis(130),
        );
    };
    let show = move || {
        if open.get_untracked() {
            return;
        }
        if let Some(i) = info.get_untracked() {
            mark_seen(i.key);
            unread.set(false);
        }
        // F1 from a scrolled page: the toolbar (and the note under it) is out of view, so bring
        // it back first.
        if let Some(r) = root.get_untracked()
            && r.get_bounding_client_rect().top() < 0.0
        {
            r.scroll_into_view();
        }
        leaving.set(false);
        open.set(true);
    };
    let toggle = move || {
        if open.get_untracked() {
            close()
        } else {
            show()
        }
    };

    // The right-click menu's «درباره‌ی این صفحه».
    let asked = crate::app::ctx().info_ask;
    Effect::watch(move || asked.get(), move |_, _, _| show(), false);
    // Whether this screen's note was read before.
    Effect::new(move |_| {
        unread.set(info.get().is_some_and(|i| !seen(i.key)));
    });
    // Another screen closes it.
    if fixed.is_none() {
        Effect::new(move |_| {
            location.pathname.track();
            open.set(false);
            leaving.set(false);
        });
    }
    on_outside_press(root, move || open.get_untracked(), close);
    let keys = window_event_listener(leptos::ev::keydown, move |e| {
        match e.key().as_str() {
            "F1" if info.get_untracked().is_some() => {
                e.prevent_default();
                toggle();
            }
            "Escape" if open.get_untracked() => {
                // Only when focus isn't in something that closes on its own Esc first.
                let in_list = e
                    .target()
                    .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                    .is_some_and(|el| el.closest("[role=combobox]").ok().flatten().is_some());
                if !in_list {
                    close();
                }
            }
            _ => {}
        }
    });
    on_cleanup(move || keys.remove());

    move || {
        let Some(i) = info.get() else {
            return title
                .get_value()
                .map(|t| view! { <span class="tbt">{t}</span> }.into_any());
        };
        Some({
            view! {
                <span class="pginfo" node_ref=root class:open=move || open.get() && !leaving.get()>
                    {match title.get_value() {
                        Some(t) => view! {
                            <button class="tbt info-t" type="button" aria-haspopup="dialog" title=words::note::TIP
                                aria-expanded=move || open.get().to_string() on:click=move |_| toggle()>{t}<Icon d=crate::icons::DOWN/></button>
                        }.into_any(),
                        None => view! {
                            <button class="tbb info-btn" type="button" aria-haspopup="dialog"
                                aria-expanded=move || open.get().to_string()
                                aria-label=move || if unread.get() {
                                    words::note::label_unread(i.title)
                                } else {
                                    words::note::label(i.title)
                                }
                                title=words::note::TIP
                                on:click=move |_| toggle()>
                                <Icon d=ICON_INFO/>
                                <Show when=move || unread.get()><span class="info-dot" aria-hidden="true"></span></Show>
                            </button>
                        }.into_any(),
                    }}
                    <Show when=move || open.get()>{move || { let i = on_screen(i); view! {
                        <div class="info-pop glass" class:leaving=move || leaving.get()
                            role="dialog" aria-label=words::note::label(i.title)>
                            <div class="info-head">
                                <span class="info-badge" aria-hidden="true"><Icon d=ICON_INFO/></span>
                                <h2 class="info-title">{i.title}</h2>
                            </div>
                            <p class="info-lead">{i.lead}</p>
                            <ul class="info-list">
                                {i.points.iter().enumerate().map(|(n, (h, t))| view! {
                                    <li style=format!("--i: {n}")><b>{*h}</b><span>{*t}</span></li>
                                }).collect_view()}
                            </ul>
                            {(!i.keys.is_empty()).then(|| view! {
                                <div class="info-keys">
                                    {i.keys.iter().map(|(k, t)| view! {
                                        <span><kbd class="ltr">{*k}</kbd>{*t}</span>
                                    }).collect_view()}
                                </div>
                            })}
                            <div class="info-foot">
                                <span class="sub"><kbd class="ltr">"F1"</kbd>{words::note::KEY}</span>
                                {i.help.then(|| view! {
                                    <A href="/help" attr:class="info-more">{words::note::MORE}</A>
                                })}
                            </div>
                        </div>
                    } }}</Show>
                </span>
            }.into_any()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::for_path;

    #[test]
    fn every_screen_has_a_note_and_the_calendar_covers_its_days() {
        for p in [
            "/",
            "/month",
            "/month/1405/08",
            "/day/1405/08/26",
            "/issues",
            "/balance",
            "/balance/1405/8",
            "/reports",
            "/requests",
            "/leaves",
            "/settings",
            "/help",
            "/simulator",
            "/about",
            "/changes",
            "/setup",
        ] {
            assert!(for_path(p).is_some(), "{p}");
        }
        assert_eq!(for_path("/day/1405/08/26").map(|i| i.key), Some("calendar"));
        assert!(for_path("/nowhere").is_none());
    }

    #[test]
    fn notes_stay_short() {
        // HIG › Offering help: brief. A note is read in a popover, not a page.
        for p in [
            "/",
            "/month",
            "/issues",
            "/balance",
            "/reports",
            "/requests",
            "/settings",
            "/help",
            "/simulator",
            "/about",
            "/changes",
            "/setup",
        ] {
            let i = for_path(p).expect("note");
            assert!(i.points.len() <= 4, "{p}");
            let words: usize = i.lead.split_whitespace().count()
                + i.points
                    .iter()
                    .map(|(h, t)| h.split_whitespace().count() + t.split_whitespace().count())
                    .sum::<usize>();
            assert!(words <= 95, "{p}: {words} words");
        }
    }
}
