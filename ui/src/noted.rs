//! The arrival and departure the user notes for a day, up to today (a device punch reaches the
//! system a day late, and a remote or missed day can be filled in here). Kept on this machine
//! only; the day counts them until the system has a punch for it.

use domain::{Date, Minutes};
use leptos::prelude::*;
use leptos::task::spawn_local;
use text::noted as words;

use crate::api;
use crate::app::ctx;
use crate::format::clock;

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
                        {any_note.then(|| view! { <button class="btn" type="button" on:click=move |_| save(None)>{text::day::inputs::WITHDRAW}</button> })}
                    </span>
                </div>
            }.into_any()
        }}
        {move || error.get().map(|e| view! { <div class="row"><span class="diff">{e}</span></div> })}
    }
}

#[cfg(test)]
mod tests {
    use super::{check, parse_clock};
    use domain::Minutes;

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
