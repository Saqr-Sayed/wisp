//! Daily-limit evaluation ported from `App.vue#evaluateLimits` and
//! `WeekNav.vue#dayOverage`, plus the 10-minute notification throttle from `notify()`.
//!
//! Note: user-facing "exceeded" messages are built with gettext in the UI layer;
//! this module returns which limits are exceeded and by how much.

use std::collections::HashMap;

use super::format::event_duration;

/// Notification re-alert interval: 10 minutes (matches `notify()`).
pub const NOTIFY_THROTTLE_MS: i64 = 10 * 60 * 1000;

/// Minimal daily-log shape for limit math.
#[derive(Debug, Clone)]
pub struct DayLog {
    pub app_name: String,
    pub category: String,
    pub event_type: String,
    pub start_time: i64,
    pub duration: Option<i64>,
}

/// Seconds used today per `kind:target` key (system events excluded,
/// empty category counted as `other`, ongoing events resolved via `now_sec`).
fn usage_by_key(logs: &[DayLog], now_sec: i64) -> HashMap<String, i64> {
    let mut used: HashMap<String, i64> = HashMap::new();
    for l in logs {
        if l.event_type == "system" {
            continue;
        }
        let d = event_duration(l.start_time, l.duration, now_sec);
        let cat = if l.category.is_empty() { "other".to_string() } else { l.category.clone() };
        *used.entry(format!("category:{cat}")).or_default() += d;
        *used.entry(format!("app:{}", l.app_name)).or_default() += d;
    }
    used
}

/// Exceeded limits: `kind:target` → minutes used (float, as in `App.vue`).
/// `limits` entries are `(target, kind, daily_minutes)` (DBus order).
pub fn evaluate_limits(
    logs: &[DayLog],
    limits: &[(String, String, i64)],
    now_sec: i64,
) -> HashMap<String, f64> {
    let used = usage_by_key(logs, now_sec);
    let mut over = HashMap::new();
    for (target, kind, minutes) in limits {
        let u = (*used.get(&format!("{kind}:{target}")).unwrap_or(&0) as f64) / 60.0;
        if u > *minutes as f64 {
            over.insert(format!("{kind}:{target}"), u);
        }
    }
    over
}

/// Whether a limit alert may re-fire: strictly more than 10 minutes
/// since the last notification for that key.
pub fn should_notify(last_ms: i64, now_ms: i64) -> bool {
    now_ms - last_ms > NOTIFY_THROTTLE_MS
}

/// Total seconds over today's limits, capped at the day's total
/// (port of `WeekNav.vue#dayOverage`).
pub fn day_overage(logs: &[DayLog], limits: &[(String, String, i64)], now_sec: i64) -> i64 {
    let day_total: i64 = logs
        .iter()
        .filter(|l| l.event_type != "system")
        .map(|l| event_duration(l.start_time, l.duration, now_sec))
        .sum();
    let mut over = 0i64;
    for (target, kind, minutes) in limits {
        let used: i64 = logs
            .iter()
            .filter(|l| {
                l.event_type != "system"
                    && (if kind == "app" {
                        l.app_name == *target
                    } else {
                        (if l.category.is_empty() { "other" } else { &l.category }) == target
                    })
            })
            .map(|l| event_duration(l.start_time, l.duration, now_sec))
            .sum();
        if used > minutes * 60 {
            over += used - minutes * 60;
        }
    }
    over.min(day_total)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn log(app: &str, cat: &str, secs: i64) -> DayLog {
        DayLog {
            app_name: app.into(),
            category: cat.into(),
            event_type: "app".into(),
            start_time: 1000,
            duration: Some(secs),
        }
    }

    #[test]
    fn exceeded_app_limit_detected() {
        let logs = vec![log("firefox", "تصفح", 7200)];
        let limits = vec![("firefox".to_string(), "app".to_string(), 60i64)];
        let over = evaluate_limits(&logs, &limits, 5000);
        assert!(over.contains_key("app:firefox"));
    }

    #[test]
    fn under_limit_not_flagged() {
        let logs = vec![log("firefox", "تصفح", 600)];
        let limits = vec![("firefox".to_string(), "app".to_string(), 60i64)];
        let over = evaluate_limits(&logs, &limits, 5000);
        assert!(!over.contains_key("app:firefox"));
    }

    #[test]
    fn system_events_ignored() {
        let mut l = log("firefox", "تصفح", 7200);
        l.event_type = "system".into();
        let limits = vec![("firefox".to_string(), "app".to_string(), 60i64)];
        let over = evaluate_limits(&[l], &limits, 5000);
        assert!(over.is_empty());
    }

    #[test]
    fn throttle_ten_minutes() {
        assert!(should_notify(0, 11 * 60 * 1000));
        assert!(!should_notify(0, 5 * 60 * 1000));
        assert!(!should_notify(1000, 1000 + 10 * 60 * 1000));
        assert!(should_notify(1000, 1000 + 10 * 60 * 1000 + 1));
    }

    #[test]
    fn overage_capped_by_day_total() {
        let logs = vec![log("firefox", "تصفح", 7200)];
        let limits = vec![("firefox".to_string(), "app".to_string(), 60i64)];
        assert_eq!(day_overage(&logs, &limits, 5000), 3600);
    }
}
