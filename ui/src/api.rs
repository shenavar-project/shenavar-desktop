//! The only door to data: Tauri commands in the desktop app (`app/src/commands.rs`), one
//! function per command. Never HTTP. Every failure comes back as an `ErrorDto`, so screens
//! handle one error type.

use domain::{Date, Weekday};
use dto::{
    AboutDto, DayDetailDto, DiagnosticsDto, ErrorCode, ErrorDto, ExportDto, ExportSheets, HelpDto,
    ImportMapping, ImportPreviewDto, ImportResultDto, IssuesDto, LeavesDto, MonthDto, NotedNowDto,
    PickedFileDto, ProfileDto, ReportFormat, ReportVia, RequestDto, ScreenshotDto, SimulationDto,
    StartupDto, StatusDto, SubmitDto, TodayDto,
};
use serde::Serialize;
use serde::de::DeserializeOwned;
use serde_json::json;
use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    /// `window.__TAURI__.core.invoke` (the app sets `withGlobalTauri`). Throws outside Tauri.
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "core"], js_name = invoke, catch)]
    async fn tauri_invoke(cmd: &str, args: JsValue) -> Result<JsValue, JsValue>;

    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "event"], js_name = listen, catch)]
    async fn tauri_listen(
        event: &str,
        handler: &Closure<dyn FnMut(JsValue)>,
    ) -> Result<JsValue, JsValue>;

    /// The window this page runs in (`getCurrentWindow`), for its label and its own controls.
    #[wasm_bindgen(js_namespace = ["window", "__TAURI__", "window"], js_name = getCurrentWindow, catch)]
    fn tauri_current_window() -> Result<JsValue, JsValue>;
}

/// This window's label: `main`, or `widget` for the small always-on-top one
/// (`reminder::toggle_widget`, `ui::widget`). "main" outside the app.
pub fn window_label() -> String {
    tauri_current_window()
        .ok()
        .and_then(|w| js_sys::Reflect::get(&w, &JsValue::from_str("label")).ok())
        .and_then(|l| l.as_string())
        .unwrap_or_else(|| "main".into())
}

fn window_call(name: &str) {
    let Ok(w) = tauri_current_window() else {
        return;
    };
    let Ok(f) = js_sys::Reflect::get(&w, &JsValue::from_str(name)) else {
        return;
    };
    let Ok(f) = f.dyn_into::<js_sys::Function>() else {
        return;
    };
    let _ = f.call0(&w);
}

/// Puts this window away; the widget is shown again from the tray or the title bar.
pub fn hide_window() {
    window_call("hide");
}

/// The widget's «باز»: the main window comes forward.
pub async fn open_main() -> Result<(), ErrorDto> {
    invoke("show_main", &json!({})).await
}

/// Opens the widget window, or puts it away.
pub async fn toggle_widget() -> Result<(), ErrorDto> {
    invoke("toggle_widget", &json!({})).await
}

/// Who draws the window's title bar: Shenavar (`ours`) or the system (Settings → «نوار عنوان»).
pub async fn set_title_bar(ours: bool) -> Result<StartupDto, ErrorDto> {
    invoke("set_title_bar", &json!({ "ours": ours })).await
}

/// The look «شفاف» was picked, or another one: the window is see-through from the next start on.
pub async fn set_clear_window(on: bool) -> Result<StartupDto, ErrorDto> {
    invoke("set_clear_window", &json!({ "on": on })).await
}

/// Closes Shenavar and opens it again.
pub async fn reopen() -> Result<(), ErrorDto> {
    invoke("reopen", &json!({})).await
}

fn local(code: ErrorCode, message: impl Into<String>) -> ErrorDto {
    ErrorDto {
        version: dto::DTO_VERSION,
        code,
        message: message.into(),
    }
}

/// Values cross the bridge as JSON, exactly as the commands serialize them.
fn to_js<B: Serialize>(args: &B) -> Result<JsValue, ErrorDto> {
    let text =
        serde_json::to_string(args).map_err(|e| local(ErrorCode::Internal, e.to_string()))?;
    js_sys::JSON::parse(&text).map_err(|_| local(ErrorCode::Internal, "bad arguments"))
}

fn from_js<T: DeserializeOwned>(v: &JsValue) -> Result<T, String> {
    let text: String = js_sys::JSON::stringify(v)
        .map_err(|_| "not JSON".to_string())?
        .into();
    serde_json::from_str(&text).map_err(|e| e.to_string())
}

async fn invoke<T: DeserializeOwned, B: Serialize>(cmd: &str, args: &B) -> Result<T, ErrorDto> {
    match tauri_invoke(cmd, to_js(args)?).await {
        Ok(v) => {
            from_js(&v).map_err(|e| local(ErrorCode::Internal, text::errors::code::bad_answer(e)))
        }
        // A command's own error is an `ErrorDto`; anything else is the bridge failing
        // (a missing command, or the page opened outside the app).
        Err(e) => Err(from_js::<ErrorDto>(&e).unwrap_or_else(|_| {
            let what = e.as_string().unwrap_or_else(|| format!("{e:?}"));
            local(ErrorCode::Internal, format!("{cmd}: {what}"))
        })),
    }
}

/// Calls `f` whenever the app emits `event`, for the window's lifetime: `synced` (a
/// background sync finished), `changed` (the tray noted a time), `open-today` (the tray asks
/// for Today's form), `window-hiding` / `window-shown` (closing to the tray, and back),
/// `women-day` (the women's day reminder fired: the lotus popup checks again).
pub async fn on_event(event: &str, f: impl FnMut(JsValue) + 'static) {
    let handler = Closure::<dyn FnMut(JsValue)>::new(f);
    if tauri_listen(event, &handler).await.is_ok() {
        handler.forget();
    }
}

pub async fn status() -> Result<StatusDto, ErrorDto> {
    invoke("status", &json!({})).await
}

/// `force`: end the user's session elsewhere (the new system allows one), once they said so.
pub async fn login(username: &str, password: &str, force: bool) -> Result<StatusDto, ErrorDto> {
    invoke(
        "login",
        &json!({ "username": username, "password": password, "force": force }),
    )
    .await
}

pub async fn logout() -> Result<StatusDto, ErrorDto> {
    invoke("logout", &json!({})).await
}

/// A QR code that signs the user's phone in (`pair::PairDialog`).
pub async fn pair_start() -> Result<dto::PairOfferDto, ErrorDto> {
    invoke("pair_start", &json!({})).await
}

pub async fn pair_status() -> Result<dto::PairStatusDto, ErrorDto> {
    invoke("pair_status", &json!({})).await
}

pub async fn pair_stop() -> Result<(), ErrorDto> {
    invoke("pair_stop", &json!({})).await
}

/// The phones that keep the same notes.
pub async fn links() -> Result<dto::LinksDto, ErrorDto> {
    invoke("links", &json!({})).await
}

pub async fn unlink(id: &str) -> Result<dto::LinksDto, ErrorDto> {
    invoke("unlink", &json!({"id": id})).await
}

/// What the updater knows (no network; `update` events say when it changed).
pub async fn update_status() -> Result<dto::UpdateDto, ErrorDto> {
    invoke("update_status", &json!({})).await
}

/// Asks the releases repo now.
pub async fn update_check() -> Result<dto::UpdateDto, ErrorDto> {
    invoke("update_check", &json!({})).await
}

/// Downloads, installs and restarts into the version found.
pub async fn update_install() -> Result<(), ErrorDto> {
    invoke("update_install", &json!({})).await
}

/// A failed sync shows in the returned status's `last_error`.
pub async fn sync() -> Result<StatusDto, ErrorDto> {
    invoke("sync", &json!({})).await
}

pub async fn connection_test(
    base_url: &str,
    username: &str,
) -> Result<dto::ConnectionTestDto, ErrorDto> {
    invoke(
        "connection_test",
        &json!({ "base_url": base_url, "username": username }),
    )
    .await
}

pub async fn set_base_url(base_url: &str) -> Result<StatusDto, ErrorDto> {
    invoke("set_base_url", &json!({ "base_url": base_url })).await
}

pub async fn today() -> Result<TodayDto, ErrorDto> {
    invoke("today", &json!({})).await
}

pub async fn month(year: i32, month: u8) -> Result<MonthDto, ErrorDto> {
    invoke("month", &json!({ "year": year, "month": month })).await
}

/// The arrival typed on Today (minutes since midnight), or `None` to forget it. Local only.
pub async fn set_typed_arrival(at: Option<i32>) -> Result<TodayDto, ErrorDto> {
    invoke("set_typed_arrival", &json!({ "at": at })).await
}

/// The arrival and departure noted for `date` (any day up to today), minutes since midnight;
/// both `None` forgets them. Local only.
pub async fn note(
    date: Date,
    arrival: Option<i32>,
    departure: Option<i32>,
) -> Result<DayDetailDto, ErrorDto> {
    invoke(
        "note",
        &json!({ "date": date.to_string(), "arrival": arrival, "departure": departure }),
    )
    .await
}

/// One noted time of `date` alone, the arrival (`arrival`) or the departure, `None` to forget it; the other
/// stays as it is. Without its arrival a departure can't stay. Local only.
pub async fn note_side(
    date: Date,
    arrival: bool,
    at: Option<i32>,
) -> Result<DayDetailDto, ErrorDto> {
    invoke(
        "note_side",
        &json!({ "date": date.to_string(), "arrival": arrival, "at": at }),
    )
    .await
}

/// Keeps the user's own note on `date`; a blank one is forgotten.
pub async fn set_day_note(date: Date, text: &str) -> Result<DayDetailDto, ErrorDto> {
    invoke(
        "set_day_note",
        &json!({ "date": date.to_string(), "text": text }),
    )
    .await
}

/// Leaves these days out of the balance, or puts them back.
pub async fn set_skipped(dates: &[Date], skipped: bool) -> Result<(), ErrorDto> {
    let dates: Vec<String> = dates.iter().map(|d| d.to_string()).collect();
    invoke(
        "set_skipped",
        &json!({ "dates": dates, "skipped": skipped }),
    )
    .await
}

/// One work day remote, or at the office, whatever its weekday says.
pub async fn set_remote_day(date: Date, remote: bool) -> Result<StatusDto, ErrorDto> {
    invoke(
        "set_remote_day",
        &json!({ "date": date.to_string(), "remote": remote }),
    )
    .await
}

/// The notifications given, newest first.
pub async fn notices() -> Result<dto::NoticesDto, ErrorDto> {
    invoke("notices", &json!({})).await
}

/// Marks one notification read, or all of them; the list as it is then.
pub async fn read_notices(id: Option<i64>) -> Result<dto::NoticesDto, ErrorDto> {
    invoke("read_notices", &json!({ "id": id })).await
}

/// What `date` would say with these times noted, before they are; nothing is kept.
pub async fn preview_note(
    date: Date,
    arrival: Option<i32>,
    departure: Option<i32>,
) -> Result<dto::NotePreviewDto, ErrorDto> {
    invoke(
        "preview_note",
        &json!({ "date": date.to_string(), "arrival": arrival, "departure": departure }),
    )
    .await
}

/// Notes now as today's arrival (`arrival`) or departure, like the tray's «ورودم: الان»: the
/// right-click menu. Local only, never sent; `noted` false says why it couldn't.
pub async fn note_now(arrival: bool) -> Result<NotedNowDto, ErrorDto> {
    invoke("note_now", &json!({ "arrival": arrival })).await
}

/// The disclaimer of `revision` was read and accepted: the window opens up (config
/// `disclaimer_accepted`).
pub async fn accept_disclaimer(revision: u32) -> Result<StatusDto, ErrorDto> {
    invoke("accept_disclaimer", &json!({ "revision": revision })).await
}

/// Closes Shenavar (the disclaimer declined).
pub async fn quit() -> Result<(), ErrorDto> {
    invoke("quit", &json!({})).await
}

/// The welcome or news slides of app version `version` were closed.
pub async fn set_tour_seen(version: &str) -> Result<StatusDto, ErrorDto> {
    invoke("set_tour_seen", &json!({ "version": version })).await
}

/// The clipboard's text (empty when it holds none), read by the app: the webview can't.
pub async fn read_clipboard() -> Result<String, ErrorDto> {
    invoke("read_clipboard", &json!({})).await
}

/// Puts `text` on the clipboard.
pub async fn write_clipboard(text: &str) -> Result<(), ErrorDto> {
    invoke("write_clipboard", &json!({ "text": text })).await
}

/// Sends one request to the system. Only the confirm dialog (`send.rs`) calls this.
pub async fn submit(req: &RequestDto) -> Result<SubmitDto, ErrorDto> {
    invoke("submit", &json!({ "req": req })).await
}

/// Remote days: the weekdays, and the reminder to enter them in the system. The one-off dates stay as they are.
pub async fn set_remote(weekdays: &[Weekday], remind: bool) -> Result<StatusDto, ErrorDto> {
    invoke(
        "set_remote",
        &json!({ "weekdays": weekdays, "remind": remind }),
    )
    .await
}

/// Today imagined with these times (minutes since midnight). Never stored or sent.
/// A whole imagined day today: stays, hourly leaves or a whole-day leave.
pub async fn simulate_day(day: &dto::SimDayDto) -> Result<SimulationDto, ErrorDto> {
    invoke("simulate_day", &json!({ "day": day })).await
}

pub async fn simulate(arrival: i32, departure: i32) -> Result<SimulationDto, ErrorDto> {
    invoke(
        "simulate",
        &json!({ "arrival": arrival, "departure": departure }),
    )
    .await
}

/// The rules in effect and the required examples worked through them.
pub async fn help() -> Result<HelpDto, ErrorDto> {
    invoke("help", &json!({})).await
}

/// `date`: Jalali `1405/07/19` or ISO `2026-10-11`.
pub async fn day(date: &str) -> Result<DayDetailDto, ErrorDto> {
    invoke("day", &json!({ "date": date })).await
}

/// The current period.
pub async fn issues() -> Result<IssuesDto, ErrorDto> {
    invoke("issues", &json!({ "from": null, "to": null })).await
}

/// The user's details from the server's profile page, and today's birthdays.
pub async fn profile() -> Result<ProfileDto, ErrorDto> {
    invoke("profile", &json!({})).await
}

/// The current period.
pub async fn leaves() -> Result<LeavesDto, ErrorDto> {
    leaves_in(None).await
}

/// The requests of `range`; the current period's without one.
pub async fn leaves_in(range: Option<domain::DateRange>) -> Result<LeavesDto, ErrorDto> {
    let day = |d: domain::Date| crate::format::jalali_path(d.jalali());
    invoke(
        "leaves",
        &json!({ "from": range.map(|r| day(r.start)), "to": range.map(|r| day(r.end)) }),
    )
    .await
}

/// Turns the "time to leave" notification on or off.
pub async fn set_notifications(on: bool) -> Result<StatusDto, ErrorDto> {
    invoke("set_notifications", &json!({ "on": on })).await
}

/// «مزاحم نشو»: no notification of Shenavar's own while on (config `do_not_disturb`).
pub async fn set_do_not_disturb(on: bool) -> Result<StatusDto, ErrorDto> {
    invoke("set_do_not_disturb", &json!({ "on": on })).await
}

/// Whether the system answers now, without signing in: the status, with `reachable` (the
/// profile's dot, between syncs).
pub async fn ping() -> Result<StatusDto, ErrorDto> {
    invoke("ping", &json!({})).await
}

/// The computer's own Do Not Disturb, where it can be read (the app's `quiet::device`).
pub async fn device_quiet() -> Result<bool, ErrorDto> {
    invoke("device_quiet", &json!({})).await
}

/// Whether notifications sound like a punch clock.
pub async fn set_notify_sound(on: bool) -> Result<StatusDto, ErrorDto> {
    invoke("set_notify_sound", &json!({ "on": on })).await
}

/// The punch clock's loudness, percent.
pub async fn set_sound_volume(percent: u8) -> Result<StatusDto, ErrorDto> {
    invoke("set_sound_volume", &json!({ "percent": percent })).await
}

/// Minutes between background syncs.
pub async fn set_poll_minutes(minutes: u32) -> Result<StatusDto, ErrorDto> {
    invoke("set_poll_minutes", &json!({ "minutes": minutes })).await
}

/// Accept the server's TLS certificate unchecked (off by default).
pub async fn set_accept_invalid_certs(on: bool) -> Result<StatusDto, ErrorDto> {
    invoke("set_accept_invalid_certs", &json!({ "on": on })).await
}

/// Whether to notify when the system approves or rejects a request.
pub async fn set_notify_decisions(on: bool) -> Result<StatusDto, ErrorDto> {
    invoke("set_notify_decisions", &json!({ "on": on })).await
}

/// Whether to notify of colleagues' birthdays (on the day, and ahead for remembered ones).
pub async fn set_notify_birthdays(on: bool) -> Result<StatusDto, ErrorDto> {
    invoke("set_notify_birthdays", &json!({ "on": on })).await
}

/// Days ahead to remind of a colleague's birthday (0 = on the day), and the user's own.
/// Whether the colleagues' birthday card opens by itself.
pub async fn set_birthday_popup(on: bool) -> Result<StatusDto, ErrorDto> {
    invoke("set_birthday_popup", &json!({ "on": on })).await
}

pub async fn set_birthday_options(days_before: u32, own: bool) -> Result<StatusDto, ErrorDto> {
    invoke(
        "set_birthday_options",
        &json!({ "days_before": days_before, "own": own }),
    )
    .await
}

/// «ثبت سریع»'s entry and exit for a day with no times, minutes since midnight.
pub async fn set_quick_times(entry: i32, exit: i32) -> Result<StatusDto, ErrorDto> {
    invoke("set_quick_times", &json!({ "entry": entry, "exit": exit })).await
}

/// Whether signing in ends the user's session elsewhere instead of asking.
pub async fn set_close_other_session(on: bool) -> Result<StatusDto, ErrorDto> {
    invoke("set_close_other_session", &json!({ "on": on })).await
}

/// The reason put on every manual punch request (empty: the default).
pub async fn set_remote_as_mission(on: bool) -> Result<StatusDto, ErrorDto> {
    invoke("set_remote_as_mission", &json!({ "on": on })).await
}

pub async fn set_request_reason(text: &str) -> Result<StatusDto, ErrorDto> {
    invoke("set_request_reason", &json!({ "text": text })).await
}

/// «ثبت سریع» for period `month` of `year`: proposals only, for the confirm dialog.
pub async fn quick_fill(year: i32, month: u8) -> Result<dto::QuickFillDto, ErrorDto> {
    invoke("quick_fill", &json!({ "year": year, "month": month })).await
}

/// What `requests` would do once in the system: balances, days, and whether each can go.
/// `strict`: only what each day lacks (the Excel import, «ثبت سریع»), judged as the import does.
pub async fn preview_requests(
    requests: &[RequestDto],
    strict: bool,
) -> Result<dto::RequestPreviewDto, ErrorDto> {
    invoke(
        "preview_requests",
        &json!({ "requests": requests, "strict": strict }),
    )
    .await
}

/// Plays the notification sound once.
pub async fn play_sound() -> Result<(), ErrorDto> {
    invoke("play_sound", &json!({})).await
}

/// Plays sound `id` once (a built-in one, or `custom`), to hear it before choosing it.
pub async fn play_sound_id(id: &str) -> Result<(), ErrorDto> {
    invoke("play_sound", &json!({ "id": id })).await
}

/// Chooses the notification sound (the secret room); the app plays it once.
pub async fn set_sound(id: &str) -> Result<StatusDto, ErrorDto> {
    invoke("set_sound", &json!({ "id": id })).await
}

/// Asks for a sound file (the system's open dialog), keeps it and chooses it; `None` when the
/// dialog is closed.
pub async fn pick_sound() -> Result<Option<StatusDto>, ErrorDto> {
    invoke("pick_sound", &json!({})).await
}

/// The lotus popup's reminder, when it is due.
pub async fn women_day_due() -> Result<Option<dto::WomenDayDto>, ErrorDto> {
    invoke("women_day_due", &json!({})).await
}

/// The lotus popup was closed for the period `key` names.
pub async fn close_women_day(key: &str) -> Result<(), ErrorDto> {
    invoke("close_women_day", &json!({ "key": key })).await
}

/// A heads-up `before_minutes` ahead of the leave time (0 = none); a notice when syncing fails.
pub async fn set_notify_options(
    before_minutes: u32,
    sync_failure: bool,
) -> Result<StatusDto, ErrorDto> {
    invoke(
        "set_notify_options",
        &json!({ "before_minutes": before_minutes, "sync_failure": sync_failure }),
    )
    .await
}

/// Whether Shenavar starts at login, and quietly in the tray.
pub async fn startup() -> Result<StartupDto, ErrorDto> {
    invoke("startup", &json!({})).await
}

pub async fn set_startup(at_login: bool, hidden: bool) -> Result<StartupDto, ErrorDto> {
    invoke(
        "set_startup",
        &json!({ "at_login": at_login, "hidden": hidden }),
    )
    .await
}

/// Whether closing the window keeps Shenavar running in the tray.
pub async fn set_close_to_tray(on: bool) -> Result<StartupDto, ErrorDto> {
    invoke("set_close_to_tray", &json!({ "on": on })).await
}

/// Tells of a batch sent in the background that finished, as a native notification when the
/// window isn't in view (the app decides). Only the result: nothing is sent from it.
pub async fn notify_send_done(title: &str, body: &str) -> Result<(), ErrorDto> {
    invoke("notify_send_done", &json!({ "title": title, "body": body })).await
}

/// The clock's offset from UTC in minutes; `None` = the computer's time zone.
pub async fn set_utc_offset(minutes: Option<i32>) -> Result<StatusDto, ErrorDto> {
    invoke("set_utc_offset", &json!({ "minutes": minutes })).await
}

/// The women's day off: on, its reminder, and how many days before the period's end.
pub async fn set_women_day(
    on: bool,
    notify: bool,
    days_before: u32,
) -> Result<StatusDto, ErrorDto> {
    invoke(
        "set_women_day",
        &json!({ "on": on, "notify": notify, "days_before": days_before }),
    )
    .await
}

/// The rules in effect and `policy.toml`'s (Settings «قوانین»).
pub async fn rules() -> Result<dto::RulesDto, ErrorDto> {
    invoke("rules", &json!({})).await
}

/// Takes `rules` as the rules in effect; sending a default value goes back to it.
pub async fn set_rules(rules: &dto::RuleSetDto) -> Result<dto::RulesDto, ErrorDto> {
    invoke("set_rules", &json!({ "rules": rules })).await
}

/// Periods start on this day of the month (1 = the Jalali month, 21 = the system's pay period).
pub async fn set_period_start_day(day: u8) -> Result<StatusDto, ErrorDto> {
    invoke("set_period_start_day", &json!({ "day": day })).await
}

/// Writes the month to Excel where the user chooses (the save dialog opens in Downloads, with a
/// name to change). `cancelled` when the dialog was closed.
pub async fn export_month(year: i32, month: u8) -> Result<ExportDto, ErrorDto> {
    invoke("export_month", &json!({ "year": year, "month": month })).await
}

/// `from`..`to` as Jalali `1405/07/01`, to Excel where the user chooses (the save dialog).
/// `cancelled` when the dialog was closed.
pub async fn export_range(
    from: &str,
    to: &str,
    sheets: ExportSheets,
) -> Result<ExportDto, ErrorDto> {
    invoke(
        "export_range",
        &json!({ "from": from, "to": to, "sheets": sheets }),
    )
    .await
}

/// The system's own report of pay period `period` (1–12, by the month it ends in) of `year`, in
/// `format`, saved where the user chooses (the save dialog). `cancelled` when it was closed.
pub async fn save_period_report(
    year: i32,
    period: u8,
    format: ReportFormat,
) -> Result<ExportDto, ErrorDto> {
    invoke(
        "save_period_report",
        &json!({ "year": year, "period": period, "format": format }),
    )
    .await
}

/// The system's open dialog, for an Excel file only, and the file read. `None` when closed.
pub async fn pick_excel() -> Result<Option<PickedFileDto>, ErrorDto> {
    invoke("pick_excel", &json!({})).await
}

/// The picked workbook (`PickedFileDto::token`: the app keeps its bytes), read for import
/// (nothing is stored).
pub async fn import_preview(
    token: u32,
    sheet: Option<&str>,
    mapping: Option<ImportMapping>,
) -> Result<ImportPreviewDto, ErrorDto> {
    invoke(
        "import_preview",
        &json!({ "token": token, "sheet": sheet, "mapping": mapping }),
    )
    .await
}

pub async fn import_apply(
    token: u32,
    sheet: Option<&str>,
    mapping: Option<ImportMapping>,
) -> Result<ImportResultDto, ErrorDto> {
    invoke(
        "import_apply",
        &json!({ "token": token, "sheet": sheet, "mapping": mapping }),
    )
    .await
}

pub async fn about() -> Result<AboutDto, ErrorDto> {
    invoke("about", &json!({})).await
}

/// Opens the developer's GitHub page or e-mail.
pub async fn open_contact(via: ReportVia) -> Result<bool, ErrorDto> {
    invoke("open_contact", &json!({ "via": via })).await
}

/// Shows one of the app's own files in the file manager.
pub async fn reveal_own(which: dto::OwnFile) -> Result<bool, ErrorDto> {
    invoke("reveal_own", &json!({ "which": which })).await
}

/// Pictures the window as it is now; the app keeps it for `report`.
pub async fn capture_window() -> Result<ScreenshotDto, ErrorDto> {
    invoke("capture_window", &json!({})).await
}

pub async fn discard_screenshot() -> Result<(), ErrorDto> {
    invoke("discard_screenshot", &json!({})).await
}

/// Writes the report zip and opens the mail client with it, or a new GitHub issue.
pub async fn report(
    note: &str,
    screen: &str,
    with_screenshot: bool,
    via: ReportVia,
) -> Result<DiagnosticsDto, ErrorDto> {
    invoke(
        "report",
        &json!({ "note": note, "screen": screen, "with_screenshot": with_screenshot, "via": via }),
    )
    .await
}

/// Persian text for an error, for banners.
pub fn error_text(e: &ErrorDto) -> String {
    // Already a sentence for the user, from the catalog (a file that isn't Excel, one that can't be saved).
    let persian = |c: char| ('\u{600}'..='\u{6ff}').contains(&c);
    if e.code == ErrorCode::BadRequest && e.message.starts_with(persian) {
        return e.message.clone();
    }
    let (what, show_message) = match e.code {
        ErrorCode::NotLoggedIn => (text::errors::code::NOT_SIGNED_IN.to_string(), false),
        ErrorCode::BadCredentials => (text::errors::code::BAD_CREDENTIALS.to_string(), false),
        ErrorCode::Network => (text::errors::code::NETWORK.to_string(), false),
        ErrorCode::Server => (text::errors::code::SERVER.to_string(), false),
        ErrorCode::BadRequest => (text::errors::code::BAD_REQUEST.to_string(), true),
        ErrorCode::Refused => {
            let m = e.message.to_ascii_lowercase();
            if m.contains("no ") && m.contains("leave to this account") {
                (text::errors::code::LEAVE_KIND_MISSING.to_string(), false)
            } else if m.contains("not open in the system") {
                (text::errors::code::NOT_OPEN.to_string(), false)
            } else {
                (text::errors::code::REFUSED.to_string(), true)
            }
        }
        ErrorCode::Unconfirmed => (text::errors::code::UNCONFIRMED.to_string(), false),
        ErrorCode::Unsupported => (text::errors::code::UNSUPPORTED.to_string(), false),
        ErrorCode::SessionTaken => (text::errors::code::SESSION_ELSEWHERE.to_string(), false),
        ErrorCode::PairUnreachable => (text::errors::code::PAIRING.to_string(), false),
        ErrorCode::Internal | ErrorCode::Unknown => {
            (text::errors::code::INTERNAL.to_string(), true)
        }
    };
    if show_message && !e.message.is_empty() {
        format!("{what} — {}", e.message)
    } else {
        what
    }
}
