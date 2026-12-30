//! The confirm dialog on the screen (the boards ConfirmSend, QuickFill, ReqStates): a card a day, the balance
//! after it, and one button that sends. The same cards then show each request go: a spinner, a tick that
//! draws itself, or what went wrong. Put away while it sends, it goes on behind the pill at the window's foot.

use domain::{Date, Minutes};
use dto::{DayState, ImportCheck, PunchKind, RequestDto, RequestPreviewDto};
use leptos::prelude::*;
use leptos::task::spawn_local;
use text::send as words;

use super::{
    Batch, DayRow, Does, Part, Phase, Plan, Refused, Row, Slot, State, Why, check_text, does,
    ended, is_local, is_withdrawal, phase, plan, rows_of,
};
use crate::api;
use crate::app::{Icon, ctx};
use crate::dialog::{Dialog, Shut};
use crate::fields::{Choice, ClockInput, Select, Switch};
use crate::fold::Unfold;
use crate::format::{balance, clock, num, period_title, result_text, weekday_day};
use crate::icons;
use crate::motion::count_up;
use crate::pages::leaves::Kind;
use crate::status::{reason_text, request_text, whole_day_name};

/// What the preview answered, with the plan it was asked for.
type Preview = Option<(Plan, Result<RequestPreviewDto, dto::ErrorDto>)>;

/// Mounted once for the whole app; shows while `ctx().send` is set.
#[component]
pub fn SendDialog() -> impl IntoView {
    let c = ctx();
    let states = c.send_states;
    // Shared, so `open_in` can tell a finished batch put away from one still sending.
    let busy = c.send_busy;
    // The plan last sent: what «ارسال دوباره» resends from, and what the rows show states of.
    let sent = StoredValue::new(None::<Plan>);

    let gone = move || {
        let all_in = states.with_untracked(|s| phase(s, false) == Phase::AllIn);
        if all_in && let Some(done) = c.send.with_untracked(|b| b.as_ref().and_then(|b| b.done)) {
            // The form may be gone by now, with its callback.
            done.try_run(());
        }
        // A canceled batch from the queue leaves the queue as it was: it empties only when
        // the batch starts sending (below), so nothing queued is lost to a cancel.
        c.send.set(None);
        c.send_away.set(false);
        states.set(Vec::new());
        sent.set_value(None);
    };
    // Still sending: put away instead; the sending goes on.
    let shut = Shut::held(gone, move || {
        let on = busy.get_untracked();
        if on {
            c.send_away.set(true);
        }
        on
    });
    // The pill's ✕ closes a finished batch that is put away.
    Effect::new(move |_| {
        if c.send_shut.get() {
            c.send_shut.set(false);
            gone();
        }
    });
    // A new batch over a finished one put away (`open_in`): its rows start unsent.
    Effect::new(move |first: Option<()>| {
        c.send_gen.track();
        if first.is_some() {
            states.set(Vec::new());
            sent.set_value(None);
        }
    });
    // The dialog hears Escape itself while the focus is in it; here for when a pressed button left the
    // page and took the focus along.
    let _esc = window_event_listener(leptos::ev::keydown, move |e| {
        if e.key() == "Escape"
            && !e.default_prevented()
            && c.send.with_untracked(Option::is_some)
            && !c.send_away.get_untracked()
        {
            shut.close();
        }
    });

    // Sends `p`, or (`again`) only the requests of the last plan that never reached the system.
    let send = move |p: Option<Plan>, again: bool| {
        if busy.get_untracked() {
            return;
        }
        let p = if again { sent.get_value() } else { p };
        let Some(p) = p else {
            return;
        };
        // A queue sent from here is done with: it lives in the dialog from now on.
        if c.send.with(|b| b.as_ref().is_some_and(|b| b.from_queue)) {
            c.queue.set(Vec::new());
        }
        let which: Vec<usize> = if again {
            let s = states.get_untracked();
            (0..p.requests.len())
                .filter(|&i| s.get(i).is_some_and(State::again))
                .collect()
        } else {
            (0..p.requests.len()).collect()
        };
        busy.set(true);
        if again {
            states.update(|s| which.iter().for_each(|&i| s[i] = State::Waiting));
        } else {
            sent.set_value(Some(p.clone()));
            states.set(vec![State::Waiting; p.requests.len()]);
        }
        let what = does(&p.requests);
        spawn_local(async move {
            for i in which {
                let waits = p.after.get(i).copied().flatten();
                if waits.is_some_and(|j| {
                    !matches!(
                        states.try_get_untracked().and_then(|s| s.get(j).cloned()),
                        Some(State::Sent(_))
                    )
                }) {
                    states.try_update(|s| s[i] = State::Skipped);
                    continue;
                }
                states.try_update(|s| s[i] = State::Sending);
                let state = match api::submit(&p.requests[i]).await {
                    Ok(r) => State::Sent(r.id),
                    Err(e) => State::failed(&e),
                };
                states.try_update(|s| s[i] = state);
            }
            busy.try_set(false);
            c.refresh();
            // Finished while put away: a native notification too, if the window isn't in view.
            if c.send_away.try_get_untracked() == Some(true)
                && let Some(s) = states.try_get_untracked()
            {
                let body = if phase(&s, false) == Phase::AllIn {
                    words::done::ALL_WAITING
                } else {
                    words::done::OPEN_APP
                };
                let _ = api::notify_send_done(&ended(&s, what), body).await;
            }
        });
    };
    let send = Callback::new(move |(p, again)| send(p, again));

    move || {
        c.send.get().map(|batch| {
            view! { <Sheet batch=batch shut=shut states=states sent=sent send=send/> }
        })
    }
}

/// What every row reads.
#[derive(Clone, Copy)]
struct RowCtx {
    phase: Memo<Phase>,
    states: RwSignal<Vec<State>>,
    sent: StoredValue<Option<Plan>>,
    preview: RwSignal<Preview>,
    planned: Memo<Result<Plan, (usize, &'static str)>>,
    /// The checks stop «ارسال» (`Batch::strict`): shown red, not as a warning.
    strict: bool,
    what: Does,
}

impl RowCtx {
    fn asking(self) -> bool {
        self.phase.get() == Phase::Ask
    }

    /// The row's requests in the plan sent, with their states.
    fn sent_states(self, r: usize) -> Vec<(Slot, State, RequestDto)> {
        let s = self.states.get();
        self.sent
            .get_value()
            .map(|p| {
                p.of_row(r)
                    .filter_map(|(k, slot)| Some((slot, s.get(k)?.clone(), p.requests[k].clone())))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// What is wrong with the row's request `slot`: `true` when it stops the batch.
    fn wrong(self, r: usize, slot: Slot) -> Option<(bool, &'static str)> {
        if let Err((bad, why)) = self.planned.get() {
            return (bad == r && slot_of(why) == slot).then_some((true, why));
        }
        let (p, v) = self.preview.get()?;
        let v = v.ok()?;
        // A day's two as one mission are checked as one: said under its end.
        let k = p.of_row(r).find_map(|(k, s)| {
            (s == slot || (s == Slot::Mission && slot == Slot::Exit)).then_some(k)
        })?;
        let c = *v.checks.get(k)?;
        let why = check_text(c);
        (c != ImportCheck::Ok && !why.is_empty()).then_some((self.strict, why))
    }

    /// The rows that keep the batch from going (`strict`, or a time that doesn't read).
    fn bad_rows(self) -> Vec<usize> {
        match self.planned.get() {
            Err((r, _)) => vec![r],
            Ok(_) if !self.strict => Vec::new(),
            Ok(p) => match self.preview.get() {
                Some((q, Ok(v))) if q == p => {
                    let mut bad: Vec<usize> = v
                        .checks
                        .iter()
                        .enumerate()
                        .filter(|(_, c)| **c != ImportCheck::Ok)
                        .filter_map(|(k, _)| q.owner.get(k).map(|(r, _)| *r))
                        .collect();
                    bad.dedup();
                    bad
                }
                _ => Vec::new(),
            },
        }
    }

    /// The day's result once the requests are in.
    fn result(self, date: Date) -> Option<DayState> {
        let (_, v) = self.preview.get()?;
        v.ok()?
            .days
            .iter()
            .find(|d| d.date == date)
            .map(|d| d.state)
    }
}

/// The field a time's problem is about.
fn slot_of(why: &str) -> Slot {
    if why == text::requests::problem::ENTRY || why == words::problem::MISSION_START {
        Slot::Entry
    } else {
        Slot::Exit
    }
}

#[component]
fn Sheet(
    batch: Batch,
    shut: Shut,
    states: RwSignal<Vec<State>>,
    sent: StoredValue<Option<Plan>>,
    send: Callback<(Option<Plan>, bool)>,
) -> impl IntoView {
    let c = ctx();
    let busy = c.send_busy;
    let base_url = match c.status.get_untracked() {
        Some(Ok(s)) => s.base_url,
        _ => String::new(),
    };
    // Which days may go as a mission, and where the switch starts (the calendar's settings).
    let (can_mission, remote_days, remote_dates, mission_first) = match c.status.get_untracked() {
        Some(Ok(s)) => (
            s.can_mission,
            s.remote_weekdays,
            s.remote_dates,
            s.remote_as_mission,
        ),
        _ => (false, Vec::new(), Vec::new(), false),
    };
    let mission = RwSignal::new(mission_first);
    let remote = move |d: Date| {
        can_mission && (remote_days.contains(&d.weekday()) || remote_dates.contains(&d))
    };
    let rows = StoredValue::new(rows_of(&batch, remote, mission));
    let missions = rows.with_value(|r| {
        r.iter()
            .filter(|x| matches!(x, Row::Day(d) if d.can_be_mission()))
            .count()
    });
    let planned = Memo::new(move |_| rows.with_value(|r| plan(r)));
    let strict = batch.strict;
    let what = does(&batch.requests);
    let refused = batch.refused;
    let phase = Memo::new(move |_| {
        if refused.is_some() {
            Phase::Refused
        } else {
            states.with(|s| phase(s, busy.get()))
        }
    });

    // The preview of what the rows would do, with the plan it was made for.
    let preview = RwSignal::new(None);
    let generation = StoredValue::new(0u32);
    Effect::new(move |_| {
        // Again after a sync too: what the system has may have changed meanwhile.
        c.epoch.track();
        let Ok(p) = planned.get() else {
            return;
        };
        if refused.is_some() || !states.with_untracked(Vec::is_empty) {
            return;
        }
        generation.update_value(|g| *g += 1);
        let mine = generation.get_value();
        spawn_local(async move {
            let r = api::preview_requests(&p.requests, strict).await;
            if generation.try_get_value() == Some(mine) {
                preview.try_set(Some((p, r)));
            }
        });
    });
    let x = RowCtx {
        phase,
        states,
        sent,
        preview,
        planned,
        strict,
        what,
    };

    let total = Memo::new(move |_| planned.get().map_or(0, |p| p.requests.len()));
    // A day taken out can leave nothing to send.
    let shown_total = Memo::new(move |was: Option<&usize>| match planned.get() {
        Ok(p) => p.requests.len(),
        Err(_) => was.copied().unwrap_or(batch.requests.len()),
    });
    let own_title = batch.title.clone();
    let title = Signal::derive(move || match phase.get() {
        Phase::Refused => String::from(match refused {
            Some(Refused::Withdraw) => words::refused::WITHDRAW_TITLE,
            _ => words::refused::SUBMIT_TITLE,
        }),
        Phase::Ask if !own_title.is_empty() => own_title.clone(),
        Phase::Ask => match what {
            Does::Edit => text::requests::form::EDIT_TITLE.into(),
            Does::Withdraw => words::title::withdraw(num(shown_total.get())),
            Does::File => send_text(shown_total.get()),
        },
        Phase::Sending => {
            let (done, n) = states.with(|s| progress(s));
            words::button::Sending {
                n: num((done + 1).min(n)),
                total: num(n),
            }
            .to_string()
        }
        _ => states.with(|s| ended(s, what)),
    });

    // The checks of the rows as they are now haven't come back yet.
    let checking = Memo::new(move |_| {
        planned
            .get()
            .is_ok_and(|p| preview.with(|v| !matches!(v, Some((q, _)) if *q == p)))
    });
    let bad = Memo::new(move |_| x.bad_rows());
    // The rows couldn't be checked at all.
    let unchecked = Memo::new(move |_| {
        let p = planned.get().ok().filter(|_| strict)?;
        preview.with(|v| match v {
            Some((q, Err(e))) if *q == p => Some(api::error_text(e)),
            _ => None,
        })
    });
    let ready = Memo::new(move |_| {
        total.get() > 0
            && bad.with(Vec::is_empty)
            && unchecked.with(Option::is_none)
            && !(strict && checking.get())
    });
    let again = Memo::new(move |_| states.with(|s| s.iter().filter(|s| s.again()).count()));

    let cards = rows.with_value(|all| {
        let only = all.len() == 1;
        all.iter()
            .cloned()
            .enumerate()
            .map(|(r, row)| match row {
                Row::Day(d) => day_card(r, d, x),
                Row::Fixed {
                    reqs,
                    after,
                    removed,
                } => fixed_card(r, reqs, after, removed, only, batch.was.clone(), x),
            })
            .collect_view()
    });

    let local = is_local(&base_url);
    let server = StoredValue::new(base_url);
    let banner = move || {
        (phase.get() == Phase::Ask).then(|| {
            view! {
                <div class=if local { "srv-b test" } else { "srv-b real" }>
                    <span class="dot" aria-hidden="true"></span>
                    <span class="two" title=server.get_value()>
                        <b>{if local { words::server::TEST } else { words::server::SYSTEM }}</b>
                        {if local {
                            view! { <span class="sub">{words::server::TEST_NOTE}</span> }.into_any()
                        } else {
                            view! { <span class="sub"><bdi class="ltr">{server.get_value()}</bdi></span> }.into_any()
                        }}
                    </span>
                </div>
            }
        })
    };
    let bar = move || {
        (phase.get() == Phase::Sending).then(|| {
            let part = move || {
                let (done, n) = states.with(|s| progress(s));
                done as f64 / n.max(1) as f64 * 100.0
            };
            view! {
                <div class="tube" role="progressbar" aria-label=words::button::PROGRESS aria-valuemin="0"
                    aria-valuemax=move || states.with(Vec::len).to_string()
                    aria-valuenow=move || states.with(|s| progress(s).0).to_string()>
                    <span style=move || format!("width: {:.1}%", part())></span>
                </div>
            }
        })
    };
    let warning = StoredValue::new(batch.warning.clone());
    // Over the cards: why nothing goes, or went.
    let above = move || match phase.get() {
        Phase::Refused => Some(note(String::from(match refused {
            Some(Refused::Withdraw) => words::refused::WITHDRAW,
            _ => words::refused::SUBMIT,
        }))),
        Phase::Offline => Some(note(words::done::OFFLINE_NOTE.into())),
        Phase::Ask => warning.get_value().map(note),
        _ => None,
    };
    let as_mission = (missions > 0).then_some({
        move || {
            (phase.get() == Phase::Ask).then(|| view! {
                <div class="grp">
                    <div class="row sw-row">
                        <span class="lbl"><span>{words::remote::AS_MISSION}</span>
                            <span class="hint">{move || if !mission.get() {
                                words::remote::OFF.to_string()
                            } else if missions == 1 {
                                words::remote::ONE_DAY.to_string()
                            } else {
                                words::remote::days(num(missions))
                            }}</span></span>
                        <Switch on=Signal::derive(move || mission.get()) label=words::remote::AS_MISSION
                            set=Callback::new(move |on| mission.set(on))/>
                    </div>
                </div>
            })
        }
    });
    // Under them: what is left to put right.
    let below = move || match phase.get() {
        Phase::Ask => unchecked.get().map(note).or_else(|| {
            (strict && !bad.with(Vec::is_empty)).then(|| note(words::warning::FIX_RED.into()))
        }),
        Phase::Unclear => {
            let p = sent.get_value()?;
            let k = states.with(|s| {
                s.iter()
                    .position(|s| matches!(s, State::Failed(Why::Unclear, _)))
            })?;
            Some(note(words::warning::unclear(request_text(&p.requests[k]))))
        }
        Phase::Partly => sent
            .get_value()
            .and_then(|p| half_done(&p, &states.get()))
            .map(note),
        _ => None,
    };
    let left_out = StoredValue::new(batch.left_out.clone());
    let kept = move || {
        (phase.get() == Phase::Ask && left_out.with_value(|l| !l.is_empty())).then(|| {
            let open = RwSignal::new(false);
            view! {
                <div class="grp day-fold" class:open=move || open.get()>
                    <button class="row row-btn" type="button" aria-expanded=move || open.get().to_string()
                        on:click=move |_| open.update(|o| *o = !*o)>
                        <span>{words::section::left_out(num(left_out.with_value(Vec::len)))}</span><Icon d=icons::NEXT/>
                    </button>
                    <Unfold open=open>
                        {left_out.get_value().into_iter().map(|l| view! { <p class="row"><span class="sub">{l}</span></p> }).collect_view()}
                    </Unfold>
                </div>
            }
        })
    };
    let under = move || match phase.get() {
        Phase::Ask if what != Does::Withdraw && ready.get() => Some(words::intro::PROMISE),
        Phase::Sending => Some(words::button::BACKGROUND_NOTE),
        Phase::AllIn if what != Does::Withdraw => Some(words::done::WAITING),
        Phase::Partly if again.get() > 0 => Some(words::button::RESEND_NOTE),
        _ => None,
    };

    let navigate = StoredValue::new(leptos_router::hooks::use_navigate());
    let see = move |_| {
        shut.then(move || {
            navigate.with_value(|go| {
                crate::pages::requests::show(c, go, crate::pages::requests::Show::List);
            });
        });
    };
    let close = move |_| shut.close();
    let foot = move || {
        match phase.get() {
        Phase::Ask => view! {
            <button class="btn pri grow" class:bad=what == Does::Withdraw type="button" disabled=move || !ready.get()
                on:click=move |_| if ready.get_untracked() { send.run((planned.get_untracked().ok(), false)) }>
                {move || if strict && checking.get() && planned.with(Result::is_ok) {
                    view! { <span class="spin light" aria-hidden="true"></span>{words::button::CHECKING} }.into_any()
                } else {
                    match what {
                        Does::Withdraw => words::button::WITHDRAW.into_any(),
                        Does::Edit => text::requests::form::SEND_EDIT.into_any(),
                        Does::File => send_text(shown_total.get()).into_any(),
                    }
                }}
            </button>
            {move || if strict && !bad.with(Vec::is_empty) {
                let many = bad.with(Vec::len) > 1;
                view! {
                    <button class="btn swap" type="button" on:click=move |_| {
                        let bad = bad.get_untracked();
                        rows.with_value(|r| bad.iter().filter_map(|i| r.get(*i)).for_each(|r| r.removed().set(true)));
                    }>{if many { words::row::LEAVE_OUT_ALL } else { words::row::LEAVE_OUT }}</button>
                }.into_any()
            } else {
                view! { <button class="btn" type="button" on:click=close>{text::calendar::menu::CANCEL}</button> }.into_any()
            }}
        }
        .into_any(),
        Phase::Refused => view! {
            <button class="btn pri grow" type="button" on:click=close>{text::day::noted::GOT_IT}</button>
        }
        .into_any(),
        Phase::Sending => view! {
            <button class="btn grow" type="button" on:click=move |_| c.send_away.set(true)>{words::button::BACKGROUND}</button>
        }
        .into_any(),
        Phase::AllIn => view! {
            <button class="btn pri grow" type="button" on:click=close>{words::done::FINISH}</button>
            <button class="btn" type="button" on:click=see>{words::button::SEE_REQUESTS}</button>
        }
        .into_any(),
        Phase::Partly | Phase::Unclear | Phase::Offline => {
            let resend = move |main: bool| view! {
                <button class="btn" class:pri=main class:grow=main type="button" on:click=move |_| send.run((None, true))>
                    {move || if phase.get() == Phase::Offline { words::button::RESEND.to_string() } else { words::button::resend_n(num(again.get())) }}
                </button>
            };
            let look = phase.get_untracked() == Phase::Unclear || again.get_untracked() == 0;
            view! {
                {look.then(|| view! { <button class="btn pri grow" type="button" on:click=see>{words::button::SEE_REQUESTS}</button> })}
                {(again.get_untracked() > 0).then(|| resend(!look))}
                <button class="btn" type="button" on:click=close>{text::day::CLOSE}</button>
            }
            .into_any()
        }
    }
    };
    // The button pressed is gone with its phase; the focus goes back to the sheet, not to the page.
    Effect::new(move |was: Option<Phase>| {
        let now = phase.get();
        if was.is_some_and(|w| w != now)
            && let Ok(Some(el)) = document().query_selector(".modal.send-d")
        {
            use wasm_bindgen::JsCast;
            let _ = el.unchecked_into::<web_sys::HtmlElement>().focus();
        }
        now
    });
    view! {
        <Dialog title=title shut=shut class="send-d" away=c.send_away foot=Box::new(move || foot.into_any())>
            {banner}
            {bar}
            {above}
            {as_mission}
            <div class="sd-days" class:checking=move || checking.get() && x.asking()>{cards}</div>
            {below}
            {move || matches!(phase.get(), Phase::Ask | Phase::AllIn).then(|| view! { <Balance preview=preview what=what/> })}
            {kept}
            {move || under().map(|t| view! { <p class="under swap">{t}</p> })}
        </Dialog>
    }
}

/// «ارسال ۲ درخواست»; every row left out, only «ارسال درخواست».
fn send_text(n: usize) -> String {
    match n {
        0 => text::requests::form::TITLE.into(),
        n => words::button::send_n(num(n)),
    }
}

/// How many are done, of how many.
pub(super) fn progress(s: &[State]) -> (usize, usize) {
    let done = s
        .iter()
        .filter(|x| !matches!(x, State::Waiting | State::Sending))
        .count();
    (done, s.len())
}

/// A card with a warning's mark.
fn note(t: String) -> AnyView {
    view! { <p class="grp sd-note" role="status"><Icon d=icons::PROB/><span>{t}</span></p> }
        .into_any()
}

/// A day whose entry went and exit didn't, or the other way: it is still not whole.
fn half_done(p: &Plan, s: &[State]) -> Option<String> {
    let at = |date: Date, kind: PunchKind| {
        p.requests.iter().position(
            |r| matches!(r, RequestDto::ManualPunch { date: d, kind: k, .. } if *d == date && *k == kind),
        )
    };
    let went = |i: usize| matches!(s.get(i), Some(State::Sent(_)));
    p.requests.iter().find_map(|r| {
        let RequestDto::ManualPunch { date, .. } = r else {
            return None;
        };
        let (a, b) = (at(*date, PunchKind::In)?, at(*date, PunchKind::Out)?);
        let day = weekday_day(*date);
        match (went(a), went(b)) {
            (true, false) => Some(words::done::no_exit(day)),
            (false, true) => Some(words::done::no_entry(day)),
            _ => None,
        }
    })
}

/// A request in two parts: its name, and its hours or days.
fn parts(r: &RequestDto) -> (String, String) {
    use text::requests::timeline::Stay;
    let hours = |a: Minutes, b: Minutes| {
        Stay {
            start: clock(a),
            end: clock(b),
        }
        .to_string()
    };
    let punch = |k: PunchKind| {
        String::from(if k == PunchKind::In {
            words::row::MANUAL_ENTRY
        } else {
            words::row::MANUAL_EXIT
        })
    };
    let whole = |k: dto::LeaveKind, date: Date, until: Option<Date>| {
        let days = until.map_or(1, |u| {
            domain::DateRange {
                start: date,
                end: u,
            }
            .days()
            .count()
        });
        let name = if k == dto::LeaveKind::Daily {
            text::requests::kind::DAILY_LEAVE
        } else {
            whole_day_name(Some(k))
        };
        (name.to_string(), text::common::duration::days(num(days)))
    };
    use dto::LeaveKind as K;
    match r {
        RequestDto::ManualPunch { at, kind, .. } => (punch(*kind), clock(*at)),
        RequestDto::HourlyLeave { start, end, .. } => {
            (Kind::Hourly.name().into(), hours(*start, *end))
        }
        RequestDto::OvertimePermit { start, end, .. } => {
            (Kind::Overtime.name().into(), hours(*start, *end))
        }
        RequestDto::Mission { start, end, .. } => {
            (Kind::Mission.name().into(), hours(*start, *end))
        }
        RequestDto::DailyLeave { date, until, .. } => whole(K::Daily, *date, *until),
        RequestDto::SickLeave { date, until, .. } => whole(K::Sick, *date, *until),
        RequestDto::WomenLeave { date, until, .. } => whole(K::Women, *date, *until),
        RequestDto::UnpaidLeave {
            date, until, sick, ..
        } => {
            let (name, days) = whole(K::Unpaid, *date, *until);
            let name = if *sick {
                Kind::UnpaidSick
                    .label(crate::pages::leaves::es(None))
                    .to_string()
            } else {
                name
            };
            (name, days)
        }
        RequestDto::WithdrawPunch { at, kind, .. } => {
            (words::row::withdraw_name(punch(*kind)), clock(*at))
        }
        RequestDto::WithdrawMission { start, end, .. } => (
            words::row::withdraw_name(Kind::Mission.name()),
            hours(*start, *end),
        ),
        RequestDto::WithdrawLeave { id, .. } => (
            words::row::withdraw_name(text::calendar::cell::LEAVE),
            words::result::sheet(crate::format::fa(id.split('@').next().unwrap_or(id))),
        ),
        RequestDto::Edit { new, .. } => parts(new),
        RequestDto::Unknown => (text::common::request::UNKNOWN.into(), String::new()),
    }
}

/// The day a request is for, or its days.
fn when(r: &RequestDto) -> String {
    let (date, until) = dates(r);
    match (date, until) {
        (Some(d), Some(u)) if u != d => text::common::date::Range {
            from: weekday_day(d),
            until: weekday_day(u),
        }
        .to_string(),
        (Some(d), _) => weekday_day(d),
        _ => String::new(),
    }
}

fn dates(r: &RequestDto) -> (Option<Date>, Option<Date>) {
    match r {
        RequestDto::ManualPunch { date, .. }
        | RequestDto::HourlyLeave { date, .. }
        | RequestDto::OvertimePermit { date, .. }
        | RequestDto::Mission { date, .. }
        | RequestDto::WithdrawPunch { date, .. }
        | RequestDto::WithdrawMission { date, .. } => (Some(*date), None),
        RequestDto::DailyLeave { date, until, .. }
        | RequestDto::SickLeave { date, until, .. }
        | RequestDto::WomenLeave { date, until, .. }
        | RequestDto::UnpaidLeave { date, until, .. }
        | RequestDto::WithdrawLeave { date, until, .. } => (Some(*date), *until),
        RequestDto::Edit { new, .. } => dates(new),
        RequestDto::Unknown => (None, None),
    }
}

fn note_of(r: &RequestDto) -> String {
    match r {
        RequestDto::ManualPunch { note, .. }
        | RequestDto::HourlyLeave { note, .. }
        | RequestDto::DailyLeave { note, .. }
        | RequestDto::SickLeave { note, .. }
        | RequestDto::WomenLeave { note, .. }
        | RequestDto::UnpaidLeave { note, .. }
        | RequestDto::Mission { note, .. }
        | RequestDto::OvertimePermit { note, .. } => note.clone(),
        RequestDto::Edit { new, .. } => note_of(new),
        _ => String::new(),
    }
}

/// A request once it is on its way: its mark, name and hours, and what became of it.
fn line(name: String, value: String, s: State, withdraws: bool) -> AnyView {
    use words::result as w;
    let (class, mark, said) = match &s {
        State::Waiting => ("wait", icons::WAIT, w::READY),
        State::Sending => ("busy", "", w::SENDING),
        State::Sent(_) if withdraws => ("ok", icons::CHECK, w::WITHDRAWN),
        State::Sent(_) => ("ok", icons::CHECK, w::FILED),
        State::Skipped | State::Failed(Why::Offline, _) => ("wait", icons::WAIT, w::NOT_SENT),
        State::Failed(Why::Unclear, _) => ("unk", icons::PROB, w::UNKNOWN),
        State::Failed(..) if withdraws => ("bad", icons::X, w::NOT_WITHDRAWN),
        State::Failed(..) => ("bad", icons::X, w::NOT_FILED),
    };
    let tip = match &s {
        State::Sent(id) if !withdraws => Some(w::sheet(crate::format::fa(id))),
        _ => None,
    };
    let why = match s {
        State::Failed(Why::Server | Why::Refused, text) => Some(text),
        _ => None,
    };
    view! {
        <div class=format!("row sd-line {class}") title=tip>
            <span class="sd-mark" aria-hidden="true">
                {if mark.is_empty() {
                    view! { <span class="spin"></span> }.into_any()
                } else {
                    view! { <Icon d=mark/> }.into_any()
                }}
            </span>
            <span class="sd-name">{name}</span>
            <b>{value}</b>
            <span class="sub sd-said">{said}</span>
            {why.map(|t| view! { <span class="sub sd-why">{t}</span> })}
        </div>
    }
    .into_any()
}

/// The row's requests as they go. A line is made again only when its own state changes.
fn sent_lines(r: usize, x: RowCtx, was: Option<RequestDto>) -> impl IntoView {
    let n = Memo::new(move |_| x.sent_states(r).len());
    move || {
        (0..n.get())
            .map(|k| {
                let mine = Memo::new(move |_| x.sent_states(r).get(k).cloned());
                let was = was.clone();
                move || {
                    mine.get().map(|(_, s, req)| {
                        let withdraws = is_withdrawal(&req);
                        let (name, value) = parts(was.as_ref().unwrap_or(&req));
                        line(name, value, s, withdraws)
                    })
                }
            })
            .collect_view()
    }
}

/// «پس از ارسال»: the day's result once the row is in.
fn after_row(date: Date, x: RowCtx) -> impl IntoView {
    move || {
        let (dot, said, core) = match x.result(date)? {
            DayState::Complete { breakdown: b, .. } => (
                if b.result > Minutes::ZERO {
                    "deficit"
                } else {
                    "approved"
                },
                result_text(b.result),
                b.late > Minutes::ZERO || b.early > Minutes::ZERO,
            ),
            DayState::DailyLeave => ("leave", text::requests::kind::DAILY_LEAVE.into(), false),
            DayState::Incomplete { reason, .. } => (
                "missing",
                words::after::incomplete(reason_text(reason)),
                false,
            ),
            _ => return None,
        };
        Some(view! {
            <div class="row sd-after">
                <span class="lbl"><span>{if x.what == Does::Withdraw { words::after::WITHDRAW } else { words::after::SEND }}</span>
                    {core.then(|| view! { <span class="hint">{words::after::CORE_DOUBLE}</span> })}</span>
                <span class="st swap"><span class=format!("dot {dot}")></span>{said}</span>
            </div>
        })
    }
}

/// What is wrong with a request, under its field.
fn wrong_under(w: Memo<Option<(bool, &'static str)>>) -> impl IntoView {
    move || {
        w.get().map(|(stops, t)| {
            view! { <p class="field-err" class:warn=!stops role="alert"><Icon d=icons::PROB/>{t}</p> }
        })
    }
}

/// The card's head: the day, a word on it, and what else can be done with it.
fn head(
    day: String,
    hint: Option<String>,
    removed: RwSignal<bool>,
    tools: AnyView,
    x: RowCtx,
) -> impl IntoView {
    view! {
        <div class="row sd-head">
            <b>{day}</b>
            {move || if !x.asking() {
                ().into_any()
            } else if removed.get() {
                view! { <span class="sub swap">{words::row::LEFT_OUT}</span> }.into_any()
            } else {
                hint.clone().map(|h| view! { <span class="sub">{h}</span> }).into_any()
            }}
            <Show when=move || x.asking() && removed.get()>
                <button class="btn sm swap" type="button" on:click=move |_| removed.set(false)>{words::row::PUT_BACK}</button>
            </Show>
            <span class="sd-tools" class:hidden=move || !x.asking() || removed.get()>{tools}</span>
        </div>
    }
}

/// A day's manual entry and exit: its times can be changed, it can go as a daily leave, or be left out.
fn day_card(r: usize, d: DayRow, x: RowCtx) -> AnyView {
    let (removed, leave, mission) = (d.removed, d.leave, d.mission);
    let (can_leave, can_mission) = (d.can_be_leave(), d.can_be_mission());
    let date = d.date;
    let name = weekday_day(date);
    let as_leave = Memo::new(move |_| can_leave && leave.get());
    let as_mission = Memo::new(move |_| can_mission && mission.get() && !leave.get());
    let field = move |part: Part, kind: PunchKind| {
        let (id, slot) = match kind {
            PunchKind::In => (format!("send-{r}-in"), Slot::Entry),
            PunchKind::Out => (format!("send-{r}-out"), Slot::Exit),
        };
        let label = move || match (as_mission.get(), kind) {
            (true, PunchKind::In) => text::requests::form::MISSION_START,
            (true, PunchKind::Out) => text::requests::form::MISSION_END,
            (_, PunchKind::In) => words::row::MANUAL_ENTRY,
            (_, PunchKind::Out) => words::row::MANUAL_EXIT,
        };
        let wrong = Memo::new(move |_| x.wrong(r, slot));
        view! {
            <div class="row field-row" class:bad=move || wrong.get().is_some_and(|w| w.0)>
                <label class="lbl" for=id.clone()><span>{label}</span>
                    {part.replaces.map(|was| view! { <span class="hint">{words::row::replaces(clock(was))}</span> })}</label>
                <ClockInput id=id value=part.text placeholder=text::requests::form::ENTRY_EXAMPLE/>
                {wrong_under(wrong)}
            </div>
        }
    };
    let options = Signal::derive(move || {
        let mut all = Vec::new();
        if can_leave {
            all.push(if leave.get() {
                Choice::new("punches", words::row::AS_PUNCHES)
            } else {
                Choice::new("leave", words::row::AS_LEAVE)
            });
        }
        all.push(Choice::new("out", words::row::LEAVE_OUT));
        all
    });
    let tools = view! {
        <Select id=format!("send-{r}-more") label=words::row::more(name.clone()) options=options
            value=Signal::stored(String::new()) menu=text::common::request::UNKNOWN icon=icons::MORE
            on_change=Callback::new(move |v: String| match v.as_str() {
                "out" => removed.set(true),
                v => leave.set(v == "leave"),
            })/>
    }
    .into_any();
    let (entry, exit, note) = (d.entry, d.exit, StoredValue::new(d.note));
    view! {
        <div class="grp sd-day" class:out=move || removed.get() style=format!("--i: {}", r.min(12))>
            {head(name, d.hint, removed, tools, x)}
            <Unfold open=Signal::derive(move || !removed.get())>
                {move || if x.asking() {
                    view! {
                        {move || if as_leave.get() {
                            let wrong = Memo::new(move |_| x.wrong(r, Slot::Leave));
                            view! {
                                <div class="row field-row fold-row"><span>{text::requests::kind::DAILY_LEAVE}</span><span class="sub">{words::row::COSTS_A_DAY}</span>{wrong_under(wrong)}</div>
                            }.into_any()
                        } else {
                            view! { {entry.map(|p| field(p, PunchKind::In))}{exit.map(|p| field(p, PunchKind::Out))} }.into_any()
                        }}
                        {note.with_value(|n| (!n.is_empty()).then(|| view! {
                            <div class="row"><span>{text::requests::form::NOTE}</span><span class="sub sd-text">{n.clone()}</span></div>
                        }))}
                        {after_row(date, x)}
                    }.into_any()
                } else {
                    sent_lines(r, x, None).into_any()
                }}
            </Unfold>
        </div>
    }
    .into_any()
}

/// Requests as given: a leave, a mission, a withdrawal, or an edit's two. They are only looked at; with
/// others beside them, they can be left out.
fn fixed_card(
    r: usize,
    reqs: Vec<RequestDto>,
    after: Vec<Option<usize>>,
    removed: RwSignal<bool>,
    only: bool,
    was: Option<RequestDto>,
    x: RowCtx,
) -> AnyView {
    let first = was.clone().or_else(|| reqs.first().cloned());
    let day = first.as_ref().map(when).unwrap_or_default();
    let date = first.as_ref().and_then(|r| dates(r).0);
    let tools = if only {
        ().into_any()
    } else {
        view! {
            <Select id=format!("send-{r}-more") label=words::row::more(day.clone())
                options=Signal::stored(vec![Choice::new("out", words::row::LEAVE_OUT)])
                value=Signal::stored(String::new()) menu=text::common::request::UNKNOWN icon=icons::MORE
                on_change=Callback::new(move |_: String| removed.set(true))/>
        }
        .into_any()
    };
    let lines = StoredValue::new((reqs, after, was.clone()));
    let rows = move || {
        lines.with_value(|(reqs, after, was)| {
            reqs.iter()
                .enumerate()
                .map(|(k, req)| {
                    let (name, value) = parts(was.as_ref().unwrap_or(req));
                    let hint = match req {
                        RequestDto::Edit { old, .. } => Some(old_text(old)),
                        _ if after.get(k).copied().flatten().is_some() => {
                            Some(words::row::AFTER_NEW.to_string())
                        }
                        _ => None,
                    };
                    let note = note_of(req);
                    let wrong = Memo::new(move |_| x.wrong(r, Slot::Fixed(k)));
                    view! {
                        <div class="row field-row plain" class:bad=move || wrong.get().is_some_and(|w| w.0)>
                            <span class="lbl"><span>{name}</span>{hint.map(|h| view! { <span class="hint">{h}</span> })}</span>
                            <b>{value}</b>
                            {wrong_under(wrong)}
                        </div>
                        {(!note.is_empty()).then(|| view! {
                            <div class="row"><span>{text::requests::form::NOTE}</span><span class="sub sd-text">{note}</span></div>
                        })}
                    }
                })
                .collect_view()
        })
    };
    view! {
        <div class="grp sd-day" class:out=move || removed.get() style=format!("--i: {}", r.min(12))>
            {head(day, None, removed, tools, x)}
            <Unfold open=Signal::derive(move || !removed.get())>
                {move || match x.phase.get() {
                    Phase::Refused => rows().into_any(),
                    Phase::Ask => view! { {rows()}{date.map(|d| after_row(d, x))} }.into_any(),
                    _ => sent_lines(r, x, was.clone()).into_any(),
                }}
            </Unfold>
        </div>
    }
    .into_any()
}

/// «به جای …»: the request an edit stands in for, by what the edit knows of it.
fn old_text(old: &dto::WithdrawalDto) -> String {
    use text::requests::form::replaces;
    match old {
        dto::WithdrawalDto::Punch { at, kind, .. } => {
            let (name, at) = parts(&RequestDto::ManualPunch {
                date: Date::from_jalali(1405, 1, 1).expect("valid"),
                at: *at,
                kind: *kind,
                note: String::new(),
            });
            replaces(format!("{name} {at}"))
        }
        dto::WithdrawalDto::Mission { start, end, .. } => replaces(
            text::requests::timeline::Stay {
                start: clock(*start),
                end: clock(*end),
            }
            .to_string(),
        ),
        dto::WithdrawalDto::Leave { id, date } => replaces(format!(
            "{} · {}",
            weekday_day(*date),
            words::result::sheet(crate::format::fa(id.split('@').next().unwrap_or(id)))
        )),
        dto::WithdrawalDto::Unknown => replaces(text::common::request::PREVIOUS),
    }
}

/// The balance of each period the requests touch, now and after them.
#[component]
fn Balance(preview: RwSignal<Preview>, what: Does) -> impl IntoView {
    let periods = Memo::new(move |was: Option<&Vec<dto::PreviewPeriodDto>>| {
        preview.with(|p| match p {
            Some((_, Ok(v))) => v
                .periods
                .iter()
                .filter(|p| p.before != p.after)
                .cloned()
                .collect(),
            _ => was.cloned().unwrap_or_default(),
        })
    });
    move || {
        let all = periods.get();
        (!all.is_empty()).then(|| {
            view! {
                <div class="grp">
                    {all.into_iter().map(|p| {
                        let short = p.after > Minutes::ZERO;
                        view! {
                            <div class="row sd-bal">
                                <span class="two"><span>{words::balance::title(period_title(p.month, p.range))}</span>
                                    <span class="sub">{if what == Does::Withdraw { words::balance::WITHDRAW } else { words::balance::APPROVAL }}</span></span>
                                <span class="sd-was"><bdi class="ltr">{balance(p.before)}</bdi></span>
                                <Icon d=icons::NEXT/>
                                <b class="sd-now" class:short=short><bdi class="ltr">{count_up(p.after, balance, true)}</bdi></b>
                            </div>
                        }
                    }).collect_view()}
                </div>
            }
        })
    }
}
