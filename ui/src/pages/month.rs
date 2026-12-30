//! The calendar: a period's days as a grid (`calgrid`), one under another (`caltable`) or as bars
//! over and under the required hours (`balance::Bars`), what they add up to under them (`balance::Sums`), and beside them a sheet of
//! glass for a day's details (`/day/…`), the requests or the problems.
//!
//! The calendar keeps its own width, so a wide window doesn't stretch it, and moves over as one block when
//! the sheet comes and goes. A sync changes the days that changed; another period slides in from its own
//! side, and so does another day on the sheet.

use domain::{Date, JalaliDate, Minutes};
use dto::{DayDetailDto, MonthDto};
use leptos::prelude::*;
use leptos_router::NavigateOptions;
use leptos_router::components::{A, Outlet};
use leptos_router::hooks::{use_location, use_navigate, use_query_map};
use text::calendar as words;

use crate::api;
use crate::app::{CalendarLayout, Icon, Toolbar, ctx, current_period, fetch};
use crate::format::{balance, is_jalali_month, jalali_path, num, period_title, range_text};
use crate::icons;
use crate::motion::{Count, Swap};
use crate::pages::balance::{Bars, Sums, outlook};
use crate::pages::calgrid::{Grid, Legend};
use crate::pages::caltable::{Table, Which};
use crate::pages::day::Day;
use crate::pages::leaves::Prefill;
use crate::pages::{date_of, day_href};
use crate::quick::QuickButton;

/// What the path asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shown {
    /// `/month/1405/7`, or `/month` (the current period).
    Month(Option<(i32, u8)>),
    /// `/day/1405/07/19`: its period, with the day beside it.
    Day(JalaliDate),
}

fn shown(path: &str) -> Shown {
    let parts: Vec<&str> = path.trim_matches('/').split('/').collect();
    match parts[..] {
        ["month", y, m] => Shown::Month(y.parse().ok().zip(m.parse().ok())),
        ["day", y, m, d] => {
            let j = y
                .parse()
                .ok()
                .zip(m.parse().ok())
                .zip(d.parse().ok())
                .and_then(|((y, m), d)| Date::from_jalali(y, m, d));
            j.map_or(Shown::Month(None), |d| Shown::Day(d.jalali()))
        }
        _ => Shown::Month(None),
    }
}

/// The period a day is in, given the day periods start on.
fn period_of(j: JalaliDate, start_day: u8) -> Option<(i32, u8)> {
    date_of(j).map(|d| d.period(start_day))
}

/// What is on the sheet beside the calendar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sheet {
    /// The day the path names.
    Day,
    Requests,
    Issues,
}

/// How long the sheet takes to leave (`glide::shrink`).
const LEAVE: u64 = crate::motion::T2;

#[component]
pub fn Month() -> impl IntoView {
    let location = use_location();
    let c = ctx();
    let what = Memo::new(move |_| shown(&location.pathname.get()));
    let selected = Memo::new(move |_| match what.get() {
        Shown::Day(j) => Some(j),
        Shown::Month(_) => None,
    });
    // The period shown, once known (the current one and a day's need the status).
    let ym = Memo::new(move |_| {
        let status = || c.status.get().and_then(Result::ok);
        match what.get() {
            Shown::Month(Some(v)) => Some(v),
            Shown::Month(None) => status().map(|s| current_period(&s)),
            Shown::Day(j) => status().and_then(|s| period_of(j, s.period_start_day)),
        }
    });
    let loaded = LocalResource::new(move || {
        c.epoch.track();
        let ym = ym.get();
        let what = what.get_untracked();
        async move {
            let (y, m) = match ym {
                Some(v) => v,
                None => {
                    let s = api::status().await?;
                    match what {
                        Shown::Day(j) => {
                            period_of(j, s.period_start_day).unwrap_or_else(|| current_period(&s))
                        }
                        _ => current_period(&s),
                    }
                }
            };
            api::month(y, m).await
        }
    });
    // The next period, asked for as its arrow is pressed, so that it is there when the button comes up.
    let soon = RwSignal::new(None::<MonthDto>);
    let reach = move |e: leptos::ev::PointerEvent| {
        let to =
            crate::glide::holds(&e, "a[href^=\"/month\"]").and_then(|a| a.get_attribute("href"));
        if let Some(Shown::Month(Some((y, m)))) = to.filter(|_| e.button() == 0).map(|h| shown(&h))
        {
            leptos::task::spawn_local(async move {
                if let Ok(m) = api::month(y, m).await {
                    soon.try_set(Some(m));
                }
            });
        }
    };
    // The last period that came: it stays while the next one loads, or fails to.
    let month = Memo::new(move |before: Option<&Option<MonthDto>>| {
        let want = ym.get();
        let own = |m: &MonthDto| Some((m.month.year, m.month.month)) == want;
        let came = loaded.get().and_then(Result::ok);
        came.clone()
            .filter(own)
            .or_else(|| soon.get().filter(own))
            .or(came)
            .or_else(|| before.cloned().flatten())
    });
    let failed = Memo::new(move |_| match loaded.get() {
        Some(Err(e)) => Some(api::error_text(&e)),
        _ => None,
    });

    // The sheet: the day the path names, else what one of the toolbar's buttons opened.
    let exp = c.exp;
    let sheet = RwSignal::new(None::<Sheet>);
    Effect::new(move |_| {
        if selected.get().is_some() {
            sheet.set(None);
        }
    });
    let side = Memo::new(move |_| {
        if selected.get().is_some() {
            Some(Sheet::Day)
        } else {
            sheet.get()
        }
    });
    // What it held last, kept while it leaves.
    let held = RwSignal::new(None::<Sheet>);
    let leaving = RwSignal::new(false);
    let panel = NodeRef::<leptos::html::Aside>::new();
    // What the sheet came out of, and goes back into.
    let source = StoredValue::new_local(None::<web_sys::Element>);
    // The calendar gives the sheet its room, or takes it back, at a stroke, and then goes over.
    Effect::new(move |_| match side.get() {
        Some(s) => {
            let comes = held.get_untracked().is_none() || leaving.get_untracked();
            let days = comes.then(crate::glide::places);
            leaving.set(false);
            if let Some(p) = panel.get_untracked() {
                crate::glide::let_go(&p);
            }
            held.set(Some(s));
            if let Some(d) = days {
                d.glide();
                crate::glide::grow(panel);
            }
            request_animation_frame(move || {
                source.try_set_value(crate::glide::source());
            });
        }
        None if held.get_untracked().is_some() => {
            let days = crate::glide::places();
            // It leaves from where it is, over the calendar coming back.
            if let Some(p) = panel.get_untracked() {
                crate::glide::hold(&p);
                let back = source.try_update_value(Option::take).flatten();
                request_animation_frame(move || {
                    crate::glide::shrink(&p, back, LEAVE);
                });
            }
            leaving.set(true);
            days.glide();
            set_timeout(
                move || {
                    if leaving.try_get_untracked() == Some(true) {
                        held.set(None);
                        leaving.set(false);
                    }
                },
                // Its clock starts a frame or two after the press (`glide::begin`): gone sooner, it went while still seen.
                crate::motion::time(LEAVE + 60),
            );
        }
        None => {}
    });
    // The ring goes from the day that was chosen to the one that is.
    Effect::new(move |before: Option<Option<String>>| {
        let now = selected.get().map(jalali_path);
        if let Some(to) = &now {
            crate::glide::hop(before.flatten().as_deref(), to);
        }
        now
    });
    let month_href = move || {
        ym.get()
            .map_or_else(|| "/month".to_string(), |(y, m)| format!("/month/{y}/{m}"))
    };
    let navigate = use_navigate();
    let close = {
        let navigate = navigate.clone();
        Callback::new(move |()| {
            sheet.set(None);
            if selected.get_untracked().is_some() {
                navigate(
                    &untrack(month_href),
                    NavigateOptions {
                        scroll: false,
                        ..Default::default()
                    },
                );
            }
        })
    };
    let query = use_query_map();
    let asked = Memo::new(move |_| {
        let j = selected.get()?;
        let p = query.with(|q| Prefill::from_query(|k| q.get(k).unwrap_or_default()));
        p.kind.is_some().then(|| Prefill {
            date: jalali_path(j),
            ..p
        })
    });
    let note = Memo::new(move |_| {
        selected.get().is_some() && query.with(|q| q.get("note").as_deref() == Some("1"))
    });
    let home = {
        let navigate = navigate.clone();
        Callback::new(move |()| {
            if let Some(j) = selected.get_untracked() {
                navigate(
                    &day_href(j),
                    NavigateOptions {
                        scroll: false,
                        replace: true,
                        ..Default::default()
                    },
                );
            }
        })
    };
    // The queue's pill, or «دیدن درخواست‌ها»: the requests' sheet, whatever was beside the calendar.
    Effect::new({
        let navigate = navigate.clone();
        move |_| {
            if c.show_requests.get().is_none() || !exp.get_untracked().requests_in_calendar {
                return;
            }
            sheet.set(Some(Sheet::Requests));
            if selected.get_untracked().is_some() {
                navigate(
                    &untrack(month_href),
                    NavigateOptions {
                        scroll: false,
                        ..Default::default()
                    },
                );
            }
        }
    });
    // Esc: from a form back to the day, then the sheet away. A menu, a list or a dialog that is open
    // takes it first, and so does a field with something of its own to undo.
    let esc = window_event_listener(leptos::ev::keydown, move |e| {
        if e.key() != "Escape" || e.default_prevented() || side.get_untracked().is_none() {
            return;
        }
        let busy = document()
            .query_selector(".modal-bg, .cm, .sel-list, .picker, .pop")
            .ok()
            .flatten()
            .is_some();
        if busy {
            return;
        }
        if asked.get_untracked().is_some() {
            home.run(());
        } else {
            close.run(());
        }
    });
    on_cleanup(move || esc.remove());

    // With Problems in the calendar, their count is on the button that opens them: red while one
    // leaves a figure wrong, else yellow (asked 1405/09/25). Counted again on each screen change,
    // as the sidebar does, since a request sent from here may have settled one.
    let problems = fetch(move || {
        location.pathname.track();
        api::issues()
    });
    let problems = Memo::new(move |before: Option<&(usize, bool)>| match problems.get() {
        Some(Ok(i)) => crate::app::open_problems(&i),
        _ => before.copied().unwrap_or_default(),
    });
    // The layout. Kept in this browser only, like the skin; a link to the bars (`?view=bars`) shows
    // them without changing what is kept.
    let layout = RwSignal::new(crate::app::saved_calendar_layout());
    Effect::new(move |_| {
        if query.with(|q| q.get("view").as_deref() == Some("bars")) {
            layout.set(CalendarLayout::Bars);
        }
    });
    let find = RwSignal::new(String::new());
    let which = RwSignal::new(Which::All);
    // A day is asked for as it is pressed, so that its sheet opens with its words in it: they came in the middle
    // of its growing, and drawing them then cost it frames (1405/10/08).
    let ahead = RwSignal::new(None::<DayDetailDto>);
    let press = move |e: leptos::ev::PointerEvent| {
        let day = crate::glide::holds(&e, "[data-day]").and_then(|d| d.get_attribute("data-day"));
        if let Some(day) = day.filter(|_| e.button() == 0) {
            ahead.set(None);
            leptos::task::spawn_local(async move {
                if let Ok(d) = api::day(&day).await {
                    ahead.try_set(Some(d));
                }
            });
        }
    };
    // The sheet's width, set with the divider beside it (`split::Splitter`).
    let panel_w = RwSignal::new(crate::split::saved_width());

    // One of the sheet's own buttons: a link to the calendar itself, so a day's details make way.
    let opens = move |on: Sheet,
                      icon: &'static str,
                      word: &'static str,
                      tip: Signal<String>,
                      count: Option<AnyView>| {
        view! {
            <A href=month_href scroll=false attr:class="tbb" attr:title=tip attr:aria-label=tip
                attr:aria-pressed=move || (side.get() == Some(on)).to_string()
                on:click=move |_| sheet.set(if side.get_untracked() == Some(on) { None } else { Some(on) })>
                <Icon d=icon/><span class="w">{word}</span>{count}
            </A>
        }
    };
    let words_bar = move || {
        use words::toolbar as w;
        let exp = exp.get();
        let reports = move || {
            ym.get().map_or_else(
                || "/reports".to_string(),
                |(y, m)| format!("/reports?y={y}&m={m}"),
            )
        };
        view! {
            {exp.issues_in_calendar.then(|| {
                let tip = Signal::derive(move || match problems.get() {
                    (0, _) => w::PROBLEMS.to_string(),
                    (n, crit) => w::ProblemsTip {
                        count: num(n),
                        note: if crit { crate::app::PROBLEMS_CRITICAL } else { crate::app::PROBLEMS_WARN },
                    }
                    .to_string(),
                });
                // Drawn again when the count changes, so it pops in again.
                let count = (move || match problems.get() {
                    (0, _) => None,
                    (n, crit) => Some(view! {
                        <span class=if crit { "tbb-count crit" } else { "tbb-count warn" } aria-hidden="true">{num(n)}</span>
                    }),
                })
                .into_any();
                opens(Sheet::Issues, icons::PROB, w::word::PROBLEMS, tip, Some(count))
            })}
            {exp.requests_in_calendar.then(|| opens(
                Sheet::Requests, icons::LEAVE, w::word::REQUESTS, Signal::derive(|| w::REQUESTS.to_string()), None,
            ))}
            <A href=reports attr:class="tbb" attr:aria-label=w::REPORTS_LABEL attr:title=w::REPORTS_TIP>
                <Icon d=icons::XLS/><span class="w">{w::word::REPORTS}</span></A>
        }
    };
    let pick = move |on: CalendarLayout, icon: &'static str, name: &'static str| {
        view! {
            <button type="button" aria-label=name title=name aria-pressed=move || (layout.get() == on).to_string()
                on:click=move |_| {
                    layout.set(on);
                    crate::app::set_calendar_layout(on);
                }><Icon d=icon/></button>
        }
    };
    // The problems open beside the calendar when they are part of it.
    let problems_here = Signal::derive(move || {
        exp.get().issues_in_calendar.then(|| {
            Callback::new(move |()| {
                close.run(());
                sheet.set(Some(Sheet::Issues));
            })
        })
    });
    let ready = Memo::new(move |_| month.with(Option::is_some));
    let quick_period = Signal::derive(move || ym.get());
    view! {
        <Toolbar title=words::TITLE.into()
            lead=Box::new(move || view! { <span class="contents" on:pointerdown=reach><crate::pages::PeriodNav ym=ym base="/month"/></span> }.into_any())
            mid=Box::new(move || words_bar.into_any())/>
        <div class="body cal-page" class:split=move || side.get().is_some()
            style=move || format!("--panel-w: {:.0}px", panel_w.get())>
            <div class="cal-split">
                <div class="cal-main" on:pointerdown=press>
                    <header class="cal-top">
                        {move || if ready.get() {
                            view! { <Heading month=month problems=problems_here/> }.into_any()
                        } else {
                            view! { <div class="stack cal-wait" aria-hidden="true"><span class="bone lg" style="width: 150px"></span><span class="bone" style="width: 220px"></span></div> }.into_any()
                        }}
                        <span class="cal-acts">
                            <span class="seg icons" role="group" aria-label=words::layout::LABEL>
                                {pick(CalendarLayout::Grid, icons::GRID, words::layout::GRID)}
                                {pick(CalendarLayout::Rows, icons::ROWS, words::layout::TABLE)}
                                {pick(CalendarLayout::Bars, icons::BAL, words::layout::BARS)}
                            </span>
                            <QuickButton period=quick_period quiet=Signal::derive(move || asked.get().is_some())/>
                        </span>
                    </header>
                    {move || failed.get().map(|e| view! { <div class="banner" role="alert"><span class="ban-ic bad"><Icon d=icons::PROB/></span><span>{e}</span></div> })}
                    {move || if ready.get() {
                        view! {
                            <Calendar month=month selected=selected layout=layout query=find which=which/>
                            <Sums month=month/>
                        }.into_any()
                    } else {
                        view! { <Loading/> }.into_any()
                    }}
                </div>
                {
                    let up = Memo::new(move |_| held.get().is_some());
                    move || up.get().then(|| view! {
                        <Show when=move || !leaving.get()><crate::split::Splitter width=panel_w/></Show>
                        <aside class="cal-panel glass sheet-glass" node_ref=panel class:leaving=move || leaving.get()>
                            {move || match held.get() {
                                Some(Sheet::Requests) => view! { <crate::pages::requests::RequestsPanel on_close=close range=Signal::derive(move || month.with(|m| m.as_ref().map(|m| m.range)))/> }.into_any(),
                                Some(Sheet::Issues) => view! { <crate::pages::issues::IssuesPanel on_close=close/> }.into_any(),
                                Some(Sheet::Day) => view! { <DaySheet selected=selected asked=asked note=note close=close home=home ahead=ahead/> }.into_any(),
                                None => ().into_any(),
                            }}
                        </aside>
                    })
                }
            </div>
        </div>
        // The child routes render nothing; this level reads the path itself.
        <Outlet/>
    }
}

/// The day's details: the day asked for once it has come, and until then the one before it.
#[component]
pub fn DaySheet(
    selected: Memo<Option<JalaliDate>>,
    #[prop(into)] asked: Signal<Option<Prefill>>,
    #[prop(into)] note: Signal<bool>,
    close: Callback<()>,
    home: Callback<()>,
    /// The day as it was asked for while it was pressed.
    #[prop(optional, into)]
    ahead: Signal<Option<DayDetailDto>>,
) -> impl IntoView {
    let detail = fetch(move || {
        let day = selected.get();
        async move {
            match day {
                Some(j) => api::day(&jalali_path(j)).await.map(Some),
                None => Ok(None),
            }
        }
    });
    let got = Memo::new(move |before: Option<&Option<DayDetailDto>>| {
        let want = selected.get().and_then(date_of);
        let own = |d: &DayDetailDto| Some(d.day.date) == want;
        let came = match detail.get() {
            Some(Ok(d)) => d,
            _ => None,
        };
        came.clone()
            .filter(own)
            .or_else(|| ahead.get().filter(own))
            .or(came)
            .or_else(|| before.cloned().flatten())
    });
    let date = Memo::new(move |_| got.with(|d| d.as_ref().map(|d| d.day.date)));
    // The day before it on the sheet: a later one comes in from the left, where it is on the calendar.
    let last = StoredValue::new(None::<Date>);
    let failed = Memo::new(move |_| match detail.get() {
        Some(Err(e)) => Some(api::error_text(&e)),
        _ => None,
    });
    view! {
        {move || failed.get().map(|e| view! { <div class="banner panel-err" role="alert"><span class="ban-ic bad"><Icon d=icons::PROB/></span><span>{e}</span></div> })}
        {move || match date.get().zip(got.get_untracked()) {
            Some((date, first)) => {
                // This day's own data, for as long as it is on the sheet.
                let d = Memo::new(move |before: Option<&DayDetailDto>| {
                    got.with(|g| g.as_ref().filter(|g| g.day.date == date).cloned())
                        .or_else(|| before.cloned())
                        .unwrap_or_else(|| first.clone())
                });
                if let Some(before) = last.get_value().filter(|l| *l != date) {
                    crate::glide::page().turn(before < date);
                }
                last.set_value(Some(date));
                view! { <div class="panel-in"><Day d=d.into() close=close asked=asked note=note home=home/></div> }.into_any()
            }
            None if failed.get().is_some() => ().into_any(),
            None => view! {
                <div class="panel-in" role="status" aria-label=words::state::LOADING>
                    <div class="panel-h"><div class="stack cal-wait"><span class="bone" style="width: 160px"></span><span class="bone lg" style="width: 110px"></span></div></div>
                    <div class="panel-b">
                        {[4, 3, 2].map(|n| view! { <div class="grp">{(0..n).map(|_| view! { <div class="row"><span class="bone" style="width: 34%"></span><span class="bone" style="width: 16%"></span></div> }).collect_view()}</div> })}
                    </div>
                </div>
            }.into_any(),
        }}
    }
}

/// What the period is, beside what is left to do in it: its dates when it isn't a Jalali month, its work days, and
/// how many days count by a note of the user's. Its problems are on the toolbar, and the days that keep the balance
/// from being final in a line of their own.
fn summary(m: &MonthDto) -> String {
    use words::header as w;
    let noted = m.days.iter().filter(|d| d.noted && !d.is_today).count();
    [
        (!is_jalali_month(m.range)).then(|| range_text(m.range)),
        Some(w::work_days(num(m.totals.counted_days))),
        (noted > 0).then(|| w::noted(num(noted))),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ")
}

/// The period's balance, said here alone, and under it what is left to do. `problems` opens the problems beside the
/// calendar; without it they have a screen of their own.
#[component]
fn Heading(
    month: Memo<Option<MonthDto>>,
    #[prop(into)] problems: Signal<Option<Callback<()>>>,
) -> impl IntoView {
    let required = crate::pages::balance::required();
    let sub = Memo::new(move |_| month.with(|m| m.as_ref().map(summary).unwrap_or_default()));
    let say = Memo::new(move |_| {
        month.with(|m| {
            m.as_ref()
                .map(|m| outlook(m, required.get()))
                .unwrap_or_default()
        })
    });
    let open = Memo::new(move |_| {
        month.with(|m| {
            m.as_ref()
                .and_then(|m| crate::pages::calgrid::unsettled(&m.days))
        })
    });
    let total =
        Memo::new(move |_| month.with(|m| m.as_ref().map_or(Minutes::ZERO, |m| m.totals.balance)));
    // Positive is a deficit in `rules`.
    let tone = move || match total.get() {
        t if t > Minutes::ZERO => "n bad",
        t if t < Minutes::ZERO => "n good",
        _ => "n",
    };
    view! {
        <div class="stack">
            // Right to left; only the signed balance runs left to right (its minus sign leads).
            <h1 class="lt">{words::header::BALANCE}<bdi dir="ltr" class=tone><Count value=total fmt=balance/></bdi></h1>
            <div class="cal-say">
            <b><Swap value=say/></b><span class="over"><Swap value=sub/></span>
            {move || open.get().map(|why| {
                let inner = view! { <Icon d=icons::PROB/><span>{why}</span><Icon d=icons::NEXT/> };
                match problems.get() {
                    Some(open) => view! { <button class="cal-open" type="button" title=text::balance::unsettled::SEE_PROBLEMS on:click=move |_| open.run(())>{inner}</button> }.into_any(),
                    None => view! { <A href="/issues" attr:class="cal-open" attr:title=text::balance::unsettled::SEE_PROBLEMS>{inner}</A> }.into_any(),
                }
            })}
            </div>
        </div>
    }
}

/// The days of `month`, in the layout chosen.
#[component]
fn Calendar(
    month: Memo<Option<MonthDto>>,
    selected: Memo<Option<JalaliDate>>,
    layout: RwSignal<CalendarLayout>,
    query: RwSignal<String>,
    which: RwSignal<Which>,
) -> impl IntoView {
    let days =
        Memo::new(move |_| month.with(|m| m.as_ref().map(|m| m.days.clone()).unwrap_or_default()));
    let today = Memo::new(move |_| {
        month
            .with(|m| m.as_ref().map(|m| m.today))
            .unwrap_or_else(|| Date::from_jalali(1405, 1, 1).expect("a date"))
    });
    // Another period or another layout is drawn anew; a sync isn't.
    let period = Memo::new(move |_| {
        month.with(|m| m.as_ref().map(|m| (m.month.year, m.month.month, m.range)))
    });
    let before = StoredValue::new(None::<((i32, u8), CalendarLayout)>);
    // What today has counted so far: the hours there for its row in the table, those that count for
    // its bar's tip.
    let so_far = fetch(api::today);
    let of = move |pick: fn(dto::Breakdown) -> Minutes| {
        Signal::derive(move || {
            so_far
                .get()
                .and_then(Result::ok)
                .and_then(|t| t.if_out_now)
                .map(pick)
        })
    };
    let (there, counted) = (of(|b| b.presence + b.leave), of(|b| b.worked));
    move || {
        let Some((y, m, range)) = period.get() else {
            return ().into_any();
        };
        let now = layout.get();
        // Another period, or another layout, comes in under the last one.
        match before.get_value() {
            Some((_, l)) if l != now => crate::glide::layout().change(),
            Some((p, _)) if p != (y, m) => crate::glide::leaf().turn(p < (y, m)),
            _ => {}
        }
        before.set_value(Some(((y, m), now)));
        let jalali = is_jalali_month(range);
        let label = month.with_untracked(|m| {
            m.as_ref()
                .map(|m| period_title(m.month, m.range))
                .unwrap_or_default()
        });
        match now {
            CalendarLayout::Rows => view! {
                <div class="cal-rows" role="group" aria-label=label>
                    <Table days=days today=today now=there selected=selected jalali=jalali query=query which=which/>
                </div>
            }
            .into_any(),
            CalendarLayout::Bars => view! {
                <div class="cal-card cal-bars" role="group" aria-label=label>
                    <Bars days=days now=counted selected=selected/>
                </div>
            }
            .into_any(),
            CalendarLayout::Grid => view! {
                <div class="cal-card" role="group" aria-label=label>
                    <Grid days=days selected=selected jalali=jalali/>
                    <Legend days=days/>
                </div>
            }
            .into_any(),
        }
    }
}

/// The grid's shape while the first period loads.
#[component]
fn Loading() -> impl IntoView {
    view! {
        <div class="cal-card waiting" role="status" aria-label=words::state::LOADING>
            <div class="cal-days" aria-hidden="true">
                {crate::format::WEEK_HEADER.iter().map(|w| view! { <span>{*w}</span> }).collect_view()}
            </div>
            <div class="cal-grid" aria-hidden="true">
                {(0..5).map(|r| view! {
                    <div class="cal-week">{(0..7).map(|c| view! { <span class="cell-bone" style=format!("--i: {}", r * 2 + c)></span> }).collect_view()}</div>
                }).collect_view()}
            </div>
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_name_a_period_or_a_day() {
        assert_eq!(shown("/month"), Shown::Month(None));
        assert_eq!(shown("/month/1405/7"), Shown::Month(Some((1405, 7))));
        let day = Date::from_jalali(1405, 7, 19).unwrap().jalali();
        assert_eq!(shown("/day/1405/07/19"), Shown::Day(day));
        assert_eq!(shown("/day/1405/13/40"), Shown::Month(None));
    }
}
