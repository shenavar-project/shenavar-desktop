//! The days left out of the balance, always in sight under the figure they change: one with its
//! way back, several in a list.

use domain::{Date, Minutes};
use dto::DaySummary;
use leptos::prelude::*;
use leptos::task::spawn_local;
use text::balance::left_out as words;

use crate::api;
use crate::app::{Ctx, Icon, ctx, toast_to, toast_undo};
use crate::dialog::{Dialog, Shut};
use crate::fold::Unfold;
use crate::format::{num, result_text, weekday_day};
use crate::icons;
use crate::status::figure;

/// A day left out: its date, and what it would have done to the balance.
pub type Out = (Date, Option<Minutes>);

pub fn of(days: &[DaySummary]) -> Vec<Out> {
    days.iter()
        .filter(|d| d.skipped)
        .map(|d| (d.date, figure(d.state).map(|b| b.result)))
        .collect()
}

fn line((date, result): Out) -> String {
    match result {
        Some(r) => words::Day {
            day: weekday_day(date),
            result: result_text(r),
        }
        .to_string(),
        None => weekday_day(date),
    }
}

#[component]
pub fn LeftOut(#[prop(into)] days: Signal<Vec<Out>>, list: RwSignal<bool>) -> impl IntoView {
    let c = ctx();
    move || {
        let days = days.get();
        let (&first, rest) = days.split_first()?;
        let sub = if rest.is_empty() {
            line(first)
        } else {
            days.iter()
                .map(|d| weekday_day(d.0))
                .collect::<Vec<_>>()
                .join(text::common::LIST_COMMA)
        };
        Some(view! {
            <div class="grp row out-card">
                <Icon d=icons::OUT_OF_BALANCE/>
                <span class="two"><b>{text::calendar::header::left_out(num(days.len()))}</b><span class="sub">{sub}</span></span>
                {if rest.is_empty() {
                    view! { <button class="btn" type="button" on:click=move |_| crate::pages::day::leave_out(c, first.0, false)>{words::PUT_BACK}</button> }.into_any()
                } else {
                    view! { <button class="btn" type="button" aria-haspopup="dialog" on:click=move |_| list.set(true)>{words::SEE}</button> }.into_any()
                }}
            </div>
        })
    }
}

/// The list of them. A day put back folds away; with the last one the dialog closes.
#[component]
pub fn List(#[prop(into)] days: Signal<Vec<Out>>, open: RwSignal<bool>) -> impl IntoView {
    let c = ctx();
    let shut = Shut::new(move || open.set(false));
    Effect::new(move |_| {
        if days.with(Vec::is_empty) {
            shut.close();
        }
    });
    // As they were when it opened: a row that is back folds instead of vanishing.
    let rows = StoredValue::new(days.get_untracked());
    view! {
        <Dialog title=words::TITLE shut=shut width=390
            foot=ToChildren::to_children(move || view! {
                <button class="btn" type="button" on:click=move |_| {
                    put_back(c, days.get_untracked().into_iter().map(|d| d.0).collect());
                    shut.close();
                }>{words::ALL}</button>
            })>
            <div class="grp out-list">
                {rows.get_value().into_iter().map(|(date, result)| {
                    let back = Memo::new(move |_| !days.with(|d| d.iter().any(|d| d.0 == date)));
                    view! {
                        <Unfold open=Signal::derive(move || !back.get()) class="out-fold">
                            <div class="row">
                                <span class="two"><span>{weekday_day(date)}</span>{result.map(|r| view! { <span class="sub">{result_text(r)}</span> })}</span>
                                <button class="btn" type="button" disabled=back
                                    on:click=move |_| crate::pages::day::leave_out(c, date, false)>{words::ONE}</button>
                            </div>
                        </Unfold>
                    }
                }).collect_view()}
            </div>
            <p class="sub">{words::NOTE}</p>
        </Dialog>
    }
}

/// All of them at once, with a way to leave them out again.
fn put_back(c: Ctx, dates: Vec<Date>) {
    spawn_local(async move {
        match api::set_skipped(&dates, false).await {
            Ok(()) => {
                let count = num(dates.len());
                toast_undo(
                    c,
                    words::all_back(count),
                    text::day::switches::UNDO,
                    Callback::new(move |()| {
                        let dates = dates.clone();
                        spawn_local(async move {
                            let _ = api::set_skipped(&dates, true).await;
                            c.refresh();
                        });
                    }),
                );
            }
            Err(e) => toast_to(c.toast, api::error_text(&e)),
        }
        c.refresh();
    });
}
