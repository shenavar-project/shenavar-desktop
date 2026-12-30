//! Settings, after the boards SettingsAccount, SettingsRules, SettingsNotify, Settings and
//! SettingsLayout: six tabs in the toolbar, each a title and its groups, two columns where they fit.
//! What the calendar counts by (the period, remote days, a request's defaults) is a tab here, not on the
//! calendar as the boards had it (`calset`; asked 1405/10/07). Everything but the rules is saved as it is
//! changed.

mod account;
mod alerts;
mod layout;
pub mod look;
pub use look::picture as skin_picture;

use dto::{ErrorDto, StatusDto};
use leptos::prelude::*;
use leptos::task::spawn_local;
use text::settings as words;

use crate::app::{Ctx, Toolbar, ctx, toast_to};
use crate::fields::{Choice, Switch};
use crate::motion::Swap;
use crate::{api, update};

#[component]
pub fn Settings() -> impl IntoView {
    let c = ctx();
    provide_context(layout::Startup::new(c));
    let tab = RwSignal::new(Tab::saved());
    let new_version = Signal::derive(move || update::waiting(c.updates));
    let tab_btn = move |t: Tab| {
        let dot = move || t == Tab::Account && new_version.get();
        view! {
            <button class="tbb" type="button" role="tab" aria-selected=move || (tab.get() == t).to_string()
                aria-pressed=move || (tab.get() == t).to_string() class:has-dot=dot
                on:click=move |_| { tab.set(t); t.save(); }>
                {t.label()}
                {move || dot().then(|| view! {
                    <span class="tbb-dot" title=words::headline::NEW_VERSION></span>
                })}
            </button>
        }
    };
    // The next tab comes in from its own side of the row: a later one from the left.
    let side = Memo::new(move |before: Option<&(usize, &'static str)>| {
        let now = Tab::ALL.iter().position(|t| *t == tab.get()).unwrap_or(0);
        match before {
            Some(&(was, _)) if now > was => (now, "later"),
            Some(&(was, _)) if now < was => (now, "earlier"),
            _ => (now, ""),
        }
    });
    // A tab is built when it is first opened, and kept: what is typed in one survives a look at
    // another.
    let seen = RwSignal::new(vec![tab.get_untracked()]);
    Effect::new(move |_| {
        let t = tab.get();
        if !seen.with_untracked(|s| s.contains(&t)) {
            seen.update(|s| s.push(t));
        }
    });
    let pane = move |t: Tab| {
        let built = Memo::new(move |_| seen.with(|s| s.contains(&t)));
        view! {
            <div class="set-pane" role="tabpanel" aria-label=t.label()
                hidden=move || tab.get() != t>
                {move || built.get().then(|| match t {
                    Tab::Account => view! { <account::Account/> }.into_any(),
                    Tab::Calendar => view! { <crate::pages::calset::CalendarSettings/> }.into_any(),
                    Tab::Rules => view! { <crate::pages::rules::RulesTab/> }.into_any(),
                    Tab::Alerts => view! { <alerts::Alerts/> }.into_any(),
                    Tab::Look => view! { <look::Look/> }.into_any(),
                    Tab::Layout => view! { <layout::Layout/> }.into_any(),
                })}
            </div>
        }
    };
    view! {
        <Toolbar title=words::TITLE.into() lead=Box::new(move || view! {
            <span class="tb-tabs" role="tablist" aria-label=words::TABS>
                {Tab::ALL.into_iter().map(tab_btn).collect_view()}
            </span>
        }.into_any())/>
        <div class="body settings" data-side=move || side.get().1>
            <h1 class="lt"><Swap value=Signal::derive(move || tab.get().label().to_string())/></h1>
            {Tab::ALL.into_iter().map(pane).collect_view()}
        </div>
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tab {
    Account,
    Calendar,
    Rules,
    Alerts,
    Look,
    Layout,
}

/// Opens Settings on this tab next time (the bell's way to «اعلان و صدا»).
pub fn remember(tab: &str) {
    if let Some(s) = web_sys::window().and_then(|w| w.local_storage().ok().flatten()) {
        let _ = s.set_item("settings-tab", tab);
    }
}

impl Tab {
    const ALL: [Tab; 6] = [
        Tab::Account,
        Tab::Calendar,
        Tab::Rules,
        Tab::Alerts,
        Tab::Look,
        Tab::Layout,
    ];

    fn label(self) -> &'static str {
        match self {
            Tab::Account => words::tab::ACCOUNT,
            Tab::Calendar => words::tab::CALC,
            Tab::Rules => words::tab::RULES,
            Tab::Alerts => words::tab::ALERTS,
            Tab::Look => words::tab::LOOK,
            Tab::Layout => words::tab::LAYOUT,
        }
    }

    fn key(self) -> &'static str {
        match self {
            Tab::Account => "account",
            Tab::Calendar => "calc",
            Tab::Rules => "rules",
            Tab::Alerts => "notify",
            Tab::Look => "app",
            Tab::Layout => "layout",
        }
    }

    /// The tab a stored name means. The layout's switches were «آزمایشی» once (`exp`).
    fn from_key(key: &str) -> Tab {
        if key == "exp" {
            return Tab::Layout;
        }
        Tab::ALL
            .into_iter()
            .find(|t| t.key() == key)
            .unwrap_or(Tab::Account)
    }

    /// The tab open last time (this window only; a convenience, so failures are ignored).
    fn saved() -> Tab {
        let key = web_sys::window()
            .and_then(|w| w.local_storage().ok().flatten())
            .and_then(|s| s.get_item("settings-tab").ok().flatten())
            .unwrap_or_default();
        Tab::from_key(&key)
    }

    fn save(self) {
        remember(self.key());
    }
}

/// Something of the status, as it was last known: a refresh doesn't make a switch blink.
pub fn of<T: Clone + PartialEq + Send + Sync + 'static>(
    c: Ctx,
    first: T,
    read: impl Fn(&StatusDto) -> T + Send + Sync + 'static,
) -> Memo<T> {
    Memo::new(move |before: Option<&T>| match c.status.get() {
        Some(Ok(s)) => read(&s),
        _ => before.cloned().unwrap_or_else(|| first.clone()),
    })
}

/// Saves a setting: the status it leaves is shown at once, or what went wrong.
pub fn save(c: Ctx, f: impl Future<Output = Result<StatusDto, ErrorDto>> + 'static) {
    spawn_local(async move {
        match f.await {
            Ok(s) => c.status.set(Some(Ok(s))),
            Err(e) => {
                toast_to(c.toast, api::error_text(&e));
                // The control goes back to what is saved.
                c.refresh();
            }
        }
    });
}

/// A setting's name, and a phrase about it.
#[component]
pub fn Label(
    text: &'static str,
    #[prop(into, optional)] hint: Option<Signal<String>>,
) -> impl IntoView {
    view! {
        <span class="lbl">
            <span>{text}</span>
            {hint.map(|h| move || {
                let h = h.get();
                (!h.is_empty()).then(|| view! { <span class="hint">{h}</span> })
            })}
        </span>
    }
}

/// A row with a switch.
#[component]
pub fn SwitchRow(
    text: &'static str,
    #[prop(into, optional)] hint: Option<Signal<String>>,
    #[prop(into)] on: Signal<bool>,
    #[prop(into)] set: Callback<bool>,
    #[prop(into, optional)] disabled: Signal<bool>,
) -> impl IntoView {
    let hint = hint.unwrap_or_default();
    view! {
        <div class="row">
            <Label text=text hint=hint/>
            <Switch on=on label=text set=set disabled=disabled/>
        </div>
    }
}

/// A fixed phrase as a [`Label`]'s hint.
pub fn hint(s: &'static str) -> Signal<String> {
    Signal::stored(s.to_string())
}

/// The rows of a drop-down of whole numbers, each with its label.
pub fn choices(values: &[u32], label: impl Fn(u32) -> String) -> Vec<Choice> {
    values.iter().map(|&v| Choice::new(v, label(v))).collect()
}

#[cfg(test)]
mod tests {
    use super::Tab;

    #[test]
    fn an_older_versions_tab_still_opens_something() {
        assert_eq!(Tab::from_key("rules"), Tab::Rules);
        assert_eq!(Tab::from_key("exp"), Tab::Layout);
        assert_eq!(Tab::from_key("calc"), Tab::Calendar);
        assert_eq!(Tab::from_key(""), Tab::Account);
        for t in Tab::ALL {
            assert_eq!(Tab::from_key(t.key()), t);
        }
    }
}
