//! Async D-Bus client for the daemon (`com.saqr.wisp.Daemon`,
//! `/com/saqr/wisp`) with direct-database fallback.
//!
//! The daemon owns both `com.saqr.wisp.Daemon` (primary) and the legacy alias
//! `com.saqr.wisp` for stable-client compat. Release GTK keeps
//! `GApplication` id `com.saqr.wisp` (single-instance + `DBusActivatable`);
//! dev GTK runs as `com.saqr.wisp.Devel` so it never races the daemon alias.
//! [`DataClient::connect`] tries the session bus first (pinging the daemon at
//! the new name, then the legacy alias); when the bus is unreachable it falls
//! back to opening the database directly via [`wisp_core::db`].

use std::sync::Arc;

use wisp_core::db::{Category, Db, LogEntry};

/// Bus name owned by current daemons.
pub const DAEMON_SERVICE: &str = "com.saqr.wisp.Daemon";
/// Bus name owned by daemons predating the activation split (fallback only).
pub const LEGACY_SERVICE: &str = "com.saqr.wisp";
pub const INTERFACE: &str = "com.saqr.wisp";
pub const OBJECT_PATH: &str = "/com/saqr/wisp";

/// Wire row: (id, event_type, app_name, window_title, start_time,
/// end_time(-1 = open), duration(-1 = ongoing), friendly_name, site,
/// category, series, episode, detail).
///
/// Note: `site_friendly` is not transmitted; [`row_to_entry`] restores it as empty.
pub type Row = (
    i64,
    String,
    String,
    String,
    i64,
    i64,
    i64,
    String,
    String,
    String,
    String,
    String,
    String,
);

/// Category info mirroring `wisp-ui`'s `CategoryInfo`.
#[derive(Debug, Clone, PartialEq)]
pub struct CategoryInfo {
    pub id: i64,
    pub name: String,
    pub color: String,
    pub is_builtin: i64,
    pub is_deletable: i64,
    pub sort: i64,
}

impl From<&Category> for CategoryInfo {
    fn from(c: &Category) -> Self {
        CategoryInfo {
            id: c.id,
            name: c.name.clone(),
            color: c.color.clone(),
            is_builtin: c.is_builtin,
            is_deletable: c.is_deletable,
            sort: c.sort,
        }
    }
}

impl From<(i64, String, String, i64, i64, i64)> for CategoryInfo {
    fn from(t: (i64, String, String, i64, i64, i64)) -> Self {
        CategoryInfo {
            id: t.0,
            name: t.1,
            color: t.2,
            is_builtin: t.3,
            is_deletable: t.4,
            sort: t.5,
        }
    }
}

/// D-Bus proxy covering the full `ActivityTracker` interface
/// (`wisp-daemon/src/dbus_api.rs`), including `Ping`,
/// `RenameSeries`/`ClearSeries` and the `WindowChanged` signal.
///
/// The daemon owns [`DAEMON_SERVICE`]; [`LEGACY_SERVICE`] is only used as a
/// client-side fallback for daemons predating the activation split.
#[zbus::proxy(
    interface = "com.saqr.wisp",
    default_service = "com.saqr.wisp.Daemon",
    default_path = "/com/saqr/wisp"
)]
trait WispBus {
    async fn ping(&self) -> zbus::Result<bool>;
    async fn get_status(&self) -> zbus::Result<(bool, i64, String, String)>;
    async fn get_timeline(&self, from: i64, to: i64) -> zbus::Result<Vec<Row>>;
    async fn search(&self, query: &str) -> zbus::Result<Vec<Row>>;
    async fn get_report(
        &self,
        from: i64,
        to: i64,
        group_by: &str,
    ) -> zbus::Result<Vec<(String, i64)>>;
    async fn get_series(&self, from: i64, to: i64) -> zbus::Result<Vec<(String, String, i64)>>;
    async fn get_content(
        &self,
        from: i64,
        to: i64,
    ) -> zbus::Result<Vec<(String, String, String, i64)>>;
    async fn get_limits(&self) -> zbus::Result<Vec<(String, String, i64)>>;
    async fn set_limit(&self, target: &str, kind: &str, minutes: i64) -> zbus::Result<()>;
    async fn remove_limit(&self, target: &str) -> zbus::Result<()>;
    async fn get_name_overrides(&self) -> zbus::Result<Vec<(String, String)>>;
    async fn set_name_override(&self, app_id: &str, friendly: &str) -> zbus::Result<()>;
    async fn remove_name_override(&self, app_id: &str) -> zbus::Result<()>;
    async fn get_known_apps(&self) -> zbus::Result<Vec<(String, String)>>;
    async fn get_known_sites(&self) -> zbus::Result<Vec<(String, String)>>;
    async fn get_site_overrides(&self) -> zbus::Result<Vec<(String, String)>>;
    async fn set_site_override(&self, site: &str, friendly: &str) -> zbus::Result<()>;
    async fn remove_site_override(&self, site: &str) -> zbus::Result<()>;
    async fn get_series_overrides(&self) -> zbus::Result<Vec<(String, String)>>;
    async fn set_series_override(&self, pattern: &str, name: &str) -> zbus::Result<()>;
    async fn remove_series_override(&self, pattern: &str) -> zbus::Result<()>;
    async fn rename_series(&self, old: &str, new: &str) -> zbus::Result<()>;
    async fn clear_series(&self, title: &str) -> zbus::Result<()>;
    async fn list_ignored(&self) -> zbus::Result<Vec<(String, String)>>;
    async fn ignore_target(&self, kind: &str, target: &str) -> zbus::Result<()>;
    async fn unignore_target(&self, kind: &str, target: &str) -> zbus::Result<()>;
    async fn archive_target(&self, kind: &str, target: &str) -> zbus::Result<()>;
    async fn unarchive_target(&self, kind: &str, target: &str) -> zbus::Result<()>;
    async fn list_archived(&self) -> zbus::Result<Vec<(String, String)>>;
    async fn get_setting(&self, key: &str) -> zbus::Result<String>;
    async fn set_setting(&self, key: &str, value: &str) -> zbus::Result<()>;
    async fn get_categories(&self) -> zbus::Result<Vec<(i64, String, String, i64, i64, i64)>>;
    async fn get_category_members(&self, id: i64) -> zbus::Result<Vec<(String, String)>>;
    async fn add_category(&self, name: &str, color: &str) -> zbus::Result<i64>;
    async fn rename_category(&self, id: i64, new_name: &str) -> zbus::Result<()>;
    async fn set_category_color(&self, id: i64, color: &str) -> zbus::Result<()>;
    async fn add_category_member(&self, id: i64, kind: &str, target: &str) -> zbus::Result<()>;
    async fn delete_category_member(&self, kind: &str, target: &str) -> zbus::Result<()>;
    async fn delete_category(&self, id: i64) -> zbus::Result<bool>;

    #[zbus(signal)]
    fn window_changed(&self, app_name: &str, window_title: &str, since: i64) -> zbus::Result<()>;
}

/// Build a proxy for an explicit daemon bus name.
///
/// [`WispBusProxy::new`] always targets [`DAEMON_SERVICE`] (the proxy default);
/// this helper targets either name so callers can try the current name first
/// and fall back to [`LEGACY_SERVICE`]. Returns `None` when the proxy cannot
/// be built; "name has no owner" still surfaces at method-call time.
async fn proxy_on<'a>(
    conn: &'a zbus::Connection,
    service: &'static str,
) -> Option<WispBusProxy<'a>> {
    WispBusProxy::builder(conn)
        .destination(service)
        .ok()?
        .build()
        .await
        .ok()
}

/// Try `proxy.$method` on the current daemon name first, then on the legacy
/// name. Returns the first successful result.
macro_rules! try_both {
    ($conn:expr, $method:ident($($arg:expr),*)) => {{
        let mut result = None;
        for service in [DAEMON_SERVICE, LEGACY_SERVICE] {
            if let Some(proxy) = proxy_on($conn, service).await {
                if let Ok(v) = proxy.$method($($arg),*).await {
                    result = Some(v);
                    break;
                }
            }
        }
        result
    }};
}

/// Async call helper: try the daemon first (new name, then legacy name),
/// use the local DB on any error.
///
/// `$method($args)` is invoked on a fresh proxy and awaited while the proxy
/// is alive; `$local` receives `&Db`. Both arms must evaluate to the same type.
macro_rules! call {
    ($self:expr, $method:ident($($arg:expr),*), $local:expr) => {{
        if let Some(conn) = &$self.conn {
            if let Some(v) = try_both!(conn, $method($($arg),*)) {
                return v;
            }
        }
        $local($self.local.as_ref())
    }};
}

/// Wire row → [`LogEntry`] (`-1` sentinels become `None`).
pub fn row_to_entry(r: Row) -> LogEntry {
    LogEntry {
        id: r.0,
        event_type: r.1,
        app_name: r.2,
        window_title: r.3,
        start_time: r.4,
        end_time: if r.5 < 0 { None } else { Some(r.5) },
        duration: if r.6 < 0 { None } else { Some(r.6) },
        friendly_name: r.7,
        site: r.8,
        site_friendly: String::new(),
        category: r.9,
        series: r.10,
        episode: r.11,
        detail: r.12,
    }
}

/// [`LogEntry`] → wire row (inverse of the daemon's `to_row`).
pub fn log_to_row(e: &LogEntry) -> Row {
    (
        e.id,
        e.event_type.clone(),
        e.app_name.clone(),
        e.window_title.clone(),
        e.start_time,
        e.end_time.unwrap_or(-1),
        e.duration.unwrap_or(-1),
        e.friendly_name.clone(),
        e.site.clone(),
        e.category.clone(),
        e.series.clone(),
        e.episode.clone(),
        e.detail.clone(),
    )
}

/// Data source: live daemon over D-Bus, or the local database directly.
pub struct DataClient {
    conn: Option<zbus::Connection>,
    /// Bus name that answered the ping at [`DataClient::connect`] time
    /// ([`DAEMON_SERVICE`] or [`LEGACY_SERVICE`]). Method calls still try both
    /// names per call (see `try_both!`); this hint only picks which name
    /// [`DataClient::next_window_changed`] subscribes on, since a signal
    /// subscription blocks and cannot try-then-fallback.
    service: &'static str,
    local: Arc<Db>,
}

impl DataClient {
    /// Connect to the daemon; fall back to opening the DB directly
    /// when the session bus is unreachable or the daemon is down.
    ///
    /// Pings [`DAEMON_SERVICE`] first, then [`LEGACY_SERVICE`] so a running
    /// pre-split daemon is still detected.
    pub async fn connect() -> Self {
        let local = Arc::new(Db::new());
        let live: Option<(zbus::Connection, &'static str)> = match zbus::Connection::session().await
        {
            Ok(conn) => {
                let mut found = None;
                for service in [DAEMON_SERVICE, LEGACY_SERVICE] {
                    if let Some(proxy) = proxy_on(&conn, service).await {
                        if matches!(proxy.ping().await, Ok(true)) {
                            found = Some(service);
                            break;
                        }
                    }
                }
                found.map(|service| (conn, service))
            }
            Err(_) => None,
        };
        match live {
            Some((conn, service)) => Self {
                conn: Some(conn),
                service,
                local,
            },
            None => Self {
                conn: None,
                service: DAEMON_SERVICE,
                local,
            },
        }
    }

    /// Force local-DB mode (tests, embedders).
    pub fn local(db: Arc<Db>) -> Self {
        Self {
            conn: None,
            service: DAEMON_SERVICE,
            local: db,
        }
    }

    /// True when talking to the live daemon.
    pub fn is_live(&self) -> bool {
        self.conn.is_some()
    }

    /// Await the next `WindowChanged` signal. `None` in local mode.
    ///
    /// Subscribes on the bus name that answered the ping at connect time
    /// (see [`DataClient::connect`]); if that subscription cannot be set up,
    /// tries the other name once. The `await` itself blocks, so unlike method
    /// calls there is no per-signal fallback.
    pub async fn next_window_changed(&self) -> Option<(String, String, i64)> {
        use zbus::export::futures_util::StreamExt;
        let conn = self.conn.as_ref()?;
        let other = if self.service == DAEMON_SERVICE {
            LEGACY_SERVICE
        } else {
            DAEMON_SERVICE
        };
        let mut stream = None;
        for service in [self.service, other] {
            if let Some(proxy) = proxy_on(conn, service).await {
                match proxy.receive_window_changed().await {
                    Ok(s) => {
                        stream = Some(s);
                        break;
                    }
                    Err(_) => continue,
                }
            }
        }
        let mut stream = stream?;
        let signal = stream.next().await?;
        let args = signal.args().ok()?;
        Some((
            args.app_name.to_string(),
            args.window_title.to_string(),
            args.since,
        ))
    }

    pub async fn ping(&self) -> bool {
        call!(self, ping(), |_: &Db| true)
    }

    pub async fn get_status(&self) -> (bool, i64, String, String) {
        call!(self, get_status(), |db: &Db| {
            let (since, app, title) = db.get_status();
            (since > 0, since, app, title)
        })
    }

    pub async fn get_timeline(&self, from: i64, to: i64) -> Vec<LogEntry> {
        // Bus rows need wire→entry mapping, so this method inlines the
        // bus-first/local-fallback flow instead of using `call!`.
        // Tries the bus name that answered the ping at connect time first,
        // then the other name (avoids a dead round-trip per query against
        // a name with no owner on every 5s tick).
        if let Some(conn) = &self.conn {
            let other = if self.service == DAEMON_SERVICE {
                LEGACY_SERVICE
            } else {
                DAEMON_SERVICE
            };
            for service in [self.service, other] {
                if let Some(proxy) = proxy_on(conn, service).await {
                    if let Ok(rows) = proxy.get_timeline(from, to).await {
                        return rows.into_iter().map(row_to_entry).collect();
                    }
                }
            }
        }
        self.local.get_timeline(from, to)
    }

    pub async fn search(&self, query: &str) -> Vec<LogEntry> {
        if let Some(conn) = &self.conn {
            let other = if self.service == DAEMON_SERVICE {
                LEGACY_SERVICE
            } else {
                DAEMON_SERVICE
            };
            for service in [self.service, other] {
                if let Some(proxy) = proxy_on(conn, service).await {
                    if let Ok(rows) = proxy.search(query).await {
                        return rows.into_iter().map(row_to_entry).collect();
                    }
                }
            }
        }
        self.local.search(query)
    }

    pub async fn get_report(&self, from: i64, to: i64, group_by: &str) -> Vec<(String, i64)> {
        call!(self, get_report(from, to, group_by), |db: &Db| {
            db.get_report(from, to, group_by)
        })
    }

    pub async fn get_series(&self, from: i64, to: i64) -> Vec<(String, String, i64)> {
        call!(self, get_series(from, to), |db: &Db| db
            .get_series(from, to))
    }

    pub async fn get_content(&self, from: i64, to: i64) -> Vec<(String, String, String, i64)> {
        call!(self, get_content(from, to), |db: &Db| db
            .get_content(from, to))
    }

    pub async fn get_limits(&self) -> Vec<(String, String, i64)> {
        call!(self, get_limits(), |db: &Db| db.get_limits())
    }

    pub async fn set_limit(&self, target: &str, kind: &str, minutes: i64) {
        call!(self, set_limit(target, kind, minutes), |db: &Db| {
            db.set_limit(target, kind, minutes)
        })
    }

    pub async fn remove_limit(&self, target: &str) {
        call!(self, remove_limit(target), |db: &Db| db
            .remove_limit(target))
    }

    pub async fn get_name_overrides(&self) -> Vec<(String, String)> {
        call!(self, get_name_overrides(), |db: &Db| db
            .get_name_overrides())
    }

    pub async fn set_name_override(&self, app_id: &str, friendly: &str) {
        call!(self, set_name_override(app_id, friendly), |db: &Db| {
            db.set_name_override(app_id, friendly)
        })
    }

    pub async fn remove_name_override(&self, app_id: &str) {
        call!(self, remove_name_override(app_id), |db: &Db| {
            db.remove_name_override(app_id)
        })
    }

    pub async fn get_known_apps(&self) -> Vec<(String, String)> {
        call!(self, get_known_apps(), |db: &Db| db.get_known_apps())
    }

    pub async fn get_known_sites(&self) -> Vec<(String, String)> {
        call!(self, get_known_sites(), |db: &Db| db.get_known_sites())
    }

    pub async fn get_site_overrides(&self) -> Vec<(String, String)> {
        call!(self, get_site_overrides(), |db: &Db| db
            .get_site_overrides())
    }

    pub async fn set_site_override(&self, site: &str, friendly: &str) {
        call!(self, set_site_override(site, friendly), |db: &Db| {
            db.set_site_override(site, friendly)
        })
    }

    pub async fn remove_site_override(&self, site: &str) {
        call!(self, remove_site_override(site), |db: &Db| {
            db.remove_site_override(site)
        })
    }

    pub async fn get_series_overrides(&self) -> Vec<(String, String)> {
        call!(self, get_series_overrides(), |db: &Db| db
            .get_series_overrides())
    }

    pub async fn set_series_override(&self, pattern: &str, name: &str) {
        call!(self, set_series_override(pattern, name), |db: &Db| {
            db.set_series_override(pattern, name)
        })
    }

    pub async fn remove_series_override(&self, pattern: &str) {
        call!(self, remove_series_override(pattern), |db: &Db| {
            db.remove_series_override(pattern)
        })
    }

    pub async fn rename_series(&self, old: &str, new: &str) {
        call!(self, rename_series(old, new), |db: &Db| db
            .rename_series(old, new))
    }

    pub async fn clear_series(&self, title: &str) {
        call!(self, clear_series(title), |db: &Db| db.clear_series(title))
    }

    pub async fn list_ignored(&self) -> Vec<(String, String)> {
        call!(self, list_ignored(), |db: &Db| db.list_ignored())
    }

    pub async fn ignore_target(&self, kind: &str, target: &str) {
        call!(self, ignore_target(kind, target), |db: &Db| {
            db.ignore_target(kind, target)
        })
    }

    pub async fn unignore_target(&self, kind: &str, target: &str) {
        call!(self, unignore_target(kind, target), |db: &Db| {
            db.unignore_target(kind, target)
        })
    }

    pub async fn archive_target(&self, kind: &str, target: &str) {
        call!(self, archive_target(kind, target), |db: &Db| {
            db.archive_target(kind, target)
        })
    }

    pub async fn unarchive_target(&self, kind: &str, target: &str) {
        call!(self, unarchive_target(kind, target), |db: &Db| {
            db.unarchive_target(kind, target)
        })
    }

    pub async fn list_archived(&self) -> Vec<(String, String)> {
        call!(self, list_archived(), |db: &Db| db.list_archived())
    }

    pub async fn get_setting(&self, key: &str) -> String {
        call!(self, get_setting(key), |db: &Db| db
            .get_setting(key)
            .unwrap_or_default())
    }

    pub async fn set_setting(&self, key: &str, value: &str) {
        call!(self, set_setting(key, value), |db: &Db| db
            .set_setting(key, value))
    }

    pub async fn get_categories(&self) -> Vec<CategoryInfo> {
        // Tuple mapping differs per transport, so this method inlines the
        // bus-first/local-fallback flow instead of using `call!`.
        // Tries the bus name that answered the ping at connect time first,
        // then the other name.
        if let Some(conn) = &self.conn {
            let other = if self.service == DAEMON_SERVICE {
                LEGACY_SERVICE
            } else {
                DAEMON_SERVICE
            };
            for service in [self.service, other] {
                if let Some(proxy) = proxy_on(conn, service).await {
                    if let Ok(rows) = proxy.get_categories().await {
                        return rows.into_iter().map(CategoryInfo::from).collect();
                    }
                }
            }
        }
        self.local
            .categories()
            .iter()
            .map(CategoryInfo::from)
            .collect()
    }

    pub async fn get_category_members(&self, id: i64) -> Vec<(String, String)> {
        call!(self, get_category_members(id), |db: &Db| db
            .category_members(id))
    }

    pub async fn add_category(&self, name: &str, color: &str) -> i64 {
        call!(self, add_category(name, color), |db: &Db| db
            .add_category(name, color))
    }

    pub async fn rename_category(&self, id: i64, new_name: &str) {
        call!(self, rename_category(id, new_name), |db: &Db| {
            db.rename_category(id, new_name)
        })
    }

    pub async fn set_category_color(&self, id: i64, color: &str) {
        call!(self, set_category_color(id, color), |db: &Db| {
            db.set_category_color(id, color)
        })
    }

    pub async fn add_category_member(&self, id: i64, kind: &str, target: &str) {
        call!(self, add_category_member(id, kind, target), |db: &Db| {
            db.add_category_member(id, kind, target)
        })
    }

    pub async fn delete_category_member(&self, kind: &str, target: &str) {
        call!(self, delete_category_member(kind, target), |db: &Db| {
            db.delete_category_member(kind, target)
        })
    }

    pub async fn delete_category(&self, id: i64) -> bool {
        call!(self, delete_category(id), |db: &Db| db.delete_category(id))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wisp_core::db::LogEvent;

    #[test]
    fn proxy_interface_name_is_correct() {
        assert_eq!(INTERFACE, "com.saqr.wisp");
    }

    #[test]
    fn proxy_object_path_is_correct() {
        assert_eq!(OBJECT_PATH, "/com/saqr/wisp");
    }

    #[test]
    fn daemon_service_is_subdomain_of_app_id() {
        // Release GTK (GApplication id `com.saqr.wisp`) shares the bare name
        // with the daemon legacy alias; dev GTK uses `.Devel` to avoid racing.
        // The daemon owns both names (primary + legacy alias for compat).
        assert_eq!(DAEMON_SERVICE, "com.saqr.wisp.Daemon");
        assert_eq!(LEGACY_SERVICE, "com.saqr.wisp");
        assert_ne!(DAEMON_SERVICE, LEGACY_SERVICE);
        assert!(DAEMON_SERVICE.starts_with(LEGACY_SERVICE));
    }

    #[test]
    fn local_client_prefers_daemon_service() {
        let c = tmp_client("svc-hint");
        assert_eq!(c.service, DAEMON_SERVICE);
        assert!(!c.is_live());
    }

    #[test]
    fn row_round_trip_preserves_fields() {
        let entry = LogEntry {
            id: 7,
            event_type: "app".into(),
            app_name: "firefox".into(),
            window_title: "title".into(),
            start_time: 1000,
            end_time: None,
            duration: None,
            friendly_name: "FF".into(),
            site: "example".into(),
            site_friendly: "Example".into(),
            category: "تصفح".into(),
            series: "S".into(),
            episode: "E1".into(),
            detail: "".into(),
        };
        let back = row_to_entry(log_to_row(&entry));
        assert_eq!(back.id, 7);
        assert_eq!(back.end_time, None);
        assert_eq!(back.duration, None);
        assert_eq!(back.app_name, "firefox");
        assert_eq!(back.series, "S");
        // site_friendly is not on the wire (matches daemon to_row).
        assert_eq!(back.site_friendly, "");
    }

    fn tmp_client(name: &str) -> DataClient {
        let path =
            std::env::temp_dir().join(format!("wisp-gtk-{}-{}.db", std::process::id(), name));
        let _ = std::fs::remove_file(&path);
        let db = Arc::new(Db::open(&path));
        DataClient::local(db)
    }

    #[tokio::test]
    async fn local_fallback_serves_timeline() {
        let c = tmp_client("timeline");
        c.local.insert_log(
            &LogEvent {
                event_type: "app",
                category: "productivity",
                media_kind: "",
                friendly: "Term",
                site: "",
                site_friendly: "",
                series: "",
                episode: "",
                app: "ptyxis",
                title: "bash",
            },
            1000,
        );
        assert!(!c.is_live());
        let rows = c.get_timeline(0, 2000).await;
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].app_name, "ptyxis");
        assert!(c.ping().await);
    }

    #[tokio::test]
    async fn local_fallback_settings_and_limits() {
        let c = tmp_client("settings");
        c.set_setting("k", "v").await;
        assert_eq!(c.get_setting("k").await, "v");
        c.set_limit("firefox", "app", 30).await;
        assert_eq!(
            c.get_limits().await,
            vec![("firefox".to_string(), "app".to_string(), 30)]
        );
        c.remove_limit("firefox").await;
        assert!(c.get_limits().await.is_empty());
    }

    #[tokio::test]
    async fn local_fallback_categories() {
        let c = tmp_client("cats");
        let id = c.add_category("test-cat", "#ffffff").await;
        assert!(id > 0);
        let cats = c.get_categories().await;
        assert!(cats
            .iter()
            .any(|x| x.name == "test-cat" && x.color == "#ffffff"));
        c.set_category_color(id, "#000000").await;
        assert!(c
            .get_categories()
            .await
            .iter()
            .any(|x| x.name == "test-cat" && x.color == "#000000"));
        assert!(c.delete_category(id).await);
    }
}
