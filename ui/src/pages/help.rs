//! Help, after the Guide artboard: how a day is calculated (the day's zones, the formula as
//! terms), «امتحان کن» (the hours and the timeline, `simulator::Playground`), the required
//! examples as a table, what the app's marks and status colors mean, how a request is made and
//! sent, hourly leave, overlapping punches and incomplete days, the questions that come up, and
//! the app. The times come from the policy in effect and the examples are worked by `rules` (the
//! `help` command), so nothing here can drift from the calculation; the marks are drawn with the
//! app's own icons (`app::Icon`), not copied pictures.

use dto::{DayState, ExampleDto, HelpDto, LeaveKind, PunchKind};
use leptos::prelude::*;
use leptos_router::components::A;

use crate::api;
use crate::app::{Icon, Toolbar, ctx, fetch, show};
use crate::format::{clock, num, result_text, span, weekday_name};
use crate::pages::simulator::Playground;
use crate::status::reason_text;

/// A check: what the review says before sending.
const ICON_CHECK: &str = "M5 12l5 5 9-10";

#[component]
pub fn Help() -> impl IntoView {
    let help = fetch(api::help);
    // A link to `/help#try` (the old `/simulator` route redirects there) scrolls to the playground once it's there.
    let location = leptos_router::hooks::use_location();
    Effect::new(move |_| {
        if help.get().is_some() && location.hash.get() == "#try" {
            request_animation_frame(|| {
                if let Some(el) = web_sys::window()
                    .and_then(|w| w.document())
                    .and_then(|d| d.get_element_by_id("try"))
                {
                    el.scroll_into_view();
                }
            });
        }
    });
    view! {
        <Toolbar title="راهنما".into()>
            <button class="tbb" type="button" on:click=|_| crate::tour::open(crate::tour::Kind::Welcome)>
                <Icon d=crate::app::ICON_INFO/>"آشنایی با شناور"
            </button>
        </Toolbar>
        <div class="body help">{show(help, view)}</div>
    }
}

/// A term of the formula, as a chip; `sum` is the one it comes to.
fn term(text: String, sum: bool, i: usize) -> impl IntoView {
    view! { <span class=if sum { "term sum" } else { "term" } style=format!("--i: {i}")>{text}</span> }
}

fn op(text: &'static str, i: usize) -> impl IntoView {
    view! { <span class="op" style=format!("--i: {i}")>{text}</span> }
}

/// One of the app's marks, with what it is for: the button itself, not a picture of it.
fn mark(icon: &'static str, name: &'static str, line: &str, i: usize) -> impl IntoView {
    view! {
        <span class="mark" style=format!("--i: {i}")>
            <Icon d=icon/>
            <span class="stack" style="gap: 1px; min-width: 0">
                <span class="t">{name}</span>
                <span class="d">{line.to_string()}</span>
            </span>
        </span>
    }
}

/// A status color: its dot, its name and what it says about a day.
fn color(dot: &'static str, name: &'static str, line: &str, i: usize) -> impl IntoView {
    view! {
        <span class="mark color" style=format!("--i: {i}")>
            <span class=format!("dot {dot}")></span>
            <span class="stack" style="gap: 1px; min-width: 0">
                <span class="t">{name}</span>
                <span class="d">{line.to_string()}</span>
            </span>
        </span>
    }
}

/// A step of a request: its mark, its name, and what happens there.
fn step(icon: &'static str, name: &'static str, line: &str, i: usize) -> impl IntoView {
    view! {
        <span class="step" style=format!("--i: {i}")>
            <span class="step-ico"><Icon d=icon/></span>
            <span class="stack" style="gap: 2px; min-width: 0">
                <span class="t">{format!("{}. {name}", num(i as i32 + 1))}</span>
                <span class="d">{line.to_string()}</span>
            </span>
        </span>
    }
}

fn example_row(e: ExampleDto) -> impl IntoView {
    let times: Vec<String> = {
        let mut ps = e.punches.clone();
        ps.sort_by_key(|p| p.at);
        let mut out = Vec::new();
        let mut open = None;
        for p in ps {
            match (p.kind, open) {
                (PunchKind::In, _) => open = Some(p.at),
                (PunchKind::Out, Some(a)) => {
                    out.push(format!("{} تا {}", clock(a), clock(p.at)));
                    open = None;
                }
                (PunchKind::Out, None) => out.push(format!("؟ تا {}", clock(p.at))),
            }
        }
        if let Some(a) = open {
            out.push(format!("{} تا ؟", clock(a)));
        }
        out
    };
    let leave = match e.leave {
        Some(LeaveKind::Hourly { start, end }) => {
            Some(format!("مرخصی {} تا {}", clock(start), clock(end)))
        }
        _ => None,
    };
    let cells = match e.state {
        DayState::Complete { breakdown: b, .. } => {
            let cls = if b.result > domain::Minutes::ZERO {
                if b.late + b.early > domain::Minutes::ZERO {
                    "core-deficit"
                } else {
                    "deficit"
                }
            } else {
                "approved"
            };
            view! {
                <td>{span(b.presence + b.leave)}</td>
                <td>{span(b.late)}</td>
                <td>{span(b.early)}</td>
                <td>{span(b.worked)}</td>
                <td><span class="st" style="color: var(--label)"><span class=format!("dot {cls}")></span>{result_text(b.result)}</span></td>
            }
            .into_any()
        }
        DayState::Incomplete { reason, .. } => view! {
            <td colspan="4" class="sub">{format!("{}: تا درست شود، فقط جفت‌های کامل در تراز است", reason_text(reason))}</td>
            <td><span class="st" style="color: var(--label)"><span class="dot missing"></span>"ناقص"</span></td>
        }
        .into_any(),
        _ => view! { <td colspan="5"></td> }.into_any(),
    };
    view! {
        <tr>
            <td>
                <span class="stack" style="gap: 1px">
                    <span>{times.join(" و ")}</span>
                    {leave.map(|l| view! { <span class="sub" style="font-size: 12px">{l}</span> })}
                </span>
            </td>
            {cells}
        </tr>
    }
}

fn qa(q: &'static str, a: String) -> impl IntoView {
    view! {
        <details class="qa">
            <summary class="q">{q}</summary>
            <p class="p">{a}</p>
        </details>
    }
}

fn view(h: HelpDto) -> impl IntoView {
    let p = h.policy;
    // The day from the floating start to the floating end, its zones as shares of it.
    let (lo, hi) = (p.float_start.0, p.float_end.0);
    let width = f64::from((hi - lo).max(60));
    let pct = |a: i32, b: i32| f64::from(b - a) / width * 100.0;
    let at = |m: i32| f64::from(m - lo) / width * 100.0;
    let zones = [
        (
            pct(lo, p.core_start.0),
            format!(
                "ورود شناور {} تا {}",
                num(p.float_start.0 / 60),
                num(p.core_start.0 / 60)
            ),
            "float",
        ),
        (
            pct(p.core_start.0, p.core_end.0),
            format!(
                "ساعت ثابت {} تا {}",
                num(p.core_start.0 / 60),
                num(p.core_end.0 / 60)
            ),
            "core",
        ),
        (
            pct(p.core_end.0, hi),
            format!(
                "خروج {} تا {}",
                num(p.core_end.0 / 60),
                num(p.float_end.0 / 60)
            ),
            "float",
        ),
    ];
    let ticks: Vec<i32> = {
        let mut t: Vec<i32> = (lo / 60..=hi / 60).step_by(2).map(|h| h * 60).collect();
        for m in [p.core_start.0, p.core_end.0, hi] {
            if !t.contains(&m) {
                t.push(m);
            }
        }
        t.sort_unstable();
        t
    };
    let remote = if h.remote_weekdays.is_empty() {
        "روز دورکاری ثابتی نداری".to_string()
    } else {
        let days: Vec<&str> = h.remote_weekdays.iter().map(|d| weekday_name(*d)).collect();
        format!("{} دورکاری است", days.join(" و "))
    };
    let evening = if p.evening_leave_enabled {
        format!(
            " مرخصی عصر از خروج تا {} است و E را صفر می‌کند.",
            clock(p.float_end)
        )
    } else {
        " مرخصی عصر در قوانین فعلی خاموش است.".to_string()
    };
    let version = match ctx().status.get_untracked() {
        Some(Ok(s)) => s.app_version,
        _ => String::new(),
    };
    view! {
        // The app's own icon heads the page, as it does About and the splash.
        <header class="help-head">
            <img class="app-ico" src="/assets/icon.png" alt="" width="56" height="56"/>
            <div class="stack" style="gap: 4px; min-width: 0">
                <span class="sub">"راهنمای شناور"</span>
                <h1 class="lt">{if p.core_double {
                    format!("هر روز {}؛ غیبت در ساعت ثابت دو برابر کم می‌شود", span(p.required))
                } else {
                    format!("هر روز {}؛ هر دقیقه غیبت یک دقیقه کم می‌شود", span(p.required))
                }}</h1>
                <p class="sub">{format!("شنبه تا چهارشنبه کاری است و {remote}. روی هر روز که بزنی، همه اجزای حسابش را می‌بینی؛ بیرون از اداره هم یادداشتت جای تردد دستگاه را پر می‌کند.")}</p>
            </div>
        </header>

        <section>
            <h2 class="h2">"یک روز چطور حساب می‌شود"</h2>
            <div class="grp guide-day">
                <div class="zbar" aria-hidden="true">
                    <div class="zlabels">
                        {zones.iter().map(|(w, label, _)| view! { <span style=format!("width: {w:.2}%")>{label.clone()}</span> }).collect_view()}
                    </div>
                    <div class="zline">
                        {zones.iter().enumerate().map(|(i, (w, _, cls))| view! { <span class=format!("z {cls}") style=format!("width: {w:.2}%; --i: {i}")></span> }).collect_view()}
                    </div>
                    <div class="zticks">
                        {ticks.iter().map(|&m| view! { <span style=format!("inset-inline-start: {:.2}%", at(m))>{num(m / 60)}</span> }).collect_view()}
                    </div>
                </div>
                <div class="terms" role="img" aria-label="حضور به‌اضافه مرخصی ساعتی منهای L منهای E برابر کارکرد">
                    {term("حضور".into(), false, 0)}{op("+", 1)}{term("مرخصی ساعتی".into(), false, 2)}{op("−", 3)}
                    {term("L".into(), false, 4)}{op("−", 5)}{term("E".into(), false, 6)}{op("=", 7)}{term("کارکرد".into(), true, 8)}
                </div>
                <div class="terms" role="img" aria-label="لازم منهای کارکرد برابر نتیجه">
                    {term(span(p.required), false, 9)}{op("−", 10)}{term("کارکرد".into(), false, 11)}{op("=", 12)}{term("نتیجه".into(), true, 13)}
                    <span class="sub" style="margin-inline-start: 8px">"مثبت یعنی کسری، منفی یعنی اضافه‌کار"</span>
                </div>
                <p class="p">
                    <b>"L"</b>{format!(" یعنی چقدر بعد از {} آمده‌ای، و ", clock(p.core_start))}<b>"E"</b>
                    {if p.core_double {
                        format!(" یعنی چقدر پیش از {} رفته‌ای. هر دو یک بار از حضور کم می‌شوند و یک بار دیگر هم برای ساعت ثابت: هر دقیقه غیبت در ساعت ثابت، دو دقیقه حساب می‌شود. ناهار و نماز کم نمی‌شود.", clock(p.core_end))
                    } else {
                        format!(" یعنی چقدر پیش از {} رفته‌ای. دو برابر شدنشان در «قوانین» خاموش است، پس صفرند و غیبت در ساعت ثابت هم فقط یک بار کم می‌شود. ناهار و نماز کم نمی‌شود.", clock(p.core_end))
                    }}
                </p>
                <p class="p">{if (p.count_from, p.count_until) == (domain::Minutes::ZERO, domain::Minutes::hm(24, 0)) {
                    format!("ورود پیش از {} و ماندن بعد از {} کامل حساب می‌شود.", clock(p.float_start), clock(p.float_end))
                } else {
                    format!("ورود پیش از {} و ماندن بعد از {} هم حساب می‌شود، ولی فقط از {} تا {}. زمان بیرون از این بازه، حتی برای تراز، حساب نمی‌شود: ورود زودتر فقط از {} و خروج دیرتر فقط تا {} شمرده می‌شود.", clock(p.float_start), clock(p.float_end), clock(p.count_from), clock(p.count_until), clock(p.count_from), clock(p.count_until))
                }}</p>
                <p class="p sub">{if p.core_double {
                    format!("ساعت رفتن بی‌کسری معمولاً ورود + {} است؛ اگر خیلی زود بیایی، رفتن پیش از {} باز E دارد. شناور همین را برایت حساب می‌کند.", span(p.required), clock(p.core_end))
                } else {
                    format!("ساعت رفتن بی‌کسری ورود + {} است؛ شناور همین را برایت حساب می‌کند.", span(p.required))
                }}</p>
            </div>
        </section>

        <Playground/>

        <section>
            <h2 class="h2">"مثال‌ها"</h2>
            <div class="grp table-box guide-table">
                <table class="tbl">
                    <thead><tr><th>"ورود و خروج"</th><th>"حضور"</th><th>"L"</th><th>"E"</th><th>"کارکرد"</th><th>"نتیجه"</th></tr></thead>
                    <tbody>{h.examples.into_iter().map(example_row).collect_view()}</tbody>
                </table>
            </div>
            <p class="sub" style="margin-top: 6px; font-size: 12px">"هر سطر با همین قوانین حساب شده؛ «حضور» اینجا مرخصی ساعتی را هم دارد."</p>
        </section>

        <section>
            <h2 class="h2">"نشانه‌ها و رنگ‌ها"</h2>
            <h3 class="h3">"دکمه‌ها"</h3>
            <div class="marks">
                {mark(crate::app::ICON_TODAY, "امروز", "ساعت رفتن و کارکرد تا همین حالا", 0)}
                {mark(crate::app::ICON_CAL, "تقویم", "همه‌ی روزهای دوره، در دو حالت", 1)}
                {mark(crate::app::ICON_LEAVE, "درخواست‌ها", "این چتر: مرخصی، تردد دستی و ماموریت", 2)}
                {mark(crate::app::ICON_PROB, "مشکلات", "هرچه درست نیست، با دکمه‌ی رفعش", 3)}
                {mark(crate::app::ICON_XLS, "گزارش‌ها و اکسل", "خروجی دوره، فایل خود سامانه و ورود اکسل", 4)}
                {mark(crate::app::ICON_BAL, "تراز", "جمع کسری و اضافه‌کار، با میانگین ورود و خروج", 5)}
                {mark(crate::quick::ICON_QUICK, "ثبت سریع", "ساعت‌های جاافتاده‌ی دوره را پیشنهاد می‌دهد", 6)}
                {mark(crate::pages::month::ICON_ROWS, "جدولی یا خانه‌خانه", "بالای تقویم: روزها یکی زیر دیگری مثل اکسل، یا خانه‌های ماه", 7)}
                {mark(crate::app::ICON_SYNC, "همگام‌سازی", "خواندن دوباره از سامانه", 8)}
                {mark(crate::app::ICON_SET, "تنظیمات", "قوانین، دوره، ظاهر، اعلان و همگام‌سازی", 9)}
                {mark(crate::app::ICON_HELP, "راهنما", "همین صفحه؛ دکمه‌ی «i» هر صفحه هم یادداشت کوتاهش را باز می‌کند", 10)}
                {mark(crate::app::ICON_MENU, "منوی راست‌کلیک", "هر جا راست‌کلیک کن: میان‌برها، «ورودم: الان»، و روی هر روز تقویم فرم‌های همان روز", 11)}
            </div>
            <h3 class="h3" style="margin-top: 14px">"رنگ روزها"</h3>
            <div class="marks">
                {color("approved", "کامل", "کارکرد به حد لازم رسیده", 0)}
                {color("leave", "مرخصی", "روزانه یا ساعتی، همان‌جا حساب شده", 1)}
                {color("missing", "ناقص", "ورود یا خروجش جا افتاده؛ تا درست شود، فقط جفت‌های کاملش در تراز است", 2)}
                {color("deficit", "کسری", "از حد لازم کمتر کار شده", 3)}
                {color("core-deficit", "کسری ساعت ثابت", "دیر آمدی یا زود رفتی، پس دو برابر حساب شد", 4)}
                {color("holiday", "تعطیل", "روز تعطیل؛ نام کنارش می‌گوید چه تعطیلی‌ای", 5)}
                {color("off", "روز غیرکاری", "پنجشنبه و جمعه؛ خانه‌ی هر روز تعطیل هم خاکستری است", 6)}
                {color("telework", "دورکاری", "روز دورکاری، با ساعت‌هایی که خودت می‌نویسی", 7)}
                {color("noted-mark", "از یادداشت خودت", "هنوز در سامانه نیست؛ فقط روی همین رایانه", 8)}
                {color("rejected", "ردشده", "سامانه ردش کرد؛ هیچ‌جا حساب نمی‌شود", 9)}
            </div>
        </section>

        <section>
            <h2 class="h2">"یک درخواست چه مسیری دارد"</h2>
            <div class="grp steps">
                {step(crate::app::ICON_LEAVE, "نوعش را بردار", "در «درخواست تازه» یکی را انتخاب کن: مرخصی روزانه (استحقاقی، استعلاجی، بانوان…)، مرخصی ساعتی، ورود و خروج دستی، یا ماموریت دورکاری. هر چه سامانه‌ات قبول می‌کند همان‌جا فهرست می‌شود.", 0)}
                {step(ICON_CHECK, "بازبینی کن", "«بازبینی و ارسال» پیش از فرستادن همه‌چیز را نشان می‌دهد: هر ردیف، اثرش روی تراز، و چیزی که سامانه ممکن است ایراد بگیرد. هر ردیف را می‌شود عوض کرد یا برداشت.", 1)}
                {step(crate::send::ICON_SEND, "بفرست", "فقط از همان پنجره می‌رود؛ هیچ درخواستی بی‌اجازه‌ی تو فرستاده نمی‌شود. «ادامه در پس‌زمینه» صفحه را جمع می‌کند و نوار پایین پنجره پیشرفتش را نشان می‌دهد.", 2)}
            </div>
            <p class="sub" style="margin-top: 8px">"درخواست در انتظار تأیید هم مثل تأییدشده حساب می‌شود؛ فقط زرد است. «افزودن به صف» درخواست‌ها را نگه می‌دارد تا همه را یک‌جا بفرستی."</p>
        </section>

        <section class="cards3">
            <div class="grp card">
                <h3 class="h3">"مرخصی ساعتی"</h3>
                <p class="p">{format!("مرخصی صبح از {} تا ساعت ورود حساب می‌شود و L را صفر می‌کند؛ اگر از {} شروع نشود، روز ناقص می‌شود.{evening} مرخصی وسط روز فقط فاصله‌ی بین دو تردد را پر می‌کند. هر ساعتش از سهمیه‌ی سالانه کم می‌شود؛ مرخصی روزانه {} است.", clock(p.float_start), clock(p.float_start), span(p.daily_leave))}</p>
            </div>
            <div class="grp card">
                <h3 class="h3">"ترددهای هم‌پوشان"</h3>
                <p class="p">{
                    // Asked 1405/09/25: a longer break needs a leave (a warning, while `gap_needs_leave`).
                    let leave = if p.gap_needs_leave {
                        format!(" بیرون رفتن بیشتر از آن در ساعت شناور ({} تا {}) مرخصی ساعتی می‌خواهد؛ تا بگیری، در «مشکلات» می‌آید.", clock(p.float_start), clock(p.float_end))
                    } else {
                        String::new()
                    };
                    if p.gap_free > domain::Minutes::ZERO {
                        format!("اگر ترددها روی هم بیفتند، زمان مشترک یک بار شمرده می‌شود، مثل خود سامانه. هر بار که از شرکت می‌روی و برمی‌گردی، حتی برای ناهار، اثر انگشت بزن. فاصله تا {} حضور حساب می‌شود؛ فاصله‌ی بلندتر کامل کم می‌شود و دو برابر نمی‌شود.{leave}", span(p.gap_free))
                    } else {
                        format!("اگر ترددها روی هم بیفتند، زمان مشترک یک بار شمرده می‌شود، مثل خود سامانه. چند ورود و خروج در یک روز مجاز است؛ هر فاصله بینشان کامل کم می‌شود و دو برابر نمی‌شود.{leave}")
                    }
                }</p>
            </div>
            <div class="grp card">
                <h3 class="h3">"روزهای ناقص"</h3>
                <p class="p">{if p.no_punches_deficit {
                    format!("ورود بی‌خروج (یا برعکس) روز را ناقص می‌کند و در «مشکلات» دیده می‌شود؛ تا درست شود، فقط جفت‌های کامل آن روز در تراز است. روز کاری گذشته‌ی بی‌تردد و بی‌مرخصی، مثل سامانه یک روز کامل کسری است ({}). ورود بعد از {} هم در «مشکلات» می‌آید: آن روز مرخصی می‌خواهد. شناور تردد گم‌شده را حدس نمی‌زند؛ «ثبت سریع» فقط پیشنهاد می‌دهد.", span(p.required), clock(p.core_start))
                } else {
                    format!("ورود بی‌خروج یا روز بی‌تردد ناقص است و در «مشکلات» دیده می‌شود؛ تا درست شود، فقط جفت‌های کامل آن روز در تراز است. ورود بعد از {} هم در «مشکلات» می‌آید: آن روز مرخصی می‌خواهد. شناور تردد گم‌شده را حدس نمی‌زند.", clock(p.core_start))
                }}</p>
            </div>
        </section>

        <section>
            <h2 class="h2">"پرسش و پاسخ"</h2>
            <div class="grp qas">
                {qa("چرا ترددهای امروز را نمی‌بینم؟",
                    "ترددهای دستگاه معمولاً یک روز بعد به سامانه می‌رسند. تا آن موقع ورود و خروجت را در «امروز» یا از منوی راست‌کلیک یادداشت کن تا ساعت رفتن حساب شود. این ساعت‌ها فقط روی همین رایانه می‌مانند و وقتی تردد دستگاه رسید، کنار می‌روند. اگر ترددی جا افتاده، از تقویم همان روز را باز کن و ساعت‌هایش را یادداشت کن.".into())}
                {qa("تردد یا مرخصی تأییدنشده حساب می‌شود؟",
                    "بله. هر چه سرپرست هنوز تأیید نکرده، مثل تأییدشده در تراز و همه‌ی عددهای شناور می‌آید؛ فقط رنگش زرد است. درخواست ردشده هیچ‌جا حساب نمی‌شود.".into())}
                {qa("تراز چطور جمع می‌شود؟",
                    "شناور نتیجه‌ی روزهای دوره را، از اول دوره تا دیروز، جمع می‌کند؛ اضافه‌کار هر روز هم کسری روز دیگر را جبران می‌کند. روزهای ناقص، امروز و کار در روز تعطیل در آن نمی‌آیند. شروع دوره را در تنظیمات انتخاب کن: ماه شمسی، یا مثل سامانه ۲۱ تا ۲۰.".into())}
                {qa("آخر دوره ساعت‌ها ناقص‌اند؛ چه کنم؟",
                    "در «مشکلات» یا تقویم «ثبت سریع» را بزن. شناور برای روزهای ناقص ساعت پیشنهاد می‌دهد؛ بیرون از ساعت ثابت، و آن‌قدر که تراز دوره منفی نشود. پیش از ارسال همه را می‌بینی و می‌توانی عوضشان کنی.".into())}
                {qa("روزهای دورکاری چطور ثبت می‌شوند؟",
                    "بیرون از اداره به سامانه دسترسی نیست. ورود و خروج روز دورکاری را در صفحه‌ی همان روز یا «امروز» یادداشت کن تا در تراز بیاید. وقتی دوباره به سامانه وصل شدی، شناور روزهای ثبت‌نشده را یادآوری می‌کند تا با «ثبت در سامانه…» بفرستی — یا اگر سامانه‌ات ماموریت دارد، همان روز را به‌صورت ماموریت دورکاری بفرست.".into())}
                {qa("تنظیمات چه چیزهایی را عوض می‌کند؟",
                    "قوانین حساب (حد لازم، ساعت ثابت، پنجره‌ی تردد)، شروع دوره، تم و سبک، اعلان‌ها و صدا، و دورکاری. هر تغییر همان لحظه روی همه‌ی عددها اثر می‌گذارد و هر قانونی را می‌شود به پیش‌فرض برگرداند.".into())}
                {qa("چرا عدد شناور با سامانه فرق دارد؟",
                    "سامانه کسری و اضافه‌کار هر روز را جدا گزارش می‌کند و شناور خالصشان را. چند روز را هم سامانه بی‌کسری حساب کرده. جزئیات هر روز عدد سامانه را کنار عدد شناور نشان می‌دهد؛ اگر بی‌دلیل فرق داشت، گزارش بفرست.".into())}
                {qa("تاریخ‌ها و ساعت‌ها کجا حساب می‌شوند؟",
                    "همه‌چیز با تقویم شمسی و ساعت همین رایانه است. اگر ساعت رایانه جابه‌جا باشد، می‌توانی در تنظیمات یک اختلاف ثابت با UTC بگذاری؛ ایران ساعت تابستانی ندارد.".into())}
            </div>
        </section>

        <section class="grp about-strip">
            <img class="app-ico" src="/assets/icon.png" alt="" width="52" height="52"/>
            <span class="stack" style="gap: 2px; flex: 1">
                <span class="v" style="font-size: 15px">{format!("درباره شناور · نسخه {}", crate::format::fa(&version))}</span>
                <span class="sub">"قوانین همان پیش‌فرض برنامه‌اند، مگر در «قوانین» عوضشان کرده باشی. تعطیلات از تقویم کاری سامانه می‌آید."</span>
            </span>
            <A href="/about" attr:class="btn"><Icon d=crate::app::ICON_INFO/>"درباره"</A>
        </section>
    }
}
