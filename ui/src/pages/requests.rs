//! Requests: what was asked for this period and what became of it, the leave that is left, a new request, and
//! the queue of those put aside to go together. On the sheet beside the calendar (`RequestsPanel`), or, with
//! Settings → «چیدمان» → «درخواست‌ها داخل تقویم» off, on a screen of their own (`Requests`).

mod form;
mod list;

use domain::{DateRange, Minutes};
use dto::{LeavesDto, RequestDto};
use leptos::prelude::*;
use leptos_router::hooks::use_query_map;
use text::requests as words;

pub use form::Writer;
use list::List;

use crate::app::{Icon, Toolbar, ctx};
use crate::duo::{self, Pick};
use crate::format::{clock, days_hours, month_year, num, span};
use crate::icons::{self, Tile};
use crate::pages::leaves::{Kind, Prefill};
use crate::pages::month::DaySheet;
use crate::panel::PanelHead;
use crate::{api, send};

/// What the sheet shows of them.
#[derive(Debug, Clone, PartialEq)]
// One at a time, in a signal: a box would only make each match longer.
#[allow(clippy::large_enum_variant)]
pub enum Step {
    List,
    Balance,
    /// A new request, or an edit; without a kind it starts with the kinds.
    New(Prefill),
    Queue,
}

/// The period's requests, and why they didn't come. The last ones stay while others load.
fn load(range: Signal<Option<DateRange>>) -> (Memo<Option<LeavesDto>>, Memo<Option<String>>) {
    let c = ctx();
    let r = LocalResource::new(move || {
        c.epoch.track();
        let range = range.get();
        async move { api::leaves_in(range).await }
    });
    let list = Memo::new(move |was: Option<&Option<LeavesDto>>| match r.get() {
        Some(Ok(l)) => Some(l),
        _ => was.cloned().flatten(),
    });
    let failed = Memo::new(move |_| match r.get() {
        Some(Err(e)) => Some(api::error_text(&e)),
        _ => None,
    });
    (list, failed)
}

/// Which part of them [`show`] opens.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Show {
    List,
    Queue,
}

/// Opens the requests, from anywhere in the window: on the calendar's sheet, or on their own screen.
pub fn show(
    c: crate::app::Ctx,
    navigate: &impl Fn(&str, leptos_router::NavigateOptions),
    what: Show,
) {
    let inside = c.exp.get_untracked().requests_in_calendar;
    let at = leptos::prelude::window()
        .location()
        .pathname()
        .unwrap_or_default();
    let there = if inside {
        at.starts_with("/month") || at.starts_with("/day")
    } else {
        at.starts_with("/requests")
    };
    c.show_requests.set(Some(what));
    if !there {
        navigate(
            if inside { "/month" } else { "/requests" },
            Default::default(),
        );
    }
}

/// Goes where [`show`] asks, and tells the queue's pill while the queue is in view.
fn follow(step: RwSignal<Step>) {
    let c = ctx();
    Effect::new(move |_| {
        if let Some(what) = c.show_requests.get() {
            c.show_requests.set(None);
            step.set(match what {
                Show::List => Step::List,
                Show::Queue => Step::Queue,
            });
        }
    });
    Effect::new(move |_| c.in_queue.set(step.with(|s| *s == Step::Queue)));
    on_cleanup(move || {
        c.in_queue.try_set(false);
    });
}

/// The requests on the sheet beside the calendar, of the period it shows.
#[component]
pub fn RequestsPanel(
    on_close: Callback<()>,
    /// The period the calendar shows; the current one while it isn't known.
    #[prop(into)]
    range: Signal<Option<DateRange>>,
) -> impl IntoView {
    let (list, failed) = load(range);
    let step = RwSignal::new(Step::List);
    follow(step);
    let name = Signal::derive(move || {
        range
            .get()
            .or_else(|| list.with(|l| l.as_ref().map(|l| l.range)))
            .map(|r| month_year(r.end.jalali()))
            .unwrap_or_default()
    });
    let go = Callback::new(move |s: Step| step.set(s));
    let home = Callback::new(move |()| step.set(Step::List));
    move || match step.get() {
        Step::List => view! {
            <PanelHead title=words::TITLE.to_string() over=name close=on_close list=true/>
            <div class="panel-b"><List list=list failed=failed go=go/></div>
        }
        .into_any(),
        s => view! { <Aside step=s list=list go=go home=home/> }.into_any(),
    }
}

/// Everything but the list.
#[component]
fn Aside(
    step: Step,
    list: Memo<Option<LeavesDto>>,
    go: Callback<Step>,
    home: Callback<()>,
) -> impl IntoView {
    match step {
        Step::List => ().into_any(),
        Step::Balance => view! { <Balance list=list home=home/> }.into_any(),
        Step::New(prefill) => view! { <Writer prefill=prefill back=home/> }.into_any(),
        Step::Queue => view! { <Queue go=go home=home/> }.into_any(),
    }
}

/// The leave that is left, what this period took of it, and the leaves with a limit of their own (the board
/// ReqBalance).
#[component]
fn Balance(list: Memo<Option<LeavesDto>>, home: Callback<()>) -> impl IntoView {
    view! {
        <PanelHead title=words::balance::TITLE.to_string() over=Signal::stored(words::TITLE.to_string()) close=home list=true/>
        <div class="panel-b steps"><Left list=list/></div>
    }
}

/// What `Balance` says, on the sheet or beside the list while no request is chosen.
#[component]
fn Left(list: Memo<Option<LeavesDto>>) -> impl IntoView {
    use words::balance as w;
    let c = ctx();
    let women = move || {
        c.status
            .get()
            .and_then(Result::ok)
            .is_some_and(|s| s.women_day)
    };
    let part = |n: Minutes, of: Minutes| f64::from(n.0.max(0)) / f64::from(of.0.max(1)) * 100.0;
    let quota = move |l: &LeavesDto| {
        let day = l.daily_leave;
        let taken = Minutes((l.used - l.used_pending).0.max(0));
        let left = l.balance.map(|b| b.to_end_of_year);
        let whole = left.unwrap_or(Minutes::ZERO) + l.used;
        // «هر روز ۹ ساعت», or «۸:۴۵» where a day isn't whole hours.
        let hours = if day.0 % 60 == 0 {
            num(day.0 / 60)
        } else {
            span(day)
        };
        let last = l
            .balance
            .map(|b| {
                format!(
                    " · {}",
                    w::to_last_period(days_hours(b.to_end_of_last_period, day))
                )
            })
            .unwrap_or_default();
        view! {
            <div class="grp left-card">
                <p class="sub">{w::TO_YEAR_END}</p>
                <b class="left-n">{left.map_or_else(|| w::UNKNOWN.to_string(), |l| days_hours(l, day))}</b>
                <div class="meter9" aria-hidden="true">
                    <span class="presence" style=format!("width: {:.1}%", part(taken, whole))></span>
                    <span class="pending" style=format!("width: {:.1}%; --i: 1", part(l.used_pending, whole))></span>
                </div>
                <p class="st"><span class="dot presence"></span>{w::used(span(taken))}</p>
                {(l.used_pending > Minutes::ZERO).then(|| view! { <p class="st"><span class="dot pending"></span>{w::pending(span(l.used_pending))}</p> })}
                <p class="under">{w::day_is(hours)}{last}</p>
            </div>
        }
    };
    let limit = move |name: String, used: u32, allowed: u32, note: String, i: usize| {
        let over = used > allowed;
        let pct = part(Minutes(used as i32), Minutes(allowed.max(1) as i32)).min(100.0);
        view! {
            <div class="row block limit" style=format!("--i: {i}")>
                <span class="lim-h"><span>{name}</span><b>{words::limits::Used { used: num(used), allowed: num(allowed) }.to_string()}</b></span>
                <div class="meter9" class:over=over aria-hidden="true"><span class="presence" style=format!("width: {pct:.1}%")></span></div>
                <p class="under">{if over {
                    words::limits::OVER.to_string()
                } else if used == allowed {
                    words::limits::FULL.to_string()
                } else {
                    note
                }}</p>
            </div>
        }
    };
    view! {
            {move || match list.get() {
                None => view! { <div class="grp left-card" aria-hidden="true"><span class="bone" style="width: 40%"></span><span class="bone" style="width: 60%; height: 24px"></span><span class="bone" style="width: 100%"></span></div> }.into_any(),
                Some(l) => {
                    let limits = l.limits.map(|m| {
                        let sick_note = if m.year_known {
                            words::limits::left(num(m.sick_allowed.saturating_sub(m.sick_used)))
                        } else {
                            words::limits::ONLY_SEEN.to_string()
                        };
                        view! {
                            <section>
                                <h3 class="cap">{words::limits::TITLE}</h3>
                                <div class="grp">
                                    {limit(words::limits::sick(num(m.year.start.jalali().year)), m.sick_used, m.sick_allowed, sick_note, 0)}
                                    {women().then(|| limit(
                                        Kind::Women.label(crate::pages::leaves::es(c.status.get_untracked().and_then(Result::ok).as_ref())).to_string(),
                                        m.women_used,
                                        m.women_allowed,
                                        String::from(if m.women_used == 0 { words::limits::WOMEN_FREE } else { words::limits::WOMEN_TAKEN }),
                                        1,
                                    ))}
                                </div>
                            </section>
                        }
                    });
                    view! { {quota(&l)}{limits} }.into_any()
                }
            }}
    }
}

/// A queued request in the queue's words: its kind, and the day and hours.
fn queued(r: &RequestDto) -> (Kind, &'static str, String) {
    let hours = |date, a, b| {
        format!(
            "{} · {}",
            form::on_day(date),
            words::timeline::Stay {
                start: clock(a),
                end: clock(b),
            }
        )
    };
    let whole = |date: domain::Date, until: Option<domain::Date>| {
        let days = until.map_or(1, |u| {
            DateRange {
                start: date,
                end: u,
            }
            .days()
            .count()
        });
        format!("{} · {}", form::on_day(date), words::lists::days(num(days)))
    };
    match r {
        RequestDto::ManualPunch { date, at, kind, .. } => (
            Kind::Punch,
            if *kind == dto::PunchKind::In {
                words::lists::ENTRY
            } else {
                words::lists::EXIT
            },
            format!("{} · {}", form::on_day(*date), clock(*at)),
        ),
        RequestDto::HourlyLeave {
            date, start, end, ..
        } => (
            Kind::Hourly,
            Kind::Hourly.name(),
            hours(*date, *start, *end),
        ),
        RequestDto::OvertimePermit {
            date, start, end, ..
        } => (
            Kind::Overtime,
            Kind::Overtime.name(),
            hours(*date, *start, *end),
        ),
        RequestDto::Mission {
            date, start, end, ..
        } => (
            Kind::Mission,
            Kind::Mission.name(),
            hours(*date, *start, *end),
        ),
        RequestDto::DailyLeave { date, until, .. } => {
            (Kind::Daily, Kind::Daily.name(), whole(*date, *until))
        }
        RequestDto::SickLeave { date, until, .. } => (
            Kind::Sick,
            crate::status::whole_day_name(Some(dto::LeaveKind::Sick)),
            whole(*date, *until),
        ),
        RequestDto::WomenLeave { date, until, .. } => (
            Kind::Women,
            crate::status::whole_day_name(Some(dto::LeaveKind::Women)),
            whole(*date, *until),
        ),
        RequestDto::UnpaidLeave { date, until, .. } => (
            Kind::Unpaid,
            crate::status::whole_day_name(Some(dto::LeaveKind::Unpaid)),
            whole(*date, *until),
        ),
        // Edits and withdrawals never wait here.
        r => (
            Kind::Punch,
            text::common::request::UNKNOWN,
            crate::status::request_text(r),
        ),
    }
}

/// Opens the confirm dialog for the whole queue. It empties once sending starts, not when the dialog opens: a
/// canceled send leaves it as it was.
fn send_queue() {
    let c = ctx();
    let all: Vec<RequestDto> = c
        .queue
        .with_untracked(|q| q.iter().flat_map(|q| q.requests.iter().cloned()).collect());
    if all.is_empty() {
        return;
    }
    send::open(send::Batch {
        after: vec![None; all.len()],
        requests: all,
        from_queue: true,
        ..send::Batch::default()
    });
}

/// The requests put aside («افزودن به صف»), to go in one batch (the board ReqQueue).
#[component]
fn Queue(go: Callback<Step>, home: Callback<()>) -> impl IntoView {
    let c = ctx();
    let n = Memo::new(move |_| send::queued(c));
    let rows = Memo::new(move |_| {
        let mut seen: Vec<(String, usize)> = Vec::new();
        c.queue.with(|q| {
            q.iter()
                .enumerate()
                .flat_map(|(i, x)| x.requests.first().map(|r| (i, r.clone())))
                .map(|(i, r)| {
                    // The same request twice has two rows.
                    let text = crate::status::request_text(&r);
                    let again = match seen.iter_mut().find(|(t, _)| *t == text) {
                        Some((_, n)) => {
                            *n += 1;
                            *n
                        }
                        None => {
                            seen.push((text.clone(), 0));
                            0
                        }
                    };
                    (i, format!("{text}#{again}"), r)
                })
                .collect::<Vec<_>>()
        })
    });
    // Emptied (sent, or cleared): there is nothing left to see here.
    Effect::new(move |was: Option<usize>| {
        let now = n.get();
        if now == 0 && was.is_some_and(|w| w > 0) {
            home.run(());
        }
        now
    });
    let take_out = move |key: String, row: Option<web_sys::Element>| {
        let around = crate::glide::Around::of(&row.into_iter().collect::<Vec<_>>());
        let at = rows.with_untracked(|r| r.iter().find(|r| r.1 == key).map(|r| r.0));
        if let Some(i) = at {
            c.queue.update(|q| {
                q.remove(i);
            });
        }
        around.settle();
    };
    view! {
        <PanelHead title=Signal::derive(move || words::queue::title(num(n.get())))
            over=Signal::stored(words::queue::OVER.to_string()) close=home list=true/>
        <div class="panel-b steps queue">
            <ul class="grp reqs">
                <For each=move || rows.get() key=|r| r.1.clone() children=move |(i, key, r)| {
                    let (kind, name, line) = queued(&r);
                    let (icon, tone) = kind.look();
                    view! {
                        <li class="req" style=format!("--i: {i}")>
                            <div class="req-in">
                                <Tile d=icon tone=tone size=30/>
                                <div class="req-b"><span class="t">{name}</span><span class="sub">{line}</span></div>
                                <button class="ibtn plain" type="button" aria-label=words::queue::REMOVE title=words::queue::REMOVE
                                    on:click=move |e| take_out(key.clone(), crate::glide::holds(&e, ".req"))><Icon d=icons::X/></button>
                            </div>
                        </li>
                    }
                }/>
            </ul>
            <button class="btn pri wide-btn" type="button" disabled=move || n.get() == 0 || !send::can_open(c)
                on:click=move |_| send_queue()>{words::queue::SEND}</button>
            <div class="acts halves">
                <button class="btn" type="button" on:click=move |_| go.run(Step::New(Prefill::default()))>{words::NEW_REQUEST}</button>
                <button class="btn" type="button" on:click=move |_| c.queue.set(Vec::new())>{words::queue::CLEAR}</button>
            </div>
            <p class="under">{words::queue::NOTE}</p>
        </div>
    }
}

/// The Requests screen: the list, and beside it the chosen request's day, a form, the queue, or the leave that is
/// left. In a smaller window the list is alone until one of those opens.
#[component]
pub fn Requests() -> impl IntoView {
    let q = use_query_map();
    let (list, failed) = load(Signal::stored(None));
    let step = RwSignal::new(Step::List);
    follow(step);
    // A link can ask for a form: `/requests?kind=punch&date=…`.
    Effect::new(move |_| {
        let p = q.with(|q| Prefill::from_query(|k| q.get(k).unwrap_or_default()));
        if p.kind.is_some() {
            step.set(Step::New(p));
        }
    });
    let wide = duo::wide();
    let chosen = RwSignal::new(None::<String>);
    let day = Memo::new(move |_| {
        let key = chosen.get()?;
        list.with(|l| {
            let all = list::items(l.as_ref()?);
            all.into_iter()
                .find(|i| i.key == key)
                .map(|i| i.date.jalali())
        })
    });
    let pick = Pick {
        wide,
        now: Signal::derive(move || chosen.get().filter(|_| step.with(|s| *s == Step::List))),
        choose: Callback::new(move |key| {
            step.set(Step::List);
            chosen.set(Some(key));
        }),
    };
    let go = Callback::new(move |s: Step| {
        if wide.get_untracked() && s == Step::Balance {
            // It is what is beside the list anyway.
            chosen.set(None);
            step.set(Step::List);
        } else {
            step.set(s);
        }
    });
    let home = Callback::new(move |()| step.set(Step::List));
    let leave = Callback::new(move |()| chosen.set(None));
    let over = Signal::derive(move || {
        list.with(|l| l.as_ref().map(|l| month_year(l.range.end.jalali())))
            .unwrap_or_default()
    });
    let beside = Memo::new(move |_| wide.get() || step.with(|s| *s != Step::List));
    let resting = Memo::new(move |_| step.with(|s| *s == Step::List));
    view! {
        <Toolbar title=words::TITLE.into()/>
        <div class="body requests-page">
            <div class="duo" class:one=move || !beside.get()>
                <div class="panel-b req-list">
                    <header class="cal-top">
                        <div class="stack">
                            <p class="sub">{move || over.get()}</p>
                            <h1 class="lt">{words::TITLE}</h1>
                        </div>
                    </header>
                    <List list=list failed=failed go=go pick=pick/>
                </div>
                <Show when=move || beside.get()>
                    <aside class="cal-panel glass sheet-glass">
                        {move || match (resting.get(), day.with(Option::is_some)) {
                            (false, _) => view! { <Aside step=step.get() list=list go=go home=home/> }.into_any(),
                            (true, true) => view! { <DaySheet selected=day asked=Signal::stored(None) note=Signal::stored(false) close=leave home=leave/> }.into_any(),
                            (true, false) => view! {
                                <header class="panel-h list"><div class="stack"><h2>{words::balance::TITLE}</h2></div></header>
                                <div class="panel-b steps"><Left list=list/></div>
                            }.into_any(),
                        }}
                    </aside>
                </Show>
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::Date;

    #[test]
    fn a_queued_request_is_named_with_its_day() {
        let d = Date::from_jalali(1405, 7, 19).unwrap();
        let r = RequestDto::HourlyLeave {
            date: d,
            start: Minutes::hm(15, 0),
            end: Minutes::hm(17, 0),
            note: String::new(),
        };
        let (kind, name, line) = queued(&r);
        assert_eq!((kind, name), (Kind::Hourly, "مرخصی ساعتی"));
        assert_eq!(line, "یکشنبه ۱۹ مهر · ۱۵:۰۰ تا ۱۷:۰۰");
        let r = RequestDto::DailyLeave {
            date: d,
            until: Some(d.add_days(2)),
            note: String::new(),
        };
        assert_eq!(queued(&r).2, "یکشنبه ۱۹ مهر · ۳ روز");
    }
}
