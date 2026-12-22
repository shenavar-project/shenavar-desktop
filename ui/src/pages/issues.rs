//! Problems, after the artboard: what keeps the period's balance from being complete, in two
//! groups (punches, requests), each with an icon, a line on what is there and what is missing,
//! and the one thing to do about it. The toolbar filters the groups; «ثبت سریع» proposes times
//! for every unfinished day at once (`quick::QuickButton`).

use dto::{IssueDto, IssueKind, IssuesDto, PunchKind, RequestDto};
use leptos::prelude::*;
use leptos_router::components::A;
use text::common;
use text::issues as words;

use crate::app::{Icon, Toolbar, ctx, current_period, fetch, show_first};
use crate::format::{clock, day_month, jalali_path, num, period_title, span, weekday_name};
use crate::pages::{date_of, day_href};
use crate::quick::QuickButton;
use crate::{api, send};

const ICON_EXIT: &str = "M8 7l-5 5 5 5M3 12h12M15 4h4a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2h-4";
const ICON_ENTRY: &str = "M10 17l5-5-5-5M15 12H3M15 4h4a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2h-4";
const ICON_NONE: &str = "M4 5h16v15H4zM4 9.5h16M9.5 13l5 5M14.5 13l-5 5";
const ICON_HOME: &str = "M4 11l8-7 8 7v9H4zM10 20v-5h4v5";
const ICON_LEAVE: &str = "M12 7v5l3 2M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0z";
const ICON_X: &str = "M6 6l12 12M18 6L6 18";
const ICON_WAIT: &str = "M7 3h10M7 21h10M8 3c0 5 8 5 8 9s-8 4-8 9M16 3c0 5-8 5-8 9";
const ICON_OFF: &str = "M4 8h16v12H4zM9 8V5h6v3M4 13h16";

/// The toolbar's filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Filter {
    All,
    Punches,
    Requests,
}

/// Punches the user can add settle these; the rest are about requests.
fn about_punches(k: IssueKind) -> bool {
    matches!(
        k,
        IssueKind::UnpairedPunch
            | IssueKind::NoPunches
            | IssueKind::RemoteNotEntered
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

/// For a `LateEntry`: the morning hourly leave that would clear it, from the floating start to the
/// entry, when it fits under `hourly_leave_max` (asked 1405/09/25); `None` when it doesn't, so a
/// whole-day leave is what's offered.
fn late_leave(
    i: &IssueDto,
    policy: Option<dto::PolicyBounds>,
) -> Option<(domain::Minutes, domain::Minutes)> {
    let p = policy?;
    let entry = i.first_in?;
    let cap = p.hourly_leave_max;
    (entry > p.float_start && (cap == domain::Minutes::ZERO || entry - p.float_start <= cap))
        .then_some((p.float_start, entry))
}

/// `۸:۰۵ و ۱۶:۴۰`.
fn times(at: &[domain::Minutes]) -> String {
    at.iter()
        .map(|&m| clock(m))
        .collect::<Vec<_>>()
        .join(common::LIST_AND)
}

/// The filter's three buttons: the Problems screen's toolbar, and the same filter in its panel
/// on the calendar.
fn filter_tabs(filter: RwSignal<Filter>) -> impl IntoView {
    let tab = move |f: Filter, label: &'static str| {
        view! {
            <button class="tbb" type="button" aria-pressed=move || (filter.get() == f).to_string()
                on:click=move |_| filter.set(f)>{label}</button>
        }
    };
    view! {
        <span class="tb-tabs" role="group" aria-label=words::filter::LABEL>
            {tab(Filter::All, words::filter::ALL)}
            {tab(Filter::Punches, words::group::PUNCHES)}
            {tab(Filter::Requests, words::group::REQUESTS)}
        </span>
    }
}

#[component]
pub fn Issues() -> impl IntoView {
    let c = ctx();
    let issues = fetch(api::issues);
    let filter = RwSignal::new(Filter::All);
    let period = Signal::derive(move || match c.status.get() {
        Some(Ok(s)) => Some(current_period(&s)),
        _ => None,
    });
    view! {
        <Toolbar title=words::TITLE.into() lead=Box::new(move || filter_tabs(filter).into_any())/>
        <div class="body problems">{show_first(issues, move |x, _| view(x, filter, period))}</div>
    }
}

/// Problems beside the calendar (Settings → «آزمایشی» → «مشکلات داخل تقویم»): the same list,
/// in the day panel's column, so nothing leaves the calendar for them.
#[component]
pub fn IssuesPanel(on_close: Callback<()>) -> impl IntoView {
    let c = ctx();
    let issues = fetch(api::issues);
    let filter = RwSignal::new(Filter::All);
    let period = Signal::derive(move || match c.status.get() {
        Some(Ok(s)) => Some(current_period(&s)),
        _ => None,
    });
    view! {
        <section class="day-panel enter" aria-label=words::TITLE>
            <div class="tb">
                <span class="tbt">{words::TITLE}</span>
                <div class="tbg glass">
                    {filter_tabs(filter)}
                    <span class="tb-div" aria-hidden="true"></span>
                    <button class="tbb" type="button" aria-label=text::day::CLOSE title=text::day::CLOSE
                        on:click=move |_| on_close.run(())><Icon d=ICON_X/></button>
                </div>
            </div>
            <div class="day-body">{show_first(issues, move |x, _| view(x, filter, period))}</div>
        </section>
    }
}

/// What the issue looks like: the kind line, the title, the description, its icon and tint.
struct Look {
    kind: String,
    title: String,
    desc: String,
    icon: &'static str,
    tint: &'static str,
}

fn look(i: &IssueDto, policy: Option<dto::PolicyBounds>) -> Look {
    let d = day_month(i.jalali);
    let t = |m: Option<domain::Minutes>| m.map_or_else(|| common::UNKNOWN_TIME.into(), clock);
    let kind = |k: &str| format!("{k} · {d}");
    match i.kind {
        // Which side is missing (asked 1405/09/25: «ورود ثبت نشده» or «خروج ثبت نشده», never «ورود
        // یا خروج»), and until it is fixed the balance counts only the day's whole pairs.
        IssueKind::UnpairedPunch => {
            use words::unpaired::{self, Both, BothText};
            match sides(i) {
                (ins, outs) if outs.is_empty() && ins.len() > 1 => Look {
                    kind: kind(common::missing::EXIT),
                    title: unpaired::entries(times(&ins)),
                    desc: unpaired::entries_text(clock(*ins.last().expect("more than one"))),
                    icon: ICON_EXIT,
                    tint: "accent",
                },
                // Two exits and no entry: one was likely an entry recorded the other way (1405/09/25).
                (ins, outs) if ins.is_empty() && outs.len() > 1 => Look {
                    kind: kind(common::missing::ENTRY),
                    title: unpaired::exits(times(&outs)),
                    desc: unpaired::exits_text(clock(*outs.first().expect("more than one"))),
                    icon: ICON_ENTRY,
                    tint: "indigo",
                },
                (ins, outs) if outs.is_empty() && !ins.is_empty() => Look {
                    kind: kind(common::missing::EXIT),
                    title: unpaired::no_exit(&d),
                    desc: unpaired::no_exit_text(times(&ins)),
                    icon: ICON_EXIT,
                    tint: "accent",
                },
                (ins, outs) if ins.is_empty() && !outs.is_empty() => Look {
                    kind: kind(common::missing::ENTRY),
                    title: unpaired::no_entry(&d),
                    desc: unpaired::no_entry_text(times(&outs)),
                    icon: ICON_ENTRY,
                    tint: "indigo",
                },
                (ins, outs) => Look {
                    kind: kind(common::missing::ENTRY_AND_EXIT),
                    title: if ins.is_empty() {
                        unpaired::one(&d)
                    } else {
                        Both {
                            exits: times(&outs),
                            entries: times(&ins),
                        }
                        .to_string()
                    },
                    desc: BothText {
                        first: t(i.first_in),
                        last: t(i.last_out),
                    }
                    .to_string(),
                    icon: ICON_EXIT,
                    tint: "accent",
                },
            }
        }
        // Asked 1405/09/25: "if we come to the office after 10:00, we should take a day off no
        // matter what"; a leave reaching the entry clears it. While `late_entry_absent`, a past
        // such day counts the whole day until then.
        IssueKind::LateEntry => {
            use words::late;
            let core = policy.map_or(domain::Minutes::hm(10, 0), |p| p.core_start);
            let mut desc = vec![late::TEXT.to_string()];
            if let (None, Some(p), Some(entry)) = (late_leave(i, policy), policy, i.first_in)
                && p.hourly_leave_max > domain::Minutes::ZERO
                && entry > p.float_start
            {
                desc.push(
                    late::OverCap {
                        from: clock(p.float_start),
                        max: span(p.hourly_leave_max),
                    }
                    .to_string(),
                );
            }
            if policy.is_some_and(|p| p.late_entry_absent) {
                desc.push(late::COUNTED.into());
            }
            Look {
                kind: kind(&late::kind(clock(core))),
                title: late::Title {
                    date: &d,
                    time: t(i.first_in),
                }
                .to_string(),
                desc: desc.join(" "),
                icon: crate::app::ICON_TIMER,
                tint: "core-deficit",
            }
        }
        // Asked 1405/09/25: a break longer than the free gap needs a leave; only a warning.
        IssueKind::LongGap => {
            use words::gap;
            let spans: Vec<String> = i
                .gaps
                .iter()
                .map(|g| {
                    gap::Span {
                        start: clock(g.start),
                        end: clock(g.end),
                    }
                    .to_string()
                })
                .collect();
            let mut desc = gap::text(num(policy.map_or(5, |p| p.gap_free.0)));
            if let (Some(p), Some(g)) = (policy, i.gaps.first())
                && p.hourly_leave_max > domain::Minutes::ZERO
                && g.end - g.start > p.hourly_leave_max
            {
                desc = [desc, gap::over_cap(span(p.hourly_leave_max))].join(" ");
            }
            Look {
                kind: kind(gap::KIND),
                title: if spans.is_empty() {
                    gap::title_unknown(&d)
                } else {
                    gap::title(spans.join(common::LIST_AND))
                },
                desc,
                icon: crate::app::ICON_WAIT,
                tint: "deficit",
            }
        }
        IssueKind::NoPunches => Look {
            kind: kind(common::reason::NO_PUNCHES),
            title: words::no_punches::title(&d),
            desc: words::no_punches::TEXT.into(),
            icon: ICON_NONE,
            tint: "missing",
        },
        IssueKind::RemoteNotEntered => Look {
            kind: kind(common::day_kind::TELEWORK),
            title: common::issue::REMOTE_NOT_ENTERED.into(),
            desc: words::remote::Text {
                entry: t(i.first_in),
                exit: t(i.last_out),
            }
            .to_string(),
            icon: ICON_HOME,
            tint: "telework",
        },
        IssueKind::WorkOnDayOff => Look {
            kind: kind(words::day_off::KIND),
            title: words::day_off::title(&d),
            desc: words::day_off::TEXT.into(),
            icon: ICON_OFF,
            tint: "holiday",
        },
        IssueKind::InvalidLeave => {
            use words::invalid_leave::{self, Text, Title};
            Look {
                kind: kind(invalid_leave::KIND),
                title: match (i.leave_start, i.leave_end) {
                    (Some(a), Some(b)) => Title {
                        start: clock(a),
                        end: clock(b),
                    }
                    .to_string(),
                    _ => invalid_leave::TITLE_UNKNOWN.into(),
                },
                desc: Text {
                    float_start: policy.map_or_else(
                        || invalid_leave::FLOAT_START.into(),
                        |p| clock(p.float_start),
                    ),
                    entry: t(i.first_in),
                    float_end: policy
                        .map_or_else(|| invalid_leave::FLOAT_END.into(), |p| clock(p.float_end)),
                }
                .to_string(),
                icon: ICON_LEAVE,
                tint: "deficit",
            }
        }
        IssueKind::RejectedRequest => Look {
            kind: kind(common::issue::REJECTED_REQUEST),
            title: words::rejected::title(&d),
            desc: words::rejected::TEXT.into(),
            icon: ICON_X,
            tint: "rejected",
        },
        IssueKind::DuplicateLeave => Look {
            kind: kind(words::duplicate::KIND),
            title: words::duplicate::title(&d),
            desc: words::duplicate::TEXT.into(),
            icon: ICON_LEAVE,
            tint: "pending",
        },
        IssueKind::PendingRequest => Look {
            kind: kind(common::approval::PENDING),
            title: words::pending::title(&d),
            desc: words::pending::TEXT.into(),
            icon: ICON_WAIT,
            tint: "pending",
        },
        IssueKind::Unknown => Look {
            kind: d,
            title: common::issue::UNKNOWN.into(),
            desc: String::new(),
            icon: ICON_LEAVE,
            tint: "none",
        },
    }
}

/// The issue's one action: a request prefilled for its day, the remote day's times straight to
/// the confirm dialog, or the day itself.
fn action(i: &IssueDto, policy: Option<dto::PolicyBounds>) -> impl IntoView + use<> {
    use words::action as act;
    let date = jalali_path(i.jalali);
    let link = |href: String, label: &'static str, pri: bool| {
        view! { <A href=href attr:class=if pri { "btn pri" } else { "btn" }>{label}</A> }.into_any()
    };
    match i.kind {
        // Two entries and no exit: filing an exit wouldn't pair them (the system's entry stays), so
        // the day itself, where its punches are listed.
        IssueKind::UnpairedPunch if matches!(sides(i), (ins, outs) if ins.len() > 1 || (ins.is_empty() && outs.len() > 1)) => {
            link(day_href(i.jalali), act::SHOW_DAY, false)
        }
        IssueKind::UnpairedPunch => {
            let dir = match sides(i) {
                (ins, outs) if ins.is_empty() && !outs.is_empty() => "in",
                _ => "out",
            };
            let label = if dir == "in" {
                act::ADD_ENTRY
            } else {
                act::ADD_EXIT
            };
            link(
                format!("/requests?kind=punch&date={date}&dir={dir}"),
                label,
                true,
            )
        }
        IssueKind::NoPunches => link(
            format!("/requests?kind=daily&date={date}"),
            act::ASK_FOR_DAY,
            false,
        ),
        IssueKind::RejectedRequest => {
            link(format!("/requests?date={date}"), act::SEND_AGAIN, false)
        }
        IssueKind::InvalidLeave => link(
            format!("/requests?kind=hourly&date={date}"),
            act::FIX_LEAVE,
            false,
        ),
        // The morning leave up to the entry when it fits the cap, else a whole-day leave; the
        // form's kind can still be changed.
        IssueKind::LateEntry => match late_leave(i, policy) {
            Some((a, b)) => {
                let hm = |m: domain::Minutes| crate::format::latin(&clock(m));
                link(
                    format!(
                        "/requests?kind=hourly&date={date}&start={}&end={}",
                        hm(a),
                        hm(b)
                    ),
                    act::ASK_LEAVE,
                    true,
                )
            }
            None => link(
                format!("/requests?kind=daily&date={date}"),
                act::ASK_LEAVE,
                true,
            ),
        },
        // The hourly leave over the (first) break; the form's times can still be changed.
        IssueKind::LongGap => match i.gaps.first() {
            Some(g) => {
                let hm = |m: domain::Minutes| crate::format::latin(&clock(m));
                link(
                    format!(
                        "/requests?kind=hourly&date={date}&start={}&end={}",
                        hm(g.start),
                        hm(g.end)
                    ),
                    act::ASK_LEAVE,
                    true,
                )
            }
            None => link(day_href(i.jalali), act::SHOW_DAY, false),
        },
        IssueKind::RemoteNotEntered => match (i.first_in, i.last_out) {
            (Some(a), Some(b)) => {
                let day = i.date;
                let punch = move |at, kind| RequestDto::ManualPunch {
                    date: day,
                    at,
                    kind,
                    note: common::request::TELEWORK_NOTE.into(),
                };
                let reqs = vec![punch(a, PunchKind::In), punch(b, PunchKind::Out)];
                view! {
                    <button class="btn pri" type="button"
                        on:click=move |_| {
                            send::confirm(text::day::noted::SEND_TITLE, reqs.clone());
                        }>
                        {act::SEND}
                    </button>
                }
                .into_any()
            }
            _ => link(day_href(i.jalali), act::SEND, true),
        },
        IssueKind::PendingRequest
        | IssueKind::WorkOnDayOff
        | IssueKind::DuplicateLeave
        | IssueKind::Unknown => link(day_href(i.jalali), act::SHOW_DAY, false),
    }
}

fn item(i: IssueDto, n: usize, policy: Option<dto::PolicyBounds>) -> impl IntoView {
    let weekday = date_of(i.jalali)
        .map(|d| weekday_name(d.weekday()))
        .unwrap_or("");
    let l = look(&i, policy);
    let act = action(&i, policy);
    view! {
        <div class="pitem" style=format!("--i: {}", n.min(14))>
            <span class=format!("ptile {}", l.tint) aria-hidden="true"><Icon d=l.icon/></span>
            <A href=day_href(i.jalali) scroll=false attr:class="pmain" attr:title=text::day::TITLE>
                <span class="pkind">{format!("{weekday} · {}", l.kind)}</span>
                <span class="pt">{l.title}</span>
                <span class="pd">{l.desc}</span>
            </A>
            <span class="pact">{act}</span>
        </div>
    }
}

fn view(
    x: IssuesDto,
    filter: RwSignal<Filter>,
    period: Signal<Option<(i32, u8)>>,
) -> impl IntoView {
    let label = domain::JalaliDate {
        year: x.range.end.jalali().year,
        month: x.range.end.jalali().month,
        day: 1,
    };
    let (punches, requests): (Vec<IssueDto>, Vec<IssueDto>) =
        x.issues.into_iter().partition(|i| about_punches(i.kind));
    let open = punches.len()
        + requests
            .iter()
            .filter(|i| i.kind != IssueKind::PendingRequest)
            .count();
    let title = if open == 0 {
        words::header::NONE.to_string()
    } else {
        words::header::open(num(open))
    };
    // Days the balance leaves out until they are fixed.
    let mut out: Vec<domain::JalaliDate> = punches
        .iter()
        .chain(&requests)
        .filter(|i| matches!(i.kind, IssueKind::UnpairedPunch | IssueKind::InvalidLeave))
        .map(|i| i.jalali)
        .collect();
    out.sort_by_key(|j| (j.month, j.day));
    out.dedup();
    let sub = if open == 0 {
        words::header::NONE_SUB.to_string()
    } else if out.is_empty() {
        words::header::OPEN_SUB.to_string()
    } else {
        let days: Vec<String> = out.iter().map(|j| day_month(*j)).collect();
        let list = match days.as_slice() {
            [one] => one.clone(),
            [rest @ .., last] => words::header::DaysAnd {
                days: rest.join(common::LIST_COMMA),
                last,
            }
            .to_string(),
            [] => String::new(),
        };
        words::header::open_days_sub(list)
    };
    let fillable = punches.iter().any(|i| {
        matches!(
            i.kind,
            IssueKind::UnpairedPunch | IssueKind::NoPunches | IssueKind::RemoteNotEntered
        )
    });
    let has_punches = !punches.is_empty();
    let has_requests = !requests.is_empty();
    let punch_items = punches
        .into_iter()
        .enumerate()
        .map(|(n, i)| item(i, n, x.policy))
        .collect_view();
    let request_items = requests
        .into_iter()
        .enumerate()
        .map(|(n, i)| item(i, n, x.policy))
        .collect_view();
    view! {
        <header class="phead">
            <span class="stack" style="gap: 4px; min-width: 0">
                <span class="sub">{period_title(label, x.range)}</span>
                <h1 class="lt">{title}</h1>
                <p class="sub">{sub}</p>
            </span>
            {fillable.then(|| view! { <QuickButton period=period/> })}
        </header>
        {(open == 0 && !has_requests).then(|| view! {
            <div class="pdone">
                <crate::art::AllClear/>
                <span class="v">{words::empty::TITLE}</span>
                <span class="sub">{words::empty::TEXT}</span>
            </div>
        })}
        {has_punches.then(|| view! {
            <section class="pgroup" class:hidden=move || filter.get() == Filter::Requests>
                <div class="cap">{words::group::PUNCHES}</div>
                <div class="grp">{punch_items}</div>
            </section>
        })}
        {has_requests.then(|| view! {
            <section class="pgroup" class:hidden=move || filter.get() == Filter::Punches>
                <div class="cap">{words::group::REQUESTS}</div>
                <div class="grp">{request_items}</div>
            </section>
        })}
    }
}
