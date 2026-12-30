//! Problems, after the boards CalendarProblems and ProblemKinds: a row a problem (its day, what
//! happened, and the one thing to do about it), those that need the user first and those that are
//! only told after them. In the calendar's sheet ([`IssuesPanel`]), or on a screen of their own
//! ([`Issues`]) when the layout keeps them out of the calendar.
//!
//! On their own screen, in a wide window, the chosen problem's day is beside the list (`duo`), and the forms
//! that settle it open there.
//!
//! A problem that was settled doesn't just vanish: its tile turns into a tick, and the row folds.

use std::time::Duration;

use dto::{IssueDto, IssueKind, IssuesDto, PolicyBounds, PunchKind, RequestDto};
use leptos::prelude::*;
use leptos_router::components::A;
use text::common;
use text::issues as words;

use crate::app::{Icon, Toolbar, ctx, current_period, fetch};
use crate::duo::{self, Pick};
use crate::format::{clock, jalali_path, num, period_title, span, weekday_day};
use crate::motion::Swap;
use crate::pages::day_href;
use crate::pages::leaves::Prefill;
use crate::pages::month::DaySheet;
use crate::quick::QuickButton;
use crate::{api, icons, send};

/// The filter over the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Filter {
    All,
    Punches,
    Requests,
}

impl Filter {
    fn takes(self, k: IssueKind) -> bool {
        match self {
            Filter::All => true,
            Filter::Punches => about_punches(k),
            Filter::Requests => !about_punches(k),
        }
    }
}

/// Punches the user can add settle these; the rest are about requests.
fn about_punches(k: IssueKind) -> bool {
    matches!(
        k,
        IssueKind::UnpairedPunch
            | IssueKind::NoPunches
            | IssueKind::RemoteNotEntered
            | IssueKind::NotedNotEntered
            | IssueKind::WorkOnDayOff
            | IssueKind::LateEntry
            | IssueKind::LongGap
    )
}

/// An unpaired punch's sides: the entries left without an exit and the exits without an entry
/// (`IssueDto::unpaired`; an older core sent none, and then the first entry and last exit tell).
fn sides(i: &IssueDto) -> (Vec<domain::Minutes>, Vec<domain::Minutes>) {
    if i.unpaired.is_empty() {
        return match (i.first_in, i.last_out) {
            (Some(a), None) => (vec![a], Vec::new()),
            (None, Some(b)) => (Vec::new(), vec![b]),
            _ => (Vec::new(), Vec::new()),
        };
    }
    let of = |kind| {
        i.unpaired
            .iter()
            .filter(|p| p.kind == kind)
            .map(|p| p.at)
            .collect()
    };
    (of(PunchKind::In), of(PunchKind::Out))
}

/// `۸:۰۵ و ۱۶:۴۰`.
fn times(at: &[domain::Minutes]) -> String {
    at.iter()
        .map(|&m| clock(m))
        .collect::<Vec<_>>()
        .join(common::LIST_AND)
}

/// The noted times the system lacks: `خروج ۱۷:۱۰ فقط در یادداشت`.
fn noted_title(i: &IssueDto) -> String {
    use words::noted as w;
    let of = |kind| i.noted.iter().find(|p| p.kind == kind).map(|p| clock(p.at));
    match (of(PunchKind::In), of(PunchKind::Out)) {
        (Some(entry), Some(exit)) => w::Both { entry, exit }.to_string(),
        (Some(entry), None) => w::entry(entry),
        (None, Some(exit)) => w::exit(exit),
        (None, None) => w::KIND.into(),
    }
}

/// What a row says and how it looks.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Look {
    title: String,
    /// What it did to the balance, or what is there.
    sub: String,
    icon: &'static str,
    /// The tile's color token.
    tone: &'static str,
}

fn look(i: &IssueDto, policy: Option<PolicyBounds>) -> Look {
    let t = |m: Option<domain::Minutes>| m.map_or_else(|| common::UNKNOWN_TIME.into(), clock);
    let act = || words::group::NEEDS_ACTION.to_string();
    let (title, sub, icon, tone) = match i.kind {
        // Which side is missing (asked 1405/09/25: never «ورود یا خروج»), and until it is fixed the
        // balance counts only the day's whole pairs. Two entries, or two exits: the system likely
        // has one the wrong way round, and a punch sent from here wouldn't pair them.
        IssueKind::UnpairedPunch => {
            use words::unpaired as w;
            let (title, sub) = match sides(i) {
                (ins, outs) if outs.is_empty() && ins.len() > 1 => {
                    (w::NO_EXIT.into(), w::wrong_side_entries(times(&ins)))
                }
                (ins, outs) if ins.is_empty() && outs.len() > 1 => {
                    (w::NO_ENTRY.into(), w::wrong_side_exits(times(&outs)))
                }
                (ins, outs) if outs.is_empty() && !ins.is_empty() => {
                    (w::NO_EXIT.into(), w::no_exit_sub(times(&ins)))
                }
                (ins, outs) if ins.is_empty() && !outs.is_empty() => {
                    (w::NO_ENTRY.into(), w::no_entry_sub(times(&outs)))
                }
                (ins, outs) if !ins.is_empty() => (
                    w::NO_PAIR.into(),
                    w::Both {
                        exits: times(&outs),
                        entries: times(&ins),
                    }
                    .to_string(),
                ),
                _ => (String::from(w::NO_PAIR), act()),
            };
            (title, sub, icons::SWAP, "missing")
        }
        IssueKind::NoPunches => (
            text::calendar::cell::NO_PUNCHES.into(),
            words::no_punches::sub(span(
                policy.map_or(domain::Minutes::hm(9, 0), |p| p.required),
            )),
            icons::CAL,
            "missing",
        ),
        IssueKind::LateEntry => (
            words::late::title(t(i.first_in)),
            act(),
            icons::TODAY,
            "rejected",
        ),
        IssueKind::LongGap => {
            let spans: Vec<String> = i
                .gaps
                .iter()
                .map(|g| {
                    words::gap::Span {
                        start: clock(g.start),
                        end: clock(g.end),
                    }
                    .to_string()
                })
                .collect();
            let title = if spans.is_empty() {
                words::gap::KIND.into()
            } else {
                words::gap::outside(spans.join(common::LIST_AND))
            };
            (title, act(), icons::OUT_OF_BALANCE, "warn")
        }
        IssueKind::RemoteNotEntered => (
            words::remote::TITLE.into(),
            words::remote::Sub {
                entry: t(i.first_in),
                exit: t(i.last_out),
            }
            .to_string(),
            icons::HOME,
            "telework",
        ),
        // Neither sent nor punched by the device yet (asked 1405/10/08): only a warning.
        IssueKind::NotedNotEntered => (
            noted_title(i),
            words::noted::TEXT.into(),
            icons::EDIT,
            "warn",
        ),
        IssueKind::InvalidLeave => (
            words::invalid_leave::TITLE.into(),
            words::invalid_leave::Sub {
                start: t(i.leave_start),
                end: t(i.leave_end),
            }
            .to_string(),
            icons::LEAVE,
            "rejected",
        ),
        IssueKind::RejectedRequest => (
            words::rejected::TITLE.into(),
            words::rejected::SUB.into(),
            icons::X,
            "rejected",
        ),
        IssueKind::WorkOnDayOff => (
            words::day_off::KIND.into(),
            words::day_off::Sub {
                entry: t(i.first_in),
                exit: t(i.last_out),
            }
            .to_string(),
            icons::CAL,
            "holiday",
        ),
        IssueKind::DuplicateLeave => (
            words::duplicate::TITLE.into(),
            words::duplicate::SUB.into(),
            icons::STACK,
            "missing",
        ),
        IssueKind::PendingRequest => (
            words::pending::TITLE.into(),
            words::pending::SUB.into(),
            icons::WAIT,
            "pending",
        ),
        IssueKind::Unknown => (
            common::issue::UNKNOWN.into(),
            String::new(),
            icons::PROB,
            "missing",
        ),
    };
    Look {
        title,
        sub,
        icon,
        tone,
    }
}

/// Where a row's button goes: the day itself, a request's form for it, or the confirm dialog with
/// the remote day's noted times.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Way {
    Day,
    /// The rest of its address (`kind=punch&dir=out`).
    Form(String),
    Send(domain::Minutes, domain::Minutes),
}

fn form(kind: &str, more: &[(&'static str, String)]) -> Way {
    let mut q = format!("kind={kind}");
    for (k, v) in more {
        q.push_str(&format!("&{k}={v}"));
    }
    Way::Form(q)
}

/// A form's two times, those that are known.
fn hours(
    start: Option<domain::Minutes>,
    end: Option<domain::Minutes>,
) -> Vec<(&'static str, String)> {
    [("start", start), ("end", end)]
        .into_iter()
        .filter_map(|(k, m)| Some((k, crate::format::latin(&clock(m?)))))
        .collect()
}

fn way(i: &IssueDto) -> (&'static str, Way) {
    use words::action as w;
    match i.kind {
        IssueKind::UnpairedPunch => match sides(i) {
            // Only the system's site can turn a punch round: the day, where they are listed.
            (ins, outs) if ins.is_empty() != outs.is_empty() && ins.len() + outs.len() > 1 => {
                (w::SHOW_DAY, Way::Day)
            }
            (ins, outs) if ins.is_empty() && !outs.is_empty() => {
                (w::ADD_ENTRY, form("punch", &[("dir", "in".into())]))
            }
            _ => (w::ADD_EXIT, form("punch", &[("dir", "out".into())])),
        },
        IssueKind::NoPunches => (w::ASK_FOR_DAY, form("punch", &[])),
        IssueKind::RejectedRequest => (
            w::SEND_AGAIN,
            i.again
                .as_ref()
                .map_or(Way::Day, |a| form(&a.kind, &hours(a.start, a.end))),
        ),
        IssueKind::InvalidLeave => (
            w::FIX_LEAVE,
            form("hourly", &hours(i.leave_start, i.leave_end)),
        ),
        IssueKind::RemoteNotEntered => match (i.first_in, i.last_out) {
            (Some(a), Some(b)) => (w::SEND, Way::Send(a, b)),
            _ => (w::SEND, Way::Day),
        },
        IssueKind::LateEntry
        | IssueKind::LongGap
        | IssueKind::NotedNotEntered
        | IssueKind::PendingRequest
        | IssueKind::WorkOnDayOff
        | IssueKind::DuplicateLeave
        | IssueKind::Unknown => (w::SHOW_DAY, Way::Day),
    }
}

/// A row: a problem, or one that has just been settled, on its way out.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Row {
    key: String,
    issue: IssueDto,
    settled: bool,
}

/// How long a settled one stays: its tick, and then it fades (`.prob.settled`, ui/css/calendar.css).
const SETTLE: Duration = Duration::from_millis(800);

fn rows(issues: &[IssueDto]) -> Vec<Row> {
    let mut out: Vec<Row> = Vec::new();
    // A day's own problem before the request that was meant to settle it.
    let mut issues: Vec<&IssueDto> = issues.iter().collect();
    issues.sort_by_key(|i| (i.date, i.kind == IssueKind::RejectedRequest));
    for i in issues {
        let same = |r: &&Row| r.issue.date == i.date && r.issue.kind == i.kind;
        let nth = out.iter().filter(same).count();
        out.push(Row {
            key: format!("{:?} {:?} {nth}", i.date, i.kind),
            issue: i.clone(),
            settled: false,
        });
    }
    out
}

/// The new list with the ones it lost still in their places, settled.
fn with_settled(before: &[Row], now: Vec<Row>) -> Vec<Row> {
    let mut out = now;
    let mut after = None::<usize>;
    for b in before {
        match out.iter().position(|r| r.key == b.key) {
            Some(at) => after = Some(at),
            None => {
                let at = after.map_or(0, |a| a + 1);
                out.insert(
                    at,
                    Row {
                        settled: true,
                        ..b.clone()
                    },
                );
                after = Some(at);
            }
        }
    }
    out
}

/// The list's way to the day beside it, and the form asked for there.
#[derive(Clone, Copy)]
struct Beside {
    pick: Pick,
    form: RwSignal<Option<Prefill>>,
}

/// The form a row's button leads to, from the rest of its address.
fn prefill(query: &str, date: String) -> Prefill {
    let p = Prefill::from_query(|k| {
        query
            .split('&')
            .filter_map(|p| p.split_once('='))
            .find(|(name, _)| *name == k)
            .map(|(_, v)| v.to_string())
            .unwrap_or_default()
    });
    Prefill { date, ..p }
}

#[component]
fn Item(
    row: Signal<Row>,
    policy: Signal<Option<PolicyBounds>>,
    beside: Option<Beside>,
) -> impl IntoView {
    let c = ctx();
    let key = StoredValue::new(row.get_untracked().key);
    let i = row.get_untracked().issue;
    let j = i.jalali;
    let strong = i.kind.needs_action();
    let (label, way) = way(&i);
    let l = Memo::new(move |_| look(&row.get().issue, policy.get()));
    let settled = Memo::new(move |_| row.with(|r| r.settled));
    let button = match way {
        Way::Day => view! {
            <A href=day_href(j) scroll=false attr:class="btn sm to-day">{label}</A>
        }
        .into_any(),
        Way::Form(query) => {
            let path = jalali_path(j);
            let form = StoredValue::new(prefill(&query, path.clone()));
            // In the sheet, or on the Requests screen when requests have one of their own.
            let href = move || {
                if c.exp.get().requests_in_calendar {
                    format!("/day/{path}?{query}")
                } else {
                    format!("/requests?date={path}&{query}")
                }
            };
            view! {
                <A href=href scroll=false attr:class="btn sm" on:click=move |e| {
                    if let Some(b) = beside && b.pick.takes(&e, &key.get_value()) {
                        b.form.set(Some(form.get_value()));
                    }
                }>{label}</A>
            }
            .into_any()
        }
        Way::Send(a, b) => {
            let date = i.date;
            let punch = move |at, kind| RequestDto::ManualPunch {
                date,
                at,
                kind,
                note: common::request::TELEWORK_NOTE.into(),
            };
            view! {
                <button class="btn sm" type="button" on:click=move |_| {
                    send::confirm(vec![punch(a, PunchKind::In), punch(b, PunchKind::Out)]);
                }>{label}</button>
            }
            .into_any()
        }
    };
    view! {
        <li class="prob" class:settled=move || settled.get() inert=move || settled.get()
            class:sel=move || beside.is_some_and(|b| b.pick.chosen(&key.get_value()))>
            <div class="prob-in">
                {move || {
                    let l = l.get();
                    if settled.get() {
                        view! { <icons::Tile d=icons::CHECK tone="approved"/> }.into_any()
                    } else {
                        view! { <icons::Tile d=l.icon tone=l.tone/> }.into_any()
                    }
                }}
                <div class="prob-b">
                    <A href=day_href(j) scroll=false attr:class="prob-t" on:click=move |e| {
                        if let Some(b) = beside {
                            b.pick.takes(&e, &key.get_value());
                        }
                    }>
                        <span class="sub">{weekday_day(i.date)}</span>
                        <span class="t" class:strong=strong>{move || l.get().title}</span>
                        <span class="sub">{move || l.get().sub}</span>
                    </A>
                    {button}
                </div>
            </div>
        </li>
    }
}

/// The list as it is now, its settled rows, and the filter.
#[derive(Clone, Copy)]
struct Problems {
    /// `None` until the first answer.
    rows: RwSignal<Option<Vec<Row>>>,
    range: RwSignal<Option<domain::DateRange>>,
    policy: RwSignal<Option<PolicyBounds>>,
    failed: RwSignal<Option<String>>,
    filter: RwSignal<Filter>,
}

impl Problems {
    fn new() -> Problems {
        let p = Problems {
            rows: RwSignal::new(None),
            range: RwSignal::new(None),
            policy: RwSignal::new(None),
            failed: RwSignal::new(None),
            filter: RwSignal::new(Filter::All),
        };
        let got = fetch(api::issues);
        Effect::new(move |_| match got.get() {
            Some(Ok(x)) => p.take(x),
            Some(Err(e)) => p.failed.set(Some(api::error_text(&e))),
            None => {}
        });
        p
    }

    fn take(self, x: IssuesDto) {
        self.failed.set(None);
        self.policy.set(x.policy);
        let same = self.range.get_untracked() == Some(x.range);
        self.range.set(Some(x.range));
        let now = rows(&x.issues);
        let next = match self.rows.get_untracked() {
            Some(before) if same && !crate::motion::reduced() => with_settled(&before, now),
            _ => now,
        };
        if next.iter().any(|r| r.settled) {
            set_timeout(
                move || {
                    let around = crate::glide::Around::all(".prob.settled");
                    self.rows.try_update(|r| {
                        if let Some(r) = r {
                            r.retain(|r| !r.settled);
                        }
                    });
                    around.settle();
                },
                SETTLE,
            );
        }
        self.rows.set(Some(next));
    }

    /// How many are the user's to settle, whatever the filter shows.
    fn open(self) -> usize {
        self.rows.with(|r| {
            r.iter()
                .flatten()
                .filter(|r| !r.settled && r.issue.kind.needs_action())
                .count()
        })
    }

    fn title(self) -> String {
        match self.open() {
            0 => words::header::NONE.into(),
            n => words::header::count(num(n)),
        }
    }

    fn shown(self, action: bool) -> Vec<Row> {
        let f = self.filter.get();
        self.rows.with(|r| {
            r.iter()
                .flatten()
                .filter(|r| r.issue.kind.needs_action() == action && f.takes(r.issue.kind))
                .cloned()
                .collect()
        })
    }
}

/// «همه / ترددها / درخواست‌ها».
fn filter_tabs(p: Problems, class: &'static str) -> impl IntoView {
    let tab = move |f: Filter, label: &'static str| {
        view! {
            <button type="button" aria-pressed=move || (p.filter.get() == f).to_string()
                on:click=move |_| {
                    let rows = crate::glide::list(".prob", ".probs-cols > section, .probs-cols > .banner", None);
                    p.filter.set(f);
                    rows.settle();
                }>{label}</button>
        }
    };
    view! {
        <span class=class role="group" aria-label=words::filter::LABEL>
            {tab(Filter::All, words::filter::ALL)}
            {tab(Filter::Punches, words::group::PUNCHES)}
            {tab(Filter::Requests, words::group::REQUESTS)}
        </span>
    }
}

/// One of the two groups; nothing while it is empty.
fn group(
    p: Problems,
    action: bool,
    cap: Option<&'static str>,
    beside: Option<Beside>,
) -> impl IntoView {
    let shown = Memo::new(move |_| p.shown(action));
    let any = Memo::new(move |_| shown.with(|s| !s.is_empty()));
    move || {
        any.get().then(|| {
            view! {
                <section>
                    {cap.map(|c| view! { <h3 class="cap">{c}</h3> })}
                    <ul class="grp probs">
                        <For each=move || shown.get() key=|r| r.key.clone()
                            children=move |r| {
                                let key = r.key.clone();
                                let row = Memo::new(move |before: Option<&Row>| {
                                    shown.with(|s| s.iter().find(|x| x.key == key).cloned())
                                        .or_else(|| before.cloned())
                                        .unwrap_or_else(|| r.clone())
                                });
                                view! { <Item row=row.into() policy=p.policy.into() beside=beside/> }
                            }/>
                    </ul>
                </section>
            }
        })
    }
}

/// The two groups, or that there is nothing.
fn list(p: Problems, caps: bool, beside: Option<Beside>) -> impl IntoView {
    let state = Memo::new(move |_| {
        let none = |r: &Vec<Row>| !r.iter().any(|r| r.issue.kind.needs_action());
        p.rows.with(|r| {
            r.as_ref().map(|r| {
                (
                    none(r),
                    r.iter().any(|r| p.filter.get().takes(r.issue.kind)),
                )
            })
        })
    });
    view! {
        {move || p.failed.get().map(|e| view! {
            <div class="banner" role="alert"><span class="ban-ic bad"><Icon d=icons::PROB/></span><span>{e}</span></div>
        })}
        {move || match state.get() {
            None if p.failed.with(Option::is_some) => ().into_any(),
            None => view! {
                <div class="grp" role="status" aria-label=text::calendar::state::LOADING>
                    {(0..2).map(|_| view! { <div class="prob"><div class="prob-in">
                        <span class="bone" style="width: 30px; height: 30px; border-radius: 9px"></span>
                        <div class="prob-b"><span class="bone" style="width: 34%"></span><span class="bone" style="width: 52%"></span></div>
                    </div></div> }).collect_view()}
                </div>
            }.into_any(),
            Some((true, _)) if p.filter.get() == Filter::All => view! {
                <div class="grp all-clear">
                    <icons::Orb d=icons::CHECK tone="approved" size=64/>
                    <span>{words::empty::TEXT}</span>
                </div>
            }.into_any(),
            Some((_, false)) => view! { <div class="grp all-clear small"><span class="sub">{words::empty::FILTERED}</span></div> }.into_any(),
            Some(_) => ().into_any(),
        }}
        {group(p, true, caps.then_some(words::group::NEEDS_ACTION), beside)}
        {group(p, false, Some(words::group::FOR_INFO), beside)}
    }
}

/// The row beside the list: the one chosen, else the one that took its place (the next of its group, by day),
/// else the first.
fn beside_list(rows: &[Row], want: Option<&Row>) -> Option<Row> {
    let there = |r: &&Row| !r.settled;
    let place = |r: &Row| (!r.issue.kind.needs_action(), r.issue.date);
    want.and_then(|w| {
        rows.iter()
            .filter(there)
            .find(|r| r.key == w.key)
            .or_else(|| rows.iter().filter(there).find(|r| place(r) >= place(w)))
    })
    .or_else(|| rows.iter().find(there))
    .cloned()
}

/// The screen of their own.
#[component]
pub fn Issues() -> impl IntoView {
    let c = ctx();
    let p = Problems::new();
    let wide = duo::wide();
    let chosen = RwSignal::new(None::<String>);
    let form = RwSignal::new(None::<Prefill>);
    // Put away with its ✕, until a problem is chosen again.
    let shut = RwSignal::new(false);
    let shown = Memo::new(move |_| {
        let mut all = p.shown(true);
        all.extend(p.shown(false));
        all
    });
    let now = Memo::new(move |before: Option<&Option<Row>>| {
        let want = chosen.get();
        shown.with(|rows| {
            let asked = rows.iter().find(|r| Some(&r.key) == want.as_ref());
            beside_list(rows, asked.or(before.and_then(Option::as_ref)))
        })
    });
    let beside = Beside {
        pick: Pick {
            wide,
            now: Signal::derive(move || {
                now.with(|r| r.as_ref().map(|r| r.key.clone()))
                    .filter(|_| !shut.get())
            }),
            choose: Callback::new(move |key| {
                form.set(None);
                shut.set(false);
                chosen.set(Some(key));
            }),
        },
        form,
    };
    let day = Memo::new(move |_| now.with(|r| r.as_ref().map(|r| r.issue.jalali)));
    let home = Callback::new(move |()| form.set(None));
    let close = Callback::new(move |()| shut.set(true));
    let open = Memo::new(move |_| wide.get() && !shut.get() && day.with(Option::is_some));
    let period = Signal::derive(move || match c.status.get() {
        Some(Ok(s)) => Some(current_period(&s)),
        _ => None,
    });
    let over = move || {
        p.range.get().map(|r| {
            let end = r.end.jalali();
            period_title(domain::JalaliDate { day: 1, ..end }, r)
        })
    };
    view! {
        <Toolbar title=words::TITLE.into() lead=Box::new(move || view! {
            <span class="tbg glass pane-36">{filter_tabs(p, "seg bare")}</span>
        }.into_any())/>
        <div class="body probs-page">
            <div class="duo" class:one=move || !open.get()>
                <div class="probs-cols">
                    <header class="cal-top">
                        <div class="stack">
                            <p class="sub">{over}</p>
                            <h1 class="lt"><Swap value=Signal::derive(move || if p.rows.with(Option::is_some) { p.title() } else { String::new() })/></h1>
                        </div>
                        <span class="cal-acts"><QuickButton period=period/></span>
                    </header>
                    {list(p, true, Some(beside))}
                </div>
                <Show when=move || open.get()>
                    <aside class="cal-panel glass sheet-glass">
                        <DaySheet selected=day asked=form note=Signal::stored(false) close=close home=home/>
                    </aside>
                </Show>
            </div>
        </div>
    }
}

/// Problems beside the calendar (Settings → «چیدمان»): the same list on the sheet, so nothing leaves
/// the calendar for them.
#[component]
pub fn IssuesPanel(on_close: Callback<()>) -> impl IntoView {
    let p = Problems::new();
    let title = Signal::derive(move || {
        if p.rows.with(Option::is_some) {
            p.title()
        } else {
            words::TITLE.into()
        }
    });
    view! {
        <crate::panel::PanelHead title=title over=Signal::derive(|| words::header::OVER.to_string()) close=on_close list=true/>
        <div class="panel-b">
            {move || p.rows.with(|r| r.as_ref().is_some_and(|r| !r.is_empty())).then(|| filter_tabs(p, "seg wide"))}
            {list(p, false, None)}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::{Date, Minutes};

    fn issue(day: u8, kind: IssueKind) -> IssueDto {
        let date = Date::from_jalali(1405, 7, day).unwrap();
        IssueDto {
            date,
            jalali: date.jalali(),
            kind,
            first_in: None,
            last_out: None,
            leave_start: None,
            leave_end: None,
            unpaired: Vec::new(),
            gaps: Vec::new(),
            noted: Vec::new(),
            again: None,
            critical: kind.critical(),
        }
    }

    #[test]
    fn a_settled_problem_keeps_its_place_until_it_folds() {
        let before = rows(&[
            issue(11, IssueKind::NoPunches),
            issue(11, IssueKind::RejectedRequest),
            issue(13, IssueKind::UnpairedPunch),
        ]);
        let now = rows(&[
            issue(11, IssueKind::NoPunches),
            issue(13, IssueKind::UnpairedPunch),
            issue(14, IssueKind::LongGap),
        ]);
        let all = with_settled(&before, now);
        let seen: Vec<_> = all.iter().map(|r| (r.issue.kind, r.settled)).collect();
        assert_eq!(
            seen,
            [
                (IssueKind::NoPunches, false),
                (IssueKind::RejectedRequest, true),
                (IssueKind::UnpairedPunch, false),
                (IssueKind::LongGap, false),
            ]
        );
        // All of them settled at once.
        assert!(with_settled(&before, Vec::new()).iter().all(|r| r.settled));
        assert_eq!(with_settled(&before, Vec::new()).len(), 3);
    }

    #[test]
    fn the_next_problem_comes_beside_the_list_when_one_is_settled() {
        let all = rows(&[
            issue(11, IssueKind::NoPunches),
            issue(13, IssueKind::UnpairedPunch),
            issue(14, IssueKind::NoPunches),
        ]);
        assert_eq!(beside_list(&all, None).unwrap().key, all[0].key);
        assert_eq!(beside_list(&all, Some(&all[1])).unwrap().key, all[1].key);
        let mut settled = all.clone();
        settled[1].settled = true;
        assert_eq!(
            beside_list(&settled, Some(&all[1])).unwrap().key,
            all[2].key
        );
        // The last of them: back to the first.
        assert_eq!(
            beside_list(&all[..2], Some(&all[2])).unwrap().key,
            all[0].key
        );
        assert_eq!(beside_list(&[], Some(&all[0])), None);
    }

    #[test]
    fn a_rows_form_opens_with_its_times() {
        let p = prefill("kind=hourly&start=7:30&end=9:00", "1405/07/11".into());
        assert_eq!(
            (p.kind, p.from.as_str(), p.to.as_str(), p.date.as_str()),
            (
                Some(crate::pages::leaves::Kind::Hourly),
                "7:30",
                "9:00",
                "1405/07/11"
            )
        );
    }

    #[test]
    fn two_of_a_kind_on_one_day_are_two_rows() {
        let r = rows(&[
            issue(11, IssueKind::RejectedRequest),
            issue(11, IssueKind::RejectedRequest),
        ]);
        assert_ne!(r[0].key, r[1].key);
    }

    #[test]
    fn a_row_names_the_side_that_is_missing() {
        let mut i = issue(13, IssueKind::UnpairedPunch);
        i.first_in = Some(Minutes::hm(8, 20));
        let l = look(&i, None);
        assert_eq!(l.title, "بدون خروج");
        assert!(l.sub.starts_with("ورود ۸:۲۰"), "{}", l.sub);
        assert_eq!(way(&i).1, form("punch", &[("dir", "out".into())]));
        i.first_in = None;
        i.last_out = Some(Minutes::hm(17, 0));
        assert_eq!(look(&i, None).title, "بدون ورود");
        assert_eq!(way(&i).1, form("punch", &[("dir", "in".into())]));
    }

    #[test]
    fn a_punch_the_wrong_way_round_leads_to_the_day() {
        let mut i = issue(13, IssueKind::UnpairedPunch);
        i.unpaired = [8, 16]
            .map(|h| dto::PunchDto {
                at: Minutes::hm(h, 0),
                kind: PunchKind::In,
                source: dto::PunchSource::Device,
                status: dto::Approval::Approved,
            })
            .to_vec();
        assert_eq!(way(&i).1, Way::Day);
        assert!(look(&i, None).sub.contains("سایت سامانه"));
    }

    #[test]
    fn a_refused_request_is_sent_again_with_its_own_times() {
        let mut i = issue(11, IssueKind::RejectedRequest);
        assert_eq!(way(&i).1, Way::Day, "an older core doesn't say what it was");
        i.again = Some(dto::AgainDto {
            kind: "hourly".into(),
            start: Some(Minutes::hm(7, 30)),
            end: Some(Minutes::hm(9, 0)),
        });
        let Way::Form(q) = way(&i).1 else {
            panic!("a form")
        };
        assert_eq!(q.replace("=0", "="), "kind=hourly&start=7:30&end=9:00");
    }

    #[test]
    fn a_noted_departure_the_system_lacks_is_named_and_only_shows_its_day() {
        let mut i = issue(13, IssueKind::NotedNotEntered);
        i.noted = vec![dto::PunchDto {
            at: Minutes::hm(17, 10),
            kind: PunchKind::Out,
            source: dto::PunchSource::Manual,
            status: dto::Approval::Pending,
        }];
        assert_eq!(look(&i, None).title, "خروج ۱۷:۱۰ فقط در یادداشت");
        assert_eq!(way(&i).1, Way::Day);
        assert!(i.kind.needs_action() && !i.critical);
    }

    #[test]
    fn late_entries_and_long_breaks_only_say_there_is_something_to_do() {
        let mut i = issue(15, IssueKind::LateEntry);
        i.first_in = Some(Minutes::hm(10, 20));
        assert_eq!(look(&i, None).title, "ورود ۱۰:۲۰");
        assert_eq!(look(&i, None).sub, "نیاز به اقدام");
        let mut g = issue(6, IssueKind::LongGap);
        g.gaps = vec![dto::SpanDto {
            start: Minutes::hm(12, 0),
            end: Minutes::hm(13, 0),
        }];
        assert_eq!(look(&g, None).title, "بیرون از ۱۲:۰۰ تا ۱۳:۰۰");
        assert_eq!(way(&g).1, Way::Day);
    }
}
