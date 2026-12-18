use std::path::Path;
use std::sync::Mutex;

use chrono::Utc;
use rusqlite::{params, Connection, OptionalExtension};
use url::Url;
use uuid::Uuid;

use crate::engines::cookies::cookie_matches_url;
use crate::error::KiteError;
use crate::models::common::RequestKind;
use crate::models::cookie::CookieRecord;
use crate::models::history::{HistoryEntry, HistoryQuery};
use crate::models::settings::AppSettings;

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    pub fn open(db_path: &Path) -> Result<Self, KiteError> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(db_path)?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.migrate()?;
        Ok(db)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Self, KiteError> {
        let conn = Connection::open_in_memory()?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.migrate()?;
        Ok(db)
    }

    fn migrate(&self) -> Result<(), KiteError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| KiteError::Internal("Database mutex poisoned".to_string()))?;

        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA foreign_keys = ON;

            CREATE TABLE IF NOT EXISTS history (
                id TEXT PRIMARY KEY,
                timestamp_ms INTEGER NOT NULL,
                kind TEXT NOT NULL,
                method TEXT,
                url TEXT NOT NULL,
                status INTEGER,
                duration_ms INTEGER,
                size_bytes INTEGER,
                request_snapshot_json TEXT NOT NULL,
                response_meta_json TEXT
            );

            CREATE INDEX IF NOT EXISTS idx_history_timestamp
                ON history (timestamp_ms DESC);

            CREATE TABLE IF NOT EXISTS cookies (
                id TEXT PRIMARY KEY,
                domain TEXT NOT NULL,
                path TEXT NOT NULL,
                name TEXT NOT NULL,
                value TEXT NOT NULL,
                secure INTEGER NOT NULL DEFAULT 0,
                http_only INTEGER NOT NULL DEFAULT 0,
                expires_at INTEGER
            );

            CREATE TABLE IF NOT EXISTS trusted_workspaces (
                workspace_path TEXT PRIMARY KEY,
                trusted_at_ms INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS app_settings (
                key TEXT PRIMARY KEY,
                value_json TEXT NOT NULL
            );
            ",
        )?;

        Ok(())
    }

    pub fn insert_history(&self, entry: &HistoryEntry) -> Result<(), KiteError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| KiteError::Internal("Database mutex poisoned".to_string()))?;
        let kind_str = kind_to_str(entry.kind);

        conn.execute(
            "INSERT INTO history (
                id, timestamp_ms, kind, method, url, status, duration_ms, size_bytes,
                request_snapshot_json, response_meta_json
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
            params![
                entry.id,
                entry.timestamp_ms,
                kind_str,
                entry.method,
                entry.url,
                entry.status.map(i64::from),
                entry.duration_ms.map(|v| v as i64),
                entry.size_bytes.map(|v| v as i64),
                entry.request_snapshot_json,
                entry.response_meta_json,
            ],
        )?;

        Ok(())
    }

    pub fn list_history(&self, query: &HistoryQuery) -> Result<Vec<HistoryEntry>, KiteError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| KiteError::Internal("Database mutex poisoned".to_string()))?;

        let search_pat = query
            .search
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| format!("%{}%", s.to_lowercase()));
        let kind_filter = query.kind.map(kind_to_str);
        let limit = query.limit.unwrap_or(200).clamp(1, 1000) as i64;

        let mut stmt = conn.prepare(
            "SELECT id, timestamp_ms, kind, method, url, status, duration_ms, size_bytes,
                    request_snapshot_json, response_meta_json
             FROM history
             WHERE (?1 IS NULL OR kind = ?1)
               AND (?2 IS NULL OR LOWER(url) LIKE ?2 OR LOWER(COALESCE(method, '')) LIKE ?2)
             ORDER BY timestamp_ms DESC
             LIMIT ?3",
        )?;

        let rows = stmt.query_map(params![kind_filter, search_pat, limit], |row| {
            let kind_raw: String = row.get(2)?;
            let status_raw: Option<i64> = row.get(5)?;
            let duration_raw: Option<i64> = row.get(6)?;
            let size_raw: Option<i64> = row.get(7)?;
            Ok(HistoryEntry {
                id: row.get(0)?,
                timestamp_ms: row.get(1)?,
                kind: str_to_kind(&kind_raw),
                method: row.get(3)?,
                url: row.get(4)?,
                status: status_raw.and_then(|s| u16::try_from(s).ok()),
                duration_ms: duration_raw.and_then(|d| u64::try_from(d).ok()),
                size_bytes: size_raw.and_then(|b| u64::try_from(b).ok()),
                request_snapshot_json: row.get(8)?,
                response_meta_json: row.get(9)?,
            })
        })?;

        let mut result = Vec::new();
        for row in rows {
            result.push(row?);
        }
        Ok(result)
    }

    pub fn get_history(&self, id: &str) -> Result<Option<HistoryEntry>, KiteError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| KiteError::Internal("Database mutex poisoned".to_string()))?;

        let mut stmt = conn.prepare(
            "SELECT id, timestamp_ms, kind, method, url, status, duration_ms, size_bytes,
                    request_snapshot_json, response_meta_json
             FROM history
             WHERE id = ?1",
        )?;

        let entry = stmt
            .query_row(params![id], |row| {
                let kind_raw: String = row.get(2)?;
                let status_raw: Option<i64> = row.get(5)?;
                let duration_raw: Option<i64> = row.get(6)?;
                let size_raw: Option<i64> = row.get(7)?;
                Ok(HistoryEntry {
                    id: row.get(0)?,
                    timestamp_ms: row.get(1)?,
                    kind: str_to_kind(&kind_raw),
                    method: row.get(3)?,
                    url: row.get(4)?,
                    status: status_raw.and_then(|s| u16::try_from(s).ok()),
                    duration_ms: duration_raw.and_then(|d| u64::try_from(d).ok()),
                    size_bytes: size_raw.and_then(|b| u64::try_from(b).ok()),
                    request_snapshot_json: row.get(8)?,
                    response_meta_json: row.get(9)?,
                })
            })
            .optional()?;

        Ok(entry)
    }

    pub fn delete_history(&self, id: &str) -> Result<(), KiteError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| KiteError::Internal("Database mutex poisoned".to_string()))?;
        conn.execute("DELETE FROM history WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn clear_history(&self) -> Result<(), KiteError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| KiteError::Internal("Database mutex poisoned".to_string()))?;
        conn.execute("DELETE FROM history", [])?;
        Ok(())
    }

    pub fn get_settings(&self) -> Result<AppSettings, KiteError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| KiteError::Internal("Database mutex poisoned".to_string()))?;
        let raw: Option<String> = conn
            .query_row(
                "SELECT value_json FROM app_settings WHERE key = 'app_settings'",
                [],
                |row| row.get(0),
            )
            .optional()?;

        match raw {
            Some(json) => Ok(serde_json::from_str(&json)?),
            None => Ok(AppSettings::default()),
        }
    }

    pub fn save_settings(&self, settings: &AppSettings) -> Result<(), KiteError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| KiteError::Internal("Database mutex poisoned".to_string()))?;
        let json = serde_json::to_string(settings)?;
        conn.execute(
            "INSERT INTO app_settings (key, value_json) VALUES ('app_settings', ?1)
             ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json",
            params![json],
        )?;
        Ok(())
    }

    pub fn upsert_cookie(&self, cookie: &CookieRecord) -> Result<(), KiteError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| KiteError::Internal("Database mutex poisoned".to_string()))?;

        let domain = cookie.domain.trim_start_matches('.').to_ascii_lowercase();
        let path = if cookie.path.trim().is_empty() {
            "/".to_string()
        } else {
            cookie.path.trim().to_string()
        };
        let name = cookie.name.trim().to_string();
        if domain.is_empty() || name.is_empty() {
            return Err(KiteError::InvalidRequest(
                "Cookie domain and name cannot be empty".to_string(),
            ));
        }

        conn.execute(
            "DELETE FROM cookies WHERE LOWER(domain) = ?1 AND path = ?2 AND name = ?3",
            params![domain, path, name],
        )?;

        let now_secs = Utc::now().timestamp();
        if let Some(exp) = cookie.expires_at {
            if exp <= now_secs {
                return Ok(());
            }
        }

        let id = if cookie.id.trim().is_empty() {
            Uuid::new_v4().to_string()
        } else {
            cookie.id.clone()
        };

        conn.execute(
            "INSERT INTO cookies (id, domain, path, name, value, secure, http_only, expires_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                id,
                domain,
                path,
                name,
                cookie.value,
                i32::from(cookie.secure),
                i32::from(cookie.http_only),
                cookie.expires_at,
            ],
        )?;

        Ok(())
    }

    pub fn list_cookies(
        &self,
        domain_filter: Option<&str>,
    ) -> Result<Vec<CookieRecord>, KiteError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| KiteError::Internal("Database mutex poisoned".to_string()))?;

        let pat = domain_filter
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(|s| format!("%{}%", s.to_ascii_lowercase()));

        let mut stmt = conn.prepare(
            "SELECT id, domain, path, name, value, secure, http_only, expires_at
             FROM cookies
             WHERE (?1 IS NULL OR LOWER(domain) LIKE ?1)
             ORDER BY domain ASC, path ASC, name ASC",
        )?;

        let rows = stmt.query_map(params![pat], |row| {
            let sec: i32 = row.get(5)?;
            let http_only: i32 = row.get(6)?;
            Ok(CookieRecord {
                id: row.get(0)?,
                domain: row.get(1)?,
                path: row.get(2)?,
                name: row.get(3)?,
                value: row.get(4)?,
                secure: sec != 0,
                http_only: http_only != 0,
                expires_at: row.get(7)?,
            })
        })?;

        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn get_cookies_for_url(&self, url: &Url) -> Result<Vec<CookieRecord>, KiteError> {
        let all = self.list_cookies(None)?;
        let now_secs = Utc::now().timestamp();
        let mut expired_ids = Vec::new();
        let mut matched = Vec::new();

        for c in all {
            if let Some(exp) = c.expires_at {
                if exp <= now_secs {
                    expired_ids.push(c.id);
                    continue;
                }
            }
            if cookie_matches_url(&c, url, now_secs) {
                matched.push(c);
            }
        }

        if !expired_ids.is_empty() {
            let conn = self
                .conn
                .lock()
                .map_err(|_| KiteError::Internal("Database mutex poisoned".to_string()))?;
            for id in expired_ids {
                let _ = conn.execute("DELETE FROM cookies WHERE id = ?1", params![id]);
            }
        }

        Ok(matched)
    }

    pub fn delete_cookie(&self, id: &str) -> Result<(), KiteError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| KiteError::Internal("Database mutex poisoned".to_string()))?;
        conn.execute("DELETE FROM cookies WHERE id = ?1", params![id])?;
        Ok(())
    }

    pub fn clear_cookies(&self, domain: Option<&str>) -> Result<(), KiteError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| KiteError::Internal("Database mutex poisoned".to_string()))?;
        match domain.map(str::trim).filter(|s| !s.is_empty()) {
            Some(dom) => {
                let lower = dom.trim_start_matches('.').to_ascii_lowercase();
                conn.execute(
                    "DELETE FROM cookies WHERE LOWER(domain) = ?1 OR LOWER(domain) LIKE ?2",
                    params![lower, format!("%.{}", lower)],
                )?;
            }
            None => {
                conn.execute("DELETE FROM cookies", [])?;
            }
        }
        Ok(())
    }

    fn normalize_workspace_path(workspace_path: &str) -> String {
        let trimmed = workspace_path.trim();
        std::fs::canonicalize(trimmed)
            .unwrap_or_else(|_| Path::new(trimmed).to_path_buf())
            .to_string_lossy()
            .to_string()
    }

    pub fn is_workspace_trusted(&self, workspace_path: &str) -> Result<Option<i64>, KiteError> {
        let normalized = Self::normalize_workspace_path(workspace_path);
        let conn = self
            .conn
            .lock()
            .map_err(|_| KiteError::Internal("Database mutex poisoned".to_string()))?;
        let ts: Option<i64> = conn
            .query_row(
                "SELECT trusted_at_ms FROM trusted_workspaces WHERE workspace_path = ?1",
                params![normalized],
                |row| row.get(0),
            )
            .optional()?;
        Ok(ts)
    }

    pub fn set_workspace_trusted(
        &self,
        workspace_path: &str,
        trusted: bool,
    ) -> Result<Option<i64>, KiteError> {
        let normalized = Self::normalize_workspace_path(workspace_path);
        let conn = self
            .conn
            .lock()
            .map_err(|_| KiteError::Internal("Database mutex poisoned".to_string()))?;
        if trusted {
            let now_ms = Utc::now().timestamp_millis();
            conn.execute(
                "INSERT INTO trusted_workspaces (workspace_path, trusted_at_ms)
                 VALUES (?1, ?2)
                 ON CONFLICT(workspace_path) DO UPDATE SET trusted_at_ms = excluded.trusted_at_ms",
                params![normalized, now_ms],
            )?;
            Ok(Some(now_ms))
        } else {
            conn.execute(
                "DELETE FROM trusted_workspaces WHERE workspace_path = ?1",
                params![normalized],
            )?;
            Ok(None)
        }
    }

    pub fn list_trusted_workspaces(&self) -> Result<Vec<(String, i64)>, KiteError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| KiteError::Internal("Database mutex poisoned".to_string()))?;
        let mut stmt = conn.prepare(
            "SELECT workspace_path, trusted_at_ms FROM trusted_workspaces ORDER BY trusted_at_ms DESC",
        )?;
        let rows = stmt.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r?);
        }
        Ok(out)
    }
}

fn kind_to_str(kind: RequestKind) -> &'static str {
    match kind {
        RequestKind::Http => "http",
        RequestKind::Sse => "sse",
        RequestKind::Ws => "ws",
    }
}

fn str_to_kind(raw: &str) -> RequestKind {
    match raw {
        "sse" => RequestKind::Sse,
        "ws" => RequestKind::Ws,
        _ => RequestKind::Http,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::common::ProxyConfig;
    use crate::models::settings::{SplitDirection, ThemeMode};
    use std::collections::HashMap;

    #[test]
    fn test_migrations_and_history_settings_crud() {
        let db = Database::open_in_memory().expect("open in memory");

        let e1 = HistoryEntry {
            id: "h1".into(),
            timestamp_ms: 1000,
            kind: RequestKind::Http,
            method: Some("GET".into()),
            url: "https://api.kite.dev/users".into(),
            status: Some(200),
            duration_ms: Some(42),
            size_bytes: Some(512),
            request_snapshot_json: "{}".into(),
            response_meta_json: None,
        };
        let e2 = HistoryEntry {
            id: "h2".into(),
            timestamp_ms: 2000,
            kind: RequestKind::Sse,
            method: Some("POST".into()),
            url: "https://api.kite.dev/chat".into(),
            status: Some(200),
            duration_ms: None,
            size_bytes: None,
            request_snapshot_json: "{}".into(),
            response_meta_json: None,
        };

        db.insert_history(&e1).expect("insert 1");
        db.insert_history(&e2).expect("insert 2");

        let all = db.list_history(&HistoryQuery::default()).expect("list all");
        assert_eq!(all.len(), 2);
        assert_eq!(all[0].id, "h2"); // newest first

        let filtered = db
            .list_history(&HistoryQuery {
                search: Some("users".into()),
                kind: Some(RequestKind::Http),
                limit: Some(10),
            })
            .expect("filtered");
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].id, "h1");

        assert!(db.get_history("h1").expect("get").is_some());
        db.delete_history("h1").expect("delete");
        assert!(db.get_history("h1").expect("get after del").is_none());
        db.clear_history().expect("clear");
        assert!(db
            .list_history(&HistoryQuery::default())
            .expect("list empty")
            .is_empty());

        let custom_settings = AppSettings {
            theme: ThemeMode::Dark,
            split_direction: SplitDirection::Vertical,
            default_timeout_ms: 12_000,
            default_verify_tls: false,
            proxy: ProxyConfig::Custom {
                url: "http://127.0.0.1:8888".into(),
            },
            recent_workspaces: vec!["/tmp/ws1".into()],
            last_workspace: Some("/tmp/ws1".into()),
            active_environments: HashMap::new(),
        };
        db.save_settings(&custom_settings).expect("save settings");
        let loaded = db.get_settings().expect("get settings");
        assert_eq!(loaded.theme, ThemeMode::Dark);
        assert_eq!(loaded.default_timeout_ms, 12_000);
        assert!(!loaded.default_verify_tls);
    }

    #[test]
    fn test_cookie_jar_crud() {
        let db = Database::open_in_memory().expect("open in memory");
        let now = Utc::now().timestamp();

        let c1 = CookieRecord {
            id: "c1".into(),
            domain: ".example.com".into(),
            path: "/".into(),
            name: "sid".into(),
            value: "v1".into(),
            secure: true,
            http_only: true,
            expires_at: Some(now + 3600),
        };
        db.upsert_cookie(&c1).expect("upsert c1");

        // Upserting same (domain, path, name) replaces previous value without duplicate
        let c1_updated = CookieRecord {
            id: "c1b".into(),
            value: "v2".into(),
            ..c1
        };
        db.upsert_cookie(&c1_updated).expect("upsert c1 updated");

        let all = db.list_cookies(None).expect("list cookies");
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].value, "v2");

        let matched = db
            .get_cookies_for_url(&Url::parse("https://api.example.com/v1").unwrap())
            .expect("match https");
        assert_eq!(matched.len(), 1);

        let not_matched_http = db
            .get_cookies_for_url(&Url::parse("http://api.example.com/v1").unwrap())
            .expect("no match http");
        assert!(not_matched_http.is_empty());

        // Expired upsert deletes cookie
        db.upsert_cookie(&CookieRecord {
            expires_at: Some(now - 10),
            ..c1_updated
        })
        .expect("expire delete");
        assert!(db.list_cookies(None).expect("empty").is_empty());

        db.upsert_cookie(&CookieRecord {
            id: "c2".into(),
            domain: "foo.org".into(),
            path: "/".into(),
            name: "k".into(),
            value: "v".into(),
            secure: false,
            http_only: false,
            expires_at: None,
        })
        .expect("upsert c2");
        db.clear_cookies(Some("foo.org")).expect("clear domain");
        assert!(db.list_cookies(None).expect("empty after clear").is_empty());
    }

    #[test]
    fn test_workspace_trust_crud() {
        let db = Database::open_in_memory().expect("open in memory");
        let tmp = tempfile::tempdir().expect("tempdir");
        let path_str = tmp.path().to_string_lossy().to_string();

        assert!(db
            .is_workspace_trusted(&path_str)
            .expect("check untrusted")
            .is_none());

        let trusted_at = db
            .set_workspace_trusted(&path_str, true)
            .expect("set trusted")
            .expect("timestamp");
        assert!(trusted_at > 0);
        assert!(db
            .is_workspace_trusted(&path_str)
            .expect("check trusted")
            .is_some());
        assert_eq!(db.list_trusted_workspaces().expect("list").len(), 1);

        let revoked = db
            .set_workspace_trusted(&path_str, false)
            .expect("revoke trust");
        assert!(revoked.is_none());
        assert!(db
            .is_workspace_trusted(&path_str)
            .expect("check after revoke")
            .is_none());
    }
}
