//! Display rules, kept pure so they are tested natively: Persian digits, `h:mm`, Jalali names,
//! and the sign flip. `rules` and the DTOs use positive = deficit; the UI shows a deficit as
//! negative (`−۳:۴۵`) and overtime as positive. This module is the only place that flips it.

use domain::{Date, DateRange, JalaliDate, Minutes, Weekday};
use text::common as words;

/// ASCII digits → Persian digits; everything else unchanged.
pub fn fa(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '0'..='9' => char::from_u32('۰' as u32 + (c as u32 - '0' as u32)).expect("digit"),
            c => c,
        })
        .collect()
}

/// Persian (and Arabic-Indic) digits → ASCII, for typed input; everything else unchanged.
pub fn latin(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '۰'..='۹' => char::from_u32(c as u32 - '۰' as u32 + '0' as u32).unwrap_or(c),
            '٠'..='٩' => char::from_u32(c as u32 - '٠' as u32 + '0' as u32).unwrap_or(c),
            c => c,
        })
        .collect()
}

/// A typed Jalali date, `1405/07/22` (Persian digits too) → the date.
pub fn parse_jalali(s: &str) -> Option<Date> {
    let s = latin(s.trim());
    let mut it = s.split('/').map(|x| x.trim().parse::<i32>());
    let (y, m, d) = (it.next()?.ok()?, it.next()?.ok()?, it.next()?.ok()?);
    if it.next().is_some() {
        return None;
    }
    Date::from_jalali(y, u8::try_from(m).ok()?, u8::try_from(d).ok()?)
}

pub fn num(n: impl std::fmt::Display) -> String {
    fa(&n.to_string())
}

/// The mean of clock times, rounded to the minute; `None` when there are none.
pub fn avg_time(times: &[Minutes]) -> Option<Minutes> {
    let n = i32::try_from(times.len()).ok().filter(|&n| n > 0)?;
    Some(Minutes(
        (times.iter().map(|t| t.0).sum::<i32>() + n / 2) / n,
    ))
}

/// A duration without sign: `۹:۰۰`, `۰:۰۵`, `۱۲۰:۳۰`.
pub fn span(m: Minutes) -> String {
    let a = m.0.unsigned_abs();
    fa(&format!("{}:{:02}", a / 60, a % 60))
}

/// A leave balance in days of `day` and the rest: `۱۴ روز و ۳:۱۵`, `۲۱ روز و ۵ ساعت`, `۲ روز`, `۰:۴۵`,
/// `−۰:۳۰` (overdrawn).
pub fn days_hours(m: Minutes, day: Minutes) -> String {
    let sign = if m < Minutes::ZERO { "−" } else { "" };
    let a = m.0.abs();
    let day = day.0.max(1);
    let (d, rest) = (a / day, Minutes(a % day));
    // Whole hours are said as such; `۵:۰۰` beside days reads as a clock.
    let hours = if rest.0 % 60 == 0 {
        words::duration::hours(num(rest.0 / 60))
    } else {
        span(rest)
    };
    let text = match (d, rest.0) {
        (0, _) => hours,
        (d, 0) => words::duration::days(num(d)),
        (d, _) => words::duration::DaysAnd {
            days: num(d),
            span: hours,
        }
        .to_string(),
    };
    format!("{sign}{text}")
}

/// A clock time: `۸:۲۰`, `۱۷:۰۰`. Past midnight wraps (a 25:10 exit shows `۱:۱۰`).
pub fn clock(m: Minutes) -> String {
    let t = m.0.rem_euclid(24 * 60);
    fa(&format!("{}:{:02}", t / 60, t % 60))
}

/// A balance as the user reads it: deficit negative, overtime positive, zero plain.
/// Uses U+2212 MINUS SIGN; wrap it in an LTR span.
pub fn balance(rules_result: Minutes) -> String {
    match rules_result.0.signum() {
        1 => format!("−{}", span(rules_result)),
        -1 => format!("+{}", span(rules_result)),
        _ => span(rules_result),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Deficit,
    Overtime,
    Even,
}

pub fn outcome(rules_result: Minutes) -> Outcome {
    match rules_result.0.signum() {
        1 => Outcome::Deficit,
        -1 => Outcome::Overtime,
        _ => Outcome::Even,
    }
}

/// `۲:۴۰ کسری`, `۱:۰۰ اضافه‌کار`, `بدون کسری`.
pub fn result_text(rules_result: Minutes) -> String {
    match outcome(rules_result) {
        Outcome::Deficit => words::result::deficit(span(rules_result)),
        Outcome::Overtime => words::result::overtime(span(rules_result)),
        Outcome::Even => words::result::EVEN.into(),
    }
}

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

pub fn month_name(m: u8) -> &'static str {
    MONTHS
        .get(usize::from(m).wrapping_sub(1))
        .copied()
        .unwrap_or(text::profile::card::NO_INITIAL)
}

pub fn weekday_name(w: Weekday) -> &'static str {
    match w {
        Weekday::Saturday => "شنبه",
        Weekday::Sunday => "یکشنبه",
        Weekday::Monday => "دوشنبه",
        Weekday::Tuesday => "سه‌شنبه",
        Weekday::Wednesday => "چهارشنبه",
        Weekday::Thursday => "پنجشنبه",
        Weekday::Friday => "جمعه",
    }
}

/// The Persian week starts on Saturday: Saturday = 0 … Friday = 6.
pub fn week_col(w: Weekday) -> usize {
    match w {
        Weekday::Saturday => 0,
        Weekday::Sunday => 1,
        Weekday::Monday => 2,
        Weekday::Tuesday => 3,
        Weekday::Wednesday => 4,
        Weekday::Thursday => 5,
        Weekday::Friday => 6,
    }
}

pub const WEEK_HEADER: [&str; 7] = [
    "شنبه",
    "یکشنبه",
    "دوشنبه",
    "سه‌شنبه",
    "چهارشنبه",
    "پنجشنبه",
    "جمعه",
];

/// `۱۹ مهر`.
pub fn day_month(j: JalaliDate) -> String {
    format!("{} {}", num(j.day), month_name(j.month))
}

/// `شنبه ۱۱ مهر`.
pub fn weekday_day(d: Date) -> String {
    format!("{} {}", weekday_name(d.weekday()), day_month(d.jalali()))
}

/// `مهر ۱۴۰۵`.
pub fn month_year(j: JalaliDate) -> String {
    format!("{} {}", month_name(j.month), num(j.year))
}

/// A month view's range is a Jalali month, not a period starting mid-month.
pub fn is_jalali_month(range: DateRange) -> bool {
    range.start.jalali().day == 1
}

/// `ماه` or `دوره`, for "the balance of this …".
pub fn period_word(range: DateRange) -> &'static str {
    if is_jalali_month(range) {
        words::period::WORD_MONTH
    } else {
        words::period::WORD_PERIOD
    }
}

/// `مهر ۱۴۰۵`, or `دوره مهر ۱۴۰۵` for a period that starts mid-month (`label` is the month it
/// ends in).
pub fn period_title(label: JalaliDate, range: DateRange) -> String {
    if is_jalali_month(range) {
        month_year(label)
    } else {
        words::period::title(month_year(label))
    }
}

/// `period_title` without its year, for the period today is in.
pub fn period_name(label: JalaliDate, range: DateRange) -> String {
    let month = month_name(label.month);
    if is_jalali_month(range) {
        month.into()
    } else {
        words::period::title(month)
    }
}

/// `۲۱ شهریور تا ۲۰ مهر`.
pub fn range_text(range: DateRange) -> String {
    words::date::Range {
        from: day_month(range.start.jalali()),
        until: day_month(range.end.jalali()),
    }
    .to_string()
}

/// `یکشنبه ۱۹ مهر ۱۴۰۵`.
pub fn long_date(j: JalaliDate, w: Weekday) -> String {
    format!("{} {} {}", weekday_name(w), day_month(j), num(j.year))
}

/// `۸ تیر ۱۳۸۱`.
pub fn full_date(j: JalaliDate) -> String {
    format!("{} {}", day_month(j), num(j.year))
}

/// How far the next birthday is: `امروز`, `فردا`, `۲۵ روز دیگر`, with the age it brings.
pub fn birthday_text(days: u32, turns: Option<u32>) -> String {
    let when = match days {
        0 => words::date::TODAY.to_string(),
        1 => words::date::TOMORROW.to_string(),
        d => words::date::in_days(num(d)),
    };
    match turns {
        Some(n) => words::date::Birthday {
            when: &when,
            age: num(n),
        }
        .to_string(),
        None => when,
    }
}

/// `1405/07/19`, for URLs (ASCII digits).
pub fn jalali_path(j: JalaliDate) -> String {
    format!("{}/{:02}/{:02}", j.year, j.month, j.day)
}

/// `همین الان`, `۲ دقیقه پیش`, `۳ ساعت پیش`, `۲ روز پیش`.
pub fn ago(seconds: i64) -> String {
    let s = seconds.max(0);
    if s < 60 {
        words::ago::NOW.into()
    } else if s < 3600 {
        words::ago::minutes(num(s / 60))
    } else if s < 86_400 {
        words::ago::hours(num(s / 3600))
    } else {
        words::ago::days(num(s / 86_400))
    }
}

/// A UTC offset in minutes as `+۳:۳۰` / `-۵:۰۰`.
pub fn utc_offset(m: i32) -> String {
    let sign = if m < 0 { "-" } else { "+" };
    fa(&format!("{sign}{}:{:02}", m.abs() / 60, m.abs() % 60))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hm(h: i32, m: i32) -> Minutes {
        Minutes::hm(h, m)
    }

    #[test]
    fn birthdays() {
        assert_eq!(
            full_date(JalaliDate {
                year: 1381,
                month: 4,
                day: 8
            }),
            "۸ تیر ۱۳۸۱"
        );
        assert_eq!(birthday_text(0, Some(24)), "امروز، ۲۴ سالگی");
        assert_eq!(birthday_text(1, None), "فردا");
        assert_eq!(birthday_text(250, Some(25)), "۲۵۰ روز دیگر، ۲۵ سالگی");
    }

    #[test]
    fn persian_digits() {
        assert_eq!(fa("1405/07/19 08:20"), "۱۴۰۵/۰۷/۱۹ ۰۸:۲۰");
        assert_eq!(fa("abc"), "abc");
        assert_eq!(latin("۱۴۰۵/۰۷/۱۹ ۰۸:۲۰"), "1405/07/19 08:20");
    }

    #[test]
    fn leave_balances_in_days() {
        let day = hm(9, 0);
        assert_eq!(days_hours(hm(129, 0), day), "۱۴ روز و ۳ ساعت");
        assert_eq!(days_hours(hm(18, 0), day), "۲ روز");
        assert_eq!(days_hours(hm(0, 45), day), "۰:۴۵");
        assert_eq!(days_hours(Minutes(-136), day), "−۲:۱۶");
    }

    #[test]
    fn typed_jalali_dates() {
        assert_eq!(parse_jalali(" ۱۴۰۵/۰۷/۲۲ "), Date::from_jalali(1405, 7, 22));
        assert_eq!(parse_jalali("1405/7/2"), Date::from_jalali(1405, 7, 2));
        for bad in ["", "1405/07", "1405/13/01", "1405/07/22/1", "۱۴۰۵-۰۷-۲۲"] {
            assert_eq!(parse_jalali(bad), None, "{bad}");
        }
    }

    #[test]
    fn spans_and_clock_times() {
        assert_eq!(span(hm(9, 0)), "۹:۰۰");
        assert_eq!(span(hm(0, 5)), "۰:۰۵");
        assert_eq!(span(hm(-3, -45)), "۳:۴۵");
        assert_eq!(span(hm(204, 57)), "۲۰۴:۵۷");
        assert_eq!(clock(hm(17, 20)), "۱۷:۲۰");
        assert_eq!(clock(hm(8, 0)), "۸:۰۰");
        assert_eq!(clock(hm(25, 10)), "۱:۱۰");
    }

    #[test]
    fn deficit_shows_negative_overtime_positive() {
        // rules: positive = deficit.
        assert_eq!(balance(hm(3, 45)), "−۳:۴۵");
        assert_eq!(balance(hm(-1, 0)), "+۱:۰۰");
        assert_eq!(balance(Minutes::ZERO), "۰:۰۰");
        assert_eq!(result_text(hm(2, 40)), "۲:۴۰ کسری");
        assert_eq!(result_text(hm(-1, 0)), "۱:۰۰ اضافه‌کار");
        assert_eq!(result_text(Minutes::ZERO), "بدون کسری");
    }

    #[test]
    fn jalali_names() {
        let j = JalaliDate {
            year: 1405,
            month: 7,
            day: 19,
        };
        assert_eq!(long_date(j, Weekday::Sunday), "یکشنبه ۱۹ مهر ۱۴۰۵");
        assert_eq!(month_year(j), "مهر ۱۴۰۵");
        assert_eq!(jalali_path(j), "1405/07/19");
        assert_eq!(month_name(1), "فروردین");
        assert_eq!(month_name(12), "اسفند");
        assert_eq!(month_name(13), "؟");
    }

    #[test]
    fn periods_are_named_by_the_month_they_end_in() {
        let label = JalaliDate {
            year: 1405,
            month: 7,
            day: 1,
        };
        let month = DateRange::jalali_month(1405, 7).unwrap();
        let pay = DateRange::period(1405, 7, 21).unwrap();
        assert_eq!(period_title(label, month), "مهر ۱۴۰۵");
        assert_eq!(period_title(label, pay), "دوره‌ی مهر ۱۴۰۵");
        assert_eq!(range_text(pay), "۲۱ شهریور تا ۲۰ مهر");
        assert_eq!((period_word(month), period_word(pay)), ("ماه", "دوره"));
    }

    #[test]
    fn week_starts_on_saturday() {
        assert_eq!(week_col(Weekday::Saturday), 0);
        assert_eq!(week_col(Weekday::Friday), 6);
        assert_eq!(WEEK_HEADER[week_col(Weekday::Tuesday)], "سه‌شنبه");
    }

    #[test]
    fn relative_times() {
        assert_eq!(ago(10), "همین الان");
        assert_eq!(ago(150), "۲ دقیقه پیش");
        assert_eq!(ago(3 * 3600 + 5), "۳ ساعت پیش");
        assert_eq!(ago(-5), "همین الان");
    }
}
