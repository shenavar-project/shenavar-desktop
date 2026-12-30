//! One day beside the calendar (`month::Month`), on its sheet of glass: what it came to, its hours as
//! a bar, the times you noted, the formula, requests for it, your own note, whether it is remote or
//! left out of the balance, and what the system has for it.
//!
//! The day's data comes in as a signal and each part follows only what it shows, so a sync or a
//! switch changes the parts that changed, in motion, and leaves the rest as it is.

use domain::{Date, Minutes};
use dto::{Approval, DayDetailDto, DayKind, DayState, LeaveKind, PunchKind};
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::components::A;
use text::common as words;
use text::day as t;

use crate::api;
use crate::app::{Ctx, Icon, ctx, toast_undo};
use crate::axis::{Axis, Bar};
use crate::fields::{Select, Switch};
use crate::format::{
    balance, clock, jalali_path, long_date, month_year, result_text, span, weekday_day,
    weekday_name,
};
use crate::icons;
use crate::motion::Swap;
use crate::noted::{Ask, exit_start};
use crate::pages::leaves::{Prefill, Replace, leave_menu};
use crate::panel::PanelHead;
use crate::send;
use crate::status::{
    approval_class, approval_text, day_reason, issue_line, kind_text, whole_day_name,
};

/// The day's presence on the bar (the punches that count: rejected ones ignored, the noted
/// times when the day uses them), as `rules` counts it: wherever more Ins than Outs have
/// happened. Overlapping punches are one interval, not empty pairs (a manual In after the
/// device's In, an Out at the same minute), and the interval keeps the unapproved mark of any
/// punch in it. Also the time of an unpaired punch, if any.
pub(crate) fn pairs(d: &DayDetailDto) -> (Vec<(Minutes, Minutes, bool)>, Option<Minutes>) {
    if !d.day.noted {
        return presence(&d.punches);
    }
    // A noted time fills only the side the system hasn't got.
    let has = |k| {
        d.punches
            .iter()
            .any(|p| p.kind == k && p.status != Approval::Rejected)
    };
    let mut all = d.punches.clone();
    all.extend(d.noted.iter().filter(|p| !has(p.kind)).copied());
    presence(&all)
}

/// `pairs`, on the punches themselves.
fn presence(punches: &[dto::PunchDto]) -> (Vec<(Minutes, Minutes, bool)>, Option<Minutes>) {
    let mut ps: Vec<&dto::PunchDto> = punches
        .iter()
        .filter(|p| p.status != Approval::Rejected)
        .collect();
    // At the same minute an In goes first, as in `rules`, so a zero-length pair still pairs.
    ps.sort_by_key(|p| (p.at, p.kind != PunchKind::In));
    let mut out = Vec::new();
    let (mut open, mut start, mut pending) = (0u32, Minutes::ZERO, false);
    let mut last_in = None;
    let mut stray_out = None;
    for p in ps {
        match p.kind {
            PunchKind::In => {
                if open == 0 {
                    start = p.at;
                    pending = false;
                }
                open += 1;
                last_in = Some(p.at);
                pending = pending || p.status == Approval::Pending;
            }
            PunchKind::Out => match open.checked_sub(1) {
                Some(0) => {
                    open = 0;
                    out.push((start, p.at, pending || p.status == Approval::Pending));
                }
                Some(n) => {
                    open = n;
                    pending = pending || p.status == Approval::Pending;
                }
                None => stray_out = Some(p.at),
            },
        }
    }
    // The day itself is incomplete in both cases; the panel marks the punch it can't pair.
    let lone = if open > 0 { last_in } else { stray_out };
    (out, lone)
}

/// The day's time on `kind`'s side: the system's own, and the noted one.
fn sides(d: &DayDetailDto, kind: PunchKind) -> (Option<Minutes>, Option<Minutes>) {
    let system = d
        .punches
        .iter()
        .find(|p| p.kind == kind && p.status != Approval::Rejected);
    let noted = d.noted.iter().find(|p| p.kind == kind);
    (system.map(|p| p.at), noted.map(|p| p.at))
}

/// Today, as the note's line names it: «سه‌شنبه ۲۱ مهر».
fn today_name(c: Ctx) -> String {
    c.status
        .get()
        .and_then(Result::ok)
        .map(|s| weekday_day(s.today))
        .unwrap_or_default()
}

/// What the balance takes for the day, or would.
fn figure(d: &DayDetailDto) -> Option<Minutes> {
    match d.day.state {
        DayState::Complete { breakdown, counted } => Some(counted.unwrap_or(breakdown).result),
        DayState::Incomplete { counted, .. } => counted.map(|b| b.result),
        _ => None,
    }
}

/// The sheet's title: what the day came to.
fn title(d: &DayDetailDto) -> String {
    use t::state as w;
    let day = &d.day;
    if day.skipped {
        return w::LEFT_OUT.into();
    }
    match day.state {
        DayState::Complete { .. } => figure(d).map(result_text).unwrap_or_default(),
        DayState::Incomplete { .. } if day.waiting => w::WAITING.into(),
        DayState::Incomplete { .. } => w::INCOMPLETE_TITLE.into(),
        DayState::DailyLeave => w::daily_leave(whole_day_name(day.leave)),
        DayState::Off => day
            .holiday
            .clone()
            .unwrap_or_else(|| kind_text(day.kind).into()),
        DayState::InProgress => w::IN_PROGRESS.into(),
        DayState::Future => w::AHEAD.into(),
        DayState::Unknown => w::UNKNOWN.into(),
    }
}

/// The line under the title: a mark and where the day's figures come from.
fn source(d: &DayDetailDto) -> Option<(&'static str, String)> {
    use t::source as w;
    let day = &d.day;
    let ((sys_in, _), (sys_out, _)) = (sides(d, PunchKind::In), sides(d, PunchKind::Out));
    if day.skipped {
        return figure(d)
            .filter(|r| *r != Minutes::ZERO)
            .map(|r| ("out", w::left_out(result_text(r))));
    }
    Some(match day.state {
        DayState::Incomplete { .. } if day.waiting => ("missing", w::WAITING.into()),
        DayState::Incomplete { reason, .. } => ("missing", day_reason(day, reason).into()),
        DayState::Complete {
            breakdown,
            counted: Some(_),
        } => ("core-deficit", w::own_result(result_text(breakdown.result))),
        DayState::DailyLeave => {
            let l = d
                .leaves
                .iter()
                .find(|l| !matches!(l.kind, LeaveKind::Hourly { .. }))?;
            (approval_class(l.status), approval_text(l.status).into())
        }
        _ if day.noted => (
            "noted-mark",
            match (sys_in, sys_out) {
                (Some(_), None) => w::NOTED_EXIT,
                (None, Some(_)) => w::NOTED_ENTRY,
                _ => w::NOTED,
            }
            .into(),
        ),
        _ if day.provisional => ("pending", w::PENDING.into()),
        _ if d.punches.iter().any(|p| p.status == Approval::Approved) => {
            ("approved", w::APPROVED.into())
        }
        _ if !d.punches.is_empty() => ("rejected", w::REJECTED.into()),
        _ => return None,
    })
}

/// A status mark: a dot, or the left-out sign.
fn mark(m: &'static str) -> AnyView {
    if m == "out" {
        view! { <Icon d=icons::OUT_OF_BALANCE/> }.into_any()
    } else {
        view! { <span class=format!("dot {m}")></span> }.into_any()
    }
}

/// What a part shows of the day: it is drawn again only when that changes.
fn part<T: PartialEq + Send + Sync + 'static>(
    d: Signal<DayDetailDto>,
    pick: impl Fn(&DayDetailDto) -> T + Send + Sync + 'static,
) -> Memo<T> {
    Memo::new(move |_| d.with(|d| pick(d)))
}

/// The day's sheet. `asked` is the request the address asks for (`/day/…?kind=daily`, the
/// right-click menu's forms) and `note` whether it asks for the day's note to be written
/// (`?note=1`); `home` puts the address back to the day alone.
#[component]
pub fn Day(
    d: Signal<DayDetailDto>,
    close: Callback<()>,
    asked: Signal<Option<Prefill>>,
    note: Signal<bool>,
    home: Callback<()>,
) -> impl IntoView {
    let editing = RwSignal::new(None::<Replace>);
    let form = Memo::new(move |_| match editing.get() {
        Some(r) => Some(Prefill::of_edit(&r)),
        None => asked.get(),
    });
    let back = Callback::new(move |()| {
        if editing.get_untracked().is_some() {
            editing.set(None);
        } else {
            home.run(());
        }
    });
    let over = Signal::derive(move || {
        d.with(|d| {
            format!(
                "{} · {}",
                long_date(d.day.jalali, d.day.weekday),
                kind_text(d.day.kind)
            )
        })
    });
    // The form takes the sheet, and the day comes back when it is done with.
    move || match form.get() {
        Some(prefill) => view! {
            <crate::pages::requests::Writer prefill=prefill back=back back_label=t::requests::BACK/>
        }
        .into_any(),
        None => view! { <Details d=d over=over close=close editing=editing note=note/> }.into_any(),
    }
}

#[component]
fn Details(
    d: Signal<DayDetailDto>,
    over: Signal<String>,
    close: Callback<()>,
    editing: RwSignal<Option<Replace>>,
    note: Signal<bool>,
) -> impl IntoView {
    let title = part(d, title);
    let source = part(d, source);
    let work = part(d, |d| {
        matches!(d.day.kind, DayKind::Work | DayKind::Telework)
    });
    // Left out of the balance: that switch and what it does come first. Decided as the day opens,
    // so nothing jumps from under the pointer when it is switched here.
    let out_first = d.with_untracked(|d| d.day.skipped);
    let bar = part(d, |d| (pairs(d), d.leaves.clone(), d.day.state, d.policy));
    view! {
        <PanelHead title=title over=over close=close>
            {move || source.get().map(|(m, text)| view! {
                <p class="st">{mark(m)}<span class="swap">{text}</span></p>
            })}
        </PanelHead>
        <div class="panel-b">
            {move || bar.with(|(p, l, state, policy)| hours(p, l, *state, policy))}
            {out_first.then(|| view! { <Show when=move || work.get()><Out d=d alone=true/></Show> })}
            {move || problems(d)}
            <Times d=d/>
            {calc(d)}
            <Show when=move || work.get()><Requests d=d/></Show>
            <Note d=d asked=note/>
            <Show when=move || work.get()>
                <div class="grp"><Remote d=d/>{(!out_first).then(|| view! { <Out d=d alone=false/> })}</div>
            </Show>
            {system(d, editing)}
        </div>
    }
}

/// The day's hours as a bar, and a line for each thing on it a glance can't tell.
fn hours(
    (prs, lone): &(Vec<(Minutes, Minutes, bool)>, Option<Minutes>),
    leaves: &[dto::LeaveDto],
    state: DayState,
    pol: &dto::PolicyBounds,
) -> Option<AnyView> {
    use t::timeline as w;
    let mut bars: Vec<Bar> = prs
        .iter()
        .map(|&(a, b, pending)| Bar {
            from: a,
            to: b,
            class: if pending {
                "presence unapproved"
            } else {
                "presence"
            },
            tip: if pending {
                w::PresencePending {
                    start: clock(a),
                    end: clock(b),
                }
                .to_string()
            } else {
                w::Presence {
                    start: clock(a),
                    end: clock(b),
                }
                .to_string()
            },
        })
        .collect();
    let mut says: Vec<(&'static str, String)> = Vec::new();
    for l in leaves.iter().filter(|l| l.status != Approval::Rejected) {
        if let LeaveKind::Hourly { start, end } = l.kind {
            let tip = w::Leave {
                start: clock(start),
                end: clock(end),
            }
            .to_string();
            says.push(("leave", tip.clone()));
            bars.push(Bar {
                from: start,
                to: end,
                class: if l.status == Approval::Pending {
                    "leave unapproved"
                } else {
                    "leave"
                },
                tip,
            });
        }
    }
    if bars.is_empty() && lone.is_none() {
        return None;
    }
    // What the formula takes off: from the core start to the first presence, from the last one to
    // the core end.
    if let DayState::Complete { breakdown: b, .. }
    | DayState::Incomplete {
        counted: Some(b), ..
    } = state
    {
        if let (true, Some(f)) = (b.late > Minutes::ZERO, prs.first()) {
            bars.push(Bar {
                from: pol.core_start,
                to: f.0,
                class: "penalty",
                tip: w::late(span(b.late)),
            });
            says.push(("core-deficit", w::late(span(b.late))));
        }
        if let (true, Some(l)) = (b.early > Minutes::ZERO, prs.last()) {
            bars.push(Bar {
                from: l.1,
                to: pol.core_end,
                class: "penalty",
                tip: w::early(span(b.early)),
            });
            says.push(("core-deficit", w::early(span(b.early))));
        }
    }
    // What the bar itself is, first: a color alone was a riddle.
    let there: Vec<String> = prs
        .iter()
        .map(|&(a, b, _)| {
            w::Presence {
                start: clock(a),
                end: clock(b),
            }
            .to_string()
        })
        .collect();
    if !there.is_empty() {
        let there = there.join(text::common::LIST_COMMA);
        says.insert(0, ("presence", format!("{} {there}", w::legend::PRESENCE)));
    }
    let core = w::Presence {
        start: clock(pol.core_start),
        end: clock(pol.core_end),
    };
    says.push(("core", format!("{} {core}", w::CORE)));
    if prs.iter().any(|p| p.2) {
        says.push(("unapproved", w::legend::UNAPPROVED.into()));
    }
    let lone: Vec<(Minutes, String)> = lone
        .iter()
        .map(|&m| (m, format!("{} {}", w::UNPAIRED, clock(m))))
        .collect();
    says.extend(lone.iter().map(|(_, s)| ("missing", s.clone())));
    let limited = (pol.count_from, pol.count_until) != (Minutes::ZERO, Minutes::hm(24, 0));
    let counts = limited.then(|| {
        (
            pol.count_from,
            pol.count_until,
            w::before(clock(pol.count_from)),
            w::after(clock(pol.count_until)),
        )
    });
    let label = w::Label {
        from: clock(pol.core_start),
        until: clock(pol.core_end),
    }
    .to_string();
    Some(
        view! {
            <div class="day-hours">
                <Axis bars=bars core=(pol.core_start, pol.core_end) counts=counts lone=lone label=label/>
                {(!says.is_empty()).then(|| view! {
                    <div class="axis-says">{says.into_iter().map(|(m, s)| view! { <span class="st">{mark(m)}{s}</span> }).collect_view()}</div>
                })}
            </div>
        }
        .into_any(),
    )
}

/// What needs something of the user on this day.
fn problems(d: Signal<DayDetailDto>) -> impl IntoView {
    let lines = part(d, |d| {
        (
            d.day.skipped,
            d.day
                .issues
                .iter()
                // That one is in the line under the title, and nothing to do.
                .filter(|&&i| i != dto::IssueKind::PendingRequest)
                .map(|&i| issue_line(i, &d.day))
                .collect::<Vec<_>>(),
        )
    });
    move || {
        let (skipped, lines) = lines.get();
        (!lines.is_empty()).then(|| {
            view! {
                <section>
                    <h3 class="cap">{if skipped { t::issues::STILL } else { t::issues::TITLE }}</h3>
                    <div class="grp">{lines.into_iter().map(|l| view! { <div class="row"><span>{l}</span></div> }).collect_view()}</div>
                </section>
            }
        })
    }
}

/// «یادداشت ساعت»: the day's entry and exit, the system's or your own, while the system lacks one.
#[component]
fn Times(d: Signal<DayDetailDto>) -> impl IntoView {
    use t::noted as w;
    use text::noted::rows as r;
    let c = ctx();
    let all = part(d, |d| {
        (
            sides(d, PunchKind::In),
            sides(d, PunchKind::Out),
            d.can_note && !d.note_readonly,
            d.day.noted,
            d.note_late,
            d.day.kind == DayKind::Telework,
            d.day.is_today,
        )
    });
    let date = d.with_untracked(|d| d.day.date);
    // Forgetting the arrival forgets both.
    let forget = move |kind: PunchKind| {
        spawn_local(async move {
            if let Err(e) = api::note_side(date, kind == PunchKind::In, None).await {
                crate::app::toast_to(c.toast, api::error_text(&e));
            }
            c.refresh();
        });
    };
    let ask = move |kind: PunchKind| {
        let (day_in, day_out) =
            d.with_untracked(|d| (sides(d, PunchKind::In), sides(d, PunchKind::Out)));
        let (entry, exit) = (day_in.0.or(day_in.1), day_out.0.or(day_out.1));
        let (pol, is_today) = d.with_untracked(|d| (d.policy, d.day.is_today));
        let now = is_today
            .then(|| c.status.get_untracked().and_then(Result::ok).map(|s| s.now))
            .flatten();
        // A departure needs an arrival: asked first, the other comes after it.
        let first = kind == PunchKind::Out && entry.is_none();
        let kind = if first { PunchKind::In } else { kind };
        let entry_side = kind == PunchKind::In;
        let start = entry.unwrap_or(pol.float_start);
        c.note_time.set(Some(Ask {
            date,
            kind,
            at: if entry_side {
                now.map_or(start, |n| n.min(start))
            } else {
                exit.unwrap_or_else(|| exit_start(start, pol.required, now))
            },
            other: if entry_side { exit } else { entry },
            now,
            noted: if entry_side {
                day_in.1.is_some()
            } else {
                day_out.1.is_some()
            },
            then_exit: first,
            full: pol.required,
        }));
    };
    let side = move |kind: PunchKind, (sys, noted): (Option<Minutes>, Option<Minutes>)| {
        let name = if kind == PunchKind::In {
            words::punch::ENTRY
        } else {
            words::punch::EXIT
        };
        let value = match (sys, noted) {
            (Some(at), _) => view! {
                <span class="time-is"><span class="st"><span class="dot approved"></span>{r::DEVICE}</span><b>{clock(at)}</b></span>
            }
            .into_any(),
            (None, Some(at)) => view! {
                <span class="time-is">
                    <button class="time-v" type="button" title=r::change(name) aria-label=[r::change(name), clock(at)].join(text::common::LIST_COMMA)
                        on:click=move |_| ask(kind)><Swap value=clock(at)/></button>
                    <button class="ibtn" type="button" title=r::forget(name) aria-label=r::forget(name)
                        on:click=move |_| forget(kind)><Icon d=icons::X/></button>
                </span>
            }
            .into_any(),
            (None, None) => view! {
                <button class="btn sm" type="button" on:click=move |_| ask(kind)>{r::WRITE}</button>
            }
            .into_any(),
        };
        view! { <div class="row time-row"><span>{name}</span>{value}</div> }
    };
    move || {
        let (a, b, open, noted, late, remote, today) = all.get();
        let (entry, exit) = (a.0.or(a.1), b.0.or(b.1));
        if !open {
            // The system has the day. The note says nothing more, unless the device brought other times.
            let differs = |(sys, mine): (Option<Minutes>, Option<Minutes>)| {
                sys.zip(mine).is_some_and(|(s, m)| s != m)
            };
            return (differs(a) || differs(b)).then(|| arrived(date, a, b, forget).into_any());
        }
        // What isn't in the system yet goes there as requests, once both times are known. An
        // office day still running brings its own.
        let send = (noted && entry.is_some() && exit.is_some() && (remote || !today)).then(|| {
            let reason = move || {
                c.status
                    .get_untracked()
                    .and_then(Result::ok)
                    .map(|s| s.request_reason)
                    .unwrap_or_default()
            };
            let go = move |_| {
                let punch = |at: Minutes, kind| dto::RequestDto::ManualPunch {
                    date,
                    at,
                    kind,
                    note: if remote {
                        words::request::TELEWORK_NOTE.into()
                    } else {
                        reason()
                    },
                };
                let mut all = Vec::new();
                if let (None, Some(at)) = a {
                    all.push(punch(at, PunchKind::In));
                }
                if let (None, Some(at)) = b {
                    all.push(punch(at, PunchKind::Out));
                }
                send::confirm(all);
            };
            view! { <button class="btn wide" class:pri=late type="button" on:click=go>{w::SEND}</button> }
        });
        let under = match (a, b) {
            _ if exit.is_none() && noted => w::EXIT_LEFT,
            ((Some(_), _), (None, Some(_))) => w::ONLY_ENTRY,
            ((None, Some(_)), (Some(_), _)) => w::ONLY_EXIT,
            _ if !noted => w::LOCAL_ONLY,
            _ if remote => w::UNTIL_SENT,
            _ => w::UNTIL_DEVICE,
        };
        Some(
            view! {
                <section>
                    <h3 class="cap">{r::TITLE}</h3>
                    {late.then(|| view! {
                        <div class="banner warn-line" role="note">
                            <span class="ban-ic warn"><Icon d=icons::PROB/></span>
                            <span class="two"><b>{w::late(today_name(c))}</b><span class="sub">{w::LATE_SUB}</span></span>
                        </div>
                    })}
                    <div class="grp">
                        {side(PunchKind::In, a)}
                        // Without its arrival a departure can't stay, so the two go together.
                        {side(PunchKind::Out, b)}
                    </div>
                    <p class="under">{under}</p>
                    {send}
                </section>
            }
            .into_any(),
        )
    }
}

/// The device brought other times than the noted ones: both, side by side, and the system's count.
fn arrived(
    date: Date,
    a: (Option<Minutes>, Option<Minutes>),
    b: (Option<Minutes>, Option<Minutes>),
    forget: impl Fn(PunchKind) + Copy + Send + Sync + 'static,
) -> impl IntoView {
    use t::noted as w;
    let line = |name: &'static str, (sys, mine): (Option<Minutes>, Option<Minutes>)| {
        let text = |m: Option<Minutes>| m.map_or_else(|| "–".to_string(), clock);
        let old = sys != mine && mine.is_some();
        view! {
            <div class="row three"><span>{name}</span><b class:was=old>{text(mine)}</b><b>{text(sys)}</b></div>
        }
    };
    let href = format!("/day/{}?kind=punch", jalali_path(date.jalali()));
    view! {
        <section>
            <h3 class="cap">{text::noted::rows::TITLE}</h3>
            <div class="grp">
                <div class="row three head"><span></span><span>{w::YOURS}</span><span>{w::SYSTEM}</span></div>
                {line(words::punch::ENTRY, a)}
                {line(words::punch::EXIT, b)}
            </div>
            <p class="under">{w::SYSTEM_COUNTS}</p>
            <div class="acts">
                <button class="btn pri" type="button" on:click=move |_| forget(PunchKind::In)>{w::GOT_IT}</button>
                <A href=href scroll=false attr:class="btn">{w::CORRECT}</A>
            </div>
        </section>
    }
}

/// «محاسبه»: every term of the day's formula, and the system's own figure beside ours.
fn calc(d: Signal<DayDetailDto>) -> impl IntoView {
    use t::calc as w;
    let all = part(d, |d| {
        (
            d.day.clone(),
            d.policy,
            d.system.map(|s| s.deficit - s.overtime),
        )
    });
    move || {
        let (day, pol, system) = all.get();
        let (b, reason, absent) = match day.state {
            DayState::Complete { breakdown, counted } => (Some(breakdown), None, counted),
            // An incomplete past day shows what the balance counted for it (asked 1405/09/25): only
            // its whole pairs, or the day without the leave that doesn't fit.
            DayState::Incomplete {
                reason,
                counted: Some(b),
            } => (Some(b), Some(reason), None),
            _ => (None, None, None),
        };
        // The day's own figure: the system doesn't charge a late day as absent. A whole-day leave's
        // result is 0 (the rules), so it has a figure to compare too.
        let ours = b
            .map(|b| b.result)
            .or(matches!(day.state, DayState::DailyLeave).then_some(Minutes::ZERO));
        if ours.is_none() && system.is_none() {
            return None;
        }
        let window = w::Window {
            from: clock(pol.count_from),
            until: clock(pol.count_until),
        }
        .to_string();
        let limited = (pol.count_from, pol.count_until) != (Minutes::ZERO, Minutes::hm(24, 0));
        // One term: quiet while it is nothing, and left out where the day has little to say (your own
        // times, no punches at all).
        let brief = day.noted || b.is_some_and(|b| b.presence == Minutes::ZERO);
        let term = |name: String, value: Minutes, tip: String| {
            (value != Minutes::ZERO || !brief).then(|| view! {
                <div class="row" class:quiet=value == Minutes::ZERO title=(!tip.is_empty()).then_some(tip)>
                    <span>{name}</span><span class="v"><Swap value=span(value)/></span>
                </div>
            })
        };
        let terms = b.map(|b| view! {
            {reason.map(|r| view! {
                <div class="row" title=w::COUNTED_TIP><span class="st">{mark("missing")}{if r == dto::IncompleteReason::InvalidLeave {
                    w::COUNTED_WITHOUT_LEAVE.to_string()
                } else {
                    w::counted_pairs(day_reason(&day, r))
                }}</span></div>
            })}
            {term(w::PRESENCE.into(), b.presence, if limited { w::presence_window_tip(&window) } else { w::PRESENCE_TIP.into() })}
            {(b.outside > Minutes::ZERO).then(|| term(w::outside(&window), b.outside, w::OUTSIDE_TIP.into()))}
            {(b.bridged > Minutes::ZERO).then(|| term(w::BRIDGED.into(), b.bridged, w::bridged_tip(span(pol.gap_free))))}
            {term(w::LEAVE.into(), b.leave, String::new())}
            {term(w::late(clock(pol.core_start)), b.late, String::new())}
            {term(w::early(clock(pol.core_end)), b.early, String::new())}
            <div class="row sum"><span>{w::WORKED}</span><span class="v"><Swap value=span(b.worked)/></span></div>
            {(b.doubled > Minutes::ZERO).then(|| term(w::DOUBLED.into(), b.doubled, w::DOUBLED_TIP.into()))}
            // The day came out even: the title says so already.
            {(b.result != Minutes::ZERO).then(|| view! {
                <div class="row">
                    <span>{if b.doubled > Minutes::ZERO {
                        w::ResultDoubled { required: span(pol.required), worked: span(b.worked), doubled: span(b.doubled) }.to_string()
                    } else {
                        w::Result { required: span(pol.required), worked: span(b.worked) }.to_string()
                    }}</span>
                    <span class="v">{result_text(b.result)}</span>
                </div>
            })}
            {absent.map(|c| view! {
                <div class="row" title=w::ABSENT_TIP><span class="st">{mark("core-deficit")}{w::ABSENT}</span><span class="v">{result_text(c.result)}</span></div>
            })}
            // The shortage as the system reports it, where it isn't the result: the fixed day filled,
            // evening overtime not covering a late arrival (asked 1405/09/11).
            {(b.deficit != b.result.max(Minutes::ZERO)).then(|| term(
                w::DEFICIT.into(),
                b.deficit,
                w::DeficitTip { float_start: clock(pol.float_start), float_end: clock(pol.float_end) }.to_string(),
            ))}
        });
        Some(view! {
            <section>
                <h3 class="cap">{w::TITLE}</h3>
                <div class="grp calc">{terms}{compare(ours, system, day.provisional)}</div>
            </section>
        })
    }
}

/// Ours against the system's own daily result (gross deficit and overtime, netted).
fn compare(ours: Option<Minutes>, system: Option<Minutes>, provisional: bool) -> impl IntoView {
    use t::compare as w;
    let (class, word) = match (ours, system) {
        (Some(o), Some(n)) if o == n => ("approved", w::SAME),
        // The system counts only what is approved: a pending request explains the gap.
        (Some(_), Some(_)) if provisional => ("pending", w::PENDING),
        (Some(_), Some(_)) => ("deficit", w::DIFFERS),
        (_, None) => ("missing", w::NO_SYSTEM),
        (None, Some(_)) => ("missing", w::NO_OURS),
    };
    let both = ours.zip(system).filter(|(o, n)| o != n);
    view! {
        <div class="row quiet"><span>{w::TITLE}</span><span class="st">{mark(class)}{word}</span></div>
        {both.map(|(o, n)| view! {
            <div class="row"><span class="sub">{w::OURS}<b>{result_text(o)}</b></span><span class="sub">{w::SYSTEM}<b>{result_text(n)}</b></span></div>
        })}
        {(class == "deficit").then(|| view! {
            <div class="row"><span class="sub">{w::REPORT_HINT}</span>
                <button class="btn sm" type="button" on:click=move |_| crate::report::open()>{w::REPORT}</button></div>
        })}
    }
}

/// «درخواست برای این روز»: a button for each kind the system takes, the leaves all under one that asks
/// which (asked 1405/10/07). They open the form in this sheet, or on the Requests screen when requests
/// have one of their own.
#[component]
fn Requests(d: Signal<DayDetailDto>) -> impl IntoView {
    use t::requests as w;
    let c = ctx();
    let (path, lone_out) = d.with_untracked(|d| {
        (
            jalali_path(d.day.jalali),
            matches!(d.day.state, DayState::Incomplete { .. }) && pairs(d).1.is_some(),
        )
    });
    let href = {
        let path = path.clone();
        move |kind: &str, here: bool| {
            if here {
                format!("/day/{path}?kind={kind}")
            } else {
                let dir = if lone_out && kind == "punch" {
                    "&dir=out"
                } else {
                    ""
                };
                format!("/requests?kind={kind}&date={path}{dir}")
            }
        }
    };
    let navigate = leptos_router::hooks::use_navigate();
    move || {
        let here = c.exp.get().requests_in_calendar;
        let status = c.status.get().and_then(Result::ok);
        let menu = leave_menu(status.as_ref());
        // Overtime permits and missions only where the system takes them.
        let overtime = status.as_ref().is_none_or(|s| s.can_overtime);
        let mission = status.as_ref().is_some_and(|s| s.can_mission);
        let link = |kind: &'static str, label: &'static str| {
            view! { <A href=href(kind, here) scroll=false attr:class="btn sm">{label}</A> }
        };
        let (go, to) = (navigate.clone(), href.clone());
        view! {
            <section>
                <h3 class="cap">{w::TITLE}</h3>
                <div class="day-asks">
                    {link("punch", w::PUNCH)}
                    {(!menu.is_empty()).then(|| view! {
                        <Select id="day-leave" label=w::LEAVE_LABEL menu=w::LEAVE options=menu value=String::new()
                            on_change=Callback::new(move |kind: String| go(&to(&kind, here), leptos_router::NavigateOptions { scroll: false, ..Default::default() }))/>
                    })}
                    {mission.then(|| link("mission", w::MISSION))}
                    {overtime.then(|| link("overtime", w::OVERTIME))}
                </div>
            </section>
        }
    }
}

/// «یادداشت روز»: the user's own words on the day; the system never gets them.
#[component]
fn Note(d: Signal<DayDetailDto>, asked: Signal<bool>) -> impl IntoView {
    use t::note as w;
    let c = ctx();
    let date = d.with_untracked(|d| d.day.date);
    let text = part(d, |d| d.note.clone().unwrap_or_default());
    let writing = RwSignal::new(false);
    let typed = RwSignal::new(String::new());
    let failed = RwSignal::new(None::<String>);
    let field = NodeRef::<leptos::html::Textarea>::new();
    let start = move || {
        typed.set(text.get_untracked());
        failed.set(None);
        writing.set(true);
    };
    Effect::new(move |_| {
        if asked.get() {
            start();
        }
    });
    Effect::new(move |_| {
        if let Some(el) = field.get() {
            let end = typed.with_untracked(|t| t.encode_utf16().count() as u32);
            let _ = el.focus();
            let _ = el.set_selection_range(end, end);
        }
    });
    let too_long = move || typed.with(|t| t.trim().chars().count() > dto::DAY_NOTE_MAX);
    let keep = move |new: String| {
        spawn_local(async move {
            match api::set_day_note(date, &new).await {
                Ok(_) => {
                    writing.try_set(false);
                    c.refresh();
                }
                Err(e) => {
                    failed.try_set(Some(api::error_text(&e)));
                }
            }
        });
    };
    let save = move || {
        if !too_long() {
            keep(typed.get_untracked());
        }
    };
    view! {
        <section class="memo-s">
            <h3 class="cap">{w::TITLE}</h3>
            {move || if writing.get() {
                view! {
                    <div class="memo-w">
                        <textarea class="input area" rows="3" node_ref=field aria-label=w::TITLE
                            prop:value=typed.get_untracked()
                            on:input=move |e| typed.set(event_target_value(&e))
                            on:keydown=move |e| match e.key().as_str() {
                                "Escape" => {
                                    e.prevent_default();
                                    e.stop_propagation();
                                    writing.set(false);
                                }
                                "Enter" if e.ctrl_key() || e.meta_key() => {
                                    e.prevent_default();
                                    save();
                                }
                                _ => {}
                            }></textarea>
                        <div class="acts">
                            <button class="btn pri grow" type="button" disabled=too_long on:click=move |_| save()>{w::SAVE}</button>
                            <button class="btn" type="button" on:click=move |_| writing.set(false)>{w::CANCEL}</button>
                            {(!text.with_untracked(String::is_empty)).then(|| view! {
                                <button class="btn bad" type="button" on:click=move |_| keep(String::new())>{w::REMOVE}</button>
                            })}
                        </div>
                        <p class="under">{move || match failed.get() {
                            Some(e) => e,
                            None if too_long() => w::too_long(crate::format::num(dto::DAY_NOTE_MAX)),
                            None => w::LOCAL_ONLY.to_string(),
                        }}</p>
                    </div>
                }.into_any()
            } else if text.with(String::is_empty) {
                view! {
                    <button class="grp memo-add" type="button" on:click=move |_| start()><Icon d=icons::MEMO/>{w::ADD}</button>
                }.into_any()
            } else {
                view! {
                    <div class="grp row memo-t"><p>{text.get()}</p>
                        <button class="ibtn" type="button" title=w::EDIT aria-label=w::EDIT on:click=move |_| start()><Icon d=icons::EDIT/></button></div>
                }.into_any()
            }}
        </section>
    }
}

/// «روز دورکاری»: this day's own, over what its weekday says.
#[component]
fn Remote(d: Signal<DayDetailDto>) -> impl IntoView {
    use t::switches as w;
    let c = ctx();
    let (date, weekday) = d.with_untracked(|d| (d.day.date, d.day.weekday));
    let is = part(d, |d| d.day.kind == DayKind::Telework);
    let on = follow(is);
    let set = Callback::new(move |remote: bool| {
        on.set(remote);
        spawn_local(async move {
            if let Err(e) = api::set_remote_day(date, remote).await {
                crate::app::toast_to(c.toast, api::error_text(&e));
                on.try_set(!remote);
            }
            c.refresh();
        });
    });
    let why = move || {
        let by_weekday =
            matches!(c.status.get(), Some(Ok(s)) if s.remote_weekdays.contains(&weekday));
        let name = weekday_name(weekday);
        match (on.get(), by_weekday) {
            (true, true) => w::by_weekday(name),
            (true, false) => w::ONLY_TODAY.to_string(),
            (false, true) => w::except(name),
            (false, false) => String::new(),
        }
    };
    view! {
        <div class="row sw-row">
            <span class="two"><span>{w::REMOTE}</span>
                <Show when=move || !why().is_empty()><span class="sub"><Swap value=Signal::derive(why)/></span></Show></span>
            <Switch on=on label=w::REMOTE set=set/>
        </div>
    }
}

/// «در تراز محاسبه نشود», and with it on, what that does to the period's balance.
#[component]
fn Out(d: Signal<DayDetailDto>, alone: bool) -> impl IntoView {
    use t::switches as w;
    let c = ctx();
    let date = d.with_untracked(|d| d.day.date);
    let on = follow(part(d, |d| d.day.skipped));
    let either = part(d, |d| {
        d.left_out
            .map(|l| (l, figure(d).is_some_and(|r| r < Minutes::ZERO)))
    });
    let set = Callback::new(move |out: bool| {
        on.set(out);
        leave_out(c, date, out);
    });
    let row = move || {
        view! {
            <div class="row sw-row">
                <span class="two"><span>{w::SKIP}</span><span class="sub">{w::SKIP_SUB}</span></span>
                <Switch on=on label=w::SKIP set=set/>
            </div>
        }
    };
    let effect = move || {
        either.get().map(|(l, overtime)| {
            // A positive result is a shortage.
            let short = l.without > Minutes::ZERO;
            let tone = if short { "bad" } else { "ok" };
            view! {
                <div class=if alone { "grp eff-in" } else { "eff-in" }>
                    <div class="row eff">
                        <span class="two"><span>{w::balance(month_year(l.month))}</span><span class="sub">{w::WITHOUT}</span></span>
                        <span class="from-to"><bdi dir="ltr" class="was">{balance(l.with)}</bdi><Icon d=icons::NEXT/>
                            <b class=tone><bdi dir="ltr">{balance(l.without)}</bdi></b></span>
                    </div>
                    {overtime.then(|| view! { <div class="row"><span class="sub">{w::OVERTIME_OUT}</span></div> })}
                </div>
            }
        })
    };
    if alone {
        view! { <div class="contents-2"><div class="grp">{row()}</div>{effect}</div> }.into_any()
    } else {
        view! { {row()}{effect} }.into_any()
    }
}

/// Leaves `date` out of the balance or puts it back, and says so with a way to undo it.
pub fn leave_out(c: Ctx, date: Date, out: bool) {
    use t::switches as w;
    spawn_local(async move {
        match api::set_skipped(&[date], out).await {
            Ok(()) => {
                let name = weekday_day(date);
                toast_undo(
                    c,
                    if out {
                        w::left_out(name)
                    } else {
                        w::back_in(name)
                    },
                    w::UNDO,
                    Callback::new(move |()| {
                        spawn_local(async move {
                            let _ = api::set_skipped(&[date], !out).await;
                            c.refresh();
                        });
                    }),
                );
            }
            Err(e) => crate::app::toast_to(c.toast, api::error_text(&e)),
        }
        c.refresh();
    });
}

/// A switch's own state: what the day says, ahead of it from the press until the day answers.
fn follow(is: Memo<bool>) -> RwSignal<bool> {
    let on = RwSignal::new(is.get_untracked());
    Effect::new(move |_| on.set(is.get()));
    on
}

/// What the system has for the day: two lines that open.
fn system(d: Signal<DayDetailDto>, editing: RwSignal<Option<Replace>>) -> impl IntoView {
    use t::system as w;
    let has = part(d, |d| {
        (!d.punches.is_empty() || !d.leaves.is_empty(), d.system)
    });
    move || {
        let (inputs, figures) = has.get();
        (inputs || figures.is_some()).then(|| {
            view! {
                <div class="grp">
                    {inputs.then(|| view! { <Fold name="inputs" title=t::inputs::TITLE>{filed(d, editing)}</Fold> })}
                    {figures.map(|s| {
                        let line = |k: &'static str, m: Minutes| view! { <div class="row"><span class="k">{k}</span><span class="v">{span(m)}</span></div> };
                        view! {
                            <Fold name="system" title=w::TITLE>
                                {line(w::PRESENCE, s.presence)}
                                {line(w::LEAVE, s.leave)}
                                {(s.mission > Minutes::ZERO).then(|| line(w::MISSION, s.mission))}
                                {line(w::OVERTIME, s.overtime)}
                                {line(w::DEFICIT, s.deficit)}
                                <div class="row"><span>{w::NET}</span><span class="v"><bdi dir="ltr">{balance(s.deficit - s.overtime)}</bdi></span></div>
                            </Fold>
                        }
                    })}
                </div>
            }
        })
    }
}

/// A line that opens to what is under it, and is found the same way on the next day.
#[component]
fn Fold(name: &'static str, title: &'static str, children: Children) -> impl IntoView {
    let open = RwSignal::new(crate::app::saved_day_section(name));
    view! {
        <crate::fold::Fold title=title.to_string() open
            on_toggle=move |on| crate::app::set_day_section(name, on)>{children()}</crate::fold::Fold>
    }
}

/// The punches and leaves in the system, each with its approval; a pending request of the user's own
/// can be edited or withdrawn.
fn filed(d: Signal<DayDetailDto>, editing: RwSignal<Option<Replace>>) -> impl IntoView {
    use t::inputs as w;
    let all = part(d, |d| (d.day.date, d.punches.clone(), d.leaves.clone()));
    let row = move |name: String, status: Approval, replace: Option<Replace>| {
        let withdraw = replace.clone();
        view! {
            <div class="row filed">
                <span>{name}</span>
                <span class="st">{mark(approval_class(status))}{approval_text(status)}</span>
                {replace.is_some().then(|| view! {
                    <span class="acts">
                        {replace.map(|r| view! { <button class="btn sm" type="button" on:click=move |_| editing.set(Some(r.clone()))>{w::EDIT}</button> })}
                        {withdraw.map(|x| view! { <button class="btn sm bad" type="button" on:click=move |_| { send::withdraw(x.was.clone(), x.withdraw.clone()); }>{w::WITHDRAW}</button> })}
                    </span>
                })}
            </div>
        }
    };
    move || {
        let (date, punches, leaves) = all.get();
        let unlisted = punches
            .iter()
            .any(|p| p.source == dto::PunchSource::Unlisted);
        view! {
            {punches.into_iter().map(|p| {
                let name = format!(
                    "{} {}{}",
                    if p.kind == PunchKind::In { words::punch::ENTRY } else { words::punch::EXIT },
                    clock(p.at),
                    match p.source {
                        dto::PunchSource::Manual => w::MANUAL,
                        dto::PunchSource::Unlisted => w::UNLISTED,
                        dto::PunchSource::Mission => w::MISSION,
                        _ => "",
                    }
                );
                // Only a manual punch still waiting is a request of the user's own: a mission's
                // ends are edited as the mission («درخواست‌های من»), and the device's punches are
                // never requests.
                let mine = p.status == Approval::Pending && p.source == dto::PunchSource::Manual;
                row(
                    name,
                    p.status,
                    mine.then(|| Replace::punch(date, p.at, p.kind)),
                )
            }).collect_view()}
            {unlisted.then(|| view! { <p class="under in" role="status">{w::UNLISTED_NOTE}</p> })}
            {leaves.into_iter().map(|l| {
                let name = match l.kind {
                    LeaveKind::Hourly { start, end } => w::HourlyLeave { start: clock(start), end: clock(end) }.to_string(),
                    LeaveKind::Unknown => w::UNKNOWN_LEAVE.into(),
                    k => w::whole_day_leave(whole_day_name(Some(k))),
                };
                // A day of a multi-day leave (`id@date`) is one request with the other days: it is
                // edited or withdrawn whole, from «درخواست‌های من», where the row names every day it
                // takes with it.
                let mine = l.status == Approval::Pending && !l.id.contains('@');
                row(
                    name,
                    l.status,
                    mine.then(|| Replace::leave_until(&l.id, date, None, l.kind)).flatten(),
                )
            }).collect_view()}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use dto::PunchSource;

    fn punch(at: (i32, i32), kind: PunchKind, status: Approval) -> dto::PunchDto {
        dto::PunchDto {
            at: Minutes::hm(at.0, at.1),
            kind,
            status,
            source: PunchSource::Device,
        }
    }

    /// A day the user reported (1405/09/12): an approved entry, a manual In and Out at 12:57,
    /// an In and a manual Out at 15:37, and the last Out at 21:44. The timeline showed nothing:
    /// paired one Out at a time, the second In replaced the first and every pair came out empty.
    #[test]
    fn overlapping_punches_are_one_presence() {
        let (prs, lone) = presence(&[
            punch((10, 0), PunchKind::In, Approval::Approved),
            punch((12, 57), PunchKind::In, Approval::Pending),
            punch((12, 57), PunchKind::Out, Approval::Approved),
            punch((15, 37), PunchKind::In, Approval::Approved),
            punch((15, 37), PunchKind::Out, Approval::Pending),
            punch((21, 44), PunchKind::Out, Approval::Approved),
        ]);
        assert_eq!(
            prs,
            vec![(Minutes::hm(10, 0), Minutes::hm(21, 44), true)],
            "one interval, from the first In to the last Out"
        );
        assert_eq!(lone, None);
    }

    #[test]
    fn a_plain_day_is_one_pair() {
        let (prs, lone) = presence(&[
            punch((8, 0), PunchKind::In, Approval::Approved),
            punch((17, 0), PunchKind::Out, Approval::Approved),
        ]);
        assert_eq!(prs, vec![(Minutes::hm(8, 0), Minutes::hm(17, 0), false)]);
        assert_eq!(lone, None);
    }

    #[test]
    fn the_same_minute_still_pairs() {
        let (prs, lone) = presence(&[
            punch((15, 37), PunchKind::In, Approval::Pending),
            punch((15, 37), PunchKind::Out, Approval::Approved),
        ]);
        assert_eq!(prs, vec![(Minutes::hm(15, 37), Minutes::hm(15, 37), true)]);
        assert_eq!(lone, None);
    }

    #[test]
    fn unpaired_punches_are_marked() {
        let (prs, lone) = presence(&[
            punch((8, 0), PunchKind::In, Approval::Approved),
            punch((9, 0), PunchKind::Out, Approval::Approved),
            punch((17, 30), PunchKind::Out, Approval::Approved),
        ]);
        assert_eq!(prs, vec![(Minutes::hm(8, 0), Minutes::hm(9, 0), false)]);
        assert_eq!(lone, Some(Minutes::hm(17, 30)), "an Out with nothing open");

        let (_, lone) = presence(&[
            punch((8, 0), PunchKind::In, Approval::Approved),
            punch((9, 0), PunchKind::Out, Approval::Approved),
            punch((16, 0), PunchKind::In, Approval::Approved),
        ]);
        assert_eq!(lone, Some(Minutes::hm(16, 0)), "an In left open");
    }

    #[test]
    fn rejected_punches_are_left_out() {
        let (prs, lone) = presence(&[
            punch((8, 0), PunchKind::In, Approval::Approved),
            punch((12, 0), PunchKind::Out, Approval::Rejected),
            punch((17, 0), PunchKind::Out, Approval::Approved),
        ]);
        assert_eq!(prs, vec![(Minutes::hm(8, 0), Minutes::hm(17, 0), false)]);
        assert_eq!(lone, None);
    }
}
