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
use dto::{DayKind, ErrorCode, ExitState, NoticeKind, TimeNote, TodayDto};
use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem};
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

/// «شنبه ۱۸ مهر».
fn day_name(d: Date) -> String {
    use domain::Weekday::*;
    const MONTHS: [&str; 12] = [
        "فروردین",
        "اردیبهشت",
        "خرداد",
        "تیر",
        "مرداد",
        "شهریور",
        "مهر",
        "آبان",
        "آذر",
        "دی",
        "بهمن",
        "اسفند",
    ];
    let weekday = match d.weekday() {
        Saturday => "شنبه",
        Sunday => "یکشنبه",
        Monday => "دوشنبه",
        Tuesday => "سه‌شنبه",
        Wednesday => "چهارشنبه",
        Thursday => "پنجشنبه",
        Friday => "جمعه",
    };
    let j = d.jalali();
    let month = MONTHS[usize::from(j.month - 1).min(11)];
    format!("{weekday} {} {month}", fa(&j.day.to_string()))
}

/// A remark on today's arrival or departure (as the Today screen words it).
pub fn note_text(n: TimeNote) -> String {
    match n {
        TimeNote::BeforeFloat { at, float_start } => text::common::note::BeforeFloat {
            at: clock(at),
            float_start: clock(float_start),
        }
        .to_string(),
        TimeNote::LateInCore { late, core_start } => text::common::note::LateInCore {
            core_start: clock(core_start),
            late: span(late),
        }
        .to_string(),
        TimeNote::EarlyInCore { early, core_end } => text::common::note::EarlyInCore {
            core_end: clock(core_end),
            early: span(early),
        }
        .to_string(),
        TimeNote::Overtime { overtime } => text::common::note::overtime(span(overtime)),
        TimeNote::BeforeWindow { at, count_from } => text::common::note::BeforeWindow {
            at: clock(at),
            count_from: clock(count_from),
        }
        .to_string(),
        TimeNote::AfterWindow { at, count_until } => text::common::note::AfterWindow {
            at: clock(at),
            count_until: clock(count_until),
        }
        .to_string(),
        TimeNote::NeedsLeave { at, core_start } => text::common::note::NeedsLeave {
            at: clock(at),
            core_start: clock(core_start),
        }
        .to_string(),
        TimeNote::LongGap { start, end } => text::common::note::LongGap {
            start: clock(start),
            end: clock(end),
        }
        .to_string(),
        TimeNote::Unknown => String::new(),
    }
}

/// Why the tray can't note `kind` now, if it can't.
pub fn cannot_note(kind: PunchKind, t: &TodayDto) -> Option<&'static str> {
    if !matches!(t.kind, DayKind::Work | DayKind::Telework) {
        return Some(text::notice::noted::DAY_OFF);
    }
    if t.punches
        .iter()
        .any(|p| p.status != dto::Approval::Rejected)
    {
        return Some(text::notice::noted::HAS_PUNCHES);
    }
    if kind == PunchKind::Out && t.assumed_in.is_none() {
        return Some(text::notice::noted::ENTRY_FIRST);
    }
    // `note` would refuse it in English (a departure must come after the arrival).
    if kind == PunchKind::Out && t.assumed_in.is_some_and(|a| a >= t.now) {
        return Some(text::notice::noted::EXIT_AFTER_ENTRY);
    }
    None
}

/// The notification after noting today's arrival or departure: what it means.
pub fn noted_notice(kind: PunchKind, t: &TodayDto) -> (String, String) {
    let arrival = kind == PunchKind::In;
    let at = if arrival { t.assumed_in } else { t.assumed_out };
    let title = text::notice::note::Saved {
        side: if arrival {
            text::calendar::table::column::ENTRY
        } else {
            text::calendar::table::column::EXIT
        },
        time: at.map(clock).unwrap_or_default(),
    }
    .to_string();
    let mut lines: Vec<String> = t
        .notes
        .iter()
        .filter(|n| n.on_arrival() == arrival)
        .map(|n| note_text(*n))
        .collect();
    match t.exit {
        ExitState::LeaveAt { at, .. } if arrival => {
            lines.push(text::notice::noted::leave_at(clock(at)))
        }
        ExitState::Done { breakdown } if lines.is_empty() => {
            lines.push(if breakdown.result > Minutes::ZERO {
                text::notice::noted::deficit(span(breakdown.result))
            } else {
                text::notice::noted::NO_DEFICIT.into()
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
        lines.push(text::notice::remote::more(fa(
            &(days.len() - SHOWN).to_string()
        )));
    }
    lines.push(text::notice::remote::HOW.into());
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
    text::tray::line::Balance {
        sign,
        balance: span(m),
    }
    .to_string()
}

/// One notification for the requests the system just decided on: the title names the outcome
/// when they all agree; each line is one request.
pub fn decisions_notice(d: &[app_core::service::Decision]) -> Option<(String, String)> {
    use app_core::service::Decided;
    let first = d.first()?;
    let title = if d.iter().all(|x| x.approved == first.approved) {
        if first.approved {
            text::notice::decided::APPROVED
        } else {
            text::issues::rejected::KIND
        }
    } else {
        text::notice::decided::MIXED
    };
    let lines: Vec<String> = d
        .iter()
        .take(5)
        .map(|x| {
            let j = x.date.jalali();
            let day = fa(&format!("{:02}/{:02}", j.month, j.day));
            let what = match x.what {
                Decided::Punch { at, kind } => text::notice::decided::Punch {
                    side: if kind == PunchKind::In {
                        text::calendar::table::column::ENTRY
                    } else {
                        text::calendar::table::column::EXIT
                    },
                    day,
                    time: clock(at),
                }
                .to_string(),
                Decided::Leave(domain::LeaveKind::Hourly { start, end }) => {
                    text::notice::decided::HourlyLeave {
                        day,
                        from: clock(start),
                        until: clock(end),
                    }
                    .to_string()
                }
                Decided::Leave(domain::LeaveKind::Daily) => text::common::request::daily_leave(day),
                Decided::Leave(domain::LeaveKind::Unpaid) => {
                    text::common::request::unpaid_leave(day)
                }
                Decided::Leave(domain::LeaveKind::Sick) => text::notice::decided::sick_leave(day),
                Decided::Leave(domain::LeaveKind::Women) => text::common::request::women_leave(day),
                Decided::Mission { start, end } => text::notice::decided::Mission {
                    day,
                    from: clock(start),
                    until: clock(end),
                }
                .to_string(),
                Decided::Overtime { start, end } => text::notice::decided::Overtime {
                    day,
                    from: clock(start),
                    until: clock(end),
                }
                .to_string(),
            };
            format!("{} {what}", if x.approved { "✓" } else { "✗" })
        })
        .collect();
    let mut body = lines.join("\n");
    if d.len() > 5 {
        body.push_str(&text::notice::decided::more(fa(&(d.len() - 5).to_string())));
    }
    Some((title.to_owned(), body))
}

/// What the tray says about today: its menu line, and the short title next to the icon.
pub fn tray_text(t: &TodayDto) -> (String, Option<String>) {
    match t.exit {
        ExitState::LeaveAt { at, in_minutes } if in_minutes > Minutes::ZERO => {
            (text::tray::line::leave_at(clock(at)), Some(clock(at)))
        }
        ExitState::LeaveAt { at, .. } => (text::tray::line::past(clock(at)), Some(clock(at))),
        ExitState::NoPunchYet => (text::tray::line::NO_ENTRY.into(), None),
        ExitState::EveningLeaveBooked => (text::today::headline::EVENING_LEAVE.into(), None),
        ExitState::OutOfReach { until, left } => (
            text::tray::line::OutOfReach {
                until: clock(until),
                left: span(left),
            }
            .to_string(),
            None,
        ),
        ExitState::Done { .. } => (text::widget::headline::DONE.into(), None),
        ExitState::DayOff => (text::today::headline::DAY_OFF.into(), None),
        ExitState::DailyLeave => (text::today::headline::DAILY_LEAVE.into(), None),
        ExitState::Incomplete { .. } => (text::today::headline::INCOMPLETE.into(), None),
        ExitState::Unknown => (text::common::APP_NAME.into(), None),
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
        ErrorCode::Network => text::notice::sync::NETWORK,
        ErrorCode::NotLoggedIn | ErrorCode::BadCredentials => text::notice::sync::PASSWORD,
        _ => text::notice::sync::SERVER,
    })
}

/// One line of the bell's list (`AppCore::notices`): a notification as the window shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    pub kind: NoticeKind,
    pub title: String,
    pub text: String,
    /// The day it is about; the list writes it after the text.
    pub about: Option<Date>,
}

impl Kept {
    pub fn new(kind: NoticeKind, title: impl Into<String>, text: impl Into<String>) -> Self {
        Kept {
            kind,
            title: title.into(),
            text: text.into(),
            about: None,
        }
    }
}

/// Keeps notifications in the bell's list, before the OS is asked to show them: «مزاحم نشو»
/// holds back the sound and the pop-up, not the list. The two about the time to go aren't kept:
/// Today's own headline says it, and a day later it means nothing.
pub async fn keep(app: &AppHandle, lines: Vec<Kept>) {
    if lines.is_empty() {
        return;
    }
    let core = app.state::<crate::commands::Shell>().app.clone();
    for l in lines {
        if let Err(e) = core.add_notice(l.kind, &l.title, &l.text, l.about).await {
            tracing::warn!(error = %e, "notification not kept");
        }
    }
    let _ = app.emit("noticed", ());
}

/// A day whose punches came with other times than the user's own note: its title and its line.
pub fn differs_notice(d: &app_core::service::NoteDiffers) -> (String, String) {
    use text::notice::differs as w;
    let day = day_name(d.date);
    let mut parts: Vec<String> = d
        .sides
        .iter()
        .map(|&(kind, noted, system)| {
            let (noted, system) = (clock(noted), clock(system));
            if kind == PunchKind::In {
                w::Entry { system, noted }.to_string()
            } else {
                w::Exit { system, noted }.to_string()
            }
        })
        .collect();
    if let Some(r) = d.result {
        use text::common::result;
        parts.push(if r > Minutes::ZERO {
            result::deficit(span(r))
        } else if r < Minutes::ZERO {
            result::overtime(span(r))
        } else {
            result::EVEN.into()
        });
    }
    (w::title(day), parts.join(" · "))
}

/// The requests the system decided on, a line for each day's: its punches together, every other
/// request on its own.
pub fn decisions_kept(d: &[app_core::service::Decision]) -> Vec<Kept> {
    use app_core::service::Decided;
    use text::notice::list;
    let mut out: Vec<Kept> = Vec::new();
    // The day and answer of the last line, while it is one of punches.
    let mut punches: Option<(Date, bool)> = None;
    for x in d {
        let hours = |start, end| (clock(start), clock(end));
        let what = match x.what {
            Decided::Punch { at, kind } => {
                let side = if kind == PunchKind::In {
                    text::common::punch::ENTRY
                } else {
                    text::common::punch::EXIT
                };
                let one = format!("{side} {}", clock(at));
                if punches == Some((x.date, x.approved))
                    && let Some(last) = out.last_mut()
                {
                    last.text = format!("{}{}{one}", last.text, text::common::LIST_AND);
                    continue;
                }
                one
            }
            Decided::Leave(domain::LeaveKind::Hourly { start, end }) => {
                let (from, until) = hours(start, end);
                list::HourlyLeave { from, until }.to_string()
            }
            Decided::Overtime { start, end } => {
                let (from, until) = hours(start, end);
                list::Overtime { from, until }.to_string()
            }
            Decided::Leave(domain::LeaveKind::Daily) => text::requests::kind::DAILY_LEAVE.into(),
            Decided::Leave(domain::LeaveKind::Unpaid) => text::common::leave_name::UNPAID.into(),
            Decided::Leave(domain::LeaveKind::Sick) => text::common::whole_day::SICK.into(),
            Decided::Leave(domain::LeaveKind::Women) => text::common::whole_day::WOMEN.into(),
            Decided::Mission { .. } => text::requests::kind::MISSION.into(),
        };
        punches = matches!(x.what, Decided::Punch { .. }).then_some((x.date, x.approved));
        let (kind, title) = if x.approved {
            (NoticeKind::Approved, text::notice::decided::APPROVED)
        } else {
            (NoticeKind::Rejected, text::issues::rejected::KIND)
        };
        out.push(Kept {
            about: Some(x.date),
            ..Kept::new(kind, title, what)
        });
    }
    out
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
                .title(text::notice::still_open::TITLE)
                .body(text::notice::still_open::TEXT)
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
    /// «مزاحم نشو», ticked while it is on.
    quiet: CheckMenuItem<Wry>,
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
            tell(&app, text::notice::noted::FAILED, why);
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
                tell(
                    &app,
                    text::notice::noted::FAILED,
                    text::notice::noted::TRY_AGAIN,
                );
            }
        }
    });
}

/// Builds the tray; `run` keeps its lines up to date.
pub fn build(app: &AppHandle, core: Arc<AppCore>) -> tauri::Result<Tray> {
    let status = MenuItem::with_id(app, "status", text::common::APP_NAME, false, None::<&str>)?;
    let balance = MenuItem::with_id(app, "balance", "", false, None::<&str>)?;
    let arrive = MenuItem::with_id(app, "arrive", text::menu::ENTRY_NOW, true, None::<&str>)?;
    let leave = MenuItem::with_id(app, "leave", text::menu::EXIT_NOW, true, None::<&str>)?;
    let other = MenuItem::with_id(
        app,
        "other",
        text::tray::menu::OTHER_TIME,
        true,
        None::<&str>,
    )?;
    let widget = MenuItem::with_id(app, "widget", text::today::WIDGET, true, None::<&str>)?;
    let show = MenuItem::with_id(app, "show", text::tray::menu::SHOW, true, None::<&str>)?;
    let sync = MenuItem::with_id(
        app,
        "sync",
        text::settings::sync::BUTTON,
        true,
        None::<&str>,
    )?;
    let quit = MenuItem::with_id(app, "quit", text::tray::menu::QUIT, true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let quiet = CheckMenuItem::with_id(
        app,
        "quiet",
        text::settings::alerts::DO_NOT_DISTURB,
        true,
        app.state::<crate::commands::Shell>()
            .quiet
            .load(Ordering::Relaxed),
        None::<&str>,
    )?;
    let sep2 = PredefinedMenuItem::separator(app)?;
    let sep3 = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(
        app,
        &[
            &status, &balance, &sep, &arrive, &leave, &other, &sep2, &show, &widget, &sync, &quiet,
            &sep3, &quit,
        ],
    )?;
    let mut tray = TrayIconBuilder::with_id("main")
        .tooltip(text::common::APP_NAME)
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
        quiet,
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
        "quiet" => {
            let (core, app) = (core.clone(), app.clone());
            tauri::async_runtime::spawn(async move {
                let on = !core.config().await.do_not_disturb;
                match core.set_do_not_disturb(on).await {
                    Ok(_) => {
                        let shell = app.state::<crate::commands::Shell>();
                        shell.quiet.store(on, Ordering::Relaxed);
                    }
                    Err(e) => tracing::warn!(error = %e, "do not disturb from the tray failed"),
                }
                // The window's switch and dot follow, and the tick says what was kept.
                let _ = app.emit("changed", ());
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
    let window = tauri::WebviewWindowBuilder::new(
        app,
        WIDGET_LABEL,
        tauri::WebviewUrl::App("index.html".into()),
    );
    crate::commands::see_through(window, app.state::<crate::commands::Shell>().clear)
        .title(text::tray::menu::WIDGET_TITLE)
        .inner_size(320.0, 236.0)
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
        [rest @ .., last] => text::notice::birthday::NamesAnd {
            names: rest.join(text::common::LIST_COMMA),
            last,
        }
        .to_string(),
    }
}

/// The notification of colleagues' birthdays today (Settings, «تولد همکاران»).
fn birthdays_text(names: &[String]) -> (String, String) {
    let title = if names.len() == 1 {
        text::notice::birthday::TITLE_ONE
    } else {
        text::notice::birthday::TITLE_MANY
    };
    (
        title.to_string(),
        text::profile::birthday::today(names_text(names)),
    )
}

/// «فردا», «یک هفته دیگر», «۳ روز دیگر».
fn when_text(days: u32) -> String {
    match days {
        1 => text::common::date::TOMORROW.to_string(),
        7 => text::notice::birthday::IN_A_WEEK.to_string(),
        d => text::common::date::in_days(fa(&d.to_string())),
    }
}

/// The notification ahead of colleagues' remembered birthdays, `(days to it, name)`.
fn birthdays_ahead_text(due: &[(u32, String)]) -> (String, String) {
    let names: Vec<String> = due.iter().map(|(_, n)| n.clone()).collect();
    match due {
        [(days, _), rest @ ..] if rest.iter().all(|(d, _)| d == days) => {
            let when = when_text(*days);
            let title = if due.len() == 1 {
                text::notice::birthday::ahead_one(&when)
            } else {
                text::notice::birthday::ahead_many(&when)
            };
            (
                title,
                text::notice::birthday::AheadText {
                    when,
                    names: names_text(&names),
                }
                .to_string(),
            )
        }
        _ => {
            let each: Vec<String> = due
                .iter()
                .map(|(d, n)| format!("{n} ({})", when_text(*d)))
                .collect();
            (
                text::notice::birthday::NEAR.to_string(),
                text::notice::birthday::near_text(names_text(&each)),
            )
        }
    }
}

/// The notification on the user's own birthday, with the age they turn when known.
fn own_birthday_text(turns: Option<u32>) -> (String, String) {
    let body = match turns {
        Some(n) => text::notice::birthday::own_age(fa(&n.to_string())),
        None => text::notice::birthday::OWN.to_string(),
    };
    (text::today::alerts::BIRTHDAY.to_string(), body)
}

/// The women's day reminder: the period ends on `end`, `left` days from today, without one.
fn women_day_text(end: Date, left: u32) -> (String, String) {
    let j = end.jalali();
    let day = fa(&format!("{:02}/{:02}", j.month, j.day));
    let when = match left {
        0 => text::lotus::left::TODAY.to_string(),
        1 => text::lotus::left::TOMORROW.to_string(),
        n => text::lotus::left::Days {
            n: fa(&n.to_string()),
            day,
        }
        .to_string(),
    };
    (
        text::notice::women_day::TITLE.into(),
        text::notice::women_day::text(when),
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
        app.listen("disclaimer-accepted", {
            let changed = changed.clone();
            move |_| changed.notify_one()
        });
        app.listen("quiet-changed", move |_| changed.notify_one());
    }
    loop {
        // Nothing is shown or notified until the disclaimer is accepted (asked 1405/09/25).
        if !core.disclaimer_accepted().await {
            let _ = tray.status.set_text(text::notice::noted::ACCEPT_FIRST);
            let _ = tray.icon.set_tooltip(Some(text::common::APP_NAME));
            tokio::select! {
                _ = changed.notified() => {}
                _ = tokio::time::sleep(Duration::from_secs(60)) => {}
            }
            continue;
        }
        let _ = tray.quiet.set_checked(core.config().await.do_not_disturb);
        if let Ok(t) = core.today().await {
            let (line, title) = tray_text(&t);
            let _ = tray.status.set_text(&line);
            let _ = tray.balance.set_text(balance_line(&t));
            let _ = tray.icon.set_tooltip(Some(&line));
            let _ = tray.icon.set_title(title.as_deref());
            let now = clock(t.now);
            let _ = tray.arrive.set_text(text::tray::menu::entry_now_at(&now));
            let _ = tray.leave.set_text(text::tray::menu::exit_now_at(now));
            let config = core.config().await;
            if let Some((at, left)) = due_soon(&t, config.notify_before_minutes, warned) {
                warned = Some(t.date);
                notify(
                    &app,
                    &text::notice::exit::before(fa(&left.0.to_string())),
                    &text::notice::exit::before_text(clock(at)),
                );
            }
            if let Some(at) = due(&t, notified) {
                notified = Some(t.date);
                warned = Some(t.date);
                if config.notifications {
                    notify(
                        &app,
                        text::notice::exit::NOW,
                        &text::notice::exit::now_text(clock(at)),
                    );
                }
            }
        }
        match core.birthdays_reminder().await {
            Ok(names) if !names.is_empty() => {
                let (title, body) = birthdays_text(&names);
                keep(&app, vec![Kept::new(NoticeKind::Birthday, &title, &body)]).await;
                notify(&app, &title, &body);
            }
            Ok(_) => {}
            Err(e) => tracing::warn!(error = %e, "birthday reminder"),
        }
        match core.birthdays_ahead_reminder().await {
            Ok(due) if !due.is_empty() => {
                let (title, body) = birthdays_ahead_text(&due);
                keep(&app, vec![Kept::new(NoticeKind::Birthday, &title, &body)]).await;
                notify(&app, &title, &body);
            }
            Ok(_) => {}
            Err(e) => tracing::warn!(error = %e, "birthday ahead reminder"),
        }
        match core.women_day_reminder().await {
            Ok(Some((end, left))) => {
                let (title, body) = women_day_text(end, left);
                let kept = match left {
                    0 => text::notice::list::WOMEN_TODAY.to_owned(),
                    n => text::notice::list::women_left(fa(&n.to_string())),
                };
                let kept = Kept::new(NoticeKind::WomenDay, kept, text::notice::list::WOMEN);
                keep(&app, vec![kept]).await;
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
                keep(&app, vec![Kept::new(NoticeKind::Birthday, &title, &body)]).await;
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
        assert!(title.contains("استعلاجی بانوان"));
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
    fn punches_that_differ_from_the_note_say_how() {
        let d = app_core::service::NoteDiffers {
            date: Date::from_jalali(1405, 7, 18).unwrap(),
            sides: vec![(PunchKind::In, Minutes::hm(9, 30), Minutes::hm(9, 34))],
            result: Some(Minutes(4)),
        };
        let (title, body) = differs_notice(&d);
        assert!(title.contains("شنبه ۱۸ مهر"), "{title}");
        assert!(body.contains("۰۹:۳۴") && body.contains("۰۹:۳۰"), "{body}");
        assert!(body.ends_with("۰:۰۴ کسری"), "{body}");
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
    fn the_list_keeps_a_line_a_request_and_a_day_of_punches() {
        use app_core::service::{Decided, Decision};
        let d = Date::from_jalali(1405, 7, 14).unwrap();
        let of = |date, what, approved| Decision {
            date,
            what,
            approved,
        };
        let punch = |h, kind| Decided::Punch {
            at: Minutes::hm(h, 0),
            kind,
        };
        let kept = decisions_kept(&[
            of(d, punch(8, PunchKind::In), true),
            of(d, punch(17, PunchKind::Out), true),
            of(d.add_days(1), punch(8, PunchKind::In), true),
            of(d, Decided::Leave(domain::LeaveKind::Daily), false),
        ]);
        let got: Vec<_> = kept
            .iter()
            .map(|k| (k.kind, k.title.as_str(), k.text.as_str(), k.about))
            .collect();
        assert_eq!(
            got,
            [
                (
                    NoticeKind::Approved,
                    "درخواست تأیید شد",
                    "ورود ۰۸:۰۰ و خروج ۱۷:۰۰",
                    Some(d)
                ),
                (
                    NoticeKind::Approved,
                    "درخواست تأیید شد",
                    "ورود ۰۸:۰۰",
                    Some(d.add_days(1))
                ),
                (
                    NoticeKind::Rejected,
                    "درخواست رد شد",
                    "مرخصی روزانه",
                    Some(d)
                ),
            ]
        );
        assert!(decisions_kept(&[]).is_empty());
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
        assert_eq!(body, "✓ مأموریت دورکاری ۰۷/۱۴ از ۰۸:۰۰ تا ۱۷:۰۰");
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
