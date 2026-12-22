//! Requests, on two pages: «درخواست تازه» (`Requests`: the form, and the queue of what waits to be
//! sent) and «درخواست‌های من» (`RequestList`: the period's requests with their status). The form
//! sends at once («بررسی و ارسال…») or puts the request aside («افزودن به صف»); «ارسال صف» takes
//! the queue as one batch to the confirm dialog. One still waiting can be withdrawn («حذف»), or
//! edited: the form opens filled in, and sending it edits the request in place where the system
//! does that, else files the new one and then withdraws the old.
//! With Settings → «آزمایشی» → «درخواست‌ها داخل تقویم», both come to the calendar instead: the
//! form in a day's panel (`RequestForm` with `compact`) and the list in `RequestsPanel`.
//! Prefilled from the query, e.g. `/requests?kind=punch&date=1405/07/14&at=08:30&dir=in`; an
//! edit adds `replace` (`Replace::param`).

use domain::{Date, Minutes};
use dto::{LeaveKind, LeavesDto, PunchKind, RequestDto};
use leptos::prelude::*;
use leptos_router::components::A;
use leptos_router::hooks::use_query_map;
use text::requests as words;

use crate::app::{Icon, Toolbar, ctx, fetch, show, toast};
use crate::fields::{Choice, ClockInput, DateInput, Select};
use crate::format::{
    clock, day_month, days_hours, fa, jalali_path, month_year, num, parse_jalali, period_title,
    span,
};
use crate::noted::parse_clock;
use crate::pages::day_href;
use crate::status::{approval_class, approval_text};
use crate::{api, send};

/// What kind of request the form makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Punch,
    Hourly,
    Daily,
    Sick,
    /// «استعلاجی خانم ها»: offered only while Settings' women's day is on.
    Women,
    /// The new system's unpaid sick leave («مرخصی استعلاجی روزانه بدون حقوق»).
    UnpaidSick,
    /// The new system's unpaid leave («مرخصی بدون حقوق روزانه»).
    Unpaid,
    Overtime,
    /// A telework mission (the new system's «دورکاری»): reached only from a mission's «ویرایش»,
    /// so it has no chip (1405/09/09).
    Mission,
}

impl Kind {
    const ALL: [Kind; 9] = [
        Kind::Punch,
        Kind::Hourly,
        Kind::Daily,
        Kind::Sick,
        Kind::Women,
        Kind::UnpaidSick,
        Kind::Unpaid,
        Kind::Overtime,
        Kind::Mission,
    ];

    /// The leave kinds in the order the menus list them (most used first), whichever the system.
    const LEAVES: [Kind; 6] = [
        Kind::Hourly,
        Kind::Daily,
        Kind::Sick,
        Kind::Women,
        Kind::UnpaidSick,
        Kind::Unpaid,
    ];

    /// The `kind=` value, also `LeaveTypeDto::kind`.
    fn param(self) -> &'static str {
        match self {
            Kind::Punch => "punch",
            Kind::Hourly => "hourly",
            Kind::Daily => "daily",
            Kind::Sick => "sick",
            Kind::Women => "women",
            Kind::UnpaidSick => "unpaid_sick",
            Kind::Unpaid => "unpaid",
            Kind::Overtime => "overtime",
            Kind::Mission => "mission",
        }
    }

    pub fn from_param(s: &str) -> Option<Kind> {
        Kind::ALL.into_iter().find(|k| k.param() == s)
    }

    fn whole_days(self) -> bool {
        matches!(
            self,
            Kind::Daily | Kind::Sick | Kind::Women | Kind::UnpaidSick | Kind::Unpaid
        )
    }

    /// A leave kind's name in the menus, in the words of the system it goes to: the new one
    /// calls the women's day «بانوان» and tells paid sick leave from unpaid.
    fn label(self, es: bool) -> &'static str {
        match (self, es) {
            (Kind::Hourly, true) => words::leave_type::ENTITLED_HOURLY,
            (Kind::Hourly, false) => words::leave_type::HOURLY,
            (Kind::Daily, true) => words::leave_type::ENTITLED_DAILY,
            (Kind::Sick, true) => words::leave_type::SICK_PAID,
            (Kind::Sick, false) => text::common::whole_day::SICK,
            (Kind::Women, true) => text::common::whole_day::WOMEN_ES,
            (Kind::Women, false) => text::common::whole_day::WOMEN,
            (Kind::UnpaidSick, _) => words::leave_type::SICK_UNPAID,
            (Kind::Unpaid, _) => text::common::whole_day::UNPAID,
            (Kind::Mission, _) => words::kind::MISSION,
            _ => words::leave_type::ENTITLED,
        }
    }

    /// What it costs, under its name.
    fn hint(self) -> &'static str {
        match self {
            Kind::Hourly => words::leave_hint::HOURLY,
            Kind::Sick => words::leave_hint::SICK,
            Kind::Women => words::leave_hint::WOMEN,
            Kind::UnpaidSick | Kind::Unpaid => words::leave_hint::UNPAID,
            Kind::Mission => words::leave_hint::MISSION,
            _ => words::leave_hint::DAILY,
        }
    }

    /// The drop-down's row for a leave kind.
    fn type_choice(self, es: bool) -> Choice {
        Choice::new(self.param(), self.label(es)).hint(self.hint())
    }
}

/// The connected system is the new one.
fn es(s: Option<&dto::StatusDto>) -> bool {
    s.is_some_and(|s| s.system == "es")
}

/// The leave kinds the connected system files (`StatusDto::leave_types`), in the menus' order;
/// the old system's four from an older core. The women's day only for whom it applies, or
/// `editing` one. The new system's empty list is its own answer (the account has no leave type
/// set up): nothing is offered then, never the old system's kinds (1405/09/09).
fn offered(s: Option<&dto::StatusDto>, editing: Option<Kind>) -> Vec<Kind> {
    let listed: Vec<Kind> = s
        .map(|s| {
            s.leave_types
                .iter()
                .filter_map(|t| Kind::from_param(&t.kind))
                .collect()
        })
        .unwrap_or_default();
    // An older core's empty list means "unknown": the old system's four stand in there.
    let known = listed.is_empty() && !s.is_some_and(|s| s.leave_types_listed);
    let women = s.is_some_and(|s| s.women_day) || editing == Some(Kind::Women);
    Kind::LEAVES
        .into_iter()
        .filter(|k| {
            if known {
                matches!(k, Kind::Hourly | Kind::Daily | Kind::Sick | Kind::Women)
            } else {
                listed.contains(k)
            }
        })
        .filter(|k| *k != Kind::Women || women)
        .chain(editing.filter(|k| !listed.contains(k)))
        .collect()
}

/// The leave kinds as the Day panel's pull-down lists them, each with what it costs: what the
/// connected system files.
pub fn leave_menu(s: Option<&dto::StatusDto>) -> Vec<Choice> {
    let es = es(s);
    offered(s, None)
        .into_iter()
        .map(|k| k.type_choice(es))
        .collect()
}

/// What the chips choose between. The three whole-day kinds are one chip, «مرخصی روزانه»; a
/// drop-down under it picks which (`Kind` still has all six, so the form's code is the same).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Chip {
    Punch,
    Hourly,
    WholeDay,
    Overtime,
    /// Never a chip: a mission is reached only from its «ویرایش».
    Mission,
}

impl Chip {
    const ALL: [Chip; 4] = [Chip::Punch, Chip::Hourly, Chip::WholeDay, Chip::Overtime];

    fn of(kind: Kind) -> Chip {
        match kind {
            Kind::Punch => Chip::Punch,
            Kind::Hourly => Chip::Hourly,
            Kind::Daily | Kind::Sick | Kind::Women | Kind::UnpaidSick | Kind::Unpaid => {
                Chip::WholeDay
            }
            Kind::Overtime => Chip::Overtime,
            Kind::Mission => Chip::Mission,
        }
    }

    fn label(self) -> &'static str {
        match self {
            Chip::Punch => text::day::requests::PUNCH,
            Chip::Hourly => text::day::timeline::legend::HOURLY_LEAVE,
            Chip::WholeDay => words::kind::DAILY_LEAVE,
            Chip::Overtime => text::day::requests::OVERTIME,
            Chip::Mission => words::kind::MISSION,
        }
    }
}

/// The pending request an edit replaces: what withdraws it, and the request it was (to refuse
/// an "edit" that changes nothing: filing the same request again finds the old one, and
/// withdrawing it then would leave none).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Replace {
    pub withdraw: RequestDto,
    pub was: RequestDto,
}

impl Replace {
    /// A pending manual punch request.
    pub fn punch(date: Date, at: Minutes, kind: PunchKind) -> Replace {
        Replace {
            withdraw: RequestDto::WithdrawPunch { date, at, kind },
            was: RequestDto::ManualPunch {
                date,
                at,
                kind,
                note: String::new(),
            },
        }
    }

    /// A pending leave, request `id`, from `date` through `until` (its last day; one day when
    /// none). A multi-day leave is one request: deleting it deletes every day (1405/09/09).
    pub fn leave(id: &str, date: Date, kind: LeaveKind) -> Option<Replace> {
        Replace::leave_until(id, date, None, kind)
    }

    /// `leave`, for a request that covers several days: `until` is its last.
    pub fn leave_until(
        id: &str,
        date: Date,
        until: Option<Date>,
        kind: LeaveKind,
    ) -> Option<Replace> {
        let note = String::new();
        let was = match kind {
            LeaveKind::Hourly { start, end } => RequestDto::HourlyLeave {
                date,
                start,
                end,
                note,
            },
            LeaveKind::Daily => RequestDto::DailyLeave { date, until, note },
            LeaveKind::Sick => RequestDto::SickLeave { date, until, note },
            LeaveKind::Women => RequestDto::WomenLeave { date, until, note },
            // Never replaced: only the new system has it, and it can't withdraw.
            LeaveKind::Unpaid | LeaveKind::Unknown => return None,
        };
        Some(Replace {
            withdraw: RequestDto::WithdrawLeave {
                id: id.to_string(),
                date,
                until,
            },
            was,
        })
    }

    /// A pending telework mission (the new system), by its day and hours.
    pub fn mission(date: Date, start: Minutes, end: Minutes) -> Replace {
        Replace {
            withdraw: RequestDto::WithdrawMission { date, start, end },
            was: RequestDto::Mission {
                date,
                start,
                end,
                note: String::new(),
            },
        }
    }

    /// The request it names, for an in-place edit (`RequestDto::Edit`).
    pub fn old(&self) -> dto::WithdrawalDto {
        match &self.withdraw {
            RequestDto::WithdrawPunch { date, at, kind } => dto::WithdrawalDto::Punch {
                date: *date,
                at: *at,
                kind: *kind,
            },
            RequestDto::WithdrawLeave { id, date, .. } => dto::WithdrawalDto::Leave {
                id: id.clone(),
                date: *date,
            },
            RequestDto::WithdrawMission { date, start, end } => dto::WithdrawalDto::Mission {
                date: *date,
                start: *start,
                end: *end,
            },
            _ => dto::WithdrawalDto::Unknown,
        }
    }

    /// Whether the system can edit it in place: a leave or a mission (`Capabilities::modify`).
    pub fn editable(&self) -> bool {
        matches!(
            self.withdraw,
            RequestDto::WithdrawLeave { .. } | RequestDto::WithdrawMission { .. }
        )
    }

    /// The query value: `punch:1405/07/14:08:30:in`, `leave:4217:1405/08/16:hourly:08:00:10:45`.
    pub fn param(&self) -> String {
        let hm = |m: Minutes| format!("{:02}{:02}", m.0 / 60, m.0 % 60);
        let day = |d: Date| jalali_path(d.jalali());
        match (&self.withdraw, &self.was) {
            (RequestDto::WithdrawPunch { date, at, kind }, _) => format!(
                "punch:{}:{}:{}",
                day(*date),
                hm(*at),
                if *kind == PunchKind::In { "in" } else { "out" }
            ),
            (RequestDto::WithdrawLeave { id, date, until }, was) => {
                let kind = match was {
                    RequestDto::HourlyLeave { start, end, .. } => {
                        format!("hourly:{}:{}", hm(*start), hm(*end))
                    }
                    RequestDto::SickLeave { .. } => "sick".into(),
                    RequestDto::WomenLeave { .. } => "women".into(),
                    _ => "daily".into(),
                };
                let base = format!("leave:{id}:{}:{kind}", day(*date));
                match until {
                    Some(u) if Some(*u) != Some(*date) => format!("{base}:{}", day(*u)),
                    _ => base,
                }
            }
            (RequestDto::WithdrawMission { date, start, end }, _) => {
                format!("mission:{}:{}:{}", day(*date), hm(*start), hm(*end))
            }
            _ => String::new(),
        }
    }

    pub fn from_param(s: &str) -> Option<Replace> {
        let hm = |s: &str| -> Option<Minutes> {
            let (h, m) = (s.get(..2)?.parse().ok()?, s.get(2..4)?.parse().ok()?);
            Some(Minutes::hm(h, m))
        };
        let whole = |k: &str| match k {
            "daily" => Some(LeaveKind::Daily),
            "sick" => Some(LeaveKind::Sick),
            "women" => Some(LeaveKind::Women),
            _ => None,
        };
        let parts: Vec<&str> = s.split(':').collect();
        match parts[..] {
            ["punch", date, at, dir] => Some(Replace::punch(
                parse_jalali(date)?,
                hm(at)?,
                match dir {
                    "in" => PunchKind::In,
                    "out" => PunchKind::Out,
                    _ => return None,
                },
            )),
            ["leave", id, date, "hourly", start, end] => Replace::leave(
                id,
                parse_jalali(date)?,
                LeaveKind::Hourly {
                    start: hm(start)?,
                    end: hm(end)?,
                },
            ),
            ["leave", id, date, kind] => Replace::leave(id, parse_jalali(date)?, whole(kind)?),
            ["leave", id, date, kind, until] => Replace::leave_until(
                id,
                parse_jalali(date)?,
                Some(parse_jalali(until)?),
                whole(kind)?,
            ),
            ["mission", date, start, end] => {
                Some(Replace::mission(parse_jalali(date)?, hm(start)?, hm(end)?))
            }
            _ => None,
        }
    }

    /// The batch an edit sends. Where the system edits in place (`can_modify`) and the request is
    /// a leave or a mission, one `RequestDto::Edit`. Else `new`, then the withdrawal, which waits
    /// for the first of them (`send::Batch::after`). `Err` when one of `new` is the old request
    /// itself.
    pub fn batch(
        &self,
        mut new: Vec<RequestDto>,
        can_modify: bool,
    ) -> Result<(Vec<RequestDto>, Vec<Option<usize>>), &'static str> {
        let bare = |r: &RequestDto| {
            let mut r = r.clone();
            match &mut r {
                RequestDto::ManualPunch { note, .. }
                | RequestDto::HourlyLeave { note, .. }
                | RequestDto::DailyLeave { note, .. }
                | RequestDto::SickLeave { note, .. }
                | RequestDto::WomenLeave { note, .. }
                | RequestDto::UnpaidLeave { note, .. }
                | RequestDto::OvertimePermit { note, .. } => note.clear(),
                _ => {}
            }
            r
        };
        if new.iter().any(|r| bare(r) == self.was) {
            return Err(words::problem::UNCHANGED);
        }
        // A leave or a mission on a system that edits them: the system's own edit, one request
        // changed where it is. Filing a second one for the same days is what the system refuses
        // while the first waits, so this is the only edit that works there (1405/09/09).
        if can_modify && self.editable() && new.len() == 1 {
            return Ok((
                vec![RequestDto::Edit {
                    old: self.old(),
                    new: Box::new(new.remove(0)),
                }],
                vec![None],
            ));
        }
        // A punch (or a system without its own edit): file the new request, then delete the old.
        // The withdrawal waits for the request that actually replaces the old one (same kind),
        // not necessarily the first one: when both an entry and an exit are sent, an old exit
        // must wait for the new exit, and an old entry for the new entry.
        let replaced = new
            .iter()
            .position(|r| match (r, &self.was) {
                (
                    RequestDto::ManualPunch { kind: a, .. },
                    RequestDto::ManualPunch { kind: b, .. },
                ) => a == b,
                _ => new.len() == 1,
            })
            .unwrap_or(0);
        let mut after = vec![None; new.len()];
        new.push(self.withdraw.clone());
        after.push(Some(replaced));
        Ok((new, after))
    }
}

/// What the form holds, as typed.
#[derive(Debug, Clone, Default)]
pub struct Typed {
    pub date: String,
    pub until: String,
    /// The start, or (manual in/out) the arrival.
    pub from: String,
    /// The end, or (manual in/out) the departure.
    pub to: String,
    pub note: String,
}

/// The requests the form describes (manual in/out can be an arrival, a departure or both; the
/// rest are one), or what's wrong (in Persian). `today` keeps a manual punch off a day still to
/// come; today's times may be later than now (the exit filed before leaving, asked 1405/09/18),
/// so `_now` no longer limits them.
pub fn build(
    kind: Kind,
    t: &Typed,
    today: Date,
    _now: Minutes,
) -> Result<Vec<RequestDto>, &'static str> {
    let date = parse_jalali(&t.date).ok_or(words::problem::DATE)?;
    let note = t.note.trim().to_owned();
    let time = |s: &str, what: &'static str| parse_clock(s).map(Minutes).ok_or(what);
    let span = || -> Result<(Minutes, Minutes), &'static str> {
        let start = time(&t.from, words::problem::START)?;
        let end = time(&t.to, words::problem::END)?;
        if end <= start {
            return Err(words::problem::END_BEFORE_START);
        }
        Ok((start, end))
    };
    let one = match kind {
        Kind::Punch => {
            let optional = |s: &str, what| {
                if s.trim().is_empty() {
                    Ok(None)
                } else {
                    time(s, what).map(Some)
                }
            };
            let arrival = optional(&t.from, words::problem::ENTRY)?;
            let departure = optional(&t.to, words::problem::EXIT)?;
            if arrival.is_none() && departure.is_none() {
                return Err(words::problem::NO_TIME);
            }
            if let (Some(a), Some(d)) = (arrival, departure)
                && d <= a
            {
                return Err(words::problem::EXIT_BEFORE_ENTRY);
            }
            // Today's times may be still to come (the exit filed before leaving); another day may not.
            if date > today {
                return Err(words::problem::FUTURE);
            }
            let punch = |at, kind| RequestDto::ManualPunch {
                date,
                at,
                kind,
                note: note.clone(),
            };
            return Ok(arrival
                .map(|a| punch(a, PunchKind::In))
                .into_iter()
                .chain(departure.map(|d| punch(d, PunchKind::Out)))
                .collect());
        }
        Kind::Hourly => {
            let (start, end) = span()?;
            RequestDto::HourlyLeave {
                date,
                start,
                end,
                note,
            }
        }
        Kind::Overtime => {
            let (start, end) = span()?;
            RequestDto::OvertimePermit {
                date,
                start,
                end,
                note,
            }
        }
        Kind::Mission => {
            let (start, end) = span()?;
            RequestDto::Mission {
                date,
                start,
                end,
                note,
            }
        }
        Kind::Daily | Kind::Sick | Kind::Women | Kind::UnpaidSick | Kind::Unpaid => {
            let until = if t.until.trim().is_empty() {
                None
            } else {
                let u = parse_jalali(&t.until).ok_or(words::problem::UNTIL)?;
                if u < date {
                    return Err(words::problem::UNTIL_BEFORE_DATE);
                }
                if u.add_days(-31) > date {
                    return Err(words::problem::TOO_LONG);
                }
                Some(u).filter(|u| *u != date)
            };
            match kind {
                Kind::Sick => RequestDto::SickLeave { date, until, note },
                Kind::Women => RequestDto::WomenLeave { date, until, note },
                Kind::UnpaidSick | Kind::Unpaid => RequestDto::UnpaidLeave {
                    date,
                    until,
                    note,
                    sick: kind == Kind::UnpaidSick,
                },
                _ => RequestDto::DailyLeave { date, until, note },
            }
        }
    };
    Ok(vec![one])
}

/// What the form sends for `kind`: the requests and what each waits for (`send::Batch::after`),
/// as an edit when `replace` names the pending request it stands in for.
fn prepared(
    kind: Kind,
    typed: &Typed,
    today: Date,
    now: Minutes,
    replace: Option<&Replace>,
    can_modify: bool,
) -> Result<(Vec<RequestDto>, Vec<Option<usize>>), &'static str> {
    let reqs = build(kind, typed, today, now)?;
    match replace {
        Some(r) => r.batch(reqs, can_modify),
        None => {
            let n = reqs.len();
            Ok((reqs, vec![None; n]))
        }
    }
}

/// What the request comes to, as typed so far (nothing while it doesn't parse).
fn preview(kind: Kind, date: &str, until: &str, from: &str, to: &str) -> Option<String> {
    match kind {
        Kind::Hourly | Kind::Overtime | Kind::Mission => {
            let (a, b) = (parse_clock(from)?, parse_clock(to)?);
            (b > a).then(|| {
                let what = match kind {
                    Kind::Hourly => words::leave_hint::DAILY,
                    Kind::Mission => words::leave_hint::MISSION,
                    _ => words::effect::NONE,
                };
                words::effect::Length {
                    span: span(Minutes(b - a)),
                    what,
                }
                .to_string()
            })
        }
        Kind::Daily | Kind::Sick | Kind::Women | Kind::UnpaidSick | Kind::Unpaid => {
            let first = parse_jalali(date)?;
            let last = if until.trim().is_empty() {
                first
            } else {
                parse_jalali(until)?
            };
            let days = (last >= first).then(|| {
                domain::DateRange {
                    start: first,
                    end: last,
                }
                .days()
                .count()
            })?;
            Some(match kind {
                Kind::Sick => words::effect::no_quota(num(days)),
                Kind::Women => words::effect::no_quota_women(num(days)),
                Kind::UnpaidSick | Kind::Unpaid => words::effect::no_quota_unpaid(num(days)),
                _ => words::effect::quota(num(days)),
            })
        }
        Kind::Punch => None,
    }
}

/// «محور تردد»: the chosen day's presence and hourly leave as the system has them, with the hours
/// typed in the form drawn over them, so a request for the same day is seen where it falls
/// (asked 1405/09/09).
#[component]
fn DayAxis(date: RwSignal<String>, from: RwSignal<String>, to: RwSignal<String>) -> impl IntoView {
    let detail = fetch(move || {
        let d = date.get();
        async move {
            let Some(j) = parse_jalali(&d) else {
                return Ok(None);
            };
            api::day(&jalali_path(j.jalali())).await.map(Some)
        }
    });
    view! {
        {move || match detail.get() {
            Some(Ok(Some(d))) => axis(d, typed_span(&from.get(), &to.get())).into_any(),
            Some(Err(e)) => view! {
                <div class="row"><span class="sub">{words::timeline::failed(crate::api::error_text(&e))}</span></div>
            }.into_any(),
            _ => ().into_any(),
        }}
    }
}

/// The hours typed in the form, when they read as a span.
fn typed_span(from: &str, to: &str) -> Option<(Minutes, Minutes)> {
    let a = parse_clock(from).map(Minutes)?;
    let b = parse_clock(to).map(Minutes)?;
    (b > a).then_some((a, b))
}

/// The axis itself: presence bars (striped while unapproved), hourly leave, and the request's
/// hours over them.
fn axis(d: dto::DayDetailDto, typed: Option<(Minutes, Minutes)>) -> impl IntoView {
    let pol = d.policy;
    let mut punches = d.punches;
    punches.sort_by_key(|p| p.at);
    // Each In with the Out that follows it; an In left open is a lone punch.
    let mut open: Option<Minutes> = None;
    let mut pairs: Vec<(Minutes, Minutes, bool)> = Vec::new();
    for p in &punches {
        match p.kind {
            PunchKind::In => open = open.or(Some(p.at)),
            PunchKind::Out => {
                if let Some(a) = open.take() {
                    pairs.push((a, p.at, p.status == dto::Approval::Pending));
                }
            }
        }
    }
    let lone = open;
    let hourly: Vec<(Minutes, Minutes, bool)> = d
        .leaves
        .iter()
        .filter_map(|l| match l.kind {
            LeaveKind::Hourly { start, end } if l.status != dto::Approval::Rejected => {
                Some((start, end, l.status == dto::Approval::Pending))
            }
            _ => None,
        })
        .collect();
    let first = pairs
        .first()
        .map(|p| p.0)
        .or(lone)
        .or(typed.map(|t| t.0))
        .unwrap_or(pol.float_start);
    let last = pairs
        .last()
        .map(|p| p.1)
        .or(typed.map(|t| t.1))
        .unwrap_or(pol.float_end);
    let lo = (first.min(pol.float_start).0 / 60) * 60;
    let hi = ((last.max(pol.float_end).0 + 59) / 60) * 60;
    let width = f64::from((hi - lo).max(60));
    let pos = move |m: Minutes| format!("{:.2}%", f64::from(m.0 - lo) / width * 100.0);
    let len = move |a: Minutes, b: Minutes| format!("{:.2}%", f64::from((b - a).0) / width * 100.0);
    let ticks: Vec<i32> = (lo / 60..=hi / 60).step_by(2).collect();
    let empty = pairs.is_empty() && lone.is_none() && hourly.is_empty();
    view! {
        <div class="axis">
            <div class="cap">{words::timeline::TITLE}</div>
            <div class="grp" style="padding-bottom: 10px">
                <div class="tl" role="img" aria-label=words::timeline::LABEL>
                    <div class="core" style=format!("inset-inline-start: {}; width: {}", pos(pol.core_start), len(pol.core_start, pol.core_end))></div>
                    {pairs.into_iter().enumerate().map(|(n, (a, b, pending))| view! {
                        <div class=if pending { "bar presence unapproved" } else { "bar presence" }
                            style=format!("inset-inline-start: {}; width: {}; --i: {n}", pos(a), len(a, b))
                            title=words::timeline::Stay { start: clock(a), end: clock(b), note: if pending { words::timeline::STAY_PENDING } else { "" } }.to_string()></div>
                    }).collect_view()}
                    {hourly.into_iter().map(|(a, b, pending)| view! {
                        <div class=if pending { "bar leave unapproved" } else { "bar leave" }
                            style=format!("inset-inline-start: {}; width: {}", pos(a), len(a, b))
                            title=text::day::inputs::HourlyLeave { start: clock(a), end: clock(b) }.to_string()></div>
                    }).collect_view()}
                    {typed.map(|(a, b)| view! {
                        <div class="bar request" style=format!("inset-inline-start: {}; width: {}", pos(a), len(a, b))
                            title=words::timeline::Asked { start: clock(a), end: clock(b) }.to_string()></div>
                    })}
                    {lone.map(|a| view! {
                        <div class="bar missing" style=format!("inset-inline-start: {}; width: 3px", pos(a)) title=text::common::reason::UNPAIRED_PUNCH></div>
                    })}
                    <div class="ticks">{ticks.into_iter().map(|h| view! { <span style=format!("inset-inline-start: {}", pos(Minutes::hm(h, 0)))>{num(h)}</span> }).collect_view()}</div>
                </div>
                <div class="axis-legend">
                    {empty.then(|| view! { <span class="sub">{words::timeline::EMPTY}</span> })}
                    <span class="st"><span class="dot presence"></span>{text::day::timeline::legend::PRESENCE}</span>
                    <span class="st"><span class="dot leave"></span>{text::day::timeline::legend::HOURLY_LEAVE}</span>
                    <span class="st"><span class="dot accent"></span>{words::timeline::LEGEND_ASKED}</span>
                    <span class="st"><span class="dot unapproved"></span>{words::timeline::LEGEND_PENDING}</span>
                </div>
            </div>
        </div>
    }
}

/// A list: this period's requests, a page of their own.
const ICON_LIST: &str = "M4 6h16M4 12h16M4 18h16";
/// A plus: a new request.
const ICON_PLUS: &str = "M12 5v14M5 12h14";
const ICON_X: &str = "M6 6l12 12M18 6L6 18";

/// The Requests screen: the form, and the queue of what waits to be sent. Its toolbar icon opens
/// the period's requests (`RequestList`).
#[component]
pub fn Requests() -> impl IntoView {
    let c = ctx();
    let q = use_query_map();
    view! {
        <Toolbar title=words::TITLE.into()>
            <A href="/requests/list" attr:class="tbb" attr:title=words::MINE_TIP
                attr:aria-label=words::MINE_TIP>
                <Icon d=ICON_LIST/>
                <span class="tbb-label">{words::MINE_LIST}</span>
                {move || {
                    let n = c.queue.with(Vec::len);
                    (n > 0).then(|| view! { <span class="badge">{num(n)}</span> })
                }}
            </A>
        </Toolbar>
        <div class="body requests-page">
            // Built again when the query changes (an edit's «ویرایش» fills it in).
            {move || { q.track(); view! { <NewRequest/> } }}
            <Queue/>
        </div>
    }
}

/// The period's requests with their status (the form's page keeps only the form): balance,
/// limits, leaves, manual entries and exits, missions, overtime. Its toolbar button goes back to
/// the form.
#[component]
pub fn RequestList() -> impl IntoView {
    let list = fetch(api::leaves);
    view! {
        <Toolbar title=words::MINE.into()>
            <A href="/requests" attr:class="tbb has-count" attr:title=words::NEW_REQUEST attr:aria-label=move || {
                match crate::send::queued(ctx()) {
                    0 => words::NEW_REQUEST.to_string(),
                    n => words::new_queued(num(n)),
                }
            }>
                <Icon d=ICON_PLUS/>
                <span class="tbb-label">{words::NEW_REQUEST}</span>
                // The queue is on the form's page: its count rides on the button that goes there.
                {move || match crate::send::queued(ctx()) {
                    0 => None,
                    n => Some(view! { <span class="tbb-count" aria-hidden="true">{num(n)}</span> }),
                }}
            </A>
        </Toolbar>
        <div class="body">{show(list, view)}</div>
    }
}

/// The period's requests beside the calendar (Settings → «آزمایشی»): the same list as
/// `RequestList`, in the day panel's column, so nothing leaves the calendar for it.
#[component]
pub fn RequestsPanel(on_close: Callback<()>) -> impl IntoView {
    let list = fetch(api::leaves);
    view! {
        <section class="day-panel enter" aria-label=text::calendar::toolbar::REQUESTS>
            <div class="tb">
                <span class="tbt">{words::MINE}</span>
                <div class="tbg glass">
                    <button class="tbb" type="button" aria-label=text::day::CLOSE title=text::day::CLOSE
                        on:click=move |_| on_close.run(())><Icon d=ICON_X/></button>
                </div>
            </div>
            <div class="day-body">{show(list, view)}</div>
        </section>
    }
}

/// The requests put aside («افزودن به صف»): one row each, waiting for «ارسال صف», which takes
/// them all to the confirm dialog as one batch.
#[component]
pub fn Queue() -> impl IntoView {
    let c = ctx();
    view! {
        {move || {
            let items = c.queue.get();
            if items.is_empty() {
                return ().into_any();
            }
            let n: usize = items.iter().map(|q| q.requests.len()).sum();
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
                    words::form::TITLE.to_string()
                } else {
                    words::form::send_queue(num(all.len()))
                };
                // The queue empties when sending starts, not when the dialog opens: a canceled
                // send leaves it as it was.
                send::open(send::Batch {
                    title,
                    after: vec![None; all.len()],
                    requests: all,
                    from_queue: true,
                    ..send::Batch::default()
                });
            };
            let clear = move |_| c.queue.set(Vec::new());
            let rows = items
                .iter()
                .enumerate()
                .map(|(i, item)| {
                    let label = item.label();
                    let many = item.requests.len();
                    view! {
                        <div class="qrow" style=format!("--i: {}", i.min(12))>
                            <span class="qdot" aria-hidden="true"></span>
                            <span class="grow">
                                <span class="v">{label}</span>
                                {(many > 1).then(|| view! {
                                    <span class="sub">{words::queue::many(num(many))}</span>
                                })}
                            </span>
                            <button class="ibtn" type="button" aria-label=words::queue::REMOVE
                                title=words::queue::REMOVE
                                on:click=move |_| c.queue.update(|q| {
                                    if i < q.len() {
                                        q.remove(i);
                                    }
                                })>
                                <Icon d=ICON_X/>
                            </button>
                        </div>
                    }
                })
                .collect_view();
            view! {
                <section class="queue">
                    <div class="cap qcap">
                        <span>{words::queue::title(num(n))}</span>
                        <span class="sub">{words::queue::TEXT}</span>
                    </div>
                    <div class="grp qlist">{rows}</div>
                    <div class="row qfoot">
                        <span class="sub">{words::queue::waiting(num(n))}</span>
                        <span class="acts">
                            <button class="btn" type="button" on:click=clear>{words::queue::CLEAR}</button>
                            <button class="btn pri" type="button" on:click=send_all
                                disabled=move || !send::can_open(c)>
                                {words::queue::send(num(n))}
                            </button>
                        </span>
                    </div>
                </section>
            }
            .into_any()
        }}
    }
}

/// What fills the form's fields: a link (`/requests?kind=punch&date=…`), or the calendar's day
/// panel, which makes its request right there (Settings → «آزمایشی»).
#[derive(Debug, Clone, Default)]
pub struct Prefill {
    pub kind: Option<Kind>,
    /// ASCII `1405/07/22`; empty means today.
    pub date: String,
    pub until: String,
    pub from: String,
    pub to: String,
    pub note: String,
    pub replace: Option<Replace>,
}

/// The Requests screen's form, filled in from the query.
#[component]
fn NewRequest() -> impl IntoView {
    let q = use_query_map();
    view! {
        {move || {
            q.track();
            let get = |k: &str| q.read_untracked().get(k).unwrap_or_default();
            let out = get("dir") == "out";
            let at = get("at");
            let prefill = Prefill {
                kind: Kind::from_param(&get("kind")),
                from: if out {
                    String::new()
                } else if at.is_empty() {
                    get("start")
                } else {
                    at.clone()
                },
                to: if out { at } else { get("end") },
                date: get("date"),
                until: get("until"),
                note: get("note"),
                replace: Replace::from_param(&get("replace")),
            };
            view! { <RequestForm prefill=prefill/> }
        }}
    }
}

/// The form; «بررسی و ارسال…» opens the confirm dialog. `compact` is the calendar's day panel:
/// no headline, and nothing that would take the user to another screen (the queue).
#[component]
pub fn RequestForm(prefill: Prefill, #[prop(optional)] compact: bool) -> impl IntoView {
    let c = ctx();
    let (today, now) = match c.status.get_untracked() {
        Some(Ok(s)) => (s.today, s.now),
        _ => (Date::from_jalali(1405, 1, 1).expect("valid"), Minutes::ZERO),
    };
    let kind = RwSignal::new(prefill.kind.unwrap_or(Kind::Hourly));
    // The longest hourly leave the rules allow (`0` = no cap), to warn as the times are typed.
    let hourly_cap = RwSignal::new(None::<Minutes>);
    leptos::task::spawn_local(async move {
        if let Ok(r) = api::rules().await {
            hourly_cap.try_set(Some(r.rules.hourly_leave_max));
        }
    });
    // The whole-day type last chosen, so leaving the chip and coming back keeps it.
    let whole = RwSignal::new(if kind.get_untracked().whole_days() {
        kind.get_untracked()
    } else {
        Kind::Daily
    });
    let on_whole_day = Memo::new(move |_| Chip::of(kind.get()) == Chip::WholeDay);
    // The whole-day kinds the system files; the women's day only for whom it applies
    // (Settings), or when editing one.
    let type_options = Signal::derive(move || {
        let status = c.status.get().and_then(Result::ok);
        let k = kind.get();
        let es = es(status.as_ref());
        offered(status.as_ref(), k.whole_days().then_some(k))
            .into_iter()
            .filter(|k| k.whole_days())
            .map(|k| k.type_choice(es))
            .collect::<Vec<_>>()
    });
    // Overtime permits only where the system takes them (not the new one), unless the link
    // asked for one: the form then says so. On the new system an empty leave-type list means the
    // account has none set up: hourly and whole-day chips hide (1405/09/09).
    let has_leaves = Signal::derive(move || {
        let status = c.status.get().and_then(Result::ok);
        !offered(status.as_ref(), None).is_empty()
    });
    let chips = Signal::derive(move || {
        let overtime =
            matches!(c.status.get(), Some(Ok(s)) if s.can_overtime) || kind.get() == Kind::Overtime;
        let leaves = has_leaves.get();
        Chip::ALL
            .into_iter()
            .filter(|chip| *chip != Chip::Overtime || overtime)
            .filter(|chip| leaves || !matches!(chip, Chip::Hourly | Chip::WholeDay))
            .collect::<Vec<_>>()
    });
    let date = RwSignal::new(fa(&if prefill.date.is_empty() {
        jalali_path(today.jalali())
    } else {
        prefill.date.clone()
    }));
    let until = RwSignal::new(prefill.until.clone());
    let from = RwSignal::new(prefill.from.clone());
    let to = RwSignal::new(prefill.to.clone());
    let note = RwSignal::new(prefill.note.clone());
    let error = RwSignal::new(None::<&'static str>);
    // The pending request this form edits, when the link names one.
    let editing = RwSignal::new(prefill.replace.clone());
    let has_edit = Signal::derive(move || editing.get().is_some());
    // «انصراف از ویرایش»: back to a new request, in place. An edit's link is the same page with a
    // query (`?…&replace=…`), so the router keeps this page and the form would stay filled in and
    // still an edit; this clears the form, and the address with it.
    let cancel = move |_: leptos::ev::MouseEvent| {
        if editing.get_untracked().is_none() {
            return;
        }
        editing.set(None);
        kind.set(Kind::Hourly);
        whole.set(Kind::Daily);
        date.set(fa(&jalali_path(today.jalali())));
        until.set(String::new());
        from.set(String::new());
        to.set(String::new());
        note.set(String::new());
        error.set(None);
        if let Some(h) = web_sys::window().and_then(|w| w.history().ok()) {
            let _ = h.replace_state_with_url(&wasm_bindgen::JsValue::NULL, "", Some("/requests"));
        }
    };

    // The form as it is now, and what the system can do about an edit.
    let typed_now = move || Typed {
        date: date.get_untracked(),
        until: until.get_untracked(),
        from: from.get_untracked(),
        to: to.get_untracked(),
        note: note.get_untracked(),
    };
    let status_now = move || match c.status.get_untracked() {
        Some(Ok(s)) => (s.today, s.now, s.can_modify),
        _ => (today, now, false),
    };
    let review = move |ev: leptos::ev::SubmitEvent| {
        ev.prevent_default();
        let (today, now, can_modify) = status_now();
        match prepared(
            kind.get_untracked(),
            &typed_now(),
            today,
            now,
            editing.get_untracked().as_ref(),
            can_modify,
        ) {
            Ok((reqs, after)) => {
                error.set(None);
                let title = if editing.get_untracked().is_some() {
                    words::form::SEND_EDIT
                } else {
                    words::form::SEND
                };
                send::confirm_after(title, reqs, after);
            }
            Err(e) => error.set(Some(e)),
        }
    };
    // Put it aside to send with others («صف»): the queue goes as one batch. An edit can't wait
    // there (it withdraws the request it stands in for), so only a new request is queued.
    let enqueue = Callback::new(move |()| {
        let (today, now, can_modify) = status_now();
        match prepared(
            kind.get_untracked(),
            &typed_now(),
            today,
            now,
            None,
            can_modify,
        ) {
            Ok((reqs, _)) => {
                error.set(None);
                c.queue.update(|q| {
                    q.extend(reqs.into_iter().map(|r| send::Queued { requests: vec![r] }))
                });
                toast(words::queue::added(num(c.queue.with(Vec::len))));
            }
            Err(e) => error.set(Some(e)),
        }
    });
    let day = |id: &'static str, value: RwSignal<String>, placeholder: &'static str| {
        view! { <DateInput id=id value=value placeholder=placeholder/> }
    };
    let time = |id: &'static str, value: RwSignal<String>, placeholder: &'static str| {
        view! { <ClockInput id=id value=value placeholder=placeholder/> }
    };
    view! {
        {(!compact).then(|| view! {
            <header class="stack" style="gap: 4px">
                <h1 class="lt">{move || if editing.get().is_some() { words::form::EDIT_TITLE } else { words::NEW_REQUEST }}</h1>
                <p class="sub">{words::form::INTRO}</p>
            </header>
        })}
        {move || editing.get().map(|r| {
            view! {
                <div class="banner info">
                    <span>{words::form::replaces(crate::status::request_text(&r.was))}</span>
                    <button class="btn" type="button" on:click=cancel>{words::form::CANCEL_EDIT}</button>
                </div>
            }
        })}
        <form class="grp" on:submit=review>
            <div class="row">
                <span class="seg wrap" role="group" aria-label=words::form::KIND>
                    {move || chips.get().into_iter().map(|chip| view! {
                        <button type="button" class="seg-in" aria-pressed=move || (Chip::of(kind.get()) == chip).to_string()
                            on:click=move |_| {
                                kind.set(match chip {
                                    Chip::Punch => Kind::Punch,
                                    Chip::Hourly => Kind::Hourly,
                                    Chip::WholeDay => whole.get_untracked(),
                                    Chip::Overtime => Kind::Overtime,
                                    Chip::Mission => Kind::Mission,
                                });
                                error.set(None);
                            }>{chip.label()}</button>
                    }).collect_view()}
                </span>
            </div>
            {move || on_whole_day.get().then(|| {
                if type_options.get().is_empty() {
                    view! {
                        <div class="row fold-row">
                            <span class="sub">{words::form::NO_LEAVE_TYPES}</span>
                        </div>
                    }.into_any()
                } else {
                    view! {
                        <div class="row fold-row">
                            <label for="req-type">{words::form::LEAVE_TYPE}</label>
                            <Select id="req-type" label=words::form::LEAVE_TYPE width="220px"
                                options=type_options
                                value=Signal::derive(move || kind.get().param().to_string())
                                on_change=Callback::new(move |v: String| {
                                    if let Some(k) = Kind::from_param(&v) {
                                        kind.set(k);
                                        whole.set(k);
                                        error.set(None);
                                    }
                                })/>
                        </div>
                    }.into_any()
                }
            })}
            <div class="row">
                <label for="req-date">{move || if kind.get().whole_days() { words::form::FROM_DATE } else { text::calendar::table::column::DATE }}</label>
                {day("req-date", date, words::form::DATE_EXAMPLE)}
            </div>
            {move || match kind.get() {
                Kind::Punch => view! {
                    <div class="row"><label for="req-from">{text::calendar::table::column::ENTRY}</label>{time("req-from", from, words::form::ENTRY_EXAMPLE)}</div>
                    <div class="row"><label for="req-to">{text::calendar::table::column::EXIT}</label>{time("req-to", to, words::form::EXIT_EXAMPLE)}</div>
                    <div class="row"><span class="sub">{words::form::ONE_TIME_IS_ENOUGH}</span></div>
                }.into_any(),
                Kind::Hourly | Kind::Overtime | Kind::Mission => view! {
                    <div class="row">
                        <label for="req-from">{move || if kind.get() == Kind::Mission { words::form::MISSION_START } else { words::form::FROM_TIME }}</label>
                        {time("req-from", from, words::form::START_EXAMPLE)}
                    </div>
                    <div class="row">
                        <label for="req-to">{move || if kind.get() == Kind::Mission { words::form::MISSION_END } else { words::form::TO_TIME }}</label>
                        {time("req-to", to, words::form::END_EXAMPLE)}
                    </div>
                }.into_any(),
                Kind::Daily | Kind::Sick | Kind::Women | Kind::UnpaidSick | Kind::Unpaid => view! {
                    <div class="row">
                        <label for="req-until">{words::form::TO_DATE} <span class="sub">{words::form::TO_DATE_NOTE}</span></label>
                        {day("req-until", until, words::form::TO_DATE_EXAMPLE)}
                    </div>
                }.into_any(),
            }}
            {move || matches!(kind.get(), Kind::Sick | Kind::UnpaidSick).then(|| view! {
                <div class="row fold-row"><span class="sub">{words::form::SICK_DOCUMENT}</span></div>
            })}
            {move || (kind.get() == Kind::Overtime && !matches!(c.status.get(), Some(Ok(s)) if s.can_overtime)).then(|| view! {
                <div class="row fold-row"><span class="diff">{words::form::NO_OVERTIME_ES}</span></div>
            })}
            {move || (kind.get() == Kind::Women).then(|| view! {
                <div class="row fold-row"><span class="sub">{words::form::WOMEN_WARNING}</span></div>
            })}
            // Asked 1405/09/25: an hourly leave is at most `hourly_leave_max`; longer is only warned of.
            {move || {
                let cap = hourly_cap.get().filter(|c| *c > Minutes::ZERO)?;
                let (a, b) = (parse_clock(&from.get())?, parse_clock(&to.get())?);
                (kind.get() == Kind::Hourly && Minutes(b - a) > cap).then(|| view! {
                    <div class="row fold-row"><span class="diff">{words::form::over_cap(span(cap))}</span></div>
                })
            }}
            {move || (kind.get() == Kind::Overtime).then(|| view! {
                <div class="row"><span class="sub">{words::form::OVERTIME_NOTE}</span></div>
            })}
            <div class="row">
                <label for="req-note">{words::form::NOTE}</label>
                <input id="req-note" class="input" style="min-width: 0; width: 260px" placeholder=words::form::NOTE_EXAMPLE
                    prop:value=move || note.get() on:input=move |e| note.set(event_target_value(&e))/>
            </div>
            {move || preview(kind.get(), &date.get(), &until.get(), &from.get(), &to.get()).map(|p| view! {
                <div class="row"><span class="sub">{p}</span></div>
            })}
            // Only where the form asks for hours: a whole-day leave has no hours to see on it
            // (asked 1405/09/11), and the calendar's own panel already draws this day's timeline
            // above the form (asked 1405/09/16: no timeline in the request section there).
            {move || (!on_whole_day.get() && !compact).then(|| view! { <DayAxis date=date from=from to=to/> })}
            {move || error.get().map(|e| view! { <div class="row"><span class="diff">{e}</span></div> })}
            <div class="row req-send">
                <span class="sub">{words::form::QUEUE_NOTE}</span>
                <span class="acts">
                    {move || (!has_edit.get()).then(|| view! {
                        <button class="btn" type="button" on:click=move |_| enqueue.run(())>{words::form::ADD_TO_QUEUE}</button>
                    })}
                    <button class="btn pri" type="submit" disabled=move || !send::can_open(c)>
                        {move || if has_edit.get() { words::form::REVIEW_EDIT } else { words::form::REVIEW }}
                    </button>
                </span>
            </div>
        </form>
    }
}

/// The limits as meters: sick days this Jalali year, and (when it applies) the women's day this
/// period. Each bar grows in; over the limit it turns orange.
fn limits_view(m: dto::LeaveLimitsDto) -> impl IntoView {
    let status = ctx().status.get_untracked().and_then(Result::ok);
    let women = status.as_ref().is_some_and(|s| s.women_day);
    // The women's day in the words of the system it goes to.
    let women_name = Kind::Women.label(es(status.as_ref()));
    let meter = |title: String, used: u32, allowed: u32, note: String, i: usize| {
        let pct = if allowed == 0 {
            100.0
        } else {
            (f64::from(used) / f64::from(allowed) * 100.0).min(100.0)
        };
        let over = used > allowed;
        let left = allowed.saturating_sub(used);
        view! {
            <div class="limit" style=format!("--i: {i}")>
                <span class="sub">{title}</span>
                <span class="v">{words::limits::Used { used: num(used), allowed: num(allowed) }.to_string()}</span>
                <span class="meter" class:over=over aria-hidden="true"><span style=format!("width: {pct:.1}%")></span></span>
                <span class="s">{if over { words::limits::OVER.to_string() } else if left == 0 { words::limits::FULL.to_string() } else { note }}</span>
            </div>
        }
    };
    let y = m.year.start.jalali().year;
    view! {
        <section>
            <div class="cap">{words::limits::TITLE}</div>
            <div class="grp metrics limits" style=if women { "grid-template-columns: repeat(2, minmax(0, 1fr))" } else { "grid-template-columns: minmax(0, 1fr)" }>
                {meter(
                    words::limits::sick(num(y)),
                    m.sick_used,
                    m.sick_allowed,
                    if m.year_known {
                        words::limits::left(num(m.sick_allowed.saturating_sub(m.sick_used)))
                    } else {
                        words::limits::ONLY_SEEN.to_string()
                    },
                    0,
                )}
                {women.then(|| meter(
                    format!("{women_name} · {}", month_year(m.period.end.jalali())),
                    m.women_used,
                    m.women_allowed,
                    if m.women_used == 0 { words::limits::WOMEN_FREE.to_string() } else { words::limits::WOMEN_TAKEN.to_string() },
                    1,
                ))}
            </div>
        </section>
    }
}

fn view(l: LeavesDto) -> impl IntoView {
    let day = l.daily_leave;
    let used = words::limits::WomenUsed {
        range: period_title(l.range.end.jalali(), l.range),
        day: days_hours(l.used, day),
    }
    .to_string();
    let status = |a: dto::Approval| {
        view! { <span class="st"><span class=format!("dot {}", approval_class(a))></span>{approval_text(a)}</span> }
    };
    // A request still waiting: edit (the form, filled in) or withdraw (the confirm dialog).
    let actions_with = |edit: Option<String>, withdraw: RequestDto, title: String| {
        view! {
            <span class="req-acts">
                {edit.map(|href| view! { <A href=href attr:class="btn sm">{text::day::inputs::EDIT}</A> })}
                <button class="btn sm danger" type="button"
                    on:click=move |_| {
                        send::confirm(title.clone(), vec![withdraw.clone()]);
                    }>{text::day::inputs::WITHDRAW}</button>
            </span>
        }
    };
    // ASCII `08:30`, for the query.
    let hm = |m: Minutes| crate::format::latin(&clock(m));
    let leaves_empty = l.leaves.is_empty();
    let overtime_empty = l.overtime.is_empty();
    // One row per request: a multi-day leave is one request, every day of it (1405/09/09).
    let mut groups: Vec<Vec<dto::LeaveDto>> = Vec::new();
    for x in l.leaves {
        let base = |id: &str| id.split('@').next().unwrap_or(id).to_string();
        match groups.iter_mut().find(|g| base(&g[0].id) == base(&x.id)) {
            Some(g) => g.push(x),
            None => groups.push(vec![x]),
        }
    }
    view! {
        <section>
            <div class="cap">{words::balance::TITLE}</div>
            <div class="grp metrics" style="grid-template-columns: repeat(3, minmax(0, 1fr))">
                {match l.balance {
                    Some(b) => view! {
                        <div><span class="sub">{words::balance::TO_YEAR_END}</span><span class="v">{days_hours(b.to_end_of_year, day)}</span><span class="s">{words::balance::to_year_end_note(span(b.to_end_of_year))}</span></div>
                        <div><span class="sub">{words::balance::TO_LAST_PERIOD}</span><span class="v">{days_hours(b.to_end_of_last_period, day)}</span><span class="s">{words::balance::BY_SYSTEM}</span></div>
                    }.into_any(),
                    None => view! {
                        <div style="grid-column: span 2"><span class="sub">{words::balance::LEFT}</span><span class="v">"–"</span><span class="s">{words::balance::UNKNOWN}</span></div>
                    }.into_any(),
                }}
                <div><span class="sub">{words::balance::THIS_PERIOD}</span><span class="v">{days_hours(l.used, day)}</span><span class="s">{words::balance::day_is(span(day))}</span></div>
            </div>
            <p class="sub" style="padding: 6px 4px 0">{used}</p>
        </section>
        {l.limits.map(limits_view)}
        <section>
            <div class="cap">{words::lists::LEAVES}</div>
            <div class="grp">
                <div class="lrow h"><span>{words::lists::KIND}</span><span>{text::calendar::table::column::DATE}</span><span>{words::lists::LENGTH}</span><span>{text::calendar::table::column::STATUS}</span></div>
                {leaves_empty.then(|| view! { <div class="empty-state"><crate::art::Tray/>{words::lists::NO_LEAVES}</div> })}
                {groups.into_iter().map(|g| {
                    let first = g[0].clone();
                    let last = g.last().cloned().unwrap_or_else(|| first.clone());
                    let days = g.len();
                    let until = (days > 1).then_some(last.date);
                    let kind_name = match first.kind {
                        LeaveKind::Hourly { .. } => words::leave_type::HOURLY,
                        k @ (LeaveKind::Daily | LeaveKind::Sick | LeaveKind::Women | LeaveKind::Unpaid) => {
                            crate::status::whole_day_name(Some(k))
                        }
                        LeaveKind::Unknown => text::common::approval::UNKNOWN,
                    };
                    let when = match first.kind {
                        LeaveKind::Hourly { start, end } => words::lists::OnHours { date: day_month(first.jalali), start: clock(start), end: clock(end) }.to_string(),
                        _ if days > 1 => text::common::date::Range { from: day_month(first.jalali), until: day_month(last.jalali) }.to_string(),
                        _ => day_month(first.jalali),
                    };
                    let dur = match first.kind {
                        LeaveKind::Hourly { start, end } => span(end - start),
                        _ => words::lists::days(num(days)),
                    };
                    let pending = first.status == dto::Approval::Pending;
                    let base = first.id.split('@').next().unwrap_or(&first.id).to_string();
                    let edit = Replace::leave_until(&base, first.date, until, first.kind).map(|r| {
                        let day = jalali_path(first.jalali);
                        let tail = until.map(|u| format!("&until={}", jalali_path(u.jalali()))).unwrap_or_default();
                        let fill = match first.kind {
                            LeaveKind::Hourly { start, end } => format!("kind=hourly&date={day}&start={}&end={}", hm(start), hm(end)),
                            LeaveKind::Sick => format!("kind=sick&date={day}{tail}"),
                            LeaveKind::Women => format!("kind=women&date={day}{tail}"),
                            _ => format!("kind=daily&date={day}{tail}"),
                        };
                        format!("/requests?{fill}&replace={}", r.param())
                    });
                    let withdraw = RequestDto::WithdrawLeave { id: base, date: first.date, until };
                    let whole_row = days > 1;
                    let label = if whole_row {
                        words::lists::WithdrawLeave { kind: kind_name, from: day_month(first.jalali), until: day_month(last.jalali), days: num(days) }.to_string()
                    } else {
                        text::day::inputs::WITHDRAW_TITLE.to_string()
                    };
                    view! {
                        <div class="lrow">
                            <span>{kind_name}</span>
                            <A href=day_href(first.jalali)>{when}</A>
                            <span>{dur}</span>
                            <span class="req-end">
                                {status(first.status)}
                                {pending.then(|| actions_with(edit, withdraw, label))}
                            </span>
                        </div>
                    }
                }).collect_view()}
            </div>
        </section>
        <PunchList items=l.punch_requests/>
        // Telework missions (the new system): editable/deleted while pending (1405/09/09).
        {(!l.missions.is_empty()).then(|| view! {
            <section class="mission-list">
                <div class="cap">{words::lists::MISSIONS}</div>
                <div class="grp">
                    {l.missions.into_iter().map(|m| {
                        let pending = m.status == dto::Approval::Pending;
                        let edit = pending.then(|| {
                            let r = Replace::mission(m.date, m.start, m.end);
                            let day = jalali_path(m.jalali);
                            format!(
                                "/requests?kind=mission&date={day}&start={}&end={}&replace={}",
                                hm(m.start),
                                hm(m.end),
                                r.param()
                            )
                        });
                        let withdraw = RequestDto::WithdrawMission { date: m.date, start: m.start, end: m.end };
                        view! {
                            <div class="lrow">
                                <span>{words::kind::MISSION}</span>
                                <A href=day_href(m.jalali)>{words::lists::OnHours { date: day_month(m.jalali), start: clock(m.start), end: clock(m.end) }.to_string()}</A>
                                <span>{span(m.end - m.start)}</span>
                                <span class="req-end">
                                    {status(m.status)}
                                    {pending.then(|| actions_with(edit, withdraw, words::lists::WITHDRAW_MISSION_TITLE.to_string()))}
                                </span>
                            </div>
                        }
                    }).collect_view()}
                </div>
            </section>
        })}
        <section>
            <div class="cap">{words::lists::OVERTIME}</div>
            <div class="grp">
                {overtime_empty.then(|| view! { <div class="empty-state"><crate::art::Tray/>{words::lists::NO_OVERTIME}</div> })}
                {l.overtime.into_iter().map(|o| view! {
                    <div class="lrow">
                        <span>{text::calendar::table::status::OVERTIME}</span>
                        <A href=day_href(o.jalali)>{words::lists::OnHours { date: day_month(o.jalali), start: clock(o.start), end: clock(o.end) }.to_string()}</A>
                        <span>{span(o.end - o.start)}</span>
                        {status(o.status)}
                    </div>
                }).collect_view()}
            </div>
        </section>
    }
}

/// Which entries and exits the list shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Which {
    All,
    In,
    Out,
}

/// Text folded for search: ASCII digits, one spelling of ی and ک, no half-spaces, lower case,
/// single spaces. «۰۸/۱۲», «08/12» and «٠٨/١٢» all match the same row. The calendar's sheet
/// searches its days the same way.
pub(crate) fn fold(s: &str) -> String {
    let s: String = crate::format::latin(s)
        .chars()
        .filter(|c| *c != '\u{200c}')
        .map(|c| match c {
            'ي' | 'ى' => 'ی',
            'ك' => 'ک',
            'ة' => 'ه',
            c => c,
        })
        .collect::<String>()
        .to_lowercase();
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Everything a manual entry or exit can be found by: its kind, weekday, date (۱۲ آبان,
/// 1405/08/12, 08/12, 8/12), time (08:30 and 8:30) and status.
fn haystack(p: &dto::PunchRequestDto) -> String {
    let j = p.jalali;
    let (h, m) = (p.at.0.div_euclid(60), p.at.0.rem_euclid(60));
    fold(&format!(
        "{} {} {} {}/{:02}/{:02} {:02}/{:02} {}/{} {:02}:{:02} {}:{:02} {}",
        if p.kind == PunchKind::In {
            text::calendar::table::column::ENTRY
        } else {
            text::calendar::table::column::EXIT
        },
        crate::format::weekday_name(p.date.weekday()),
        day_month(j),
        j.year,
        j.month,
        j.day,
        j.month,
        j.day,
        j.month,
        j.day,
        h,
        m,
        h,
        m,
        approval_text(p.status),
    ))
}

/// Whether every word of `query` (folded) is in `hay`.
pub(crate) fn matches(hay: &str, query: &str) -> bool {
    fold(query).split(' ').all(|w| hay.contains(w))
}

const ICON_SEARCH: &str = "M10.5 18a7.5 7.5 0 1 1 0-15 7.5 7.5 0 0 1 0 15zM16 16l5 5";
const ICON_CLEAR: &str = "M7 7l10 10M17 7L7 17";
/// An arrow into a door (entry) and out of it (exit), in a right-to-left window.
const ICON_IN: &str = "M14 4h4a2 2 0 0 1 2 2v12a2 2 0 0 1-2 2h-4M3 12h11M9 7l5 5-5 5";
const ICON_OUT: &str = "M10 20H6a2 2 0 0 1-2-2V6a2 2 0 0 1 2-2h4M21 12H9M15 7l-5 5 5 5";

/// The period's manual entries and exits: searched as you type, filtered by kind and status,
/// rows striped by their place in what is shown (asked 1405/08/23). One still waiting can be
/// edited or withdrawn, as before.
#[component]
fn PunchList(items: Vec<dto::PunchRequestDto>) -> impl IntoView {
    let total = items.len();
    let hay: Vec<String> = items.iter().map(haystack).collect();
    let items = StoredValue::new(items);
    let hay = StoredValue::new(hay);
    let query = RwSignal::new(String::new());
    let which = RwSignal::new(Which::All);
    let status = RwSignal::new(None::<dto::Approval>);
    let count = |a: dto::Approval| items.with_value(|v| v.iter().filter(|p| p.status == a).count());
    let (pending, approved, rejected) = (
        count(dto::Approval::Pending),
        count(dto::Approval::Approved),
        count(dto::Approval::Rejected),
    );
    // The rows shown, in order, as indices into `items`.
    let shown = Memo::new(move |_| {
        let q = query.get();
        let (w, st) = (which.get(), status.get());
        items.with_value(|v| {
            hay.with_value(|h| {
                (0..v.len())
                    .filter(|&i| match w {
                        Which::All => true,
                        Which::In => v[i].kind == PunchKind::In,
                        Which::Out => v[i].kind == PunchKind::Out,
                    })
                    .filter(|&i| st.is_none_or(|s| v[i].status == s))
                    .filter(|&i| q.trim().is_empty() || matches(&h[i], &q))
                    .collect::<Vec<usize>>()
            })
        })
    });
    // Each row's place among those shown, for the stripes: a row kept by a new filter keeps its
    // node and only changes its shade.
    let place = Memo::new(move |_| {
        let mut at = vec![None; total];
        for (n, &i) in shown.get().iter().enumerate() {
            at[i] = Some(n);
        }
        at
    });
    let filtered = move || {
        !query.with(|q| q.trim().is_empty()) || which.get() != Which::All || status.get().is_some()
    };
    let clear = move || {
        query.set(String::new());
        which.set(Which::All);
        status.set(None);
    };
    // ASCII `08:30`, for the query.
    let hm = |m: Minutes| crate::format::latin(&clock(m));
    let seg = move |label: &'static str, on: Which| {
        view! {
            <button type="button" aria-pressed=move || (which.get() == on).to_string()
                on:click=move |_| which.set(on)>{label}</button>
        }
    };
    let chip = move |label: &'static str, on: Option<dto::Approval>, n: usize| {
        let class = on.map_or("", approval_class);
        view! {
            <button type="button" class="chipb pchip" aria-pressed=move || (status.get() == on).to_string()
                on:click=move |_| status.set(on)>
                {on.map(|_| view! { <span class=format!("dot {class}")></span> })}
                {label}
                <span class="pchip-n">{num(n)}</span>
            </button>
        }
    };
    view! {
        <section class="plist">
            <div class="cap plist-cap">
                <span>{text::day::requests::PUNCH}</span>
                {(total > 0).then(|| view! {
                    <span class="sub plist-count" aria-live="polite">{move || {
                        let n = shown.with(Vec::len);
                        if filtered() { words::limits::Used { used: num(n), allowed: num(total) }.to_string() } else { words::punches::count(num(total)) }
                    }}</span>
                })}
            </div>
            <div class="grp plist-box">
                {(total == 0).then(|| view! { <div class="empty-state"><crate::art::Tray/>{words::punches::EMPTY}</div> })}
                {(total > 0).then(|| view! {
                    <div class="plist-tools">
                        <label class="psearch">
                            <svg class="ico" viewBox="0 0 24 24" aria-hidden="true"><path d=ICON_SEARCH></path></svg>
                            <input type="search" class="psearch-in" aria-label=words::punches::SEARCH
                                placeholder=words::punches::SEARCH_HINT
                                prop:value=move || query.get()
                                on:input=move |e| query.set(event_target_value(&e))
                                on:keydown=move |e| if e.key() == "Escape" && !query.get_untracked().is_empty() {
                                    e.stop_propagation();
                                    query.set(String::new());
                                }/>
                            {move || (!query.with(String::is_empty)).then(|| view! {
                                <button type="button" class="psearch-x" aria-label=text::calendar::table::CLEAR_SEARCH title=text::calendar::table::CLEAR_SEARCH
                                    on:click=move |_| query.set(String::new())>
                                    <svg class="ico" viewBox="0 0 24 24" aria-hidden="true"><path d=ICON_CLEAR></path></svg>
                                </button>
                            })}
                        </label>
                        <span class="seg" role="group" aria-label=words::lists::KIND>
                            {seg(text::calendar::table::filter::ALL, Which::All)}{seg(text::calendar::table::column::ENTRY, Which::In)}{seg(text::calendar::table::column::EXIT, Which::Out)}
                        </span>
                        <span class="pchips" role="group" aria-label=text::calendar::table::column::STATUS>
                            {chip(text::calendar::table::filter::ALL, None, total)}
                            {(pending > 0).then(|| chip(words::form::WAITING, Some(dto::Approval::Pending), pending))}
                            {(approved > 0).then(|| chip(text::common::approval::APPROVED, Some(dto::Approval::Approved), approved))}
                            {(rejected > 0).then(|| chip(words::punches::REJECTED, Some(dto::Approval::Rejected), rejected))}
                        </span>
                    </div>
                    <div class="prow h" aria-hidden="true">
                        <span>{words::lists::KIND}</span><span>{text::calendar::table::column::DAY}</span><span>{words::punches::TIME}</span><span>{text::calendar::table::column::STATUS}</span><span></span>
                    </div>
                    <div class="prows" role="list">
                        <For each=move || shown.get() key=|i| *i let:i>
                            {{
                                let p = items.with_value(|v| v[i].clone());
                                let unlisted = p.unlisted;
                                // An unlisted request is one the archive calls approved: there is nothing open to edit or withdraw.
                                let pending = p.status == dto::Approval::Pending && !unlisted;
                                let r = Replace::punch(p.date, p.at, p.kind);
                                let dir = if p.kind == PunchKind::In { "in" } else { "out" };
                                let edit = format!(
                                    "/requests?kind=punch&date={}&at={}&dir={dir}&replace={}",
                                    jalali_path(p.jalali),
                                    hm(p.at),
                                    r.param()
                                );
                                let withdraw = r.withdraw.clone();
                                let entry = p.kind == PunchKind::In;
                                // The first screenful eases in one after another; later rows at once.
                                let first = place.with_untracked(|a| a[i]).unwrap_or(0);
                                let ease = format!("--i: {}", first.min(16));
                                view! {
                                    <div class="prow" role="listitem" style=ease
                                        class:odd=move || place.with(|a| a[i].is_some_and(|n| n % 2 == 1))>
                                        <span class="pkind" class:out=!entry>
                                            <svg class="ico" viewBox="0 0 24 24" aria-hidden="true"><path d=if entry { ICON_IN } else { ICON_OUT }></path></svg>
                                            {if entry { text::calendar::table::column::ENTRY } else { text::calendar::table::column::EXIT }}
                                        </span>
                                        <A href=day_href(p.jalali) attr:class="pday">
                                            <span class="pwd">{crate::format::weekday_name(p.date.weekday())}</span>
                                            <span>{day_month(p.jalali)}</span>
                                        </A>
                                        <span class="ptime">{clock(p.at)}</span>
                                        <span class="st"><span class=format!("dot {}", approval_class(p.status))></span>{approval_text(p.status)}
                                            {unlisted.then(|| view! { <span class="unlisted-chip" title=words::punches::NOT_IN_REPORT_TIP>{words::punches::NOT_IN_REPORT}</span> })}
                                        </span>
                                        <span class="req-acts">
                                            {pending.then(|| view! {
                                                <A href=edit attr:class="btn sm">{text::day::inputs::EDIT}</A>
                                                <button class="btn sm danger" type="button"
                                                    on:click=move |_| {
                                                        send::confirm(text::day::inputs::WITHDRAW_TITLE, vec![withdraw.clone()]);
                                                    }>{text::day::inputs::WITHDRAW}</button>
                                            })}
                                        </span>
                                    </div>
                                }
                            }}
                        </For>
                    </div>
                    {move || shown.with(Vec::is_empty).then(|| view! {
                        <div class="empty-state plist-none">
                            <span>{move || if query.with(|q| q.trim().is_empty()) {
                                words::punches::NO_MATCH.to_string()
                            } else {
                                words::punches::not_found(query.get().trim())
                            }}</span>
                            <button class="btn sm" type="button" on:click=move |_| clear()>{text::calendar::table::empty::CLEAR}</button>
                        </div>
                    })}
                })}
            </div>
        </section>
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The status the DTO's golden file holds (the old system), with `edit` applied.
    fn status(edit: impl FnOnce(&mut dto::StatusDto)) -> dto::StatusDto {
        let mut s: dto::StatusDto = serde_json::from_str(include_str!(
            "../../../core/crates/dto/tests/golden/status.json"
        ))
        .unwrap();
        edit(&mut s);
        s
    }

    fn types(kinds: &[&str]) -> Vec<dto::LeaveTypeDto> {
        kinds
            .iter()
            .map(|k| dto::LeaveTypeDto {
                kind: (*k).into(),
                name: String::new(),
            })
            .collect()
    }

    #[test]
    fn the_leave_menus_offer_what_the_system_files() {
        // The new system: its six, in the menus' order, in its own words.
        let es = status(|s| {
            s.system = "es".into();
            s.women_day = true;
            s.leave_types = types(&["hourly", "unpaid_sick", "unpaid", "sick", "daily", "women"]);
        });
        assert_eq!(
            offered(Some(&es), None),
            [
                Kind::Hourly,
                Kind::Daily,
                Kind::Sick,
                Kind::Women,
                Kind::UnpaidSick,
                Kind::Unpaid
            ]
        );
        let labels: Vec<String> = leave_menu(Some(&es)).into_iter().map(|c| c.label).collect();
        assert_eq!(
            labels,
            [
                "استحقاقی ساعتی",
                "استحقاقی روزانه",
                "استعلاجی با حقوق",
                "بانوان",
                "استعلاجی بدون حقوق",
                "بدون حقوق"
            ]
        );
        // The women's day only for whom it applies, unless one is being edited.
        let off = status(|s| {
            s.system = "es".into();
            s.women_day = false;
            s.leave_types = es.leave_types.clone();
        });
        assert!(!offered(Some(&off), None).contains(&Kind::Women));
        assert!(offered(Some(&off), Some(Kind::Women)).contains(&Kind::Women));
        // The old system's four, in its words; from an older core (no list) the same.
        let elmo = status(|s| {
            s.women_day = true;
            s.leave_types = types(&["hourly", "daily", "sick", "women"]);
        });
        let old = [Kind::Hourly, Kind::Daily, Kind::Sick, Kind::Women];
        assert_eq!(offered(Some(&elmo), None), old);
        let older = status(|s| {
            s.women_day = true;
            s.leave_types.clear();
            // An older core: the list isn't the system's own answer.
            s.leave_types_listed = false;
        });
        assert_eq!(offered(Some(&older), None), old);
        assert_eq!(leave_menu(Some(&elmo))[3].label, "استعلاجی خانم‌ها");
    }

    #[test]
    fn unpaid_leave_is_its_own_request() {
        let t = Typed {
            date: "1405/08/25".into(),
            until: "1405/08/26".into(),
            ..Typed::default()
        };
        let d = Date::from_jalali(1405, 8, 30).unwrap();
        for (kind, sick) in [(Kind::Unpaid, false), (Kind::UnpaidSick, true)] {
            assert_eq!(
                build(kind, &t, d, Minutes::ZERO),
                Ok(vec![RequestDto::UnpaidLeave {
                    date: Date::from_jalali(1405, 8, 25).unwrap(),
                    until: Some(Date::from_jalali(1405, 8, 26).unwrap()),
                    note: String::new(),
                    sick,
                }])
            );
        }
    }

    #[test]
    fn the_punch_list_is_searched_in_any_spelling() {
        let p = dto::PunchRequestDto {
            date: Date::from_jalali(1405, 8, 12).unwrap(),
            jalali: Date::from_jalali(1405, 8, 12).unwrap().jalali(),
            at: Minutes::hm(8, 30),
            kind: PunchKind::Out,
            status: dto::Approval::Rejected,
            unlisted: false,
        };
        let hay = haystack(&p);
        for q in [
            "۱۲ آبان",
            "12 آبان",
            "۰۸/۱۲",
            "08/12",
            "8/12",
            "٠٨/١٢",
            "1405/08/12",
            "۰۸:۳۰",
            "8:30",
            "خروج",
            "ردشده",
            "رد شده",
            "خروج ردشده",
            "  خروج   ۸:۳۰ ",
        ] {
            assert!(matches(&hay, q), "{q:?} in {hay:?}");
        }
        for q in ["ورود", "تأییدشده", "۱۳ آبان", "09:30"] {
            assert!(!matches(&hay, q), "{q:?} not in {hay:?}");
        }
        assert_eq!(fold("كيك\u{200c}ها"), "کیکها");
    }

    fn d(day: u8) -> Date {
        Date::from_jalali(1405, 7, day).unwrap()
    }

    fn typed(date: &str, from: &str, to: &str) -> Typed {
        Typed {
            date: date.into(),
            from: from.into(),
            to: to.into(),
            ..Typed::default()
        }
    }

    #[test]
    fn builds_each_kind() {
        let now = Minutes::hm(14, 12);
        let t = typed("۱۴۰۵/۰۷/۱۴", "08:30", "");
        assert_eq!(
            build(Kind::Punch, &t, d(19), now),
            Ok(vec![RequestDto::ManualPunch {
                date: d(14),
                at: Minutes::hm(8, 30),
                kind: PunchKind::In,
                note: String::new()
            }])
        );
        // A remote day: both, sent as two requests.
        let both = build(
            Kind::Punch,
            &typed("1405/07/14", "08:30", "17:45"),
            d(19),
            now,
        )
        .unwrap();
        assert_eq!(both.len(), 2);
        assert!(matches!(
            both[1],
            RequestDto::ManualPunch {
                kind: PunchKind::Out,
                ..
            }
        ));
        // Only the departure (the Day screen's `dir=out` link).
        let out = build(Kind::Punch, &typed("1405/07/14", "", "17:45"), d(19), now).unwrap();
        assert!(matches!(
            out[..],
            [RequestDto::ManualPunch {
                kind: PunchKind::Out,
                ..
            }]
        ));
        let t = typed("1405/07/20", "15:00", "17:00");
        assert!(matches!(
            build(Kind::Hourly, &t, d(19), now).as_deref(),
            Ok([RequestDto::HourlyLeave { .. }])
        ));
        assert!(matches!(
            build(Kind::Overtime, &t, d(19), now).as_deref(),
            Ok([RequestDto::OvertimePermit { .. }])
        ));
        let mut t = typed("1405/07/26", "", "");
        t.until = "1405/07/28".into();
        assert_eq!(
            build(Kind::Sick, &t, d(19), now),
            Ok(vec![RequestDto::SickLeave {
                date: d(26),
                until: Some(d(28)),
                note: String::new()
            }])
        );
        t.until = "1405/07/26".into();
        assert_eq!(
            build(Kind::Daily, &t, d(19), now),
            Ok(vec![RequestDto::DailyLeave {
                date: d(26),
                until: None,
                note: String::new()
            }]),
            "the same day is one day"
        );
    }

    #[test]
    fn refuses_what_the_system_would() {
        let now = Minutes::hm(14, 12);
        // Today's exit may be still to come (filed before leaving); tomorrow may not.
        assert!(
            build(
                Kind::Punch,
                &typed("1405/07/19", "08:00", "17:00"),
                d(19),
                now
            )
            .is_ok()
        );
        assert!(build(Kind::Punch, &typed("1405/07/19", "15:00", ""), d(19), now).is_ok());
        assert!(build(Kind::Punch, &typed("1405/07/20", "08:00", ""), d(19), now).is_err());
        assert!(
            build(Kind::Punch, &typed("1405/07/14", "", ""), d(19), now).is_err(),
            "nothing"
        );
        assert!(
            build(
                Kind::Punch,
                &typed("1405/07/14", "17:00", "09:00"),
                d(19),
                now
            )
            .is_err()
        );
        assert!(
            build(
                Kind::Hourly,
                &typed("1405/07/20", "17:00", "15:00"),
                d(19),
                now
            )
            .is_err()
        );
        assert!(build(Kind::Hourly, &typed("1405/7", "15:00", "17:00"), d(19), now).is_err());
        let mut t = typed("1405/07/26", "", "");
        t.until = "1405/07/20".into();
        assert!(build(Kind::Daily, &t, d(19), now).is_err());
        t.until = "1405/09/20".into();
        assert!(build(Kind::Sick, &t, d(19), now).is_err(), "over a month");
    }
}

#[cfg(test)]
mod edit_tests {
    use super::*;

    fn d(day: u8) -> Date {
        Date::from_jalali(1405, 8, day).unwrap()
    }

    /// An edit's query value reads back, and its batch files the new request first, then
    /// withdraws the old one only once the new one is in.
    #[test]
    fn an_edit_files_then_withdraws() {
        let r = Replace::punch(d(13), Minutes::hm(18, 0), PunchKind::Out);
        assert_eq!(r.param(), "punch:1405/08/13:1800:out");
        assert_eq!(Replace::from_param(&r.param()), Some(r.clone()));
        let new = vec![RequestDto::ManualPunch {
            date: d(13),
            at: Minutes::hm(18, 30),
            kind: PunchKind::Out,
            note: String::new(),
        }];
        let (reqs, after) = r.batch(new, false).unwrap();
        assert_eq!(reqs.len(), 2);
        assert_eq!(reqs[1], r.withdraw);
        assert_eq!(after, [None, Some(0)]);

        let l = Replace::leave(
            "4217",
            d(16),
            LeaveKind::Hourly {
                start: Minutes::hm(8, 0),
                end: Minutes::hm(10, 45),
            },
        )
        .unwrap();
        assert_eq!(l.param(), "leave:4217:1405/08/16:hourly:0800:1045");
        assert_eq!(Replace::from_param(&l.param()), Some(l.clone()));

        // A leave on a system with its own edit: one request, changed where it is.
        let edited = vec![RequestDto::HourlyLeave {
            date: d(16),
            start: Minutes::hm(8, 0),
            end: Minutes::hm(11, 0),
            note: String::new(),
        }];
        let (reqs, after) = l.batch(edited, true).unwrap();
        assert_eq!(after, [None]);
        assert!(matches!(
            &reqs[..],
            [RequestDto::Edit {
                old: dto::WithdrawalDto::Leave { .. },
                ..
            }]
        ));
        // A punch has no edit of its own: the new one goes, then the old one is withdrawn.
        let punch_new = vec![RequestDto::ManualPunch {
            date: d(16),
            at: Minutes::hm(9, 0),
            kind: PunchKind::In,
            note: String::new(),
        }];
        let p = Replace::punch(d(16), Minutes::hm(8, 30), PunchKind::In);
        let (reqs, after) = p.batch(punch_new, true).unwrap();
        assert_eq!(reqs.len(), 2);
        assert_eq!(after, [None, Some(0)]);
    }

    /// The same request again (whatever the note) is refused: filing it would find the old one,
    /// and withdrawing that would leave none.
    #[test]
    fn an_edit_that_changes_nothing_is_refused() {
        let r = Replace::punch(d(13), Minutes::hm(18, 0), PunchKind::Out);
        let same = vec![RequestDto::ManualPunch {
            date: d(13),
            at: Minutes::hm(18, 0),
            kind: PunchKind::Out,
            note: "دورکاری".into(),
        }];
        assert!(r.batch(same, false).is_err());
    }
}
