//! Schedule filters, mirroring `internal/filters` from the Go original —
//! including the exact validation order and error messages.

use chrono::{Duration, Local, NaiveDate};
use crate::weekdays;

#[derive(Debug, Clone, Default)]
pub struct ScheduleFilter {
    pub like_title: String,
    pub like_cabinet: String,
    pub like_teacher: String,
    pub from: NaiveDate,
    pub to: Option<NaiveDate>,
}

/// Strict `yyyy-mm-dd` parse — Go's `time.Parse(time.DateOnly, s)` requires
/// exactly 4-2-2 digits and a valid calendar date.
pub fn parse_date_only(s: &str) -> Result<NaiveDate, ()> {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return Err(());
    }
    let digits = |r: std::ops::Range<usize>| b[r].iter().all(|c| c.is_ascii_digit());
    if !digits(0..4) || !digits(5..7) || !digits(8..10) {
        return Err(());
    }
    NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| ())
}

fn validate_combinations(date: &str, week: &str, weekday: &str, day: &str) -> Result<(), &'static str> {
    if !date.is_empty() && (!week.is_empty() || !weekday.is_empty() || !day.is_empty()) {
        return Err("parameter 'date' cannot be combined with 'week', 'weekday' or 'day'");
    }
    if !day.is_empty() && (!week.is_empty() || !weekday.is_empty() || !date.is_empty()) {
        return Err("parameter 'day' cannot be combined with 'week', 'weekday' or 'date'");
    }
    Ok(())
}

pub fn new_schedule_filter(
    date: &str,
    week: &str,
    weekday: &str,
    day: &str,
    title: &str,
    teacher: &str,
    cabinet: &str,
) -> Result<ScheduleFilter, &'static str> {
    validate_combinations(date, week, weekday, day)?;

    let mut filter = ScheduleFilter {
        like_title: title.to_string(),
        like_cabinet: cabinet.to_string(),
        like_teacher: teacher.to_string(),
        from: Local::now().date_naive(),
        to: None,
    };

    if !date.is_empty() {
        let parsed = parse_date_only(date)
            .map_err(|_| "invalid date format (expected yyyy-mm-dd)")?;
        filter.from = parsed;
        return Ok(filter);
    }

    match day {
        "today" => return Ok(filter),
        "tomorrow" => {
            filter.from = Local::now().date_naive() + Duration::days(1);
            return Ok(filter);
        }
        "" => {}
        _ => return Err("invalid day (expected 'today' or 'tomorrow')"),
    }

    if weekday.is_empty() && week.is_empty() {
        return Err("no valid parameters provided");
    }

    let week_offset: i64 = match week {
        "previous" => -1,
        "current" | "" => 0,
        "next" => 1,
        _ => return Err("invalid week (expected previous, current, next)"),
    };

    if weekday.is_empty() {
        let (from, to) = weekdays::week_bounds(week_offset);
        filter.from = from;
        filter.to = Some(to);
        return Ok(filter);
    }

    let wday = weekdays::parse_weekday(weekday).ok_or("invalid weekday")?;
    filter.from = weekdays::get_date_by_weekday(wday, week_offset);
    Ok(filter)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_wrong_date_shapes() {
        assert!(parse_date_only("10-12-2026").is_err());
        assert!(parse_date_only("2026-2-30").is_err());
        assert!(parse_date_only("2026-02-30").is_err());
        assert!(parse_date_only("2026-12-10T00:00:00Z").is_err());
        assert!(parse_date_only("2026-12-1").is_err());
    }

    #[test]
    fn combination_errors_come_first() {
        let err = new_schedule_filter("2026-12-10", "current", "", "", "", "", "").unwrap_err();
        assert_eq!(err, "parameter 'date' cannot be combined with 'week', 'weekday' or 'day'");
        let err = new_schedule_filter("", "current", "Monday", "today", "", "", "").unwrap_err();
        assert_eq!(err, "parameter 'day' cannot be combined with 'week', 'weekday' or 'date'");
        let err = new_schedule_filter("", "", "", "", "", "", "").unwrap_err();
        assert_eq!(err, "no valid parameters provided");
        let err = new_schedule_filter("", "thisweek", "", "", "", "", "").unwrap_err();
        assert_eq!(err, "invalid week (expected previous, current, next)");
        let err = new_schedule_filter("", "next", "funday", "", "", "", "").unwrap_err();
        assert_eq!(err, "invalid weekday");
        let err = new_schedule_filter("", "", "", "yesterday", "", "", "").unwrap_err();
        assert_eq!(err, "invalid day (expected 'today' or 'tomorrow')");
    }
}
