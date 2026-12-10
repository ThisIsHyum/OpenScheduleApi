//! Weekday helpers, mirroring `internal/weekdays` from the Go original.

use chrono::{Datelike, Duration, Local, NaiveDate, Weekday};

/// Case-insensitive weekday name lookup ("Sunday".."Saturday").
pub fn parse_weekday(s: &str) -> Option<Weekday> {
    match s.to_ascii_lowercase().as_str() {
        "sunday" => Some(Weekday::Sun),
        "monday" => Some(Weekday::Mon),
        "tuesday" => Some(Weekday::Tue),
        "wednesday" => Some(Weekday::Wed),
        "thursday" => Some(Weekday::Thu),
        "friday" => Some(Weekday::Fri),
        "saturday" => Some(Weekday::Sat),
        _ => None,
    }
}

/// Go `time.Weekday` numbering: Sunday = 0 .. Saturday = 6.
pub fn go_weekday(d: Weekday) -> i32 {
    d.num_days_from_sunday() as i32
}

/// Date of `weekday` inside the (Monday-first) week containing
/// now + offset*7 days. Mirrors `GetDateByWeekday`.
pub fn get_date_by_weekday(weekday: Weekday, offset: i64) -> NaiveDate {
    let now = Local::now().date_naive() + Duration::days(offset * 7);
    let mut current = go_weekday(now.weekday());
    if current == 0 {
        current = 7;
    }
    let mut target = go_weekday(weekday);
    if target == 0 {
        target = 7;
    }
    now + Duration::days((target - current).into())
}

/// Monday..Sunday bounds of the week containing now + offset*7 days.
/// Mirrors `WeekBounds` (the Go version truncates to midnight; only the
/// calendar dates are used by the SQL layer).
pub fn week_bounds(offset: i64) -> (NaiveDate, NaiveDate) {
    let ref_date = Local::now().date_naive() + Duration::days(offset * 7);
    let mut weekday = go_weekday(ref_date.weekday());
    if weekday == 0 {
        weekday = 7;
    }
    let days_from_monday = weekday - 1;
    let start = ref_date - Duration::days(days_from_monday.into());
    let end = start + Duration::days(6);
    (start, end)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_case_insensitive() {
        assert_eq!(parse_weekday("monday"), Some(Weekday::Mon));
        assert_eq!(parse_weekday("WednesDay"), Some(Weekday::Wed));
        assert_eq!(parse_weekday("WDay"), None);
    }
}
