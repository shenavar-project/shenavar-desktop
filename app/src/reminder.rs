//! The tray (today's exit time; note today's arrival or departure now; show, sync, quit) and the
//! notifications: a heads-up before the leave time, the leave time itself, (opt-in) a sync that
//! starts failing, remote days still to enter in the system, and colleagues' birthdays on the
//! day. The tray and the leave-time
//! ones follow `AppCore::today`, checked every minute. Closing the window hides it to the tray
//! (`hide_to_tray`, unless turned off in Settings). On desktops that hide tray icons it is
//! still reachable: running Shenavar again shows it (single instance).

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use app_core::AppCore;
use domain::{Date, Minutes, Punch, PunchKind};
use dto::{DayKind, ErrorCode, ExitState, TimeNote, TodayDto};
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Listener, Manager, Wry};
use tauri_plugin_notification::NotificationExt;

/// Persian digits, for text the OS shows (tray, notification).
pub fn fa(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '0'..='9' => char::from_u32(c as u32 - '0' as u32 + '۰' as u32).unwrap_or(c),
            _ => c,
        })
        .collect()
}

fn clock(m: Minutes) -> String {
    fa(&format!(
        "{:02}:{:02}",
        m.0.div_euclid(60),
        m.0.rem_euclid(60)
    ))
}

/// A span: `۱:۰۵`.
fn span(m: Minutes) -> String {
    let m = m.0.abs();
    fa(&format!("{}:{:02}", m / 60, m % 60))
}

/// A remark on today's arrival or departure (as the Today screen words it).
pub fn note_text(n: TimeNote) -> String {
    match n {
        TimeNote::BeforeFloat { at, float_start } => format!(
            "ورود {} پیش از {} است؛ همه‌اش حساب می‌شود.",
            clock(at),
            clock(float_start)
        ),
        TimeNote::LateInCore { late, core_start } => format!(
            "بعد از {} آمدی؛ {} تأخیر دو برابر کم می‌شود.",
            clock(core_start),
            span(late)
        ),
        TimeNote::EarlyInCore { early, core_end } => format!(
            "پیش از {} رفتی؛ {} زودتر رفتن دو برابر کم می‌شود.",
            clock(core_end),
            span(early)
        ),
        TimeNote::Overtime { overtime } => format!("{} اضافه‌کار.", span(overtime)),
        TimeNote::BeforeWindow { at, count_from } => format!(
            "ورود {} پیش از {} است؛ از {} حساب می‌شود.",
            clock(at),
            clock(count_from),
            clock(count_from)
        ),
        TimeNote::AfterWindow { at, count_until } => format!(
            "خروج {} بعد از {} است؛ تا {} حساب می‌شود.",
            clock(at),
            clock(count_until),
            clock(count_until)
        ),
        TimeNote::NeedsLeave { at, core_start } => format!(
            "ورود {} بعد از {} است؛ امروز مرخصی می‌خواهد.",
            clock(at),
            clock(core_start)
        ),
        TimeNote::LongGap { start, end } => format!(
            "از {} تا {} بیرون بودی؛ این وقفه مرخصی ساعتی می‌خواهد.",
            clock(start),
            clock(end)
        ),
        TimeNote::Unknown => String::new(),
    }
}

/// Why the tray can't note `kind` now, if it can't.
pub fn cannot_note(kind: PunchKind, t: &TodayDto) -> Option<&'static str> {
    if !matches!(t.kind, DayKind::Work | DayKind::Telework) {
        return Some("امروز روز کاری نیست.");
    }
    if t.punches
        .iter()
        .any(|p| p.status != dto::Approval::Rejected)
    {
        return Some("سامانه ترددهای امروز را دارد؛ یادداشت لازم نیست.");
    }
    if kind == PunchKind::Out && t.assumed_in.is_none() {
        return Some("اول ورودت را یادداشت کن، از همین منو یا «امروز».");
    }
    // `note` would refuse it in English (a departure must come after the arrival).
    if kind == PunchKind::Out && t.assumed_in.is_some_and(|a| a >= t.now) {
        return Some("خروج باید بعد از ورودت باشد؛ یک دقیقه دیگر دوباره بزن.");
    }
    None
}

/// The notification after noting today's arrival or departure: what it means.
pub fn noted_notice(kind: PunchKind, t: &TodayDto) -> (String, String) {
    let arrival = kind == PunchKind::In;
    let at = if arrival { t.assumed_in } else { t.assumed_out };
    let title = format!(
        "{} {} یادداشت شد",
        if arrival { "ورود" } else { "خروج" },
        at.map(clock).unwrap_or_default()
    );
    let mut lines: Vec<String> = t
        .notes
        .iter()
        .filter(|n| n.on_arrival() == arrival)
        .map(|n| note_text(*n))
        .collect();
    match t.exit {
        ExitState::LeaveAt { at, .. } if arrival => {
            lines.push(format!("ساعت رفتن بدون کسری: {}", clock(at)))
        }
        ExitState::Done { breakdown } if lines.is_empty() => {
            lines.push(if breakdown.result > Minutes::ZERO {
                format!("امروز {} کسری.", span(breakdown.result))
            } else {
                "امروز بدون کسری.".into()
            })
        }
        _ => {}
    }
    (title, lines.join("\n"))
}

/// `noted_notice` as one line, for the window's toast (the right-click menu's «ورودم: الان»).
pub fn noted_line(kind: PunchKind, t: &TodayDto) -> String {
    let (title, body) = noted_notice(kind, t);
    let body = body.lines().collect::<Vec<_>>().join(" ");
    if body.is_empty() {
        title
    } else {
        format!("{title}. {body}")
    }
}

/// The reminder of remote days noted here but not in the system: each day and its times.
pub fn remote_notice(days: &[(Date, Vec<Punch>)]) -> Option<String> {
    const SHOWN: usize = 5;
    if days.is_empty() {
        return None;
    }
    let mut lines: Vec<String> = days
        .iter()
        .take(SHOWN)
        .map(|(d, times)| {
            let j = d.jalali();
            let times: Vec<String> = times.iter().map(|p| clock(p.at)).collect();
            format!(
                "{} {}",
                fa(&format!("{}/{:02}/{:02}", j.year, j.month, j.day)),
                times.join("–")
            )
        })
        .collect();
    if days.len() > SHOWN {
        lines.push(format!(
            "و {} روز دیگر",
            fa(&(days.len() - SHOWN).to_string())
        ));
    }
    lines.push("در شناور، صفحه همان روز را باز کن و «ثبت در سامانه…» را بزن.".into());
    Some(lines.join("\n"))
}

/// The tray's balance line. The UI's sign: a deficit shows negative.
pub fn balance_line(t: &TodayDto) -> String {
    let m = t.month_balance;
    let sign = if m > Minutes::ZERO {
        "−"
    } else if m < Minutes::ZERO {
        "+"
    } else {
        ""
    };
    format!("تراز دوره تا دیروز: {sign}{}", span(m))
}

/// One notification for the requests the system just decided on: the title names the outcome
/// when they all agree; each line is one request.
pub fn decisions_notice(d: &[app_core::service::Decision]) -> Option<(String, String)> {
    use app_core::service::Decided;
    let first = d.first()?;
    let title = if d.iter().all(|x| x.approved == first.approved) {
        if first.approved {
            "درخواست تأیید شد"
        } else {
            "درخواست رد شد"
        }
    } else {
        "درخواست‌ها بررسی شدند"
    };
    let lines: Vec<String> = d
        .iter()
        .take(5)
        .map(|x| {
            let j = x.date.jalali();
            let day = fa(&format!("{:02}/{:02}", j.month, j.day));
            let what = match x.what {
                Decided::Punch { at, kind } => format!(
                    "{} دستی {} ساعت {}",
                    if kind == PunchKind::In {
                        "ورود"
                    } else {
                        "خروج"
                    },
                    day,
                    clock(at)
                ),
                Decided::Leave(domain::LeaveKind::Hourly { start, end }) => {
                    format!("مرخصی ساعتی {} از {} تا {}", day, clock(start), clock(end))
                }
                Decided::Leave(domain::LeaveKind::Daily) => format!("مرخصی روزانه {day}"),
                Decided::Leave(domain::LeaveKind::Unpaid) => format!("مرخصی بدون حقوق {day}"),
                Decided::Leave(domain::LeaveKind::Sick) => format!("استعلاجی {day}"),
                Decided::Leave(domain::LeaveKind::Women) => format!("استعلاجی خانم‌ها {day}"),
                Decided::Mission { start, end } => {
                    format!(
                        "ماموریت دورکاری {} از {} تا {}",
                        day,
                        clock(start),
                        clock(end)
                    )
                }
                Decided::Overtime { start, end } => {
                    format!(
                        "مجوز اضافه‌کار {} از {} تا {}",
                        day,
                        clock(start),
                        clock(end)
                    )
                }
            };
            format!("{} {what}", if x.approved { "✓" } else { "✗" })
        })
        .collect();
    let mut body = lines.join("\n");
    if d.len() > 5 {
        body.push_str(&format!("\nو {} مورد دیگر", fa(&(d.len() - 5).to_string())));
    }
    Some((title.to_owned(), body))
}

/// What the tray says about today: its menu line, and the short title next to the icon.
pub fn tray_text(t: &TodayDto) -> (String, Option<String>) {
    match t.exit {
        ExitState::LeaveAt { at, in_minutes } if in_minutes > Minutes::ZERO => {
            (format!("ساعت رفتن: {}", clock(at)), Some(clock(at)))
        }
        ExitState::LeaveAt { at, .. } => {
            (format!("از {} بدون کسری هستی", clock(at)), Some(clock(at)))
        }
        ExitState::NoPunchYet => ("ورود امروز هنوز نیامده".into(), None),
        ExitState::EveningLeaveBooked => ("مرخصی عصر ثبت شده".into(), None),
        ExitState::OutOfReach { until, left } => (
            format!("تا {} هم کسری {} می‌ماند", clock(until), span(left)),
            None,
        ),
        ExitState::Done { .. } => ("امروز تمام شد".into(), None),
        ExitState::DayOff => ("امروز تعطیل است".into(), None),
        ExitState::DailyLeave => ("امروز مرخصی هستی".into(), None),
        ExitState::Incomplete { .. } => ("ترددهای امروز ناقص است".into(), None),
        ExitState::Unknown => ("شناور".into(), None),
    }
}

/// The exit time to announce, once a day: clocked in, and the zero-deficit time reached.
pub fn due(t: &TodayDto, notified: Option<Date>) -> Option<Minutes> {
    match t.exit {
        ExitState::LeaveAt { at, in_minutes }
            if in_minutes <= Minutes::ZERO && notified != Some(t.date) =>
        {
            Some(at)
        }
        _ => None,
    }
}

/// The heads-up to give, once a day: clocked in, and the leave time `before` minutes away or
/// less (but not yet reached). Returns the leave time and the minutes left.
pub fn due_soon(t: &TodayDto, before: u32, notified: Option<Date>) -> Option<(Minutes, Minutes)> {
    let before = Minutes(i32::try_from(before).ok()?);
    match t.exit {
        ExitState::LeaveAt { at, in_minutes }
            if before > Minutes::ZERO
                && in_minutes > Minutes::ZERO
                && in_minutes <= before
                && notified != Some(t.date) =>
        {
            Some((at, in_minutes))
        }
        _ => None,
    }
}

/// What to say when syncing starts failing: only on the first failure after a success (or
/// after the app starts), never on every poll.
pub fn sync_failure_notice(was_failing: bool, code: Option<ErrorCode>) -> Option<&'static str> {
    let code = code?;
    if was_failing {
        return None;
    }
    Some(match code {
        ErrorCode::Network => "سامانه در دسترس نیست؛ فقط از شبکه اداره وصل می‌شود.",
        ErrorCode::NotLoggedIn | ErrorCode::BadCredentials => {
            "سامانه رمز را نپذیرفت. از تنظیمات دوباره وارد شو."
        }
        _ => "سامانه خطا داد. داده‌های آخرین همگام‌سازی سر جایشان است.",
    })
}

/// Shows a notification of Shenavar's own (a reminder, a decision, a failed sync): nothing at
/// all while «مزاحم نشو» is on. The answer to something the user just did goes through [`tell`].
pub fn notify(app: &AppHandle, title: &str, body: &str) {
    if quiet(app) {
        tracing::debug!("notification held back: do not disturb");
        return;
    }
    tell(app, title, body);
}

/// «مزاحم نشو» is on (config `do_not_disturb`).
pub fn quiet(app: &AppHandle) -> bool {
    app.state::<crate::commands::Shell>()
        .quiet
        .load(Ordering::Relaxed)
}

/// Shows a notification, with the punch-clock sound unless it's turned off (the notification
/// itself is silent: no sound name is set). A failure is only logged. Even under «مزاحم نشو»:
/// for what answers the user's own action (a note from the tray, a batch they sent).
pub fn tell(app: &AppHandle, title: &str, body: &str) {
    let shell = app.state::<crate::commands::Shell>();
    let shown = app.notification().builder().title(title).body(body).show();
    if let Err(e) = shown {
        tracing::warn!(error = %e, "notification failed");
    }
    if shell.sound.load(Ordering::Relaxed) {
        shell.play(&shell.tune());
    }
}

/// How long the page fades out before the window hides (`.win.leaving` in ui/style.css).
const FADE_OUT: Duration = Duration::from_millis(180);

pub fn show_window(app: &AppHandle) {
    if let Some(shell) = app.try_state::<crate::commands::Shell>() {
        // Cancels a hide still fading out.
        shell.shown.fetch_add(1, Ordering::Relaxed);
    }
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
        let _ = app.emit("window-shown", ());
    }
}

/// Instead of closing: the page fades out, then the window hides; Shenavar keeps running in the
/// tray. The first time ever, a (silent) notification says where it went. The hide never waits
/// on the page, and showing the window meanwhile cancels it.
pub fn hide_to_tray(app: &AppHandle) {
    let shell = app.state::<crate::commands::Shell>();
    let generation = shell.shown.load(Ordering::Relaxed);
    let _ = app.emit("window-hiding", ());
    let (app, core) = (app.clone(), shell.app.clone());
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FADE_OUT).await;
        let shell = app.state::<crate::commands::Shell>();
        if shell.shown.load(Ordering::Relaxed) != generation {
            return;
        }
        if let Some(w) = app.get_webview_window("main") {
            let _ = w.hide();
        }
        tracing::debug!("window hidden to the tray");
        // Under «مزاحم نشو» the hint waits for a later close.
        if !quiet(&app) && core.take_close_hint().await.unwrap_or(false) {
            let shown = app
                .notification()
                .builder()
                .title("شناور هنوز باز است")
                .body("در نوار سیستم ماند تا یادآوری‌ها ادامه پیدا کند. با کلیک روی آیکونش باز می‌شود و «خروج از برنامه» در منوی آن، شناور را می‌بندد.")
                .show();
            if let Err(e) = shown {
                tracing::warn!(error = %e, "notification failed");
            }
        }
    });
}

/// The tray and the menu lines `run` keeps up to date.
pub struct Tray {
    icon: TrayIcon,
    status: MenuItem<Wry>,
    balance: MenuItem<Wry>,
    arrive: MenuItem<Wry>,
    leave: MenuItem<Wry>,
}

/// Notes the time now as today's arrival or departure, and says what it means.
fn note_now(core: Arc<AppCore>, app: AppHandle, kind: PunchKind) {
    tauri::async_runtime::spawn(async move {
        let today = match core.today().await {
            Ok(t) => t,
            Err(e) => {
                tracing::warn!(error = %e, "today failed");
                return;
            }
        };
        if let Some(why) = cannot_note(kind, &today) {
            tell(&app, "ثبت نشد", why);
            return;
        }
        match core.note_now(kind).await {
            Ok(t) => {
                let (title, body) = noted_notice(kind, &t);
                tell(&app, &title, &body);
                let _ = app.emit("changed", ());
            }
            Err(e) => {
                tracing::warn!(error = %e, "noting from the tray failed");
                tell(&app, "ثبت نشد", "از «امروز» دوباره امتحان کن.");
            }
        }
    });
}

/// Builds the tray; `run` keeps its lines up to date.
pub fn build(app: &AppHandle, core: Arc<AppCore>) -> tauri::Result<Tray> {
    let status = MenuItem::with_id(app, "status", "شناور", false, None::<&str>)?;
    let balance = MenuItem::with_id(app, "balance", "", false, None::<&str>)?;
    let arrive = MenuItem::with_id(app, "arrive", "ورودم: الان", true, None::<&str>)?;
    let leave = MenuItem::with_id(app, "leave", "خروجم: الان", true, None::<&str>)?;
    let other = MenuItem::with_id(app, "other", "ساعت دیگری…", true, None::<&str>)?;
    let widget = MenuItem::with_id(app, "widget", "ویجت امروز", true, None::<&str>)?;
    let show = MenuItem::with_id(app, "show", "نمایش شناور", true, None::<&str>)?;
    let sync = MenuItem::with_id(app, "sync", "همگام‌سازی", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "خروج از برنامه", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(
        app,
        &[
            &status, &balance, &sep, &arrive, &leave, &other, &sep2, &widget, &show, &sync, &quit,
        ],
    )?;
    let mut tray = TrayIconBuilder::with_id("main")
        .tooltip("شناور")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(move |app, event| {
            let id = event.id.as_ref().to_owned();
            if id == "quit" {
                app.exit(0);
                return;
            }
            // Until the disclaimer is accepted the tray only opens the window, where it waits.
            let (core, app) = (core.clone(), app.clone());
            tauri::async_runtime::spawn(async move {
                if core.disclaimer_accepted().await {
                    tray_action(&core, &app, &id);
                } else {
                    show_window(&app);
                }
            });
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_window(tray.app_handle());
            }
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    Ok(Tray {
        icon: tray.build(app)?,
        status,
        balance,
        arrive,
        leave,
    })
}

/// What a tray row does, once the disclaimer is accepted.
fn tray_action(core: &Arc<AppCore>, app: &AppHandle, id: &str) {
    match id {
        "arrive" => note_now(core.clone(), app.clone(), PunchKind::In),
        "leave" => note_now(core.clone(), app.clone(), PunchKind::Out),
        // Today's form takes any time; the window opens on it.
        "other" => {
            show_window(app);
            let _ = app.emit("open-today", ());
        }
        "widget" => toggle_widget(app),
        "show" => show_window(app),
        "sync" => {
            let (core, app) = (core.clone(), app.clone());
            tauri::async_runtime::spawn(async move {
                let _ = core.sync().await;
                let _ = app.emit("synced", ());
            });
        }
        _ => {}
    }
}

/// The widget window's label; its own capability is `app/capabilities/widget.json`.
pub const WIDGET_LABEL: &str = "widget";

/// The small always-on-top window with today's own numbers (`ui::widget`): shown from the tray's
/// «ویجت امروز» or the title bar's button, and put away the same way. Built the first time it is
/// asked for; after that it is only shown and hidden, so reopening it is instant.
pub fn toggle_widget(app: &AppHandle) {
    if let Some(w) = app.get_webview_window(WIDGET_LABEL) {
        if w.is_visible().unwrap_or(false) {
            let _ = w.hide();
        } else {
            let _ = w.show();
            let _ = w.set_focus();
        }
        return;
    }
    match build_widget(app) {
        Ok(w) => {
            let _ = w.show();
            let _ = w.set_focus();
        }
        Err(e) => tracing::warn!(error = %e, "widget window"),
    }
}

/// Frameless, always on top and out of the taskbar: the same page as the app, in a small window
/// (`ui::widget` mounts there instead of the full app).
fn build_widget(app: &AppHandle) -> tauri::Result<tauri::WebviewWindow> {
    tauri::WebviewWindowBuilder::new(
        app,
        WIDGET_LABEL,
        tauri::WebviewUrl::App("index.html".into()),
    )
    .title("ویجت شناور")
    .inner_size(320.0, 312.0)
    .resizable(false)
    .maximizable(false)
    .minimizable(false)
    .decorations(false)
    .always_on_top(true)
    .skip_taskbar(true)
    .visible(false)
    .build()
}

/// «الف، ب و ج».
fn names_text(names: &[String]) -> String {
    match names {
        [] => String::new(),
        [one] => one.clone(),
        [rest @ .., last] => format!("{} و {last}", rest.join("، ")),
    }
}

/// The notification of colleagues' birthdays today (Settings, «تولد همکاران»).
fn birthdays_text(names: &[String]) -> (String, String) {
    let title = if names.len() == 1 {
        "تولد همکار"
    } else {
        "تولد همکاران"
    };
    (
        title.to_string(),
        format!("امروز تولد {} است؛ تبریک یادت نرود.", names_text(names)),
    )
}

/// «فردا», «یک هفته دیگر», «۳ روز دیگر».
fn when_text(days: u32) -> String {
    match days {
        1 => "فردا".to_string(),
        7 => "یک هفته دیگر".to_string(),
        d => format!("{} روز دیگر", fa(&d.to_string())),
    }
}

/// The notification ahead of colleagues' remembered birthdays, `(days to it, name)`.
fn birthdays_ahead_text(due: &[(u32, String)]) -> (String, String) {
    let names: Vec<String> = due.iter().map(|(_, n)| n.clone()).collect();
    match due {
        [(days, _), rest @ ..] if rest.iter().all(|(d, _)| d == days) => {
            let when = when_text(*days);
            let title = if due.len() == 1 {
                format!("{when} تولد همکار")
            } else {
                format!("{when} تولد همکاران")
            };
            (title, format!("{when} تولد {} است.", names_text(&names)))
        }
        _ => {
            let each: Vec<String> = due
                .iter()
                .map(|(d, n)| format!("{n} ({})", when_text(*d)))
                .collect();
            (
                "تولد همکاران نزدیک است".to_string(),
                format!("تولد {}.", names_text(&each)),
            )
        }
    }
}

/// The notification on the user's own birthday, with the age they turn when known.
fn own_birthday_text(turns: Option<u32>) -> (String, String) {
    let body = match turns {
        Some(n) => format!("{} ساله شدی. روز خوبی داشته باشی!", fa(&n.to_string())),
        None => "روز خوبی داشته باشی!".to_string(),
    };
    ("تولدت مبارک!".to_string(), body)
}

/// The women's day reminder: the period ends on `end`, `left` days from today, without one.
fn women_day_text(end: Date, left: u32) -> (String, String) {
    let j = end.jalali();
    let day = fa(&format!("{:02}/{:02}", j.month, j.day));
    let when = match left {
        0 => "امروز آخرین روز دوره است".to_string(),
        1 => "فردا آخرین روز دوره است".to_string(),
        n => format!("{} روز تا پایان دوره ({day}) مانده", fa(&n.to_string())),
    };
    (
        "استعلاجی خانم‌های این دوره مانده".into(),
        format!("{when} و هنوز ثبتش نکرده‌ای. از صفحه «درخواست‌ها» در شناور بفرستش."),
    )
}

/// Every minute (and when today's times change): refresh the tray, and notify once before and
/// once when it's time to leave.
pub async fn run(core: Arc<AppCore>, app: AppHandle, tray: Tray) {
    let mut notified: Option<Date> = None;
    let mut warned: Option<Date> = None;
    let changed = Arc::new(tokio::sync::Notify::new());
    {
        let changed2 = changed.clone();
        app.listen("changed", move |_| changed2.notify_one());
        let changed = changed.clone();
        app.listen("disclaimer-accepted", move |_| changed.notify_one());
    }
    loop {
        // Nothing is shown or notified until the disclaimer is accepted (asked 1405/09/25).
        if !core.disclaimer_accepted().await {
            let _ = tray.status.set_text("اول متن شناور را بخوان و بپذیر");
            let _ = tray.icon.set_tooltip(Some("شناور"));
            tokio::select! {
                _ = changed.notified() => {}
                _ = tokio::time::sleep(Duration::from_secs(60)) => {}
            }
            continue;
        }
        if let Ok(t) = core.today().await {
            let (line, title) = tray_text(&t);
            let _ = tray.status.set_text(&line);
            let _ = tray.balance.set_text(balance_line(&t));
            let _ = tray.icon.set_tooltip(Some(&line));
            let _ = tray.icon.set_title(title.as_deref());
            let now = clock(t.now);
            let _ = tray.arrive.set_text(format!("ورودم: الان ({now})"));
            let _ = tray.leave.set_text(format!("خروجم: الان ({now})"));
            let config = core.config().await;
            if let Some((at, left)) = due_soon(&t, config.notify_before_minutes, warned) {
                warned = Some(t.date);
                notify(
                    &app,
                    &format!("{} دقیقه تا ساعت رفتن", fa(&left.0.to_string())),
                    &format!("ساعت {} بدون کسری هستی.", clock(at)),
                );
            }
            if let Some(at) = due(&t, notified) {
                notified = Some(t.date);
                warned = Some(t.date);
                if config.notifications {
                    notify(
                        &app,
                        "وقت رفتن است",
                        &format!("از ساعت {} بدون کسری هستی.", clock(at)),
                    );
                }
            }
        }
        match core.birthdays_reminder().await {
            Ok(names) if !names.is_empty() => {
                let (title, body) = birthdays_text(&names);
                notify(&app, &title, &body);
            }
            Ok(_) => {}
            Err(e) => tracing::warn!(error = %e, "birthday reminder"),
        }
        match core.birthdays_ahead_reminder().await {
            Ok(due) if !due.is_empty() => {
                let (title, body) = birthdays_ahead_text(&due);
                notify(&app, &title, &body);
            }
            Ok(_) => {}
            Err(e) => tracing::warn!(error = %e, "birthday ahead reminder"),
        }
        match core.women_day_reminder().await {
            Ok(Some((end, left))) => {
                let (title, body) = women_day_text(end, left);
                notify(&app, &title, &body);
                // The window shows the lotus popup (`ui::lotus`), now or when it next opens.
                let _ = app.emit("women-day", ());
            }
            Ok(None) => {}
            Err(e) => tracing::warn!(error = %e, "women's day reminder"),
        }
        match core.own_birthday_reminder().await {
            Ok(Some(turns)) => {
                let (title, body) = own_birthday_text(turns);
                notify(&app, &title, &body);
            }
            Ok(None) => {}
            Err(e) => tracing::warn!(error = %e, "own birthday reminder"),
        }
        tokio::select! {
            _ = tokio::time::sleep(Duration::from_secs(60)) => {}
            _ = changed.notified() => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::Weekday;
    use dto::{DTO_VERSION, DayKind};

    fn today(exit: ExitState) -> TodayDto {
        let date = Date::from_jalali(1405, 7, 19).unwrap();
        TodayDto {
            version: DTO_VERSION,
            date,
            jalali: date.jalali(),
            weekday: Weekday::Saturday,
            kind: DayKind::Work,
            now: Minutes::hm(17, 50),
            first_in: Some(Minutes::hm(8, 47)),
            punches: vec![],
            leaves: vec![],
            exit,
            if_out_now: None,
            balance_exit: None,
            month_balance: Minutes::ZERO,
            provisional: false,
            assumed_in: None,
            assumed_out: None,
            notes: vec![],
            unpaired: vec![],
        }
    }

    #[test]
    fn the_womens_day_reminder_says_when_the_period_ends() {
        let end = Date::from_jalali(1405, 8, 20).unwrap();
        let (title, body) = women_day_text(end, 3);
        assert!(title.contains("استعلاجی خانم‌ها"));
        assert!(body.contains("۳ روز") && body.contains("۰۸/۲۰"), "{body}");
        assert!(women_day_text(end, 0).1.starts_with("امروز"));
    }

    #[test]
    fn the_birthday_reminder_names_the_colleagues() {
        let (title, body) = birthdays_text(&["همکار".into()]);
        assert_eq!(title, "تولد همکار");
        assert_eq!(body, "امروز تولد همکار است؛ تبریک یادت نرود.");
        let names = ["الف".into(), "ب".into(), "ج".into()];
        let (title, body) = birthdays_text(&names);
        assert_eq!(title, "تولد همکاران");
        assert_eq!(body, "امروز تولد الف، ب و ج است؛ تبریک یادت نرود.");
    }

    #[test]
    fn birthdays_ahead_and_the_users_own() {
        let (title, body) = birthdays_ahead_text(&[(7, "همکار".into())]);
        assert_eq!(title, "یک هفته دیگر تولد همکار");
        assert_eq!(body, "یک هفته دیگر تولد همکار است.");
        let (title, _) = birthdays_ahead_text(&[(3, "الف".into()), (3, "ب".into())]);
        assert_eq!(title, "۳ روز دیگر تولد همکاران");
        assert_eq!(
            birthdays_ahead_text(&[(1, "الف".into())]).1,
            "فردا تولد الف است."
        );
        // Different days: each with its own.
        assert_eq!(
            birthdays_ahead_text(&[(1, "الف".into()), (5, "ب".into())]).1,
            "تولد الف (فردا) و ب (۵ روز دیگر)."
        );
        assert_eq!(
            own_birthday_text(Some(35)),
            (
                "تولدت مبارک!".to_string(),
                "۳۵ ساله شدی. روز خوبی داشته باشی!".to_string()
            )
        );
    }

    #[test]
    fn notifies_once_when_the_exit_time_comes() {
        let before = today(ExitState::LeaveAt {
            at: Minutes::hm(17, 47),
            in_minutes: Minutes(3),
        });
        assert_eq!(due(&before, None), None);
        let after = today(ExitState::LeaveAt {
            at: Minutes::hm(17, 47),
            in_minutes: Minutes(-3),
        });
        assert_eq!(due(&after, None), Some(Minutes::hm(17, 47)));
        assert_eq!(due(&after, Some(after.date)), None, "once a day");
        assert_eq!(due(&today(ExitState::NoPunchYet), None), None);
    }

    #[test]
    fn heads_up_comes_once_within_the_window() {
        let at = Minutes::hm(17, 47);
        let soon = |left| {
            today(ExitState::LeaveAt {
                at,
                in_minutes: Minutes(left),
            })
        };
        assert_eq!(due_soon(&soon(20), 15, None), None, "too early");
        assert_eq!(due_soon(&soon(15), 15, None), Some((at, Minutes(15))));
        assert_eq!(due_soon(&soon(3), 15, None), Some((at, Minutes(3))));
        assert_eq!(
            due_soon(&soon(0), 15, None),
            None,
            "that's the leave-time notice"
        );
        assert_eq!(due_soon(&soon(10), 0, None), None, "off");
        let t = soon(10);
        assert_eq!(due_soon(&t, 15, Some(t.date)), None, "once a day");
    }

    #[test]
    fn sync_failure_is_announced_once_per_streak() {
        assert!(sync_failure_notice(false, Some(ErrorCode::Network)).is_some());
        assert_eq!(sync_failure_notice(true, Some(ErrorCode::Network)), None);
        assert_eq!(sync_failure_notice(false, None), None);
        assert_ne!(
            sync_failure_notice(false, Some(ErrorCode::BadCredentials)),
            sync_failure_notice(false, Some(ErrorCode::Network))
        );
    }

    #[test]
    fn noting_from_the_tray_explains_the_time() {
        let mut t = today(ExitState::LeaveAt {
            at: Minutes::hm(19, 40),
            in_minutes: Minutes(300),
        });
        t.punches = vec![dto::PunchDto {
            at: Minutes::hm(8, 0),
            kind: dto::PunchKind::In,
            status: dto::Approval::Rejected,
            source: dto::PunchSource::Manual,
        }];
        assert!(cannot_note(PunchKind::Out, &t).is_some(), "no arrival yet");
        t.assumed_in = Some(Minutes::hm(10, 20));
        t.notes = vec![TimeNote::LateInCore {
            late: Minutes(20),
            core_start: Minutes::hm(10, 0),
        }];
        assert_eq!(cannot_note(PunchKind::Out, &t), None); // a rejected punch doesn't count
        let now = t.now;
        t.now = Minutes::hm(10, 20);
        assert!(
            cannot_note(PunchKind::Out, &t).is_some(),
            "a departure in the arrival's minute"
        );
        t.now = now;
        t.punches[0].status = dto::Approval::Approved;
        assert!(
            cannot_note(PunchKind::In, &t).is_some(),
            "the system has today"
        );
        t.punches.clear();
        let (title, body) = noted_notice(PunchKind::In, &t);
        assert_eq!(title, "ورود ۱۰:۲۰ یادداشت شد");
        assert_eq!(
            body,
            "بعد از ۱۰:۰۰ آمدی؛ ۰:۲۰ تأخیر دو برابر کم می‌شود.\nساعت رفتن بدون کسری: ۱۹:۴۰"
        );
        // The right-click menu's toast: the same, on one line.
        assert_eq!(
            noted_line(PunchKind::In, &t),
            "ورود ۱۰:۲۰ یادداشت شد. بعد از ۱۰:۰۰ آمدی؛ ۰:۲۰ تأخیر دو برابر کم می‌شود. ساعت رفتن بدون کسری: ۱۹:۴۰"
        );

        t.kind = DayKind::Weekend;
        assert!(cannot_note(PunchKind::In, &t).is_some());
    }

    #[test]
    fn remote_days_are_listed_with_their_times() {
        assert_eq!(remote_notice(&[]), None);
        let d = Date::from_jalali(1405, 7, 14).unwrap();
        let p = |h, kind| Punch {
            date: d,
            at: Minutes::hm(h, 0),
            kind,
            status: domain::ApprovalStatus::Pending,
            source: domain::PunchSource::Manual,
        };
        let body = remote_notice(&[(d, vec![p(8, PunchKind::In), p(17, PunchKind::Out)])]).unwrap();
        assert!(body.starts_with("۱۴۰۵/۰۷/۱۴ ۰۸:۰۰–۱۷:۰۰\n"), "{body}");
        let many: Vec<_> = (0..7).map(|_| (d, vec![])).collect();
        assert!(remote_notice(&many).unwrap().contains("و ۲ روز دیگر"));
    }

    #[test]
    fn decisions_become_one_notice() {
        use app_core::service::{Decided, Decision};
        assert_eq!(decisions_notice(&[]), None);
        let d = Date::from_jalali(1405, 7, 14).unwrap();
        let ok = Decision {
            date: d,
            what: Decided::Punch {
                at: Minutes::hm(8, 30),
                kind: PunchKind::In,
            },
            approved: true,
        };
        let (title, body) = decisions_notice(std::slice::from_ref(&ok)).unwrap();
        assert_eq!(title, "درخواست تأیید شد");
        assert_eq!(body, "✓ ورود دستی ۰۷/۱۴ ساعت ۰۸:۳۰");
        let no = Decision {
            what: Decided::Leave(domain::LeaveKind::Sick),
            approved: false,
            ..ok.clone()
        };
        let (title, body) = decisions_notice(&[ok, no]).unwrap();
        assert_eq!(title, "درخواست‌ها بررسی شدند");
        assert!(body.ends_with("✗ استعلاجی ۰۷/۱۴"), "{body}");
    }

    #[test]
    fn a_decided_mission_is_one_line() {
        use app_core::service::{Decided, Decision};
        let d = Date::from_jalali(1405, 7, 14).unwrap();
        let decided = [Decision {
            date: d,
            what: Decided::Mission {
                start: Minutes::hm(8, 0),
                end: Minutes::hm(17, 0),
            },
            approved: true,
        }];
        let (title, body) = decisions_notice(&decided).unwrap();
        assert_eq!(title, "درخواست تأیید شد");
        assert_eq!(body, "✓ ماموریت دورکاری ۰۷/۱۴ از ۰۸:۰۰ تا ۱۷:۰۰");
    }

    #[test]
    fn tray_shows_the_exit_time_in_persian() {
        let t = today(ExitState::LeaveAt {
            at: Minutes::hm(17, 47),
            in_minutes: Minutes(30),
        });
        assert_eq!(
            tray_text(&t),
            ("ساعت رفتن: ۱۷:۴۷".into(), Some("۱۷:۴۷".into()))
        );
        assert_eq!(tray_text(&today(ExitState::DayOff)).1, None);
        let mut t = today(ExitState::DayOff);
        t.month_balance = Minutes::hm(3, 45);
        assert_eq!(balance_line(&t), "تراز دوره تا دیروز: −۳:۴۵");
        t.month_balance = Minutes::hm(-0, -20);
        assert_eq!(balance_line(&t), "تراز دوره تا دیروز: +۰:۲۰");
    }
}
