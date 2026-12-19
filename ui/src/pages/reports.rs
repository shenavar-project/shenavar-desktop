//! Report and Excel: export a range (the summary with average entry and exit, time worked and
//! the balance, plus the sheets picked), and read a sheet of times. Its rows become noted times
//! (on this machine only), or manual punch requests to the system, which go only through the
//! confirm dialog (`send::confirm`), each one listed.

use domain::{DateRange, Minutes};
use dto::{
    DayState, ExportDto, ExportSheets, ImportCheck, ImportMapping, ImportPreviewDto,
    ImportResultDto, ImportRowDto, MonthDto, PunchKind, ReportFormat, RequestDto,
};
use leptos::prelude::*;
use leptos::task::spawn_local;
use leptos_router::components::A;
use leptos_router::hooks::use_query_map;

use crate::app::{Icon, Toolbar, ctx, current_period, show};
use crate::fields::{Choice, DateInput, NumberInput, Select};
use crate::format::{
    balance, clock, day_month, fa, is_jalali_month, jalali_path, latin, num, parse_jalali,
    period_title, range_text, span,
};
use crate::pages::shift_month;
use crate::{api, send};

#[component]
pub fn Reports() -> impl IntoView {
    let c = ctx();
    let query = use_query_map();
    // The period the calendar was showing when Excel was pressed there (`?y=1405&m=7`).
    let asked = Memo::new(move |_| {
        let q = query.get();
        q.get("y")
            .and_then(|y| y.parse::<i32>().ok())
            .zip(q.get("m").and_then(|m| m.parse::<u8>().ok()))
            .filter(|(_, m)| (1..=12).contains(m))
    });
    // …else the current one.
    let shown = Memo::new(move |_| {
        asked.get().or_else(|| match c.status.get() {
            Some(Ok(s)) => Some(current_period(&s)),
            _ => None,
        })
    });
    let month = LocalResource::new(move || {
        c.epoch.track();
        let shown = shown.get();
        async move {
            let (y, m) = match shown {
                Some(v) => v,
                None => current_period(&api::status().await?),
            };
            api::month(y, m).await
        }
    });
    view! {
        <Toolbar title="گزارش‌ها و اکسل".into()/>
        <div class="body">
            {show(month, header)}
            <div class="reports">
                <div class="stack">
                    <Export shown=shown/>
                    <SystemReport asked=asked/>
                </div>
                <Import/>
            </div>
        </div>
    }
}

/// The period at a glance: what its export will say.
fn header(m: MonthDto) -> impl IntoView {
    let complete: Vec<_> = m
        .days
        .iter()
        .filter_map(|d| match d.state {
            DayState::Complete { breakdown, .. } => Some((d, breakdown)),
            _ => None,
        })
        .collect();
    let worked = complete
        .iter()
        .fold(Minutes::ZERO, |a, (_, b)| a + b.worked);
    let avg_in = crate::format::avg_time(
        &complete
            .iter()
            .filter_map(|(d, _)| d.first_in)
            .collect::<Vec<_>>(),
    );
    let avg_out = crate::format::avg_time(
        &complete
            .iter()
            .filter_map(|(d, _)| d.last_out)
            .collect::<Vec<_>>(),
    );
    let title = period_title(m.month, m.range);
    let sub = if is_jalali_month(m.range) {
        title.clone()
    } else {
        format!("{title} ({})", range_text(m.range))
    };
    let line = format!(
        "{} روز کاری · {} کارکرد حساب‌شده · تراز ",
        num(m.totals.counted_days),
        span(worked)
    );
    let averages = match (avg_in, avg_out) {
        (Some(i), Some(o)) => format!("میانگین ورود {} · میانگین خروج {}", clock(i), clock(o)),
        _ => String::new(),
    };
    view! {
        <header class="stack" style="gap: 4px">
            <span class="sub">{sub}</span>
            <h1 class="lt">{format!("گزارش {title}")}</h1>
            <p class="sub">{line}<span class="ltr">{balance(m.totals.balance)}</span></p>
            {(!averages.is_empty()).then(|| view! { <p class="sub">{averages}</p> })}
        </header>
    }
}

/// `۱۴۰۵/۰۷/۰۱`, as the date fields show it.
fn field(d: domain::Date) -> String {
    fa(&jalali_path(d.jalali()))
}

#[component]
fn Export(shown: Memo<Option<(i32, u8)>>) -> impl IntoView {
    let c = ctx();
    let from = RwSignal::new(String::new());
    let to = RwSignal::new(String::new());
    // The presets: this period, the one before, this Jalali year.
    let presets = Memo::new(move |_| {
        let Some(Ok(s)) = c.status.get() else {
            return None;
        };
        let current = current_period(&s);
        let (y, m) = shown.get().unwrap_or(current);
        let start = s.period_start_day;
        let this = DateRange::period(y, m, start)?;
        let (py, pm) = shift_month(y, m, -1);
        let before = DateRange::period(py, pm, start)?;
        let year = s.today.jalali().year;
        let first = DateRange::jalali_month(year, 1)?;
        let last = DateRange::jalali_month(year, 12)?;
        Some([
            (
                // Another period than today's (picked in the calendar) is named, not «this».
                if (y, m) == current {
                    "این دوره".to_string()
                } else {
                    format!("دوره {}", crate::format::month_name(m))
                },
                this,
            ),
            ("دوره قبل".to_string(), before),
            (
                format!("سال {}", num(year)),
                DateRange {
                    start: first.start,
                    end: last.end,
                },
            ),
        ])
    });
    // The dates start on the period shown, and follow it when another one is asked for (a sync
    // refreshing the page leaves what was typed alone: only a different period resets them).
    Effect::new(move |last: Option<Option<DateRange>>| {
        let this = presets.get().map(|p| p[0].1);
        if this != last.flatten()
            && let Some(r) = this
        {
            from.set(field(r.start));
            to.set(field(r.end));
        }
        this
    });
    let sheets = RwSignal::new(ExportSheets {
        days: true,
        punches: true,
        requests: true,
        chart: false,
    });
    let busy = RwSignal::new(false);
    let done = RwSignal::new(None::<Result<ExportDto, dto::ErrorDto>>);
    let range = move || {
        let (a, b) = (parse_jalali(&from.get())?, parse_jalali(&to.get())?);
        (a <= b && b.add_days(-366) <= a).then_some((a, b))
    };
    let export = move |_| {
        let Some((a, b)) = range() else {
            return;
        };
        busy.set(true);
        done.set(None);
        let s = sheets.get_untracked();
        spawn_local(async move {
            let (a, b) = (jalali_path(a.jalali()), jalali_path(b.jalali()));
            // Closing the save dialog is not an error: nothing to say.
            done.set(match api::export_range(&a, &b, s).await {
                Ok(e) if e.cancelled => None,
                r => Some(r),
            });
            busy.set(false);
        });
    };
    let check = move |label: &'static str,
                      hint: &'static str,
                      get: fn(&ExportSheets) -> bool,
                      set: fn(&mut ExportSheets, bool)| {
        view! {
            <label class="chk">
                <input type="checkbox" prop:checked=move || get(&sheets.get())
                    on:change=move |ev| sheets.update(|s| set(s, event_target_checked(&ev)))/>
                <span class="chk-text">
                    <span>{label}</span>
                    <span class="sub">{hint}</span>
                </span>
            </label>
        }
    };
    view! {
        <section class="stack xl-card" style="gap: 10px" aria-label="خروجی اکسل">
            <div class="cap" style="padding-bottom: 0">"خروجی اکسل"</div>
            <div class="grp">
                <div class="xl-range">
                    <span class="seg wrap" role="group" aria-label="بازه">
                        {move || presets.get().map(|ps| ps.into_iter().map(|(label, r)| {
                            let on = move || from.get() == field(r.start) && to.get() == field(r.end);
                            view! {
                                <button type="button" aria-pressed=move || on().to_string()
                                    on:click=move |_| { from.set(field(r.start)); to.set(field(r.end)); }>
                                    {label}
                                </button>
                            }
                        }).collect_view())}
                    </span>
                    <div class="xl-dates">
                        <label class="xl-date"><span class="sub">"از"</span><DateInput id="export-from" value=from/></label>
                        <label class="xl-date"><span class="sub">"تا"</span><DateInput id="export-to" value=to/></label>
                    </div>
                </div>
            </div>
            <div class="grp">
                <div class="chk static">
                    <span class="chk-text">
                        <span>"خلاصه"</span>
                        <span class="sub">"همیشه: میانگین ورود و خروج، کارکرد، کسری، اضافه‌کار و تراز"</span>
                    </span>
                </div>
                {check("روزها", "برای هر دوره یک برگه: تاریخ میلادی و شمسی، ورود، خروج، کارکرد، اضافه‌کار، کسری، مرخصی و تعطیلی‌ها", |s| s.days, |s, v| s.days = v)}
                {check("ترددها", "همه ترددهای سامانه با وضعیتشان", |s| s.punches, |s, v| s.punches = v)}
                {check("درخواست‌ها", "مرخصی‌ها و ترددهای دستی، و تأیید یا رد هر کدام", |s| s.requests, |s, v| s.requests = v)}
                {check("نمودار تراز", "نتیجه روزها و تراز تا هر روز", |s| s.chart, |s, v| s.chart = v)}
            </div>
            {move || (range().is_none() && !from.get().is_empty()).then(|| view! {
                <span class="sub" role="alert">"تاریخ‌ها را مثل ۱۴۰۵/۰۷/۰۱ بنویس؛ «از» پیش از «تا» و بازه حداکثر یک سال."</span>
            })}
            <button class="btn pri lg block" type="button" disabled=move || busy.get() || range().is_none()
                on:click=export>
                <Icon d=ICON_DOWNLOAD/>
                {move || if busy.get() { "در حال ساخت…" } else { "ساخت فایل اکسل" }}
            </button>
            {move || done.get().map(|r| match r {
                Ok(e) => view! {
                    <div class="banner info">
                        <span>"فایل اکسل ذخیره شد: " <span class="ltr">{e.path}</span></span>
                    </div>
                }.into_any(),
                Err(e) => view! { <div class="banner" role="alert">{api::error_text(&e)}</div> }.into_any(),
            })}
        </section>
    }
}

/// The system's own print-out of a pay period, what «چاپ» on its «کارکرد دوره‌ای» page gives,
/// saved as a PDF or Word file. The system has it only for its pay periods (21 → 20), whatever
/// period the user counts by.
#[component]
fn SystemReport(asked: Memo<Option<(i32, u8)>>) -> impl IntoView {
    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Which {
        This,
        Before,
        Other,
    }
    let c = ctx();
    // The pay period of today, by the month it ends in.
    let current = Memo::new(move |_| {
        asked.get().or_else(|| match c.status.get() {
            Some(Ok(s)) => Some(s.today.period(21)),
            _ => None,
        })
    });
    let which = RwSignal::new(Which::This);
    let year = RwSignal::new(String::new());
    let period = RwSignal::new(String::new());
    // The «دوره دیگر» fields start on the period shown, and follow it when it changes.
    Effect::new(move |last: Option<Option<(i32, u8)>>| {
        let now = current.get();
        if now != last.flatten()
            && let Some((y, p)) = now
        {
            year.set(num(y));
            period.set(num(p));
        }
        now
    });
    let wanted = move || -> Option<(i32, u8)> {
        let (y, p) = current.get()?;
        match which.get() {
            Which::This => Some((y, p)),
            Which::Before => Some(shift_month(y, p, -1)),
            Which::Other => {
                let y = latin(&year.get()).parse::<i32>().ok()?;
                let p = latin(&period.get()).parse::<u8>().ok()?;
                ((1300..=1500).contains(&y) && (1..=12).contains(&p)).then_some((y, p))
            }
        }
    };
    // What the report covers, in words: «دوره مهر ۱۴۰۵ · ۲۱ شهریور تا ۲۰ مهر».
    let covers = move || {
        let (y, p) = wanted()?;
        let range = DateRange::period(y, p, 21)?;
        let label = domain::JalaliDate {
            year: y,
            month: p,
            day: 1,
        };
        Some(format!(
            "{} · {}",
            period_title(label, range),
            range_text(range)
        ))
    };
    let format = RwSignal::new(ReportFormat::Pdf);
    let busy = RwSignal::new(false);
    let done = RwSignal::new(None::<Result<ExportDto, dto::ErrorDto>>);
    let save = move |_| {
        let Some((y, p)) = wanted() else {
            return;
        };
        busy.set(true);
        done.set(None);
        let f = format.get_untracked();
        spawn_local(async move {
            // Closing the save dialog is not an error: nothing to say.
            done.set(match api::save_period_report(y, p, f).await {
                Ok(e) if e.cancelled => None,
                r => Some(r),
            });
            busy.set(false);
        });
    };
    let choice = move |w: Which, label: &'static str| {
        view! {
            <button type="button" aria-pressed=move || (which.get() == w).to_string()
                on:click=move |_| which.set(w)>{label}</button>
        }
    };
    let kind = move |f: ReportFormat, label: &'static str| {
        view! {
            <button type="button" aria-pressed=move || (format.get() == f).to_string()
                on:click=move |_| format.set(f)>{label}</button>
        }
    };
    view! {
        <section class="stack xl-card" style="gap: 10px" aria-label="گزارش سامانه">
            <div class="cap" style="padding-bottom: 0">"گزارش سامانه"</div>
            <div class="grp">
                <div class="xl-range">
                    <span class="sub">"همان گزارش «کارکرد دوره‌ای» که دکمه چاپ سامانه باز می‌کند، اینجا فایل می‌شود. سامانه آن را فقط برای دوره‌های خودش (۲۱ تا ۲۰) دارد."</span>
                    <span class="seg wrap" role="group" aria-label="دوره">
                        {choice(Which::This, "این دوره")}
                        {choice(Which::Before, "دوره قبل")}
                        {choice(Which::Other, "دوره دیگر")}
                    </span>
                    {move || (which.get() == Which::Other).then(|| view! {
                        <div class="xl-dates">
                            <label class="xl-date"><span class="sub">"سال"</span>
                                <NumberInput id="report-year" value=year maxlength=4/>
                            </label>
                            <label class="xl-date"><span class="sub">"دوره (۱ تا ۱۲)"</span>
                                <NumberInput id="report-period" value=period maxlength=2/>
                            </label>
                        </div>
                    })}
                    {move || match covers() {
                        Some(text) => view! { <span class="sub">{text}</span> }.into_any(),
                        None if which.get() == Which::Other => view! { <span class="sub" role="alert">"سال را مثل ۱۴۰۵ و دوره را از ۱ تا ۱۲ بنویس؛ دوره با ماهی که در آن تمام می‌شود شماره می‌گیرد."</span> }.into_any(),
                        None => ().into_any(),
                    }}
                    <span class="seg" role="group" aria-label="نوع فایل">
                        {kind(ReportFormat::Pdf, "PDF")}
                        {kind(ReportFormat::Word, "Word")}
                    </span>
                </div>
            </div>
            <button class="btn pri lg block" type="button" disabled=move || busy.get() || wanted().is_none()
                on:click=save>
                <Icon d=ICON_DOWNLOAD/>
                {move || if busy.get() { "در حال گرفتن از سامانه…" } else { "گرفتن گزارش" }}
            </button>
            {move || done.get().map(|r| match r {
                Ok(e) => view! {
                    <div class="banner info">
                        <span>"گزارش سامانه ذخیره شد: " <span class="ltr">{e.path}</span></span>
                    </div>
                }.into_any(),
                // The system's own answer is shown too, so a problem report says what it was.
                Err(e) if e.code == dto::ErrorCode::Server => view! {
                    <div class="banner" role="alert">
                        <span class="stack" style="gap: 4px; min-width: 0">
                            <span>"سامانه این گزارش را نداد؛ شاید برای این دوره گزارشی ندارد، یا خطا داده. کمی بعد دوباره امتحان کن."</span>
                            <span class="sub ltr" style="font-size: 11px; overflow-wrap: anywhere">{e.message}</span>
                        </span>
                    </div>
                }.into_any(),
                Err(e) => view! { <div class="banner" role="alert">{api::error_text(&e)}</div> }.into_any(),
            })}
        </section>
    }
}

const ICON_DOWNLOAD: &str = "M12 4v11M7 10l5 5 5-5M5 20h14";
const ICON_UPLOAD: &str = "M12 16V5M7 10l5-5 5 5M5 20h14";
const ICON_SEND: &str = "M21 3L10 14M21 3l-7 18-4-7-7-4z";
const ICON_NOTE: &str = "M5 4h10l4 4v12H5zM15 4v4h4M8 13h8M8 17h5";
const ICON_SHEET: &str = "M4 5h16v14H4zM4 10h16M4 15h16M10 5v14";

/// The picked file, kept while its preview is on screen: the app holds its bytes under
/// `token`, and its sheets are known before any is read.
#[derive(Clone)]
struct Picked {
    token: u32,
    sheets: Vec<String>,
}

/// How many rows the preview table shows at first, and adds each time «نمایش بیشتر» is pressed.
const ROWS_PAGE: usize = 200;

pub fn check_text(c: ImportCheck) -> &'static str {
    match c {
        ImportCheck::Ok => "درست",
        ImportCheck::Replaces => "به جای یادداشت قبلی",
        ImportCheck::NoDate => "تاریخ ندارد",
        ImportCheck::BadDate => "تاریخ نامعتبر",
        ImportCheck::BadTime => "ساعت نامعتبر",
        ImportCheck::NoArrival => "ورود ندارد",
        ImportCheck::NoDeparture => "خروج ندارد",
        ImportCheck::DepartureBeforeArrival => "خروج پیش از ورود",
        ImportCheck::Future => "هنوز نرسیده",
        ImportCheck::LaterThanNow => "خروج هنوز نرسیده",
        ImportCheck::Duplicate => "تاریخ تکراری",
        ImportCheck::NotSynced => "هنوز از سامانه گرفته نشده",
        ImportCheck::DayOff => "تعطیل",
        ImportCheck::OfficeDay => "روز حضوری؛ ترددش از سامانه می‌آید",
        ImportCheck::InSystem => "سامانه تردد یا ماموریت این روز را دارد",
        ImportCheck::Approved => "در سامانه تأیید شده",
        ImportCheck::PendingSame => "همین درخواست در انتظار تأیید است",
        ImportCheck::PendingOther => "درخواستی با ساعت دیگر در انتظار است",
        ImportCheck::WomenDayTaken => "استعلاجی خانم‌های این دوره گرفته شده",
        ImportCheck::SickDaysUsed => "استعلاجی امسال از سقفش می‌گذرد",
        ImportCheck::HourlyLeaveTooLong => "مرخصی ساعتی از سقفش بلندتر است",
        ImportCheck::Unknown => "نامشخص",
    }
}

fn imports(c: ImportCheck) -> bool {
    matches!(c, ImportCheck::Ok | ImportCheck::Replaces)
}

/// What the rows of an imported sheet become.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Use {
    /// Noted times, on this machine only (`api::import_apply`).
    Note,
    /// Manual punch requests to the system, through the confirm dialog.
    Send,
}

/// The manual punch requests a sheet's rows make (`ImportRowDto::send`), with `note`, and what
/// each waits for (`send::Batch::after`): a time that replaces a request waiting at another time
/// goes as an edit, the new request and then the old one withdrawn once the new one is in.
fn requests(rows: &[ImportRowDto], note: &str) -> (Vec<RequestDto>, Vec<Option<usize>>) {
    let mut reqs = Vec::new();
    let mut after = Vec::new();
    for r in rows.iter().filter(|r| r.send == ImportCheck::Ok) {
        let Some(date) = r.date else {
            continue;
        };
        let parts = [
            (
                r.arrival,
                r.send_in,
                r.send_in_why,
                r.pending_in,
                PunchKind::In,
            ),
            (
                r.departure,
                r.send_out,
                r.send_out_why,
                r.pending_out,
                PunchKind::Out,
            ),
        ];
        for (at, sends, why, pending, kind) in parts {
            let (Some(at), true) = (at, sends) else {
                continue;
            };
            reqs.push(RequestDto::ManualPunch {
                date,
                at,
                kind,
                note: note.trim().to_string(),
            });
            after.push(None);
            if let (ImportCheck::PendingOther, Some(was)) = (why, pending) {
                let new = reqs.len() - 1;
                reqs.push(RequestDto::WithdrawPunch {
                    date,
                    at: was,
                    kind,
                });
                after.push(Some(new));
            }
        }
    }
    (reqs, after)
}

/// What sending a row sends: «ورود و خروج», «فقط خروج», or why nothing.
/// `s`, cut to `n` characters with an ellipsis (a header can be a whole sentence).
fn short(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(n).collect::<String>())
    }
}

/// What sending a row does, time by time: «ورود ارسال می‌شود · خروج: تأییدشده…», or the
/// row's reason when nothing of it can go (`ImportRowDto::send`).
fn send_text(r: &ImportRowDto) -> String {
    let one = |what: &str, why: ImportCheck, pending: Option<Minutes>| match why {
        ImportCheck::Unknown => None,
        ImportCheck::Ok => Some(format!("{what} ارسال می‌شود")),
        ImportCheck::PendingOther => Some(format!(
            "{what} به جای درخواست {} که در انتظار است",
            pending.map(clock).unwrap_or_default()
        )),
        why => Some(format!("{what}: {}", check_text(why))),
    };
    let parts: Vec<String> = one("ورود", r.send_in_why, r.pending_in)
        .into_iter()
        .chain(one("خروج", r.send_out_why, r.pending_out))
        .collect();
    if parts.is_empty() {
        check_text(r.send).to_string()
    } else {
        parts.join(" · ")
    }
}

/// The rows left out of the preview, counted by why: what noting would say of them, or what
/// sending would. Most first.
fn hidden_text(hidden: &[dto::ImportHiddenDto], sending: bool) -> String {
    let mut by: Vec<(ImportCheck, u32)> = Vec::new();
    for h in hidden {
        let why = if sending { h.send } else { h.check };
        match by.iter_mut().find(|(c, _)| *c == why) {
            Some((_, n)) => *n += h.count,
            None => by.push((why, h.count)),
        }
    }
    by.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    by.iter()
        .map(|(c, n)| format!("{} {}", num(*n), check_text(*c)))
        .collect::<Vec<_>>()
        .join("، ")
}

/// How many of the rows' times are worth a word: approved (a request can't change them, so they
/// are held back) and waiting at another time (sent as an edit of that request).
fn held_back(rows: &[ImportRowDto]) -> (usize, usize) {
    let whys = || rows.iter().flat_map(|r| [r.send_in_why, r.send_out_why]);
    let count = |c| whys().filter(|w| *w == c).count();
    (
        count(ImportCheck::Approved),
        count(ImportCheck::PendingOther),
    )
}

#[component]
fn Import() -> impl IntoView {
    let c = ctx();
    let picked = StoredValue::new_local(None::<Picked>);
    let name = RwSignal::new(None::<String>);
    let preview = RwSignal::new(None::<Result<ImportPreviewDto, dto::ErrorDto>>);
    let busy = RwSignal::new(false);
    let done = RwSignal::new(None::<Result<ImportResultDto, dto::ErrorDto>>);
    let mode = RwSignal::new(Use::Note);
    let note = RwSignal::new(String::new());
    // The description goes to the system only when asked: off, requests go without one.
    let with_note = RwSignal::new(false);

    // The sheet being read or shown: with several, nothing is read until one is chosen.
    let sheet = RwSignal::new(None::<String>);
    let load = move |which: Option<String>, mapping: Option<ImportMapping>| {
        let Some(p) = picked.get_value() else {
            return;
        };
        sheet.set(which.clone());
        busy.set(true);
        spawn_local(async move {
            let r = api::import_preview(p.token, which.as_deref(), mapping).await;
            // A newer pick or sheet meanwhile wins.
            if picked
                .try_get_value()
                .flatten()
                .is_some_and(|q| q.token == p.token)
                && sheet.try_get_untracked().flatten() == which
            {
                preview.try_set(Some(r));
            }
            busy.try_set(false);
        });
    };
    // After a sync or a send, the rows are judged again (what the system has now).
    Effect::new(move |first: Option<()>| {
        c.epoch.track();
        if first.is_some()
            && let Some(Ok(p)) = preview.get_untracked()
        {
            load(Some(p.sheet), Some(p.mapping));
        }
    });
    // The system's open dialog shows only Excel files; closing it changes nothing.
    let pick = move |_| {
        spawn_local(async move {
            match api::pick_excel().await {
                Ok(Some(f)) => {
                    let Some(token) = f.token else {
                        return;
                    };
                    let only = (f.sheets.len() == 1).then(|| f.sheets[0].clone());
                    picked.set_value(Some(Picked {
                        token,
                        sheets: f.sheets,
                    }));
                    done.set(None);
                    preview.set(None);
                    sheet.set(None);
                    name.set(Some(f.name.clone()));
                    // One sheet: read it now. Several: ask which (`SheetChips`).
                    if let Some(s) = only {
                        load(Some(s), None);
                    }
                }
                Ok(None) => {}
                Err(e) => preview.set(Some(Err(e))),
            }
        });
    };
    let cancel = move |_| {
        picked.set_value(None);
        name.set(None);
        preview.set(None);
        sheet.set(None);
    };
    let apply = move |_| {
        let (Some(p), Some(Ok(pv))) = (picked.get_value(), preview.get_untracked()) else {
            return;
        };
        busy.set(true);
        spawn_local(async move {
            let r = api::import_apply(p.token, Some(&pv.sheet), Some(pv.mapping)).await;
            if r.is_ok() {
                picked.set_value(None);
                name.set(None);
                preview.set(None);
                sheet.set(None);
                c.refresh();
            }
            done.set(Some(r));
            busy.set(false);
        });
    };
    let send_all = move |_| {
        if let Some(Ok(pv)) = preview.get_untracked() {
            let (reqs, after) = requests(
                &pv.rows,
                &if with_note.get_untracked() {
                    note.get_untracked()
                } else {
                    String::new()
                },
            );
            // Only what each day lacks: every request must pass its checks (`Batch::strict`).
            send::open(send::Batch {
                title: "ارسال ترددها از اکسل".into(),
                requests: reqs,
                after,
                strict: true,
                ..send::Batch::default()
            });
        }
    };

    // The workbook's sheets as chips, while one is open: always there, even when a sheet failed
    // or is still being read, so a sheet that can't be read never traps the file.
    let chips = move || {
        let p = picked.get_value()?;
        (p.sheets.len() > 1).then(|| {
            view! { <SheetChips sheets=p.sheets current=sheet on_pick=move |s| load(Some(s), None)/> }
        })
    };
    let body = move || {
        let file = name.get();
        match (preview.get(), file) {
            (None, None) => view! {
                <button class="drop" type="button" on:click=pick>
                    <span class="xlsx" aria-hidden="true"><span>"XLSX"</span></span>
                    <span class="drop-title">"فایل اکسل ساعت‌ها را انتخاب کن"</span>
                    <span class="sub">"ستون‌های تاریخ، ورود، خروج و (اگر داری) نوع روز. خروجی خود شناور هم خوانده می‌شود."</span>
                    <span class="btn pri"><Icon d=ICON_UPLOAD/>"انتخاب فایل…"</span>
                </button>
            }
            .into_any(),
            // Picked, nothing read yet: which sheet, or the first one being read.
            (None, Some(file)) => view! {
                <div class="grp file-row xl-pick">
                    <span class="xlsx" aria-hidden="true"><span>"XLSX"</span></span>
                    <span class="grow stack" style="gap: 2px; min-width: 0">
                        <span class="ltr mono" title=file.clone()>{file.clone()}</span>
                        <span class="sub" style="font-size: 12px">{move || if busy.get() {
                            "در حال خواندن برگه…".to_string()
                        } else {
                            format!("{} برگه دارد؛ کدام خوانده شود؟", num(picked.get_value().map_or(0, |p| p.sheets.len())))
                        }}</span>
                    </span>
                    <button class="btn" type="button" on:click=cancel>"انصراف"</button>
                    <button class="btn" type="button" on:click=pick><Icon d=ICON_UPLOAD/>"فایل دیگر…"</button>
                </div>
                {chips}
                {move || busy.get().then(|| view! { <Skeleton/> })}
            }
            .into_any(),
            (Some(Err(e)), _) => view! {
                {chips}
                <div class="banner" role="alert">
                    <span>{api::error_text(&e)}</span>
                    <button class="btn" type="button" on:click=pick><Icon d=ICON_UPLOAD/>"فایل دیگر…"</button>
                </div>
            }
            .into_any(),
            (Some(Ok(p)), file) => view! {
                {chips}
                {preview_view(
                    p,
                    file.unwrap_or_default(),
                    Actions { load, pick, cancel, apply, send: send_all },
                    busy,
                    mode,
                    (note, with_note),
                )}
            }
            .into_any(),
        }
    };
    view! {
        <section class="stack xl-card" style="gap: 10px" aria-label="ورود از اکسل">
            <div class="cap" style="padding-bottom: 0">"ورود از اکسل"</div>
            {body}
            {move || done.get().map(|r| match r {
                Ok(d) => view! {
                    <div class="banner info">
                        <span>
                            {format!("ساعت‌های {} روز یادداشت شد", num(d.noted))}
                            {(d.remote_added > 0).then(|| format!("؛ {} روز دورکاری شد", num(d.remote_added)))}
                            "."
                        </span>
                        <A href="/issues" attr:class="btn">"مشکلات"</A>
                    </div>
                }.into_any(),
                Err(e) => view! { <div class="banner" role="alert">{api::error_text(&e)}</div> }.into_any(),
            })}
        </section>
    }
}

/// The preview's buttons.
#[derive(Clone, Copy)]
struct Actions<L, P, C, A, S> {
    load: L,
    pick: P,
    cancel: C,
    apply: A,
    send: S,
}

fn preview_view<L, P, C, A, S>(
    p: ImportPreviewDto,
    name: String,
    act: Actions<L, P, C, A, S>,
    busy: RwSignal<bool>,
    mode: RwSignal<Use>,
    (note, with_note): (RwSignal<String>, RwSignal<bool>),
) -> impl IntoView
where
    L: Fn(Option<String>, Option<ImportMapping>) + Copy + Send + Sync + 'static,
    P: Fn(leptos::ev::MouseEvent) + Copy + Send + Sync + 'static,
    C: Fn(leptos::ev::MouseEvent) + Copy + Send + Sync + 'static,
    A: Fn(leptos::ev::MouseEvent) + Copy + Send + Sync + 'static,
    S: Fn(leptos::ev::MouseEvent) + Copy + Send + Sync + 'static,
{
    let load = act.load;
    let noted = p.rows.iter().filter(|r| imports(r.check)).count();
    // New requests, not counting the withdrawals an edit adds.
    let sends = requests(&p.rows, "")
        .0
        .iter()
        .filter(|r| matches!(r, RequestDto::ManualPunch { .. }))
        .count();
    let send_days = p.rows.iter().filter(|r| r.send == ImportCheck::Ok).count();
    let (approved, pending_other) = held_back(&p.rows);
    // Counted over every row: the answer may leave some of them out.
    let approved = approved.max(p.approved_times as usize);
    let sheet = p.sheet.clone();
    let mapping = p.mapping;
    let columns = p.columns.clone();
    let field = move |label: &'static str,
                      get: fn(&ImportMapping) -> Option<u32>,
                      set: fn(&mut ImportMapping, Option<u32>)| {
        let sheet = sheet.clone();
        let current = get(&mapping);
        // «بدون ستون» first, then the sheet's columns by their header (or their number).
        let rows: Vec<Choice> = std::iter::once(Choice::new("", "بدون ستون"))
            .chain(columns.iter().enumerate().map(|(i, h)| {
                let n = i as u32;
                let label = if h.is_empty() {
                    format!("ستون {}", num(n + 1))
                } else {
                    short(h, 40)
                };
                Choice::new(n, label)
            }))
            .collect();
        view! {
            <div class="mrow">
                <span>{label}</span>
                <span style="color: var(--label3)" aria-hidden="true">"←"</span>
                <Select id=format!("map-{label}") label=format!("ستون {label}") block=true
                    options=rows
                    value=Signal::derive(move || current.map(|i| i.to_string()).unwrap_or_default())
                    on_change=Callback::new(move |v: String| {
                        let mut m = mapping;
                        set(&mut m, v.parse::<u32>().ok());
                        load(Some(sheet.clone()), Some(m));
                    })/>
            </div>
        }
    };
    let total = (p.total_rows as usize).max(p.rows.len());
    let info = format!(
        "{} ردیف · {} ستون · برگه {}",
        num(total),
        num(p.columns.len()),
        short(&p.sheet, 40)
    );
    let time = |m: Option<Minutes>| m.map_or_else(|| "خالی".to_string(), clock);
    let rows = StoredValue::new(p.rows.clone());
    let row_count = p.rows.len();
    // A big sheet renders a page of rows at a time, never all at once.
    let shown = RwSignal::new(ROWS_PAGE.min(row_count));
    let hidden = p.hidden.clone();
    let hidden_total: u32 = hidden.iter().map(|h| h.count).sum();
    let choice = move |m: Use, icon: &'static str, title: &'static str, hint: String| {
        view! {
            <button type="button" class="choice" aria-pressed=move || (mode.get() == m).to_string()
                on:click=move |_| mode.set(m)>
                <Icon d=icon/>
                <span class="chk-text"><span>{title}</span><span class="sub">{hint}</span></span>
            </button>
        }
    };
    view! {
        <div class="grp file-row">
            <span class="xlsx" aria-hidden="true"><span>"XLSX"</span></span>
            <span class="grow stack" style="gap: 2px; min-width: 0">
                <span class="ltr mono" title=name.clone()>{name.clone()}</span>
                <span class="sub" style="font-size: 12px">{info}</span>
            </span>
            <button class="btn" type="button" on:click=act.pick><Icon d=ICON_UPLOAD/>"فایل دیگر…"</button>
        </div>
        <div class="choices" role="group" aria-label="با ردیف‌ها چه کنیم؟">
            {choice(Use::Note, ICON_NOTE, "یادداشت در شناور", format!("{} روز · فقط روی همین رایانه، برای امروز و روزهای دورکاری", num(noted)))}
            {choice(Use::Send, ICON_SEND, "ارسال به سامانه", format!("{} درخواست برای {} روز · ورود و خروج دستی که سامانه ندارد", num(sends), num(send_days)))}
        </div>
        <div class="grp">
            <div class="mrow head"><span>"فیلد شناور"</span><span></span><span>"ستون فایل"</span></div>
            {field("تاریخ", |m| m.date, |m, v| m.date = v)}
            {field("ورود", |m| m.arrival, |m, v| m.arrival = v)}
            {field("خروج", |m| m.departure, |m, v| m.departure = v)}
            {field("نوع روز", |m| m.kind, |m, v| m.kind = v)}
        </div>
        <div class="grp table-box" class:reading=move || busy.get() aria-busy=move || busy.get().to_string()>
            <table class="tbl">
                <thead><tr>
                    <th>"ردیف"</th><th>"تاریخ"</th><th>"ورود"</th><th>"خروج"</th><th>"نوع روز"</th>
                    <th>{move || if mode.get() == Use::Send { "ارسال" } else { "بررسی" }}</th>
                </tr></thead>
                <tbody>
                    <For each=move || 0..shown.get() key=|i| *i let:i>
                    {{ let r = rows.with_value(|rows| rows[i].clone());
                        let kind = match (r.remote, r.adds_remote) {
                            (true, true) => "دورکاری (تازه)",
                            (true, false) => "دورکاری",
                            (false, _) => "حضوری",
                        };
                        let (row, jalali, arrival, departure, dated) = (r.row, r.jalali, r.arrival, r.departure, r.date.is_some());
                        let (note_ok, note_text) = (imports(r.check), check_text(r.check));
                        let (send_ok, send_says) = (r.send == ImportCheck::Ok, send_text(&r));
                        let warn = r.send_in_why == ImportCheck::PendingOther || r.send_out_why == ImportCheck::PendingOther;
                        let (send_in, send_out) = (r.send_in, r.send_out);
                        let sending = move || mode.get() == Use::Send;
                        // Only the first screenful eases in; later pages appear at once.
                        let ease = (i < 24).then(|| format!("--i: {i}"));
                        view! {
                            <tr class:row-in=i < 24 style=ease>
                                <td>{num(row)}</td>
                                <td>{jalali.map(day_month).unwrap_or_else(|| "–".into())}</td>
                                <td class:sent=move || sending() && send_in>{time(arrival)}</td>
                                <td class:sub=departure.is_none() class:sent=move || sending() && send_out>{time(departure)}</td>
                                <td>{if dated { kind } else { "–" }}</td>
                                <td>{move || {
                                    let (good, text) = if sending() { (send_ok, send_says.clone()) } else { (note_ok, note_text.to_string()) };
                                    let dot = if sending() && warn { "dot pending" } else if good { "dot approved" } else { "dot deficit" };
                                    view! { <span class="st"><span class=dot></span><span class="why">{text}</span></span> }
                                }}</td>
                            </tr>
                        }
                    }}
                    </For>
                </tbody>
            </table>
            {move || (shown.get() < row_count).then(|| {
                let left = row_count - shown.get();
                view! {
                    <button class="btn more-rows" type="button"
                        on:click=move |_| shown.update(|n| *n = (*n + ROWS_PAGE).min(row_count))>
                        {format!("نمایش {} ردیف بعدی", num(left.min(ROWS_PAGE)))}
                        <span class="sub">{format!("از {}", num(left))}</span>
                    </button>
                }
            })}
            {(hidden_total > 0).then(|| view! {
                <p class="sub hidden-rows">
                    {format!("{} ردیف دیگر نشان داده نشد، چون کنار می‌ماند: ", num(hidden_total))}
                    {move || hidden_text(&hidden, mode.get() == Use::Send)}
                </p>
            })}
        </div>
        {move || (mode.get() == Use::Send && pending_other > 0).then(|| view! {
            <div class="banner warn" role="status">
                <span>{format!(
                    "{} ساعت با درخواستی که در انتظار است فرق دارد. اول درخواست تازه ثبت می‌شود، بعد قبلی حذف می‌شود.",
                    num(pending_other)
                )}</span>
            </div>
        })}
        {move || (mode.get() == Use::Send && approved > 0).then(|| view! {
            <div class="banner info" role="status">
                <span>{format!("{} ساعت در سامانه تأیید شده و دوباره فرستاده نمی‌شود.", num(approved))}</span>
            </div>
        })}
        <div class="grp actbar">
            {move || if mode.get() == Use::Send {
                view! {
                    <span class="actbar-note">
                        <label class="chk-inline">
                            <input type="checkbox" prop:checked=move || with_note.get()
                                on:change=move |e| with_note.set(event_target_checked(&e))/>
                            "فرستادن توضیح به سامانه"
                        </label>
                        <input class="input" type="text" aria-label="توضیح درخواست‌ها" placeholder="مثلاً: دورکاری"
                            disabled=move || !with_note.get() prop:value=move || note.get()
                            on:input=move |e| note.set(event_target_value(&e))/>
                    </span>
                    <span class="actbar-btns">
                        <button class="btn" type="button" on:click=act.cancel>"انصراف"</button>
                        <button class="btn pri" type="button" disabled=move || busy.get() || sends == 0 on:click=act.send>
                            <Icon d=ICON_SEND/>{format!("بررسی و ارسال {} درخواست…", num(sends))}
                        </button>
                    </span>
                }.into_any()
            } else {
                view! {
                    <span class="sub" style="font-size: 12px">{format!("{} ردیف یادداشت می‌شود · {} ردیف نه", num(noted), num(total.saturating_sub(noted)))}</span>
                    <span class="actbar-btns">
                        <button class="btn" type="button" on:click=act.cancel>"انصراف"</button>
                        <button class="btn pri" type="button" disabled=move || busy.get() || noted == 0 on:click=act.apply>
                            <Icon d=ICON_NOTE/>{format!("یادداشت {} روز", num(noted))}
                        </button>
                    </span>
                }.into_any()
            }}
        </div>
        <p class="sub" style="font-size: 12px; margin: 0">{move || if mode.get() == Use::Send {
            "فقط ورود و خروج‌هایی فرستاده می‌شوند که سامانه برای آن روز ندارد، و فقط برای روزهای کاری تا الان. توضیح فقط با تیک فرستاده می‌شود. پیش از ارسال همه را می‌بینی و تأیید می‌کنی."
        } else {
            "ساعت‌ها فقط روی همین رایانه یادداشت می‌شوند و به سامانه نمی‌روند؛ برای امروز و روزهای دورکاری، وقتی سامانه ترددی برایشان ندارد. ردیفی که «دورکاری» دارد آن روز را دورکاری می‌کند."
        }}</p>
    }
}

/// A workbook's sheets, one chip each: pressing one reads it. The one being read or shown is
/// pressed; they pop in one after another.
#[component]
fn SheetChips(
    sheets: Vec<String>,
    current: RwSignal<Option<String>>,
    #[prop(into)] on_pick: Callback<String>,
) -> impl IntoView {
    view! {
        <div class="sheet-chips" role="group" aria-label="برگه‌های فایل">
            <span class="cap" style="padding: 0">"برگه"</span>
            {sheets.into_iter().enumerate().map(|(i, s)| {
                let pressed = {
                    let s = s.clone();
                    move || current.get().as_deref() == Some(s.as_str())
                };
                let label = short(&s, 30);
                view! {
                    <button type="button" class="chipb sheet-chip" style=format!("--i: {i}")
                        title=s.clone() aria-pressed=move || pressed().to_string()
                        on:click=move |_| on_pick.run(s.clone())>
                        <Icon d=ICON_SHEET/>{label}
                    </button>
                }
            }).collect_view()}
        </div>
    }
}

/// Rows that shimmer while a sheet is read.
#[component]
fn Skeleton() -> impl IntoView {
    view! {
        <div class="grp skel" aria-hidden="true">
            {(0..6).map(|i| view! { <span class="skel-row" style=format!("--i: {i}")></span> }).collect_view()}
        </div>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(send: ImportCheck, send_in: bool, send_out: bool) -> ImportRowDto {
        let date = domain::Date::from_jalali(1405, 7, 14).unwrap();
        ImportRowDto {
            row: 2,
            date: Some(date),
            jalali: Some(date.jalali()),
            arrival: Some(Minutes::hm(8, 30)),
            departure: Some(Minutes::hm(17, 30)),
            remote: true,
            adds_remote: false,
            check: ImportCheck::Ok,
            send,
            send_in,
            send_out,
            send_in_why: if send_in {
                ImportCheck::Ok
            } else {
                ImportCheck::Unknown
            },
            send_out_why: if send_out {
                ImportCheck::Ok
            } else {
                ImportCheck::Unknown
            },
            pending_in: None,
            pending_out: None,
        }
    }

    /// Only the times the system lacks become requests, each with the note given.
    #[test]
    fn rows_become_the_requests_they_say() {
        let rows = [
            row(ImportCheck::Ok, true, true),
            row(ImportCheck::Ok, false, true),
            row(ImportCheck::InSystem, false, false),
            row(ImportCheck::Future, false, false),
        ];
        let (reqs, after) = requests(&rows, " دورکاری ");
        assert_eq!(after, [None, None, None]);
        let kinds: Vec<(Minutes, PunchKind, String)> = reqs
            .into_iter()
            .map(|r| match r {
                RequestDto::ManualPunch { at, kind, note, .. } => (at, kind, note),
                other => panic!("{other:?}"),
            })
            .collect();
        assert_eq!(
            kinds,
            [
                (Minutes::hm(8, 30), PunchKind::In, "دورکاری".to_string()),
                (Minutes::hm(17, 30), PunchKind::Out, "دورکاری".to_string()),
                (Minutes::hm(17, 30), PunchKind::Out, "دورکاری".to_string()),
            ]
        );
        assert_eq!(send_text(&rows[1]), "خروج ارسال می‌شود");
    }

    /// A time waiting at another time goes as an edit: the new one, then the old withdrawn.
    #[test]
    fn a_pending_time_is_replaced() {
        let mut r = row(ImportCheck::Ok, false, true);
        r.send_out_why = ImportCheck::PendingOther;
        r.pending_out = Some(Minutes::hm(16, 0));
        let (reqs, after) = requests(&[r.clone()], "");
        assert_eq!(after, [None, Some(0)]);
        assert!(matches!(
            reqs[1],
            RequestDto::WithdrawPunch { at, kind: PunchKind::Out, .. } if at == Minutes::hm(16, 0)
        ));
        assert_eq!(send_text(&r), "خروج به جای درخواست ۱۶:۰۰ که در انتظار است");
    }
}
