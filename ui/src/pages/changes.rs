//! «تغییرات», after the board Changes: CHANGELOG.md, newest first, as built into this version. The newest is
//! open; the older ones say what each group holds and unfold.

use leptos::prelude::*;
use text::changes as words;

use crate::app::Toolbar;
use crate::changelog::{Item, Line, Release, TEXT, digits, item, parse};
use crate::fold::Fold;
use crate::format::{fa, full_date, num, parse_jalali};
use crate::icons::{self, Icon};
use crate::shots::{self, Shots};

#[component]
pub fn Changes() -> impl IntoView {
    view! {
        <Toolbar title=text::settings::sync::CHANGES.into()/>
        <div class="body changes-page">
            <header>
                <p class="sub">{words::page::LEAD}</p>
                <h1 class="lt">{text::settings::sync::CHANGES}</h1>
            </header>
            {(!crate::tour::NEWS.is_empty()).then(|| view! {
                <div><button class="btn" type="button" on:click=|_| crate::tour::open(crate::tour::Kind::News)>
                    {words::SEE_NEWS}
                </button></div>
            })}
            {parse(TEXT).into_iter().enumerate().map(|(i, r)| view! {
                <section>
                    <h2 class="cap">{name(&r)}</h2>
                    <div class="grp">{groups(r, i == 0)}</div>
                </section>
            }).collect_view()}
        </div>
    }
}

/// «۱.۱.۱ · ۲۸ آذر ۱۴۰۵», «نسخه‌ی بعد».
fn name(r: &Release) -> String {
    match r.head() {
        (_, None) => words::page::NEXT.into(),
        (v, Some(d)) => {
            let date = parse_jalali(d).map_or_else(|| fa(d), |d| full_date(d.jalali()));
            format!("{} · {date}", fa(v))
        }
    }
}

/// A release's groups, as rows of a card: each item at once (`open`), or behind its group's name.
pub fn groups(r: Release, open: bool) -> impl IntoView {
    view! {
        {r.note.map(|n| view! { <div class="row"><span>{digits(&n)}</span></div> })}
        {r.groups.into_iter().map(|g| {
            let count = g.items.len();
            let items = items(&g.items);
            if open {
                view! { <div class="ch-group"><h3>{g.title}</h3>{items}</div> }.into_any()
            } else {
                let title = format!("{} · {}", g.title, words::page::more(num(count)));
                view! { <Fold title><div class="ch-group in">{items}</div></Fold> }.into_any()
            }
        }).collect_view()}
    }
}

/// What is new, moved or fixed: a moved thing with where it was and where it is, in pictures when it has them.
pub fn items(all: &[Line]) -> impl IntoView + use<> {
    view! {
        <ul class="ch-items">
            {all.iter().enumerate().map(|(i, t)| {
                let pic = shots::NAMES.into_iter().find(|n| t.pic.as_deref() == Some(n));
                let body = match (item(&t.text), pic) {
                    (Item::Moved(from, to), Some(name)) => view! {
                        <Shots name from=digits(from) to=digits(to)/>
                    }.into_any(),
                    (Item::Moved(from, to), None) => view! {
                        <span class="moved"><s>{digits(from)}</s><Icon d=icons::NEXT/><b>{digits(to)}</b></span>
                    }.into_any(),
                    (Item::Named(name, rest), _) => view! {
                        <span class="lbl"><b>{digits(name)}</b><span class="hint">{digits(rest)}</span></span>
                    }.into_any(),
                    (Item::Plain(t), _) => view! { <span>{digits(t)}</span> }.into_any(),
                };
                view! { <li style=format!("--i: {}", i.min(12))>{body}</li> }
            }).collect_view()}
        </ul>
    }
}
