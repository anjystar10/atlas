//! # The on-device SQLite store (ARCHITECTURE §2.3)
//!
//! One SQLite 3 database in WAL mode (`journal_mode=WAL`, `synchronous=NORMAL`) with FTS5 full-text search and
//! numbered schema migrations. Replaces whole-file JSON rewrites (`atlas-state.json`) with one row per record.
//!
//! - **Secrets never enter SQLite.** [`is_secret_key`] matches `Secrets.isSecret` (plus `vault_`, `broker_`, `oauth_`),
//!   and [`Store::kv_set`] refuses any secret key with [`Kind::PermissionDenied`].
//! - **Zero-data-loss migration from JSON:** [`Store::import_legacy_atlas_state`] opens the legacy file read-only,
//!   imports everything inside one transaction (preserving every unknown field), re-reads every imported row and
//!   verifies counts and sync-compatible SHA-1 fingerprints (`canonical_json` + SHA-1), and rolls back on any
//!   mismatch. An unreadable file is copied aside (`atlas-state.unreadable-<now_ms>.json`) and never overwritten.
//! - **One-release JSON mirror:** [`Store::write_legacy_mirror`] writes `atlas-state.json` atomically via `.tmp` +
//!   `sync_all` + `rename` so reinstalling the previous APK loses nothing.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs::File;
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Map, Value, json};
use sha1::{Digest as _, Sha1};

use crate::{Failure, Kind};

/// Latest schema migration version applied by [`Store`].
pub const SCHEMA_VERSION: i64 = 1;

/// One full-text search match returned by [`Store::search`].
#[derive(Clone, Debug, PartialEq)]
pub struct SearchHit {
    /// Record kind (`task`, `memory`, `log`, ...).
    pub kind: String,
    /// Record ID within its kind.
    pub id: String,
    /// Short highlighted/plain snippet from the matched content.
    pub snippet: String,
    /// BM25 rank score (lower / more negative means a stronger match in SQLite FTS5).
    pub score: f64,
}

/// Summary returned by [`Store::import_legacy_atlas_state`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportReport {
    /// Row count imported per kind (`task`, `memory`, `log`, `settings`).
    pub counts: BTreeMap<String, usize>,
    /// Overall SHA-1 fingerprint across sorted `kind:id=fp` lines.
    pub fingerprint: String,
    /// True when `meta.imported_from` was already recorded and nothing was re-imported.
    pub already_imported: bool,
}

impl ImportReport {
    /// Total number of imported records across all kinds.
    pub fn total(&self) -> usize {
        self.counts.values().sum()
    }
}

/// Coalesces rapid mirror requests so bursts of single-field edits flush at most once per `debounce` window.
#[derive(Debug)]
pub struct MirrorDebouncer {
    debounce: Duration,
    last_request: Option<Instant>,
    dirty: bool,
}

impl MirrorDebouncer {
    /// Creates a new debouncer with the given minimum quiet window.
    pub fn new(debounce: Duration) -> Self {
        Self { debounce, last_request: None, dirty: false }
    }

    /// Marks the mirror dirty at `now`.
    pub fn mark_dirty(&mut self, now: Instant) {
        self.dirty = true;
        self.last_request = Some(now);
    }

    /// Returns `true` when dirty and `debounce` has elapsed since the most recent edit, clearing the dirty flag.
    pub fn take_due(&mut self, now: Instant) -> bool {
        if !self.dirty {
            return false;
        }
        if let Some(last) = self.last_request
            && now.duration_since(last) >= self.debounce
        {
            self.dirty = false;
            self.last_request = None;
            return true;
        }
        false
    }

    /// Returns whether a mirror flush is currently pending.
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// Forces clearing of the dirty flag after an explicit flush.
    pub fn mark_flushed(&mut self) {
        self.dirty = false;
        self.last_request = None;
    }
}

/// Thread-safe handle to the process's SQLite store.
pub struct Store {
    conn: Mutex<Connection>,
    path: Option<PathBuf>,
}

impl std::fmt::Debug for Store {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Store").field("path", &self.path).finish_non_exhaustive()
    }
}

impl Store {
    /// Opens (or creates) a SQLite store at `path`, enables WAL + FTS5 pragmas, and runs pending migrations.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, Failure> {
        let p = path.as_ref();
        if let Some(parent) = p.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)
                .map_err(|e| Failure::bug(&format!("couldn't create store directory: {e}")))?;
        }
        let conn = Connection::open(p).map_err(|e| Failure::bug(&format!("couldn't open store db: {e}")))?;
        Self::init(conn, Some(p.to_path_buf()))
    }

    /// Opens an in-memory SQLite store (for tests) with full schema and FTS5 enabled.
    pub fn open_in_memory() -> Result<Self, Failure> {
        let conn = Connection::open_in_memory().map_err(|e| Failure::bug(&format!("couldn't open memory db: {e}")))?;
        Self::init(conn, None)
    }

    /// Path to the database file on disk, or `None` for an in-memory store.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    fn init(conn: Connection, path: Option<PathBuf>) -> Result<Self, Failure> {
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA foreign_keys = ON;
             PRAGMA busy_timeout = 5000;",
        )
        .map_err(|e| Failure::bug(&format!("couldn't configure sqlite pragmas: {e}")))?;
        run_migrations(&conn)?;
        Ok(Self { conn: Mutex::new(conn), path })
    }

    fn lock(&self) -> Result<std::sync::MutexGuard<'_, Connection>, Failure> {
        self.conn.lock().map_err(|_| Failure::bug("store lock poisoned"))
    }

    /// Returns the active SQLite `journal_mode` pragma string (e.g. `"wal"` or `"memory"`).
    pub fn journal_mode(&self) -> Result<String, Failure> {
        let conn = self.lock()?;
        conn.query_row("PRAGMA journal_mode;", [], |r| r.get::<_, String>(0))
            .map_err(|e| Failure::bug(&format!("couldn't read journal_mode: {e}")))
    }

    /// Returns the current `schema_version` recorded in `meta`.
    pub fn schema_version(&self) -> Result<i64, Failure> {
        let conn = self.lock()?;
        read_schema_version(&conn)
    }

    /// Reads a key from `meta`.
    pub fn meta_get(&self, key: &str) -> Result<Option<String>, Failure> {
        let conn = self.lock()?;
        conn.query_row("SELECT value FROM meta WHERE key = ?1", params![key], |r| r.get(0))
            .optional()
            .map_err(|e| Failure::bug(&format!("couldn't read meta key: {e}")))
    }

    /// Upserts a record (`deleted = 0`) and updates its FTS5 row inside one transaction.
    pub fn put_record(&self, kind: &str, id: &str, body: &Value, updated_at: i64, device: &str) -> Result<(), Failure> {
        let mut conn = self.lock()?;
        let tx = conn.transaction().map_err(|e| Failure::bug(&format!("begin put_record failed: {e}")))?;
        put_record_tx(&tx, kind, id, body, updated_at, device)?;
        tx.commit().map_err(|e| Failure::bug(&format!("commit put_record failed: {e}")))
    }

    /// Reads an active (`deleted = 0`) record body as JSON.
    pub fn get_record(&self, kind: &str, id: &str) -> Result<Option<Value>, Failure> {
        let conn = self.lock()?;
        let raw: Option<String> = conn
            .query_row("SELECT body FROM records WHERE kind = ?1 AND id = ?2 AND deleted = 0", params![kind, id], |r| {
                r.get(0)
            })
            .optional()
            .map_err(|e| Failure::bug(&format!("get_record failed: {e}")))?;
        match raw {
            Some(s) => serde_json::from_str(&s)
                .map(Some)
                .map_err(|e| Failure::bug(&format!("stored record JSON invalid: {e}"))),
            None => Ok(None),
        }
    }

    /// Lists all active (`deleted = 0`) records of `kind` in deterministic ID order.
    pub fn list_records(&self, kind: &str) -> Result<Vec<(String, Value)>, Failure> {
        let conn = self.lock()?;
        list_records_conn(&conn, kind)
    }

    /// Soft-deletes a record (`deleted = 1`, `updated_at = at`) and removes its FTS5 entry.
    pub fn delete_record(&self, kind: &str, id: &str, at: i64) -> Result<(), Failure> {
        let mut conn = self.lock()?;
        let tx = conn.transaction().map_err(|e| Failure::bug(&format!("begin delete_record failed: {e}")))?;
        let existing: Option<String> = tx
            .query_row("SELECT body FROM records WHERE kind = ?1 AND id = ?2", params![kind, id], |r| r.get(0))
            .optional()
            .map_err(|e| Failure::bug(&format!("delete_record lookup failed: {e}")))?;
        if existing.is_some() {
            tx.execute(
                "UPDATE records SET deleted = 1, updated_at = ?3 WHERE kind = ?1 AND id = ?2",
                params![kind, id, at],
            )
            .map_err(|e| Failure::bug(&format!("delete_record update failed: {e}")))?;
        } else {
            tx.execute(
                "INSERT INTO records(kind, id, body, updated_at, device, deleted) VALUES (?1, ?2, '{}', ?3, '', 1)",
                params![kind, id, at],
            )
            .map_err(|e| Failure::bug(&format!("delete_record tombstone insert failed: {e}")))?;
        }
        tx.execute("DELETE FROM fts_records WHERE kind = ?1 AND id = ?2", params![kind, id])
            .map_err(|e| Failure::bug(&format!("delete_record fts cleanup failed: {e}")))?;
        tx.commit().map_err(|e| Failure::bug(&format!("commit delete_record failed: {e}")))
    }

    /// Records an outbox entry for an unsent local change.
    pub fn outbox_put(&self, kind: &str, id: &str, at: i64, deleted: bool) -> Result<(), Failure> {
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO outbox(kind, id, at, deleted) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT(kind, id) DO UPDATE SET at = excluded.at, deleted = excluded.deleted",
            params![kind, id, at, i64::from(deleted)],
        )
        .map_err(|e| Failure::bug(&format!("outbox_put failed: {e}")))?;
        Ok(())
    }

    /// Removes an entry from the outbox once synced.
    pub fn outbox_remove(&self, kind: &str, id: &str) -> Result<(), Failure> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM outbox WHERE kind = ?1 AND id = ?2", params![kind, id])
            .map_err(|e| Failure::bug(&format!("outbox_remove failed: {e}")))?;
        Ok(())
    }

    /// Appends or updates a chat message in `chat_messages` and returns its `seq`.
    pub fn put_chat_message(&self, chat_id: &str, id: &str, body: &Value, at: i64) -> Result<i64, Failure> {
        let mut conn = self.lock()?;
        let tx = conn.transaction().map_err(|e| Failure::bug(&format!("begin put_chat_message failed: {e}")))?;
        let text = serde_json::to_string(body).map_err(|e| Failure::bug(&format!("serialize chat body: {e}")))?;
        let existing_seq: Option<i64> = tx
            .query_row("SELECT seq FROM chat_messages WHERE id = ?1", params![id], |r| r.get(0))
            .optional()
            .map_err(|e| Failure::bug(&format!("lookup chat seq failed: {e}")))?;
        let seq = if let Some(s) = existing_seq {
            tx.execute(
                "UPDATE chat_messages SET chat_id = ?1, body = ?2, at = ?3 WHERE id = ?4",
                params![chat_id, text, at, id],
            )
            .map_err(|e| Failure::bug(&format!("update chat message failed: {e}")))?;
            s
        } else {
            let next: i64 = tx
                .query_row(
                    "SELECT COALESCE(MAX(seq), 0) + 1 FROM chat_messages WHERE chat_id = ?1",
                    params![chat_id],
                    |r| r.get(0),
                )
                .map_err(|e| Failure::bug(&format!("next chat seq failed: {e}")))?;
            tx.execute(
                "INSERT INTO chat_messages(chat_id, seq, id, body, at) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![chat_id, next, id, text, at],
            )
            .map_err(|e| Failure::bug(&format!("insert chat message failed: {e}")))?;
            next
        };
        tx.commit().map_err(|e| Failure::bug(&format!("commit put_chat_message failed: {e}")))?;
        Ok(seq)
    }

    /// Lists up to `limit` newest chat messages for `chat_id`, returned in ascending sequence order.
    pub fn list_chat_messages(&self, chat_id: &str, limit: usize) -> Result<Vec<Value>, Failure> {
        let conn = self.lock()?;
        let lim = i64::try_from(limit).unwrap_or(i64::MAX);
        let mut stmt = conn
            .prepare(
                "SELECT body FROM (
                     SELECT seq, body FROM chat_messages WHERE chat_id = ?1 ORDER BY seq DESC LIMIT ?2
                 ) ORDER BY seq ASC",
            )
            .map_err(|e| Failure::bug(&format!("prepare list_chat_messages failed: {e}")))?;
        let rows = stmt
            .query_map(params![chat_id, lim], |r| r.get::<_, String>(0))
            .map_err(|e| Failure::bug(&format!("query list_chat_messages failed: {e}")))?;
        let mut out = Vec::new();
        for row in rows {
            let raw = row.map_err(|e| Failure::bug(&format!("read chat row failed: {e}")))?;
            let val = serde_json::from_str(&raw).map_err(|e| Failure::bug(&format!("parse chat row failed: {e}")))?;
            out.push(val);
        }
        Ok(out)
    }

    /// Reads a non-secret preference from `kv`.
    pub fn kv_get(&self, key: &str) -> Result<Option<String>, Failure> {
        let conn = self.lock()?;
        conn.query_row("SELECT value FROM kv WHERE key = ?1", params![key], |r| r.get(0))
            .optional()
            .map_err(|e| Failure::bug(&format!("kv_get failed: {e}")))
    }

    /// Writes a non-secret preference into `kv`. Refuses any key matching [`is_secret_key`].
    pub fn kv_set(&self, key: &str, value: &str) -> Result<(), Failure> {
        if is_secret_key(key) {
            return Err(Failure::new(Kind::PermissionDenied("secrets belong in the OS keystore".to_owned())));
        }
        let conn = self.lock()?;
        conn.execute(
            "INSERT INTO kv(key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )
        .map_err(|e| Failure::bug(&format!("kv_set failed: {e}")))?;
        Ok(())
    }

    /// Deletes a key from `kv`.
    pub fn kv_delete(&self, key: &str) -> Result<(), Failure> {
        let conn = self.lock()?;
        conn.execute("DELETE FROM kv WHERE key = ?1", params![key])
            .map_err(|e| Failure::bug(&format!("kv_delete failed: {e}")))?;
        Ok(())
    }

    /// Full-text search across active indexed records via SQLite FTS5.
    /// Safely escapes arbitrary user input so punctuation or FTS operators never trigger SQL errors.
    pub fn search(&self, query: &str, kind: Option<&str>, limit: usize) -> Result<Vec<SearchHit>, Failure> {
        let Some(fts_query) = sanitize_fts_query(query) else {
            return Ok(Vec::new());
        };
        if limit == 0 {
            return Ok(Vec::new());
        }
        let lim = i64::try_from(limit).unwrap_or(i64::MAX);
        let conn = self.lock()?;
        let mut out = Vec::new();
        if let Some(k) = kind {
            let mut stmt = conn
                .prepare(
                    "SELECT kind, id, snippet(fts_records, -1, '[', ']', '...', 16), bm25(fts_records)
                     FROM fts_records
                     WHERE fts_records MATCH ?1 AND kind = ?2
                     ORDER BY bm25(fts_records)
                     LIMIT ?3",
                )
                .map_err(|e| Failure::bug(&format!("prepare fts search failed: {e}")))?;
            let rows = stmt
                .query_map(params![fts_query, k, lim], |r| {
                    Ok(SearchHit { kind: r.get(0)?, id: r.get(1)?, snippet: r.get(2)?, score: r.get(3)? })
                })
                .map_err(|e| Failure::bug(&format!("query fts search failed: {e}")))?;
            for row in rows {
                out.push(row.map_err(|e| Failure::bug(&format!("read fts row failed: {e}")))?);
            }
        } else {
            let mut stmt = conn
                .prepare(
                    "SELECT kind, id, snippet(fts_records, -1, '[', ']', '...', 16), bm25(fts_records)
                     FROM fts_records
                     WHERE fts_records MATCH ?1
                     ORDER BY bm25(fts_records)
                     LIMIT ?2",
                )
                .map_err(|e| Failure::bug(&format!("prepare fts search failed: {e}")))?;
            let rows = stmt
                .query_map(params![fts_query, lim], |r| {
                    Ok(SearchHit { kind: r.get(0)?, id: r.get(1)?, snippet: r.get(2)?, score: r.get(3)? })
                })
                .map_err(|e| Failure::bug(&format!("query fts search failed: {e}")))?;
            for row in rows {
                out.push(row.map_err(|e| Failure::bug(&format!("read fts row failed: {e}")))?);
            }
        }
        Ok(out)
    }

    /// Imports a legacy `atlas-state.json` file **read-only** in one verified transaction.
    ///
    /// - Never modifies, renames, or deletes `legacy_path`.
    /// - If `legacy_path` is unreadable or invalid (missing `tasks` array), copies it aside to
    ///   `<parent>/atlas-state.unreadable-<now_ms>.json` and returns an error.
    /// - Re-reads every inserted row inside the same transaction and compares count and canonical SHA-1
    ///   fingerprint per kind before committing; any mismatch rolls the transaction back.
    pub fn import_legacy_atlas_state(&self, legacy_path: &Path, now_ms: i64) -> Result<ImportReport, Failure> {
        if self.meta_get("imported_from")?.is_some() {
            let fp = self.meta_get("import_fingerprint")?.unwrap_or_default();
            return Ok(ImportReport { counts: BTreeMap::new(), fingerprint: fp, already_imported: true });
        }

        // Open strictly read-only.
        let mut raw = Vec::new();
        if let Err(e) = File::open(legacy_path).and_then(|mut f| f.read_to_end(&mut raw)) {
            return Err(Failure::bug(&format!("couldn't read legacy state file: {e}")));
        }

        let parsed: Value = match serde_json::from_slice::<Value>(&raw) {
            Ok(v) if v.get("tasks").and_then(Value::as_array).is_some() => v,
            Ok(_) | Err(_) => {
                copy_unreadable_aside(legacy_path, now_ms);
                return Err(Failure::bug("legacy state file unreadable or missing tasks array"));
            }
        };

        let Some(root) = parsed.as_object() else {
            copy_unreadable_aside(legacy_path, now_ms);
            return Err(Failure::bug("legacy state root is not a JSON object"));
        };

        let device_id = root.get("deviceId").and_then(Value::as_str).unwrap_or("").to_owned();
        let schema_val = root.get("schema").and_then(Value::as_i64).unwrap_or(1);

        let mut expected: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
        let mut conn = self.lock()?;
        let tx = conn.transaction().map_err(|e| Failure::bug(&format!("begin legacy import failed: {e}")))?;

        if !device_id.is_empty() {
            tx.execute(
                "INSERT INTO kv(key, value) VALUES ('deviceId', ?1)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![device_id],
            )
            .map_err(|e| Failure::bug(&format!("store deviceId failed: {e}")))?;
        }
        tx.execute(
            "INSERT INTO kv(key, value) VALUES ('schema', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![schema_val.to_string()],
        )
        .map_err(|e| Failure::bug(&format!("store schema failed: {e}")))?;

        if let Some(settings) = root.get("settings").filter(|v| v.is_object()) {
            put_record_tx(&tx, "settings", "main", settings, now_ms, &device_id)?;
            expected.entry("settings".to_owned()).or_default().insert("main".to_owned(), fingerprint(settings));
        }

        for (arr_key, kind, fallback_prefix) in
            [("tasks", "task", "task"), ("memories", "memory", "mem"), ("log", "log", "log")]
        {
            let Some(arr) = root.get(arr_key).and_then(Value::as_array) else {
                continue;
            };
            let kind_map = expected.entry(kind.to_owned()).or_default();
            for (idx, item) in arr.iter().enumerate() {
                if !item.is_object() {
                    continue;
                }
                let id = item
                    .get("id")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .map_or_else(|| format!("{fallback_prefix}_{idx}"), str::to_owned);
                let updated_at = item
                    .get("updatedAt")
                    .or_else(|| item.get("at"))
                    .or_else(|| item.get("createdAt"))
                    .and_then(Value::as_i64)
                    .unwrap_or(0);
                let dev = item.get("deviceId").and_then(Value::as_str).unwrap_or(&device_id);
                put_record_tx(&tx, kind, &id, item, updated_at, dev)?;
                kind_map.insert(id, fingerprint(item));
            }
        }

        // Re-read every imported kind and verify exact counts and SHA-1 fingerprints before commit.
        let mut counts = BTreeMap::new();
        let mut fp_lines = Vec::new();
        for (kind, exp_map) in &expected {
            let actual_rows = list_records_conn(&tx, kind)?;
            if actual_rows.len() != exp_map.len() {
                return Err(Failure::bug(&format!(
                    "import verification count mismatch for {kind}: expected {}, got {}",
                    exp_map.len(),
                    actual_rows.len()
                )));
            }
            for (id, val) in &actual_rows {
                let Some(exp_fp) = exp_map.get(id) else {
                    return Err(Failure::bug(&format!("import verification unexpected row {kind}:{id}")));
                };
                let act_fp = fingerprint(val);
                if &act_fp != exp_fp {
                    return Err(Failure::bug(&format!("import verification fingerprint mismatch for {kind}:{id}")));
                }
                fp_lines.push(format!("{kind}:{id}={act_fp}"));
            }
            counts.insert(kind.clone(), actual_rows.len());
        }
        fp_lines.sort();
        let overall_fp = sha1_hex(fp_lines.join("\n").as_bytes());
        let source_name = legacy_path.to_string_lossy().into_owned();

        tx.execute(
            "INSERT INTO meta(key, value) VALUES ('imported_from', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![source_name],
        )
        .map_err(|e| Failure::bug(&format!("set meta imported_from failed: {e}")))?;
        tx.execute(
            "INSERT INTO meta(key, value) VALUES ('imported_at', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![now_ms.to_string()],
        )
        .map_err(|e| Failure::bug(&format!("set meta imported_at failed: {e}")))?;
        tx.execute(
            "INSERT INTO meta(key, value) VALUES ('import_fingerprint', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![overall_fp],
        )
        .map_err(|e| Failure::bug(&format!("set meta import_fingerprint failed: {e}")))?;

        tx.commit().map_err(|e| Failure::bug(&format!("commit legacy import failed: {e}")))?;
        Ok(ImportReport { counts, fingerprint: overall_fp, already_imported: false })
    }

    /// Reconstructs the legacy `atlas-state.json` document from SQLite, preserving all stored fields.
    pub fn export_legacy_atlas_state(&self) -> Result<Value, Failure> {
        let conn = self.lock()?;
        let schema: i64 = conn
            .query_row("SELECT value FROM kv WHERE key = 'schema'", [], |r| r.get::<_, String>(0))
            .optional()
            .map_err(|e| Failure::bug(&format!("read schema kv failed: {e}")))?
            .and_then(|s| s.parse().ok())
            .unwrap_or(1);
        let device_id: String = conn
            .query_row("SELECT value FROM kv WHERE key = 'deviceId'", [], |r| r.get(0))
            .optional()
            .map_err(|e| Failure::bug(&format!("read deviceId kv failed: {e}")))?
            .unwrap_or_default();

        let settings = list_records_conn(&conn, "settings")?
            .into_iter()
            .find(|(id, _)| id == "main")
            .map_or_else(|| json!({}), |(_, v)| v);
        let tasks: Vec<Value> = list_records_conn(&conn, "task")?.into_iter().map(|(_, v)| v).collect();
        let mut log: Vec<Value> = list_records_conn(&conn, "log")?.into_iter().map(|(_, v)| v).collect();
        log.sort_by_key(|v| v.get("at").and_then(Value::as_i64).unwrap_or(0));
        let memories: Vec<Value> = list_records_conn(&conn, "memory")?.into_iter().map(|(_, v)| v).collect();

        let mut root = Map::new();
        root.insert("schema".to_owned(), json!(schema));
        root.insert("deviceId".to_owned(), Value::String(device_id));
        root.insert("settings".to_owned(), settings);
        root.insert("tasks".to_owned(), Value::Array(tasks));
        root.insert("log".to_owned(), Value::Array(log));
        root.insert("memories".to_owned(), Value::Array(memories));
        Ok(Value::Object(root))
    }

    /// Writes [`Self::export_legacy_atlas_state`] atomically to `legacy_path` (`tmp` + `sync_all` + `rename`).
    /// Returns the number of bytes written.
    pub fn write_legacy_mirror(&self, legacy_path: &Path) -> Result<usize, Failure> {
        let json = self.export_legacy_atlas_state()?;
        let text = serde_json::to_string(&json).map_err(|e| Failure::bug(&format!("serialize mirror failed: {e}")))?;
        write_atomic(legacy_path, text.as_bytes())?;
        Ok(text.len())
    }
}

/// Returns `true` when `key` holds a secret that must stay in the OS keystore and never enter SQLite.
/// Matches `Secrets.isSecret` on Android plus `vault_`, `broker_`, and `oauth_` prefixes.
pub fn is_secret_key(key: &str) -> bool {
    matches!(key, "sync_code" | "gemini_key" | "keyshare_meta" | "keyshare_inbox")
        || key.starts_with("keys_")
        || key.starts_with("key_")
        || key.starts_with("vault_")
        || key.starts_with("broker_")
        || key.starts_with("oauth_")
}

/// Produces canonical JSON matching `atlas_rules::sync::canonical` (UTF-16 key order, JS number formatting).
pub fn canonical_json(v: &Value) -> String {
    let mut out = String::new();
    write_canonical(v, &mut out);
    out
}

/// Computes the lowercase hex SHA-1 fingerprint of `canonical_json(v)`, matching sync's fingerprint.
pub fn fingerprint(v: &Value) -> String {
    sha1_hex(canonical_json(v).as_bytes())
}

fn sha1_hex(bytes: &[u8]) -> String {
    let digest = Sha1::digest(bytes);
    let mut s = String::with_capacity(40);
    for b in digest {
        let _ = write!(s, "{b:02x}");
    }
    s
}

fn run_migrations(conn: &Connection) -> Result<(), Failure> {
    conn.execute_batch("CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);")
        .map_err(|e| Failure::bug(&format!("create meta table failed: {e}")))?;
    let version = read_schema_version(conn)?;
    if version < 1 {
        let tx = conn.unchecked_transaction().map_err(|e| Failure::bug(&format!("begin migration 1 failed: {e}")))?;
        tx.execute_batch(
            "CREATE TABLE IF NOT EXISTS records (
                 kind TEXT NOT NULL,
                 id TEXT NOT NULL,
                 body TEXT NOT NULL,
                 updated_at INTEGER NOT NULL DEFAULT 0,
                 device TEXT NOT NULL DEFAULT '',
                 deleted INTEGER NOT NULL DEFAULT 0,
                 PRIMARY KEY (kind, id)
             );
             CREATE INDEX IF NOT EXISTS idx_records_kind_updated
                 ON records (kind, deleted, updated_at DESC);
             CREATE TABLE IF NOT EXISTS outbox (
                 kind TEXT NOT NULL,
                 id TEXT NOT NULL,
                 at INTEGER NOT NULL,
                 deleted INTEGER NOT NULL DEFAULT 0,
                 PRIMARY KEY (kind, id)
             );
             CREATE TABLE IF NOT EXISTS chat_messages (
                 chat_id TEXT NOT NULL,
                 seq INTEGER NOT NULL,
                 id TEXT NOT NULL UNIQUE,
                 body TEXT NOT NULL,
                 at INTEGER NOT NULL DEFAULT 0,
                 PRIMARY KEY (chat_id, seq)
             );
             CREATE TABLE IF NOT EXISTS kv (
                 key TEXT PRIMARY KEY,
                 value TEXT NOT NULL
             );
             CREATE VIRTUAL TABLE IF NOT EXISTS fts_records USING fts5(
                 kind UNINDEXED,
                 id UNINDEXED,
                 title,
                 text,
                 detail,
                 tokenize='unicode61'
             );",
        )
        .map_err(|e| Failure::bug(&format!("migration 1 failed: {e}")))?;
        tx.execute(
            "INSERT INTO meta(key, value) VALUES ('schema_version', ?1)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![SCHEMA_VERSION.to_string()],
        )
        .map_err(|e| Failure::bug(&format!("record schema_version failed: {e}")))?;
        tx.commit().map_err(|e| Failure::bug(&format!("commit migration 1 failed: {e}")))?;
    }
    Ok(())
}

fn read_schema_version(conn: &Connection) -> Result<i64, Failure> {
    let raw: Option<String> = conn
        .query_row("SELECT value FROM meta WHERE key = 'schema_version'", [], |r| r.get(0))
        .optional()
        .map_err(|e| Failure::bug(&format!("read schema_version failed: {e}")))?;
    Ok(raw.and_then(|s| s.parse().ok()).unwrap_or(0))
}

fn put_record_tx(
    conn: &Connection,
    kind: &str,
    id: &str,
    body: &Value,
    updated_at: i64,
    device: &str,
) -> Result<(), Failure> {
    let text = serde_json::to_string(body).map_err(|e| Failure::bug(&format!("serialize record failed: {e}")))?;
    conn.execute(
        "INSERT INTO records(kind, id, body, updated_at, device, deleted) VALUES (?1, ?2, ?3, ?4, ?5, 0)
         ON CONFLICT(kind, id) DO UPDATE SET
             body = excluded.body,
             updated_at = excluded.updated_at,
             device = excluded.device,
             deleted = 0",
        params![kind, id, text, updated_at, device],
    )
    .map_err(|e| Failure::bug(&format!("upsert record failed: {e}")))?;

    let (title, body_text, detail) = extract_fts_fields(body);
    conn.execute("DELETE FROM fts_records WHERE kind = ?1 AND id = ?2", params![kind, id])
        .map_err(|e| Failure::bug(&format!("delete old fts row failed: {e}")))?;
    if !title.is_empty() || !body_text.is_empty() || !detail.is_empty() {
        conn.execute(
            "INSERT INTO fts_records(kind, id, title, text, detail) VALUES (?1, ?2, ?3, ?4, ?5)",
            params![kind, id, title, body_text, detail],
        )
        .map_err(|e| Failure::bug(&format!("insert fts row failed: {e}")))?;
    }
    Ok(())
}

fn list_records_conn(conn: &Connection, kind: &str) -> Result<Vec<(String, Value)>, Failure> {
    let mut stmt = conn
        .prepare("SELECT id, body FROM records WHERE kind = ?1 AND deleted = 0 ORDER BY id ASC")
        .map_err(|e| Failure::bug(&format!("prepare list_records failed: {e}")))?;
    let rows = stmt
        .query_map(params![kind], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .map_err(|e| Failure::bug(&format!("query list_records failed: {e}")))?;
    let mut out = Vec::new();
    for row in rows {
        let (id, raw) = row.map_err(|e| Failure::bug(&format!("read record row failed: {e}")))?;
        let val = serde_json::from_str(&raw).map_err(|e| Failure::bug(&format!("parse stored record JSON: {e}")))?;
        out.push((id, val));
    }
    Ok(out)
}

fn extract_fts_fields(v: &Value) -> (String, String, String) {
    let str_field = |keys: &[&str]| -> String {
        keys.iter()
            .filter_map(|k| v.get(*k).and_then(Value::as_str))
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    };
    let title = str_field(&["title", "name"]);
    let text = str_field(&["text", "notes", "content"]);
    let detail = str_field(&["detail", "blockedReason", "skipReason"]);
    (title, text, detail)
}

fn sanitize_fts_query(query: &str) -> Option<String> {
    let mut tokens = Vec::new();
    let mut cur = String::new();
    for c in query.chars() {
        if c.is_alphanumeric() || c == '_' {
            cur.push(c);
        } else if !cur.is_empty() {
            tokens.push(format!("\"{}\"*", cur.replace('"', "\"\"")));
            cur.clear();
        }
    }
    if !cur.is_empty() {
        tokens.push(format!("\"{}\"*", cur.replace('"', "\"\"")));
    }
    if tokens.is_empty() { None } else { Some(tokens.join(" ")) }
}

fn copy_unreadable_aside(legacy_path: &Path, now_ms: i64) {
    if !legacy_path.exists() {
        return;
    }
    let name = format!("atlas-state.unreadable-{now_ms}.json");
    let dest = match legacy_path.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.join(name),
        _ => PathBuf::from(name),
    };
    if let Err(e) = std::fs::copy(legacy_path, &dest) {
        tracing::warn!(target: "atlas::store", error = %e, "failed to copy unreadable legacy state aside");
    }
}

fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), Failure> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|e| Failure::bug(&format!("mirror mkdir failed: {e}")))?;
    }
    let tmp = path.with_extension("json.tmp");
    {
        let mut f = File::create(&tmp).map_err(|e| Failure::bug(&format!("mirror create tmp failed: {e}")))?;
        f.write_all(bytes).map_err(|e| Failure::bug(&format!("mirror write tmp failed: {e}")))?;
        f.sync_all().map_err(|e| Failure::bug(&format!("mirror fsync failed: {e}")))?;
    }
    std::fs::rename(&tmp, path).map_err(|e| Failure::bug(&format!("mirror rename failed: {e}")))
}

fn write_canonical(v: &Value, out: &mut String) {
    match v {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => out.push_str(&js_num_str(n.as_f64().unwrap_or(f64::NAN))),
        Value::String(s) => quote_units(&s.encode_utf16().collect::<Vec<_>>(), out),
        Value::Array(a) => {
            out.push('[');
            for (i, x) in a.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                write_canonical(x, out);
            }
            out.push(']');
        }
        Value::Object(o) => {
            let mut keys: Vec<&String> = o.keys().collect();
            keys.sort_by(|a, b| a.encode_utf16().cmp(b.encode_utf16()));
            out.push('{');
            for (i, k) in keys.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                quote_units(&k.encode_utf16().collect::<Vec<_>>(), out);
                out.push(':');
                write_canonical(&o[*k], out);
            }
            out.push('}');
        }
    }
}

fn js_num_str(x: f64) -> String {
    if x.is_nan() {
        return "NaN".into();
    }
    if x.is_infinite() {
        return if x > 0.0 { "Infinity".into() } else { "-Infinity".into() };
    }
    if x == 0.0 {
        return "0".into();
    }
    let sci = format!("{:e}", x.abs());
    let (mant, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let digits: String = mant.chars().filter(char::is_ascii_digit).collect();
    let k = i32::try_from(digits.len()).unwrap_or(i32::MAX);
    let n = exp + 1;
    let sign = if x < 0.0 { "-" } else { "" };
    let body = if k <= n && n <= 21 {
        format!("{digits}{}", "0".repeat(usize::try_from(n - k).unwrap_or(0)))
    } else if 0 < n && n <= 21 {
        let (int_part, frac_part) = digits.split_at(usize::try_from(n).unwrap_or(0));
        format!("{int_part}.{frac_part}")
    } else if -6 < n && n <= 0 {
        format!("0.{}{digits}", "0".repeat(usize::try_from(-n).unwrap_or(0)))
    } else {
        let e = n - 1;
        let es = if e >= 0 { format!("+{e}") } else { e.to_string() };
        if k == 1 { format!("{digits}e{es}") } else { format!("{}.{}e{es}", &digits[..1], &digits[1..]) }
    };
    format!("{sign}{body}")
}

fn quote_units(units: &[u16], out: &mut String) {
    out.push('"');
    let mut i = 0;
    while i < units.len() {
        let u = units[i];
        match u {
            0x22 => out.push_str("\\\""),
            0x5C => out.push_str("\\\\"),
            0x08 => out.push_str("\\b"),
            0x0C => out.push_str("\\f"),
            0x0A => out.push_str("\\n"),
            0x0D => out.push_str("\\r"),
            0x09 => out.push_str("\\t"),
            0xD800..=0xDBFF if units.get(i + 1).is_some_and(|n| (0xDC00..=0xDFFF).contains(n)) => {
                out.extend(char::decode_utf16([u, units[i + 1]]).filter_map(Result::ok));
                i += 1;
            }
            0..=0x1F | 0xD800..=0xDFFF => {
                let _ = write!(out, "\\u{u:04x}");
            }
            _ => out.extend(char::decode_utf16([u]).filter_map(Result::ok)),
        }
        i += 1;
    }
    out.push('"');
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::print_stdout)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn tmp_dir(tag: &str) -> PathBuf {
        static N: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "atlas-core-store-{tag}-{}-{}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn sample_seed(now: i64, alarm: bool) -> Value {
        let m = 60_000i64;
        let mut tasks = vec![
            json!({
                "id": "t-1", "title": "Read 20 pages", "notes": "Chapter 4 🚀", "priority": "normal",
                "startAt": now - 50 * m, "durationMin": 30, "recurrence": "none", "status": "awaiting",
                "createdAt": now - 120 * m, "updatedAt": now - 60 * m, "version": 2, "deviceId": "seed",
                "completedAt": null, "blockedReason": "", "skipReason": "", "seriesId": null,
                "remindedAt": now - 50 * m, "nextCheckAt": now - 20 * m, "promptedAt": now - 20 * m,
                "followUpsSent": 0, "futureField": { "nested": [1, 2, 3] }
            }),
            json!({
                "id": "t-2", "title": "Fix bike", "notes": "", "priority": "normal",
                "startAt": null, "durationMin": 45, "recurrence": "none", "status": "blocked",
                "createdAt": now - 120 * m, "updatedAt": now - 60 * m, "version": 2, "deviceId": "seed",
                "completedAt": null, "blockedReason": "Waiting for the part", "skipReason": "",
                "seriesId": null, "remindedAt": null, "nextCheckAt": null, "promptedAt": null, "followUpsSent": 0
            }),
        ];
        if alarm {
            tasks.push(json!({
                "id": "t-3", "title": "Pick up my sister", "notes": "", "priority": "high",
                "startAt": now - 20_000, "durationMin": 15, "recurrence": "none", "status": "planned",
                "createdAt": now - 120 * m, "updatedAt": now - 60 * m, "version": 2, "deviceId": "seed",
                "completedAt": null, "blockedReason": "", "skipReason": "", "seriesId": null,
                "remindedAt": null, "nextCheckAt": null, "promptedAt": null, "followUpsSent": 0
            }));
        }
        json!({
            "schema": 1,
            "deviceId": "seed",
            "settings": {
                "name": "Anjy", "tone": "firm", "quietStart": "23:59", "quietEnd": "00:00",
                "graceMin": 15, "followUps": 1, "sound": true, "avatarOn": true,
                "speakReplies": false, "theme": if alarm { "hud" } else { "dark" },
                "wakeWord": true, "extraSetting": "keep-me"
            },
            "tasks": tasks,
            "log": [{
                "id": "l-1", "at": now - 20 * m, "type": "checkin", "taskId": "t-1",
                "title": "Read 20 pages", "detail": "Checked in"
            }],
            "memories": [{
                "id": "m-1", "text": "My chess goal is 1500", "createdAt": now - 300 * m
            }]
        })
    }

    #[test]
    fn wal_mode_and_migrations_are_idempotent() {
        let dir = tmp_dir("wal");
        let db = dir.join("atlas.db");
        let s1 = Store::open(&db).unwrap();
        assert_eq!(s1.journal_mode().unwrap().to_ascii_lowercase(), "wal");
        assert_eq!(s1.schema_version().unwrap(), SCHEMA_VERSION);
        drop(s1);
        let s2 = Store::open(&db).unwrap();
        assert_eq!(s2.schema_version().unwrap(), SCHEMA_VERSION);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn refuses_secret_keys_in_kv() {
        let s = Store::open_in_memory().unwrap();
        for key in [
            "sync_code",
            "keys_gemini",
            "key_openai",
            "gemini_key",
            "keyshare_meta",
            "keyshare_inbox",
            "vault_x",
            "broker_bybit",
            "oauth_g",
        ] {
            let err = s.kv_set(key, "super-secret").unwrap_err();
            assert!(matches!(err.kind, Kind::PermissionDenied(_)), "expected refusal for {key}, got {err:?}");
            assert_eq!(s.kv_get(key).unwrap(), None);
        }
        s.kv_set("theme2", "dark").unwrap();
        assert_eq!(s.kv_get("theme2").unwrap().as_deref(), Some("dark"));
        s.kv_delete("theme2").unwrap();
        assert_eq!(s.kv_get("theme2").unwrap(), None);
    }

    #[test]
    fn corrupt_legacy_file_is_copied_aside_and_untouched() {
        let dir = tmp_dir("corrupt");
        let legacy = dir.join("atlas-state.json");
        let bad = b"{not valid json";
        std::fs::write(&legacy, bad).unwrap();

        let store = Store::open(dir.join("atlas.db")).unwrap();
        let err = store.import_legacy_atlas_state(&legacy, 1_700_000_000_000).unwrap_err();
        assert_eq!(err.kind, Kind::Bug);
        assert_eq!(store.meta_get("imported_from").unwrap(), None);
        assert_eq!(std::fs::read(&legacy).unwrap(), bad);
        let aside = dir.join("atlas-state.unreadable-1700000000000.json");
        assert!(aside.exists());
        assert_eq!(std::fs::read(&aside).unwrap(), bad);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn verified_import_and_atomic_mirror_round_trip() {
        let dir = tmp_dir("roundtrip");
        for (name, alarm) in [("dark", false), ("hud-alarm", true)] {
            let sub = dir.join(name);
            std::fs::create_dir_all(&sub).unwrap();
            let legacy = sub.join("atlas-state.json");
            let seed = sample_seed(1_797_800_000_000, alarm);
            let orig_bytes = serde_json::to_vec_pretty(&seed).unwrap();
            std::fs::write(&legacy, &orig_bytes).unwrap();

            let store = Store::open(sub.join("atlas.db")).unwrap();
            let rep = store.import_legacy_atlas_state(&legacy, 1_797_800_001_000).unwrap();
            assert!(!rep.already_imported);
            assert_eq!(rep.counts.get("task").copied(), Some(seed["tasks"].as_array().unwrap().len()));
            assert_eq!(rep.counts.get("memory").copied(), Some(1));
            assert_eq!(rep.counts.get("log").copied(), Some(1));
            assert_eq!(rep.counts.get("settings").copied(), Some(1));
            // Original file untouched byte-for-byte.
            assert_eq!(std::fs::read(&legacy).unwrap(), orig_bytes);

            // Second import is a no-op.
            let rep2 = store.import_legacy_atlas_state(&legacy, 1_797_800_002_000).unwrap();
            assert!(rep2.already_imported);
            assert_eq!(rep2.fingerprint, rep.fingerprint);

            // Export preserves unknown fields and fingerprints match every record.
            let exported = store.export_legacy_atlas_state().unwrap();
            assert_eq!(fingerprint(&exported["settings"]), fingerprint(&seed["settings"]));
            assert_eq!(exported["settings"]["extraSetting"], "keep-me");
            assert_eq!(exported["tasks"][0]["futureField"]["nested"][2], 3);

            // Atomic mirror overwrites cleanly (including Windows).
            let mirror = sub.join("mirror-state.json");
            let b1 = store.write_legacy_mirror(&mirror).unwrap();
            let b2 = store.write_legacy_mirror(&mirror).unwrap();
            assert_eq!(b1, b2);
            let mirrored: Value = serde_json::from_slice(&std::fs::read(&mirror).unwrap()).unwrap();
            assert_eq!(fingerprint(&mirrored), fingerprint(&exported));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn crud_chat_and_fts_search_work_safely() {
        let s = Store::open_in_memory().unwrap();
        s.put_record(
            "task",
            "t1",
            &json!({"id": "t1", "title": "Buy groceries", "notes": "Milk and sourdough"}),
            10,
            "phone",
        )
        .unwrap();
        s.put_record("memory", "m1", &json!({"id": "m1", "text": "Chess rating goal is 1500"}), 11, "phone").unwrap();
        s.put_record("log", "l1", &json!({"id": "l1", "title": "Gym", "detail": "Finished squats"}), 12, "phone")
            .unwrap();

        assert_eq!(s.search("sourdough", None, 10).unwrap().len(), 1);
        assert_eq!(s.search("chess", Some("memory"), 10).unwrap()[0].id, "m1");
        assert!(s.search("chess", Some("task"), 10).unwrap().is_empty());
        // Weird punctuation / FTS operators never fail.
        for q in ["", "   ", "\"unclosed", "a OR NOT NEAR * ()", "!!!---..."] {
            let _ = s.search(q, None, 10).unwrap();
        }

        // Delete removes from both active reads and FTS.
        s.delete_record("task", "t1", 20).unwrap();
        assert_eq!(s.get_record("task", "t1").unwrap(), None);
        assert!(s.search("sourdough", None, 10).unwrap().is_empty());

        // Chat ordering.
        assert_eq!(s.put_chat_message("c1", "msg1", &json!({"id": "msg1", "text": "hi"}), 1).unwrap(), 1);
        assert_eq!(s.put_chat_message("c1", "msg2", &json!({"id": "msg2", "text": "yo"}), 2).unwrap(), 2);
        let msgs = s.list_chat_messages("c1", 10).unwrap();
        assert_eq!(msgs.len(), 2);
        assert_eq!(msgs[1]["text"], "yo");
    }

    #[test]
    fn debouncer_coalesces_writes() {
        let mut d = MirrorDebouncer::new(Duration::from_millis(200));
        let t0 = Instant::now();
        assert!(!d.take_due(t0));
        d.mark_dirty(t0);
        assert!(d.is_dirty());
        assert!(!d.take_due(t0 + Duration::from_millis(100)));
        d.mark_dirty(t0 + Duration::from_millis(150));
        assert!(!d.take_due(t0 + Duration::from_millis(300)));
        assert!(d.take_due(t0 + Duration::from_millis(350)));
        assert!(!d.is_dirty());
    }

    #[test]
    fn measure_fts_10k_and_wal_vs_json_bytes() {
        let dir = tmp_dir("measure");
        let db = dir.join("measure.db");
        let wal = dir.join("measure.db-wal");
        let store = Store::open(&db).unwrap();
        let mut conn = store.lock().unwrap();
        let tx = conn.transaction().unwrap();
        for i in 0..10_000usize {
            let (kind, body) = match i % 3 {
                0 => (
                    "task",
                    json!({
                        "id": format!("t{i}"), "title": format!("Task {i} project atlas"),
                        "notes": if i == 7776 { "specialneedle quantum bicycle" } else { "routine daily planning note" },
                        "updatedAt": i
                    }),
                ),
                1 => (
                    "memory",
                    json!({ "id": format!("m{i}"), "text": format!("Remember fact {i} about Rust SQLite"), "createdAt": i }),
                ),
                _ => (
                    "log",
                    json!({ "id": format!("l{i}"), "at": i, "title": format!("Log {i}"), "detail": "completed check-in" }),
                ),
            };
            put_record_tx(&tx, kind, &format!("r{i}"), &body, i64::try_from(i).unwrap(), "bench").unwrap();
        }
        tx.commit().unwrap();
        // Checkpoint so the subsequent single-row WAL delta is measured cleanly.
        conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);").unwrap();
        drop(conn);

        let wal_before = std::fs::metadata(&wal).map_or(0, |m| m.len());
        let t0 = Instant::now();
        let hits = store.search("specialneedle", None, 10).unwrap();
        let fts_us = t0.elapsed().as_micros();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].id, "r7776");

        store
            .put_record(
                "task",
                "r0",
                &json!({"id": "t0", "title": "Task 0 project atlas", "notes": "one edited field", "updatedAt": 99_999}),
                99_999,
                "bench",
            )
            .unwrap();
        let wal_after = std::fs::metadata(&wal).map_or(0, |m| m.len());
        let mirror_bytes = store.write_legacy_mirror(&dir.join("atlas-state.json")).unwrap();
        println!(
            "MEASURE: fts_10k_us={fts_us} wal_delta_bytes={} full_json_mirror_bytes={mirror_bytes}",
            wal_after.saturating_sub(wal_before)
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
