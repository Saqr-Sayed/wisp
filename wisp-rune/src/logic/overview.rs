//! Overview aggregates ported verbatim from `wisp-ui/src/lib/overview.ts`
//! plus the `WeekNav.vue` computeds (`columns`, `card1`/`card2`, averages,
//! `rangeLabel`) that turn fetched logs into dashboard data.
//!
//! All timestamps are Unix **seconds** (the TS side mixes ms; the GTK port
//! normalises to seconds at the boundary — see `week_start`).

use std::collections::HashSet;

use chrono::{Datelike, Local, NaiveDate, TimeZone};

use super::dates::{day_range, dow, dow_of_date, midnight_ts, month_range};
use super::format::event_duration;
use super::limits::{day_overage, DayLog};

/// Minimal log shape for aggregation (mirrors the `LogEntry` fields used by overview.ts).
#[derive(Debug, Clone)]
pub struct MiniLog {
    pub start_time: i64,
    pub duration: Option<i64>,
    pub event_type: String,
}

/// Local Saturday-midnight (Unix seconds) of the week containing `ts`.
/// (overview.ts returns ms; seconds are used throughout the GTK port.)
pub fn week_start(ts: i64) -> i64 {
    let date = Local
        .timestamp_opt(ts, 0)
        .single()
        .map(|dt| dt.date_naive())
        .unwrap_or_else(|| NaiveDate::from_ymd_opt(1970, 1, 1).unwrap());
    midnight_ts(date - chrono::Duration::days(dow(ts) as i64))
}

/// Number of distinct weeks in the logs, capped at `cap`, minimum 1.
pub fn weeks_count(start_times: &[i64], cap: usize) -> usize {
    let weeks: HashSet<i64> = start_times.iter().map(|t| week_start(*t)).collect();
    weeks.len().min(cap).max(1)
}

/// Sum of durations of non-system logs on the same local day-of-week as `target`.
pub fn same_dow_sum(logs: &[MiniLog], target: NaiveDate) -> i64 {
    let wd = dow_of_date(target);
    logs.iter()
        .filter(|l| {
            l.event_type != "system"
                && Local
                    .timestamp_opt(l.start_time, 0)
                    .single()
                    .map(|dt| dow_of_date(dt.date_naive()) == wd)
                    .unwrap_or(false)
        })
        .map(|l| l.duration.unwrap_or(0))
        .sum()
}

/// Hour-axis ceiling: `ceil(max(max_day, avg_day))`, minimum 1.
pub fn hour_scale(max_day_hours: f64, avg_day_hours: f64) -> i64 {
    (max_day_hours.max(avg_day_hours).ceil() as i64).max(1)
}

/// Dashboard period (mirrors `WeekNav.vue`'s `period` prop).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverviewPeriod {
    Day,
    Week,
    Month,
}

/// One dashboard column in plain data form (mapped to `DayColumn` in app.rs).
#[derive(Debug, Clone, PartialEq)]
pub struct ColumnData {
    pub key: String,
    pub label: String,
    pub sub: String,
    pub title: String,
    pub total_secs: i64,
    pub over_secs: i64,
    pub is_today: bool,
    pub is_selected: bool,
}

/// `WeekNav.vue` computeds (`columns`, `card1`/`card2`, `avgLine`,
/// `rangeLabel`) in plain data form.
#[derive(Debug, Clone, PartialEq)]
pub struct ComputedOverview {
    pub range_label: String,
    pub card1_label: String,
    pub card1_total: i64,
    pub card1_avg: i64,
    pub card1_avg_label: String,
    pub card2_label: String,
    pub card2_total: i64,
    pub card2_avg: i64,
    pub card2_avg_label: String,
    pub columns: Vec<ColumnData>,
    pub avg_line_secs: i64,
}

/// Saturday-first Arabic weekday names, index = `dow` (0=Saturday).
const WEEKDAYS: [&str; 7] = [
    "السبت",
    "الأحد",
    "الاثنين",
    "الثلاثاء",
    "الأربعاء",
    "الخميس",
    "الجمعة",
];

fn day_num(ts: i64) -> u32 {
    Local
        .timestamp_opt(ts, 0)
        .single()
        .map(|dt| dt.day())
        .unwrap_or(0)
}

fn month_num(ts: i64) -> u32 {
    Local
        .timestamp_opt(ts, 0)
        .single()
        .map(|dt| dt.month())
        .unwrap_or(0)
}

fn year_of(ts: i64) -> i32 {
    Local
        .timestamp_opt(ts, 0)
        .single()
        .map(|dt| dt.year())
        .unwrap_or(1970)
}

/// Sum of non-system durations with `start_time` in `[from, to]`.
fn range_total(logs: &[DayLog], from: i64, to: i64, now_sec: i64) -> i64 {
    logs.iter()
        .filter(|l| {
            l.event_type != "system" && l.start_time >= from && l.start_time <= to
        })
        .map(|l| event_duration(l.start_time, l.duration, now_sec))
        .sum()
}

/// Day total from the year-wide logs (mirrors `dayTotal`, which filters
/// `yearLogs` by calendar day).
fn day_total_on(logs: &[DayLog], midnight: i64, now_sec: i64) -> i64 {
    range_total(logs, midnight, midnight + 86400 - 1, now_sec)
}

/// Day-scoped logs for overage math (mirrors `dayLogs(day)`).
fn logs_of_day<'a>(logs: &'a [DayLog], midnight: i64) -> Vec<DayLog> {
    logs.iter()
        .filter(|l| l.start_time >= midnight && l.start_time < midnight + 86400)
        .cloned()
        .collect()
}

/// Build the dashboard snapshot. Mirrors `WeekNav.vue`:
/// - day mode → 7 day columns (Sat→Fri) with per-day over-limit slices;
/// - week mode → last-8-weeks columns (oldest→current);
/// - month mode → 12 month columns of the selected year.
///
/// `days` are the 7 displayed midnights (Sat→Fri); `day_logs`/`week_logs`
/// are the selected-day / current-week fetches; `year_logs` the selected-year
/// fetch; `now_month_logs` the current-month fetch; `history_logs` +
/// `cur_week_logs` the 8-prior-weeks + current-week fetches backing averages.
#[allow(clippy::too_many_arguments)]
pub fn compute_overview(
    period: OverviewPeriod,
    days: &[i64],
    selected_midnight: i64,
    today_midnight: i64,
    day_logs: &[DayLog],
    week_logs: &[DayLog],
    year_logs: &[DayLog],
    now_month_logs: &[DayLog],
    history_logs: &[DayLog],
    cur_week_logs: &[DayLog],
    limits: &[(String, String, i64)],
    now_sec: i64,
) -> ComputedOverview {
    let day_total_of = |mid: i64| day_total_on(year_logs, mid, now_sec);
    let selected_total: i64 = day_logs
        .iter()
        .filter(|l| l.event_type != "system")
        .map(|l| event_duration(l.start_time, l.duration, now_sec))
        .sum();
    let week_total: i64 = week_logs
        .iter()
        .filter(|l| l.event_type != "system")
        .map(|l| event_duration(l.start_time, l.duration, now_sec))
        .sum();
    let year_total: i64 = year_logs
        .iter()
        .filter(|l| l.event_type != "system")
        .map(|l| event_duration(l.start_time, l.duration, now_sec))
        .sum();
    let (sel_m_from, sel_m_to) = month_range(selected_midnight);
    let sel_month_total = range_total(year_logs, sel_m_from, sel_m_to, now_sec);
    let now_month_total: i64 = now_month_logs
        .iter()
        .filter(|l| l.event_type != "system")
        .map(|l| event_duration(l.start_time, l.duration, now_sec))
        .sum();

    // Averages over history + current week (mirrors `avgWindow`).
    let avg_src: Vec<DayLog> = history_logs
        .iter()
        .chain(cur_week_logs.iter())
        .filter(|l| l.event_type != "system")
        .cloned()
        .collect();
    let starts: Vec<i64> = avg_src.iter().map(|l| l.start_time).collect();
    let divisor = weeks_count(&starts, 8).max(1) as i64;
    let avg_total: i64 = avg_src
        .iter()
        .map(|l| event_duration(l.start_time, l.duration, now_sec))
        .sum();
    let selected_date = Local
        .timestamp_opt(selected_midnight, 0)
        .single()
        .map(|dt| dt.date_naive())
        .unwrap_or_else(|| NaiveDate::from_ymd_opt(1970, 1, 1).unwrap());
    let mini: Vec<MiniLog> = avg_src
        .iter()
        .map(|l| MiniLog {
            start_time: l.start_time,
            duration: l.duration,
            event_type: l.event_type.clone(),
        })
        .collect();
    let avg_day_now = same_dow_sum(&mini, selected_date) / divisor;
    let avg_week = avg_total / divisor;
    let avg_month = year_total / 12;

    let is_current_week = days.first() == super::dates::days_of_week(0).first();
    let week_title = if is_current_week {
        "هذا الأسبوع".to_string()
    } else if let (Some(&a), Some(&b)) = (days.first(), days.last()) {
        format!("{}/{} – {}/{}", day_num(a), month_num(a), day_num(b), month_num(b))
    } else {
        "هذا الأسبوع".to_string()
    };

    match period {
        OverviewPeriod::Day => {
            let columns = days
                .iter()
                .map(|&mid| {
                    let total = day_total_of(mid);
                    let day_logs = logs_of_day(year_logs, mid);
                    let over = day_overage(&day_logs, limits, now_sec).min(total.max(0)).max(0);
                    let wd = WEEKDAYS[dow(mid) as usize % 7];
                    ColumnData {
                        key: format!("d{mid}"),
                        label: wd.to_string(),
                        sub: day_num(mid).to_string(),
                        title: format!("{wd} {}", day_num(mid)),
                        total_secs: total.max(0),
                        over_secs: over,
                        is_today: mid == today_midnight,
                        is_selected: mid == selected_midnight,
                    }
                })
                .collect::<Vec<_>>();
            ComputedOverview {
                range_label: week_title,
                card1_label: "اليوم".to_string(),
                card1_total: selected_total.max(0),
                card1_avg: avg_day_now.max(0),
                card1_avg_label: "متوسط اليوم".to_string(),
                card2_label: week_title_str(is_current_week, days),
                card2_total: week_total.max(0),
                card2_avg: avg_week.max(0),
                card2_avg_label: "متوسط الأسبوع".to_string(),
                columns,
                avg_line_secs: avg_day_now.max(0),
            }
        }
        OverviewPeriod::Week => {
            let src: Vec<DayLog> = history_logs
                .iter()
                .chain(cur_week_logs.iter())
                .cloned()
                .collect();
            let today = Local::now().date_naive();
            let columns = (0..8)
                .map(|i| {
                    let offset = 7 - i;
                    let wk = super::dates::days_of_week(offset as i64);
                    let from = day_range(wk[0]).0;
                    let to = day_range(wk[6]).1;
                    let total = range_total(&src, from, to, now_sec).max(0);
                    let in_range = |d: NaiveDate| {
                        wk.iter().any(|&m| {
                            Local
                                .timestamp_opt(m, 0)
                                .single()
                                .map(|dt| dt.date_naive() == d)
                                .unwrap_or(false)
                        })
                    };
                    ColumnData {
                        key: format!("w{offset}"),
                        label: format!("{}/{}", day_num(wk[0]), month_num(wk[0])),
                        sub: format!("{}/{}", day_num(wk[6]), month_num(wk[6])),
                        title: if offset == 0 {
                            "هذا الأسبوع".to_string()
                        } else {
                            format!(
                                "{}/{} – {}/{}",
                                day_num(wk[0]),
                                month_num(wk[0]),
                                day_num(wk[6]),
                                month_num(wk[6])
                            )
                        },
                        total_secs: total,
                        over_secs: 0,
                        is_today: in_range(today),
                        is_selected: in_range(selected_date),
                    }
                })
                .collect();
            ComputedOverview {
                range_label: "آخر 8 أسابيع".to_string(),
                card1_label: week_title,
                card1_total: week_total.max(0),
                card1_avg: avg_week.max(0),
                card1_avg_label: "متوسط الأسبوع".to_string(),
                card2_label: "هذا الشهر".to_string(),
                card2_total: now_month_total.max(0),
                card2_avg: avg_month.max(0),
                card2_avg_label: "متوسط الشهر".to_string(),
                columns,
                avg_line_secs: avg_week.max(0),
            }
        }
        OverviewPeriod::Month => {
            let y = year_of(selected_midnight);
            let now = Local::now().date_naive();
            let columns = (0..12)
                .map(|m| {
                    let first = NaiveDate::from_ymd_opt(y, m + 1, 1).unwrap();
                    let (from, to) = month_range(midnight_ts(first));
                    let total = range_total(year_logs, from, to, now_sec).max(0);
                    ColumnData {
                        key: format!("m{m}"),
                        label: format!("{}/{y}", m + 1),
                        sub: String::new(),
                        title: format!("{}/{y}", m + 1),
                        total_secs: total,
                        over_secs: 0,
                        is_today: now.year() == y && now.month() == m + 1,
                        is_selected: year_of(selected_midnight) == y
                            && month_num(selected_midnight) == m + 1,
                    }
                })
                .collect();
            ComputedOverview {
                range_label: y.to_string(),
                card1_label: "هذا الشهر".to_string(),
                card1_total: sel_month_total.max(0),
                card1_avg: avg_month.max(0),
                card1_avg_label: "متوسط الشهر".to_string(),
                card2_label: "هذه السنة".to_string(),
                card2_total: year_total.max(0),
                card2_avg: avg_month.max(0),
                card2_avg_label: "متوسط الشهر".to_string(),
                columns,
                avg_line_secs: avg_month.max(0),
            }
        }
    }
}

fn week_title_str(is_current: bool, days: &[i64]) -> String {
    if is_current {
        return "هذا الأسبوع".to_string();
    }
    match (days.first(), days.last()) {
        (Some(&a), Some(&b)) => format!(
            "{}/{} – {}/{}",
            day_num(a),
            month_num(a),
            day_num(b),
            month_num(b)
        ),
        _ => "هذا الأسبوع".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{Datelike, Local, TimeZone, Timelike};

    fn ts(y: i32, m: u32, d: u32, h: u32, min: u32) -> i64 {
        Local.with_ymd_and_hms(y, m, d, h, min, 0).unwrap().timestamp()
    }

    #[test]
    fn week_start_is_saturday_midnight() {
        let ws = week_start(ts(2026, 10, 9, 15, 0));
        let dt = Local.timestamp_opt(ws, 0).unwrap();
        assert_eq!(dt.weekday(), chrono::Weekday::Sat);
        assert_eq!((dt.hour(), dt.minute()), (0, 0));
    }

    #[test]
    fn weeks_count_empty_is_one() {
        assert_eq!(weeks_count(&[], 8), 1);
    }

    #[test]
    fn weeks_count_distinct_and_cap() {
        let a = ts(2026, 10, 9, 1, 0);
        let b = ts(2026, 10, 2, 1, 0);
        assert_eq!(weeks_count(&[a, b], 8), 2);
        let many: Vec<i64> = (0..20).map(|w| a - w * 7 * 86400).collect();
        assert_eq!(weeks_count(&many, 8), 8);
    }

    #[test]
    fn same_dow_sum_skips_system() {
        let sat = ts(2026, 10, 10, 10, 0);
        let logs = vec![
            MiniLog { start_time: sat, duration: Some(100), event_type: "app".into() },
            MiniLog { start_time: sat, duration: Some(50), event_type: "system".into() },
        ];
        let target = Local.timestamp_opt(sat, 0).unwrap().date_naive();
        assert_eq!(same_dow_sum(&logs, target), 100);
    }

    #[test]
    fn hour_scale_ceil_min_one() {
        assert_eq!(hour_scale(0.0, 0.0), 1);
        assert_eq!(hour_scale(2.3, 1.0), 3);
        assert_eq!(hour_scale(1.0, 2.7), 3);
    }

    fn day_log_at(start: i64, secs: i64) -> DayLog {
        DayLog {
            app_name: "firefox".into(),
            category: "browsing".into(),
            event_type: "app".into(),
            start_time: start,
            duration: Some(secs),
        }
    }

    #[test]
    fn compute_day_empty_logs_is_zero_with_seven_columns() {
        let days = super::super::dates::days_of_week(0);
        let sel = super::super::dates::start_of_day(ts(2026, 10, 9, 15, 0));
        let today = super::super::dates::start_of_day(ts(2026, 10, 9, 15, 0));
        let empty: Vec<DayLog> = vec![];
        let no_limits: Vec<(String, String, i64)> = vec![];
        let out = compute_overview(
            OverviewPeriod::Day,
            &days,
            sel,
            today,
            &empty,
            &empty,
            &empty,
            &empty,
            &empty,
            &empty,
            &no_limits,
            sel + 3600,
        );
        assert_eq!(out.columns.len(), 7);
        assert_eq!(out.card1_total, 0);
        assert_eq!(out.card2_total, 0);
        assert_eq!(out.avg_line_secs, 0);
    }

    #[test]
    fn compute_day_totals_selected_column_and_overage() {
        // Friday 2026-10-09 10:00 local, 2h of browsing.
        let at = ts(2026, 10, 9, 10, 0);
        let logs = vec![day_log_at(at, 7200)];
        // Displayed week built from the fixture itself (clock-independent).
        let sat = week_start(at);
        let days: Vec<i64> = (0..7).map(|i| sat + i * 86400).collect();
        let sel = super::super::dates::start_of_day(at);
        // now late enough that the stored duration is used as-is.
        let now = at + 7200;
        let limits = vec![("firefox".to_string(), "app".to_string(), 60i64)];
        let out = compute_overview(
            OverviewPeriod::Day,
            &days,
            sel,
            sel,
            &logs,
            &logs,
            &logs,
            &logs,
            &[],
            &logs,
            &limits,
            now,
        );
        // Card1 = selected day total; limit (60m) exceeded by 60m.
        assert_eq!(out.card1_total, 7200);
        assert_eq!(out.card1_avg, 7200);
        let col = out.columns.iter().find(|c| c.is_selected).unwrap();
        assert_eq!(col.total_secs, 7200);
        assert_eq!(col.over_secs, 3600);
        assert!(col.is_today);
    }

    #[test]
    fn compute_week_uses_selected_week_logs_for_card1() {
        let days = super::super::dates::days_of_week(1);
        let sel = days[0];
        let selected = vec![day_log_at(sel + 3600, 1800)];
        let current = vec![day_log_at(super::super::dates::start_of_day(sel + 7 * 86400) + 3600, 5400)];
        let empty: Vec<DayLog> = vec![];
        let no_limits: Vec<(String, String, i64)> = vec![];
        let out = compute_overview(
            OverviewPeriod::Week,
            &days,
            sel,
            sel + 7 * 86400,
            &empty,
            &selected,
            &empty,
            &empty,
            &empty,
            &current,
            &no_limits,
            sel + 7 * 86400,
        );
        assert_eq!(out.card1_total, 1800);
        assert_eq!(out.columns.len(), 8);
        assert!(out.columns.iter().any(|c| c.is_selected));
    }

    #[test]
    fn compute_week_has_eight_columns_and_month_has_twelve() {
        let days = super::super::dates::days_of_week(0);
        let sel = days[6];
        let empty: Vec<DayLog> = vec![];
        let no_limits: Vec<(String, String, i64)> = vec![];
        let week = compute_overview(
            OverviewPeriod::Week,
            &days,
            sel,
            sel,
            &empty,
            &empty,
            &empty,
            &empty,
            &empty,
            &empty,
            &no_limits,
            sel,
        );
        assert_eq!(week.columns.len(), 8);
        assert_eq!(week.range_label, "آخر 8 أسابيع");
        let month = compute_overview(
            OverviewPeriod::Month,
            &days,
            sel,
            sel,
            &empty,
            &empty,
            &empty,
            &empty,
            &empty,
            &empty,
            &no_limits,
            sel,
        );
        assert_eq!(month.columns.len(), 12);
        assert_eq!(month.range_label, year_of(sel).to_string());
    }
}
