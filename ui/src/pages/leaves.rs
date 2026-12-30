//! What a request is made of, apart from any screen (`requests`): its kind, what is typed, the pending one it
//! stands in for, and the batch that goes to the confirm dialog.
//!
//! One still waiting can be withdrawn («حذف»), or edited: sending the edit changes the request in place where
//! the system does that, else files the new one and then withdraws the old. A form is prefilled from the query,
//! e.g. `/requests?kind=punch&date=1405/07/14&at=08:30&dir=in`; an edit adds `replace` (`Replace::param`).

use domain::{Date, Minutes};
use dto::{LeaveKind, PunchKind, RequestDto};
use text::requests as words;

use crate::fields::Choice;
use crate::format::{clock, jalali_path, latin, parse_jalali};
use crate::icons;
use crate::noted::parse_clock;

/// The requests a form makes, and for each the one it goes after (an edit's withdrawal), or what is missing.
pub type Made = Result<(Vec<RequestDto>, Vec<Option<usize>>), &'static str>;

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
    pub fn param(self) -> &'static str {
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

    pub fn whole_days(self) -> bool {
        matches!(
            self,
            Kind::Daily | Kind::Sick | Kind::Women | Kind::UnpaidSick | Kind::Unpaid
        )
    }

    /// A leave kind's name in the menus, in the words of the system it goes to: the new one
    /// tells paid sick leave from unpaid.
    pub fn label(self, es: bool) -> &'static str {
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
    pub fn hint(self) -> &'static str {
        match self {
            Kind::Sick => words::leave_hint::SICK_SHORT,
            Kind::Women => words::leave_hint::WOMEN_SHORT,
            Kind::UnpaidSick | Kind::Unpaid => words::leave_hint::UNPAID_SHORT,
            Kind::Mission => words::kind::MISSION_NOTE,
            _ => words::leave_hint::QUOTA,
        }
    }

    /// Its name on the form and in the lists: the whole-day kinds are one, «مرخصی روزانه», and the
    /// form asks which.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Punch => text::day::requests::PUNCH,
            Kind::Hourly => text::day::timeline::legend::HOURLY_LEAVE,
            Kind::Overtime => text::day::requests::OVERTIME,
            Kind::Mission => words::kind::MISSION,
            _ => words::kind::DAILY_LEAVE,
        }
    }

    /// Its icon, and the color of its tile.
    pub fn look(self) -> (&'static str, &'static str) {
        match self {
            Kind::Punch => (icons::SWAP, "presence"),
            Kind::Hourly => (icons::WAIT, "leave"),
            Kind::Overtime => (icons::OVERTIME, "approved"),
            Kind::Mission => (icons::HOME, "telework"),
            _ => (icons::LEAVE, "leave"),
        }
    }

    /// The drop-down's row for a leave kind.
    fn type_choice(self, es: bool) -> Choice {
        Choice::new(self.param(), self.label(es)).hint(self.hint())
    }
}

/// The connected system is the new one.
pub fn es(s: Option<&dto::StatusDto>) -> bool {
    s.is_some_and(|s| s.system == "es")
}

/// The leave kinds the connected system files (`StatusDto::leave_types`), in the menus' order;
/// the old system's four from an older core. The women's day only for whom it applies, or
/// `editing` one. The new system's empty list is its own answer (the account has no leave type
/// set up): nothing is offered then, never the old system's kinds (1405/09/09).
pub fn offered(s: Option<&dto::StatusDto>, editing: Option<Kind>) -> Vec<Kind> {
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
    #[cfg(test)]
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

    /// The batch an edit sends. Where the system edits in place (`can_modify`) and the request is
    /// a leave or a mission, one `RequestDto::Edit`. Else `new`, then the withdrawal, which waits
    /// for the first of them (`send::Batch::after`). `Err` when one of `new` is the old request
    /// itself.
    pub fn batch(&self, mut new: Vec<RequestDto>, can_modify: bool) -> Made {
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
#[derive(Debug, Clone, Default, PartialEq, Eq)]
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
pub fn prepared(
    kind: Kind,
    typed: &Typed,
    today: Date,
    now: Minutes,
    replace: Option<&Replace>,
    can_modify: bool,
) -> Made {
    let reqs = build(kind, typed, today, now)?;
    match replace {
        Some(r) => r.batch(reqs, can_modify),
        None => {
            let n = reqs.len();
            Ok((reqs, vec![None; n]))
        }
    }
}

/// What fills the form's fields: a link (`/requests?kind=punch&date=…`), or the calendar's day
/// panel, which makes its request right there (Settings → «آزمایشی»).
#[derive(Debug, Clone, Default, PartialEq)]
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

impl Prefill {
    /// `kind=punch&date=…&at=08:30&dir=in`, `kind=hourly&date=…&start=…&end=…`; `get` reads one value,
    /// empty when it isn't there.
    pub fn from_query(get: impl Fn(&str) -> String) -> Prefill {
        let out = get("dir") == "out";
        let at = get("at");
        Prefill {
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
            replace: None,
        }
    }

    /// The form filled in with the pending request it edits.
    pub fn of_edit(r: &Replace) -> Prefill {
        let hm = |m: Minutes| latin(&clock(m));
        let day = |d: Date| jalali_path(d.jalali());
        let whole = |kind, date: &Date, until: &Option<Date>| Prefill {
            kind: Some(kind),
            date: day(*date),
            until: until.map(day).unwrap_or_default(),
            ..Prefill::default()
        };
        let hours = |kind, date: &Date, start: &Minutes, end: &Minutes| Prefill {
            kind: Some(kind),
            date: day(*date),
            from: hm(*start),
            to: hm(*end),
            ..Prefill::default()
        };
        let p = match &r.was {
            RequestDto::ManualPunch { date, at, kind, .. } => {
                let (from, to) = match kind {
                    PunchKind::In => (hm(*at), String::new()),
                    PunchKind::Out => (String::new(), hm(*at)),
                };
                Prefill {
                    kind: Some(Kind::Punch),
                    date: day(*date),
                    from,
                    to,
                    ..Prefill::default()
                }
            }
            RequestDto::HourlyLeave {
                date, start, end, ..
            } => hours(Kind::Hourly, date, start, end),
            RequestDto::OvertimePermit {
                date, start, end, ..
            } => hours(Kind::Overtime, date, start, end),
            RequestDto::Mission {
                date, start, end, ..
            } => hours(Kind::Mission, date, start, end),
            RequestDto::DailyLeave { date, until, .. } => whole(Kind::Daily, date, until),
            RequestDto::SickLeave { date, until, .. } => whole(Kind::Sick, date, until),
            RequestDto::WomenLeave { date, until, .. } => whole(Kind::Women, date, until),
            _ => Prefill::default(),
        };
        Prefill {
            replace: Some(r.clone()),
            ..p
        }
    }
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

/// Whether every word of `query` (folded) is in `hay`.
pub(crate) fn matches(hay: &str, query: &str) -> bool {
    fold(query).split(' ').all(|w| hay.contains(w))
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
                "استعلاجی بانوان",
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
        assert_eq!(leave_menu(Some(&elmo))[3].label, "استعلاجی بانوان");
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

    /// An edit's batch files the new request first, then
    /// withdraws the old one only once the new one is in.
    #[test]
    fn an_edit_files_then_withdraws() {
        let r = Replace::punch(d(13), Minutes::hm(18, 0), PunchKind::Out);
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
