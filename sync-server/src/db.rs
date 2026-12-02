use std::path::Path;
use std::sync::{Arc, Mutex};

use rusqlite::{params, Connection, OptionalExtension};

use crate::merge::merge_packet;
use crate::models::{
    now_ms, DesktopSettings, ExchangeResponse, ProjectItem, SessionItem, SyncPacket, TaskItem,
};

#[derive(Debug, Clone)]
pub struct DbStatus {
    pub server_rev: u64,
    pub task_count: usize,
    pub project_count: usize,
    pub session_count: usize,
}

#[derive(Clone)]
pub struct SyncDb {
    conn: Arc<Mutex<Connection>>,
}

impl SyncDb {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, String> {
        let path_ref = path.as_ref();
        if let Some(parent) = path_ref.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)
                    .map_err(|e| format!("failed to create db parent dir: {e}"))?;
            }
        }
        let conn = Connection::open(path_ref).map_err(|e| format!("sqlite open failed: {e}"))?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA busy_timeout = 5000;
             CREATE TABLE IF NOT EXISTS meta (
                 key TEXT PRIMARY KEY,
                 value TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS tasks (
                 id TEXT PRIMARY KEY,
                 updated_at INTEGER NOT NULL,
                 is_deleted INTEGER NOT NULL,
                 payload_json TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS projects (
                 id TEXT PRIMARY KEY,
                 updated_at INTEGER NOT NULL,
                 is_deleted INTEGER NOT NULL,
                 payload_json TEXT NOT NULL
             );
             CREATE TABLE IF NOT EXISTS sessions (
                 id TEXT PRIMARY KEY,
                 completed_at INTEGER NOT NULL,
                 payload_json TEXT NOT NULL
             );",
        )
        .map_err(|e| format!("sqlite init schema failed: {e}"))?;

        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    pub fn status(&self) -> Result<DbStatus, String> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| format!("db lock poisoned: {e}"))?;
        let server_rev = load_server_rev(&conn)?;
        let task_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM tasks WHERE is_deleted = 0", [], |r| {
                r.get(0)
            })
            .map_err(|e| format!("count tasks failed: {e}"))?;
        let project_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM projects WHERE is_deleted = 0",
                [],
                |r| r.get(0),
            )
            .map_err(|e| format!("count projects failed: {e}"))?;
        let session_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM sessions", [], |r| r.get(0))
            .map_err(|e| format!("count sessions failed: {e}"))?;
        Ok(DbStatus {
            server_rev,
            task_count: task_count.max(0) as usize,
            project_count: project_count.max(0) as usize,
            session_count: session_count.max(0) as usize,
        })
    }

    pub fn current_rev_and_epoch(&self) -> Result<(u64, u64), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| format!("db lock poisoned: {e}"))?;
        Ok((load_server_rev(&conn)?, load_dataset_epoch(&conn)?))
    }

    pub fn snapshot(&self) -> Result<ExchangeResponse, String> {
        let conn = self
            .conn
            .lock()
            .map_err(|e| format!("db lock poisoned: {e}"))?;
        let server_rev = load_server_rev(&conn)?;
        let dataset_epoch = load_dataset_epoch(&conn)?;
        let mut tasks = load_all_json::<TaskItem>(&conn, "SELECT payload_json FROM tasks")?;
        tasks.sort_by(|a, b| {
            a.created_at
                .cmp(&b.created_at)
                .then_with(|| a.id.cmp(&b.id))
        });
        let mut projects =
            load_all_json::<ProjectItem>(&conn, "SELECT payload_json FROM projects")?;
        projects.sort_by(|a, b| a.id.cmp(&b.id));
        let mut sessions =
            load_all_json::<SessionItem>(&conn, "SELECT payload_json FROM sessions")?;
        sessions.sort_by_key(|s| s.completed_at);
        let settings = load_settings(&conn)?;
        Ok(ExchangeResponse {
            status: "ok".to_string(),
            server_rev,
            dataset_epoch,
            timestamp: now_ms(),
            tasks,
            projects,
            sessions,
            settings,
        })
    }

    /// Authoritatively replaces the entire server dataset (used on backup restore / reset)
    /// and bumps `dataset_epoch` so other devices replace instead of merging stale sessions back.
    pub fn replace(&self, mut packet: SyncPacket) -> Result<ExchangeResponse, String> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|e| format!("db lock poisoned: {e}"))?;
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| format!("begin immediate failed: {e}"))?;

        let server_rev = load_server_rev(&tx)?.saturating_add(1);
        let prev_epoch = load_dataset_epoch(&tx)?;
        let dataset_epoch = (prev_epoch.saturating_add(1)).max(now_ms().max(1) as u64);

        tx.execute_batch("DELETE FROM tasks; DELETE FROM projects; DELETE FROM sessions;")
            .map_err(|e| format!("wipe tables failed: {e}"))?;

        for t in &mut packet.tasks {
            t.priority = t.priority.trim().to_ascii_lowercase();
        }
        packet.tasks.sort_by(|a, b| {
            a.created_at
                .cmp(&b.created_at)
                .then_with(|| a.id.cmp(&b.id))
        });
        packet.projects.sort_by(|a, b| a.id.cmp(&b.id));
        packet.sessions.sort_by_key(|s| s.completed_at);

        {
            let mut stmt = tx
                .prepare(
                    "INSERT OR REPLACE INTO tasks (id, updated_at, is_deleted, payload_json)
                     VALUES (?1, ?2, ?3, ?4)",
                )
                .map_err(|e| format!("prepare task insert failed: {e}"))?;
            for t in &packet.tasks {
                let json = serde_json::to_string(t).map_err(|e| format!("task serialize: {e}"))?;
                stmt.execute(params![t.id, t.updated_at, i32::from(t.is_deleted), json])
                    .map_err(|e| format!("task insert failed: {e}"))?;
            }
        }
        {
            let mut stmt = tx
                .prepare(
                    "INSERT OR REPLACE INTO projects (id, updated_at, is_deleted, payload_json)
                     VALUES (?1, ?2, ?3, ?4)",
                )
                .map_err(|e| format!("prepare project insert failed: {e}"))?;
            for p in &packet.projects {
                let json =
                    serde_json::to_string(p).map_err(|e| format!("project serialize: {e}"))?;
                stmt.execute(params![p.id, p.updated_at, i32::from(p.is_deleted), json])
                    .map_err(|e| format!("project insert failed: {e}"))?;
            }
        }
        {
            let mut stmt = tx
                .prepare(
                    "INSERT OR REPLACE INTO sessions (id, completed_at, payload_json)
                     VALUES (?1, ?2, ?3)",
                )
                .map_err(|e| format!("prepare session insert failed: {e}"))?;
            for s in &packet.sessions {
                let json =
                    serde_json::to_string(s).map_err(|e| format!("session serialize: {e}"))?;
                stmt.execute(params![s.id, s.completed_at, json])
                    .map_err(|e| format!("session insert failed: {e}"))?;
            }
        }
        let final_settings = if let Some(ref settings) = packet.settings {
            let json =
                serde_json::to_string(settings).map_err(|e| format!("settings serialize: {e}"))?;
            tx.execute(
                "INSERT INTO meta (key, value) VALUES ('settings', ?1)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![json],
            )
            .map_err(|e| format!("settings upsert failed: {e}"))?;
            Some(settings.clone())
        } else {
            load_settings(&tx)?
        };

        tx.execute(
            "INSERT INTO meta (key, value) VALUES ('server_rev', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![server_rev.to_string()],
        )
        .map_err(|e| format!("server_rev update failed: {e}"))?;
        tx.execute(
            "INSERT INTO meta (key, value) VALUES ('dataset_epoch', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![dataset_epoch.to_string()],
        )
        .map_err(|e| format!("dataset_epoch update failed: {e}"))?;

        tx.commit().map_err(|e| format!("commit failed: {e}"))?;

        Ok(ExchangeResponse {
            status: "ok".to_string(),
            server_rev,
            dataset_epoch,
            timestamp: now_ms(),
            tasks: packet.tasks,
            projects: packet.projects,
            sessions: packet.sessions,
            settings: final_settings,
        })
    }

    pub fn exchange(&self, packet: SyncPacket) -> Result<(ExchangeResponse, bool), String> {
        let mut conn = self
            .conn
            .lock()
            .map_err(|e| format!("db lock poisoned: {e}"))?;
        let tx = conn
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(|e| format!("begin immediate failed: {e}"))?;

        let mut server_rev = load_server_rev(&tx)?;
        let dataset_epoch = load_dataset_epoch(&tx)?;
        let existing_tasks = load_all_json::<TaskItem>(&tx, "SELECT payload_json FROM tasks")?;
        let existing_projects =
            load_all_json::<ProjectItem>(&tx, "SELECT payload_json FROM projects")?;
        let existing_sessions =
            load_all_json::<SessionItem>(&tx, "SELECT payload_json FROM sessions")?;
        let existing_settings = load_settings(&tx)?;

        let merged = merge_packet(
            &existing_tasks,
            &existing_projects,
            &existing_sessions,
            existing_settings.as_ref(),
            packet,
        );

        if merged.changed {
            {
                let mut stmt = tx
                    .prepare(
                        "INSERT INTO tasks (id, updated_at, is_deleted, payload_json)
                         VALUES (?1, ?2, ?3, ?4)
                         ON CONFLICT(id) DO UPDATE SET
                             updated_at = excluded.updated_at,
                             is_deleted = excluded.is_deleted,
                             payload_json = excluded.payload_json",
                    )
                    .map_err(|e| format!("prepare task upsert failed: {e}"))?;
                for t in &merged.changed_tasks {
                    let json =
                        serde_json::to_string(t).map_err(|e| format!("task serialize: {e}"))?;
                    stmt.execute(params![t.id, t.updated_at, i32::from(t.is_deleted), json])
                        .map_err(|e| format!("task upsert failed: {e}"))?;
                }
            }
            {
                let mut stmt = tx
                    .prepare(
                        "INSERT INTO projects (id, updated_at, is_deleted, payload_json)
                         VALUES (?1, ?2, ?3, ?4)
                         ON CONFLICT(id) DO UPDATE SET
                             updated_at = excluded.updated_at,
                             is_deleted = excluded.is_deleted,
                             payload_json = excluded.payload_json",
                    )
                    .map_err(|e| format!("prepare project upsert failed: {e}"))?;
                for p in &merged.changed_projects {
                    let json =
                        serde_json::to_string(p).map_err(|e| format!("project serialize: {e}"))?;
                    stmt.execute(params![p.id, p.updated_at, i32::from(p.is_deleted), json])
                        .map_err(|e| format!("project upsert failed: {e}"))?;
                }
            }
            {
                let mut stmt = tx
                    .prepare(
                        "INSERT OR IGNORE INTO sessions (id, completed_at, payload_json)
                         VALUES (?1, ?2, ?3)",
                    )
                    .map_err(|e| format!("prepare session insert failed: {e}"))?;
                for s in &merged.added_sessions {
                    let json =
                        serde_json::to_string(s).map_err(|e| format!("session serialize: {e}"))?;
                    stmt.execute(params![s.id, s.completed_at, json])
                        .map_err(|e| format!("session insert failed: {e}"))?;
                }
            }
            if merged.settings_changed {
                if let Some(ref settings) = merged.settings {
                    let json = serde_json::to_string(settings)
                        .map_err(|e| format!("settings serialize: {e}"))?;
                    tx.execute(
                        "INSERT INTO meta (key, value) VALUES ('settings', ?1)
                         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                        params![json],
                    )
                    .map_err(|e| format!("settings upsert failed: {e}"))?;
                }
            }
            server_rev = server_rev.saturating_add(1);
            tx.execute(
                "INSERT INTO meta (key, value) VALUES ('server_rev', ?1)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![server_rev.to_string()],
            )
            .map_err(|e| format!("server_rev update failed: {e}"))?;
        }

        tx.commit().map_err(|e| format!("commit failed: {e}"))?;

        Ok((
            ExchangeResponse {
                status: "ok".to_string(),
                server_rev,
                dataset_epoch,
                timestamp: now_ms(),
                tasks: merged.tasks,
                projects: merged.projects,
                sessions: merged.sessions,
                settings: merged.settings,
            },
            merged.changed,
        ))
    }
}

fn load_server_rev(conn: &Connection) -> Result<u64, String> {
    let val: Option<String> = conn
        .query_row("SELECT value FROM meta WHERE key = 'server_rev'", [], |r| {
            r.get(0)
        })
        .optional()
        .map_err(|e| format!("query server_rev failed: {e}"))?;
    Ok(val.and_then(|s| s.parse::<u64>().ok()).unwrap_or(0))
}

fn load_dataset_epoch(conn: &Connection) -> Result<u64, String> {
    let val: Option<String> = conn
        .query_row(
            "SELECT value FROM meta WHERE key = 'dataset_epoch'",
            [],
            |r| r.get(0),
        )
        .optional()
        .map_err(|e| format!("query dataset_epoch failed: {e}"))?;
    Ok(val.and_then(|s| s.parse::<u64>().ok()).unwrap_or(0))
}

fn load_settings(conn: &Connection) -> Result<Option<DesktopSettings>, String> {
    let val: Option<String> = conn
        .query_row("SELECT value FROM meta WHERE key = 'settings'", [], |r| {
            r.get(0)
        })
        .optional()
        .map_err(|e| format!("query settings failed: {e}"))?;
    match val {
        Some(raw) => serde_json::from_str::<DesktopSettings>(&raw)
            .map(Some)
            .map_err(|e| format!("parse settings json failed: {e}")),
        None => Ok(None),
    }
}

fn load_all_json<T: serde::de::DeserializeOwned>(
    conn: &Connection,
    sql: &str,
) -> Result<Vec<T>, String> {
    let mut stmt = conn
        .prepare(sql)
        .map_err(|e| format!("prepare load failed: {e}"))?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(|e| format!("query_map failed: {e}"))?;
    let mut out = Vec::new();
    for row in rows {
        let json = row.map_err(|e| format!("read row failed: {e}"))?;
        let item =
            serde_json::from_str::<T>(&json).map_err(|e| format!("parse row json failed: {e}"))?;
        out.push(item);
    }
    Ok(out)
}
