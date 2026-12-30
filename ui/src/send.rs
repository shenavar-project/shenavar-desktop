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

mod pill;
mod sheet;

use domain::{Date, Minutes};
use dto::{ErrorCode, ImportCheck, PunchKind, RequestDto};
use leptos::prelude::*;
use text::send as words;

use crate::app::ctx;
use crate::format::clock;
use crate::noted::parse_clock;

pub use pill::{QueuePill, SendPill};
pub use sheet::SendDialog;

/// The dialog's content while it is open.
#[derive(Clone, Default)]
pub struct Batch {
    /// Said instead of «ارسال n درخواست» («ثبت سریع ورود و خروج»); empty otherwise.
    pub title: String,
    pub requests: Vec<RequestDto>,
    /// `after[i] = Some(j)`: request `i` goes only once request `j` (listed before it) went;
    /// else it is skipped. Withdrawing what an edit replaces waits for its replacement, so a
    /// failed send never leaves neither.
    pub after: Vec<Option<usize>>,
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
    /// Run once the dialog closes with every request in: the form that made it is done with.
    pub done: Option<Callback<()>>,
    /// The request a withdrawal takes back: its card says what it was, not only its number.
    pub was: Option<RequestDto>,
    /// The connected system can't take this batch: the dialog only says so.
    pub refused: Option<Refused>,
}

/// What the connected system doesn't take from the app.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Refused {
    Submit,
    Withdraw,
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

/// Opens the confirm dialog for `requests`; `false` when it didn't open (one is already up).
pub fn confirm(requests: Vec<RequestDto>) -> bool {
    open(Batch {
        after: vec![None; requests.len()],
        requests,
        ..Batch::default()
    })
}

/// Opens the confirm dialog to take back `was`, a request still waiting, with `withdraw`.
pub fn withdraw(was: RequestDto, withdraw: RequestDto) -> bool {
    open(Batch {
        requests: vec![withdraw],
        after: vec![None],
        was: Some(was),
        ..Batch::default()
    })
}

/// Opens the confirm dialog for a whole batch (nothing when it is empty or one is open).
pub fn open(batch: Batch) -> bool {
    open_in(ctx(), batch)
}

/// `open`, with the context taken beforehand: for a `spawn_local` task, where `ctx()` panics.
/// While another batch is still being sent in the background, says so instead.
pub fn open_in(c: crate::app::Ctx, mut batch: Batch) -> bool {
    if batch.requests.is_empty() {
        return false;
    }
    // What the system can't do is said before anything is tried. A withdrawal, or an edit (a new
    // request, then the old one withdrawn), needs a system that withdraws: without it the new request
    // would go in and the old one stay, two on the account.
    if let Some(Ok(s)) = c.status.get_untracked() {
        batch.refused = if !s.can_submit {
            Some(Refused::Submit)
        } else if !s.can_withdraw && batch.requests.iter().any(is_withdrawal) {
            Some(Refused::Withdraw)
        } else {
            None
        };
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
        crate::app::toast_to(c.toast, words::refused::STILL_SENDING);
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

#[derive(Clone, PartialEq, Debug)]
pub enum State {
    Waiting,
    Sending,
    Sent(String),
    /// Not sent: the request it waits for (`Batch::after`) didn't go. Sent again with it.
    Skipped,
    Failed(Why, String),
}

/// Why a request didn't go in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Why {
    /// It never reached the system: no connection. Can be sent again from here.
    Offline,
    /// The system failed over it. Can be sent again from here.
    Server,
    /// It went, but isn't in the archive: it may exist, so look in the system first.
    Unclear,
    Refused,
}

impl State {
    fn failed(e: &dto::ErrorDto) -> State {
        let why = match e.code {
            ErrorCode::Unconfirmed => Why::Unclear,
            ErrorCode::Network => Why::Offline,
            ErrorCode::Server => Why::Server,
            _ => Why::Refused,
        };
        State::Failed(why, crate::api::error_text(e))
    }

    /// «ارسال دوباره» sends it once more.
    fn again(&self) -> bool {
        matches!(
            self,
            State::Skipped | State::Failed(Why::Offline | Why::Server, _)
        )
    }
}

/// Where a batch stands.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Phase {
    /// Being looked at; nothing has gone.
    Ask,
    /// The system can't take it.
    Refused,
    Sending,
    AllIn,
    Partly,
    /// One may or may not be in.
    Unclear,
    /// None reached the system.
    Offline,
}

fn phase(states: &[State], busy: bool) -> Phase {
    let any = |f: fn(&State) -> bool| states.iter().any(f);
    if states.is_empty() {
        Phase::Ask
    } else if busy {
        Phase::Sending
    } else if states.iter().all(|s| matches!(s, State::Sent(_))) {
        Phase::AllIn
    } else if any(|s| matches!(s, State::Failed(Why::Unclear, _))) {
        Phase::Unclear
    } else if any(|s| matches!(s, State::Failed(Why::Offline, _)))
        && !any(|s| {
            matches!(
                s,
                State::Sent(_) | State::Failed(Why::Server | Why::Refused, _)
            )
        })
    {
        Phase::Offline
    } else {
        Phase::Partly
    }
}

/// What a batch does, for its words.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Does {
    File,
    Withdraw,
    /// A new request in place of one that waits.
    Edit,
}

fn does(reqs: &[RequestDto]) -> Does {
    if !reqs.is_empty() && reqs.iter().all(is_withdrawal) {
        Does::Withdraw
    } else if reqs
        .iter()
        .any(|r| is_withdrawal(r) || matches!(r, RequestDto::Edit { .. }))
    {
        Does::Edit
    } else {
        Does::File
    }
}

/// The title once a batch ended: «۲ درخواست ثبت‌شده», «۱ ثبت‌شده · ۱ ثبت‌نشده».
fn ended(states: &[State], does: Does) -> String {
    use crate::format::num;
    use words::done as w;
    let n = states.len();
    let count = |f: fn(&State) -> bool| states.iter().filter(|s| f(s)).count();
    let ok = count(|s| matches!(s, State::Sent(_)));
    let unclear = count(|s| matches!(s, State::Failed(Why::Unclear, _)));
    match (phase(states, false), does) {
        (Phase::AllIn, Does::Edit) => w::EDITED.into(),
        (Phase::AllIn, Does::Withdraw) => w::withdrawn(num(n)),
        (Phase::AllIn, Does::File) => w::filed(num(n)),
        (Phase::Offline, _) => w::OFFLINE.into(),
        _ => {
            let bad = n - ok - unclear;
            type Says = fn(String) -> String;
            let (good, wrong): (Says, Says) = if does == Does::Withdraw {
                (|n| w::ok_withdrawn(n), |n| w::bad_withdrawn(n))
            } else {
                (|n| w::ok(n), |n| w::bad(n))
            };
            [
                (ok > 0).then(|| good(num(ok))),
                (bad > 0).then(|| wrong(num(bad))),
                (unclear > 0).then(|| w::unclear(num(unclear))),
            ]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · ")
        }
    }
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
                    (words::problem::MISSION_START, words::problem::MISSION_END)
                } else {
                    (text::requests::problem::ENTRY, words::problem::EXIT)
                };
                let entry = read(d.entry, from)?;
                let exit = read(d.exit, to)?;
                if let (Some(a), Some(b)) = (entry, exit)
                    && b <= a
                {
                    return Err((
                        r,
                        if mission {
                            words::problem::MISSION_ORDER
                        } else {
                            text::requests::problem::EXIT_BEFORE_ENTRY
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
        ImportCheck::Approved => words::check::APPROVED,
        ImportCheck::InSystem => words::check::IN_SYSTEM,
        ImportCheck::PendingSame => words::check::PENDING_SAME,
        ImportCheck::PendingOther => words::check::PENDING_OTHER,
        ImportCheck::DayOff => words::check::DAY_OFF,
        ImportCheck::WomenDayTaken => words::check::WOMEN_DAY_TAKEN,
        ImportCheck::SickDaysUsed => words::check::SICK_DAYS_USED,
        ImportCheck::HourlyLeaveTooLong => words::check::HOURLY_LEAVE_TOO_LONG,
        ImportCheck::Future => text::requests::problem::FUTURE,
        ImportCheck::LaterThanNow => words::check::LATER_THAN_NOW,
        ImportCheck::NotSynced => words::check::NOT_SYNCED,
        ImportCheck::Duplicate => words::check::DUPLICATE,
        ImportCheck::DepartureBeforeArrival => text::requests::problem::EXIT_BEFORE_ENTRY,
        _ => "",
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn how_a_batch_ended() {
        let sent = || State::Sent("1".into());
        let failed = |w| State::Failed(w, String::new());
        let at = |s: &[State]| (phase(s, false), ended(s, Does::File));
        assert_eq!(phase(&[], false), Phase::Ask);
        assert_eq!(phase(&[sent(), State::Sending], true), Phase::Sending);
        assert_eq!(
            at(&[sent(), sent()]),
            (Phase::AllIn, "۲ درخواست ثبت‌شده".into())
        );
        assert_eq!(
            at(&[sent(), failed(Why::Server)]),
            (Phase::Partly, "۱ ثبت‌شده · ۱ ثبت‌نشده".into())
        );
        assert_eq!(
            at(&[sent(), failed(Why::Unclear)]),
            (Phase::Unclear, "۱ ثبت‌شده · ۱ نامعلوم".into())
        );
        // Nothing got out: said as the connection's, not as each request's failure.
        assert_eq!(
            at(&[failed(Why::Offline), State::Skipped]),
            (Phase::Offline, "سامانه در دسترس نیست".into())
        );
        // One got in before the connection went.
        assert_eq!(at(&[sent(), failed(Why::Offline)]).0, Phase::Partly);
        assert_eq!(at(&[failed(Why::Refused)]).0, Phase::Partly);
        assert_eq!(ended(&[sent()], Does::Withdraw), "۱ درخواست حذف‌شده");
        assert!(failed(Why::Server).again() && !failed(Why::Unclear).again());
    }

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
            "پایان مأموریت باید بعد از شروعش باشد"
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
