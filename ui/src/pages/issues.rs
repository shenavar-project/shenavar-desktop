//! Problems, after the artboard: what keeps the period's balance from being complete, in two
//! groups (punches, requests), each with an icon, a line on what is there and what is missing,
//! and the one thing to do about it. The toolbar filters the groups; «ثبت سریع» proposes times
//! for every unfinished day at once (`quick::QuickButton`).

use dto::{IssueDto, IssueKind, IssuesDto, PunchKind, RequestDto};
use leptos::prelude::*;
use leptos_router::components::A;

use crate::app::{Icon, Toolbar, ctx, current_period, fetch, show_first};
use crate::format::{clock, day_month, jalali_path, num, period_title, weekday_name};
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
const ICON_DONE: &str = "M5 12l5 5 9-10";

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
    )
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
        <span class="tb-tabs" role="group" aria-label="فیلتر">
            {tab(Filter::All, "همه")}
            {tab(Filter::Punches, "ترددها")}
            {tab(Filter::Requests, "درخواست‌ها")}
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
        <Toolbar title="مشکلات".into() lead=Box::new(move || filter_tabs(filter).into_any())/>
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
        <section class="day-panel enter" aria-label="مشکلات">
            <div class="tb">
                <span class="tbt">"مشکلات"</span>
                <div class="tbg glass">
                    {filter_tabs(filter)}
                    <span class="tb-div" aria-hidden="true"></span>
                    <button class="tbb" type="button" aria-label="بستن" title="بستن"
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
    let t = |m: Option<domain::Minutes>| m.map(clock).unwrap_or_else(|| "؟".into());
    match i.kind {
        IssueKind::UnpairedPunch => match (i.first_in, i.last_out) {
            (Some(a), None) => Look {
                kind: format!("تردد ناقص · {d}"),
                title: format!("خروج {d} ثبت نشده"),
                desc: format!("ورود {} هست، خروج نه. تا کامل نشود، این روز در تراز نمی‌آید.", clock(a)),
                icon: ICON_EXIT,
                tint: "accent",
            },
            (None, Some(b)) => Look {
                kind: format!("تردد ناقص · {d}"),
                title: format!("ورود {d} ثبت نشده"),
                desc: format!("خروج {} هست، ورود نه. تا کامل نشود، این روز در تراز نمی‌آید.", clock(b)),
                icon: ICON_ENTRY,
                tint: "indigo",
            },
            _ => Look {
                kind: format!("تردد ناقص · {d}"),
                title: format!("یک تردد {d} جفت ندارد"),
                desc: format!("از {} تا {} یک تردد بی‌جفت مانده. در جزئیات روز ببین کدام کم است.", t(i.first_in), t(i.last_out)),
                icon: ICON_EXIT,
                tint: "accent",
            },
        },
        IssueKind::NoPunches => Look {
            kind: format!("بدون تردد · {d}"),
            title: format!("{d} هیچ ترددی ندارد"),
            desc: "نه ترددی دارد نه مرخصی، پس مثل سامانه کل روز کسری است. سر کار بودی تردد دستی بفرست؛ نبودی، مرخصی روزانه.".into(),
            icon: ICON_NONE,
            tint: "missing",
        },
        IssueKind::RemoteNotEntered => Look {
            kind: format!("دورکاری · {d}"),
            title: "دورکاری در سامانه ثبت نشده".into(),
            desc: format!("یادداشت کردی {} تا {}. تا در سامانه ثبت نشود، فقط شناور حسابش می‌کند.", t(i.first_in), t(i.last_out)),
            icon: ICON_HOME,
            tint: "telework",
        },
        IssueKind::WorkOnDayOff => Look {
            kind: format!("کار در روز تعطیل · {d}"),
            title: format!("{d} تعطیل است و تردد دارد"),
            desc: "سامانه این را اضافه‌کار حساب می‌کند؛ شناور هنوز آن را در تراز نمی‌آورد.".into(),
            icon: ICON_OFF,
            tint: "holiday",
        },
        IssueKind::InvalidLeave => Look {
            kind: format!("مرخصی نامعتبر · {d}"),
            title: match (i.leave_start, i.leave_end) {
                (Some(a), Some(b)) => format!("مرخصی ساعتی {} تا {} حساب نمی‌شود", clock(a), clock(b)),
                _ => "مرخصی ساعتی حساب نمی‌شود".into(),
            },
            desc: format!(
                "مرخصی صبح از {} تا ورود ({}) حساب می‌شود و مرخصی عصر از خروج تا {}. تا درست نشود، این روز ناقص است.",
                policy.map_or_else(|| "شروع ساعت شناور".into(), |p| clock(p.float_start)),
                t(i.first_in),
                policy.map_or_else(|| "پایان ساعت شناور".into(), |p| clock(p.float_end)),
            ),
            icon: ICON_LEAVE,
            tint: "deficit",
        },
        IssueKind::RejectedRequest => Look {
            kind: format!("درخواست ردشده · {d}"),
            title: format!("درخواستی برای {d} رد شد"),
            desc: "در تراز نیامده. اگر هنوز لازم است، دوباره بفرست.".into(),
            icon: ICON_X,
            tint: "rejected",
        },
        IssueKind::DuplicateLeave => Look {
            kind: format!("مرخصی تکراری · {d}"),
            title: format!("مرخصی {d} دو بار در سامانه ثبت شده"),
            desc: "وقفه‌ی سامانه گاهی یک مرخصی را دو بار ثبت می‌کند. شناور یک بار حسابش کرده؛ در «درخواست‌های من» یکی را حذف کن تا سامانه هم یکی ببیند.".into(),
            icon: ICON_LEAVE,
            tint: "pending",
        },
        IssueKind::PendingRequest => Look {
            kind: format!("در انتظار تأیید · {d}"),
            title: format!("درخواست {d} هنوز تأیید نشده"),
            desc: "شناور از همین حالا حسابش کرده؛ فقط تأیید سرپرست مانده.".into(),
            icon: ICON_WAIT,
            tint: "pending",
        },
        IssueKind::Unknown => Look {
            kind: d,
            title: "مورد نامشخص".into(),
            desc: String::new(),
            icon: ICON_LEAVE,
            tint: "none",
        },
    }
}

/// The issue's one action: a request prefilled for its day, the remote day's times straight to
/// the confirm dialog, or the day itself.
fn action(i: &IssueDto) -> impl IntoView + use<> {
    let date = jalali_path(i.jalali);
    let link = |href: String, label: &'static str, pri: bool| {
        view! { <A href=href attr:class=if pri { "btn pri" } else { "btn" }>{label}</A> }.into_any()
    };
    match i.kind {
        IssueKind::UnpairedPunch => {
            let dir = if i.first_in.is_none() && i.last_out.is_some() {
                "in"
            } else {
                "out"
            };
            let label = if dir == "in" {
                "ثبت ورود دستی…"
            } else {
                "ثبت خروج دستی…"
            };
            link(
                format!("/requests?kind=punch&date={date}&dir={dir}"),
                label,
                true,
            )
        }
        IssueKind::NoPunches => link(
            format!("/requests?kind=daily&date={date}"),
            "درخواست برای این روز…",
            false,
        ),
        IssueKind::RejectedRequest => {
            link(format!("/requests?date={date}"), "ارسال دوباره…", false)
        }
        IssueKind::InvalidLeave => link(
            format!("/requests?kind=hourly&date={date}"),
            "اصلاح درخواست…",
            false,
        ),
        IssueKind::RemoteNotEntered => match (i.first_in, i.last_out) {
            (Some(a), Some(b)) => {
                let day = i.date;
                let punch = move |at, kind| RequestDto::ManualPunch {
                    date: day,
                    at,
                    kind,
                    note: "دورکاری".into(),
                };
                let reqs = vec![punch(a, PunchKind::In), punch(b, PunchKind::Out)];
                view! {
                    <button class="btn pri" type="button"
                        on:click=move |_| {
                            send::confirm("ثبت دورکاری در سامانه", reqs.clone());
                        }>
                        "ثبت در سامانه…"
                    </button>
                }
                .into_any()
            }
            _ => link(day_href(i.jalali), "ثبت در سامانه…", true),
        },
        IssueKind::PendingRequest
        | IssueKind::WorkOnDayOff
        | IssueKind::DuplicateLeave
        | IssueKind::Unknown => link(day_href(i.jalali), "نمایش روز", false),
    }
}

fn item(i: IssueDto, n: usize, policy: Option<dto::PolicyBounds>) -> impl IntoView {
    let weekday = date_of(i.jalali)
        .map(|d| weekday_name(d.weekday()))
        .unwrap_or("");
    let l = look(&i, policy);
    let act = action(&i);
    view! {
        <div class="pitem" style=format!("--i: {}", n.min(14))>
            <span class=format!("ptile {}", l.tint) aria-hidden="true"><Icon d=l.icon/></span>
            <A href=day_href(i.jalali) scroll=false attr:class="pmain" attr:title="جزئیات روز">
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
        "مشکلی نیست".to_string()
    } else {
        format!("{} مورد نیاز به اقدام دارد", num(open))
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
        "همه روزهای این دوره حساب شده‌اند.".to_string()
    } else if out.is_empty() {
        "تا این‌ها حل نشوند، تراز دوره کامل نیست.".to_string()
    } else {
        let days: Vec<String> = out.iter().map(|j| day_month(*j)).collect();
        let list = match days.as_slice() {
            [one] => one.clone(),
            [rest @ .., last] => format!("{} و {last}", rest.join("، ")),
            [] => String::new(),
        };
        format!("تا این‌ها حل نشوند، تراز دوره کامل نیست؛ {list} هنوز حساب نشده.")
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
                <span class="pdone-ico" aria-hidden="true"><Icon d=ICON_DONE/></span>
                <span class="v">"همه‌چیز مرتب است"</span>
                <span class="sub">"این دوره تردد ناقص، مرخصی نامعتبر یا درخواست ردشده ندارد."</span>
            </div>
        })}
        {has_punches.then(|| view! {
            <section class="pgroup" class:hidden=move || filter.get() == Filter::Requests>
                <div class="cap">"ترددها"</div>
                <div class="grp">{punch_items}</div>
            </section>
        })}
        {has_requests.then(|| view! {
            <section class="pgroup" class:hidden=move || filter.get() == Filter::Punches>
                <div class="cap">"درخواست‌ها"</div>
                <div class="grp">{request_items}</div>
            </section>
        })}
    }
}
