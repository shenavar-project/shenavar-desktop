//! The arrival and departure the user notes for a day, up to today (a device punch reaches the
//! system a day late, and a remote or missed day can be filled in here). Kept on this machine
//! only; the day counts them until the system has a punch for it.

use domain::{Date, Minutes};
use dto::PunchKind;
use leptos::prelude::*;
use leptos::task::spawn_local;
use text::noted as words;

use crate::api;
use crate::app::ctx;
use crate::dialog::{Dialog, Shut};
use crate::format::{self, clock};
use crate::motion::Swap;
use crate::wheel::Wheel;

/// `"08:47"` (Latin or Persian digits) → minutes since midnight.
pub fn parse_clock(s: &str) -> Option<i32> {
    let s = crate::format::latin(s.trim());
    let (h, m) = s.split_once(':')?;
    let (h, m): (i32, i32) = (h.parse().ok()?, m.parse().ok()?);
    ((0..24).contains(&h) && (0..60).contains(&m)).then_some(h * 60 + m)
}

/// What's wrong with the typed times, in Persian; the app checks the same.
/// `now`: today's clock time (a departure can't be later); `None` for a past day.
pub fn check(
    arrival: &str,
    departure: &str,
    now: Option<Minutes>,
) -> Result<(i32, Option<i32>), &'static str> {
    let a = parse_clock(arrival).ok_or(words::ENTRY_EXAMPLE)?;
    if departure.trim().is_empty() {
        return Ok((a, None));
    }
    let d = parse_clock(departure).ok_or(text::requests::problem::EXIT)?;
    if d <= a {
        return Err(text::requests::problem::EXIT_BEFORE_ENTRY);
    }
    if now.is_some_and(|n| d > n.0) {
        return Err(words::EXIT_LATER);
    }
    Ok((a, Some(d)))
}

fn hhmm(m: Option<Minutes>) -> String {
    m.map(|m| format!("{:02}:{:02}", m.0 / 60, m.0 % 60))
        .unwrap_or_default()
}

/// Rows of a `.grp`: the noted times with change/forget, or a form to note them.
#[component]
pub fn NotedTimes(
    date: Date,
    arrival: Option<Minutes>,
    departure: Option<Minutes>,
    /// A system punch already covers this side; shown read-only.
    #[prop(default = None)]
    arrival_locked: Option<Minutes>,
    /// A system punch already covers this side; shown read-only.
    #[prop(default = None)]
    departure_locked: Option<Minutes>,
    /// Today's clock time; `None` for a past day.
    now: Option<Minutes>,
    /// The form's caption.
    label: &'static str,
) -> impl IntoView {
    let c = ctx();
    let saved_in = RwSignal::new(arrival);
    let saved_out = RwSignal::new(departure);
    let has_in = arrival_locked.is_some() || arrival.is_some();
    let has_out = departure_locked.is_some() || departure.is_some();
    // Open the form when one editable side is still missing.
    let editing = RwSignal::new(
        !(has_in && has_out) && (arrival_locked.is_none() || departure_locked.is_none()),
    );
    let typed_in = RwSignal::new(hhmm(arrival_locked.or(arrival)));
    let typed_out = RwSignal::new(hhmm(departure_locked.or(departure)));
    let error = RwSignal::new(None::<String>);
    let save = move |times: Option<(i32, Option<i32>)>| {
        spawn_local(async move {
            let (a, d) = times.map_or((None, None), |(a, d)| (Some(a), d));
            match api::note(date, a, d).await {
                Ok(_) => {
                    let a = a.map(Minutes);
                    let d = d.map(Minutes);
                    saved_in.set(a);
                    saved_out.set(d);
                    typed_in.set(hhmm(arrival_locked.or(a)));
                    typed_out.set(hhmm(departure_locked.or(d)));
                    editing.set(arrival_locked.or(a).is_none());
                    error.set(None);
                    c.refresh();
                }
                Err(e) => error.set(Some(api::error_text(&e))),
            }
        });
    };
    let submit = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let in_val = arrival_locked
            .map(|m| format!("{:02}:{:02}", m.0 / 60, m.0 % 60))
            .unwrap_or_else(|| typed_in.get_untracked());
        let out_val = departure_locked
            .map(|m| format!("{:02}:{:02}", m.0 / 60, m.0 % 60))
            .unwrap_or_else(|| typed_out.get_untracked());
        match check(&in_val, &out_val, now) {
            Ok(times) => {
                error.set(None);
                save(Some(times));
            }
            Err(e) => error.set(Some(e.into())),
        }
    };
    let field = |id: &'static str, value: RwSignal<String>, locked: Option<Minutes>| {
        if let Some(m) = locked {
            view! { <span class="v">{clock(m)}</span> }.into_any()
        } else {
            view! { <crate::fields::ClockInput id=id value=value placeholder=text::requests::form::ENTRY_EXAMPLE/> }.into_any()
        }
    };
    let in_id = "noted-in";
    let out_id = "noted-out";
    let clear = move |_| {
        typed_in.set(hhmm(arrival_locked.or(saved_in.get_untracked())));
        typed_out.set(hhmm(departure_locked.or(saved_out.get_untracked())));
        error.set(None);
        editing.set(false);
    };
    view! {
        {move || if editing.get() {
            let has_saved = saved_in.get().is_some() || saved_out.get().is_some();
            view! {
                <form style="display: contents" on:submit=submit>
                    <div class="row"><span class="sub">{label}</span></div>
                    <div class="row">
                        <label for=in_id>{text::calendar::table::column::ENTRY}</label>
                        {if arrival_locked.is_some() {
                            view! { <span class="v">{arrival_locked.map(clock)} <span class="sub">{words::FROM_SYSTEM}</span></span> }.into_any()
                        } else {
                            field(in_id, typed_in, None)
                        }}
                    </div>
                    <div class="row">
                        <label for=out_id>{words::EXIT} <span class="sub">{words::EXIT_NOTE}</span></label>
                        {if departure_locked.is_some() {
                            view! { <span class="v">{departure_locked.map(clock)} <span class="sub">{words::FROM_SYSTEM}</span></span> }.into_any()
                        } else {
                            field(out_id, typed_out, None)
                        }}
                    </div>
                    <div class="row">
                        <span class="sub">{words::LOCAL_ONLY}</span>
                        <span class="acts">
                            {has_saved.then(|| view! { <button class="btn" type="button" on:click=clear>{words::CANCEL}</button> })}
                            <button class="btn pri" type="submit">{words::SAVE}</button>
                        </span>
                    </div>
                </form>
            }.into_any()
        } else {
            let in_v = arrival_locked.or_else(|| saved_in.get());
            let out_v = departure_locked.or_else(|| saved_out.get());
            let in_note = arrival_locked.is_none() && saved_in.get().is_some();
            let out_note = departure_locked.is_none() && saved_out.get().is_some();
            let any_note = in_note || out_note;
            view! {
                <div class="row">
                    <span>{words::ENTRY} {in_note.then(|| view! { <span class="sub">{words::YOURS}</span> })}</span>
                    {match in_v {
                        Some(v) => view! { <span class="v">{clock(v)}</span> }.into_any(),
                        None => view! { <span class="st"><span class="dot missing"></span>{words::NONE}</span> }.into_any(),
                    }}
                </div>
                <div class="row">
                    <span>{words::EXIT} {out_note.then(|| view! { <span class="sub">{words::YOURS}</span> })}</span>
                    {match out_v {
                        Some(v) => view! { <span class="v">{clock(v)}</span> }.into_any(),
                        None => view! { <span class="st"><span class="dot missing"></span>{words::NONE}</span> }.into_any(),
                    }}
                </div>
                <div class="row">
                    <span></span>
                    <span class="acts">
                        <button class="btn" type="button" on:click=move |_| {
                            typed_in.set(hhmm(arrival_locked.or(saved_in.get_untracked())));
                            typed_out.set(hhmm(departure_locked.or(saved_out.get_untracked())));
                            error.set(None);
                            editing.set(true);
                        }>{words::CHANGE}</button>
                        {any_note.then(|| view! { <button class="btn" type="button" on:click=move |_| save(None)>{text::common::REMOVE}</button> })}
                    </span>
                </div>
            }.into_any()
        }}
        {move || error.get().map(|e| view! { <div class="row"><span class="diff">{e}</span></div> })}
    }
}

/// One time of a day to ask for ([`NoteTime`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ask {
    pub date: Date,
    pub kind: PunchKind,
    /// What the wheels start on.
    pub at: Minutes,
    /// The day's other time: the system's, or the one already noted.
    pub other: Option<Minutes>,
    /// Today's clock time: nothing later can be noted. `None` for a past day.
    pub now: Option<Minutes>,
    /// It is noted already, so it can be forgotten too.
    pub noted: bool,
    /// Asked for on the way to the departure, which comes next (a departure needs an arrival).
    pub then_exit: bool,
    /// A full day (`PolicyBounds::required`): where the departure's wheels start.
    pub full: Minutes,
}

/// Why a time can't be noted; the core refuses the same ones.
fn refused(ask: &Ask, at: Minutes) -> Option<String> {
    use words::ask as w;
    if ask.now.is_some_and(|n| at > n) {
        return Some(w::NOT_YET.into());
    }
    let other = ask.other?;
    match ask.kind {
        PunchKind::In if at >= other => Some(w::entry_after_exit(clock(other))),
        PunchKind::Out if at <= other => Some(w::exit_before_entry(clock(other))),
        _ => None,
    }
}

/// `(arrival, departure)` with `at` in its place.
fn pair(ask: &Ask, at: Option<Minutes>) -> (Option<i32>, Option<i32>) {
    let (at, other) = (at.map(|m| m.0), ask.other.map(|m| m.0));
    match ask.kind {
        PunchKind::In => (at, other),
        PunchKind::Out => (other, at),
    }
}

/// The window that asks for one time of a day (`Ctx::note_time`): two wheels, and what the day
/// would say with it, before it is kept.
#[component]
pub fn NoteTime() -> impl IntoView {
    let c = ctx();
    move || {
        c.note_time
            .get()
            .map(|ask| view! { <NoteTimeSheet ask=ask/> })
    }
}

#[component]
fn NoteTimeSheet(ask: Ask) -> impl IntoView {
    use words::ask as w;
    let c = ctx();
    let shut = Shut::new(move || c.note_time.set(None));
    let hour = RwSignal::new(ask.at.0 / 60);
    let minute = RwSignal::new(ask.at.0 % 60);
    let at = Memo::new(move |_| Minutes(hour.get() * 60 + minute.get()));
    let failed = RwSignal::new(None::<String>);
    let busy = RwSignal::new(false);
    let problem = Memo::new(move |_| refused(&ask, at.get()));

    // What it brings, worked out by the core a moment after the wheels stop.
    let brings = RwSignal::new(None::<dto::NotePreviewDto>);
    let asked = StoredValue::new(0u32);
    Effect::new(move |_| {
        let (m, bad) = (at.get(), problem.get().is_some());
        failed.set(None);
        asked.update_value(|n| *n += 1);
        let mine = asked.get_value();
        if bad {
            return;
        }
        set_timeout(
            move || {
                if asked.try_get_value() != Some(mine) {
                    return;
                }
                spawn_local(async move {
                    let (a, d) = pair(&ask, Some(m));
                    if let Ok(p) = api::preview_note(ask.date, a, d).await
                        && asked.try_get_value() == Some(mine)
                    {
                        brings.try_set(Some(p));
                    }
                });
            },
            std::time::Duration::from_millis(90),
        );
    });

    // This time alone: the phone may have brought the other one since the window opened.
    let keep = move |at: Option<Minutes>, next: Option<Ask>| {
        if busy.get_untracked() {
            return;
        }
        busy.set(true);
        spawn_local(async move {
            match api::note_side(ask.date, ask.kind == PunchKind::In, at.map(|m| m.0)).await {
                Ok(_) => {
                    c.refresh();
                    shut.then(move || {
                        if next.is_some() {
                            c.note_time.set(next);
                        }
                    });
                }
                Err(e) => {
                    failed.try_set(Some(api::error_text(&e)));
                    busy.try_set(false);
                }
            }
        });
    };
    let save = move || {
        if problem.with_untracked(Option::is_some) {
            return;
        }
        let m = at.get_untracked();
        let next = ask.then_exit.then(|| Ask {
            kind: PunchKind::Out,
            at: exit_start(m, ask.full, ask.now),
            other: Some(m),
            noted: false,
            then_exit: false,
            ..ask
        });
        keep(Some(m), next);
    };
    // Without its arrival a departure can't stay, so the two go together.
    let forget = move |_| keep(None, None);

    let entry = ask.kind == PunchKind::In;
    let title = if entry { w::ENTRY } else { w::EXIT };
    let line = move || {
        let p = brings.get()?;
        let day = if ask.now.is_some() {
            w::TODAY
        } else {
            w::THIS_DAY
        };
        if let Some(t) = p.leave_at {
            return Some((w::LEAVE_WITH_ENTRY, None, clock(t)));
        }
        p.result.map(|r| {
            let dot = if r > Minutes::ZERO {
                "deficit"
            } else {
                "approved"
            };
            (day, Some(dot), format::result_text(r))
        })
    };
    let foot = move || {
        view! {
            <button class="btn pri lg grow" type="button" disabled=move || problem.get().is_some() || busy.get()
                on:click=move |_| save()>{words::SAVE}</button>
            {if ask.noted {
                view! { <button class="btn lg bad" type="button" disabled=move || busy.get() on:click=forget>{text::common::REMOVE}</button> }.into_any()
            } else {
                view! { <button class="btn lg" type="button" on:click=move |_| shut.close()>{words::CANCEL}</button> }.into_any()
            }}
        }
        .into_any()
    };
    view! {
        <Dialog title=title.to_string() shut=shut width=390 class="note-time" foot=Box::new(foot)>
            {(ask.now.is_none()).then(|| view! {
                <p class="sub">{format::long_date(ask.date.jalali(), ask.date.weekday())}</p>
            })}
            // A clock time reads left to right.
            <div class="grp wheels" dir="ltr">
                <Wheel value=hour count=24 label=w::HOUR focus=true done=move |()| save()/>
                <b class="wheels-sep" aria-hidden="true">":"</b>
                <Wheel value=minute count=60 label=w::MINUTE pad=true done=move |()| save()/>
            </div>
            {move || match problem.get().or(failed.get()) {
                Some(e) => view! { <p class="field-err note-says" role="alert">{e}</p> }.into_any(),
                None => match line() {
                    Some((name, dot, value)) => view! {
                        <div class="grp"><div class="row">
                            <span>{name}</span>
                            <span class="st">{dot.map(|d| view! { <span class=format!("dot {d}")></span> })}
                                <b class:v=dot.is_none() class:sub=dot.is_some()><Swap value=value/></b></span>
                        </div></div>
                    }.into_any(),
                    None => ().into_any(),
                },
            }}
            <p class="sub">{w::LOCAL_ONLY}</p>
        </Dialog>
    }
}

/// Where the wheels start for a departure: a `full` day after `arrival`, never later than now.
pub fn exit_start(arrival: Minutes, full: Minutes, now: Option<Minutes>) -> Minutes {
    let full = (arrival + full).min(Minutes::hm(23, 59));
    now.map_or(full, |n| n.min(full).max(arrival))
}

#[cfg(test)]
mod tests {
    use super::{Ask, check, exit_start, pair, parse_clock, refused};
    use domain::{Date, Minutes};
    use dto::PunchKind;

    fn ask(kind: PunchKind, other: Option<Minutes>, now: Option<Minutes>) -> Ask {
        Ask {
            date: Date::from_jalali(1405, 7, 19).expect("a date"),
            kind,
            at: Minutes::hm(8, 0),
            other,
            now,
            noted: false,
            then_exit: false,
            full: Minutes::hm(9, 0),
        }
    }

    #[test]
    fn refuses_what_the_core_would() {
        let (eight, five) = (Minutes::hm(8, 0), Minutes::hm(17, 0));
        let now = Some(Minutes::hm(14, 12));
        assert!(refused(&ask(PunchKind::In, None, now), eight).is_none());
        assert!(
            refused(&ask(PunchKind::In, None, now), five).is_some(),
            "not yet"
        );
        assert!(refused(&ask(PunchKind::In, None, None), five).is_none());
        assert!(refused(&ask(PunchKind::Out, Some(eight), None), eight).is_some());
        assert!(refused(&ask(PunchKind::Out, Some(eight), None), five).is_none());
        assert!(refused(&ask(PunchKind::In, Some(eight), None), five).is_some());
    }

    #[test]
    fn puts_the_time_on_its_side() {
        let out = ask(PunchKind::Out, Some(Minutes(480)), None);
        assert_eq!(pair(&out, Some(Minutes(1020))), (Some(480), Some(1020)));
        assert_eq!(pair(&out, None), (Some(480), None));
        assert_eq!(
            pair(&ask(PunchKind::In, None, None), Some(Minutes(480))),
            (Some(480), None)
        );
    }

    #[test]
    fn starts_a_departure_a_full_day_later_but_not_after_now() {
        let (at, full) = (Minutes::hm(8, 7), Minutes::hm(9, 0));
        let now = Some(Minutes::hm(14, 12));
        assert_eq!(exit_start(at, full, None), Minutes::hm(17, 7));
        assert_eq!(exit_start(at, full, now), Minutes::hm(14, 12));
        assert_eq!(
            exit_start(Minutes::hm(18, 0), full, None),
            Minutes::hm(23, 59)
        );
    }

    #[test]
    fn reads_typed_clock_times() {
        assert_eq!(parse_clock("08:47"), Some(8 * 60 + 47));
        assert_eq!(parse_clock(" ۰۸:۴۷ "), Some(8 * 60 + 47));
        assert_eq!(parse_clock("7:05"), Some(7 * 60 + 5));
        for bad in ["", "8", "24:00", "08:60", "ab:cd"] {
            assert_eq!(parse_clock(bad), None, "{bad}");
        }
    }

    #[test]
    fn checks_the_pair() {
        assert_eq!(check("08:00", "", None), Ok((480, None)));
        assert_eq!(check("08:00", "17:00", None), Ok((480, Some(1020))));
        assert!(
            check("", "17:00", None).is_err(),
            "a departure needs an arrival"
        );
        assert!(check("09:00", "08:00", None).is_err());
        assert!(
            check("08:00", "17:00", Some(Minutes::hm(14, 0))).is_err(),
            "not yet"
        );
    }
}
