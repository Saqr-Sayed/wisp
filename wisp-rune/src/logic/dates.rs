//! Date helpers ported verbatim from `wisp-ui/src/lib/dates.ts`.
//!
//! Saturday-first week (0=Saturday .. 6=Friday), local timezone.

use chrono::{Datelike, Local, NaiveDate, TimeZone};

/// Local-midnight Unix timestamp for a calendar date.
pub(crate) fn midnight_ts(date: NaiveDate) -> i64 {
    let naive = date.and_hms_opt(0, 0, 0).expect("midnight is always valid");
    naive
        .and_local_timezone(Local)
        .earliest()
        .map(|dt| dt.timestamp())
        .unwrap_or(0)
}

/// Calendar date (local) of a Unix timestamp.
fn date_of(ts: i64) -> NaiveDate {
    Local
        .timestamp_opt(ts, 0)
        .single()
        .map(|dt| dt.date_naive())
        .unwrap_or_else(|| NaiveDate::from_ymd_opt(1970, 1, 1).unwrap())
}

/// Day of week: 0=Saturday .. 6=Friday (local time).
/// Port of `dow`: `(getDay() + 1) % 7`.
pub fn dow(ts: i64) -> u32 {
    dow_of_date(date_of(ts))
}

pub(crate) fn dow_of_date(date: NaiveDate) -> u32 {
    (date.weekday().num_days_from_sunday() + 1) % 7
}

/// Start of the day containing `ts` (local midnight, Unix seconds).
pub fn start_of_day(ts: i64) -> i64 {
    midnight_ts(date_of(ts))
}

/// Fixed Saturday→Friday week: `offset=0` is the current week, 1 the previous, etc.
/// Returns 7 local-midnight Unix timestamps.
pub fn days_of_week(offset: i64) -> Vec<i64> {
    let today = Local::now().date_naive();
    let start = today - chrono::Duration::days(dow_of_date(today) as i64 + offset * 7);
    (0..7)
        .map(|i| midnight_ts(start + chrono::Duration::days(i)))
        .collect()
}

/// Day range in seconds: `[start of day, last second of day]`.
pub fn day_range(ts: i64) -> (i64, i64) {
    let s = start_of_day(ts);
    (s, s + 86400 - 1)
}

/// Month range in seconds: `[first second of month, last second of month]`.
pub fn month_range(ts: i64) -> (i64, i64) {
    let d = date_of(ts);
    let first = NaiveDate::from_ymd_opt(d.year(), d.month(), 1).unwrap();
    let next = if d.month() == 12 {
        NaiveDate::from_ymd_opt(d.year() + 1, 1, 1).unwrap()
    } else {
        NaiveDate::from_ymd_opt(d.year(), d.month() + 1, 1).unwrap()
    };
    (midnight_ts(first), midnight_ts(next) - 1)
}

/// Year range in seconds: `[first second of year, last second of year]`.
pub fn year_range(ts: i64) -> (i64, i64) {
    let d = date_of(ts);
    let first = NaiveDate::from_ymd_opt(d.year(), 1, 1).unwrap();
    let next = NaiveDate::from_ymd_opt(d.year() + 1, 1, 1).unwrap();
    (midnight_ts(first), midnight_ts(next) - 1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Datelike, Local, TimeZone, Timelike};

    fn ts(y: i32, m: u32, d: u32, h: u32, min: u32) -> i64 {
        Local.with_ymd_and_hms(y, m, d, h, min, 0).unwrap().timestamp()
    }

    #[test]
    fn dow_saturday_is_zero() {
        assert_eq!(dow(ts(2026, 10, 10, 12, 0)), 0);
    }

    #[test]
    fn dow_sunday_is_one_and_friday_is_six() {
        assert_eq!(dow(ts(2026, 10, 11, 12, 0)), 1);
        assert_eq!(dow(ts(2026, 10, 9, 12, 0)), 6);
    }

    #[test]
    fn days_of_week_sat_to_fri() {
        let days = days_of_week(0);
        assert_eq!(days.len(), 7);
        assert_eq!(dow(days[0]), 0);
        assert_eq!(dow(days[6]), 6);
        assert_eq!(days[6] - days[0], 6 * 86400);
    }

    #[test]
    fn day_range_covers_full_day() {
        let (s, e) = day_range(ts(2026, 10, 9, 15, 30));
        assert_eq!(e - s, 86400 - 1);
        let dt = Local.timestamp_opt(s, 0).unwrap();
        assert_eq!((dt.hour(), dt.minute(), dt.second()), (0, 0, 0));
        assert_eq!(dt.day(), 9);
    }

    #[test]
    fn month_range_first_to_last() {
        let (s, e) = month_range(ts(2026, 10, 15, 12, 0));
        let sd = Local.timestamp_opt(s, 0).unwrap();
        let ed = Local.timestamp_opt(e, 0).unwrap();
        assert_eq!((sd.day(), ed.day()), (1, 31));
    }

    #[test]
    fn year_range_full_year() {
        let (s, e) = year_range(ts(2026, 6, 1, 0, 0));
        let sd = Local.timestamp_opt(s, 0).unwrap();
        let ed = Local.timestamp_opt(e, 0).unwrap();
        assert_eq!((sd.month(), sd.day()), (1, 1));
        assert_eq!((ed.month(), ed.day()), (12, 31));
    }
}
