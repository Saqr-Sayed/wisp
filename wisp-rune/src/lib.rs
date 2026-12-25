//! Wisp's native Rune frontend: rose palette, Arabic-first RTL, daemon data with
//! local SQLite fallback.

pub mod data;
pub mod dbus_client;
pub mod i18n;
pub mod logic;
pub mod theme;
mod ui;

use std::collections::{HashMap, HashSet};
use std::time::{SystemTime, UNIX_EPOCH};

use rune::{App, AppSpec, Image, ImageCache, KeyEvent, TextEdit, Tx, Waker};
use tokio::sync::mpsc::UnboundedSender;

use crate::data::{BannerItem, Command, QuerySpec, Snapshot, WorkerMsg};
use crate::dbus_client::CategoryInfo;
use crate::i18n::Lang;
use crate::logic::dates;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum View {
    #[default]
    Overview,
    Analysis,
    Timeline,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Period {
    #[default]
    Day,
    Week,
    Month,
}

impl Period {
    pub fn key(self) -> &'static str {
        match self {
            Period::Day => "day",
            Period::Week => "week",
            Period::Month => "month",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GroupBy {
    #[default]
    Category,
    App,
    Site,
    Series,
}

impl GroupBy {
    pub fn key(self) -> &'static str {
        match self {
            GroupBy::Category => "category",
            GroupBy::App => "app",
            GroupBy::Site => "site",
            GroupBy::Series => "series",
        }
    }

    pub fn id(self) -> &'static str {
        self.key()
    }

    pub fn tab_label_key(self) -> &'static str {
        match self {
            GroupBy::Category => "analysis.tab.category",
            GroupBy::App => "analysis.tab.app",
            GroupBy::Site => "analysis.tab.site",
            GroupBy::Series => "analysis.tab.content",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ListsTab {
    #[default]
    Apps,
    Sites,
}

pub const APP_ID: &str = "com.saqr.wisp";
pub const LOGO_SIZE: f32 = 46.0;

const LOGO_SVG: &[u8] = include_bytes!("../assets/logo.svg");

pub struct State {
    pub view: View,
    pub period: Period,
    pub selected_day: i64,
    pub week_offset: i64,
    pub group: GroupBy,
    pub searched: TextEdit,
    pub snapshot: Snapshot,
    pub loading: bool,
    pub lang_setting: String,
    pub theme_setting: String,
    pub expanded_id: Option<i64>,
    pub dismissed_banners: HashSet<String>,
    pub worker_tx: Option<UnboundedSender<WorkerMsg>>,
    pub logo_cache: Option<ImageCache>,
    pub logo_image: Option<Image>,
    // Settings form state.
    pub lists_tab: ListsTab,
    pub settings_search: TextEdit,
    pub add_cat_name: TextEdit,
    pub add_cat_color: TextEdit,
    pub cat_edits: HashMap<String, TextEdit>,
    pub member_edits: HashMap<String, TextEdit>,
    pub member_site: HashSet<String>,
    pub open_members: Option<i64>,
    pub row_edits: HashMap<String, TextEdit>,
    pub archived_open: bool,
    // Analysis content tree state.
    pub collapsed_series: HashSet<String>,
    pub editing_series: Option<String>,
    pub series_edit: TextEdit,
}

impl Default for State {
    fn default() -> Self {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        Self {
            view: View::Overview,
            period: Period::Day,
            selected_day: dates::start_of_day(now),
            week_offset: 0,
            group: GroupBy::Category,
            searched: TextEdit::default(),
            snapshot: Snapshot::default(),
            loading: true,
            lang_setting: "auto".into(),
            theme_setting: "system".into(),
            expanded_id: None,
            dismissed_banners: HashSet::new(),
            worker_tx: None,
            logo_cache: None,
            logo_image: None,
            lists_tab: ListsTab::Apps,
            settings_search: TextEdit::default(),
            add_cat_name: TextEdit::default(),
            add_cat_color: TextEdit::default(),
            cat_edits: HashMap::new(),
            member_edits: HashMap::new(),
            member_site: HashSet::new(),
            open_members: None,
            row_edits: HashMap::new(),
            archived_open: false,
            collapsed_series: HashSet::new(),
            editing_series: None,
            series_edit: TextEdit::default(),
        }
    }
}

impl State {
    pub fn lang(&self) -> Lang {
        i18n::resolve_lang(&self.lang_setting)
    }

    pub fn query_spec(&self) -> QuerySpec {
        QuerySpec {
            period: self.period,
            selected_day: self.selected_day,
            week_offset: self.week_offset,
            group: self.group,
            query: if self.view == View::Timeline { self.searched.text.clone() } else { String::new() },
            settings_open: self.view == View::Settings,
            analysis_open: self.view == View::Analysis,
        }
    }

    pub fn refresh(&self) {
        if let Some(tx) = &self.worker_tx {
            let _ = tx.send(WorkerMsg::Refresh(self.query_spec()));
        }
    }

    pub fn mutate(&self, cmd: Command) {
        if let Some(tx) = &self.worker_tx {
            let _ = tx.send(WorkerMsg::Mutate(cmd));
        }
    }

    /// Apply worker data; returns true only when the view must redraw.
    pub fn apply_snapshot(&mut self, snap: Snapshot) -> bool {
        let changed = self.loading || !self.snapshot.same_visible_data(&snap);
        self.lang_setting = snap.lang_setting.clone();
        self.theme_setting = snap.theme_setting.clone();
        self.snapshot = snap;
        self.loading = false;
        changed
    }

    pub fn active_banners(&self, lang: Lang) -> Vec<(String, BannerItem)> {
        self.snapshot
            .banners
            .iter()
            .filter(|b| !self.dismissed_banners.contains(&b.key()))
            .map(|b| {
                let label = data::banner_message(lang, b);
                (b.key(), BannerItem { label, ..b.clone() })
            })
            .collect()
    }

    pub fn set_login_item(&mut self, enabled: bool) {
        self.snapshot.login_item_enabled = enabled;
        self.mutate(Command::SetLoginItem(enabled));
    }

    pub fn toggle_settings(&mut self) {
        let next = if self.view == View::Settings {
            View::Overview
        } else {
            View::Settings
        };
        self.switch_view(next);
    }

    pub fn switch_view(&mut self, view: View) {
        if self.view == view {
            return;
        }
        let crossed_on_demand = matches!(self.view, View::Settings | View::Analysis)
            || matches!(view, View::Settings | View::Analysis);
        let crossed_active_search = (self.view == View::Timeline || view == View::Timeline)
            && !self.searched.text.trim().is_empty();
        self.view = view;
        if crossed_on_demand || crossed_active_search {
            self.refresh();
        }
    }

    pub fn select_period(&mut self, period: Period) {
        if self.period != period {
            self.period = period;
            if period == Period::Week {
                let dow = dates::dow(self.selected_day) as usize;
                if let Some(&day) = dates::days_of_week(self.week_offset).get(dow) {
                    self.selected_day = day;
                }
            }
            self.refresh();
        }
    }

    pub fn select_day(&mut self, index: usize) {
        if let Some(&mid) = dates::days_of_week(self.week_offset).get(index) {
            self.selected_day = mid;
            self.refresh();
        }
    }

    pub fn select_week(&mut self, offset: i64) {
        let offset = offset.clamp(0, 7);
        let dow = dates::dow(self.selected_day) as usize;
        let Some(&day) = dates::days_of_week(offset).get(dow) else {
            return;
        };
        if self.week_offset == offset && self.selected_day == day {
            return;
        }
        self.week_offset = offset;
        self.selected_day = day;
        self.refresh();
    }

    pub fn nav_prev(&mut self) {
        match self.period {
            Period::Week => {
                self.select_week(self.week_offset + 1);
                return;
            }
            Period::Day => self.week_offset += 1,
            Period::Month => {
                self.selected_day = dates::start_of_day(self.selected_day - 365 * 86400);
            }
        }
        self.refresh();
    }

    pub fn nav_next(&mut self) {
        match self.period {
            Period::Week => {
                self.select_week(self.week_offset - 1);
                return;
            }
            Period::Day => self.week_offset = (self.week_offset - 1).max(0),
            Period::Month => {
                self.selected_day = dates::start_of_day(self.selected_day + 365 * 86400);
            }
        }
        self.refresh();
    }

    pub fn set_group(&mut self, group: GroupBy) {
        if self.group != group {
            self.group = group;
            self.refresh();
        }
    }

    pub fn set_lang(&mut self, value: &str) {
        self.lang_setting = value.to_string();
        self.mutate(Command::SetLang(value.to_string()));
    }

    pub fn set_theme(&mut self, value: &str) {
        self.theme_setting = value.to_string();
        self.mutate(Command::SetTheme(value.to_string()));
    }

    pub fn dismiss_banners(&mut self) {
        for b in &self.snapshot.banners {
            self.dismissed_banners.insert(b.key());
        }
    }

    pub fn category_custom_color(&self, category: &str, dark: bool) -> rune::Color {
        let color = self
            .snapshot
            .categories
            .iter()
            .find(|c| c.name == category)
            .and_then(|c| match theme::builtin_key(&c.name) {
                Some(key) if theme::is_legacy_default(key, &c.color) => None,
                _ => Some(c.color.as_str()),
            });
        theme::category_color(category, dark, color)
    }
}

/// Small helpers exposed to the UI page module.
impl State {
    pub fn category_for_key(&self, key: &str) -> Option<&CategoryInfo> {
        self.snapshot.categories.iter().find(|c| c.name == key)
    }

    pub fn limit_for(&self, kind: &str, target: &str) -> Option<i64> {
        self.snapshot
            .limits
            .iter()
            .find(|(t, k, _)| t == target && k == kind)
            .map(|(_, _, m)| *m)
    }

    pub fn row_is_ignored(&self, kind: &str, target: &str) -> bool {
        let target_cmp = if kind == "site" {
            target.to_ascii_lowercase()
        } else {
            target.to_string()
        };
        self.snapshot.ignored.iter().any(|(k, t)| {
            k == kind && (if kind == "site" { t.to_ascii_lowercase() } else { t.clone() }) == target_cmp
        })
    }

    pub fn row_is_archived(&self, kind: &str, target: &str) -> bool {
        self.snapshot
            .archived
            .iter()
            .any(|(k, t)| k == kind && t.eq_ignore_ascii_case(target))
    }
}

fn now_secs() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn on_key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if ev.is_command(',') {
        s.toggle_settings();
        tx.instant();
        return true;
    }
    false
}

const FONTS: &[&[u8]] = &[
    include_bytes!("../assets/fonts/Cairo-Regular.ttf"),
    include_bytes!("../assets/fonts/Cairo-Medium.ttf"),
    include_bytes!("../assets/fonts/Cairo-Bold.ttf"),
    include_bytes!("../assets/fonts/Cairo-Black.ttf"),
];

fn seed_scene(s: &mut State, view: View, period: Period, group: GroupBy, en: bool, theme: &str) {
    let now = now_secs();
    s.view = view;
    s.period = period;
    s.group = group;
    s.selected_day = dates::start_of_day(now);
    s.week_offset = 0;
    s.searched = TextEdit::default();
    s.snapshot = data::demo_snapshot(en, view, period, group);
    s.lang_setting = if en { "en".into() } else { "ar".into() };
    s.theme_setting = theme.into();
    s.loading = false;
    s.expanded_id = None;
    s.dismissed_banners.clear();
    s.editing_series = None;
    s.archived_open = false;
}

fn scene_overview(s: &mut State) {
    seed_scene(s, View::Overview, Period::Day, GroupBy::Category, false, "dark");
}
fn scene_overview_week(s: &mut State) {
    seed_scene(s, View::Overview, Period::Week, GroupBy::Category, false, "dark");
}
fn scene_overview_month(s: &mut State) {
    seed_scene(s, View::Overview, Period::Month, GroupBy::Category, false, "dark");
}
fn scene_analysis(s: &mut State) {
    seed_scene(s, View::Analysis, Period::Day, GroupBy::Category, false, "dark");
}
fn scene_analysis_content(s: &mut State) {
    seed_scene(s, View::Analysis, Period::Day, GroupBy::Series, false, "dark");
}
fn scene_timeline(s: &mut State) {
    seed_scene(s, View::Timeline, Period::Day, GroupBy::Category, false, "dark");
}
fn scene_settings(s: &mut State) {
    seed_scene(s, View::Settings, Period::Day, GroupBy::Category, false, "dark");
}
fn scene_english(s: &mut State) {
    seed_scene(s, View::Overview, Period::Week, GroupBy::Category, true, "dark");
}
fn scene_dark(s: &mut State) {
    seed_scene(s, View::Overview, Period::Day, GroupBy::Category, false, "dark");
}
fn scene_light(s: &mut State) {
    seed_scene(s, View::Overview, Period::Day, GroupBy::Category, false, "light");
}

fn setup_logo(s: &mut State, waker: Waker) {
    let cache = ImageCache::new(waker);
    let image = cache.svg(LOGO_SVG, LOGO_SIZE, 3.0);
    let _ = image.wait();
    s.logo_image = Some(image);
    s.logo_cache = Some(cache);
}

pub fn app() -> App<State> {
    rune::set_app_id(APP_ID);
    let spec = AppSpec::<State> {
        scenes: &[
            ("overview", scene_overview),
            ("overview-week", scene_overview_week),
            ("overview-month", scene_overview_month),
            ("analysis", scene_analysis),
            ("analysis-content", scene_analysis_content),
            ("timeline", scene_timeline),
            ("settings", scene_settings),
            ("english", scene_english),
            ("dark", scene_dark),
            ("light", scene_light),
        ],
        min_size: Some((980.0, 680.0)),
        setup: Some(setup_logo),
        fonts: FONTS,
        families: ("Cairo", "ui-monospace"),
        on_key: Some(on_key),
        ..AppSpec::new("Wisp", (1400.0, 900.0), State::default, ui::view)
    };
    let app = App::new(spec).strict_keys(true);
    let handle = app.handle();
    app.init(move || {
        let mut state = State::default();
        let (lang, theme) = data::saved_preferences(&data::local_db_path());
        if let Some(lang) = lang {
            state.lang_setting = lang;
        }
        if let Some(theme) = theme {
            state.theme_setting = theme;
        }
        let tx = data::spawn_worker(handle.clone(), state.query_spec());
        state.worker_tx = Some(tx);
        state
    })
}

pub fn run_app() {
    rune::set_app_id(APP_ID);
    let _ = rune::set_app_icon(include_bytes!("../assets/icon.png").as_slice());
    let _ = rune_notify::register(&rune_notify::Identity::new(APP_ID, "Wisp"));
    let app = app();
    let handle = app.handle();
    rune_notify::on_click(move |click: rune_notify::Click| {
        if let Some(token) = click.activation_token() {
            handle.activate(token.to_string());
        } else {
            handle.open();
        }
    });
    app.run();
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    #[test]
    fn seeded_scene_has_data_and_banners() {
        let mut s = State::default();
        scene_overview(&mut s);
        assert_eq!(s.view, View::Overview);
        assert_eq!(s.lang(), Lang::Ar);
        assert!(s.snapshot.overview.is_some());
        assert!(!s.active_banners(Lang::Ar).is_empty());
        assert!(!s.snapshot.logs.is_empty());
    }

    #[test]
    fn unchanged_snapshots_skip_redraw_unless_an_event_is_ongoing() {
        let mut s = State::default();
        let snap = data::demo_snapshot(false, View::Overview, Period::Day, GroupBy::Category);
        assert!(s.apply_snapshot(snap.clone()));

        let mut later = snap.clone();
        later.now += 5;
        assert!(!s.apply_snapshot(later));

        let mut changed = snap.clone();
        changed.report[0].1 += 60;
        assert!(s.apply_snapshot(changed));

        let mut ongoing = snap.clone();
        ongoing.logs[0].duration = None;
        ongoing.logs[0].end_time = None;
        assert!(s.apply_snapshot(ongoing.clone()));
        let mut next_tick = ongoing;
        next_tick.now += 5;
        assert!(s.apply_snapshot(next_tick));
    }

    #[test]
    fn navigation_and_period_changes_update_state() {
        let mut s = State::default();
        scene_overview(&mut s);
        s.select_period(Period::Week);
        assert_eq!(s.period, Period::Week);
        s.nav_prev();
        assert_eq!(s.week_offset, 1);
        s.nav_next();
        assert_eq!(s.week_offset, 0);
        let s0 = s.selected_day;
        s.select_period(Period::Month);
        s.nav_prev();
        assert!(s.selected_day < s0);
        s.nav_next();
        assert_eq!(s.selected_day, s0);

        s.searched.replace_text("rust");
        s.switch_view(View::Timeline);
        assert_eq!(s.query_spec().query, "rust");
        s.switch_view(View::Overview);
        assert_eq!(s.query_spec().query, "");
        s.switch_view(View::Analysis);
        assert!(s.query_spec().analysis_open);
        s.switch_view(View::Settings);
        assert!(!s.query_spec().analysis_open);
        assert!(s.query_spec().settings_open);
    }

    #[test]
    fn weekly_navigation_selects_weeks_and_keeps_weekday() {
        let mut s = State::default();
        s.period = Period::Week;
        let today = s.selected_day;
        s.nav_prev();
        assert_eq!(s.week_offset, 1);
        assert_eq!(dates::dow(s.selected_day), dates::dow(today));
        assert!(s.selected_day < today);
        s.nav_next();
        assert_eq!(s.week_offset, 0);
        assert_eq!(s.selected_day, today);
        for _ in 0..20 {
            s.nav_prev();
        }
        assert_eq!(s.week_offset, 7);
    }

    #[test]
    fn week_arrows_and_columns_select_the_week() {
        let mut state = State::default();
        scene_overview_week(&mut state);
        let mut rt = Runtime::new(state, ui::view, (1400.0, 900.0), Env { system_dark: false, scale: 1.0 });
        rt.frame(0.0);
        click(&mut rt, "ov-prev");
        assert_eq!(rt.state.week_offset, 1);
        click(&mut rt, "ov-col-w3");
        assert_eq!(rt.state.week_offset, 3);
        click(&mut rt, "ov-next");
        assert_eq!(rt.state.week_offset, 2);
    }

    #[test]
    fn rtl_header_and_pages_render_unique_keys_in_headless_runtime() {
        let mut state = State::default();
        scene_overview(&mut state);
        let mut rt = Runtime::new(state, ui::view, (1400.0, 900.0), Env { system_dark: false, scale: 1.0 });
        rt.frame(0.0);
        let duplicates = rt.duplicate_keys();
        assert!(duplicates.is_empty(), "duplicate keys: {duplicates:?}");
        let (x, y) = rt.find("period-week").expect("period pill present");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.period, Period::Week);
        let (x, y) = rt.find("nav-settings").expect("gear present");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.view, View::Settings);
    }

    fn click(rt: &mut Runtime<State>, key: &str) {
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("missing key {key}"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
    }

    #[test]
    fn overview_preview_links_open_analysis_and_timeline() {
        let mut state = State::default();
        scene_overview(&mut state);
        let mut rt = Runtime::new(state, ui::view, (1400.0, 900.0), Env { system_dark: false, scale: 1.0 });
        rt.frame(0.0);
        assert!(rt.duplicate_keys().is_empty());
        click(&mut rt, "nav-analysis");
        assert_eq!(rt.state.view, View::Analysis);

        let mut state = State::default();
        scene_overview(&mut state);
        let mut rt = Runtime::new(state, ui::view, (1400.0, 900.0), Env { system_dark: false, scale: 1.0 });
        rt.frame(0.0);
        click(&mut rt, "ov-log-8");
        assert_eq!(rt.state.view, View::Timeline);
        assert_eq!(rt.state.expanded_id, Some(8));
    }

    #[test]
    fn overview_preview_lists_newest_activity_first() {
        let mut state = State::default();
        scene_overview(&mut state);
        let mut rt = Runtime::new(
            state,
            ui::view,
            (1400.0, 900.0),
            Env { system_dark: false, scale: 1.0 },
        );
        rt.frame(0.0);
        let mut rows: Vec<(f32, i64)> = rt
            .elements()
            .into_iter()
            .filter_map(|e| {
                let id = e.key.as_deref()?.strip_prefix("ov-log-")?.parse().ok()?;
                Some((e.rect[1], id))
            })
            .collect();
        rows.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert_eq!(
            rows.into_iter().map(|(_, id)| id).collect::<Vec<_>>(),
            vec![8, 7, 6, 5, 4]
        );
        assert!(rt.find("ov-log-1").is_none(), "oldest events are omitted");
    }

    #[test]
    fn timeline_virtualizes_large_logs_and_keeps_rows_expandable() {
        let mut state = State::default();
        scene_timeline(&mut state);
        let template = state.snapshot.logs[0].clone();
        let base = template.start_time;
        state.snapshot.logs = (0..5000)
            .map(|i| {
                let mut row = template.clone();
                row.id = i + 1;
                row.start_time = base - i * 60;
                row
            })
            .collect();
        let mut rt = Runtime::new(
            state,
            ui::view,
            (1400.0, 900.0),
            Env { system_dark: false, scale: 1.0 },
        );
        rt.frame(0.0);
        rt.frame(1.0 / 60.0);
        assert!(rt.duplicate_keys().is_empty());
        let mounted = rt
            .elements()
            .into_iter()
            .filter(|e| {
                e.key.as_deref().is_some_and(|k| {
                    k.starts_with("log-") && k[4..].bytes().all(|b| b.is_ascii_digit())
                })
            })
            .count();
        assert!(mounted > 0, "visible log rows are mounted");
        assert!(mounted < 200, "only the visible window is mounted, got {mounted}");
        assert!(rt.find("log-1").is_some(), "first log row is mounted");
        assert!(rt.find("log-5000").is_none(), "far log row stays virtualized");
        click(&mut rt, "log-1");
        assert_eq!(rt.state.expanded_id, Some(1));
        assert!(rt.duplicate_keys().is_empty());
        click(&mut rt, "log-1");
        assert_eq!(rt.state.expanded_id, None);
        rt.update(|_, tx| tx.scroll_key_to("log-5000", 0.0));
        for _ in 0..30 {
            rt.frame(1.0 / 60.0);
        }
        assert!(rt.find("log-5000").is_some(), "jumping mounts far log rows");
    }

    #[test]
    fn settings_members_language_and_timeline_expansion_work() {
        let mut state = State::default();
        scene_settings(&mut state);
        let mut rt = Runtime::new(state, ui::view, (1400.0, 900.0), Env { system_dark: false, scale: 1.0 });
        rt.frame(0.0);
        click(&mut rt, "cat-members-1");
        assert_eq!(rt.state.open_members, Some(1));
        assert!(rt.duplicate_keys().is_empty());
        click(&mut rt, "settings-startup");
        assert!(rt.state.snapshot.login_item_enabled);
        click(&mut rt, "settings-startup");
        assert!(!rt.state.snapshot.login_item_enabled);
        click(&mut rt, "lang-en");
        assert_eq!(rt.state.lang_setting, "en");
        assert_eq!(rt.state.lang(), Lang::En);
        rt.frame(1.0 / 60.0);
        assert!(rt.duplicate_keys().is_empty());

        let mut state = State::default();
        scene_timeline(&mut state);
        let mut rt = Runtime::new(state, ui::view, (1400.0, 900.0), Env { system_dark: true, scale: 1.0 });
        rt.frame(0.0);
        click(&mut rt, "log-1");
        assert_eq!(rt.state.expanded_id, Some(1));
        assert!(rt.duplicate_keys().is_empty());
        click(&mut rt, "log-1");
        assert_eq!(rt.state.expanded_id, None);
    }
}


