//! The bell in Today's toolbar and its list: what Shenavar told you, new and earlier. The app keeps
//! every notification (`reminder::keep`), under «مزاحم نشو» too; a row opens the day or the screen it
//! is about, and nothing is sent from here.

use domain::{Date, Minutes};
use dto::{NoticeDto, NoticeKind, NoticesDto};
use leptos::portal::Portal;
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::hooks::use_navigate;
use text::notice::list as words;

use crate::app::{Ctx, Icon, ctx};
use crate::pop::Pop;
use crate::{api, format, icons};

/// Reads the list; the bell rings when it grew.
pub fn refresh(c: Ctx) {
    spawn_local(async move {
        if let Ok(n) = api::notices().await {
            c.notices.try_set(Some(n));
        }
    });
}

fn unread(n: &NoticesDto) -> usize {
    n.items.iter().filter(|x| !x.read).count()
}

/// A row's mark: its icon, and the class its tile takes its color from (ui/css/today.css).
fn mark(k: NoticeKind) -> (&'static str, &'static str) {
    match k {
        NoticeKind::Approved => (icons::CHECK, "ok"),
        NoticeKind::Rejected => (icons::X, "no"),
        NoticeKind::WomenDay => (icons::LEAVE, "leave"),
        NoticeKind::Remote => (icons::HOME, "remote"),
        NoticeKind::NoteDiffers => (icons::DEVICE, "plain"),
        NoticeKind::Birthday => (icons::CAKE, "party"),
        NoticeKind::NewVersion => (icons::DOWNLOAD, "new"),
        NoticeKind::SyncFailed => (icons::SYNC, "plain"),
        NoticeKind::Unknown => (icons::BELL, "plain"),
    }
}

/// The line under a row's title: what it was, and the day it is about; a failed sync's own time.
fn line(n: &NoticeDto) -> String {
    match (n.kind, n.about) {
        (NoticeKind::SyncFailed, _) if n.text.is_empty() => text::common::date::DayTime {
            day: format::weekday_day(n.date),
            time: format::clock(n.at),
        }
        .to_string(),
        // Its title names the day.
        (NoticeKind::NoteDiffers, _) => n.text.clone(),
        (_, Some(d)) => words::Row {
            what: n.text.as_str(),
            day: format::weekday_day(d),
        }
        .to_string(),
        _ => n.text.clone(),
    }
}

/// When it was given: the time today, «دیروز», then the date.
fn when(today: Date, date: Date, at: Minutes) -> String {
    if date >= today {
        format::clock(at)
    } else if date == today.add_days(-1) {
        text::common::date::YESTERDAY.into()
    } else {
        format::day_month(date.jalali())
    }
}

/// Where a press goes; `None`: it is only read.
fn way(n: &NoticeDto) -> Option<String> {
    match (n.kind, n.about) {
        (NoticeKind::SyncFailed, _) => Some("/settings".into()),
        (NoticeKind::WomenDay, _) => Some("/requests?kind=women".into()),
        (_, Some(d)) => Some(crate::pages::day_href(d.jalali())),
        _ => None,
    }
}

#[component]
pub fn Bell() -> impl IntoView {
    let c = ctx();
    let pop = Pop::new();
    let new = Memo::new(move |_| c.notices.with(|n| n.as_ref().map_or(0, unread)));
    // Rings when something new comes while the window is open, not when it is only drawn.
    let rings = RwSignal::new(false);
    Effect::new(move |before: Option<usize>| {
        let n = new.get();
        if before.is_some_and(|b| n > b) && c.notices.with_untracked(Option::is_some) {
            rings.set(false);
            request_animation_frame(move || {
                rings.try_set(true);
            });
        }
        n
    });
    let label = move || match new.get() {
        0 => words::TITLE.to_string(),
        n => words::title_with(format::num(n)),
    };
    view! {
        <div class="bell" node_ref=pop.anchor>
            <button class="tbb icon" type="button" aria-haspopup="dialog" aria-label=label title=words::TITLE
                aria-expanded=move || pop.expanded() class:rings=move || rings.get()
                on:animationend=move |_| rings.set(false)
                on:click=move |_| pop.toggle()>
                <Icon d=icons::BELL/>
            </button>
            {move || (new.get() > 0).then(|| view! { <i class="bell-dot" aria-hidden="true"></i> })}
        </div>
        <Portal>
            <Show when=move || pop.shown()>
                <div class="notices glass dialog-glass" class:leaving=move || pop.leaving() role="dialog"
                    aria-label=words::TITLE tabindex="-1" node_ref=pop.pane>
                    <Panel pop/>
                </div>
            </Show>
        </Portal>
    }
}

#[component]
fn Panel(pop: Pop) -> impl IntoView {
    let c = ctx();
    let go = use_navigate();
    // Its dots shrink away before the rows change places.
    let reading = RwSignal::new(false);
    let mark_read = move |id: Option<i64>| {
        spawn_local(async move {
            if let Ok(n) = api::read_notices(id).await {
                c.notices.try_set(Some(n));
                reading.try_set(false);
            }
        });
    };
    let press = StoredValue::new_local(move |n: NoticeDto| {
        if !n.read {
            mark_read(Some(n.id));
        }
        if n.kind == NoticeKind::NewVersion {
            pop.close();
            c.updates.open.set(true);
        } else if let Some(to) = way(&n) {
            pop.close();
            go(&to, Default::default());
        }
    });
    let row = move |today: Date, n: NoticeDto| {
        let (icon, tone) = mark(n.kind);
        let (title, sub, time, new) = (
            n.title.clone(),
            line(&n),
            when(today, n.date, n.at),
            !n.read,
        );
        view! {
            <button type="button" class="row notice" class:new=new on:click=move |_| press.with_value(|p| p(n.clone()))>
                <span class=format!("ig {tone}") aria-hidden="true"><Icon d=icon/></span>
                <span class="two"><span class="n">{title}</span><span class="sub">{sub}</span></span>
                <span class="sub when">{time}</span>
                {if new {
                    view! { <i class="new-dot" role="img" aria-label=words::FRESH></i> }.into_any()
                } else {
                    view! { <i class="new-dot none" aria-hidden="true"></i> }.into_any()
                }}
            </button>
        }
    };
    let group = move |title: &'static str, today: Date, items: Vec<NoticeDto>| {
        (!items.is_empty()).then(|| {
            view! {
                <section>
                    <h3 class="cap">{title}</h3>
                    <div class="grp">{items.into_iter().map(|n| row(today, n)).collect_view()}</div>
                </section>
            }
        })
    };
    let any_new = move || {
        c.notices
            .with(|n| n.as_ref().is_some_and(|n| unread(n) > 0))
    };
    view! {
        <header class="notices-h">
            <h2>{words::TITLE}</h2>
            {move || any_new().then(|| view! {
                <button class="btn" type="button" on:click=move |_| {
                    reading.set(true);
                    if crate::motion::reduced() {
                        mark_read(None);
                    } else {
                        set_timeout(move || mark_read(None), std::time::Duration::from_millis(180));
                    }
                }>{words::READ_ALL}</button>
            })}
            <button class="btn round" type="button" aria-label=words::SETTINGS title=words::SETTINGS
                on:click={
                    let go = use_navigate();
                    move |_| {
                        pop.close();
                        crate::pages::settings::remember("notify");
                        go("/settings", Default::default());
                    }
                }>
                <Icon d=icons::SET/>
            </button>
        </header>
        <div class="notices-l" class:reading=move || reading.get()>
            {move || c.notices.with(|n| match n {
                Some(n) if !n.items.is_empty() => {
                    let (new, old): (Vec<_>, Vec<_>) = n.items.iter().cloned().partition(|x| !x.read);
                    view! { {group(words::FRESH, n.today, new)}{group(words::EARLIER, n.today, old)} }.into_any()
                }
                _ => view! {
                    <div class="notices-0"><Icon d=icons::BELL/><b>{words::EMPTY}</b></div>
                }.into_any(),
            })}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mehr(d: u8) -> Date {
        Date::from_jalali(1405, 7, d).unwrap()
    }

    fn notice(kind: NoticeKind, text: &str, about: Option<Date>) -> NoticeDto {
        NoticeDto {
            id: 1,
            kind,
            title: String::new(),
            text: text.into(),
            date: mehr(18),
            jalali: mehr(18).jalali(),
            at: Minutes::hm(17, 40),
            about,
            read: false,
        }
    }

    #[test]
    fn a_row_says_what_and_which_day() {
        let n = notice(NoticeKind::Rejected, "مرخصی روزانه", Some(mehr(11)));
        assert_eq!(line(&n), "مرخصی روزانه · شنبه ۱۱ مهر");
        assert_eq!(way(&n).as_deref(), Some("/day/1405/07/11"));
        let n = notice(NoticeKind::SyncFailed, "", None);
        assert_eq!(line(&n), "شنبه ۱۸ مهر، ۱۷:۴۰");
        let n = notice(NoticeKind::Birthday, "تولد نفر یک", None);
        assert_eq!((line(&n).as_str(), way(&n)), ("تولد نفر یک", None));
    }

    #[test]
    fn a_row_says_when() {
        let at = Minutes::hm(9, 15);
        assert_eq!(when(mehr(19), mehr(19), at), "۹:۱۵");
        assert_eq!(when(mehr(19), mehr(18), at), "دیروز");
        assert_eq!(when(mehr(19), mehr(12), at), "۱۲ مهر");
    }
}
