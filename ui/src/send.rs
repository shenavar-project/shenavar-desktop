//! Sending requests to the system (manual in/out, leaves, overtime permits, and withdrawing
//! pending ones). The one door to `api::submit`: every request is listed here, with the server it
//! goes to, and goes only when the user presses «ارسال». Each request is sent and reported on its
//! own, so a pair (in and out of a remote day) that is half done shows which half. An edit is the
//! system's own edit where it has one (a leave or a mission), else the new request and then the old
//! one withdrawn only once the new one is in (`Batch::after`).
//!
//! The dialog shows one row per day: a day's manual entry and exit together, and an edit's
//! withdrawal under the time that replaces it. Before sending, a day's times can be changed, the
//! day turned into a daily leave (when both times are new), or the row left out; each change is
//! checked again (`api::preview_requests`: whether each request can go, each day's result, and
//! the period's balance after them). What goes is exactly the flat list the rows make when
//! «ارسال» is pressed (`Plan`), kept as it was for «ارسال دوباره».
//!
//! On a system that files missions (the new one), a remote day whose entry and exit are both new
//! can go as one telework mission instead (1405/09/07): one switch above the rows, starting from
//! Settings' choice (`StatusDto::remote_as_mission`), turns every such row into a mission.

use domain::{Date, Minutes};
use dto::{DayState, ErrorCode, ImportCheck, PunchKind, RequestDto, RequestPreviewDto};
use leptos::prelude::*;
use leptos::task::spawn_local;

use crate::api;
use crate::app::{Icon, ctx};
use crate::fields::{ClockInput, Switch};
use crate::format::{self, balance, clock, day_month, period_title, result_text, weekday_name};
use crate::noted::parse_clock;
use crate::status::{reason_text, request_text};

const ICON_SERVER: &str = "M4 6h16v5H4zM4 13h16v5H4zM7.5 8.5h.01M7.5 15.5h.01";
const ICON_CHECK: &str = "M5 12l5 5 9-10";
const ICON_X: &str = "M6 6l12 12M18 6L6 18";
const ICON_UNDO: &str = "M9 14L4 9l5-5M4 9h11a5 5 0 0 1 0 10h-3";
const ICON_WARN: &str = "M12 3.5l9 16H3zM12 10v4M12 16.8v.2";
pub(crate) const ICON_SEND: &str = "M4 12l16-8-6 16-2.5-6.5z";
const ICON_ARROW: &str = "M19 12H5M11 6l-6 6 6 6";
const ICON_UP: &str = "M12 19V5M5 12l7-7 7 7";
/// A chevron down: the sheet folds away to the pill at the window's foot.
const ICON_AWAY: &str = "M6 9l6 6 6-6";
/// An eye: see the requests being sent.
const ICON_EYE: &str = "M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12zM12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6z";
/// A briefcase: a mission.
const ICON_MISSION: &str = "M4 8h16v11H4zM9 8V5.5h6V8M4 13h16";

/// The dialog's content while it is open.
#[derive(Clone, Default)]
pub struct Batch {
    pub title: String,
    pub requests: Vec<RequestDto>,
    /// `after[i] = Some(j)`: request `i` goes only once request `j` (listed before it) went;
    /// else it is skipped. Withdrawing what an edit replaces waits for its replacement, so a
    /// failed send never leaves neither.
    pub after: Vec<Option<usize>>,
    /// A line under the intro: how the requests were made (e.g. by «ثبت سریع»).
    pub lead: Option<String>,
    /// A word per day on where its times come from («ورود ۸:۱۰ در سامانه هست»).
    pub hints: Vec<(Date, String)>,
    /// Days left out, each with why (shown folded).
    pub left_out: Vec<String>,
    /// Something to look at before sending (e.g. a deficit «ثبت سریع» couldn't clear).
    pub warning: Option<String>,
    /// The batch is the Requests page's queue («ارسال صف»): it is emptied once sending starts,
    /// not when the dialog opens, so a canceled send keeps the requests where they were.
    pub from_queue: bool,
    /// Only what each day lacks (the Excel import, «ثبت سریع»: decided 1405/08/16): every
    /// request must pass the preview's checks before «ارسال», so an edit can't double a punch,
    /// land on a day still to come, or put an exit before the day's entry. Otherwise (a request from the
    /// Requests page, which may be a day's second pair) the checks are only warnings.
    pub strict: bool,
}

/// A request put aside on the Requests page («افزودن به صف») instead of sent at once: it goes
/// with the others when the user presses «ارسال صف». Kept in the window (`Ctx::queue`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Queued {
    pub requests: Vec<RequestDto>,
}

/// The requests waiting in «افزودن به صف» (a day's entry and exit are two): the number on the icons
/// that lead to the queue.
pub fn queued(c: crate::app::Ctx) -> usize {
    c.queue.with(|q| q.iter().map(|x| x.requests.len()).sum())
}

impl Queued {
    /// What the row says: the request in the words the send dialog uses.
    pub fn label(&self) -> String {
        self.requests
            .iter()
            .map(request_text)
            .collect::<Vec<_>>()
            .join("، ")
    }
}

/// Opens the confirm dialog for `requests`; `false` when it didn't open (one is already up, or
/// the system can't take them).
pub fn confirm(title: impl Into<String>, requests: Vec<RequestDto>) -> bool {
    let after = vec![None; requests.len()];
    confirm_after(title, requests, after)
}

/// `confirm`, with `after` (`Batch::after`).
pub fn confirm_after(
    title: impl Into<String>,
    requests: Vec<RequestDto>,
    after: Vec<Option<usize>>,
) -> bool {
    open(Batch {
        title: title.into(),
        requests,
        after,
        ..Batch::default()
    })
}

/// Opens the confirm dialog for a whole batch (nothing when it is empty or one is open).
pub fn open(batch: Batch) -> bool {
    open_in(ctx(), batch)
}

/// `open`, with the context taken beforehand: for a `spawn_local` task, where `ctx()` panics.
/// While another batch is still being sent in the background, says so instead.
pub fn open_in(c: crate::app::Ctx, batch: Batch) -> bool {
    if batch.requests.is_empty() {
        return false;
    }
    // Say what the system can't do here, not after the dialog failed.
    if matches!(c.status.get_untracked(), Some(Ok(s)) if !s.can_submit) {
        crate::app::toast_to(
            c.toast,
            "این سامانه هنوز درخواست از شناور نمی‌گیرد؛ درخواست را در خود سامانه ثبت کن",
        );
        return false;
    }
    // A withdrawal, or an edit (a new request, then the old one withdrawn), needs a system that
    // withdraws: without it the new request would go in and the old one stay, two on the account.
    if batch.requests.iter().any(is_withdrawal)
        && matches!(c.status.get_untracked(), Some(Ok(s)) if !s.can_withdraw)
    {
        crate::app::toast_to(
            c.toast,
            "سامانه جدید هنوز درخواست را از شناور پس نمی‌گیرد؛ برای حذف یا ویرایش، در خود سامانه انجامش بده",
        );
        return false;
    }
    let open = c.send.get_untracked().is_some();
    let away = c.send_away.get_untracked();
    if !open {
        c.send.set(Some(batch));
        true
    } else if away && !c.send_busy.get_untracked() {
        // A finished batch put away: the new one takes its place, from a clean dialog.
        c.send_gen.update(|g| *g += 1);
        c.send_away.set(false);
        c.send.set(Some(batch));
        true
    } else if away {
        crate::app::toast_to(
            c.toast,
            "ارسال قبلی هنوز در پس‌زمینه است؛ از دکمه پایین صفحه ببینش",
        );
        false
    } else {
        // A dialog is already in front being filled in.
        false
    }
}

/// Whether a new batch can be opened now: no dialog in front, and nothing still sending.
pub fn can_open(c: crate::app::Ctx) -> bool {
    c.send.with(Option::is_none) || (c.send_away.get() && !c.send_busy.get())
}

#[derive(Clone, PartialEq)]
enum State {
    Waiting,
    Sending,
    Sent(String),
    /// Not sent: the request it waits for (`Batch::after`) didn't go. Sent again with it.
    Skipped,
    /// `again`: it never reached the system (no connection, or the server failed), so it can be
    /// sent again from here. An `unconfirmed` one may exist: look in the system first.
    Failed {
        text: String,
        unconfirmed: bool,
        again: bool,
    },
}

/// Whether `base_url` is a local test server (the mock) rather than the real system.
pub fn is_local(base_url: &str) -> bool {
    ["//127.0.0.1", "//localhost", "//[::1]"]
        .iter()
        .any(|h| base_url.contains(h))
}

/// A day's new entry or exit, as typed in its field.
#[derive(Clone, Copy)]
struct Part {
    text: RwSignal<String>,
    /// The pending request of the same kind it replaces, withdrawn once it is in.
    replaces: Option<Minutes>,
}

#[derive(Clone)]
struct DayRow {
    date: Date,
    entry: Option<Part>,
    exit: Option<Part>,
    note: String,
    /// Sent as a daily leave instead of its times.
    leave: RwSignal<bool>,
    removed: RwSignal<bool>,
    hint: Option<String>,
    /// A remote day on a system that files missions: its times may go as one mission.
    remote: bool,
    /// The dialog's switch, shared by every row: such a day goes as a mission.
    mission: RwSignal<bool>,
}

impl DayRow {
    /// A daily leave can stand in for a day only when both its times are new.
    fn can_be_leave(&self) -> bool {
        self.entry.is_some_and(|p| p.replaces.is_none())
            && self.exit.is_some_and(|p| p.replaces.is_none())
    }

    /// A mission can stand in for a remote day's times when both are new, as a leave can.
    fn can_be_mission(&self) -> bool {
        self.remote && self.can_be_leave()
    }

    /// It goes as a mission now (the daily-leave choice wins).
    fn as_mission(&self) -> bool {
        self.can_be_mission() && self.mission.get() && !self.leave.get()
    }
}

#[derive(Clone)]
enum Row {
    Day(DayRow),
    /// Requests as given, each with what it waits for (an index within the row).
    Fixed {
        reqs: Vec<RequestDto>,
        after: Vec<Option<usize>>,
        removed: RwSignal<bool>,
    },
}

impl Row {
    fn removed(&self) -> RwSignal<bool> {
        match self {
            Row::Day(d) => d.removed,
            Row::Fixed { removed, .. } => *removed,
        }
    }
}

/// Which request of a row one of the plan's requests is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Slot {
    Entry,
    /// The pending entry the new one replaces.
    EntryOld,
    Exit,
    ExitOld,
    Leave,
    Mission,
    Fixed(usize),
}

/// What is sent: the requests, what each waits for, and the row and slot it came from.
#[derive(Clone, PartialEq, Default, Debug)]
struct Plan {
    requests: Vec<RequestDto>,
    after: Vec<Option<usize>>,
    owner: Vec<(usize, Slot)>,
}

impl Plan {
    fn push(&mut self, row: usize, slot: Slot, req: RequestDto, after: Option<usize>) -> usize {
        self.requests.push(req);
        self.after.push(after);
        self.owner.push((row, slot));
        self.requests.len() - 1
    }

    fn of_row(&self, row: usize) -> impl Iterator<Item = (usize, Slot)> + '_ {
        self.owner
            .iter()
            .enumerate()
            .filter(move |(_, (r, _))| *r == row)
            .map(|(k, (_, s))| (k, *s))
    }
}

/// The rows a batch is shown as. A shape the rows can't show (something waiting for a punch
/// other than its replaced one) keeps the whole batch as one row, as given. `remote`: whether a
/// day may go as a mission (a remote day, on a system that files them); `mission` the switch.
fn rows_of(b: &Batch, remote: impl Fn(Date) -> bool, mission: RwSignal<bool>) -> Vec<Row> {
    let n = b.requests.len();
    let after = |i: usize| b.after.get(i).copied().flatten();
    let whole = || {
        vec![Row::Fixed {
            reqs: b.requests.clone(),
            after: (0..n).map(after).collect(),
            removed: RwSignal::new(false),
        }]
    };
    let hint = |date: Date| {
        b.hints
            .iter()
            .find(|(d, _)| *d == date)
            .map(|(_, h)| h.clone())
    };
    let mut used = vec![false; n];
    let mut rows: Vec<Row> = Vec::new();
    for i in 0..n {
        if used[i] {
            continue;
        }
        match &b.requests[i] {
            RequestDto::ManualPunch {
                date,
                at,
                kind,
                note,
            } if after(i).is_none() => {
                let old = (i + 1..n).find(|&k| {
                    !used[k]
                        && after(k) == Some(i)
                        && matches!(&b.requests[k], RequestDto::WithdrawPunch { date: d, kind: w, .. }
                            if d == date && w == kind)
                });
                if (i + 1..n).any(|k| after(k) == Some(i) && Some(k) != old) {
                    return whole();
                }
                let replaces = old.and_then(|k| {
                    used[k] = true;
                    match &b.requests[k] {
                        RequestDto::WithdrawPunch { at, .. } => Some(*at),
                        _ => None,
                    }
                });
                used[i] = true;
                let part = Part {
                    text: RwSignal::new(clock(*at)),
                    replaces,
                };
                let joins = rows.iter_mut().find_map(|r| match r {
                    Row::Day(d)
                        if d.date == *date
                            && match kind {
                                PunchKind::In => d.entry.is_none(),
                                PunchKind::Out => d.exit.is_none(),
                            } =>
                    {
                        Some(d)
                    }
                    _ => None,
                });
                match (joins, kind) {
                    (Some(d), PunchKind::In) => d.entry = Some(part),
                    (Some(d), PunchKind::Out) => d.exit = Some(part),
                    (None, _) => rows.push(Row::Day(DayRow {
                        date: *date,
                        entry: (*kind == PunchKind::In).then_some(part),
                        exit: (*kind == PunchKind::Out).then_some(part),
                        note: note.clone(),
                        leave: RwSignal::new(false),
                        removed: RwSignal::new(false),
                        hint: hint(*date),
                        remote: remote(*date),
                        mission,
                    })),
                }
            }
            _ => {
                if after(i).is_some() {
                    return whole();
                }
                let mut members = vec![i];
                for (k, &taken) in used.iter().enumerate().skip(i + 1) {
                    if !taken && after(k).is_some_and(|j| members.contains(&j)) {
                        members.push(k);
                    }
                }
                for &k in &members {
                    used[k] = true;
                }
                rows.push(Row::Fixed {
                    reqs: members.iter().map(|&k| b.requests[k].clone()).collect(),
                    after: members
                        .iter()
                        .map(|&k| after(k).and_then(|j| members.iter().position(|&m| m == j)))
                        .collect(),
                    removed: RwSignal::new(false),
                });
            }
        }
    }
    rows
}

/// The requests the rows make now, or the first row whose times don't read.
fn plan(rows: &[Row]) -> Result<Plan, (usize, &'static str)> {
    let mut p = Plan::default();
    for (r, row) in rows.iter().enumerate() {
        if row.removed().get() {
            continue;
        }
        match row {
            Row::Day(d) => {
                if d.leave.get() && d.can_be_leave() {
                    p.push(
                        r,
                        Slot::Leave,
                        RequestDto::DailyLeave {
                            date: d.date,
                            until: None,
                            note: d.note.clone(),
                        },
                        None,
                    );
                    continue;
                }
                let read = |part: Option<Part>, what: &'static str| {
                    part.map(|x| parse_clock(&x.text.get()).map(Minutes).ok_or((r, what)))
                        .transpose()
                };
                let mission = d.as_mission();
                let (from, to) = if mission {
                    (
                        "شروع ماموریت را مثل ۰۸:۳۰ بنویس",
                        "پایان ماموریت را مثل ۱۷:۰۰ بنویس",
                    )
                } else {
                    (
                        "ساعت ورود را مثل ۰۸:۳۰ بنویس",
                        "ساعت خروج را مثل ۱۷:۰۰ بنویس",
                    )
                };
                let entry = read(d.entry, from)?;
                let exit = read(d.exit, to)?;
                if let (Some(a), Some(b)) = (entry, exit)
                    && b <= a
                {
                    return Err((
                        r,
                        if mission {
                            "پایان ماموریت باید بعد از شروعش باشد"
                        } else {
                            "خروج باید بعد از ورود باشد"
                        },
                    ));
                }
                if mission && let (Some(start), Some(end)) = (entry, exit) {
                    p.push(
                        r,
                        Slot::Mission,
                        RequestDto::Mission {
                            date: d.date,
                            start,
                            end,
                            note: d.note.clone(),
                        },
                        None,
                    );
                    continue;
                }
                let parts = [
                    (d.entry, entry, PunchKind::In, Slot::Entry, Slot::EntryOld),
                    (d.exit, exit, PunchKind::Out, Slot::Exit, Slot::ExitOld),
                ];
                for (part, at, kind, slot, old) in parts {
                    let (Some(part), Some(at)) = (part, at) else {
                        continue;
                    };
                    // Back to the time already waiting: nothing to send.
                    if part.replaces == Some(at) {
                        continue;
                    }
                    let new = p.push(
                        r,
                        slot,
                        RequestDto::ManualPunch {
                            date: d.date,
                            at,
                            kind,
                            note: d.note.clone(),
                        },
                        None,
                    );
                    if let Some(was) = part.replaces {
                        p.push(
                            r,
                            old,
                            RequestDto::WithdrawPunch {
                                date: d.date,
                                at: was,
                                kind,
                            },
                            Some(new),
                        );
                    }
                }
            }
            Row::Fixed { reqs, after, .. } => {
                let base = p.requests.len();
                for (k, req) in reqs.iter().enumerate() {
                    let waits = after.get(k).copied().flatten().map(|j| base + j);
                    p.push(r, Slot::Fixed(k), req.clone(), waits);
                }
            }
        }
    }
    Ok(p)
}

/// A request that takes something back.
fn is_withdrawal(r: &RequestDto) -> bool {
    matches!(
        r,
        RequestDto::WithdrawPunch { .. }
            | RequestDto::WithdrawLeave { .. }
            | RequestDto::WithdrawMission { .. }
    )
}

/// Why a request can't go, as the preview says (`dto::RequestPreviewDto::checks`).
fn check_text(c: ImportCheck) -> &'static str {
    match c {
        ImportCheck::Approved => "این ساعت در سامانه تأیید شده است",
        ImportCheck::InSystem => "سامانه برای این روز تردد یا ماموریت دارد",
        ImportCheck::PendingSame => "همین درخواست در انتظار تأیید است",
        ImportCheck::PendingOther => "درخواستی با ساعت دیگر در انتظار است",
        ImportCheck::DayOff => "روز تعطیل است",
        ImportCheck::WomenDayTaken => {
            "استعلاجی خانم‌های این دوره پیش‌تر گرفته شده؛ سامانه شاید نپذیرد"
        }
        ImportCheck::SickDaysUsed => "استعلاجی امسال از سقفش می‌گذرد؛ سامانه شاید نپذیرد",
        ImportCheck::HourlyLeaveTooLong => "مرخصی ساعتی از سقفش بلندتر است؛ سامانه شاید نپذیرد",
        ImportCheck::Future => "این روز هنوز نرسیده",
        ImportCheck::LaterThanNow => "این ساعت هنوز نرسیده",
        ImportCheck::NotSynced => "این روز هنوز از سامانه گرفته نشده",
        ImportCheck::Duplicate => "این روز دو بار آمده",
        ImportCheck::DepartureBeforeArrival => "خروج باید بعد از ورود باشد",
        _ => "",
    }
}

fn slot_word(s: Slot) -> &'static str {
    match s {
        Slot::Entry => "ورود",
        Slot::Exit => "خروج",
        Slot::EntryOld => "حذف ورود قبلی",
        Slot::ExitOld => "حذف خروج قبلی",
        Slot::Leave => "مرخصی",
        Slot::Mission => "ماموریت",
        Slot::Fixed(_) => "",
    }
}

/// `یکشنبه ۱۹ مهر`.
fn day_name(d: Date) -> (String, String) {
    (weekday_name(d.weekday()).to_string(), day_month(d.jalali()))
}

/// One status, as a dot (or a spinner) and a word. Re-made when it changes, so it pops in.
fn status_view(s: Option<State>, withdraws: bool) -> AnyView {
    match s {
        None | Some(State::Waiting) => {
            view! { <span class="st sst"><span class="dot ready"></span>"آماده"</span> }.into_any()
        }
        Some(State::Sending) => view! {
            <span class="st sst"><span class="spin" aria-hidden="true"></span>"در حال ارسال…"</span>
        }
        .into_any(),
        Some(State::Sent(_)) if withdraws => view! {
            <span class="st sst ok"><span class="dot approved"></span>"حذف شد"</span>
        }
        .into_any(),
        Some(State::Sent(id)) => view! {
            <span class="st sst ok"><span class="tick"><Icon d=ICON_CHECK/></span>"ثبت شد"
                <span class="sub">{format!(" · برگه {}", format::fa(&id))}</span></span>
        }
        .into_any(),
        Some(State::Skipped) => {
            view! { <span class="st sst"><span class="dot none-ring"></span>"فرستاده نشد"</span> }
                .into_any()
        }
        Some(State::Failed {
            unconfirmed: true, ..
        }) => view! { <span class="st sst unk"><span class="dot pending"></span>"نامعلوم"</span> }
            .into_any(),
        Some(State::Failed { .. }) if withdraws => {
            view! { <span class="st sst bad"><span class="dot rejected"></span>"حذف نشد"</span> }
                .into_any()
        }
        Some(State::Failed { .. }) => {
            view! { <span class="st sst bad"><span class="dot rejected"></span>"ثبت نشد"</span> }
                .into_any()
        }
    }
}

/// The row's class for its states: lit green once all went, red when one didn't.
fn row_mood(states: &[State]) -> &'static str {
    if states.is_empty() {
        ""
    } else if states.iter().all(|s| matches!(s, State::Sent(_))) {
        " ok"
    } else if states.iter().any(|s| matches!(s, State::Failed { .. })) {
        " bad"
    } else if states.contains(&State::Sending) {
        " busy"
    } else {
        ""
    }
}

/// Mounted once for the whole app; shows while `ctx().send` is set.
#[component]
pub fn SendDialog() -> impl IntoView {
    let c = ctx();
    let states = RwSignal::new(Vec::<State>::new());
    // Shared, so `open_in` can tell a finished batch put away from one still sending.
    let busy = c.send_busy;
    // The plan last sent: what «ارسال دوباره» resends from, and what the rows show states of.
    let sent = StoredValue::new(None::<Plan>);

    let close = move || {
        if busy.get_untracked() {
            // Still sending: put it away instead; the sending goes on.
            c.send_away.set(true);
            return;
        }
        // A canceled batch from the queue leaves the queue as it was: it empties only when
        // the batch starts sending (below), so nothing queued is lost to a cancel.
        c.send.set(None);
        c.send_away.set(false);
        states.set(Vec::new());
        sent.set_value(None);
    };
    let away = move || c.send_away.set(true);
    // A new batch over a finished one put away (`open_in`): its rows start unsent.
    Effect::new(move |first: Option<()>| {
        c.send_gen.track();
        if first.is_some() {
            states.set(Vec::new());
            sent.set_value(None);
        }
    });
    let back = move || c.send_away.set(false);
    let _esc = window_event_listener(leptos::ev::keydown, move |e| {
        if e.key() == "Escape" && c.send.get_untracked().is_some() && !c.send_away.get_untracked() {
            close();
        }
    });

    // Sends `p`, or (`again`) only the requests of the last plan that failed before reaching
    // the system.
    let send = move |p: Option<Plan>, again: bool| {
        if busy.get_untracked() {
            return;
        }
        let p = if again { sent.get_value() } else { p };
        let Some(p) = p else {
            return;
        };
        // A queue sent from here is done with: it lives in the dialog from now on.
        if c.send.with(|b| b.as_ref().is_some_and(|b| b.from_queue)) {
            c.queue.set(Vec::new());
        }
        let which: Vec<usize> = if again {
            let s = states.get_untracked();
            (0..p.requests.len())
                .filter(|&i| {
                    matches!(
                        s.get(i),
                        Some(State::Failed { again: true, .. } | State::Skipped)
                    )
                })
                .collect()
        } else {
            (0..p.requests.len()).collect()
        };
        busy.set(true);
        if again {
            states.update(|s| which.iter().for_each(|&i| s[i] = State::Waiting));
        } else {
            sent.set_value(Some(p.clone()));
            states.set(vec![State::Waiting; p.requests.len()]);
        }
        spawn_local(async move {
            for i in which {
                let req = &p.requests[i];
                let waits = p.after.get(i).copied().flatten();
                if waits.is_some_and(|j| {
                    !matches!(
                        states.try_get_untracked().and_then(|s| s.get(j).cloned()),
                        Some(State::Sent(_))
                    )
                }) {
                    states.try_update(|s| s[i] = State::Skipped);
                    continue;
                }
                states.try_update(|s| s[i] = State::Sending);
                let state = match api::submit(req).await {
                    Ok(r) => State::Sent(r.id),
                    Err(e) => State::Failed {
                        unconfirmed: e.code == ErrorCode::Unconfirmed,
                        again: matches!(e.code, ErrorCode::Network | ErrorCode::Server),
                        text: api::error_text(&e),
                    },
                };
                states.try_update(|s| s[i] = state);
            }
            busy.try_set(false);
            c.refresh();
            // Finished while put away: a native notification too, if the window isn't in view.
            if c.send_away.try_get_untracked() == Some(true)
                && let Some(s) = states.try_get_untracked()
            {
                let (title, body) = done_text(&s);
                let _ = api::notify_send_done(&title, &body).await;
            }
        });
    };

    let dialog = move || {
        c.send.get().map(|b| {
            let base_url = match c.status.get_untracked() {
                Some(Ok(s)) => s.base_url,
                _ => String::new(),
            };
            let local = is_local(&base_url);
            // Which days may go as a mission, and where the switch starts (Settings).
            let (can_mission, remote_days, remote_dates, mission_first) = match c.status.get_untracked() {
                Some(Ok(s)) => (s.can_mission, s.remote_weekdays, s.remote_dates, s.remote_as_mission),
                _ => (false, Vec::new(), Vec::new(), false),
            };
            let mission = RwSignal::new(mission_first);
            let remote = move |d: Date| {
                can_mission && (remote_days.contains(&d.weekday()) || remote_dates.contains(&d))
            };
            let rows = StoredValue::new(rows_of(&b, remote, mission));
            let missions = rows.with_value(|r| {
                r.iter()
                    .filter(|x| matches!(x, Row::Day(d) if d.can_be_mission()))
                    .count()
            });
            let editable = rows.with_value(|r| r.iter().any(|x| matches!(x, Row::Day(_))));
            let planned = Memo::new(move |_| rows.with_value(|r| plan(r)));
            let strict = b.strict;
            let started = move || !states.get().is_empty();
            let done = move || started() && !busy.get();

            // The preview of what the rows would do, with the plan it was made for.
            let preview = RwSignal::new(None::<(Plan, Result<RequestPreviewDto, dto::ErrorDto>)>);
            let generation = StoredValue::new(0u32);
            Effect::new(move |_| {
                // Again after a sync too: what the system has may have changed meanwhile.
                c.epoch.track();
                let Ok(p) = planned.get() else {
                    return;
                };
                if !states.get_untracked().is_empty() {
                    return;
                }
                generation.update_value(|g| *g += 1);
                let mine = generation.get_value();
                spawn_local(async move {
                    let r = api::preview_requests(&p.requests, strict).await;
                    if generation.try_get_value() == Some(mine) {
                        preview.try_set(Some((p, r)));
                    }
                });
            });

            let shown_plan = move || {
                if started() {
                    sent.get_value()
                } else {
                    planned.get().ok()
                }
            };
            let counts = move || {
                let s = states.get();
                let sent_n = s.iter().filter(|x| matches!(x, State::Sent(_))).count();
                let failed = s
                    .iter()
                    .filter(|x| matches!(x, State::Failed { unconfirmed: false, .. }))
                    .count();
                let unknown = s
                    .iter()
                    .filter(|x| matches!(x, State::Failed { unconfirmed: true, .. }))
                    .count();
                let finished = s
                    .iter()
                    .filter(|x| !matches!(x, State::Waiting | State::Sending))
                    .count();
                (s.len(), finished, sent_n, failed, unknown)
            };
            let resend = move || {
                states
                    .get()
                    .iter()
                    .filter(|s| matches!(s, State::Failed { again: true, .. } | State::Skipped))
                    .count()
            };
            let total = move || shown_plan().map_or(0, |p| p.requests.len());
            let days = move || {
                rows.with_value(|r| {
                    r.iter()
                        .filter(|x| matches!(x, Row::Day(_)) && !x.removed().get())
                        .count()
                })
            };
            let title = {
                let t = b.title.clone();
                move || {
                    let (n, _, ok, bad, unk) = counts();
                    if busy.get() {
                        "در حال ارسال…".to_string()
                    } else if n > 0 && ok == n {
                        if n == 1 {
                            "درخواست ثبت شد".into()
                        } else {
                            format!("{} درخواست ثبت شد", format::num(n))
                        }
                    } else if n > 0 {
                        let mut parts = Vec::new();
                        if ok > 0 {
                            parts.push(format!("{} ثبت شد", format::num(ok)));
                        }
                        if bad > 0 {
                            parts.push(format!("{} ثبت نشد", format::num(bad)));
                        }
                        if unk > 0 {
                            parts.push(format!("{} نامعلوم", format::num(unk)));
                        }
                        parts.join("، ")
                    } else {
                        t.clone()
                    }
                }
            };
            let intro = move || {
                if started() {
                    "وضعیت درخواست‌ها را در «فهرست درخواست‌ها» هم می‌بینی. تا تأیید نشده‌اند، از همان‌جا ویرایش یا حذفشان کن.".to_string()
                } else {
                    let n = total();
                    let what = if n == 1 {
                        "یک درخواست".to_string()
                    } else {
                        format!("{} درخواست", format::num(n))
                    };
                    let edit = if editable {
                        " پیش از ارسال، ساعتی را عوض کن، روزی را مرخصی کن یا کنار بگذار."
                    } else {
                        ""
                    };
                    format!("{what} به سامانه می‌رود و منتظر تأیید سرپرست می‌ماند.{edit}")
                }
            };

            let row_views = rows.with_value(|all| {
                all.iter()
                    .cloned()
                    .enumerate()
                    .map(|(r, row)| row_view(r, row, RowCtx { started: Signal::derive(started), states, sent, preview, planned, strict }))
                    .collect_view()
            });

            let unknown_note = move || {
                let p = sent.get_value()?;
                let s = states.get();
                let k = s.iter().position(|x| matches!(x, State::Failed { unconfirmed: true, .. }))?;
                Some(view! {
                    <div class="snote warn" role="status">
                        <Icon d=ICON_WARN/>
                        <span>{format!("معلوم نیست «{}» ثبت شد یا نه. پیش از ارسال دوباره، در سامانه نگاه کن تا دو بار ثبت نشود.", request_text(&p.requests[k]))}</span>
                    </div>
                })
            };
            // Why «ارسال» waits: a time that doesn't read, or (strict) a request that can't go,
            // or a preview not yet made for these rows.
            let invalid = move || -> Option<String> {
                let p = match planned.get() {
                    Err((_, why)) => return Some(why.to_string()),
                    Ok(p) => p,
                };
                if !strict {
                    return None;
                }
                match preview.get() {
                    Some((q, Ok(v))) if q == p => v
                        .checks
                        .iter()
                        .any(|c| *c != ImportCheck::Ok)
                        .then(|| "ردیف‌های قرمز را درست کن یا کنار بگذار".to_string()),
                    Some((q, Err(e))) if q == p => Some(api::error_text(&e)),
                    _ => Some(String::new()),
                }
            };
            let progress = move || {
                let (n, finished, ..) = counts();
                if n == 0 { 0.0 } else { finished as f64 / n as f64 * 100.0 }
            };
            // The checks of the rows as they are now haven't come back yet.
            let checking = move || {
                !started()
                    && planned.get().is_ok_and(|p| !matches!(preview.get(), Some((q, _)) if q == p))
            };

            // Focus goes into the dialog when it opens, and Tab stays in it.
            let sheet = NodeRef::<leptos::html::Div>::new();
            Effect::new(move |_| {
                if let Some(el) = sheet.get() {
                    let _ = el.focus();
                }
            });
            let trap = move |e: leptos::ev::KeyboardEvent| {
                if e.key() == "Tab"
                    && let Some(el) = sheet.get_untracked()
                {
                    keep_focus_in(&el, &e);
                }
            };
            let lead = b.lead.clone();
            let warning = b.warning.clone();
            let left_out = b.left_out.clone();

            view! {
                <div class="modal-bg" class:away=move || c.send_away.get()
                    prop:inert=move || c.send_away.get() on:click=move |_| close()>
                    <div class="modal sheet" role="dialog" aria-modal="true" aria-labelledby="send-title"
                        tabindex="-1" node_ref=sheet on:keydown=trap
                        class:sending=move || busy.get()
                        on:click=|e| e.stop_propagation()>
                        <div class="pbar" class:on=move || started() aria-hidden="true">
                            <span style=move || format!("width: {:.1}%", progress())></span>
                        </div>
                        <header class="stack" style="gap: 8px">
                            <h2 id="send-title" class="mt sheet-title">
                                {move || done().then(|| {
                                    let (n, _, ok, ..) = counts();
                                    let all = n > 0 && ok == n;
                                    view! { <span class=if all { "badge-ok" } else { "badge-part" } aria-hidden="true"><Icon d=if all { ICON_CHECK } else { ICON_WARN }/>{all.then(crate::art::burst)}</span> }
                                })}
                                {title}
                            </h2>
                            <p class="sub">{intro}</p>
                            {lead.map(|l| view! { <p class="sub slead">{l}</p> })}
                        </header>

                        <div class=if local { "srv test" } else { "srv real" }>
                            <Icon d=ICON_SERVER/>
                            <span class="srv-t">
                                <span class="srv-n"><span class="dot"></span>{if local { "سرور آزمایشی" } else { "سامانه حضور و غیاب" }}</span>
                                <span class="ltr srv-a">{base_url.clone()}</span>
                            </span>
                            {local.then(|| view! { <span class="srv-note">"برای امتحان است؛ چیزی به سامانه نمی‌رود"</span> })}
                        </div>

                        {warning.map(|w| view! { <div class="snote warn" role="status"><Icon d=ICON_WARN/><span>{w}</span></div> })}

                        <div>
                            <div class="cap">
                                <span>{move || if started() { "نتیجه".to_string() } else if editable { format!("{} روز", format::num(days())) } else { "درخواست‌ها".to_string() }}</span>
                                <span class="sub" style="font-size: 12px">{move || format!("{} درخواست", format::num(total()))}</span>
                            </div>
                            {(missions > 0).then(|| view! {
                                <div class="smission" class:on=move || mission.get() class:hidden=started>
                                    <span class="smission-ico" aria-hidden="true"><Icon d=ICON_MISSION/></span>
                                    <span class="stack grow" style="gap: 2px">
                                        <span class="v">"ارسال دورکاری به‌صورت ماموریت"</span>
                                        <span class="sub">{move || if mission.get() {
                                            if missions == 1 { "روز دورکاری یک درخواست ماموریت می‌شود، به جای ورود و خروج".to_string() } else { format!("{} روز دورکاری، هر کدام یک درخواست ماموریت به جای ورود و خروج", format::num(missions)) }
                                        } else {
                                            "ورود و خروج روزهای دورکاری جدا فرستاده می‌شوند".to_string()
                                        }}</span>
                                    </span>
                                    <Switch on=Signal::derive(move || mission.get()) label="ارسال دورکاری به‌صورت ماموریت"
                                        set=Callback::new(move |on| mission.set(on)) disabled=Signal::derive(started)/>
                                </div>
                            })}
                            <div class="grp srows" class:checking=checking aria-busy=move || checking().to_string()>{row_views}</div>
                        </div>

                        {move || balance_view(preview.get(), started())}

                        {(!left_out.is_empty()).then(|| view! {
                            <details class="more sleft">
                                <summary>{format!("روزهایی که کنار ماند ({})", format::num(left_out.len()))}</summary>
                                <div class="grp">
                                    {left_out.iter().map(|l| view! { <div class="row"><span class="sub">{l.clone()}</span></div> }).collect_view()}
                                </div>
                            </details>
                        })}

                        {unknown_note}

                        <div class="acts" style="justify-content: flex-end; align-items: center">
                            {move || invalid().filter(|why| !started() && !why.is_empty()).map(|why| view! { <span class="diff sinv" style="margin-inline-end: auto">{why}</span> })}
                            {move || (checking() && invalid().is_none_or(|w| w.is_empty())).then(|| view! {
                                <span class="st scheck" style="margin-inline-end: auto"><span class="spin" aria-hidden="true"></span>"در حال بررسی با سامانه…"</span>
                            })}
                            {move || if done() {
                                view! {
                                    <Show when=move || resend() != 0>
                                        <button class="btn" type="button" style="margin-inline-end: auto"
                                            title="فقط آن‌هایی که به سامانه نرسیدند"
                                            on:click=move |_| send(None, true)>
                                            {move || if resend() == 1 { "ارسال دوباره".to_string() } else { format!("ارسال دوباره ({})", format::num(resend())) }}
                                        </button>
                                    </Show>
                                    <button class="btn pri" type="button" on:click=move |_| close()>"بستن"</button>
                                }.into_any()
                            } else {
                                view! {
                                    {move || if busy.get() {
                                        // The sending goes on; the window is free meanwhile.
                                        view! {
                                            <button class="btn away-btn" type="button" title="ارسال ادامه پیدا می‌کند؛ نتیجه را پایین صفحه می‌بینی"
                                                on:click=move |_| away()>
                                                <Icon d=ICON_AWAY/>"ادامه در پس‌زمینه"
                                            </button>
                                        }.into_any()
                                    } else {
                                        view! { <button class="btn" type="button" on:click=move |_| close()>"انصراف"</button> }.into_any()
                                    }}
                                    <button class="btn pri send-btn" type="button"
                                        disabled=move || busy.get() || invalid().is_some() || planned.get().map_or(true, |p| p.requests.is_empty())
                                        on:click=move |_| send(planned.get_untracked().ok(), false)>
                                        {move || if busy.get() {
                                            view! { <span class="spin light" aria-hidden="true"></span>"در حال ارسال…" }.into_any()
                                        } else if strict && checking() {
                                            view! { <span class="spin light" aria-hidden="true"></span>"در حال بررسی…" }.into_any()
                                        } else {
                                            view! { <Icon d=ICON_SEND/>{if total() == 1 { "ارسال درخواست".to_string() } else { format!("ارسال {} درخواست", format::num(total())) }} }.into_any()
                                        }}
                                    </button>
                                }.into_any()
                            }}
                        </div>
                    </div>
                </div>
            }
        })
    };

    // While the sheet is put away: a pill at the foot of the window, with the progress, then the
    // result; pressing it brings the sheet back.
    let pill = move || {
        (c.send.with(Option::is_some) && c.send_away.get()).then(|| {
            let progress = move || {
                let s = states.get();
                let done = s.iter().filter(|x| !matches!(x, State::Waiting | State::Sending)).count();
                (done, s.len())
            };
            let label = move || {
                let (done, n) = progress();
                if busy.get() {
                    format!("در حال ارسال {} از {}", format::num((done + 1).min(n)), format::num(n))
                } else {
                    done_text(&states.get()).0
                }
            };
            let all_ok = move || {
                let s = states.get();
                !s.is_empty() && s.iter().all(|x| matches!(x, State::Sent(_)))
            };
            view! {
                <div class="send-pill" class:done=move || !busy.get() class:ok=all_ok role="status" aria-live="polite">
                    <button class="send-pill-main" type="button" on:click=move |_| back() title="دیدن درخواست‌ها">
                        {move || if busy.get() {
                            view! { <span class="spin" aria-hidden="true"></span> }.into_any()
                        } else {
                            view! { <span class=if all_ok() { "badge-ok" } else { "badge-part" } aria-hidden="true"><Icon d=if all_ok() { ICON_CHECK } else { ICON_WARN }/>{all_ok().then(crate::art::burst)}</span> }.into_any()
                        }}
                        <span class="send-pill-t">
                            <span>{label}</span>
                            <span class="pill-bar" aria-hidden="true">
                                <span style=move || { let (d, n) = progress(); format!("width: {:.1}%", if n == 0 { 0.0 } else { d as f64 / n as f64 * 100.0 }) }></span>
                            </span>
                        </span>
                        {move || if busy.get() {
                            view! { <span class="pill-eye" aria-hidden="true"><Icon d=ICON_EYE/></span> }.into_any()
                        } else {
                            view! { <span class="sub">"نتیجه"</span> }.into_any()
                        }}
                    </button>
                    <Show when=move || !busy.get()>
                        <button class="ibtn" type="button" aria-label="بستن" on:click=move |_| close()><Icon d=ICON_X/></button>
                    </Show>
                </div>
            }
        })
    };
    view! { {dialog} {pill} }
}

/// A floating box at the foot of the window while requests are queued («افزودن به صف») from
/// a form away from Requests (the calendar's day panel): how many are waiting, and a press opens
/// the confirm dialog for all of them. On `/requests` the queue's own list says the same, so the
/// pill makes way there; it also hides while the confirm dialog is open.
#[component]
pub fn QueuePill() -> impl IntoView {
    let c = ctx();
    let path = leptos_router::hooks::use_location().pathname;
    view! {
        {move || {
            let items = c.queue.get();
            if items.is_empty() || c.send.with(Option::is_some) || path.get() == "/requests" {
                return ().into_any();
            }
            let n_items = items.len();
            let n_reqs: usize = items.iter().map(|q| q.requests.len()).sum();
            let send_all = move |_| {
                let all: Vec<RequestDto> = c
                    .queue
                    .get_untracked()
                    .iter()
                    .flat_map(|q| q.requests.iter().cloned())
                    .collect();
                if all.is_empty() {
                    return;
                }
                let title = if all.len() == 1 {
                    "ارسال درخواست".to_string()
                } else {
                    format!("ارسال صف · {} درخواست", format::num(all.len()))
                };
                open(Batch {
                    title,
                    after: vec![None; all.len()],
                    requests: all,
                    from_queue: true,
                    ..Batch::default()
                });
            };
            view! {
                <div class="send-pill queue-pill" role="status" aria-live="polite">
                    <button class="send-pill-main" type="button" on:click=send_all
                        title="باز کردن پنجرهٔ ارسال" disabled=move || !can_open(c)>
                        <span class="badge-queue" aria-hidden="true"><Icon d=ICON_UP/></span>
                        <span class="send-pill-t">
                            <span>{format!("{} در صف · {} درخواست", format::num(n_items), format::num(n_reqs))}</span>
                            <span class="sub" style="font-size: 12px">"برای ارسال همه، اینجا بزن"</span>
                        </span>
                    </button>
                </div>
            }
            .into_any()
        }}
    }
}

/// The title and body for a batch that finished (`states`): all in, or how many weren't.
fn done_text(states: &[State]) -> (String, String) {
    let n = states.len();
    let ok = states
        .iter()
        .filter(|x| matches!(x, State::Sent(_)))
        .count();
    let unknown = states
        .iter()
        .filter(|x| {
            matches!(
                x,
                State::Failed {
                    unconfirmed: true,
                    ..
                }
            )
        })
        .count();
    let bad = n - ok - unknown;
    if ok == n {
        let title = if n == 1 {
            "درخواست ثبت شد".to_string()
        } else {
            format!("{} درخواست ثبت شد", format::num(n))
        };
        (title, "همه به سامانه رسید و منتظر تأیید سرپرست است.".into())
    } else {
        let mut parts = Vec::new();
        if ok > 0 {
            parts.push(format!("{} ثبت شد", format::num(ok)));
        }
        if bad > 0 {
            parts.push(format!("{} ثبت نشد", format::num(bad)));
        }
        if unknown > 0 {
            parts.push(format!("{} نامعلوم", format::num(unknown)));
        }
        (
            parts.join("، "),
            "شناور را باز کن و نتیجه هر درخواست را ببین؛ آن‌هایی که نرسیدند را از همان‌جا دوباره بفرست.".into(),
        )
    }
}

/// Tab from the dialog's last control goes to its first, Shift+Tab from the first to the last.
pub(crate) fn keep_focus_in(sheet: &web_sys::HtmlElement, e: &leptos::ev::KeyboardEvent) {
    use wasm_bindgen::JsCast;
    let Ok(list) = sheet.query_selector_all(
        "button:not([disabled]), input:not([disabled]), select:not([disabled]), summary, a[href]",
    ) else {
        return;
    };
    let items: Vec<web_sys::HtmlElement> = (0..list.length())
        .filter_map(|i| list.item(i)?.dyn_into().ok())
        .filter(|el: &web_sys::HtmlElement| el.offset_parent().is_some())
        .collect();
    let (Some(first), Some(last)) = (items.first(), items.last()) else {
        return;
    };
    let active = web_sys::window()
        .and_then(|w| w.document())
        .and_then(|d| d.active_element());
    let is = |el: &web_sys::HtmlElement| active.as_ref() == Some(el.unchecked_ref());
    let inside = active
        .as_ref()
        .is_some_and(|a| sheet.contains(Some(a.unchecked_ref())));
    if e.shift_key() && (is(first) || !inside || active.as_ref() == Some(sheet.unchecked_ref())) {
        e.prevent_default();
        let _ = last.focus();
    } else if !e.shift_key() && (is(last) || !inside) {
        e.prevent_default();
        let _ = first.focus();
    }
}

/// What every row reads.
#[derive(Clone, Copy)]
struct RowCtx {
    started: Signal<bool>,
    states: RwSignal<Vec<State>>,
    sent: StoredValue<Option<Plan>>,
    preview: RwSignal<Option<(Plan, Result<RequestPreviewDto, dto::ErrorDto>)>>,
    planned: Memo<Result<Plan, (usize, &'static str)>>,
    /// The checks stop «ارسال» (`Batch::strict`): shown red, not yellow.
    strict: bool,
}

impl RowCtx {
    /// The row's requests in the plan sent, with their states.
    fn sent_states(self, r: usize) -> Vec<(Slot, State, RequestDto)> {
        let s = self.states.get();
        self.sent
            .get_value()
            .map(|p| {
                p.of_row(r)
                    .filter_map(|(k, slot)| Some((slot, s.get(k)?.clone(), p.requests[k].clone())))
                    .collect()
            })
            .unwrap_or_default()
    }

    /// What the preview says is wrong with the row's requests: «ورود: …».
    fn warnings(self, r: usize) -> Vec<String> {
        let Some((p, Ok(v))) = self.preview.get() else {
            return Vec::new();
        };
        p.of_row(r)
            .filter_map(|(k, slot)| {
                let c = *v.checks.get(k)?;
                let why = check_text(c);
                (c != ImportCheck::Ok && !why.is_empty()).then(|| {
                    if slot_word(slot).is_empty() {
                        why.to_string()
                    } else {
                        format!("{}: {why}", slot_word(slot))
                    }
                })
            })
            .collect()
    }

    /// The day's result once the requests are in.
    fn result(self, date: Date) -> Option<DayState> {
        let Some((_, Ok(v))) = self.preview.get() else {
            return None;
        };
        v.days.iter().find(|d| d.date == date).map(|d| d.state)
    }
}

fn result_view(state: Option<DayState>) -> AnyView {
    match state {
        Some(DayState::Complete { breakdown: b, .. }) => {
            let cls = if b.result > Minutes::ZERO {
                if b.late > Minutes::ZERO || b.early > Minutes::ZERO { "core-deficit" } else { "deficit" }
            } else {
                "approved"
            };
            let core = (b.late > Minutes::ZERO || b.early > Minutes::ZERO).then(|| " · کسری ساعت ثابت دو برابر حساب می‌شود".to_string());
            view! {
                <span class="st sres"><span class=format!("dot {cls}")></span>{format!("پس از ارسال: {}", result_text(b.result))}{core}</span>
            }
            .into_any()
        }
        Some(DayState::DailyLeave) => view! {
            <span class="st sres"><span class="dot leave"></span>"پس از ارسال: مرخصی روزانه"</span>
        }
        .into_any(),
        Some(DayState::Incomplete { reason, .. }) => view! {
            <span class="st sres"><span class="dot missing"></span>{format!("پس از ارسال هم ناقص: {}", reason_text(reason))}</span>
        }
        .into_any(),
        _ => ().into_any(),
    }
}

fn row_view(r: usize, row: Row, x: RowCtx) -> impl IntoView {
    let removed = row.removed();
    let style = format!("--i: {}", r.min(12));
    let mine = move || x.sent_states(r);
    let mood = move || row_mood(&mine().into_iter().map(|(_, s, _)| s).collect::<Vec<_>>());
    let invalid = move || matches!(x.planned.get(), Err((bad, _)) if bad == r);
    let warn = move || x.warnings(r);
    match row {
        Row::Day(d) => {
            let (wd, dm) = day_name(d.date);
            let date = d.date;
            let can_leave = d.can_be_leave();
            let leave = d.leave;
            let can_mission = d.can_be_mission();
            let mission = d.mission;
            let as_mission = move || can_mission && mission.get() && !leave.get();
            let field = move |part: Option<Part>, what: &'static str, kind: &'static str| {
                part.map(|p| {
                    let id = format!("send-{r}-{kind}");
                    let for_id = id.clone();
                    // A mission's ends, when the day goes as one.
                    let word = move || match (as_mission(), kind) {
                        (true, "in") => "شروع ماموریت",
                        (true, _) => "پایان ماموریت",
                        _ => what,
                    };
                    view! {
                        <label class="sfield" for=for_id>
                            <span class="sub sword">{word}</span>
                            <ClockInput id=id value=p.text placeholder="۰۸:۳۰" disabled=x.started label=format!("{what} {dm}", dm = day_month(date.jalali()))/>
                            {p.replaces.map(|was| view! { <span class="sub sold">{format!("به جای {} در انتظار", clock(was))}</span> })}
                        </label>
                    }
                })
            };
            let (entry_part, exit_part) = (d.entry, d.exit);
            let fixed_text = move || {
                // Once sent: each part with its status.
                mine()
                    .into_iter()
                    .map(|(slot, s, req)| {
                        let withdraws = is_withdrawal(&req);
                        let what = match (&req, slot) {
                            (RequestDto::ManualPunch { at, .. }, _) => {
                                format!("{} {}", slot_word(slot), clock(*at))
                            }
                            (RequestDto::WithdrawPunch { at, .. }, _) => {
                                format!("{} {}", slot_word(slot), clock(*at))
                            }
                            (RequestDto::DailyLeave { .. }, _) => "مرخصی روزانه".to_string(),
                            (RequestDto::Mission { start, end, .. }, _) => {
                                format!("ماموریت دورکاری {} تا {}", clock(*start), clock(*end))
                            }
                            _ => request_text(&req),
                        };
                        let fail = match &s {
                            State::Failed { text, .. } => Some(text.clone()),
                            _ => None,
                        };
                        view! {
                            <span class="spart">
                                <span>{what}</span>
                                {status_view(Some(s), withdraws)}
                                {fail.map(|t| view! { <span class="diff sfail">{t}</span> })}
                            </span>
                        }
                    })
                    .collect_view()
            };
            view! {
                <div class=move || format!("srow day{}{}{}", mood(), if removed.get() { " out" } else { "" }, if invalid() { " inv" } else { "" })
                    style=style>
                    <div class="srow-head">
                        <span class="when"><span class="wd">{wd}</span><span class="dm">{dm}</span></span>
                        <span class="srow-mid">
                            {d.hint.clone().map(|h| view! { <span class="sub shint">{h}</span> })}
                            {(!d.note.is_empty()).then(|| view! { <span class="sub shint">{format!("توضیح: {}", d.note)}</span> })}
                        </span>
                        {move || if x.started.get() {
                            ().into_any()
                        } else if removed.get() {
                            view! {
                                <button class="btn sm" type="button" on:click=move |_| removed.set(false)>
                                    <Icon d=ICON_UNDO/>"برگرداندن"
                                </button>
                            }.into_any()
                        } else {
                            view! {
                                <button class="ibtn" type="button" title="کنار گذاشتن این روز" aria-label=format!("کنار گذاشتن {}", day_month(date.jalali()))
                                    on:click=move |_| removed.set(true)>
                                    <Icon d=ICON_X/>
                                </button>
                            }.into_any()
                        }}
                    </div>
                    {move || if removed.get() {
                        view! { <div class="srow-body"><span class="sub">"فرستاده نمی‌شود"</span></div> }.into_any()
                    } else if x.started.get() {
                        view! { <div class="srow-body sparts">{fixed_text}</div> }.into_any()
                    } else {
                        let entry = field(entry_part, "ورود", "in");
                        let exit = field(exit_part, "خروج", "out");
                        view! {
                            <div class="srow-body">
                                {can_leave.then(|| view! {
                                    <span class="seg sseg" role="group" aria-label="نوع درخواست">
                                        // A remote day going as a mission (the dialog's switch) says so here.
                                        <button type="button" class:mis=as_mission aria-pressed=move || (!leave.get()).to_string() on:click=move |_| leave.set(false)>
                                            {move || if as_mission() {
                                                view! { <span class="mis-in"><Icon d=ICON_MISSION/>"ماموریت"</span> }.into_any()
                                            } else {
                                                view! { <span>"ورود و خروج"</span> }.into_any()
                                            }}
                                        </button>
                                        <button type="button" aria-pressed=move || leave.get().to_string() on:click=move |_| leave.set(true)>"مرخصی روزانه"</button>
                                    </span>
                                })}
                                <span class="sfields" class:hidden=move || leave.get() && can_leave>{entry}{exit}</span>
                                <span class="sub sleave" class:hidden=move || !(leave.get() && can_leave)>"یک روز از سهمیه مرخصی کم می‌شود"</span>
                            </div>
                        }.into_any()
                    }}
                    {move || (!removed.get() && !x.started.get()).then(|| view! {
                        <div class="srow-foot">
                            {result_view(x.result(date))}
                            {warn().into_iter().map(|w| view! { <span class="st swarn"><span class=if x.strict { "dot rejected" } else { "dot pending" }></span>{w}</span> }).collect_view()}
                        </div>
                    })}
                </div>
            }
            .into_any()
        }
        Row::Fixed { reqs, after, .. } => {
            let lines = reqs
                .iter()
                .enumerate()
                .map(|(k, req)| {
                    let text = request_text(req);
                    let note = match req {
                        RequestDto::ManualPunch { note, .. }
                        | RequestDto::HourlyLeave { note, .. }
                        | RequestDto::DailyLeave { note, .. }
                        | RequestDto::SickLeave { note, .. }
                        | RequestDto::OvertimePermit { note, .. } => note.clone(),
                        _ => String::new(),
                    };
                    let withdraws = is_withdrawal(req);
                    let waits = after.get(k).copied().flatten().is_some();
                    let state = move || {
                        mine()
                            .into_iter()
                            .find(|(slot, ..)| *slot == Slot::Fixed(k))
                            .map(|(_, s, _)| s)
                    };
                    view! {
                        <div class="sline">
                            <span class="stack" style="gap: 2px">
                                <span class="v">{text}</span>
                                {(!note.is_empty()).then(|| view! { <span class="sub" style="font-size: 12px">{format!("توضیح: {note}")}</span> })}
                                {waits.then(|| view! { <span class="sub" style="font-size: 12px">"فقط پس از ثبت درخواست تازه"</span> })}
                                {move || match state() {
                                    Some(State::Failed { text, .. }) => view! { <span class="diff" style="font-size: 12px">{text}</span> }.into_any(),
                                    _ => ().into_any(),
                                }}
                            </span>
                            {move || status_view(state(), withdraws)}
                        </div>
                    }
                })
                .collect_view();
            view! {
                <div class=move || format!("srow{}", mood()) style=style>
                    {lines}
                    {move || (!x.started.get()).then(|| {
                        let w = warn();
                        (!w.is_empty()).then(|| view! {
                            <div class="srow-foot">
                                {w.into_iter().map(|w| view! { <span class="st swarn"><span class=if x.strict { "dot rejected" } else { "dot pending" }></span>{w}</span> }).collect_view()}
                            </div>
                        })
                    })}
                </div>
            }
            .into_any()
        }
    }
}

/// The balance of each period the requests touch, now and after them.
fn balance_view(
    preview: Option<(Plan, Result<RequestPreviewDto, dto::ErrorDto>)>,
    started: bool,
) -> AnyView {
    let Some((_, Ok(v))) = preview else {
        return ().into_any();
    };
    let lines = v
        .periods
        .into_iter()
        .filter(|p| p.before != p.after)
        .map(|p| {
            let cls = if p.after > Minutes::ZERO {
                "deficit"
            } else {
                "approved"
            };
            view! {
                <div class="sbal-row">
                    <span class="k">{format!("تراز {}", period_title(p.month, p.range))}</span>
                    <span class="sbal-v">
                        <span class="ltr was">{balance(p.before)}</span>
                        <Icon d=ICON_ARROW/>
                        <span class=format!("ltr now {cls}")>{balance(p.after)}</span>
                    </span>
                </div>
            }
        })
        .collect::<Vec<_>>();
    if lines.is_empty() {
        return ().into_any();
    }
    view! {
        <div class="grp sbal" class:dim=started>
            <span class="cap" style="padding: 0">{if started { "تراز، اگر همه ثبت شود" } else { "تراز دوره پس از ارسال" }}</span>
            {lines}
        </div>
    }
    .into_any()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_servers_are_told_apart() {
        assert!(super::is_local("http://127.0.0.1:8787"));
        assert!(super::is_local("http://localhost:8787"));
        assert!(!super::is_local("https://eos.example.com"));
    }

    fn day(d: u8) -> Date {
        Date::from_jalali(1405, 7, d).unwrap()
    }

    fn mp(d: u8, h: i32, kind: PunchKind) -> RequestDto {
        RequestDto::ManualPunch {
            date: day(d),
            at: Minutes::hm(h, 0),
            kind,
            note: String::new(),
        }
    }

    /// The rows of `b` on a system without missions.
    fn rows_plain(b: &Batch) -> Vec<Row> {
        rows_of(b, |_| false, RwSignal::new(false))
    }

    fn batch(requests: Vec<RequestDto>, after: Vec<Option<usize>>) -> Batch {
        Batch {
            title: String::new(),
            requests,
            after,
            ..Batch::default()
        }
    }

    #[test]
    fn a_days_entry_and_exit_are_one_row_and_go_as_given() {
        let reqs = vec![
            mp(12, 8, PunchKind::In),
            mp(12, 17, PunchKind::Out),
            mp(13, 17, PunchKind::Out),
        ];
        let b = batch(reqs.clone(), vec![None; 3]);
        let rows = rows_plain(&b);
        assert_eq!(rows.len(), 2);
        let p = plan(&rows).unwrap();
        assert_eq!(p.requests, reqs);
        assert_eq!(p.after, [None, None, None]);
        assert_eq!(
            p.owner,
            [(0, Slot::Entry), (0, Slot::Exit), (1, Slot::Exit)]
        );
    }

    #[test]
    fn edits_leave_and_left_out_rows_change_what_goes() {
        let b = batch(
            vec![
                mp(12, 8, PunchKind::In),
                mp(12, 17, PunchKind::Out),
                mp(13, 9, PunchKind::In),
            ],
            vec![None; 3],
        );
        let rows = rows_plain(&b);
        let Row::Day(d12) = &rows[0] else { panic!() };
        let Row::Day(d13) = &rows[1] else { panic!() };
        d12.exit.unwrap().text.set("۱۸:۱۵".into());
        assert_eq!(
            plan(&rows).unwrap().requests[1],
            RequestDto::ManualPunch {
                date: day(12),
                at: Minutes::hm(18, 15),
                kind: PunchKind::Out,
                note: String::new()
            }
        );
        // Both times new: the day can be a daily leave instead.
        assert!(d12.can_be_leave() && !d13.can_be_leave());
        d12.leave.set(true);
        d13.removed.set(true);
        assert_eq!(
            plan(&rows).unwrap().requests,
            [RequestDto::DailyLeave {
                date: day(12),
                until: None,
                note: String::new()
            }]
        );
        // A time that doesn't read, or an exit before the entry, stops the send.
        d12.leave.set(false);
        d12.entry.unwrap().text.set("۸".into());
        assert_eq!(plan(&rows).unwrap_err().0, 0);
        d12.entry.unwrap().text.set("۱۹:۰۰".into());
        assert_eq!(plan(&rows).unwrap_err().1, "خروج باید بعد از ورود باشد");
    }

    #[test]
    fn an_edit_withdraws_the_old_request_after_its_replacement() {
        let reqs = vec![
            mp(12, 17, PunchKind::Out),
            RequestDto::WithdrawPunch {
                date: day(12),
                at: Minutes::hm(16, 0),
                kind: PunchKind::Out,
            },
        ];
        let rows = rows_plain(&batch(reqs.clone(), vec![None, Some(0)]));
        assert_eq!(rows.len(), 1);
        let p = plan(&rows).unwrap();
        assert_eq!(p.requests, reqs);
        assert_eq!(p.after, [None, Some(0)]);
        // Back to the time already waiting: nothing to send for it.
        let Row::Day(d) = &rows[0] else { panic!() };
        d.exit.unwrap().text.set("۱۶:۰۰".into());
        assert!(plan(&rows).unwrap().requests.is_empty());
    }

    #[test]
    fn other_requests_keep_their_order_and_what_they_wait_for() {
        let leave = RequestDto::DailyLeave {
            date: day(14),
            until: None,
            note: String::new(),
        };
        let withdraw = RequestDto::WithdrawLeave {
            id: "9@x".into(),
            date: day(14),
            until: None,
        };
        let reqs = vec![mp(12, 8, PunchKind::In), leave, withdraw];
        let rows = rows_plain(&batch(reqs.clone(), vec![None, None, Some(1)]));
        assert_eq!(rows.len(), 2);
        let p = plan(&rows).unwrap();
        assert_eq!(p.requests, reqs);
        assert_eq!(p.after, [None, None, Some(1)]);
        // A punch something else waits for: the batch stays whole, as given.
        let odd = vec![mp(12, 8, PunchKind::In), mp(12, 17, PunchKind::Out)];
        let rows = rows_plain(&batch(odd.clone(), vec![None, Some(0)]));
        assert_eq!(rows.len(), 1);
        assert!(matches!(rows[0], Row::Fixed { .. }));
        assert_eq!(plan(&rows).unwrap().after, [None, Some(0)]);
    }

    #[test]
    fn a_remote_day_goes_as_one_mission_while_the_switch_is_on() {
        let reqs = vec![
            mp(12, 8, PunchKind::In),
            mp(12, 17, PunchKind::Out),
            mp(13, 9, PunchKind::In),
            mp(14, 8, PunchKind::In),
            mp(14, 16, PunchKind::Out),
        ];
        let switch = RwSignal::new(true);
        // The 12th and 13th are remote days; the 14th is at the office.
        let rows = rows_of(
            &batch(reqs.clone(), vec![None; 5]),
            |d| d != day(14),
            switch,
        );
        let Row::Day(d12) = &rows[0] else { panic!() };
        let Row::Day(d13) = &rows[1] else { panic!() };
        assert!(d12.can_be_mission() && !d13.can_be_mission());
        let p = plan(&rows).unwrap();
        assert_eq!(
            p.requests,
            [
                RequestDto::Mission {
                    date: day(12),
                    start: Minutes::hm(8, 0),
                    end: Minutes::hm(17, 0),
                    note: String::new(),
                },
                reqs[2].clone(),
                reqs[3].clone(),
                reqs[4].clone(),
            ]
        );
        assert_eq!(p.owner[0], (0, Slot::Mission));
        // Its times still edit; an end before the start stops the send.
        d12.exit.unwrap().text.set("۰۷:۰۰".into());
        assert_eq!(
            plan(&rows).unwrap_err().1,
            "پایان ماموریت باید بعد از شروعش باشد"
        );
        d12.exit.unwrap().text.set("۱۷:۰۰".into());
        // A daily leave wins over the mission; off, the day is its entry and exit again.
        d12.leave.set(true);
        assert!(matches!(
            plan(&rows).unwrap().requests[0],
            RequestDto::DailyLeave { .. }
        ));
        d12.leave.set(false);
        switch.set(false);
        assert_eq!(plan(&rows).unwrap().requests, reqs);
    }
}
