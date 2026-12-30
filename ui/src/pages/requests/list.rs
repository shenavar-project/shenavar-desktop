//! The period's requests in one list, by what became of them: refused, waiting, approved (the board
//! CalendarRequests). Over it the way to a new one, the leave that is left, and the filters; the magnifier
//! opens a search with the kinds beside it.

use domain::{Date, Minutes};
use dto::{Approval, LeaveKind, LeavesDto, PunchKind, RequestDto};
use leptos::prelude::*;
use leptos_router::components::A;
use text::requests as words;

use super::Step;
use crate::app::{Icon, ctx};
use crate::duo::Pick;
use crate::format::{clock, day_month, days_hours, month_name, num, span, weekday_name};
use crate::pages::day_href;
use crate::pages::leaves::{Kind, Prefill, Replace, fold, matches};
use crate::status::{approval_class, approval_text, whole_day_name};
use crate::{icons, send};

/// One request as the list shows it. A day's entry and exit that went the same way are one.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    /// The same request keeps its row until its status changes.
    pub key: String,
    kind: Kind,
    title: String,
    line: String,
    pub date: Date,
    at: Minutes,
    status: Approval,
    /// The archive calls it approved, but the day's report lacks it.
    unlisted: bool,
    /// What it was, to edit it or withdraw it while it waits.
    own: Option<Replace>,
    /// The same request again, once it was refused.
    again: Vec<RequestDto>,
    /// Everything it can be found by.
    hay: String,
}

/// Everything a request is found by: its name and status, weekday, date (۱۲ آبان, 1405/08/12, 08/12, 8/12)
/// and times (08:30 and 8:30).
fn haystack(
    title: &str,
    date: Date,
    until: Option<Date>,
    at: &[Minutes],
    status: Approval,
) -> String {
    let mut s = format!("{title} {}", approval_text(status));
    for d in std::iter::once(date).chain(until) {
        let j = d.jalali();
        s += &format!(
            " {} {} {y}/{m:02}/{d:02} {m:02}/{d:02} {m}/{d}",
            weekday_name(d.weekday()),
            day_month(j),
            y = j.year,
            m = j.month,
            d = j.day,
        );
    }
    for t in at {
        let (h, m) = (t.0.div_euclid(60), t.0.rem_euclid(60));
        s += &format!(" {h:02}:{m:02} {h}:{m:02}");
    }
    fold(&s)
}

/// The period's requests, newest first.
pub fn items(l: &LeavesDto) -> Vec<Item> {
    let hours = |a: Minutes, b: Minutes| {
        words::lists::Hours {
            start: clock(a),
            end: clock(b),
            span: span(b - a),
        }
        .to_string()
    };
    let mut out = Vec::new();

    // A leave of several days is one request, every day of it (1405/09/09).
    let base = |id: &str| id.split('@').next().unwrap_or(id).to_string();
    let mut groups: Vec<Vec<&dto::LeaveDto>> = Vec::new();
    for x in &l.leaves {
        match groups.iter_mut().find(|g| base(&g[0].id) == base(&x.id)) {
            Some(g) => g.push(x),
            None => groups.push(vec![x]),
        }
    }
    for mut g in groups {
        g.sort_by_key(|x| x.date);
        let (first, last) = (g[0], g[g.len() - 1]);
        let days = g.len();
        let until = (days > 1).then_some(last.date);
        let id = base(&first.id);
        let own = Replace::leave_until(&id, first.date, until, first.kind);
        let (kind, title, line, at) = match first.kind {
            LeaveKind::Hourly { start, end } => (
                Kind::Hourly,
                Kind::Hourly.name().to_string(),
                hours(start, end),
                vec![start, end],
            ),
            k => {
                let days_text = num(days);
                let line = if first.status == Approval::Rejected {
                    words::lists::days_rejected(days_text)
                } else if k == LeaveKind::Daily {
                    words::lists::DaysQuota {
                        days: days_text,
                        span: span(Minutes(l.daily_leave.0 * days as i32)),
                    }
                    .to_string()
                } else {
                    words::lists::days_free(days_text)
                };
                let name = match k {
                    LeaveKind::Daily => Kind::Daily.name().to_string(),
                    LeaveKind::Unknown => approval_text(Approval::Unknown).to_string(),
                    k => whole_day_name(Some(k)).to_string(),
                };
                (Kind::Daily, name, line, Vec::new())
            }
        };
        let again = match (&own, first.status) {
            (Some(r), Approval::Rejected) => vec![r.was.clone()],
            _ => Vec::new(),
        };
        out.push(Item {
            key: format!("leave:{id}:{:?}", first.status),
            kind,
            line: match until {
                Some(u) => format!(
                    "{} · {line}",
                    text::common::date::Range {
                        from: day_month(first.date.jalali()),
                        until: day_month(u.jalali()),
                    }
                ),
                None => line,
            },
            hay: haystack(&title, first.date, until, &at, first.status),
            title,
            date: first.date,
            at: at.first().copied().unwrap_or(Minutes::ZERO),
            status: first.status,
            unlisted: false,
            own,
            again,
        });
    }

    // Manual entries and exits. One still waiting is edited and withdrawn by itself, so it keeps
    // its own row; the rest are read as the pair they were filed as.
    let mut punches: Vec<&dto::PunchRequestDto> = l.punch_requests.iter().collect();
    punches.sort_by_key(|p| (p.date, p.at));
    let mut taken = vec![false; punches.len()];
    for i in 0..punches.len() {
        if taken[i] {
            continue;
        }
        let p = punches[i];
        let mate = (p.status != Approval::Pending && p.kind == PunchKind::In)
            .then(|| {
                (i + 1..punches.len()).find(|&j| {
                    let q = punches[j];
                    !taken[j]
                        && q.kind == PunchKind::Out
                        && (q.date, q.status, q.unlisted) == (p.date, p.status, p.unlisted)
                })
            })
            .flatten();
        if let Some(j) = mate {
            taken[j] = true;
        }
        let pair: Vec<&dto::PunchRequestDto> =
            std::iter::once(p).chain(mate.map(|j| punches[j])).collect();
        let at: Vec<Minutes> = pair.iter().map(|p| p.at).collect();
        let (title, line) = match pair[..] {
            [a, b] => (
                Kind::Punch.name(),
                words::timeline::Stay {
                    start: clock(a.at),
                    end: clock(b.at),
                }
                .to_string(),
            ),
            _ if p.kind == PunchKind::In => (words::lists::ENTRY, clock(p.at)),
            _ => (words::lists::EXIT, clock(p.at)),
        };
        let again = |p: &dto::PunchRequestDto| RequestDto::ManualPunch {
            date: p.date,
            at: p.at,
            kind: p.kind,
            note: String::new(),
        };
        out.push(Item {
            key: format!("punch:{:?}:{at:?}:{:?}:{:?}", p.date, p.kind, p.status),
            kind: Kind::Punch,
            hay: haystack(title, p.date, None, &at, p.status),
            title: title.into(),
            line,
            date: p.date,
            at: p.at,
            status: p.status,
            unlisted: p.unlisted,
            own: (p.status == Approval::Pending && !p.unlisted)
                .then(|| Replace::punch(p.date, p.at, p.kind)),
            again: if p.status == Approval::Rejected {
                pair.iter().map(|p| again(p)).collect()
            } else {
                Vec::new()
            },
        });
    }

    // Telework missions (the new system): edited and withdrawn while they wait (1405/09/09).
    for m in &l.missions {
        let own = Replace::mission(m.date, m.start, m.end);
        out.push(Item {
            key: format!("mission:{:?}:{:?}:{:?}", m.date, m.start, m.status),
            kind: Kind::Mission,
            title: Kind::Mission.name().into(),
            line: hours(m.start, m.end),
            date: m.date,
            at: m.start,
            status: m.status,
            unlisted: false,
            hay: haystack(
                Kind::Mission.name(),
                m.date,
                None,
                &[m.start, m.end],
                m.status,
            ),
            again: if m.status == Approval::Rejected {
                vec![own.was.clone()]
            } else {
                Vec::new()
            },
            own: Some(own),
        });
    }
    for o in &l.overtime {
        out.push(Item {
            key: format!("overtime:{}:{:?}", o.id, o.status),
            kind: Kind::Overtime,
            title: Kind::Overtime.name().into(),
            line: hours(o.start, o.end),
            date: o.date,
            at: o.start,
            status: o.status,
            unlisted: false,
            hay: haystack(
                Kind::Overtime.name(),
                o.date,
                None,
                &[o.start, o.end],
                o.status,
            ),
            own: None,
            again: if o.status == Approval::Rejected {
                vec![RequestDto::OvertimePermit {
                    date: o.date,
                    start: o.start,
                    end: o.end,
                    note: String::new(),
                }]
            } else {
                Vec::new()
            },
        });
    }
    out.sort_by_key(|i| std::cmp::Reverse((i.date, i.at)));
    out
}

/// The kinds the search is narrowed to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sort {
    Leaves,
    Punches,
    Missions,
    Overtime,
}

impl Sort {
    const ALL: [(Sort, &'static str); 4] = [
        (Sort::Leaves, words::lists::LEAVES),
        (Sort::Punches, words::lists::PUNCHES),
        (Sort::Missions, words::lists::MISSIONS),
        (Sort::Overtime, words::lists::OVERTIME),
    ];

    fn of(k: Kind) -> Sort {
        match k {
            Kind::Punch => Sort::Punches,
            Kind::Mission => Sort::Missions,
            Kind::Overtime => Sort::Overtime,
            _ => Sort::Leaves,
        }
    }
}

/// The groups, in the order they are read.
const GROUPS: [Approval; 4] = [
    Approval::Rejected,
    Approval::Pending,
    Approval::Approved,
    Approval::Unknown,
];

#[component]
pub fn List(
    list: Memo<Option<LeavesDto>>,
    failed: Memo<Option<String>>,
    go: Callback<Step>,
    /// Where a request opens beside the list.
    #[prop(optional)]
    pick: Option<Pick>,
) -> impl IntoView {
    let c = ctx();
    let all = Memo::new(move |_| list.with(|l| l.as_ref().map(items)));
    let status = RwSignal::new(None::<Approval>);
    let sort = RwSignal::new(None::<Sort>);
    let query = RwSignal::new(String::new());
    let searching = RwSignal::new(false);
    let shown = Memo::new(move |_| {
        let q = query.get();
        all.get()
            .unwrap_or_default()
            .into_iter()
            .filter(|i| {
                status.get().is_none_or(|s| i.status == s)
                    && sort.get().is_none_or(|s| Sort::of(i.kind) == s)
                    && (q.trim().is_empty() || matches(&i.hay, &q))
            })
            .collect::<Vec<_>>()
    });
    let left = Memo::new(move |_| {
        list.with(|l| {
            let l = l.as_ref()?;
            Some(
                l.balance
                    .map(|b| days_hours(b.to_end_of_year, l.daily_leave)),
            )
        })
    });
    let field = NodeRef::<leptos::html::Input>::new();
    Effect::new(move |_| {
        if searching.get()
            && let Some(f) = field.get()
        {
            let _ = f.focus();
        }
    });
    // What the filters and the search leave goes to its new place (`glide::list`).
    let change = move |to: Box<dyn FnOnce()>| {
        let rows = crate::glide::list(".req", ".reqs, .req-list section > .cap, .req-search", None);
        to();
        rows.settle();
    };
    let toggle_search = move |_| {
        change(Box::new(move || {
            searching.update(|s| *s = !*s);
            if !searching.get_untracked() {
                query.set(String::new());
                sort.set(None);
            }
        }));
    };
    let chip = move |label: &'static str, on: Option<Approval>| {
        view! {
            <button class="chipb" type="button" aria-pressed=move || (status.get() == on).to_string()
                on:click=move |_| change(Box::new(move || status.set(on)))>{label}</button>
        }
    };
    let new_label = move || match send::queued(c) {
        0 => words::NEW_REQUEST.to_string(),
        n => words::new_queued(num(n)),
    };
    view! {
        <div class="contents">
            <button class="btn pri wide-btn" type="button" aria-label=new_label
                on:click=move |_| go.run(Step::New(Prefill::default()))><Icon d=icons::PLUS/>{words::NEW_REQUEST}</button>
            {move || failed.get().map(|e| view! {
                <div class="banner" role="alert"><span class="ban-ic bad"><Icon d=icons::PROB/></span><span>{e}</span></div>
            })}
            <button class="grp row row-btn left-row" type="button" on:click=move |_| go.run(Step::Balance)>
                <span>{words::balance::TITLE}</span>
                <span class="acts">
                    {move || match left.get() {
                        None => view! { <span class="bone" style="width: 92px"></span> }.into_any(),
                        Some(None) => view! { <span class="sub">{words::balance::UNKNOWN}</span> }.into_any(),
                        Some(Some(v)) => view! { <b class="v">{v}</b> }.into_any(),
                    }}
                    <Icon d=icons::NEXT/>
                </span>
            </button>
            <div class="req-tools">
                <span class="chips" role="group" aria-label=text::calendar::table::column::STATUS>
                    {chip(text::calendar::table::filter::ALL, None)}
                    {chip(words::form::WAITING, Some(Approval::Pending))}
                    {chip(words::punches::REJECTED, Some(Approval::Rejected))}
                    {chip(text::common::approval::APPROVED, Some(Approval::Approved))}
                </span>
                <button class="ibtn" type="button" aria-expanded=move || searching.get().to_string()
                    aria-label=words::lists::SEARCH title=words::lists::SEARCH on:click=toggle_search>
                    {move || view! { <Icon d=if searching.get() { icons::X } else { icons::SEARCH }/> }}
                </button>
            </div>
            <Show when=move || searching.get()>
                <div class="req-search">
                    <label class="search">
                        <Icon d=icons::SEARCH/>
                        <input node_ref=field type="search" aria-label=words::lists::SEARCH placeholder=words::lists::SEARCH_HINT
                            prop:value=move || query.get() on:input=move |e| { let v = event_target_value(&e); change(Box::new(move || query.set(v))) }
                            on:keydown=move |e| if e.key() == "Escape" {
                                e.stop_propagation();
                                e.prevent_default();
                                change(Box::new(move || {
                                    if query.with_untracked(String::is_empty) { searching.set(false); sort.set(None); } else { query.set(String::new()); }
                                }));
                            }/>
                    </label>
                    <span class="chips" role="group" aria-label=words::lists::KIND>
                        {Sort::ALL.into_iter().map(|(s, label)| view! {
                            <button class="chipb" type="button" aria-pressed=move || (sort.get() == Some(s)).to_string()
                                on:click=move |_| change(Box::new(move || sort.update(|x| *x = (*x != Some(s)).then_some(s))))>{label}</button>
                        }).collect_view()}
                    </span>
                </div>
            </Show>
            {GROUPS.into_iter().map(|g| view! { <Group g=g shown=shown go=go pick=pick/> }).collect_view()}
            {move || match (all.with(|a| a.as_ref().map(Vec::len)), shown.with(Vec::is_empty)) {
                (None, _) if failed.with(Option::is_none) => view! {
                    <div class="grp" aria-hidden="true">
                        {(0..4).map(|_| view! {
                            <div class="row"><span class="bone" style="width: 40px; height: 40px; border-radius: 12px"></span><span class="bone" style="width: 55%; margin-inline-end: auto"></span></div>
                        }).collect_view()}
                    </div>
                }.into_any(),
                (Some(0), _) => view! { <p class="nothing">{words::lists::EMPTY}</p> }.into_any(),
                (Some(_), true) => view! { <p class="nothing">{words::lists::NO_MATCH}</p> }.into_any(),
                _ => ().into_any(),
            }}
        </div>
    }
}

/// One group: its name and count, and its rows.
#[component]
fn Group(
    g: Approval,
    shown: Memo<Vec<Item>>,
    go: Callback<Step>,
    pick: Option<Pick>,
) -> impl IntoView {
    let mine = Memo::new(move |_| {
        shown.with(|s| {
            s.iter()
                .filter(|i| i.status == g)
                .cloned()
                .collect::<Vec<_>>()
        })
    });
    let title = Memo::new(move |_| {
        words::lists::Group {
            name: approval_text(g),
            n: num(mine.with(Vec::len)),
        }
        .to_string()
    });
    let some = Memo::new(move |_| !mine.with(Vec::is_empty));
    view! {
        <Show when=move || some.get()>
            <section>
                <h3 class="cap"><crate::motion::Swap value=title/></h3>
                <ul class="grp reqs" class:old=g == Approval::Approved>
                    <For each=move || mine.get() key=|i| i.key.clone() children=move |i| row(i, go, pick)/>
                </ul>
            </section>
        </Show>
    }
}

fn row(i: Item, go: Callback<Step>, pick: Option<Pick>) -> impl IntoView {
    let c = ctx();
    let key = StoredValue::new(i.key.clone());
    let choose = move |e: leptos::ev::MouseEvent| {
        if let Some(p) = pick {
            p.takes(&e, &key.get_value());
        }
    };
    let j = i.date.jalali();
    let (mark, name) = match i.status {
        Approval::Approved => (icons::CHECK, "approved"),
        Approval::Rejected => (icons::X, "rejected"),
        Approval::Pending => (icons::WAIT, "pending"),
        Approval::Unknown => (icons::HELP, approval_class(Approval::Unknown)),
    };
    let waits = i.status == Approval::Pending;
    let own = i.own.clone().filter(|_| waits && !i.unlisted);
    let asks = own.is_some();
    let again = StoredValue::new(i.again);
    let refused = again.with_value(|a| !a.is_empty());
    let href = day_href(j);
    view! {
        <li class="req" class:sel=move || pick.is_some_and(|p| p.chosen(&key.get_value()))>
            <div class="req-in">
                <A href=href.clone() on:click=choose attr:class="datep" attr:aria-label=format!("{} {}", weekday_name(i.date.weekday()), day_month(j))>
                    <b>{num(j.day)}</b><span>{month_name(j.month)}</span>
                </A>
                <div class="req-b">
                    <A href=href.clone() on:click=choose attr:class="req-t">
                        <span class="t">{i.title}
                            {i.unlisted.then(|| view! { <span class="unlisted-chip" title=words::punches::NOT_IN_REPORT_TIP>{words::punches::NOT_IN_REPORT}</span> })}
                        </span>
                        <span class="sub">{i.line}</span>
                    </A>
                    {asks.then(|| {
                        let own = StoredValue::new(own.clone());
                        view! {
                            <span class="acts">
                                <button class="btn sm" type="button" on:click=move |_| if let Some(r) = own.get_value() {
                                    go.run(Step::New(Prefill::of_edit(&r)));
                                }>{words::lists::EDIT}</button>
                                <button class="btn sm bad" type="button" disabled=move || !send::can_open(c)
                                    on:click=move |_| if let Some(r) = own.get_value() {
                                        send::withdraw(r.was, r.withdraw);
                                    }>{words::lists::WITHDRAW}</button>
                            </span>
                        }
                    })}
                    {refused.then(|| view! {
                        <span class="acts">
                            <button class="btn sm" type="button" disabled=move || !send::can_open(c)
                                on:click=move |_| { send::confirm(again.get_value()); }>{words::lists::AGAIN}</button>
                            <A href=href on:click=choose attr:class="btn sm to-day">{words::lists::SHOW_DAY}</A>
                        </span>
                    })}
                </div>
                <span class=format!("req-mark {name}") role="img" aria-label=approval_text(i.status) title=approval_text(i.status)><Icon d=mark/></span>
            </div>
        </li>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(day: u8) -> Date {
        Date::from_jalali(1405, 8, day).unwrap()
    }

    fn punch(day: u8, h: i32, m: i32, kind: PunchKind, status: Approval) -> dto::PunchRequestDto {
        dto::PunchRequestDto {
            date: d(day),
            jalali: d(day).jalali(),
            at: Minutes::hm(h, m),
            kind,
            status,
            unlisted: false,
        }
    }

    fn leave(id: &str, day: u8, kind: LeaveKind, status: Approval) -> dto::LeaveDto {
        dto::LeaveDto {
            id: id.into(),
            date: d(day),
            jalali: d(day).jalali(),
            kind,
            status,
        }
    }

    fn period(leaves: Vec<dto::LeaveDto>, punches: Vec<dto::PunchRequestDto>) -> LeavesDto {
        LeavesDto {
            version: 1,
            range: domain::DateRange {
                start: d(1),
                end: d(30),
            },
            leaves,
            used: Minutes::ZERO,
            used_pending: Minutes::ZERO,
            balance: None,
            overtime: Vec::new(),
            punch_requests: punches,
            missions: Vec::new(),
            daily_leave: Minutes::hm(9, 0),
            limits: None,
        }
    }

    #[test]
    fn a_request_is_found_in_any_spelling() {
        let l = period(
            vec![],
            vec![punch(12, 8, 30, PunchKind::Out, Approval::Rejected)],
        );
        let all = items(&l);
        let hay = &all[0].hay;
        for q in [
            "۱۲ آبان",
            "12 آبان",
            "۰۸/۱۲",
            "08/12",
            "8/12",
            "٠٨/١٢",
            "1405/08/12",
            "۰۸:۳۰",
            "8:30",
            "خروج",
            "ردشده",
            "رد شده",
            "خروج ردشده",
            "  خروج   ۸:۳۰ ",
        ] {
            assert!(matches(hay, q), "{q:?} in {hay:?}");
        }
        for q in ["ورود", "تأییدشده", "۱۳ آبان", "09:30"] {
            assert!(!matches(hay, q), "{q:?} not in {hay:?}");
        }
        assert_eq!(fold("كيك\u{200c}ها"), "کیکها");
    }

    #[test]
    fn an_entry_and_exit_that_went_the_same_way_are_one() {
        let l = period(
            vec![],
            vec![
                punch(12, 8, 0, PunchKind::In, Approval::Approved),
                punch(12, 17, 0, PunchKind::Out, Approval::Approved),
                // Still waiting: each has its own way out.
                punch(13, 8, 0, PunchKind::In, Approval::Pending),
                punch(13, 17, 0, PunchKind::Out, Approval::Pending),
                // One refused, one not.
                punch(14, 8, 0, PunchKind::In, Approval::Approved),
                punch(14, 17, 0, PunchKind::Out, Approval::Rejected),
            ],
        );
        let all = items(&l);
        let of = |day: u8| all.iter().filter(|i| i.date == d(day)).collect::<Vec<_>>();
        assert_eq!(of(12).len(), 1);
        assert_eq!(of(12)[0].line, "۸:۰۰ تا ۱۷:۰۰");
        assert!(of(12)[0].own.is_none() && of(12)[0].again.is_empty());
        assert_eq!(of(13).len(), 2);
        assert!(of(13).iter().all(|i| i.own.is_some()));
        assert_eq!(of(14).len(), 2);
        let refused = of(14).into_iter().find(|i| i.status == Approval::Rejected);
        assert_eq!(refused.unwrap().again.len(), 1);
        // Newest first.
        assert!(all.windows(2).all(|w| w[0].date >= w[1].date));
    }

    #[test]
    fn a_leave_of_several_days_is_one_request() {
        let l = period(
            vec![
                leave("7@2", 13, LeaveKind::Daily, Approval::Pending),
                leave("7@1", 12, LeaveKind::Daily, Approval::Pending),
                leave("8", 20, LeaveKind::Sick, Approval::Approved),
            ],
            vec![],
        );
        let all = items(&l);
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].line, "۱ روز · بیرون از سهمیه");
        assert_eq!(all[1].date, d(12));
        assert_eq!(all[1].line, "۱۲ آبان تا ۱۳ آبان · ۲ روز · ۱۸:۰۰ از سهمیه");
        assert_eq!(
            all[1].own.as_ref().unwrap().withdraw,
            RequestDto::WithdrawLeave {
                id: "7".into(),
                date: d(12),
                until: Some(d(13)),
            }
        );
    }
}
