//! Which semantic status a day, punch or request shows, and the Persian words for it.
//! Colors are CSS classes named after the statuses in CLAUDE.md (`approved`, `pending`,
//! `rejected`, `missing`, `leave`, `holiday`, `telework`, `deficit`, `core-deficit`, `today`),
//! defined once in `style.css` for light and dark.

use domain::Minutes;
use dto::{
    Approval, DayKind, DayState, DaySummary, IncompleteReason, IssueKind, PunchKind, RequestDto,
    TimeNote,
};

use crate::format::{clock, day_month, span, weekday_name};

/// The status class of a calendar cell.
/// A whole-day leave's name after «مرخصی»: the kind the day carries (`DaySummary::leave`,
/// daily when an older core sent none), the women's day in the connected system's word (the new
/// one says «بانوان», the old one «استعلاجی خانم‌ها»).
pub fn whole_day_name(kind: Option<dto::LeaveKind>) -> &'static str {
    use dto::LeaveKind as K;
    match kind {
        Some(K::Sick) => "استعلاجی",
        Some(K::Women) if on_es() => "بانوان",
        Some(K::Women) => "استعلاجی خانم‌ها",
        Some(K::Unpaid) => "بدون حقوق",
        _ => "روزانه",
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
    match a {
        Approval::Approved => "تأییدشده",
        Approval::Pending => "در انتظار تأیید",
        Approval::Rejected => "ردشده",
        Approval::Unknown => "نامشخص",
    }
}

pub fn reason_text(r: IncompleteReason) -> &'static str {
    match r {
        IncompleteReason::NoPunches => "بدون تردد",
        IncompleteReason::UnpairedPunch => "تردد بی‌جفت",
        IncompleteReason::InvalidLeave => "مرخصی ساعتی با ترددها جور نیست",
        IncompleteReason::Unknown => "ناقص",
    }
}

/// Which side a day's punches lack, from those without a pair (asked 1405/09/25: «ورود ثبت نشده»
/// or «خروج ثبت نشده», not «ورود یا خروج»): an entry without a pair lacks its exit.
pub fn missing_text(unpaired: &[dto::PunchDto]) -> Option<&'static str> {
    let no_exit = unpaired.iter().any(|p| p.kind == PunchKind::In);
    let no_entry = unpaired.iter().any(|p| p.kind == PunchKind::Out);
    match (no_entry, no_exit) {
        (true, true) => Some("ورود و خروج ثبت نشده"),
        (false, true) => Some("خروج ثبت نشده"),
        (true, false) => Some("ورود ثبت نشده"),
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
        return Some(format!(
            "سامانه {} را ورود ثبت کرده، نه خروج. اگر خروج بوده، اصلاحش را از سامانه بخواه؛ خروج تازه از شناور این روز را کامل نمی‌کند.",
            crate::format::clock(ins.last()?.at)
        ));
    }
    if outs.len() > 1 {
        return Some(format!(
            "سامانه {} را خروج ثبت کرده، نه ورود. اگر ورود بوده، اصلاحش را از سامانه بخواه؛ ورود تازه از شناور این روز را کامل نمی‌کند.",
            crate::format::clock(outs.first()?.at)
        ));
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
        (IssueKind::UnpairedPunch, Some(m)) => format!("تردد ناقص: {m}"),
        _ => issue_text(k).to_string(),
    }
}

pub fn issue_text(k: IssueKind) -> &'static str {
    match k {
        IssueKind::UnpairedPunch => "تردد ناقص",
        IssueKind::LateEntry => "ورود بعد از ساعت ثابت؛ مرخصی بگیر",
        IssueKind::LongGap => "وقفه‌ی بلند بی‌مرخصی؛ مرخصی ساعتی بگیر",
        IssueKind::NoPunches => "روز کاری بدون تردد",
        IssueKind::InvalidLeave => "مرخصی ساعتی با ترددها جور نیست",
        IssueKind::WorkOnDayOff => "کار در روز تعطیل، بیرون از تراز",
        IssueKind::PendingRequest => "درخواست در انتظار تأیید",
        IssueKind::RejectedRequest => "درخواست ردشده",
        IssueKind::RemoteNotEntered => "دورکاری در سامانه ثبت نشده",
        IssueKind::DuplicateLeave => "مرخصی در سامانه دو بار ثبت شده",
        IssueKind::Unknown => "مورد نامشخص",
    }
}

/// A remark on an arrival or departure time (the tray words it the same way).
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
    // With the weekday, so a date can be checked at a glance before it goes: `یکشنبه ۱۹ مهر`.
    let day = |date: domain::Date| {
        format!(
            "{} {}",
            weekday_name(date.weekday()),
            day_month(date.jalali())
        )
    };
    let dates = |date: domain::Date, until: Option<domain::Date>| match until {
        Some(u) if u != date => format!("از {} تا {}", day(date), day(u)),
        _ => day(date),
    };
    let punch = |kind: PunchKind| {
        if kind == PunchKind::In {
            "ورود"
        } else {
            "خروج"
        }
    };
    match r {
        RequestDto::ManualPunch { date, at, kind, .. } => {
            format!("{} دستی {} · ساعت {}", punch(*kind), day(*date), clock(*at))
        }
        RequestDto::HourlyLeave {
            date, start, end, ..
        } => format!(
            "مرخصی ساعتی {} · {} تا {}",
            day(*date),
            clock(*start),
            clock(*end)
        ),
        RequestDto::DailyLeave { date, until, .. } => {
            format!("مرخصی روزانه {}", dates(*date, *until))
        }
        RequestDto::SickLeave { date, until, .. } => {
            format!("مرخصی استعلاجی {}", dates(*date, *until))
        }
        RequestDto::WomenLeave { date, until, .. } => {
            format!("استعلاجی خانم‌ها {}", dates(*date, *until))
        }
        RequestDto::UnpaidLeave {
            date, until, sick, ..
        } => format!(
            "{} {}",
            if *sick {
                "مرخصی استعلاجی بدون حقوق"
            } else {
                "مرخصی بدون حقوق"
            },
            dates(*date, *until)
        ),
        RequestDto::OvertimePermit {
            date, start, end, ..
        } => format!(
            "مجوز اضافه‌کار {} · {} تا {}",
            day(*date),
            clock(*start),
            clock(*end)
        ),
        RequestDto::Mission {
            date, start, end, ..
        } => format!(
            "ماموریت دورکاری {} · {} تا {}",
            day(*date),
            clock(*start),
            clock(*end)
        ),
        RequestDto::WithdrawPunch { date, at, kind } => format!(
            "حذف درخواست {} دستی {} · ساعت {}",
            punch(*kind),
            day(*date),
            clock(*at)
        ),
        RequestDto::WithdrawLeave { id, date, until } => {
            let base = crate::format::fa(id.split('@').next().unwrap_or(id));
            match until {
                Some(u) if *u != *date => format!(
                    "حذف مرخصی برگه {} ({} تا {}، همه روزها)",
                    base,
                    day(*date),
                    day(*u)
                ),
                _ => format!("حذف مرخصی برگه {} (از {}، همه روزها)", base, day(*date)),
            }
        }
        RequestDto::WithdrawMission { date, start, end } => format!(
            "حذف ماموریت دورکاری {} · {} تا {}",
            day(*date),
            clock(*start),
            clock(*end)
        ),
        RequestDto::Edit { old, new } => {
            let before = match old {
                dto::WithdrawalDto::Punch { date, at, kind } => {
                    format!("{} دستی {} · ساعت {}", punch(*kind), day(*date), clock(*at))
                }
                dto::WithdrawalDto::Leave { id, date } => format!(
                    "مرخصی برگه {} (از {})",
                    crate::format::fa(id.split('@').next().unwrap_or(id)),
                    day(*date)
                ),
                dto::WithdrawalDto::Mission { date, start, end } => format!(
                    "ماموریت دورکاری {} · {} تا {}",
                    day(*date),
                    clock(*start),
                    clock(*end)
                ),
                dto::WithdrawalDto::Unknown => "درخواست قبلی".into(),
            };
            format!("ویرایش {before} ← {}", request_text(new))
        }
        RequestDto::Unknown => "درخواست نامشخص".into(),
    }
}

pub fn kind_text(k: DayKind) -> &'static str {
    match k {
        DayKind::Work => "حضوری",
        DayKind::Telework => "دورکاری",
        DayKind::Weekend => "تعطیل آخر هفته",
        DayKind::Holiday => "تعطیل رسمی",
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
