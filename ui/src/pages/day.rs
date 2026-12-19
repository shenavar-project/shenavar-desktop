//! One day beside the calendar (`month::Month`): the timeline, every term of the formula, the
//! inputs, the system's own figures, and requests for the day.

use domain::Minutes;
use dto::{Approval, DayDetailDto, DayState, LeaveKind, PunchKind};
use leptos::prelude::*;
use leptos_router::components::A;

use crate::app::{Icon, ctx};
use crate::fields::Select;
use crate::format::{balance, clock, jalali_path, long_date, num, result_text, span};
use crate::noted::NotedTimes;
use crate::send;
use crate::status::{approval_class, approval_text, day_reason, issue_line, kind_text};
use domain::Date;

const ICON_CLOSE: &str = "M6 6l12 12M18 6L6 18";

/// The day's presence on the timeline (the punches that count: rejected ones ignored, the noted
/// times when the day uses them), as `rules` counts it: wherever more Ins than Outs have
/// happened. Overlapping punches are one interval, not empty pairs (a manual In after the
/// device's In, an Out at the same minute), and the interval keeps the unapproved mark of any
/// punch in it. Also the time of an unpaired punch, if any.
fn pairs(d: &DayDetailDto) -> (Vec<(Minutes, Minutes, bool)>, Option<Minutes>) {
    let source = if d.day.noted { &d.noted } else { &d.punches };
    presence(source)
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

/// A `<details>` section of the day panel: remembers whether it was left open or closed
/// (`app::set_day_section`), so the next day opens it the same way.
fn remember(name: &'static str) -> impl Fn(web_sys::Event) + Clone + 'static {
    move |e| {
        if let Some(d) = e
            .target()
            .and_then(|t| wasm_bindgen::JsCast::dyn_into::<web_sys::HtmlDetailsElement>(t).ok())
        {
            crate::app::set_day_section(name, d.open());
        }
    }
}

/// The day's panel; its X goes to `close` (the calendar alone).
/// `motion` is the panel's entrance (`month::Month` picks it): `enter` slides it in, `switch`
/// and `fade` bring another day's details in, `""` none (the same day, after a sync).
/// `kind` is the request the address asked for (`/day/…?kind=daily`, the right-click menu's
/// forms), the form's first kind.
pub fn panel(
    d: DayDetailDto,
    close: String,
    motion: &'static str,
    kind: Option<crate::pages::leaves::Kind>,
) -> impl IntoView {
    let pol = d.policy;
    let day = d.day.clone();
    let title = match day.state {
        // Late with no leave: its own figure, and the whole day in the balance until one is filed.
        DayState::Complete {
            breakdown,
            counted: Some(c),
        } => format!(
            "{} · در تراز {}",
            result_text(breakdown.result),
            result_text(c.result)
        ),
        DayState::Complete { breakdown, .. } => result_text(breakdown.result),
        DayState::Incomplete { reason, .. } => format!("ناقص: {}", day_reason(&day, reason)),
        DayState::DailyLeave => format!("مرخصی {}", crate::status::whole_day_name(day.leave)),
        DayState::Off => match &day.holiday {
            Some(h) => format!("{}: {h}", kind_text(day.kind)),
            None => kind_text(day.kind).into(),
        },
        DayState::InProgress => "در جریان".into(),
        DayState::Future => "هنوز نرسیده".into(),
        DayState::Unknown => "نامشخص".into(),
    };

    // Timeline from 08:00 (or earlier) to 17:00 (or later).
    let (prs, lone) = pairs(&d);
    let first = prs.first().map(|p| p.0).or(lone).unwrap_or(pol.float_start);
    let last = prs.last().map(|p| p.1).or(lone).unwrap_or(pol.float_end);
    let lo = (first.min(pol.float_start).0 / 60) * 60;
    let hi = (last.max(pol.float_end).0 + 59) / 60 * 60;
    let width = f64::from((hi - lo).max(60));
    let pos = move |m: Minutes| format!("{:.2}%", f64::from(m.0 - lo) / width * 100.0);
    let len = move |a: Minutes, b: Minutes| format!("{:.2}%", f64::from((b - a).0) / width * 100.0);
    let ticks: Vec<i32> = (lo / 60..=hi / 60).step_by(2).collect();

    let leaves = d.leaves.clone();
    let editing: RwSignal<Option<crate::pages::leaves::Replace>> = RwSignal::new(None);
    let hourly: Vec<(Minutes, Minutes, Approval)> = leaves
        .iter()
        .filter_map(|l| match l.kind {
            LeaveKind::Hourly { start, end } if l.status != Approval::Rejected => {
                Some((start, end, l.status))
            }
            _ => None,
        })
        .collect();

    // The terms the formula takes off, on the timeline: L from core start to the first
    // presence, E from the last presence to core end.
    let (late, early) = match day.state {
        DayState::Complete { breakdown: b, .. }
        | DayState::Incomplete {
            counted: Some(b), ..
        } => (b.late, b.early),
        _ => (Minutes::ZERO, Minutes::ZERO),
    };
    // An incomplete past day shows what the balance counted for it (asked 1405/09/25): only its
    // whole pairs, or the day without the leave that doesn't fit.
    let counted = match day.state {
        DayState::Incomplete {
            reason,
            counted: Some(_),
        } => Some(reason),
        _ => None,
    };

    let window = format!("{} تا {}", clock(pol.count_from), clock(pol.count_until));
    let limited = (pol.count_from, pol.count_until) != (Minutes::ZERO, Minutes::hm(24, 0));
    // Entered after the core start with no leave (1405/09/25): the balance takes the whole day.
    let absent = match day.state {
        DayState::Complete {
            counted: Some(c), ..
        } => Some(c),
        _ => None,
    };
    let calc = match day.state {
        DayState::Complete { breakdown: b, .. }
        | DayState::Incomplete {
            counted: Some(b), ..
        } => Some(view! {
            {counted.map(|r| view! {
                <div class="row"><span class="st" style="color: var(--label)"><span class="dot missing"></span>{if r == dto::IncompleteReason::InvalidLeave {
                    "تا درست شود، این روز بدون مرخصی‌ای که جور نیست در تراز است".to_string()
                } else {
                    format!("{}؛ تا درست شود فقط جفت‌های کامل حساب می‌شوند. ترددی که جفت ندارد چیزی اضافه نمی‌کند و تأخیر و تعجیل حدس زده نمی‌شود.", day_reason(&day, r))
                }}</span></div>
            })}
            <div class="row"><span>{if limited { format!("حضور (از هر ورود تا خروجش، {window})") } else { "حضور (از هر ورود تا خروجش)".to_string() }}</span><span class="v">{span(b.presence)}</span></div>
            {(b.outside > Minutes::ZERO).then(|| view! {
                <div class="row outside-row" title="ورود پیش از شروع یا خروج پس از پایان این بازه حساب نمی‌شود">
                    <span class="st" style="color: var(--label)"><span class="dot missing"></span>{format!("بیرون از {window} (حساب نشد)")}</span>
                    <span class="v sub">{span(b.outside)}</span>
                </div>
            })}
            {(b.bridged > Minutes::ZERO).then(|| view! {
                <div class="row" title="رفتن و برگشتن در این مدت حساب نمی‌شود؛ جزو حضور است">
                    <span class="sub">{format!("شامل فاصله‌های کوتاه (تا {}، حضور حساب شد)", span(pol.gap_free))}</span>
                    <span class="v sub">{span(b.bridged)}</span>
                </div>
            })}
            <div class="row"><span>"+ مرخصی ساعتی (حضور حساب می‌شود)"</span><span class="v">{span(b.leave)}</span></div>
            <div class="row">
                <span class="st" style="color: var(--label)"><span class="dot core-deficit"></span>{format!("− تأخیر بعد از {} (L، دوباره کم می‌شود)", clock(pol.core_start))}</span>
                <span class="v">{span(b.late)}</span>
            </div>
            <div class="row">
                <span class="st" style="color: var(--label)"><span class="dot core-deficit"></span>{format!("− خروج قبل از {} (E، دوباره کم می‌شود)", clock(pol.core_end))}</span>
                <span class="v">{span(b.early)}</span>
            </div>
            <div class="row tot"><span>"= کارکرد"</span><span class="v">{span(b.worked)}</span></div>
            {(b.doubled > Minutes::ZERO).then(|| view! {
                <div class="row" title="بعد از شروع ساعت ثابت آمده‌ای یا پیش از پایانش رفته‌ای">
                    <span class="st" style="color: var(--label)"><span class="dot core-deficit"></span>"+ کسری ساعت ثابت، دوباره"</span>
                    <span class="v">{span(b.doubled)}</span>
                </div>
            })}
            <div class="row tot">
                <span>{if b.doubled > Minutes::ZERO {
                    format!("لازم − کارکرد + کسری دوباره = {} − {} + {}", span(pol.required), span(b.worked), span(b.doubled))
                } else {
                    format!("لازم − کارکرد = {} − {}", span(pol.required), span(b.worked))
                }}</span>
                <span class="v">{result_text(b.result)}</span>
            </div>
            {absent.map(|c| view! {
                <div class="row tot" title="تا مرخصی بگیری، این روز مثل روز غایب حساب می‌شود (تنظیمات ← قوانین)">
                    <span class="st" style="color: var(--label)"><span class="dot core-deficit"></span>{format!("در تراز: ورود بعد از {} بدون مرخصی، کل روز", clock(pol.core_start))}</span>
                    <span class="v">{result_text(c.result)}</span>
                </div>
            })}
            // The shortage as the system reports it: the fixed day filled, evening overtime not
            // covering a late arrival (asked 1405/09/11). `result` above is the day's تراز, with
            // the doubling on the same fixed-day shortage when that rule is on.
            <div class="row" title=format!("حضور بین {} تا {} از کارکرد لازم کمتر است؛ اضافه‌کار بیرون این بازه پوششش نمی‌دهد", clock(pol.float_start), clock(pol.float_end))>
                <span>"کسری"</span>
                <span class="v">{span(b.deficit)}</span>
            </div>
        }),
        _ => None,
    };
    // The day's own figure: the system doesn't charge a late day as absent.
    let ours = match day.state {
        DayState::Complete { breakdown, .. }
        | DayState::Incomplete {
            counted: Some(breakdown),
            ..
        } => Some(breakdown.result),
        // A whole-day leave's result is 0 (the rules), so it has a figure to compare too.
        DayState::DailyLeave => Some(Minutes::ZERO),
        _ => None,
    };
    let show_calc = ours.is_some() || d.system.is_some();
    // Ours against the system's own daily result (gross deficit and overtime, netted here).
    let compare = {
        let net = d.system.map(|s| s.deficit - s.overtime);
        let (cls, word) = match (ours, net) {
            (Some(o), Some(n)) if o == n => ("approved", "یکسان"),
            // The system counts only what is approved: a pending request explains the gap.
            (Some(_), Some(_)) if day.provisional => ("pending", "در انتظار تأیید"),
            (Some(_), Some(_)) => ("deficit", "فرق دارد"),
            (_, None) => ("missing", "سامانه هنوز حساب نکرده"),
            (None, Some(_)) => ("missing", "شناور حساب نکرده"),
        };
        let differs = cls == "deficit";
        view! {
            <div class="row">
                <span style="display: flex; gap: 16px; flex-wrap: wrap">
                    <span>"شناور: " <b>{ours.map_or_else(|| "–".to_string(), result_text)}</b></span>
                    <span>"سامانه: " <b>{net.map_or_else(|| "داده‌ای نیست".to_string(), result_text)}</b></span>
                </span>
                <span class="st"><span class=format!("dot {cls}")></span>{word}</span>
            </div>
            {differs.then(|| view! {
                <div class="row"><span class="diff">"اگر فکر می‌کنی شناور اشتباه کرده، گزارش بفرست."</span>
                <A href="/settings" attr:class="btn">"ارسال گزارش…"</A></div>
            })}
        }
    };
    let system = d.system.map(|s| {
        view! {
            <details class="more" open=crate::app::saved_day_section("system")
                on:toggle=remember("system")>
                <summary>"جزئیات سامانه"</summary>
                <div class="grp">
                    <div class="row"><span class="k">"حضور"</span><span class="v">{span(s.presence)}</span></div>
                    <div class="row"><span class="k">"مرخصی"</span><span class="v">{span(s.leave)}</span></div>
                    {(s.mission > Minutes::ZERO).then(|| view! { <div class="row"><span class="k">"مأموریت"</span><span class="v">{span(s.mission)}</span></div> })}
                    <div class="row"><span class="k">"اضافه‌کار"</span><span class="v">{span(s.overtime)}</span></div>
                    <div class="row"><span class="k">"کسری"</span><span class="v">{span(s.deficit)}</span></div>
                    <div class="row"><span>"خالص (کسری − اضافه‌کار)"</span><span class="v"><span class="ltr">{balance(s.deficit - s.overtime)}</span></span></div>
                </div>
            </details>
        }
    });

    // Where the day's figures come from.
    let source = if day.noted {
        Some((
            "missing noted",
            "از یادداشت خودت؛ سامانه هنوز تردد این روز را ندارد",
        ))
    } else if day.provisional {
        Some((
            "pending",
            "تردد تأییدنشده دارد؛ حساب شده و فقط تأیید سرپرست مانده",
        ))
    } else if d.punches.iter().any(|p| p.status == Approval::Approved) {
        Some(("approved", "از ترددهای سامانه، تأییدشده"))
    } else if !d.punches.is_empty() {
        Some(("rejected", "ترددهای این روز در سامانه رد شده‌اند"))
    } else {
        None
    };
    let issues = day.issues.clone();
    let noted_in = d
        .noted
        .iter()
        .find(|p| p.kind == PunchKind::In)
        .map(|p| p.at);
    let noted_out = d
        .noted
        .iter()
        .find(|p| p.kind == PunchKind::Out)
        .map(|p| p.at);
    let sys_in = d
        .punches
        .iter()
        .find(|p| p.kind == PunchKind::In && p.status != dto::Approval::Rejected)
        .map(|p| p.at);
    let sys_out = d
        .punches
        .iter()
        .find(|p| p.kind == PunchKind::Out && p.status != dto::Approval::Rejected)
        .map(|p| p.at);
    let today = day.is_today;
    let now = crate::app::ctx()
        .status
        .get_untracked()
        .and_then(Result::ok)
        .map(|s| s.now);
    // A remote day computed from noted times, in and out: they can go to the system as two
    // manual punches. (Not an office day: its device punch arrives on its own.)
    let remote_pair = (day.noted && day.kind == dto::DayKind::Telework)
        .then_some(())
        .and(noted_in.zip(noted_out))
        .map(|(a, b)| {
            let date = day.date;
            let punch = move |at, kind| dto::RequestDto::ManualPunch {
                date,
                at,
                kind,
                note: "دورکاری".into(),
            };
            vec![punch(a, PunchKind::In), punch(b, PunchKind::Out)]
        });
    // New requests for this day, prefilled.
    let path = jalali_path(day.jalali);
    let workday = matches!(day.kind, dto::DayKind::Work | dto::DayKind::Telework);
    let lone_dir = match day.state {
        DayState::Incomplete { .. } if lone.is_some() => "&dir=out",
        _ => "",
    };
    let path2 = path.clone();
    let links = move || {
        if !workday {
            return ().into_any();
        }
        let path = path2.clone();
        let link = |q: String, label: &'static str| {
            view! { <A href=format!("/requests?{q}") attr:class="btn">{label}</A> }
        };
        // Every kind of leave the system files in one pull-down: one click to the form with its
        // type chosen. Overtime permits only where the system takes them.
        let status = ctx().status.get_untracked().and_then(Result::ok);
        let overtime = status.as_ref().is_none_or(|s| s.can_overtime);
        let navigate = leptos_router::hooks::use_navigate();
        let leave_path = path.clone();
        view! {
            <details class="more" open=crate::app::saved_day_section("requests")
                on:toggle=remember("requests")>
                <summary>"درخواست برای این روز"</summary>
                <div style="display: flex; flex-wrap: wrap; gap: 6px">
                    {link(format!("kind=punch&date={path}{lone_dir}"), "ورود و خروج دستی")}
                    <Select id="day-leave" label="مرخصی برای این روز" menu="مرخصی"
                        options=crate::pages::leaves::leave_menu(status.as_ref())
                        value=String::new()
                        on_change=Callback::new(move |kind: String| {
                            navigate(&format!("/requests?kind={kind}&date={leave_path}"), Default::default());
                        })/>
                    {overtime.then(|| link(format!("kind=overtime&date={path}"), "مجوز اضافه‌کار"))}
                </div>
            </details>
        }
        .into_any()
    };
    // Settings → «آزمایشی»: the form itself, right here, instead of a link to its screen. It
    // starts as the kind the address asked for, else a manual entry/exit (the day's missing one
    // first), and its chips change the kind.
    let exp = crate::app::ctx().exp;
    let prefill = crate::pages::leaves::Prefill {
        kind: Some(kind.unwrap_or(crate::pages::leaves::Kind::Punch)),
        date: path.clone(),
        ..Default::default()
    };
    let request_links = move || {
        if !workday {
            return ().into_any();
        }
        if exp.get().requests_in_calendar {
            view! {
                <details class="more" open=crate::app::saved_day_section("requests")
                    on:toggle=remember("requests")>
                    <summary>"درخواست برای این روز"</summary>
                    <crate::pages::leaves::RequestForm prefill=prefill.clone() compact=true/>
                </details>
            }
            .into_any()
        } else {
            links()
        }
    };
    let noted_section = ((d.can_note && !d.note_readonly) || !d.noted.is_empty()).then(|| {
        let date = day.date;
        let label = if day.kind == dto::DayKind::Telework {
            "ورود و خروج این روز دورکاری؛ وقتی به سامانه وصل شدی، از همین‌جا بفرستشان"
        } else if today {
            "ورود و خروج امروز، تا ترددت به سامانه برسد"
        } else {
            "ورود و خروج این روز، برای وقتی سامانه ترددی برایش ندارد"
        };
        view! {
            <details class="more" open=crate::app::saved_day_section("noted")
                on:toggle=remember("noted")>
                <summary>"ساعت‌های یادداشت‌شده"</summary>
                <div class="grp">
                    {(!d.punches.is_empty() && !d.noted.is_empty()).then(|| view! {
                        <div class="row"><span class="sub">"سامانه ترددهای این روز را دارد؛ این ساعت‌ها دیگر حساب نمی‌شوند."</span></div>
                    })}
                    {remote_pair.clone().map(|reqs| view! {
                        <div class="row">
                            <span class="sub">"دورکاری در سامانه ثبت نشده."</span>
                            <button class="btn pri" type="button"
                                on:click=move |_| {
                                    send::confirm("ثبت دورکاری در سامانه", reqs.clone());
                                }>
                                "ثبت در سامانه…"
                            </button>
                        </div>
                    })}
                    {if d.can_note && !d.note_readonly {
                        view! {
                            <NotedTimes date=date arrival=noted_in departure=noted_out
                                arrival_locked=sys_in departure_locked=sys_out
                                now=if today { now } else { None } label=label/>
                        }.into_any()
                    } else {
                        d.noted.iter().map(|p| view! {
                            <div class="row">
                                <span>{if p.kind == PunchKind::In { "ورود" } else { "خروج" }}</span>
                                <span class="v">{clock(p.at)}</span>
                            </div>
                        }).collect_view().into_any()
                    }}
                </div>
            </details>
        }
    });
    let inputs = (!d.punches.is_empty() || !leaves.is_empty()).then(|| view! {
        <details class="more" open=crate::app::saved_day_section("inputs")
            on:toggle=remember("inputs")>
            <summary>"ترددها و مرخصی‌ها در سامانه"</summary>
            <div class="grp">
                {d.punches.iter().map(|p| {
                    // Only a manual punch still waiting is a request of the user's own: a
                    // mission's ends are edited as the mission («درخواست‌های من»), and the
                    // device's punches are never requests.
                    let pending = p.status == dto::Approval::Pending && p.source == dto::PunchSource::Manual;
                    let replace = crate::pages::leaves::Replace::punch(day.date, p.at, p.kind);
                    let withdraw = dto::RequestDto::WithdrawPunch { date: day.date, at: p.at, kind: p.kind };
                    view! {
                        <div class="row">
                            <span>{format!("{} {}", if p.kind == PunchKind::In { "ورود" } else { "خروج" }, clock(p.at))}{match p.source { dto::PunchSource::Manual => " · دستی", dto::PunchSource::Unlisted => " · دستی، در گزارش سامانه نیست", dto::PunchSource::Mission => " · ماموریت دورکاری", _ => "" }}</span>
                            <span class="req-end">
                                <span class="st"><span class=format!("dot {}", approval_class(p.status))></span>{approval_text(p.status)}</span>
                                {pending.then(|| view! {
                                    <span class="req-acts">
                                        <button class="btn sm" type="button" on:click=move |_| editing.set(Some(replace.clone()))>"ویرایش"</button>
                                        <button class="btn sm danger" type="button" on:click=move |_| { crate::send::confirm("حذف درخواست از سامانه".to_string(), vec![withdraw.clone()]); }>"حذف"</button>
                                    </span>
                                })}
                            </span>
                        </div>
                    }
                }).collect_view()}
                {d.punches.iter().any(|p| p.source == dto::PunchSource::Unlisted).then(|| view! {
                    <div class="row fold-row unlisted-note" role="status">
                        <span class="sub">"درخواست این تردد در بایگانی «تأییدشده» است، ولی در گزارش تردد سامانه نیست. شاید سامانه عوضش کرده یا حذفش کرده؛ یک بار خودت در سامانه نگاهش کن. تا وقتی در گزارش نیاید، در انتظار حساب می‌شود."</span>
                    </div>
                })}
                {leaves.iter().map(|l| {
                    // A day of a multi-day leave (`id@date`) is one request with the other
                    // days: it is edited or withdrawn whole, from «درخواست‌های من», where the
                    // row names every day it takes with it.
                    let pending = l.status == dto::Approval::Pending && !l.id.contains('@');
                    let base = l.id.clone();
                    let replace = crate::pages::leaves::Replace::leave_until(&base, day.date, None, l.kind);
                    let withdraw = dto::RequestDto::WithdrawLeave { id: base.clone(), date: day.date, until: None };
                    view! {
                        <div class="row">
                            <span>{match l.kind {
                                LeaveKind::Hourly { start, end } => format!("مرخصی ساعتی {} تا {}", clock(start), clock(end)),
                                k @ (LeaveKind::Daily | LeaveKind::Sick | LeaveKind::Women | LeaveKind::Unpaid) => {
                                    format!("مرخصی {}", crate::status::whole_day_name(Some(k)))
                                }
                                LeaveKind::Unknown => "مرخصی نامشخص".into(),
                            }}</span>
                            <span class="req-end">
                                <span class="st"><span class=format!("dot {}", approval_class(l.status))></span>{approval_text(l.status)}</span>
                                {pending.then(|| view! {
                                    <span class="req-acts">
                                        {replace.clone().map(|r| view! { <button class="btn sm" type="button" on:click=move |_| editing.set(Some(r.clone()))>"ویرایش"</button> })}
                                        <button class="btn sm danger" type="button" on:click=move |_| { crate::send::confirm("حذف درخواست از سامانه".to_string(), vec![withdraw.clone()]); }>"حذف"</button>
                                    </span>
                                })}
                            </span>
                        </div>
                    }
                }).collect_view()}
            </div>
        </details>
    });
    let has_timeline = !prs.is_empty() || lone.is_some() || !hourly.is_empty();
    let zones = [
        (pol.float_start, pol.core_start, "شناور".to_string()),
        (
            pol.core_start,
            pol.core_end,
            if pol.core_double {
                "ساعت ثابت · کسری دو برابر"
            } else {
                "ساعت ثابت"
            }
            .to_string(),
        ),
        (pol.core_end, pol.float_end, "شناور".to_string()),
    ];
    let first_presence = prs.first().map(|p| p.0);
    let last_presence = prs.last().map(|p| p.1);

    view! {
        <section class=format!("day-panel {motion}") aria-label=long_date(day.jalali, day.weekday)>
            <div class="tb">
                <span class="tbt">"جزئیات روز"</span>
                <div class="tbg glass">
                    <A href=close scroll=false attr:class="tbb" attr:aria-label="بستن جزئیات" attr:title="بستن"><Icon d=ICON_CLOSE/></A>
                </div>
            </div>
            <div class="day-body">
                <header class="stack" style="gap: 2px">
                    <span class="sub">{format!("{} · {}", long_date(day.jalali, day.weekday), kind_text(day.kind))}</span>
                    <h2 class="lt">{title}</h2>
                    {source.map(|(cls, text)| view! { <span class="st"><span class=format!("dot {cls}")></span>{text}</span> })}
                </header>

                {(!issues.is_empty()).then(|| view! {
                    <details class="more" open=crate::app::saved_day_section("issues")
                        on:toggle=remember("issues")>
                        <summary>"مشکلات"</summary>
                        <div class="grp">{issues.into_iter().map(|i| {
                            let text = match (i, day.first_in) {
                                // Asked 1405/09/25: an entry after the core start needs a leave, whatever else.
                                (dto::IssueKind::LateEntry, Some(f)) => format!(
                                    "ورود {} بعد از {} است: این روز مرخصی می‌خواهد.",
                                    clock(f),
                                    clock(pol.core_start)
                                ),
                                _ => issue_line(i, &day),
                            };
                            view! { <div class="row"><span>{text}</span></div> }
                        }).collect_view()}</div>
                    </details>
                })}

                {has_timeline.then(|| view! {
                    <details class="more" open=crate::app::saved_day_section("timeline")
                        on:toggle=remember("timeline")>
                        <summary>{format!("تایم‌لاین {} تا {}", num(lo / 60), num(hi / 60))}</summary>
                        <div class="grp" style="padding-bottom: 10px">
                            <div class="zones" aria-hidden="true">
                                {zones.into_iter().map(|(a, b, label)| view! {
                                    <span style=format!("inset-inline-start: {}; width: {}", pos(a), len(a, b))>{label}</span>
                                }).collect_view()}
                            </div>
                            <div class="tl" role="img" aria-label="حضور در طول روز">
                                <div class="core" style=format!("inset-inline-start: {}; width: {}", pos(pol.core_start), len(pol.core_start, pol.core_end))></div>
                                // Before the window and after it: time there doesn't count.
                                {(pol.count_from.0 > lo).then(|| view! {
                                    <div class="off-window" style=format!("inset-inline-start: 0; width: {}", len(Minutes(lo), pol.count_from)) title=format!("پیش از {} حساب نمی‌شود", clock(pol.count_from))></div>
                                })}
                                {(pol.count_until.0 < hi).then(|| view! {
                                    <div class="off-window" style=format!("inset-inline-start: {}; width: {}", pos(pol.count_until), len(pol.count_until, Minutes(hi))) title=format!("پس از {} حساب نمی‌شود", clock(pol.count_until))></div>
                                })}
                                {prs.iter().enumerate().map(|(n, &(a, b, pending))| view! {
                                    <div class=if pending { "bar presence unapproved" } else { "bar presence" } style=format!("inset-inline-start: {}; width: {}; --i: {n}", pos(a), len(a, b)) title=if pending { format!("{} تا {} · تأییدنشده، حساب شده", clock(a), clock(b)) } else { format!("{} تا {}", clock(a), clock(b)) }></div>
                                }).collect_view()}
                                {hourly.iter().map(|&(a, b, s)| view! {
                                    <div class=if s == Approval::Pending { "bar leave unapproved" } else { "bar leave" } style=format!("inset-inline-start: {}; width: {}", pos(a), len(a, b)) title=format!("مرخصی {} تا {}", clock(a), clock(b))></div>
                                }).collect_view()}
                                {(late > Minutes::ZERO).then(|| first_presence.map(|f| view! {
                                    <div class="bar penalty" style=format!("inset-inline-start: {}; width: {}", pos(pol.core_start), len(pol.core_start, f)) title=format!("تأخیر L {}", span(late))></div>
                                })).flatten()}
                                {(early > Minutes::ZERO).then(|| last_presence.map(|l| view! {
                                    <div class="bar penalty" style=format!("inset-inline-start: {}; width: {}", pos(l), len(l, pol.core_end)) title=format!("زودرفتن E {}", span(early))></div>
                                })).flatten()}
                                {lone.map(|a| view! { <div class="bar missing" style=format!("inset-inline-start: {}; width: 3px", pos(a)) title="تردد بی‌جفت"></div> })}
                                <div class="ticks">{ticks.into_iter().map(|h| view! { <span style=format!("inset-inline-start: {}", pos(Minutes::hm(h, 0)))>{num(h)}</span> }).collect_view()}</div>
                            </div>
                            <div class="axis-legend" style="border-top: 1px solid var(--sep)">
                                <span class="st"><span class="dot presence"></span>"حضور"</span>
                                <span class="st"><span class="dot leave"></span>"مرخصی ساعتی"</span>
                                <span class="st"><span class="dot core-deficit"></span>"کسری ساعت ثابت"</span>
                                <span class="st"><span class="dot unapproved"></span>"تأییدنشده (حساب شده)"</span>
                                <span class="st"><span class="dot missing"></span>"بی‌جفت"</span>
                            </div>
                        </div>
                    </details>
                })}

                {noted_section}

                {show_calc.then(|| view! {
                    <details class="more" open=crate::app::saved_day_section("calc")
                        on:toggle=remember("calc")>
                        <summary>"محاسبه"</summary>
                        <div class="grp">
                            {calc}
                            {compare}
                        </div>
                    </details>
                })}
                {system}

                {inputs}
                {move || editing.get().map(|r| {
                    let pf = prefill_for_replace(&r, day.date);
                    view! {
                        <div class="grp" style="margin-bottom: 8px">
                            <crate::pages::leaves::RequestForm prefill=pf compact=true/>
                            <div class="row"><button class="btn" type="button" on:click=move |_| editing.set(None)>"بستن"</button></div>
                        </div>
                    }
                })}
                // While a pending request is being edited above, its form stands in for these.
                {move || editing.with(Option::is_none).then(&request_links)}
            </div>
        </section>
    }
}

/// Build a form prefill from a pending request being edited in the day panel.
fn prefill_for_replace(
    r: &crate::pages::leaves::Replace,
    date: Date,
) -> crate::pages::leaves::Prefill {
    use crate::pages::leaves::Kind;
    let mut p = crate::pages::leaves::Prefill {
        date: crate::format::jalali_path(date.jalali()),
        ..Default::default()
    };
    match &r.was {
        dto::RequestDto::ManualPunch { at, kind, .. } => {
            p.kind = Some(Kind::Punch);
            if *kind == dto::PunchKind::In {
                p.from = crate::format::latin(&crate::format::clock(*at));
            } else {
                p.to = crate::format::latin(&crate::format::clock(*at));
            }
        }
        dto::RequestDto::HourlyLeave { start, end, .. } => {
            p.kind = Some(Kind::Hourly);
            p.from = crate::format::latin(&crate::format::clock(*start));
            p.to = crate::format::latin(&crate::format::clock(*end));
        }
        dto::RequestDto::DailyLeave { until, .. } => {
            p.kind = Some(Kind::Daily);
            if let Some(u) = until {
                p.until = crate::format::jalali_path(u.jalali());
            }
        }
        dto::RequestDto::SickLeave { until, .. } => {
            p.kind = Some(Kind::Sick);
            if let Some(u) = until {
                p.until = crate::format::jalali_path(u.jalali());
            }
        }
        dto::RequestDto::WomenLeave { until, .. } => {
            p.kind = Some(Kind::Women);
            if let Some(u) = until {
                p.until = crate::format::jalali_path(u.jalali());
            }
        }
        dto::RequestDto::OvertimePermit { start, end, .. } => {
            p.kind = Some(Kind::Overtime);
            p.from = crate::format::latin(&crate::format::clock(*start));
            p.to = crate::format::latin(&crate::format::clock(*end));
        }
        dto::RequestDto::Mission { start, end, .. } => {
            p.kind = Some(Kind::Mission);
            p.from = crate::format::latin(&crate::format::clock(*start));
            p.to = crate::format::latin(&crate::format::clock(*end));
        }
        _ => {}
    }
    p.replace = Some(r.clone());
    p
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
