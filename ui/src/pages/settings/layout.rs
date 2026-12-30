//! «چیدمان»: what has a place of its own on the side bar, the window, and the clock.

use dto::{ErrorDto, StartupDto};
use leptos::prelude::*;
use leptos::task::spawn_local;
use text::settings as words;

use super::{Label, SwitchRow, hint, of};
use crate::app::{Ctx, ctx, toast_to};
use crate::{api, exp, format};

/// How Shenavar starts and closes: one state for the two tabs that show it.
#[derive(Clone, Copy)]
pub struct Startup {
    c: Ctx,
    info: RwSignal<Option<StartupDto>>,
}

impl Startup {
    pub fn new(c: Ctx) -> Startup {
        let s = Startup {
            c,
            info: RwSignal::new(None),
        };
        s.apply(api::startup());
        s
    }

    fn apply(self, f: impl Future<Output = Result<StartupDto, ErrorDto>> + 'static) {
        spawn_local(async move {
            match f.await {
                Ok(v) => {
                    crate::titlebar::remember(self.c.own_bar, v.own_title_bar);
                    self.info.try_set(Some(v));
                }
                Err(e) => {
                    toast_to(self.c.toast, api::error_text(&e));
                    // The switch goes back.
                    self.info.try_update(|_| ());
                }
            }
        });
    }

    fn read(self, f: impl Fn(&StartupDto) -> bool + Send + Sync + 'static) -> Signal<bool> {
        Signal::derive(move || self.info.with(|i| i.as_ref().is_some_and(&f)))
    }

    pub fn waiting(self) -> Signal<bool> {
        Signal::derive(move || self.info.with(Option::is_none))
    }

    pub fn at_login(self) -> Signal<bool> {
        self.read(|s| s.at_login)
    }

    pub fn hidden(self) -> Signal<bool> {
        self.read(|s| s.tray && s.hidden)
    }

    /// It stays by the clock when the window is closed.
    pub fn stays(self) -> Signal<bool> {
        self.read(|s| s.tray && s.close_to_tray)
    }

    /// The look the desktop shows through was picked, but this window isn't see-through yet.
    pub fn to_reopen(self) -> Signal<bool> {
        self.read(|s| s.clear_window && !s.clear_now)
    }

    pub fn set_clear(self, on: bool) {
        self.apply(api::set_clear_window(on));
    }

    pub fn own_bar(self) -> Signal<bool> {
        self.read(|s| s.own_title_bar)
    }

    pub fn trayless(self) -> Signal<bool> {
        Signal::derive(move || self.info.with(|i| i.as_ref().is_none_or(|s| !s.tray)))
    }

    /// Why there is no choice, on a desktop without a tray.
    pub fn no_tray(self) -> Signal<String> {
        Signal::derive(move || {
            let without = self.info.with(|i| i.as_ref().is_some_and(|s| !s.tray));
            if without {
                words::window::NO_TRAY.into()
            } else {
                String::new()
            }
        })
    }

    pub fn set_login(self, on: bool) {
        let hidden = self
            .info
            .with_untracked(|i| i.as_ref().is_some_and(|s| s.hidden));
        self.apply(async move { api::set_startup(on, hidden).await });
    }

    fn set_hidden(self, hidden: bool) {
        self.apply(async move { api::set_startup(true, hidden).await });
    }

    pub fn set_stay(self, on: bool) {
        self.apply(async move { api::set_close_to_tray(on).await });
    }

    fn set_bar(self, ours: bool) {
        self.apply(async move { api::set_title_bar(ours).await });
    }
}

/// One of the layout's switches: `on` and `set` read and write its field of `Ctx::exp`.
fn placed(
    c: Ctx,
    key: &'static str,
    text: &'static str,
    note: &'static str,
    on: fn(&exp::Exp) -> bool,
    set: fn(&mut exp::Exp, bool),
) -> impl IntoView {
    view! {
        <SwitchRow text=text hint=hint(note) on=Signal::derive(move || on(&c.exp.get()))
            set=move |v: bool| {
                exp::set(key, v);
                c.exp.update(|e| set(e, v));
            }/>
    }
}

/// Two choices, side by side; `second` is the pressed one when true.
fn pair(
    name: &'static str,
    first: &'static str,
    last: &'static str,
    second: Signal<bool>,
    off: Signal<bool>,
    set: impl Fn(bool) + Copy + 'static,
) -> impl IntoView {
    view! {
        <span class="seg" role="group" aria-label=name>
            <button type="button" disabled=move || off.get() aria-pressed=move || (!second.get()).to_string()
                on:click=move |_| set(false)>{first}</button>
            <button type="button" disabled=move || off.get() aria-pressed=move || second.get().to_string()
                on:click=move |_| set(true)>{last}</button>
        </span>
    }
}

#[component]
pub fn Layout() -> impl IntoView {
    let c = ctx();
    let start = expect_context::<Startup>();
    let autostarts = Memo::new({
        let on = start.at_login();
        move |_| on.get()
    });
    view! {
        <div class="set-col"><section>
            <h2 class="cap">{words::experiment::SIDEBAR}</h2>
            <div class="grp">
                {placed(c, exp::REQUESTS, words::experiment::REQUESTS, words::experiment::REQUESTS_NOTE,
                    |e| e.requests_in_calendar, |e, v| e.requests_in_calendar = v)}
                {placed(c, exp::ISSUES, words::experiment::ISSUES, words::experiment::ISSUES_NOTE,
                    |e| e.issues_in_calendar, |e, v| e.issues_in_calendar = v)}
                {placed(c, exp::EXCEL, words::experiment::EXCEL, words::experiment::EXCEL_NOTE,
                    |e| e.excel_hidden, |e, v| e.excel_hidden = v)}
            </div>
        </section></div>
        <div class="set-col">
        <section>
            <h2 class="cap">{words::window::SECTION}</h2>
            <div class="grp">
                <div class="row">
                    <Label text=words::window::TITLE_BAR hint=hint(words::window::TITLE_BAR_NOTE)/>
                    {pair(words::window::TITLE_BAR, words::window::TITLE_BAR_SYSTEM, words::window::TITLE_BAR_OURS,
                        start.own_bar(), start.waiting(), move |ours| start.set_bar(ours))}
                </div>
                <div class="row">
                    <Label text=words::window::ON_CLOSE hint=start.no_tray()/>
                    {
                        let stays = start.stays();
                        pair(words::window::ON_CLOSE, words::window::KEEP_IN_TRAY, words::window::QUIT,
                            Signal::derive(move || !stays.get()), start.trayless(), move |quit| start.set_stay(!quit))
                    }
                </div>
                <SwitchRow text=words::window::AUTOSTART on=start.at_login() disabled=start.waiting()
                    set=move |on: bool| start.set_login(on)/>
                <Show when=move || autostarts.get()>
                    <div class="row fold-row">
                        <Label text=words::window::ON_AUTOSTART hint=start.no_tray()/>
                        {pair(words::window::ON_AUTOSTART, words::window::OPEN_WINDOW, words::window::STAY_IN_TRAY,
                            start.hidden(), start.trayless(), move |hidden| start.set_hidden(hidden))}
                    </div>
                </Show>
            </div>
        </section>
        <Zone/>
        </div>
    }
}

/// The minutes in «+۳:۳۰», «-2» or «5:00».
fn parse_offset(typed: &str) -> Option<i32> {
    let t = format::latin(typed).replace(['−', '–'], "-");
    let t = t.trim();
    let (sign, rest) = match t.strip_prefix('-') {
        Some(r) => (-1, r),
        None => (1, t.strip_prefix('+').unwrap_or(t)),
    };
    let minutes = match rest.split_once(':') {
        Some((h, m)) => h.parse::<i32>().ok()? * 60 + m.parse::<i32>().ok()?,
        None => rest.parse::<i32>().ok()? * 60,
    };
    Some(sign * minutes)
}

/// The clock's time zone: the computer's, Tehran's, or another UTC offset.
#[component]
fn Zone() -> impl IntoView {
    const TEHRAN: i32 = 210;
    let c = ctx();
    let offset = of(c, None, |s| s.utc_offset_minutes);
    let now = of(c, String::new(), |s| {
        words::time::Clock {
            time: format::clock(s.now),
            day: format::weekday_day(s.today),
        }
        .to_string()
    });
    // «دیگر» is open while another offset is saved, or once it is picked.
    let open = RwSignal::new(false);
    let typed = RwSignal::new(String::new());
    let error = RwSignal::new(None::<String>);
    let other = Memo::new(move |_| open.get() || offset.get().is_some_and(|m| m != TEHRAN));
    let set = move |m: Option<i32>| {
        error.set(None);
        spawn_local(async move {
            match api::set_utc_offset(m).await {
                Ok(s) => c.status.set(Some(Ok(s))),
                Err(e) => {
                    error.try_set(Some(api::error_text(&e)));
                }
            }
        });
    };
    let pick = move |m: Option<i32>| {
        open.set(false);
        set(m);
    };
    let submit = move |e: leptos::ev::SubmitEvent| {
        e.prevent_default();
        match parse_offset(&typed.get_untracked()) {
            Some(m) => set(Some(m)),
            None => error.set(Some(words::time::BAD_OFFSET.into())),
        }
    };
    Effect::new(move |_| {
        if other.get() {
            typed.set(format::utc_offset(offset.get().unwrap_or(TEHRAN)));
        }
    });
    view! {
        <section>
            <h2 class="cap">{words::time::TITLE}</h2>
            <div class="grp">
                <div class="row">
                    <span class="lbl">
                        <span>{words::time::ZONE}</span>
                        <span class="hint"><crate::motion::Swap value=now/></span>
                    </span>
                    <span class="seg wrap" role="group" aria-label=words::time::ZONE>
                        <button type="button" aria-pressed=move || (!other.get() && offset.get().is_none()).to_string()
                            on:click=move |_| pick(None)>{words::time::COMPUTER}</button>
                        <button type="button" aria-pressed=move || (!other.get() && offset.get() == Some(TEHRAN)).to_string()
                            on:click=move |_| pick(Some(TEHRAN))>{words::time::TEHRAN}</button>
                        <button type="button" aria-pressed=move || other.get().to_string()
                            on:click=move |_| open.set(true)>{words::time::OTHER}</button>
                    </span>
                </div>
                <Show when=move || other.get()>
                    <form class="row fold-row" on:submit=submit>
                        <label class="lbl" for="utc-offset">
                            <span>{words::time::OFFSET}</span>
                            <span class="hint">{words::time::OFFSET_EXAMPLE}</span>
                        </label>
                        <span class="acts">
                            <input id="utc-offset" class="input ltr clockf" type="text" maxlength="6" autocomplete="off"
                                prop:value=move || typed.get() on:input=move |e| typed.set(event_target_value(&e))/>
                            <button class="btn" type="submit">{text::fields::SAVE}</button>
                        </span>
                    </form>
                </Show>
                {move || error.get().map(|e| view! { <div class="row fold-row" role="alert"><span class="hint bad">{e}</span></div> })}
            </div>
        </section>
    }
}

#[cfg(test)]
mod tests {
    use super::parse_offset;

    #[test]
    fn an_offset_is_read_as_people_write_it() {
        assert_eq!(parse_offset("+۳:۳۰"), Some(210));
        assert_eq!(parse_offset("3:30"), Some(210));
        assert_eq!(parse_offset("-۲:۰۰"), Some(-120));
        assert_eq!(parse_offset("−5"), Some(-300));
        assert_eq!(parse_offset("تهران"), None);
        assert_eq!(parse_offset(""), None);
    }
}
