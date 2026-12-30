//! Which semantic status a day, punch or request shows, and the words for it (the catalog's
//! `common.toml`, `text::common`). Colors are CSS classes named after the statuses in CLAUDE.md
//! (`approved`, `pending`, `rejected`, `missing`, `leave`, `holiday`, `telework`, `deficit`,
//! `core-deficit`, `today`), defined once in `style.css` for light and dark.

use domain::Minutes;
use dto::{
    Approval, DayKind, DayState, DaySummary, IncompleteReason, IssueKind, PunchKind, RequestDto,
    TimeNote,
};
use text::common as words;

use crate::format::{clock, day_month, span, weekday_name};

/// The status class of a calendar cell.
/// A whole-day leave's name after «مرخصی»: the kind the day carries (`DaySummary::leave`,
/// daily when an older core sent none), the women's day as «استعلاجی بانوان» on either system.
pub fn whole_day_name(kind: Option<dto::LeaveKind>) -> &'static str {
    use dto::LeaveKind as K;
    use words::whole_day as w;
    match kind {
        Some(K::Sick) => w::SICK,
        Some(K::Women) if on_es() => w::WOMEN_ES,
        Some(K::Women) => w::WOMEN,
        Some(K::Unpaid) => w::UNPAID,
        _ => w::DAILY,
    }
}

/// The connected system is the new one, as the last status said (the old one's words otherwise,
/// and where there is no app context: the widget window, a spawned task).
fn on_es() -> bool {
    use leptos::prelude::{GetUntracked, use_context};
    use_context::<crate::app::Ctx>()
        .is_some_and(|c| matches!(c.status.get_untracked(), Some(Ok(s)) if s.system == "es"))
}

pub fn day_class(d: &DaySummary) -> &'static str {
    match d.state {
        DayState::Off if d.kind == DayKind::Holiday => "holiday",
        DayState::Off => "off",
        DayState::DailyLeave => "leave",
        DayState::InProgress => "today",
        DayState::Incomplete { .. } => "missing",
        // Entered after the core start with no leave: counted as absent until one is filed.
        DayState::Complete { .. } if d.late_absent => "core-deficit",
        DayState::Complete { breakdown: b, .. } if b.result > Minutes::ZERO => {
            if b.late > Minutes::ZERO || b.early > Minutes::ZERO {
                "core-deficit"
            } else {
                "deficit"
            }
        }
        DayState::Complete { .. } if d.kind == DayKind::Telework => "telework",
        DayState::Complete { .. } => "approved",
        DayState::Future if d.is_today => "today",
        DayState::Future if d.kind == DayKind::Telework => "telework",
        DayState::Future | DayState::Unknown => "none",
    }
}

pub fn approval_class(a: Approval) -> &'static str {
    match a {
        Approval::Approved => "approved",
        Approval::Pending => "pending",
        Approval::Rejected => "rejected",
        Approval::Unknown => "missing",
    }
}

pub fn approval_text(a: Approval) -> &'static str {
    use words::approval as w;
    match a {
        Approval::Approved => w::APPROVED,
        Approval::Pending => w::PENDING,
        Approval::Rejected => w::REJECTED,
        Approval::Unknown => w::UNKNOWN,
    }
}

pub fn reason_text(r: IncompleteReason) -> &'static str {
    use words::reason as w;
    match r {
        IncompleteReason::NoPunches => w::NO_PUNCHES,
        IncompleteReason::UnpairedPunch => w::UNPAIRED_PUNCH,
        IncompleteReason::InvalidLeave => w::INVALID_LEAVE,
        IncompleteReason::Unknown => w::UNKNOWN,
    }
}

/// Which side a day's punches lack, from those without a pair (asked 1405/09/25: «ورود ثبت نشده»
/// or «خروج ثبت نشده», not «ورود یا خروج»): an entry without a pair lacks its exit.
pub fn missing_text(unpaired: &[dto::PunchDto]) -> Option<&'static str> {
    use words::missing as w;
    let no_exit = unpaired.iter().any(|p| p.kind == PunchKind::In);
    let no_entry = unpaired.iter().any(|p| p.kind == PunchKind::Out);
    match (no_entry, no_exit) {
        (true, true) => Some(w::ENTRY_AND_EXIT),
        (false, true) => Some(w::EXIT),
        (true, false) => Some(w::ENTRY),
        (false, false) => None,
    }
}

/// Two entries and no exit, or two exits and no entry: one was likely recorded the other way
/// round. Only the system can turn it, so a time sent from here doesn't complete the day (the
/// phone's `wrongSideText`, 1405/09/25).
pub fn wrong_side_text(unpaired: &[dto::PunchDto]) -> Option<String> {
    let ins: Vec<_> = unpaired
        .iter()
        .filter(|p| p.kind == PunchKind::In)
        .collect();
    let outs: Vec<_> = unpaired
        .iter()
        .filter(|p| p.kind == PunchKind::Out)
        .collect();
    if ins.len() > 1 {
        return Some(words::wrong_side::two_entries(clock(ins.last()?.at)));
    }
    if outs.len() > 1 {
        return Some(words::wrong_side::two_exits(clock(outs.first()?.at)));
    }
    None
}

/// The icon a note wears instead of its dot: the two that need a leave (1405/09/25).
pub fn note_icon(n: TimeNote) -> Option<&'static str> {
    match n {
        TimeNote::NeedsLeave { .. } => Some(crate::app::ICON_TIMER),
        TimeNote::LongGap { .. } => Some(crate::app::ICON_WAIT),
        _ => None,
    }
}

/// Why a day is incomplete, the missing side named when a punch has no pair.
pub fn day_reason(d: &DaySummary, r: IncompleteReason) -> &'static str {
    match r {
        IncompleteReason::UnpairedPunch => missing_text(&d.unpaired).unwrap_or(reason_text(r)),
        _ => reason_text(r),
    }
}

/// What the balance counts for a day, whether or not the user left it out: `None` for one it has no
/// figure for (off, ahead, a whole-day leave, today unfinished, nothing known).
pub fn figure(state: DayState) -> Option<dto::Breakdown> {
    match state {
        DayState::Complete { breakdown, counted } => Some(counted.unwrap_or(breakdown)),
        _ => counted_of(state),
    }
}

/// An incomplete day's figure in the balance (asked 1405/09/25): only its whole pairs, or the day
/// without the leave that doesn't fit. `None` today and on a day with no punches.
pub fn counted_of(state: DayState) -> Option<dto::Breakdown> {
    match state {
        DayState::Incomplete { counted, .. } => counted,
        _ => None,
    }
}

/// A day's issue in a line, the missing side named for an unpaired punch.
pub fn issue_line(k: IssueKind, d: &DaySummary) -> String {
    match (k, missing_text(&d.unpaired)) {
        (IssueKind::UnpairedPunch, Some(m)) => words::issue::unpaired_punch_side(m),
        (IssueKind::LateEntry, _) if d.first_in.is_some() => {
            words::issue::late_entry_at(d.first_in.map(clock).unwrap_or_default())
        }
        (IssueKind::LongGap, _) => words::issue::GAP_ACT.into(),
        _ => issue_text(k).to_string(),
    }
}

pub fn issue_text(k: IssueKind) -> &'static str {
    use words::issue as w;
    match k {
        IssueKind::UnpairedPunch => w::UNPAIRED_PUNCH,
        IssueKind::LateEntry => w::LATE_ENTRY,
        IssueKind::LongGap => w::LONG_GAP,
        IssueKind::NoPunches => w::NO_PUNCHES,
        IssueKind::InvalidLeave => w::INVALID_LEAVE,
        IssueKind::WorkOnDayOff => w::WORK_ON_DAY_OFF,
        IssueKind::PendingRequest => w::PENDING_REQUEST,
        IssueKind::RejectedRequest => w::REJECTED_REQUEST,
        IssueKind::RemoteNotEntered => w::REMOTE_NOT_ENTERED,
        IssueKind::NotedNotEntered => w::NOTED_NOT_ENTERED,
        IssueKind::DuplicateLeave => w::DUPLICATE_LEAVE,
        IssueKind::Unknown => w::UNKNOWN,
    }
}

/// A remark on an arrival or departure time (the tray words it the same way).
pub fn note_text(n: TimeNote) -> String {
    use words::note as w;
    match n {
        TimeNote::BeforeFloat { at, float_start } => w::BeforeFloat {
            at: clock(at),
            float_start: clock(float_start),
        }
        .to_string(),
        TimeNote::LateInCore { late, core_start } => w::LateInCore {
            core_start: clock(core_start),
            late: span(late),
        }
        .to_string(),
        TimeNote::EarlyInCore { early, core_end } => w::EarlyInCore {
            core_end: clock(core_end),
            early: span(early),
        }
        .to_string(),
        TimeNote::Overtime { overtime } => w::overtime(span(overtime)),
        TimeNote::BeforeWindow { at, count_from } => w::BeforeWindow {
            at: clock(at),
            count_from: clock(count_from),
        }
        .to_string(),
        TimeNote::AfterWindow { at, count_until } => w::AfterWindow {
            at: clock(at),
            count_until: clock(count_until),
        }
        .to_string(),
        TimeNote::NeedsLeave { at, core_start } => w::NeedsLeave {
            at: clock(at),
            core_start: clock(core_start),
        }
        .to_string(),
        TimeNote::LongGap { start, end } => w::LongGap {
            start: clock(start),
            end: clock(end),
        }
        .to_string(),
        TimeNote::Unknown => String::new(),
    }
}

/// The status class a note shows.
pub fn note_class(n: TimeNote) -> &'static str {
    match n {
        TimeNote::LateInCore { .. }
        | TimeNote::EarlyInCore { .. }
        | TimeNote::NeedsLeave { .. } => "core-deficit",
        TimeNote::Overtime { .. } => "approved",
        TimeNote::LongGap { .. } => "deficit",
        TimeNote::BeforeFloat { .. } => "today",
        TimeNote::BeforeWindow { .. } | TimeNote::AfterWindow { .. } => "missing",
        TimeNote::Unknown => "none",
    }
}

/// One request in words, as the confirm dialog lists it.
pub fn request_text(r: &RequestDto) -> String {
    use words::request as w;
    // With the weekday, so a date can be checked at a glance before it goes: `یکشنبه ۱۹ مهر`.
    let day = |date: domain::Date| {
        format!(
            "{} {}",
            weekday_name(date.weekday()),
            day_month(date.jalali())
        )
    };
    let dates = |date: domain::Date, until: Option<domain::Date>| match until {
        Some(u) if u != date => w::Range {
            from: day(date),
            until: day(u),
        }
        .to_string(),
        _ => day(date),
    };
    let manual = |kind: PunchKind, date: domain::Date, at: Minutes| {
        let (day, time) = (day(date), clock(at));
        if kind == PunchKind::In {
            w::ManualEntry { day, time }.to_string()
        } else {
            w::ManualExit { day, time }.to_string()
        }
    };
    let sheet = |id: &str| crate::format::fa(id.split('@').next().unwrap_or(id));
    match r {
        RequestDto::ManualPunch { date, at, kind, .. } => manual(*kind, *date, *at),
        RequestDto::HourlyLeave {
            date, start, end, ..
        } => w::HourlyLeave {
            day: day(*date),
            start: clock(*start),
            end: clock(*end),
        }
        .to_string(),
        RequestDto::DailyLeave { date, until, .. } => w::daily_leave(dates(*date, *until)),
        RequestDto::SickLeave { date, until, .. } => w::sick_leave(dates(*date, *until)),
        RequestDto::WomenLeave { date, until, .. } => w::women_leave(dates(*date, *until)),
        RequestDto::UnpaidLeave {
            date, until, sick, ..
        } => {
            if *sick {
                w::unpaid_sick_leave(dates(*date, *until))
            } else {
                w::unpaid_leave(dates(*date, *until))
            }
        }
        RequestDto::OvertimePermit {
            date, start, end, ..
        } => w::OvertimePermit {
            day: day(*date),
            start: clock(*start),
            end: clock(*end),
        }
        .to_string(),
        RequestDto::Mission {
            date, start, end, ..
        } => w::Mission {
            day: day(*date),
            start: clock(*start),
            end: clock(*end),
        }
        .to_string(),
        RequestDto::WithdrawPunch { date, at, kind } => {
            let (day, time) = (day(*date), clock(*at));
            if *kind == PunchKind::In {
                w::WithdrawEntry { day, time }.to_string()
            } else {
                w::WithdrawExit { day, time }.to_string()
            }
        }
        RequestDto::WithdrawLeave { id, date, until } => match until {
            Some(u) if *u != *date => w::WithdrawLeaveRange {
                id: sheet(id),
                from: day(*date),
                until: day(*u),
            }
            .to_string(),
            _ => w::WithdrawLeave {
                id: sheet(id),
                day: day(*date),
            }
            .to_string(),
        },
        RequestDto::WithdrawMission { date, start, end } => w::WithdrawMission {
            day: day(*date),
            start: clock(*start),
            end: clock(*end),
        }
        .to_string(),
        RequestDto::Edit { old, new } => {
            let before = match old {
                dto::WithdrawalDto::Punch { date, at, kind } => manual(*kind, *date, *at),
                dto::WithdrawalDto::Leave { id, date } => w::LeaveSheet {
                    id: sheet(id),
                    day: day(*date),
                }
                .to_string(),
                dto::WithdrawalDto::Mission { date, start, end } => w::Mission {
                    day: day(*date),
                    start: clock(*start),
                    end: clock(*end),
                }
                .to_string(),
                dto::WithdrawalDto::Unknown => w::PREVIOUS.into(),
            };
            w::Edit {
                before,
                after: request_text(new),
            }
            .to_string()
        }
        RequestDto::Unknown => w::UNKNOWN.into(),
    }
}

pub fn kind_text(k: DayKind) -> &'static str {
    use words::day_kind as w;
    match k {
        DayKind::Work => w::WORK,
        DayKind::Telework => w::TELEWORK,
        DayKind::Weekend => w::WEEKEND,
        DayKind::Holiday => w::HOLIDAY,
        DayKind::Unknown => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use domain::{Date, Weekday};
    use dto::Breakdown;

    #[test]
    fn requests_name_the_weekday() {
        // 1405/07/19 is a Sunday.
        let date = Date::from_jalali(1405, 7, 19).unwrap();
        let punch = RequestDto::ManualPunch {
            date,
            at: Minutes::hm(8, 5),
            kind: PunchKind::In,
            note: String::new(),
        };
        assert_eq!(request_text(&punch), "ورود دستی یکشنبه ۱۹ مهر · ساعت ۸:۰۵");
        let leave = RequestDto::DailyLeave {
            date,
            until: Some(date.add_days(2)),
            note: String::new(),
        };
        assert_eq!(
            request_text(&leave),
            "مرخصی روزانه از یکشنبه ۱۹ مهر تا سه‌شنبه ۲۱ مهر"
        );
    }

    fn day(kind: DayKind, state: DayState) -> DaySummary {
        let d = Date::from_jalali(1405, 7, 12).unwrap();
        DaySummary {
            date: d,
            jalali: d.jalali(),
            weekday: Weekday::Sunday,
            kind,
            state,
            is_today: false,
            provisional: false,
            issues: vec![],
            noted: false,
            first_in: None,
            last_out: None,
            unpaired: vec![],
            holiday: None,
            leave: None,
            late_absent: false,
            waiting: false,
            running: None,
            skipped: false,
            has_note: false,
        }
    }

    fn done(result: i32, late: i32) -> DayState {
        DayState::Complete {
            breakdown: Breakdown {
                presence: Minutes(540),
                leave: Minutes::ZERO,
                late: Minutes(late),
                early: Minutes::ZERO,
                worked: Minutes(540 - result),
                result: Minutes(result),
                outside: Minutes::ZERO,
                bridged: Minutes::ZERO,
                doubled: Minutes::ZERO,
                deficit: Minutes(result.max(0)),
            },
            counted: None,
        }
    }

    #[test]
    fn day_classes() {
        assert_eq!(day_class(&day(DayKind::Work, done(0, 0))), "approved");
        assert_eq!(day_class(&day(DayKind::Work, done(-30, 0))), "approved");
        assert_eq!(day_class(&day(DayKind::Work, done(30, 0))), "deficit");
        assert_eq!(day_class(&day(DayKind::Work, done(40, 20))), "core-deficit");
        assert_eq!(day_class(&day(DayKind::Telework, done(0, 0))), "telework");
        assert_eq!(day_class(&day(DayKind::Telework, done(30, 0))), "deficit");
        assert_eq!(day_class(&day(DayKind::Holiday, DayState::Off)), "holiday");
        assert_eq!(day_class(&day(DayKind::Weekend, DayState::Off)), "off");
        assert_eq!(
            day_class(&day(DayKind::Work, DayState::DailyLeave)),
            "leave"
        );
        let missing = DayState::Incomplete {
            reason: IncompleteReason::UnpairedPunch,
            counted: None,
        };
        assert_eq!(day_class(&day(DayKind::Work, missing)), "missing");
        assert_eq!(
            day_class(&day(DayKind::Work, DayState::InProgress)),
            "today"
        );
        let mut today = day(DayKind::Work, DayState::Future);
        today.is_today = true;
        assert_eq!(day_class(&today), "today");
    }

    /// Asked 1405/09/25: the missing side named, never «ورود یا خروج».
    #[test]
    fn the_missing_side_is_named() {
        let p = |h, kind| dto::PunchDto {
            at: Minutes::hm(h, 0),
            kind,
            status: Approval::Approved,
            source: dto::PunchSource::Device,
        };
        let with = |unpaired| {
            let mut d = day(
                DayKind::Work,
                DayState::Incomplete {
                    reason: IncompleteReason::UnpairedPunch,
                    counted: None,
                },
            );
            d.unpaired = unpaired;
            d
        };
        let r = IncompleteReason::UnpairedPunch;
        // Two entries, no exit: the exit is what's missing.
        let two_ins = with(vec![p(7, PunchKind::In), p(16, PunchKind::In)]);
        assert_eq!(day_reason(&two_ins, r), "خروج ثبت نشده");
        assert_eq!(
            issue_line(IssueKind::UnpairedPunch, &two_ins),
            "تردد ناقص: خروج ثبت نشده"
        );
        assert_eq!(
            day_reason(&with(vec![p(17, PunchKind::Out)]), r),
            "ورود ثبت نشده"
        );
        assert_eq!(
            day_reason(&with(vec![p(9, PunchKind::Out), p(16, PunchKind::In)]), r),
            "ورود و خروج ثبت نشده"
        );
        // An older core sent none: the reason alone, still not «ورود یا خروج».
        assert_eq!(day_reason(&with(vec![]), r), "تردد بی‌جفت");
    }
}
