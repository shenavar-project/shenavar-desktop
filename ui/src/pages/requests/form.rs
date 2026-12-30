//! Writing a request on the sheet: first its kind (the board ReqKinds), then its form (CalendarForm,
//! ReqForms). What it does to the day and the balance stands over the button, and is asked of the core as
//! the hand stops typing. «بررسی و ارسال…» only opens the confirm dialog; nothing goes from here.

use domain::{Date, Minutes};
use dto::{Approval, DayDetailDto, DayState, LeaveKind, LeavesDto, RequestPreviewDto};
use leptos::prelude::*;
use text::requests as words;

use crate::app::{Icon, ctx, toast};
use crate::axis::{Axis, Bar, reach};
use crate::fields::{ClockInput, DateInput};
use crate::format::{
    balance, clock, days_hours, fa, jalali_path, long_date, num, parse_jalali, result_text, span,
    weekday_day,
};
use crate::icons::{self, Tile};
use crate::motion::calm;
use crate::noted::parse_clock;
use crate::pages::leaves::{Kind, Made, Prefill, Typed, es, offered, prepared};
use crate::panel::PanelHead;
use crate::status::{day_reason, kind_text, request_text, whole_day_name};
use crate::{api, send};

/// The field a problem is about; it is said under that field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Field {
    Date,
    Until,
    From,
    To,
    /// The whole form.
    None,
}

fn field_of(e: &str) -> Field {
    use words::problem as p;
    match e {
        p::DATE | p::FUTURE => Field::Date,
        p::UNTIL | p::UNTIL_BEFORE_DATE | p::TOO_LONG => Field::Until,
        p::START | p::ENTRY | p::NO_TIME => Field::From,
        p::END | p::EXIT | p::END_BEFORE_START | p::EXIT_BEFORE_ENTRY => Field::To,
        _ => Field::None,
    }
}

/// What is typed contradicts itself, or changes nothing: said at once. The rest are fields not filled in
/// yet, said once the button is pressed.
fn at_once(e: &str) -> bool {
    use words::problem as p;
    matches!(
        e,
        p::FUTURE
            | p::UNTIL_BEFORE_DATE
            | p::TOO_LONG
            | p::END_BEFORE_START
            | p::EXIT_BEFORE_ENTRY
            | p::UNCHANGED
    )
}

/// A day of the form's in a word: «بدون تردد», «امروز», «بدون کسری».
fn day_word(d: &DayDetailDto, today: Option<Date>) -> Option<String> {
    let day = &d.day;
    if today == Some(day.date) {
        return Some(text::calendar::nav::TODAY.into());
    }
    match day.state {
        DayState::Complete { breakdown, .. }
            if d.punches.is_empty() && breakdown.result > Minutes::ZERO =>
        {
            Some(text::calendar::cell::NO_PUNCHES.into())
        }
        DayState::Complete { breakdown, counted } => {
            Some(result_text(counted.unwrap_or(breakdown).result))
        }
        DayState::Incomplete { reason, .. } => Some(day_reason(day, reason).into()),
        DayState::DailyLeave => Some(text::day::state::daily_leave(whole_day_name(day.leave))),
        DayState::Off => Some(
            day.holiday
                .clone()
                .unwrap_or_else(|| kind_text(day.kind).into()),
        ),
        _ => None,
    }
}

/// The request being written: its kind, then its form. Shared by the day's sheet, the requests' sheet and the
/// Requests screen. `back` is the ✕, and what a request put in the queue does too.
#[component]
pub fn Writer(
    prefill: Prefill,
    back: Callback<()>,
    #[prop(default = text::day::CLOSE)] back_label: &'static str,
) -> impl IntoView {
    let c = ctx();
    let today = c
        .status
        .get_untracked()
        .and_then(Result::ok)
        .map(|s| s.today);
    let editing = prefill.replace.is_some();
    let kind = RwSignal::new(prefill.kind);
    // The kind last chosen, so going back to the kinds shows it.
    let was = StoredValue::new(prefill.kind);
    let date = RwSignal::new(fa(&if prefill.date.is_empty() {
        today.map(|d| jalali_path(d.jalali())).unwrap_or_default()
    } else {
        prefill.date.clone()
    }));
    let day = Memo::new(move |_| parse_jalali(&date.get()));
    let detail = LocalResource::new(move || {
        c.epoch.track();
        let d = day.get();
        async move {
            match d {
                Some(d) => api::day(&jalali_path(d.jalali())).await.ok(),
                None => None,
            }
        }
    });
    // The day the figures are of; while another one loads there are none.
    let detail = Memo::new(move |_| {
        let want = day.get();
        detail.get().flatten().filter(|d| Some(d.day.date) == want)
    });
    let over = Signal::derive(move || {
        let Some(d) = day.get() else {
            return String::new();
        };
        let name = long_date(d.jalali(), d.weekday());
        match detail.with(|x| x.as_ref().and_then(|x| day_word(x, today))) {
            Some(w) if !editing => format!("{name} · {w}"),
            _ => name,
        }
    });
    let title = Signal::derive(move || {
        String::from(if editing {
            words::form::EDIT_TITLE
        } else if kind.get().is_none() {
            words::form::KIND
        } else {
            words::NEW_REQUEST
        })
    });
    let prefill = StoredValue::new(prefill);
    let chosen = Memo::new(move |_| kind.get().is_some());
    view! {
        <PanelHead title=title over=over close=back close_label=back_label list=true/>
        <div class="panel-b steps writer">
            {move || if chosen.get() {
                let first = kind.get_untracked().unwrap_or(Kind::Punch);
                view! {
                    <Form prefill=prefill.get_value() first=first date=date detail=detail back=back
                        change=Callback::new(move |k| { was.set_value(Some(k)); kind.set(None); })/>
                }.into_any()
            } else {
                view! { <Kinds was=was.get_value() pick=Callback::new(move |k| kind.set(Some(k)))/> }.into_any()
            }}
        </div>
    }
}

/// What can be asked for, in three groups; only what the connected system takes.
#[component]
fn Kinds(was: Option<Kind>, pick: Callback<Kind>) -> impl IntoView {
    use words::kind as w;
    let c = ctx();
    let status = move || c.status.get().and_then(Result::ok);
    let (mission, overtime, leaves) = (
        Memo::new(move |_| status().is_some_and(|s| s.can_mission)),
        Memo::new(move |_| status().is_some_and(|s| s.can_overtime)),
        // On the new system an empty list means the account has none set up (1405/09/09).
        Memo::new(move |_| !offered(status().as_ref(), None).is_empty()),
    );
    let row = move |k: Kind, note: &'static str, i: usize| {
        let (icon, tone) = k.look();
        view! {
            <button class="row row-btn kind-row" type="button" style=format!("--i: {i}")
                class:was=was.is_some_and(|w| w.name() == k.name()) on:click=move |_| pick.run(k)>
                <Tile d=icon tone=tone size=32/>
                <span class="lbl"><b>{k.name()}</b><span class="hint">{note}</span></span>
                <Icon d=icons::NEXT/>
            </button>
        }
    };
    view! {
        <section>
            <h3 class="cap">{w::AT_WORK}</h3>
            <div class="grp">
                {row(Kind::Punch, w::PUNCH_NOTE, 0)}
                {move || mission.get().then(|| row(Kind::Mission, w::MISSION_NOTE, 1))}
            </div>
        </section>
        <section>
            <h3 class="cap">{w::AWAY}</h3>
            <div class="grp">
                {move || if leaves.get() {
                    view! {
                        {row(Kind::Daily, w::DAILY_NOTE, 2)}
                        {row(Kind::Hourly, w::HOURLY_NOTE, 3)}
                    }.into_any()
                } else {
                    view! { <p class="under in">{words::form::NO_LEAVE_TYPES}</p> }.into_any()
                }}
            </div>
        </section>
        {move || overtime.get().then(|| view! {
            <section>
                <h3 class="cap">{w::OVERTIME}</h3>
                <div class="grp">{row(Kind::Overtime, w::OVERTIME_NOTE, 4)}</div>
            </section>
        })}
    }
}

/// What the preview says of the requests, for the kind and the words it was asked with.
type Seen = Option<(Kind, RequestPreviewDto)>;

#[component]
fn Form(
    prefill: Prefill,
    first: Kind,
    date: RwSignal<String>,
    detail: Memo<Option<DayDetailDto>>,
    back: Callback<()>,
    /// «تغییر»: back to the kinds.
    change: Callback<Kind>,
) -> impl IntoView {
    let c = ctx();
    let status = move || c.status.get_untracked().and_then(Result::ok);
    let kind = RwSignal::new(first);
    let until = RwSignal::new(fa(&prefill.until));
    let from = RwSignal::new(fa(&prefill.from));
    let to = RwSignal::new(fa(&prefill.to));
    let note = RwSignal::new(prefill.note.clone());
    let replace = StoredValue::new(prefill.replace.clone());
    let editing = prefill.replace.is_some();
    // The button was pressed: every field still wrong says so.
    let tried = RwSignal::new(false);
    let typed = Memo::new(move |_| {
        (
            kind.get(),
            Typed {
                date: date.get(),
                until: until.get(),
                from: from.get(),
                to: to.get(),
                note: note.get(),
            },
        )
    });
    // The note changes nothing that is judged or counted.
    let judged = Memo::new(move |_| {
        let (k, mut t) = typed.get();
        t.note.clear();
        (k, t)
    });
    let rested = calm(judged, 320);
    let prepare = move |k: Kind, t: &Typed| {
        let (today, now, can_modify) = status().map_or(
            (
                parse_jalali(&t.date).unwrap_or(Date::from_jalali(1405, 1, 1).expect("valid")),
                Minutes::ZERO,
                false,
            ),
            |s| (s.today, s.now, s.can_modify),
        );
        replace.with_value(|r| prepared(k, t, today, now, r.as_ref(), can_modify))
    };
    let check = Memo::new(move |_| rested.with(|(k, t)| prepare(*k, t)));
    // The problem, once it is time to say it.
    let wrong = Memo::new(move |_| match check.get() {
        Err(e) if at_once(e) || tried.get() => Some(e),
        _ => None,
    });
    let blocked = Memo::new(move |_| matches!(check.get(), Err(e) if at_once(e)));
    let under = move |f: Field| {
        move || {
            wrong.get().filter(|e| field_of(e) == f).map(|e| {
                view! { <p class="field-err" role="alert"><Icon d=icons::PROB/>{e}</p> }
            })
        }
    };
    let bad = move |f: Field| Signal::derive(move || wrong.get().is_some_and(|e| field_of(e) == f));

    // What it would do, from the core: asked again as the form rests, the last answer staying meanwhile.
    let asked = LocalResource::new(move || {
        c.epoch.track();
        let k = kind.get();
        let r = check.get();
        async move {
            match r {
                Ok((reqs, _)) if matches!(k, Kind::Punch | Kind::Mission) => {
                    api::preview_requests(&reqs, false)
                        .await
                        .ok()
                        .map(|v| (k, v))
                }
                _ => None,
            }
        }
    });
    let seen = Memo::new(move |was: Option<&Seen>| match (asked.get(), check.get()) {
        (_, Err(_)) => None,
        (Some(v), _) => v,
        (None, _) => was.cloned().flatten(),
    });
    let leaves = LocalResource::new(move || {
        c.epoch.track();
        async move { api::leaves().await.ok() }
    });
    let leaves = Memo::new(move |was: Option<&Option<LeavesDto>>| {
        leaves.get().unwrap_or_else(|| was.cloned().flatten())
    });
    let review = move |e: leptos::ev::SubmitEvent| {
        e.prevent_default();
        let (k, t) = typed.get_untracked();
        match prepare(k, &t) {
            Ok((reqs, after)) => {
                let n = reqs.len();
                send::open(send::Batch {
                    after: if after.len() == n {
                        after
                    } else {
                        vec![None; n]
                    },
                    requests: reqs,
                    // All of it in: the form has nothing left to do.
                    done: Some(back),
                    ..send::Batch::default()
                });
            }
            Err(_) => tried.set(true),
        }
    };
    // Put aside to go with others: only a new request, since an edit withdraws the one it stands in for.
    let enqueue = move |_| {
        let (k, t) = typed.get_untracked();
        match prepare(k, &t) {
            Ok((reqs, _)) => {
                c.queue.update(|q| {
                    q.extend(reqs.into_iter().map(|r| send::Queued { requests: vec![r] }));
                });
                toast(words::queue::added(num(send::queued(c))));
                back.run(());
            }
            Err(_) => tried.set(true),
        }
    };

    let time = move |id: &'static str,
                     label: Signal<&'static str>,
                     value: RwSignal<String>,
                     example: &'static str,
                     f: Field| {
        view! {
            <div class="row field-row" class:bad=bad(f)>
                <label for=id>{move || label.get()}</label>
                <ClockInput id=id value=value placeholder=example/>
                {under(f)}
            </div>
        }
    };
    let hours = Memo::new(move |_| !kind.get().whole_days());
    let punch = Memo::new(move |_| kind.get() == Kind::Punch);
    let first_label = Signal::derive(move || match kind.get() {
        Kind::Punch => text::calendar::table::column::ENTRY,
        Kind::Mission => words::form::MISSION_START,
        _ => words::form::FROM_TIME,
    });
    let last_label = Signal::derive(move || match kind.get() {
        Kind::Punch => text::calendar::table::column::EXIT,
        Kind::Mission => words::form::MISSION_END,
        _ => words::form::TO_TIME,
    });
    // One line about the request, under what it does.
    let about = Memo::new(move |_| {
        use words::effect as w;
        if wrong.get() == Some(words::problem::UNCHANGED) {
            return Some((false, words::problem::UNCHANGED.to_string()));
        }
        let (k, t) = rested.get();
        let policy = c.status.get().and_then(Result::ok).and_then(|s| s.policy);
        let hours = parse_clock(&t.from)
            .zip(parse_clock(&t.to))
            .filter(|(a, b)| b > a);
        Some(match k {
            Kind::Punch if t.from.is_empty() != t.to.is_empty() => {
                (false, words::form::ONE_TIME_IS_ENOUGH.to_string())
            }
            Kind::Hourly => {
                let (a, b) = hours?;
                let p = policy?;
                // Only warned of (asked 1405/09/25); zero is no cap.
                let cap = p.hourly_leave_max;
                if cap > Minutes::ZERO && Minutes(b - a) > cap {
                    return Some((true, w::over_cap(span(cap))));
                }
                (
                    false,
                    if b >= p.core_end.0 && p.evening_leave_enabled {
                        w::evening(clock(p.float_end))
                    } else if a <= p.float_start.0 {
                        w::morning(clock(p.float_start))
                    } else {
                        w::MIDDAY.to_string()
                    },
                )
            }
            Kind::Sick | Kind::UnpaidSick => (false, w::SICK_DOCUMENT.to_string()),
            Kind::Women => (false, w::WOMEN.to_string()),
            Kind::Mission => (false, w::MISSION.to_string()),
            Kind::Overtime => {
                if c.status
                    .get()
                    .and_then(Result::ok)
                    .is_some_and(|s| s.can_overtime)
                {
                    (false, w::NONE.to_string())
                } else {
                    (true, w::NO_OVERTIME_ES.to_string())
                }
            }
            _ => return None,
        })
    });
    view! {
        <form class="req-form" on:submit=review novalidate>
            {replace.get_value().map(|r| view! {
                <div class="grp"><p class="row st old-one"><span class="dot pending"></span><span>{words::form::replaces(request_text(&r.was))}</span></p></div>
            })}
            <div class="grp">
                {(!editing).then(|| {
                    let (icon, tone) = first.look();
                    view! {
                        <div class="row kind-head">
                            <span class="st"><Tile d=icon tone=tone size=30/><b>{first.name()}</b></span>
                            <button class="lnk" type="button" on:click=move |_| change.run(kind.get_untracked())>{words::kind::CHANGE}</button>
                        </div>
                    }
                })}
                <div class="row field-row" class:bad=bad(Field::Date)>
                    <label for="req-date">{text::calendar::table::column::DAY}</label>
                    <DateInput id="req-date" value=date placeholder=words::form::DATE_EXAMPLE/>
                    {under(Field::Date)}
                </div>
                {move || if hours.get() {
                    view! {
                        {time("req-from", first_label, from, words::form::ENTRY_EXAMPLE, Field::From)}
                        {time("req-to", last_label, to, words::form::END_EXAMPLE, Field::To)}
                    }.into_any()
                } else {
                    view! {
                        <div class="row field-row" class:bad=bad(Field::Until)>
                            <label for="req-until">{words::form::TO_DATE}</label>
                            <DateInput id="req-until" value=until placeholder=words::form::SAME_DAY/>
                            {under(Field::Until)}
                        </div>
                    }.into_any()
                }}
                <div class="row">
                    <label for="req-note">{words::form::NOTE}</label>
                    <input id="req-note" class="input bare" type="text" autocomplete="off"
                        placeholder=if first == Kind::Mission { text::common::request::TELEWORK_NOTE } else { words::form::OPTIONAL }
                        prop:value=move || note.get() on:input=move |e| note.set(event_target_value(&e))/>
                </div>
                {move || (hours.get()).then(|| view! { <Day kind=kind detail=detail from=from to=to always=punch.get()/> })}
            </div>
            <Show when=move || !hours.get()><Types kind=kind/></Show>
            <Effect kind=kind rested=rested check=check seen=seen leaves=leaves editing=editing/>
            {move || about.get().map(|(warn, t)| view! {
                <p class="under swap" class:warn=warn>{warn.then(|| view! { <Icon d=icons::PROB/> })}{t}</p>
            })}
            <div class="acts send-acts">
                <button class="btn pri" type="submit" disabled=move || blocked.get() || !send::can_open(c)>
                    {if editing { words::form::REVIEW_EDIT } else { words::form::REVIEW }}
                </button>
                {if editing {
                    view! { <button class="btn" type="button" on:click=move |_| back.run(())>{words::form::CANCEL_EDIT}</button> }.into_any()
                } else {
                    view! { <button class="btn" type="button" disabled=move || blocked.get() on:click=enqueue>{words::form::ADD_TO_QUEUE}</button> }.into_any()
                }}
            </div>
            {move || (punch.get() && !blocked.get() && about.with(Option::is_none)).then(|| view! { <p class="under">{words::form::PROMISE}</p> })}
        </form>
    }
}

/// «نوع مرخصی»: which whole-day leave, with what each takes.
#[component]
fn Types(kind: RwSignal<Kind>) -> impl IntoView {
    let c = ctx();
    let types = Memo::new(move |_| {
        let s = c.status.get().and_then(Result::ok);
        let k = kind.get();
        let es = es(s.as_ref());
        offered(s.as_ref(), k.whole_days().then_some(k))
            .into_iter()
            .filter(|k| k.whole_days())
            .map(|k| (k, k.label(es)))
            .collect::<Vec<_>>()
    });
    view! {
        <section>
            <h3 class="cap">{words::form::LEAVE_TYPE}</h3>
            <div class="grp" role="radiogroup" aria-label=words::form::LEAVE_TYPE>
                {move || types.with(Vec::is_empty).then(|| view! { <p class="under in">{words::form::NO_LEAVE_TYPES}</p> })}
                {move || types.get().into_iter().map(|(k, label)| view! {
                    <button class="row row-btn type-row" type="button" role="radio" aria-checked=move || (kind.get() == k).to_string()
                        on:click=move |_| kind.set(k)>
                        <span class="lbl"><span>{label}</span><span class="hint">{k.hint()}</span></span>
                        <Icon d=icons::CHECK/>
                    </button>
                }).collect_view()}
            </div>
        </section>
    }
}

/// The day's hours, with the request's drawn over them (asked 1405/09/09). For a manual entry and exit
/// always; for the rest only on a day that has something to see beside them.
#[component]
fn Day(
    kind: RwSignal<Kind>,
    detail: Memo<Option<DayDetailDto>>,
    from: RwSignal<String>,
    to: RwSignal<String>,
    always: bool,
) -> impl IntoView {
    let c = ctx();
    let asked = Memo::new(move |_| {
        let (a, b) = (parse_clock(&from.get())?, parse_clock(&to.get())?);
        (b > a).then_some((Minutes(a), Minutes(b)))
    });
    let bars = Memo::new(move |_| {
        detail.with(|d| {
            let Some(d) = d else {
                return Vec::new();
            };
            let stay = |a, b, pending| {
                let (start, end) = (clock(a), clock(b));
                if pending {
                    words::timeline::StayPending { start, end }.to_string()
                } else {
                    words::timeline::Stay { start, end }.to_string()
                }
            };
            let (pairs, _) = crate::pages::day::pairs(d);
            let mut bars: Vec<Bar> = pairs
                .into_iter()
                .map(|(a, b, pending)| Bar {
                    from: a,
                    to: b,
                    class: if pending {
                        "presence unapproved"
                    } else {
                        "presence"
                    },
                    tip: stay(a, b, pending),
                })
                .collect();
            bars.extend(d.leaves.iter().filter_map(|l| {
                match l.kind {
                    LeaveKind::Hourly { start, end } if l.status != Approval::Rejected => {
                        Some(Bar {
                            from: start,
                            to: end,
                            class: if l.status == Approval::Pending {
                                "leave unapproved"
                            } else {
                                "leave"
                            },
                            tip: text::day::inputs::HourlyLeave {
                                start: clock(start),
                                end: clock(end),
                            }
                            .to_string(),
                        })
                    }
                    _ => None,
                }
            }));
            bars
        })
    });
    // Drawn again only when the day, or how far it reaches, changes; the asked hours slide by themselves.
    let ends = Memo::new(move |_| {
        reach(
            bars.get()
                .iter()
                .flat_map(|b| [b.from, b.to])
                .chain(asked.get().into_iter().flat_map(|(a, b)| [a, b])),
        )
    });
    let core = Memo::new(move |_| {
        detail
            .with(|d| d.as_ref().map(|d| (d.policy.core_start, d.policy.core_end)))
            .or_else(|| {
                let p = c.status.get().and_then(Result::ok)?.policy?;
                Some((p.core_start, p.core_end))
            })
    });
    let line = Signal::derive(move || {
        asked
            .get()
            .map(|(a, b)| {
                words::timeline::Asked {
                    start: clock(a),
                    end: clock(b),
                }
                .to_string()
            })
            .unwrap_or_default()
    });
    let on = Memo::new(move |_| always || kind.get() == Kind::Punch || !bars.with(Vec::is_empty));
    move || {
        let core = core.get().filter(|_| on.get())?;
        Some(view! {
            <div class="row axis-row" class:lone=bars.with(Vec::is_empty)>
                <Axis bars=bars.get() core=core ends=ends.get() asked=asked.into() label=words::timeline::LABEL.to_string()/>
                {move || (!line.get().is_empty()).then(|| view! { <p class="under swap">{line.get()}</p> })}
            </div>
        })
    }
}

/// What the request does, before it is sent: the day and the balance for hours at work, what it takes of the
/// leave for time away.
#[component]
fn Effect(
    kind: RwSignal<Kind>,
    rested: Signal<(Kind, Typed)>,
    check: Memo<Made>,
    seen: Memo<Seen>,
    leaves: Memo<Option<LeavesDto>>,
    editing: bool,
) -> impl IntoView {
    use words::effect as w;
    // Each row: its name, a status dot, and its value; an old value before it, when there is one.
    type Row = (String, Option<&'static str>, Option<String>, String);
    let rows = Memo::new(move |_| -> Vec<Row> {
        let (k, t) = rested.get();
        if k != kind.get() || check.with(Result::is_err) {
            return Vec::new();
        }
        let day_unit = leaves.with(|l| l.as_ref().map_or(Minutes::hm(9, 0), |l| l.daily_leave));
        let left = leaves.with(|l| l.as_ref().and_then(|l| l.balance).map(|b| b.to_end_of_year));
        match k {
            Kind::Punch | Kind::Mission => {
                let Some((_, v)) = seen.get().filter(|(q, _)| *q == k) else {
                    return Vec::new();
                };
                let mut out = Vec::new();
                match v.days.first().map(|d| d.state) {
                    Some(DayState::Complete { breakdown, counted }) => {
                        let r = counted.unwrap_or(breakdown).result;
                        let dot = if r > Minutes::ZERO {
                            "deficit"
                        } else {
                            "approved"
                        };
                        out.push((w::THIS_DAY.into(), Some(dot), None, result_text(r)));
                    }
                    Some(DayState::Incomplete { reason, .. }) => out.push((
                        w::THIS_DAY.into(),
                        Some("missing"),
                        None,
                        crate::status::reason_text(reason).into(),
                    )),
                    _ => {}
                }
                if let Some(p) = v.periods.iter().find(|p| p.before != p.after) {
                    out.push((
                        w::BALANCE_AFTER.into(),
                        None,
                        Some(balance(p.before)),
                        balance(p.after),
                    ));
                }
                out
            }
            Kind::Hourly => {
                let Some((a, b)) = parse_clock(&t.from).zip(parse_clock(&t.to)) else {
                    return Vec::new();
                };
                let long = Minutes(b - a);
                let mut out = vec![(w::LENGTH.into(), None, None, span(long))];
                if let Some(l) = left.filter(|_| !editing) {
                    out.push((
                        w::LEFT_AFTER.into(),
                        None,
                        None,
                        days_hours(l - long, day_unit),
                    ));
                }
                out
            }
            // An overtime permit changes no figure; the line under the form says so.
            Kind::Overtime => Vec::new(),
            _ => {
                let Some(first) = parse_jalali(&t.date) else {
                    return Vec::new();
                };
                let last = parse_jalali(&t.until).unwrap_or(first);
                let days = domain::DateRange {
                    start: first,
                    end: last,
                }
                .days()
                .count();
                let n = num(days);
                let limits = leaves.with(|l| l.as_ref().and_then(|l| l.limits));
                let (name, value) = match k {
                    Kind::Daily => (
                        w::days_quota(n),
                        left.filter(|_| !editing).map(|l| {
                            w::left(days_hours(l - Minutes(day_unit.0 * days as i32), day_unit))
                        }),
                    ),
                    Kind::Sick => (
                        w::days_free(n),
                        limits.filter(|l| l.year_known && !editing).map(|l| {
                            w::SickLeft {
                                left: num(l.sick_allowed.saturating_sub(l.sick_used + days as u32)),
                                allowed: num(l.sick_allowed),
                            }
                            .to_string()
                        }),
                    ),
                    _ => (w::days_free(n), None),
                };
                vec![(name, None, None, value.unwrap_or_default())]
            }
        }
    });
    // The names decide the rows; a value that changes swaps in its place.
    let names =
        Memo::new(move |_| rows.with(|r| r.iter().map(|r| r.0.clone()).collect::<Vec<_>>()));
    let at = move |i: usize| Memo::new(move |_| rows.with(|r| r.get(i).cloned()));
    let shown = Memo::new(move |_| rows.with(Vec::len));
    view! {
        <Show when=move || { shown.get() > 0 }>
            <div class="grp eff-card" aria-live="polite">
                {move || (0..shown.get()).map(|i| {
                    let r = at(i);
                    view! {
                        <div class="row">
                            <span>{move || names.with(|n| n.get(i).cloned())}</span>
                            {move || r.get().map(|(_, dot, before, value)| view! {
                                <span class=if dot.is_some() { "st swap" } else { "v swap" }>
                                    {dot.map(|d| view! { <span class=format!("dot {d}")></span> })}
                                    {before.map(|b| view! { <bdi class="ltr">{b}</bdi><span class="to-arrow" aria-hidden="true">" ← "</span> })}
                                    {if dot.is_some() { value.into_any() } else { view! { <bdi>{value}</bdi> }.into_any() }}
                                </span>
                            })}
                        </div>
                    }
                }).collect_view()}
            </div>
        </Show>
    }
}

/// The day a queued request is for, in the queue's rows.
pub fn on_day(d: Date) -> String {
    weekday_day(d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_problem_is_said_under_its_field() {
        use words::problem as p;
        assert_eq!(field_of(p::EXIT_BEFORE_ENTRY), Field::To);
        assert_eq!(field_of(p::NO_TIME), Field::From);
        assert_eq!(field_of(p::UNTIL_BEFORE_DATE), Field::Until);
        assert_eq!(field_of(p::FUTURE), Field::Date);
        assert_eq!(field_of(p::UNCHANGED), Field::None);
        // A field still empty isn't scolded until the button is pressed.
        assert!(at_once(p::EXIT_BEFORE_ENTRY) && at_once(p::FUTURE));
        assert!(!at_once(p::NO_TIME) && !at_once(p::START));
    }
}
