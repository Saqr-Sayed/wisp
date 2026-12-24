//! Snapshot fetching, background worker and settings mutations.

use std::collections::HashMap;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use chrono::{Datelike, Local, TimeZone};
use rune::task;
use rune::AppHandle;
use rune_notify::Notification;
use tokio::sync::mpsc::{self, UnboundedSender};
use wisp_core::db::LogEntry;

use crate::dbus_client::{CategoryInfo, DataClient};
use crate::i18n::{self, Lang};
use crate::logic::dates;
use crate::logic::format::event_duration;
use crate::logic::limits::{evaluate_limits, should_notify, DayLog};
use crate::logic::overview::{
    compute_overview, ColumnData, ComputedOverview, OverviewPeriod,
};
use crate::{GroupBy, Period, State, View};

pub const REFRESH_INTERVAL_SECS: u64 = 5;

#[derive(Clone, Debug, PartialEq)]
pub struct QuerySpec {
    pub period: Period,
    pub selected_day: i64,
    pub week_offset: i64,
    pub group: GroupBy,
    pub query: String,
}

#[derive(Clone, Debug)]
pub struct TimelineRow {
    pub id: i64,
    pub event_type: String,
    pub app_name: String,
    pub friendly_name: String,
    pub window_title: String,
    pub site: String,
    pub site_friendly: String,
    pub category: String,
    pub series: String,
    pub episode: String,
    pub detail: String,
    pub start_time: i64,
    pub end_time: Option<i64>,
    pub duration: Option<i64>,
}

impl TimelineRow {
    pub fn from_entry(e: &LogEntry) -> Self {
        Self {
            id: e.id,
            event_type: e.event_type.clone(),
            app_name: e.app_name.clone(),
            friendly_name: e.friendly_name.clone(),
            window_title: e.window_title.clone(),
            site: e.site.clone(),
            site_friendly: e.site_friendly.clone(),
            category: e.category.clone(),
            series: e.series.clone(),
            episode: e.episode.clone(),
            detail: e.detail.clone(),
            start_time: e.start_time,
            end_time: e.end_time,
            duration: e.duration,
        }
    }

    pub fn is_system(&self) -> bool {
        self.event_type == "system"
    }

    pub fn app_label(&self) -> String {
        if self.friendly_name.is_empty() {
            self.app_name.clone()
        } else {
            self.friendly_name.clone()
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct BannerItem {
    pub kind: String,
    pub target: String,
    pub label: String,
    pub minutes: f64,
}

impl BannerItem {
    pub fn key(&self) -> String {
        format!("{}:{}", self.kind, self.target)
    }
}

/// Localized "limit exceeded" message shared by the banner and desktop notification.
pub fn banner_message(lang: Lang, b: &BannerItem) -> String {
    let target = if b.kind == "category" {
        i18n::category_label(lang, &b.target)
    } else {
        b.label.clone()
    };
    i18n::tf(
        lang,
        "app.banner.exceeded",
        &[("target", &target), ("minutes", &format!("{:.0}", b.minutes))],
    )
}

/// Limit alerts that are due, updating the per-key 10-minute throttle table.
pub fn due_limit_notifications(
    banners: &[BannerItem],
    lang: Lang,
    last_sent: &mut HashMap<String, i64>,
    now_ms: i64,
) -> Vec<(String, String)> {
    let mut due = Vec::new();
    for b in banners {
        let key = b.key();
        let last = last_sent.get(&key).copied().unwrap_or(0);
        if should_notify(last, now_ms) {
            last_sent.insert(key.clone(), now_ms);
            due.push((key, banner_message(lang, b)));
        }
    }
    due
}

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub now: i64,
    pub lang_setting: String,
    pub theme_setting: String,
    pub limits: Vec<(String, String, i64)>,
    pub overview: Option<ComputedOverview>,
    pub report: Vec<(String, i64)>,
    pub content: Vec<(String, String, String, i64)>,
    pub logs: Vec<TimelineRow>,
    pub search_results: Vec<TimelineRow>,
    pub ribbon: Vec<(String, i64)>,
    pub usage: HashMap<String, i64>,
    pub banners: Vec<BannerItem>,
    pub categories: Vec<CategoryInfo>,
    pub members: Vec<(i64, Vec<(String, String)>)>,
    pub known_apps: Vec<(String, String)>,
    pub known_sites: Vec<(String, String)>,
    pub ignored: Vec<(String, String)>,
    pub archived: Vec<(String, String)>,
    pub name_overrides: Vec<(String, String)>,
    pub site_overrides: Vec<(String, String)>,
    pub login_item_enabled: bool,
    pub login_item_supported: bool,
}

#[derive(Debug)]
pub enum WorkerMsg {
    Refresh(QuerySpec),
    Mutate(Command),
    Tick,
}

#[derive(Debug)]
pub enum Command {
    SetLang(String),
    SetTheme(String),
    AddCategory(String, String),
    RenameCategory(i64, String),
    RecolorCategory(i64, String),
    DeleteCategory(i64),
    AddMember(i64, String, String),
    DeleteMember(String, String),
    SetLimit(String, String, i64),
    RemoveLimit(String),
    RenameApp(String, String),
    RevertApp(String),
    RenameSite(String, String),
    RevertSite(String),
    Ignore(String, String),
    Restore(String, String),
    Archive(String, String),
    Unarchive(String, String),
    RenameSeries(String, String),
    SetLoginItem(bool),
}

impl Command {
    pub async fn apply(self, client: &DataClient) {
        match self {
            Command::SetLang(v) => client.set_setting("lang", &v).await,
            Command::SetTheme(v) => client.set_setting("theme", &v).await,
            Command::AddCategory(name, color) => {
                client.add_category(&name, &color).await;
            }
            Command::RenameCategory(id, name) => client.rename_category(id, &name).await,
            Command::RecolorCategory(id, color) => client.set_category_color(id, &color).await,
            Command::DeleteCategory(id) => {
                client.delete_category(id).await;
            }
            Command::AddMember(id, kind, target) => {
                client.add_category_member(id, &kind, &target).await;
            }
            Command::DeleteMember(kind, target) => {
                client.delete_category_member(&kind, &target).await;
            }
            Command::SetLimit(target, kind, minutes) => {
                client.set_limit(&target, &kind, minutes).await;
            }
            Command::RemoveLimit(target) => client.remove_limit(&target).await,
            Command::RenameApp(id, name) => client.set_name_override(&id, &name).await,
            Command::RevertApp(id) => client.remove_name_override(&id).await,
            Command::RenameSite(site, name) => client.set_site_override(&site, &name).await,
            Command::RevertSite(site) => client.remove_site_override(&site).await,
            Command::Ignore(kind, target) => client.ignore_target(&kind, &target).await,
            Command::Restore(kind, target) => client.unignore_target(&kind, &target).await,
            Command::Archive(kind, target) => client.archive_target(&kind, &target).await,
            Command::Unarchive(kind, target) => client.unarchive_target(&kind, &target).await,
            Command::RenameSeries(old, new) => client.rename_series(&old, &new).await,
            Command::SetLoginItem(enabled) => {
                let _ = rune::set_login_item(enabled);
            }
        }
    }
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn year_of(ts: i64) -> i32 {
    Local
        .timestamp_opt(ts, 0)
        .single()
        .map(|dt| dt.year())
        .unwrap_or(1970)
}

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
        .unwrap_or(1)
}

fn to_day_log(e: &LogEntry) -> DayLog {
    DayLog {
        app_name: e.app_name.clone(),
        category: e.category.clone(),
        event_type: e.event_type.clone(),
        start_time: e.start_time,
        duration: e.duration,
    }
}

/// Heavy range cache keyed by year / history range, kept inside the worker thread.
#[derive(Default)]
pub struct HeavyCache {
    year_key: i32,
    year: Vec<LogEntry>,
    hist_from: i64,
    hist_to: i64,
    hist: Vec<LogEntry>,
}

pub async fn fetch_snapshot(
    client: &DataClient,
    spec: &QuerySpec,
    cache: &mut HeavyCache,
) -> Snapshot {
    let now = now_secs();
    let today_mid = dates::start_of_day(now);
    let sel_mid = if spec.selected_day > 0 {
        spec.selected_day
    } else {
        today_mid
    };
    let days = dates::days_of_week(spec.week_offset);
    let (d_from, d_to) = dates::day_range(sel_mid);
    let cur = dates::days_of_week(0);
    let (w_from, _) = dates::day_range(cur[0]);
    let (_, w_to) = dates::day_range(cur[6]);
    let (m_from, m_to) = dates::month_range(sel_mid);
    let (nm_from, nm_to) = dates::month_range(now);
    let (y_from, y_to) = dates::year_range(sel_mid);
    let (h_from, _) = dates::day_range(dates::days_of_week(8)[0]);
    let (_, h_to) = dates::day_range(dates::days_of_week(1)[6]);
    let y_key = year_of(sel_mid);

    let need_year = cache.year_key != y_key || cache.year.is_empty();
    let need_hist = cache.hist_from != h_from || cache.hist_to != h_to || cache.hist.is_empty();
    let need_month = spec.period == Period::Month;
    let need_now_month = spec.period == Period::Week;

    let (limits, day, week) = tokio::join!(
        client.get_limits(),
        client.get_timeline(d_from, d_to),
        client.get_timeline(w_from, w_to),
    );

    let year_cached = if need_year { Vec::new() } else { cache.year.clone() };
    let hist_cached = if need_hist { Vec::new() } else { cache.hist.clone() };
    let (month, now_month, year_new, hist_new) = tokio::join!(
        async {
            if need_month {
                client.get_timeline(m_from, m_to).await
            } else {
                Vec::new()
            }
        },
        async {
            if need_now_month {
                client.get_timeline(nm_from, nm_to).await
            } else {
                Vec::new()
            }
        },
        async {
            if need_year {
                client.get_timeline(y_from, y_to).await
            } else {
                Vec::new()
            }
        },
        async {
            if need_hist {
                client.get_timeline(h_from, h_to).await
            } else {
                Vec::new()
            }
        },
    );
    let year = if need_year {
        cache.year_key = y_key;
        cache.year = year_new.clone();
        year_new
    } else {
        year_cached
    };
    let history = if need_hist {
        cache.hist_from = h_from;
        cache.hist_to = h_to;
        cache.hist = hist_new.clone();
        hist_new
    } else {
        hist_cached
    };

    let day_logs: Vec<DayLog> = day.iter().map(to_day_log).collect();
    let over = evaluate_limits(&day_logs, &limits, now);
    let mut banners: Vec<BannerItem> = over
        .into_iter()
        .filter_map(|(key, minutes)| {
            let (kind, target) = key.split_once(':')?;
            let label = if kind == "app" {
                day.iter()
                    .find(|e| e.app_name == target)
                    .map(|e| {
                        if e.friendly_name.is_empty() {
                            target.to_string()
                        } else {
                            e.friendly_name.clone()
                        }
                    })
                    .unwrap_or_else(|| target.to_string())
            } else {
                target.to_string()
            };
            Some(BannerItem {
                kind: kind.to_string(),
                target: target.to_string(),
                label,
                minutes,
            })
        })
        .collect();
    banners.sort_by(|a, b| a.key().cmp(&b.key()));

    let logic_period = match spec.period {
        Period::Day => OverviewPeriod::Day,
        Period::Week => OverviewPeriod::Week,
        Period::Month => OverviewPeriod::Month,
    };
    let as_day_logs = |v: &[LogEntry]| v.iter().map(to_day_log).collect::<Vec<_>>();
    let overview = compute_overview(
        logic_period,
        &days,
        sel_mid,
        today_mid,
        &as_day_logs(&day),
        &as_day_logs(&week),
        &as_day_logs(&year),
        &as_day_logs(&now_month),
        &as_day_logs(&history),
        &as_day_logs(&week),
        &limits,
        now,
    );

    let (a_from, a_to) = match spec.period {
        Period::Day => (d_from, d_to),
        Period::Week => (w_from, w_to),
        Period::Month => (m_from, m_to),
    };

    let (
        lang_setting,
        theme_setting,
        categories,
        known_apps,
        known_sites,
        ignored,
        archived,
        name_overrides,
        site_overrides,
    ) = tokio::join!(
        client.get_setting("lang"),
        client.get_setting("theme"),
        client.get_categories(),
        client.get_known_apps(),
        client.get_known_sites(),
        client.list_ignored(),
        client.list_archived(),
        client.get_name_overrides(),
        client.get_site_overrides(),
    );
    let mut members = Vec::with_capacity(categories.len());
    for c in &categories {
        members.push((c.id, client.get_category_members(c.id).await));
    }

    let (report, content) = match spec.group {
        GroupBy::Series => (Vec::new(), client.get_content(a_from, a_to).await),
        _ => (
            client.get_report(a_from, a_to, spec.group.id()).await,
            Vec::new(),
        ),
    };

    let search_results = match spec.query.trim() {
        "" => Vec::new(),
        q => client
            .search(q)
            .await
            .iter()
            .map(TimelineRow::from_entry)
            .collect(),
    };

    let period_entries: &[LogEntry] = match spec.period {
        Period::Day => &day,
        Period::Week => &week,
        Period::Month => &month,
    };
    let logs: Vec<TimelineRow> = period_entries.iter().map(TimelineRow::from_entry).collect();
    let mut ribbon_map: HashMap<String, i64> = HashMap::new();
    for e in period_entries {
        if e.event_type == "system" {
            continue;
        }
        let cat = if e.category.is_empty() {
            "other".to_string()
        } else {
            e.category.clone()
        };
        *ribbon_map.entry(cat).or_default() += event_duration(e.start_time, e.duration, now).max(0);
    }
    let mut ribbon: Vec<(String, i64)> = ribbon_map.into_iter().collect();
    ribbon.sort_by(|a, b| b.1.cmp(&a.1));

    let mut usage: HashMap<String, i64> = HashMap::new();
    for e in &day {
        if e.event_type == "system" {
            continue;
        }
        let secs = event_duration(e.start_time, e.duration, now).max(0);
        let cat = if e.category.is_empty() {
            "other".to_string()
        } else {
            e.category.clone()
        };
        *usage.entry(format!("category:{cat}")).or_default() += secs;
        *usage.entry(format!("app:{}", e.app_name)).or_default() += secs;
        if !e.site.is_empty() {
            *usage.entry(format!("site:{}", e.site.to_lowercase())).or_default() += secs;
        }
    }

    Snapshot {
        now,
        lang_setting: if lang_setting.is_empty() { "auto".into() } else { lang_setting },
        theme_setting: if theme_setting.is_empty() { "system".into() } else { theme_setting },
        limits,
        overview: Some(overview),
        report: report.into_iter().map(|(k, s)| (k, s.max(0))).collect(),
        content: content.into_iter().map(|(b, s, n, secs)| (b, s, n, secs.max(0))).collect(),
        logs,
        search_results,
        ribbon,
        usage,
        banners,
        categories,
        members,
        known_apps,
        known_sites,
        ignored,
        archived,
        name_overrides,
        site_overrides,
        login_item_enabled: false,
        login_item_supported: false,
    }
}

pub fn spawn_worker(handle: AppHandle<State>, initial_spec: QuerySpec) -> UnboundedSender<WorkerMsg> {
    let (tx, mut rx) = mpsc::unbounded_channel::<WorkerMsg>();
    let worker_tx = tx.clone();
    task::spawn("wisp-data-worker", move || {
        let rt = match tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
        {
            Ok(rt) => rt,
            Err(_) => return,
        };
        rt.block_on(async move {
            let client = DataClient::connect().await;
            // Daemon window switches wake an immediate refresh; local DB mode polls every 5s.
            let signal_tx = tx.clone();
            let signal_client = DataClient::connect().await;
            if signal_client.is_live() {
                tokio::spawn(async move {
                    loop {
                        if signal_client.next_window_changed().await.is_none() {
                            break;
                        }
                        if signal_tx.send(WorkerMsg::Tick).is_err() {
                            break;
                        }
                    }
                });
            }

            let mut spec = Some(initial_spec);
            let mut cache = HeavyCache::default();
            let mut timer =
                tokio::time::interval(Duration::from_secs(REFRESH_INTERVAL_SECS));
            timer.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
            // The first interval tick is immediate; skip it so the initial fetch starts right away.
            timer.tick().await;

            let mut first = true;
            let mut notified_once = false;
            let mut last_notified: HashMap<String, i64> = HashMap::new();
            loop {
                if !first {
                    tokio::select! {
                        msg = rx.recv() => {
                            let Some(msg) = msg else { break };
                            apply_msg(&client, &mut spec, msg).await;
                            while let Ok(msg) = rx.try_recv() {
                                apply_msg(&client, &mut spec, msg).await;
                            }
                        }
                        _ = timer.tick() => {}
                    }
                }
                first = false;
                if let Some(current) = &spec {
                    let mut snap = fetch_snapshot(&client, current, &mut cache).await;
                    let login = rune::login_item_status();
                    snap.login_item_enabled = login.is_enabled();
                    snap.login_item_supported = login.is_supported();
                    let lang = i18n::resolve_lang(&snap.lang_setting);
                    // Match Tauri: the initial load is quiet; alerts fire on later refreshes.
                    let due = if notified_once {
                        due_limit_notifications(&snap.banners, lang, &mut last_notified, now_millis())
                    } else {
                        Vec::new()
                    };
                    notified_once = true;
                    handle.update(move |s, tx| {
                        s.apply_snapshot(snap);
                        tx.instant();
                    });
                    for (key, body) in due {
                        let notification = Notification::new(format!("limit:{key}"), "Wisp")
                            .body(body)
                            .group("limits")
                            .sound(true);
                        rune_notify::post(&notification);
                    }
                }
            }
        });
    })
    .ok();
    worker_tx
}

async fn apply_msg(client: &DataClient, spec: &mut Option<QuerySpec>, msg: WorkerMsg) {
    match msg {
        WorkerMsg::Refresh(next) => *spec = Some(next),
        WorkerMsg::Mutate(cmd) => cmd.apply(client).await,
        WorkerMsg::Tick => {}
    }
}

// ── Demo snapshot for headless scenes/tests ──────────────────────────────

fn demo_entry(
    id: i64,
    event_type: &str,
    app_name: &str,
    friendly: &str,
    title: &str,
    site: &str,
    category: &str,
    series: &str,
    episode: &str,
    detail: &str,
    start_time: i64,
    duration: Option<i64>,
) -> TimelineRow {
    TimelineRow {
        id,
        event_type: event_type.into(),
        app_name: app_name.into(),
        friendly_name: friendly.into(),
        window_title: title.into(),
        site: site.into(),
        site_friendly: if site.is_empty() { String::new() } else { site.into() },
        category: category.into(),
        series: series.into(),
        episode: episode.into(),
        detail: detail.into(),
        start_time,
        end_time: duration.map(|d| start_time + d),
        duration,
    }
}

/// Deterministic populated snapshot used by `--scene` snapshots and tests.
pub fn demo_snapshot(lang_en: bool, view: View, period: Period, group: GroupBy) -> Snapshot {
    let now = now_secs();
    let today = dates::start_of_day(now);
    let now_dow = dates::dow(now) as usize;
    let days = dates::days_of_week(0);
    let sel_mid = today;

    let columns: Vec<ColumnData> = match period {
        Period::Day => {
            let base = [
                (1.2 * 3600.0) as i64,
                (2.5 * 3600.0) as i64,
                (0.8 * 3600.0) as i64,
                (3.4 * 3600.0) as i64,
                (1.7 * 3600.0) as i64,
                (2.2 * 3600.0) as i64,
                (0.9 * 3600.0) as i64,
            ];
            (0..7)
                .map(|i| {
                    let mid = days[i];
                    let total = base[i];
                    ColumnData {
                        key: format!("d{mid}"),
                        label: String::new(),
                        sub: day_num(mid).to_string(),
                        title: String::new(),
                        total_secs: total,
                        over_secs: if i == now_dow { 1200 } else { 0 },
                        is_today: i == now_dow,
                        is_selected: i == now_dow,
                    }
                })
                .collect()
        }
        Period::Week => (0..8)
            .map(|i| {
                let offset = 7 - i;
                let wk = dates::days_of_week(offset as i64);
                ColumnData {
                    key: format!("w{offset}"),
                    label: format!("{}/{}", day_num(wk[0]), month_num(wk[0])),
                    sub: format!("{}/{}", day_num(wk[6]), month_num(wk[6])),
                    title: String::new(),
                    total_secs: ((1.0 + (i as f64) * 0.31) * 3600.0 * 5.0) as i64,
                    over_secs: 0,
                    is_today: offset == 0,
                    is_selected: offset == 0,
                }
            })
            .collect(),
        Period::Month => {
            let cur_m = month_num(now);
            (0..12)
                .map(|m| {
                    ColumnData {
                        key: format!("m{m}"),
                        label: String::new(),
                        sub: String::new(),
                        title: String::new(),
                        total_secs: ((2.0 + ((m * 7) % 9) as f64 * 0.55) * 3600.0 * 4.0) as i64,
                        over_secs: 0,
                        is_today: (m + 1) as u32 == cur_m,
                        is_selected: (m + 1) as u32 == cur_m,
                    }
                })
                .collect()
        }
    };

    let overview = ComputedOverview {
        range_label: String::new(),
        card1_label: String::new(),
        card1_total: 105 * 60,
        card1_avg: 78 * 60,
        card1_avg_label: String::new(),
        card2_label: String::new(),
        card2_total: 12 * 3600 + 40 * 60,
        card2_avg: 9 * 3600 + 20 * 60,
        card2_avg_label: String::new(),
        columns,
        avg_line_secs: if period == Period::Month { 9 * 3600 } else { (1.6 * 3600.0) as i64 },
    };

    let mut logs = Vec::new();
    let duration_entries: &[(&str, &str, &str, &str, &str, &str, &str, &str, &str, i64, i64)] = &[
        ("app", "firefox", "Firefox", "Rust async book", "doc.rust-lang.org", "reading", "Rust Book", "Chapter 12", "", 0, 2700),
        ("app", "code", "VS Code", "wisp-rune/src/ui.rs", "", "productivity", "", "", "", 2700, 3600),
        ("site", "youtube", "YouTube", "Rust GPU UI renderer", "youtube.com", "media", "Rune Devlogs", "S02E03", "", 6300, 2100),
        ("app", "spotify", "Spotify", "Focus mix", "", "media", "Focus", "Track 04", "", 8400, 1500),
        ("site", "youtube", "YouTube", "Arabic tech news", "youtube.com", "entertainment", "Tech Daily", "الحلقة 26", "", 9900, 900),
        ("app", "steam", "Steam", "Rocket League", "", "games", "", "", "", 10800, 1800),
        ("app", "firefox", "Firefox", "Wisp dashboard - GitHub", "github.com", "browsing", "", "", "", 12600, 1200),
        ("app", "obsidian", "Obsidian", "Weekly review notes", "", "reading", "", "", "", 13800, 1800),
        ("system", "", "", "", "", "", "", "", "boot", 0, 0),
    ];
    for (idx, &(etype, app, friendly, title, site, cat, series, episode, _detail, offset, dur)) in
        duration_entries.iter().enumerate()
    {
        let start = today + offset;
        let mut row = demo_entry(
            idx as i64 + 1,
            etype,
            app,
            friendly,
            title,
            site,
            cat,
            series,
            episode,
            "boot",
            start,
            if etype == "system" { None } else { Some(dur) },
        );
        if etype == "system" {
            row.detail = "boot".into();
        }
        logs.push(row);
    }

    let content = vec![
        ("reading".to_string(), "Rust Book".to_string(), "Chapter 12".into(), 2700),
        ("reading".to_string(), "Rust Book".to_string(), "Chapter 13".into(), 1500),
        ("reading".to_string(), "Design Notes".to_string(), "".into(), 1800),
        ("watching".to_string(), "Rune Devlogs".to_string(), "S02E03".into(), 2100),
        ("watching".to_string(), "Rune Devlogs".to_string(), "S02E04".into(), 1200),
        ("watching".to_string(), "Tech Daily".to_string(), "الحلقة 26".into(), 900),
        ("listening".to_string(), "Focus".to_string(), "Track 04".into(), 1500),
    ];

    let report = match group {
        GroupBy::Category => vec![
            ("media".into(), 6500),
            ("productivity".into(), 4200),
            ("reading".into(), 3300),
            ("browsing".into(), 2600),
            ("games".into(), 1800),
            ("entertainment".into(), 900),
        ],
        GroupBy::App => vec![
            ("firefox".into(), 7300),
            ("code".into(), 4200),
            ("youtube".into(), 3000),
            ("obsidian".into(), 1800),
            ("steam".into(), 1800),
            ("spotify".into(), 1500),
        ],
        GroupBy::Site => vec![
            ("youtube.com".into(), 4200),
            ("github.com".into(), 1900),
            ("doc.rust-lang.org".into(), 2700),
        ],
        GroupBy::Series => Vec::new(),
    };

    let categories = vec![
        CategoryInfo { id: 1, name: "media".into(), color: "#e94560".into(), is_builtin: 1, is_deletable: 0, sort: 1 },
        CategoryInfo { id: 2, name: "reading".into(), color: "#16a34a".into(), is_builtin: 1, is_deletable: 0, sort: 2 },
        CategoryInfo { id: 3, name: "games".into(), color: "#9333ea".into(), is_builtin: 1, is_deletable: 0, sort: 3 },
        CategoryInfo { id: 4, name: "entertainment".into(), color: "#f59e0b".into(), is_builtin: 1, is_deletable: 0, sort: 4 },
        CategoryInfo { id: 5, name: "productivity".into(), color: "#2563eb".into(), is_builtin: 1, is_deletable: 0, sort: 5 },
        CategoryInfo { id: 6, name: "browsing".into(), color: "#64748b".into(), is_builtin: 1, is_deletable: 0, sort: 6 },
        CategoryInfo { id: 7, name: "other".into(), color: "#8a7f6e".into(), is_builtin: 1, is_deletable: 0, sort: 7 },
        CategoryInfo { id: 8, name: if lang_en { "Coding" } else { "برمجة" }.into(), color: "#8b5cf6".into(), is_builtin: 0, is_deletable: 1, sort: 8 },
    ];
    let members = vec![
        (8, vec![("app".into(), "code".into()), ("site".into(), "github.com".into())]),
        (1, vec![("site".into(), "youtube.com".into()), ("app".into(), "spotify".into())]),
    ];

    let mut ribbon_map: HashMap<String, i64> = HashMap::new();
    for l in &logs {
        if l.is_system() {
            continue;
        }
        let cat = if l.category.is_empty() { "other".to_string() } else { l.category.clone() };
        *ribbon_map.entry(cat).or_default() += l.duration.unwrap_or(0);
    }
    let mut ribbon: Vec<(String, i64)> = ribbon_map.into_iter().collect();
    ribbon.sort_by(|a, b| b.1.cmp(&a.1));

    let mut usage: HashMap<String, i64> = HashMap::new();
    for l in &logs {
        if l.is_system() {
            continue;
        }
        let secs = event_duration(l.start_time, l.duration, now).max(0);
        let cat = if l.category.is_empty() { "other".to_string() } else { l.category.clone() };
        *usage.entry(format!("category:{cat}")).or_default() += secs;
        *usage.entry(format!("app:{}", l.app_name)).or_default() += secs;
        if !l.site.is_empty() {
            *usage.entry(format!("site:{}", l.site.to_lowercase())).or_default() += secs;
        }
    }

    let _ = (view, sel_mid);

    Snapshot {
        now,
        lang_setting: if lang_en { "en".into() } else { "ar".into() },
        theme_setting: "system".into(),
        limits: vec![
            ("youtube.com".into(), "site".into(), 45),
            ("media".into(), "category".into(), 120),
        ],
        overview: Some(overview),
        report,
        content,
        logs,
        search_results: Vec::new(),
        ribbon,
        usage,
        banners: vec![BannerItem {
            kind: "site".into(),
            target: "youtube.com".into(),
            label: "YouTube".into(),
            minutes: 75.0,
        }],
        categories,
        members,
        known_apps: vec![
            ("code".into(), "VS Code".into()),
            ("firefox".into(), "Firefox".into()),
            ("obsidian".into(), "Obsidian".into()),
            ("spotify".into(), "Spotify".into()),
            ("steam".into(), "Steam".into()),
        ],
        known_sites: vec![
            ("github.com".into(), "GitHub".into()),
            ("youtube.com".into(), "YouTube".into()),
            ("doc.rust-lang.org".into(), "Rust Docs".into()),
        ],
        ignored: vec![("site".into(), "intranet.local".into())],
        archived: vec![("app".into(), "slack".into())],
        name_overrides: vec![("code".into(), "VS Code".into())],
        site_overrides: vec![("github.com".into(), "GitHub".into())],
        login_item_enabled: false,
        login_item_supported: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use wisp_core::db::Db;

    #[tokio::test]
    async fn language_setting_round_trips_and_populates_snapshot() {
        let path = std::env::temp_dir().join(format!("wisp-rune-lang-{}.db", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let client = DataClient::local(Arc::new(Db::open(&path)));

        Command::SetLang("en".into()).apply(&client).await;
        assert_eq!(client.get_setting("lang").await, "en");

        let spec = QuerySpec {
            period: Period::Day,
            selected_day: 0,
            week_offset: 0,
            group: GroupBy::Category,
            query: String::new(),
        };
        let snap = fetch_snapshot(&client, &spec, &mut HeavyCache::default()).await;
        assert_eq!(snap.lang_setting, "en");
    }

    #[test]
    fn limit_notifications_are_localized_and_throttled() {
        let banners = vec![BannerItem {
            kind: "site".into(),
            target: "youtube.com".into(),
            label: "YouTube".into(),
            minutes: 75.0,
        }];
        let mut last = HashMap::new();
        let now = 1_000_000i64;
        let first = due_limit_notifications(&banners, Lang::En, &mut last, now);
        assert_eq!(first.len(), 1);
        assert!(first[0].1.contains("YouTube"));
        assert!(first[0].1.contains("75"));
        assert!(due_limit_notifications(&banners, Lang::En, &mut last, now + 5 * 60_000).is_empty());
        assert!(due_limit_notifications(&banners, Lang::En, &mut last, now + 10 * 60_000).is_empty());
        assert_eq!(
            due_limit_notifications(&banners, Lang::En, &mut last, now + 10 * 60_000 + 1).len(),
            1
        );

        let category = vec![BannerItem {
            kind: "category".into(),
            target: "media".into(),
            label: "media".into(),
            minutes: 120.0,
        }];
        let mut last_ar = HashMap::new();
        let msg = due_limit_notifications(&category, Lang::Ar, &mut last_ar, now);
        assert_eq!(msg.len(), 1);
        assert!(msg[0].1.contains("وسائط"));
        assert!(msg[0].1.contains("120"));
    }
}
