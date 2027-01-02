//! # The on-device store (ARCHITECTURE §2.3)
//!
//! One SQLite database per device, in WAL mode, one row per record. Today the phone keeps its reminders, memories,
//! Log and settings as one JSON document (`atlas-state.json`) and rewrites the whole file on every edit; here an edit
//! is one row, and searching ten thousand memories and messages is an index lookup (FTS5) instead of a scan.
//!
//! ## The legacy file, and why nothing can be lost
//!
//! During the transition the old file stays the user's safety net: reinstalling the previous Atlas, or the phone's
//! Kotlin path taking over after a failure, must find everything there. So:
//!
//! 1. **The file is only ever read by the import.** [`Store::attach_legacy`] opens it read-only; nothing is renamed,
//!    moved or deleted. An unreadable file is *copied* aside (`atlas-state.unreadable-<ms>.json`), never changed.
//! 2. **The import is one transaction, verified before it commits.** Every element of every array becomes a row whose
//!    body is the element exactly as it was (fields this version doesn't know included; an element without an id, a
//!    duplicate id, even a non-object, keeps its place under a made-up row key). The document is then rebuilt from the
//!    rows inside the same transaction and compared with the original, per kind (count and every record's
//!    fingerprint: the same canonical JSON + SHA-1 that sync uses) and as a whole. Any difference rolls back.
//! 3. **A mirror keeps the file current** ([`Store::flush_mirror`]): after a change, the document is rebuilt from the
//!    rows and written atomically (temporary file, fsync, rename), at most [`MIRROR_DELAY`] later so a burst of edits
//!    is one write. The phone also flushes when Atlas leaves the screen, and before every write of the sync state: that
//!    state says which records this device has, so a file that is behind it would read as "the user deleted these".
//! 4. **Whoever wrote the file last wins.** The store remembers the hash of the bytes it last mirrored, and while it
//!    writes a new mirror also the hash of that one (noted *before* the file is replaced, so its own file is never taken
//!    for someone else's, whatever fails in between). Where the file system can't promise that a replaced file stays
//!    replaced after a power cut ([`crate::disk`]), the hashes of the mirrors before it are kept as well. If the file
//!    has none of these hashes, someone else wrote it (the previous Atlas after a rollback, the Kotlin fallback), so it
//!    is newer than the store: it is imported again, and the mirror never writes over it. Edits the store had not
//!    mirrored yet are kept aside first (`atlas-state.store-<ms>.json`).
//!
//! ## What is in the database
//!
//! | Table | Holds |
//! |---|---|
//! | `records(n, kind, id, body, fp, pos, updated_at, device, search)` | every record: `kind` is task / memory / log / settings / chat / …, `pos` keeps the file's order, `fp` the fingerprint, `search` the text that is indexed |
//! | `fts` | the FTS5 index over `records.search` (external content: the text is stored once), kept current by triggers |
//! | `kv` | small preferences; refuses anything secret-shaped ([`is_secret_key`]): keys live in the Android Keystore / DPAPI |
//! | `meta` | the schema version, the import's facts, the mirror's hash, the legacy document's other top-level fields |
//!
//! Secrets never enter SQLite. The database file is in app-private storage, which Android encrypts per user.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Map, Value, json};
use sha1::{Digest as _, Sha1};

use crate::{Failure, Kind, rt};

/// The newest schema version this code writes.
pub const SCHEMA_VERSION: i64 = 1;
/// How long after a change the mirror is written (edits in between share one write).
pub const MIRROR_DELAY: Duration = Duration::from_secs(2);

/// Top-level arrays of `atlas-state.json` that become one row per element: (field, kind).
pub const LEGACY_ARRAYS: [(&str, &str); 3] = [("tasks", "task"), ("log", "log"), ("memories", "memory")];
/// The top-level object that becomes one row: (field, kind); its row id is [`SETTINGS_ID`].
pub const LEGACY_SETTINGS: (&str, &str) = ("settings", "settings");
/// The settings row's id.
pub const SETTINGS_ID: &str = "main";
/// Fields whose text is searchable, in any kind.
const SEARCH_FIELDS: [&str; 8] = ["title", "text", "notes", "detail", "name", "goal", "blockedReason", "skipReason"];

/// A record's fingerprint: SHA-1 of its canonical JSON, exactly as sync computes it (`atlas_rules::sync`).
pub fn fingerprint(v: &Value) -> String {
    atlas_rules::sync::fingerprint(&atlas_rules::sync::canonical(v))
}

/// Whether `key` names a secret, which never goes into SQLite (`Secrets.isSecret` on the phone, plus vault, broker
/// and OAuth names).
pub fn is_secret_key(key: &str) -> bool {
    matches!(key, "sync_code" | "gemini_key" | "keyshare_meta" | "keyshare_inbox")
        || ["keys_", "key_", "vault_", "broker_", "oauth_"].iter().any(|p| key.starts_with(p))
}

/// What [`Store::attach_legacy`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Attach {
    /// No file and nothing imported yet: a new install.
    Fresh,
    /// The file was imported for the first time.
    Imported,
    /// The file had changed since the last mirror (someone else wrote it) and was imported again.
    Reimported,
    /// The file is the store's own last mirror: the store is current.
    Current,
    /// The file was missing; the store had the data and wrote it again.
    RecreatedFile,
    /// The file was unreadable; it was copied aside and the store (which had the data) wrote a readable one.
    KeptStoreFileUnreadable,
}

/// What [`Store::attach_legacy`] found and did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttachReport {
    /// What happened.
    pub action: Attach,
    /// Records per kind now in the store's legacy document.
    pub counts: BTreeMap<String, usize>,
    /// The fingerprint of the whole legacy document now in the store.
    pub fingerprint: String,
}

/// What [`Store::save_legacy_state`] wrote.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SaveReport {
    /// Rows inserted or changed (a body, or only a position).
    pub rows_written: usize,
    /// Rows deleted.
    pub rows_deleted: usize,
}

/// What [`Store::flush_mirror`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mirror {
    /// No legacy file attached (tests, the PC).
    NotAttached,
    /// Nothing changed since the last mirror.
    Clean,
    /// The file was written: this many bytes.
    Written(usize),
    /// Someone else had written the file since the last mirror; it was imported instead of overwritten.
    Reimported,
}

/// One full-text search match.
#[derive(Clone, Debug, PartialEq)]
pub struct SearchHit {
    /// The record's kind.
    pub kind: String,
    /// The record's row id (its own id, unless it had none).
    pub id: String,
    /// A short piece of the matching text, the match in `[brackets]`.
    pub snippet: String,
    /// BM25 rank (lower is a better match).
    pub score: f64,
}

/// The store. Cheap to clone (a handle); every method is safe from any thread.
#[derive(Clone)]
pub struct Store {
    inner: Arc<Inner>,
}

struct Inner {
    conn: Mutex<Connection>,
    legacy: Mutex<Option<PathBuf>>,
    mirror_scheduled: AtomicBool,
    mirror_delay: Mutex<Option<Duration>>,
}

impl std::fmt::Debug for Store {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Store")
    }
}

fn bug(what: &str, e: impl std::fmt::Display) -> Failure {
    Failure::bug(&format!("store: {what}: {e}"))
}

fn sha1_hex(bytes: &[u8]) -> String {
    let mut s = String::with_capacity(40);
    for b in Sha1::digest(bytes) {
        let _ = write!(s, "{b:02x}");
    }
    s
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

impl Store {
    /// Opens (or creates) the database at `path`: WAL, `synchronous=FULL`, migrations applied.
    pub fn open(path: impl AsRef<Path>) -> Result<Store, Failure> {
        let conn = Connection::open(path.as_ref()).map_err(|e| bug("open", e))?;
        Store::init(conn)
    }

    /// A store in memory (tests).
    pub fn open_in_memory() -> Result<Store, Failure> {
        Store::init(Connection::open_in_memory().map_err(|e| bug("open in memory", e))?)
    }

    fn init(conn: Connection) -> Result<Store, Failure> {
        // WAL: a commit appends to the log instead of rewriting pages in place, and readers never block the writer.
        // FULL: every commit is forced to the disk before it counts as saved, as 0.12's file was. NORMAL would let a
        // power cut take the last commits back while the sync state (forced to the disk at once) already says this
        // device has those records: the next sync would read that as "the user deleted them" and delete them on the
        // other device too (R19-R1).
        conn.execute_batch(
            "PRAGMA journal_mode = WAL; PRAGMA synchronous = FULL; PRAGMA busy_timeout = 5000; PRAGMA foreign_keys = ON;",
        )
        .map_err(|e| bug("pragmas", e))?;
        migrate(&conn)?;
        Ok(Store {
            inner: Arc::new(Inner {
                conn: Mutex::new(conn),
                legacy: Mutex::new(None),
                mirror_scheduled: AtomicBool::new(false),
                mirror_delay: Mutex::new(Some(MIRROR_DELAY)),
            }),
        })
    }

    fn lock(&self) -> Result<MutexGuard<'_, Connection>, Failure> {
        self.inner.conn.lock().map_err(|_| Failure::bug("store: connection lock poisoned"))
    }

    /// How the mirror is timed: `Some(delay)` writes it that long after a change (the default, [`MIRROR_DELAY`]);
    /// `None` leaves it to explicit [`Store::flush_mirror`] calls (tests and measurements).
    pub fn set_mirror_delay(&self, delay: Option<Duration>) {
        if let Ok(mut d) = self.inner.mirror_delay.lock() {
            *d = delay;
        }
    }

    /// SQLite's journal mode ("wal").
    pub fn journal_mode(&self) -> Result<String, Failure> {
        self.lock()?.query_row("PRAGMA journal_mode", [], |r| r.get(0)).map_err(|e| bug("journal mode", e))
    }

    /// SQLite's `synchronous` setting on this store's own connection (2 is FULL: every commit is forced to the disk).
    pub fn synchronous(&self) -> Result<i64, Failure> {
        self.lock()?.query_row("PRAGMA synchronous", [], |r| r.get(0)).map_err(|e| bug("synchronous", e))
    }

    /// The schema version the database is at.
    pub fn schema_version(&self) -> Result<i64, Failure> {
        let conn = self.lock()?;
        Ok(meta_get(&conn, "schema_version")?.and_then(|v| v.parse().ok()).unwrap_or(0))
    }

    /// A fact the store keeps about itself (`imported_from`, `imported_at`, `import_fingerprint`, `mirror_hash`, …).
    pub fn meta_get(&self, key: &str) -> Result<Option<String>, Failure> {
        let conn = self.lock()?;
        meta_get(&conn, key)
    }

    // ------------------------------------------------------------------------------------------------ records

    /// Adds or changes one record (one row). A new record goes after the others of its kind. Returns whether a row
    /// was written (false: it was already exactly this).
    pub fn put_record(
        &self,
        kind: &str,
        id: &str,
        body: &Value,
        updated_at: i64,
        device: &str,
    ) -> Result<bool, Failure> {
        let mut conn = self.lock()?;
        let tx = conn.transaction().map_err(|e| bug("begin", e))?;
        let fp = fingerprint(body);
        let old: Option<(String, f64)> = tx
            .query_row("SELECT fp, pos FROM records WHERE kind = ?1 AND id = ?2", params![kind, id], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .optional()
            .map_err(|e| bug("read", e))?;
        let written = match old {
            Some((old_fp, _)) if old_fp == fp => false,
            Some((_, pos)) => {
                write_row(&tx, kind, id, body, &fp, pos, updated_at, device, true)?;
                true
            }
            None => {
                let pos: f64 = tx
                    .query_row(
                        "SELECT COALESCE(MAX(pos), -1.0) + 1.0 FROM records WHERE kind = ?1",
                        params![kind],
                        |r| r.get(0),
                    )
                    .map_err(|e| bug("next position", e))?;
                write_row(&tx, kind, id, body, &fp, pos, updated_at, device, false)?;
                true
            }
        };
        let legacy = is_legacy_kind(kind);
        if written && legacy {
            ensure_row_backed(&tx, field_of(kind))?;
            meta_set(&tx, "mirror_dirty", "1")?;
            meta_set(&tx, "has_legacy", "1")?;
        }
        tx.commit().map_err(|e| bug("commit", e))?;
        drop(conn);
        if written && legacy {
            self.schedule_mirror();
        }
        Ok(written)
    }

    /// One record's body, if it exists.
    pub fn get_record(&self, kind: &str, id: &str) -> Result<Option<Value>, Failure> {
        let conn = self.lock()?;
        let raw: Option<String> = conn
            .query_row("SELECT body FROM records WHERE kind = ?1 AND id = ?2", params![kind, id], |r| r.get(0))
            .optional()
            .map_err(|e| bug("get", e))?;
        raw.map(|t| serde_json::from_str(&t).map_err(|e| bug("stored body isn't JSON", e))).transpose()
    }

    /// Every record of `kind` in order, as (row id, body).
    pub fn list_records(&self, kind: &str) -> Result<Vec<(String, Value)>, Failure> {
        let conn = self.lock()?;
        list_kind(&conn, kind)
    }

    /// Deletes one record. Returns whether it existed.
    pub fn delete_record(&self, kind: &str, id: &str) -> Result<bool, Failure> {
        let mut conn = self.lock()?;
        let tx = conn.transaction().map_err(|e| bug("begin", e))?;
        let n = tx
            .execute("DELETE FROM records WHERE kind = ?1 AND id = ?2", params![kind, id])
            .map_err(|e| bug("delete", e))?;
        let legacy = n > 0 && is_legacy_kind(kind);
        if legacy {
            meta_set(&tx, "mirror_dirty", "1")?;
        }
        tx.commit().map_err(|e| bug("commit", e))?;
        drop(conn);
        if legacy {
            self.schedule_mirror();
        }
        Ok(n > 0)
    }

    /// Adds or changes a chat message (kind "chat" for the main chat, `"chat:<id>"` for another). Returns whether a
    /// row was written.
    pub fn put_chat_message(&self, chat_id: &str, id: &str, body: &Value, at: i64) -> Result<bool, Failure> {
        self.put_record(&chat_kind(chat_id), id, body, at, "")
    }

    /// The newest `limit` messages of a chat, oldest first.
    pub fn list_chat_messages(&self, chat_id: &str, limit: usize) -> Result<Vec<Value>, Failure> {
        let conn = self.lock()?;
        let all = list_kind(&conn, &chat_kind(chat_id))?;
        drop(conn);
        let skip = all.len().saturating_sub(limit);
        Ok(all.into_iter().skip(skip).map(|(_, v)| v).collect())
    }

    // ------------------------------------------------------------------------------------------------ kv

    /// A small preference.
    pub fn kv_get(&self, key: &str) -> Result<Option<String>, Failure> {
        self.lock()?
            .query_row("SELECT value FROM kv WHERE key = ?1", params![key], |r| r.get(0))
            .optional()
            .map_err(|e| bug("kv get", e))
    }

    /// Sets a small preference. Refuses secret names: those live in the Keystore / DPAPI, never here.
    pub fn kv_set(&self, key: &str, value: &str) -> Result<(), Failure> {
        if is_secret_key(key) {
            return Err(Failure::new(Kind::PermissionDenied(
                "the key store (secrets never go in the database)".into(),
            )));
        }
        self.lock()?
            .execute(
                "INSERT INTO kv(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![key, value],
            )
            .map(|_| ())
            .map_err(|e| bug("kv set", e))
    }

    /// Removes a preference.
    pub fn kv_delete(&self, key: &str) -> Result<(), Failure> {
        self.lock()?.execute("DELETE FROM kv WHERE key = ?1", params![key]).map(|_| ()).map_err(|e| bug("kv delete", e))
    }

    // ------------------------------------------------------------------------------------------------ search

    /// Records whose text matches every word of `query` (each word as a prefix; accents ignored), best first. Any
    /// input is safe: punctuation and FTS5 operators are treated as text, never as query syntax.
    pub fn search(&self, query: &str, kind: Option<&str>, limit: usize) -> Result<Vec<SearchHit>, Failure> {
        let Some(q) = fts_query(query) else { return Ok(Vec::new()) };
        if limit == 0 {
            return Ok(Vec::new());
        }
        let lim = i64::try_from(limit).unwrap_or(i64::MAX);
        let conn = self.lock()?;
        let sql = "SELECT r.kind, r.id, snippet(fts, 0, '[', ']', '…', 12), bm25(fts)
                   FROM fts JOIN records r ON r.n = fts.rowid
                   WHERE fts MATCH ?1 AND (?2 IS NULL OR r.kind = ?2)
                   ORDER BY bm25(fts) LIMIT ?3";
        let mut stmt = conn.prepare_cached(sql).map_err(|e| bug("prepare search", e))?;
        let rows = stmt
            .query_map(params![q, kind, lim], |r| {
                Ok(SearchHit { kind: r.get(0)?, id: r.get(1)?, snippet: r.get(2)?, score: r.get(3)? })
            })
            .map_err(|e| bug("search", e))?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| bug("search row", e))
    }

    // ------------------------------------------------------------------------------------------------ legacy file

    /// Connects the store to the phone's `atlas-state.json` (see the module docs): imports it the first time, imports
    /// it again if someone else wrote it since the last mirror, and otherwise keeps the store and only makes sure the
    /// file is current. The file is never written here except by the mirror, and never over a file someone else wrote.
    pub fn attach_legacy(&self, path: &Path, now: i64) -> Result<AttachReport, Failure> {
        if let Ok(mut l) = self.inner.legacy.lock() {
            *l = Some(path.to_owned());
        }
        let mut conn = self.lock()?;
        // the store holds the user's state (imported, or saved since a fresh install)
        let imported = meta_get(&conn, "has_legacy")?.as_deref() == Some("1");
        let bytes = match std::fs::read(path) {
            Ok(b) => Some(b),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(bug("couldn't read the legacy file", e)),
        };
        let action = match bytes {
            None if !imported => Attach::Fresh,
            None => {
                meta_set(&conn, "mirror_dirty", "1")?;
                Attach::RecreatedFile
            }
            Some(bytes) => {
                let hash = sha1_hex(&bytes);
                let ours = is_own_mirror(&conn, &hash)?;
                if imported && ours {
                    if is_earlier_mirror(&conn, &hash)? {
                        meta_set(&conn, "mirror_dirty", "1")?; // a power cut brought an older one back: written again
                    }
                    Attach::Current
                } else if let Some(doc) = parse_state(&bytes) {
                    // their file is newer and wins, but edits the file never got (made in the mirror's last moments)
                    // aren't dropped without a trace: the store's document is kept aside first (P2-R12). If it can't
                    // be, nothing is imported: the caller's fallback uses the file, and the store keeps its edits. The same
                    // when the file lacks something the store has, mirrored or not: Atlas may have written it while it
                    // couldn't open this database (R19-S1).
                    if imported
                        && (meta_get(&conn, "mirror_dirty")?.as_deref() == Some("1") || would_drop(&conn, &doc)?)
                    {
                        // (the newest copy may hold just this: the import after it failed last time)
                        let held = export_doc(&conn)?.to_string();
                        if newest_store_copy(path).is_none_or(|b| b != held.as_bytes()) {
                            write_atomic(&kept_name(path, "store", now), held.as_bytes())?;
                        }
                        tracing::warn!(target: "atlas::store", "someone else wrote the state file, and the store had things it lacks: the store's copy was kept aside");
                    }
                    import(&mut conn, &doc, &hash, path, now)?;
                    if imported { Attach::Reimported } else { Attach::Imported }
                } else {
                    if meta_get(&conn, "unreadable_hash")?.as_deref() != Some(hash.as_str()) {
                        copy_aside(path, now)?;
                        meta_set(&conn, "unreadable_hash", &hash)?;
                    }
                    if !imported {
                        return Err(Failure::bug("store: the legacy file is unreadable and nothing was imported yet"));
                    }
                    meta_set(&conn, "mirror_dirty", "1")?;
                    Attach::KeptStoreFileUnreadable
                }
            }
        };
        let doc = export_doc(&conn)?;
        drop(conn);
        if matches!(action, Attach::Current | Attach::RecreatedFile | Attach::KeptStoreFileUnreadable) {
            self.flush_mirror()?; // writes only if the store had changes the file doesn't
        }
        tracing::info!(target: "atlas::store", action = ?action, "legacy state attached");
        Ok(AttachReport { action, counts: counts_of(&doc), fingerprint: fingerprint(&doc) })
    }

    /// The legacy document (`atlas-state.json`) rebuilt from the rows: what the mirror writes and what the phone's
    /// Kotlin `Store` loads.
    pub fn export_legacy_atlas_state(&self) -> Result<Value, Failure> {
        let conn = self.lock()?;
        export_doc(&conn)
    }

    /// Takes the phone's whole state document (as Kotlin's `Store.toJson` writes it) and writes only what changed:
    /// one row per changed record, none for the rest. The mirror follows [`MIRROR_DELAY`] later.
    pub fn save_legacy_state(&self, doc: &Value) -> Result<SaveReport, Failure> {
        if !is_state(doc) {
            return Err(Failure::bug("store: not an Atlas state document (no tasks list)"));
        }
        let mut conn = self.lock()?;
        let tx = conn.transaction().map_err(|e| bug("begin", e))?;
        let report = replace_legacy(&tx, doc)?;
        if row_counts(&tx)? != counts_of(doc) {
            return Err(Failure::bug("store: a save didn't keep every record; nothing was changed"));
        }
        if report.rows_written + report.rows_deleted > 0 {
            meta_set(&tx, "mirror_dirty", "1")?;
        }
        meta_set(&tx, "has_legacy", "1")?;
        tx.commit().map_err(|e| bug("commit", e))?;
        drop(conn);
        if report.rows_written + report.rows_deleted > 0 {
            self.schedule_mirror();
        }
        Ok(report)
    }

    /// Writes the mirror now if the store has changes the file doesn't. If someone else wrote the file since the
    /// last mirror, that file is newer: it is imported, never overwritten.
    pub fn flush_mirror(&self) -> Result<Mirror, Failure> {
        let Some(path) = self.inner.legacy.lock().ok().and_then(|l| l.clone()) else { return Ok(Mirror::NotAttached) };
        let conn = self.lock()?;
        // asked again under the store's lock: once `stop_mirror` has returned, no mirror is on its way
        if !self.inner.legacy.lock().ok().is_some_and(|l| l.is_some()) {
            return Ok(Mirror::NotAttached);
        }
        // a file that is gone is written again: the old code starts from it, and it's the second copy of what he saved
        let gone = matches!(std::fs::metadata(&path), Err(e) if e.kind() == std::io::ErrorKind::NotFound);
        let holds = meta_get(&conn, "has_legacy")?.as_deref() == Some("1");
        if meta_get(&conn, "mirror_dirty")?.as_deref() != Some("1") && !(gone && holds) {
            return Ok(Mirror::Clean);
        }
        let mut on_disk = None; // the hash of the mirror that is there now
        match std::fs::read(&path) {
            Ok(b) if !is_own_mirror(&conn, &sha1_hex(&b))? => {
                if parse_state(&b).is_some() {
                    drop(conn);
                    tracing::warn!(target: "atlas::store", "the legacy file was written by someone else: importing it");
                    self.attach_legacy(&path, now_ms())?;
                    return Ok(Mirror::Reimported);
                }
                // someone else's file, unreadable: keep a copy before the mirror replaces it with a readable one
                let hash = sha1_hex(&b);
                if meta_get(&conn, "unreadable_hash")?.as_deref() != Some(hash.as_str()) {
                    copy_aside(&path, now_ms())?;
                    meta_set(&conn, "unreadable_hash", &hash)?;
                }
            }
            Ok(b) => on_disk = Some(sha1_hex(&b)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(bug("couldn't check the legacy file", e)),
        }
        let doc = export_doc(&conn)?;
        let bytes = serde_json::to_vec(&doc).map_err(|e| bug("serialize the mirror", e))?;
        // the new hash is noted before the file is replaced, next to the one of the file that is there: whatever fails
        // from here on, the file is recognised as the store's own (R19-R2)
        let hash = sha1_hex(&bytes);
        let tx = conn.unchecked_transaction().map_err(|e| bug("begin", e))?;
        if let Some(h) = &on_disk {
            meta_set(&tx, "mirror_hash", h)?;
        }
        meta_set(&tx, "mirror_next", &hash)?;
        tx.commit().map_err(|e| bug("commit the mirror's hash", e))?;
        let lasting = write_atomic(&path, &bytes)?;
        // where the rename may not outlive a power cut, the mirrors it replaced may come back: they stay known
        let earlier = if lasting {
            String::new()
        } else {
            let before = meta_get(&conn, "mirror_earlier")?.unwrap_or_default();
            let mut all: Vec<&str> = on_disk.as_deref().into_iter().chain(before.split_whitespace()).collect();
            all.retain(|h| *h != hash);
            all.dedup();
            all.truncate(EARLIER_MIRRORS);
            all.join(" ")
        };
        let tx = conn.unchecked_transaction().map_err(|e| bug("begin", e))?;
        meta_set(&tx, "mirror_hash", &hash)?;
        meta_set(&tx, "mirror_next", "")?;
        meta_set(&tx, "mirror_earlier", &earlier)?;
        meta_set(&tx, "mirror_dirty", "0")?;
        meta_set(&tx, "unreadable_hash", "")?; // a good file is there again: the same damage after this is a new one
        tx.commit().map_err(|e| bug("commit the mirror", e))?;
        Ok(Mirror::Written(bytes.len()))
    }

    /// The caller writes the file itself from now on (the phone's Kotlin path took over): the store stops mirroring
    /// until it is attached again. When this returns, no mirror is being written, so an older document can't land on
    /// top of the caller's (R19-R2).
    pub fn stop_mirror(&self) {
        // the store's lock is held for the whole of a mirror write; a poisoned one stops every mirror by itself
        let conn = self.inner.conn.lock();
        if let Ok(mut l) = self.inner.legacy.lock() {
            *l = None;
        }
        drop(conn);
    }

    /// Changes one top-level field of the legacy document that isn't a list or the settings (e.g. `deviceId`).
    pub fn set_legacy_field(&self, key: &str, value: &Value) -> Result<(), Failure> {
        if LEGACY_ARRAYS.iter().any(|(f, _)| *f == key) || key == LEGACY_SETTINGS.0 {
            return Err(Failure::bug("store: lists and settings are rows; use save_legacy_state or put_record"));
        }
        let conn = self.lock()?;
        let mut skel = skeleton(&conn)?;
        skel.insert(key.to_owned(), value.clone());
        let tx = conn.unchecked_transaction().map_err(|e| bug("begin", e))?;
        meta_set(&tx, "legacy.skeleton", &Value::Object(skel).to_string())?;
        meta_set(&tx, "mirror_dirty", "1")?;
        tx.commit().map_err(|e| bug("commit", e))?;
        drop(conn);
        self.schedule_mirror();
        Ok(())
    }

    /// Writes the mirror `MIRROR_DELAY` after the first unmirrored change (no polling: one timer per burst of
    /// edits, on the core's runtime; the work itself on its blocking pool).
    fn schedule_mirror(&self) {
        let delay = self.inner.mirror_delay.lock().ok().and_then(|d| *d);
        let attached = self.inner.legacy.lock().ok().is_some_and(|l| l.is_some());
        let (Some(delay), true) = (delay, attached) else { return };
        if self.inner.mirror_scheduled.swap(true, Ordering::AcqRel) {
            return; // a write is already coming and will include this change
        }
        // a store that was closed meanwhile stays closed: its database may be moved, and SQLite removes "-wal" by name when
        // the last connection goes (R19-S1). What wasn't mirrored yet is noted, and written at the next attach.
        let inner = Arc::downgrade(&self.inner);
        match rt::runtime() {
            Ok(runtime) => {
                runtime.spawn(async move {
                    tokio::time::sleep(delay).await;
                    let Some(inner) = inner.upgrade() else { return };
                    let me = Store { inner };
                    let res = rt::blocking(move || {
                        me.inner.mirror_scheduled.store(false, Ordering::Release);
                        me.flush_mirror()
                    })
                    .await;
                    if let Err(f) = res {
                        tracing::warn!(target: "atlas::store", kind = ?f.kind, id = %f.id, "the mirror couldn't be written");
                    }
                });
            }
            Err(_) => self.inner.mirror_scheduled.store(false, Ordering::Release),
        }
    }
}

// ---------------------------------------------------------------------------------------------------- the schema

fn migrate(conn: &Connection) -> Result<(), Failure> {
    conn.execute_batch("CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);")
        .map_err(|e| bug("meta table", e))?;
    let version: i64 = meta_get(conn, "schema_version")?.and_then(|v| v.parse().ok()).unwrap_or(0);
    if version > SCHEMA_VERSION {
        // a newer Atlas made this database and was then rolled back: refuse, so the Kotlin path and the legacy file
        // (which that newer Atlas kept current) take over, rather than guess at a schema this code doesn't know
        return Err(Failure::bug("store: the database is from a newer Atlas"));
    }
    if version < 1 {
        conn.execute_batch(
            "BEGIN;
             CREATE TABLE records (
                 n INTEGER PRIMARY KEY,
                 kind TEXT NOT NULL,
                 id TEXT NOT NULL,
                 body TEXT NOT NULL,
                 fp TEXT NOT NULL,
                 pos REAL NOT NULL,
                 updated_at INTEGER NOT NULL DEFAULT 0,
                 device TEXT NOT NULL DEFAULT '',
                 search TEXT NOT NULL DEFAULT '',
                 UNIQUE (kind, id)
             );
             CREATE INDEX records_by_pos ON records (kind, pos);
             CREATE TABLE kv (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             CREATE VIRTUAL TABLE fts USING fts5(search, content = 'records', content_rowid = 'n',
                 tokenize = 'unicode61 remove_diacritics 2');
             CREATE TRIGGER records_ai AFTER INSERT ON records BEGIN
                 INSERT INTO fts(rowid, search) VALUES (new.n, new.search);
             END;
             CREATE TRIGGER records_ad AFTER DELETE ON records BEGIN
                 INSERT INTO fts(fts, rowid, search) VALUES ('delete', old.n, old.search);
             END;
             CREATE TRIGGER records_au AFTER UPDATE OF search ON records BEGIN
                 INSERT INTO fts(fts, rowid, search) VALUES ('delete', old.n, old.search);
                 INSERT INTO fts(rowid, search) VALUES (new.n, new.search);
             END;
             INSERT INTO meta(key, value) VALUES ('schema_version', '1')
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value;
             COMMIT;",
        )
        .map_err(|e| {
            let _ = conn.execute_batch("ROLLBACK;");
            bug("migration 1", e)
        })?;
    }
    Ok(())
}

fn meta_get(conn: &Connection, key: &str) -> Result<Option<String>, Failure> {
    conn.query_row("SELECT value FROM meta WHERE key = ?1", params![key], |r| r.get(0))
        .optional()
        .map_err(|e| bug("meta get", e))
}

fn meta_set(conn: &Connection, key: &str, value: &str) -> Result<(), Failure> {
    conn.execute(
        "INSERT INTO meta(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )
    .map(|_| ())
    .map_err(|e| bug("meta set", e))
}

/// How many replaced mirrors stay known where a power cut could bring them back. The disk catches up within seconds and
/// mirrors are at least [`MIRROR_DELAY`] apart, except around a sync, which can write a few in a row.
const EARLIER_MIRRORS: usize = 16;

/// Whether a file with this hash is the store's own mirror: the last one written, the one that was being written, or
/// one before them that a power cut brought back.
fn is_own_mirror(conn: &Connection, hash: &str) -> Result<bool, Failure> {
    Ok(is_newest_mirror(conn, hash)? || is_earlier_mirror(conn, hash)?)
}

fn is_newest_mirror(conn: &Connection, hash: &str) -> Result<bool, Failure> {
    Ok([meta_get(conn, "mirror_hash")?, meta_get(conn, "mirror_next")?].iter().any(|h| h.as_deref() == Some(hash)))
}

fn is_earlier_mirror(conn: &Connection, hash: &str) -> Result<bool, Failure> {
    let earlier = meta_get(conn, "mirror_earlier")?.unwrap_or_default();
    Ok(!is_newest_mirror(conn, hash)? && earlier.split_whitespace().any(|h| h == hash))
}

fn is_legacy_kind(kind: &str) -> bool {
    kind == LEGACY_SETTINGS.1 || LEGACY_ARRAYS.iter().any(|(_, k)| *k == kind)
}

/// The legacy document's field a legacy kind lives in ("task" → "tasks").
fn field_of(kind: &str) -> &'static str {
    LEGACY_ARRAYS.iter().find(|(_, k)| *k == kind).map_or(LEGACY_SETTINGS.0, |(f, _)| f)
}

fn chat_kind(chat_id: &str) -> String {
    if chat_id.is_empty() || chat_id == "main" { "chat".to_owned() } else { format!("chat:{chat_id}") }
}

/// The searchable text of a record: its text-like fields, one per line. Settings aren't searched.
fn search_text(kind: &str, body: &Value) -> String {
    if kind == LEGACY_SETTINGS.1 {
        return String::new();
    }
    let mut out = String::new();
    for f in SEARCH_FIELDS {
        if let Some(s) = body.get(f).and_then(Value::as_str).map(str::trim).filter(|s| !s.is_empty()) {
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(s);
        }
    }
    out
}

#[allow(clippy::too_many_arguments)] // one row's columns
fn write_row(
    conn: &Connection,
    kind: &str,
    id: &str,
    body: &Value,
    fp: &str,
    pos: f64,
    updated_at: i64,
    device: &str,
    exists: bool,
) -> Result<(), Failure> {
    let text = serde_json::to_string(body).map_err(|e| bug("serialize a record", e))?;
    let search = search_text(kind, body);
    let sql = if exists {
        "UPDATE records SET body = ?3, fp = ?4, pos = ?5, updated_at = ?6, device = ?7, search = ?8
         WHERE kind = ?1 AND id = ?2"
    } else {
        "INSERT INTO records(kind, id, body, fp, pos, updated_at, device, search) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)"
    };
    conn.prepare_cached(sql)
        .and_then(|mut s| s.execute(params![kind, id, text, fp, pos, updated_at, device, search]))
        .map(|_| ())
        .map_err(|e| bug("write a record", e))
}

fn list_kind(conn: &Connection, kind: &str) -> Result<Vec<(String, Value)>, Failure> {
    let mut stmt = conn
        .prepare_cached("SELECT id, body FROM records WHERE kind = ?1 ORDER BY pos, n")
        .map_err(|e| bug("prepare list", e))?;
    let rows = stmt
        .query_map(params![kind], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .map_err(|e| bug("list", e))?;
    let mut out = Vec::new();
    for row in rows {
        let (id, text) = row.map_err(|e| bug("list row", e))?;
        out.push((id, serde_json::from_str(&text).map_err(|e| bug("stored body isn't JSON", e))?));
    }
    Ok(out)
}

// ---------------------------------------------------------------------------------------------------- the document

/// The bytes parse as an Atlas state document (as Kotlin's `Store.fromJson` requires: an object with a tasks list).
fn parse_state(bytes: &[u8]) -> Option<Value> {
    serde_json::from_slice::<Value>(bytes).ok().filter(is_whole)
}

/// Atlas always writes all four parts, so a file with one missing or of another kind is damaged (R27-R4): importing it
/// would drop what that part held.
fn is_whole(v: &Value) -> bool {
    v.get("settings").is_some_and(Value::is_object)
        && ["tasks", "log", "memories"].iter().all(|k| v.get(k).is_some_and(Value::is_array))
}

fn is_state(v: &Value) -> bool {
    v.get("tasks").is_some_and(Value::is_array)
}

/// The top-level fields that aren't rows, in the document's order, with `null` where a row-backed field goes, and
/// which fields are row-backed.
fn skeleton(conn: &Connection) -> Result<Map<String, Value>, Failure> {
    if let Some(t) = meta_get(conn, "legacy.skeleton")? {
        return match serde_json::from_str::<Value>(&t) {
            Ok(Value::Object(m)) => Ok(m),
            _ => Err(Failure::bug("store: the saved document outline isn't JSON")),
        };
    }
    // nothing imported or saved yet (a new install, a store filled record by record): Kotlin's layout
    let mut m = Map::new();
    m.insert("schema".into(), json!(1));
    m.insert("deviceId".into(), json!(""));
    for k in ["settings", "tasks", "log", "memories"] {
        m.insert(k.into(), Value::Null);
    }
    Ok(m)
}

fn row_backed(conn: &Connection) -> Result<Vec<String>, Failure> {
    Ok(match meta_get(conn, "legacy.rows")? {
        Some(t) => serde_json::from_str(&t).map_err(|e| bug("saved row list", e))?,
        None => vec!["settings".into(), "tasks".into(), "log".into(), "memories".into()],
    })
}

fn ensure_row_backed(conn: &Connection, field: &str) -> Result<(), Failure> {
    let mut rows = row_backed(conn)?;
    if !rows.iter().any(|r| r == field) {
        rows.push(field.to_owned());
        meta_set(conn, "legacy.rows", &json!(rows).to_string())?;
        let mut skel = skeleton(conn)?;
        skel.entry(field.to_owned()).or_insert(Value::Null);
        meta_set(conn, "legacy.skeleton", &Value::Object(skel).to_string())?;
    }
    Ok(())
}

/// The legacy document, rebuilt: the outline's fields in order, lists and settings from their rows.
fn export_doc(conn: &Connection) -> Result<Value, Failure> {
    let skel = skeleton(conn)?;
    let rows = row_backed(conn)?;
    let mut out = Map::new();
    for (k, v) in skel {
        if !rows.contains(&k) {
            out.insert(k, v);
            continue;
        }
        if k == LEGACY_SETTINGS.0 {
            if let Some((_, body)) = list_kind(conn, LEGACY_SETTINGS.1)?.into_iter().find(|(id, _)| id == SETTINGS_ID) {
                out.insert(k, body);
            }
        } else if let Some((_, kind)) = LEGACY_ARRAYS.iter().find(|(f, _)| *f == k) {
            out.insert(k, Value::Array(list_kind(conn, kind)?.into_iter().map(|(_, v)| v).collect()));
        }
    }
    Ok(Value::Object(out))
}

/// Rows per legacy kind (what [`counts_of`] counts in a document), without reading their bodies.
fn row_counts(conn: &Connection) -> Result<BTreeMap<String, usize>, Failure> {
    let mut c = BTreeMap::new();
    for kind in LEGACY_ARRAYS.iter().map(|(_, k)| *k).chain([LEGACY_SETTINGS.1]) {
        let n: i64 = conn
            .query_row("SELECT COUNT(*) FROM records WHERE kind = ?1", params![kind], |r| r.get(0))
            .map_err(|e| bug("count", e))?;
        c.insert(kind.to_owned(), usize::try_from(n).unwrap_or(0));
    }
    Ok(c)
}

/// Records per kind in a legacy document.
fn counts_of(doc: &Value) -> BTreeMap<String, usize> {
    let mut c = BTreeMap::new();
    for (f, kind) in LEGACY_ARRAYS {
        c.insert(kind.to_owned(), doc.get(f).and_then(Value::as_array).map_or(0, Vec::len));
    }
    c.insert(LEGACY_SETTINGS.1.to_owned(), usize::from(doc.get(LEGACY_SETTINGS.0).is_some_and(Value::is_object)));
    c
}

/// Row keys for a list's elements: the element's own id when it has a usable, unique one; otherwise `~<index>` (so a
/// record without an id, a duplicate id, or a non-object still has its own row and keeps its place).
fn row_ids(items: &[Value]) -> Vec<String> {
    let mut seen: HashSet<String> = HashSet::with_capacity(items.len());
    items
        .iter()
        .enumerate()
        .map(|(i, it)| {
            let own = it.get("id").and_then(Value::as_str).filter(|s| !s.is_empty() && !s.starts_with('~'));
            let mut rid = match own {
                Some(s) if !seen.contains(s) => s.to_owned(),
                _ => format!("~{i}"),
            };
            while seen.contains(&rid) {
                rid.push('~');
            }
            seen.insert(rid.clone());
            rid
        })
        .collect()
}

/// Positions for a list in its new order that keep every row that is still in order where it is: an append, a
/// deletion or an edit moves nothing else. A new row goes between its neighbours; only when there is no room left
/// between two doubles is the whole list renumbered.
fn positions(rids: &[String], old: &HashMap<String, (String, f64)>) -> Vec<f64> {
    let n = rids.len();
    // the position of the nearest later element that already has a row
    let mut next_old = vec![None; n];
    let mut nearest: Option<f64> = None;
    for i in (0..n).rev() {
        next_old[i] = nearest;
        if let Some((_, p)) = old.get(&rids[i]) {
            nearest = Some(*p);
        }
    }
    let mut out = Vec::with_capacity(n);
    let mut prev = f64::NEG_INFINITY;
    for i in 0..n {
        let keep = old.get(&rids[i]).map(|(_, p)| *p).filter(|p| p.is_finite() && *p > prev);
        let p = if let Some(p) = keep {
            p
        } else {
            match next_old[i].filter(|q| *q > prev) {
                Some(q) if prev.is_infinite() => q - 1.0,
                Some(q) => {
                    let m = prev + (q - prev) / 2.0;
                    if m > prev && m < q {
                        m
                    } else {
                        #[allow(clippy::cast_precision_loss)] // list lengths are far below 2^53
                        return (0..n).map(|i| i as f64).collect();
                    }
                }
                None if prev.is_infinite() => 0.0,
                None => prev + 1.0,
            }
        };
        out.push(p);
        prev = p;
    }
    out
}

/// Makes the rows of `kind` exactly `items`, in order, writing only what differs.
fn replace_kind(tx: &Connection, kind: &str, items: &[Value], rep: &mut SaveReport) -> Result<(), Failure> {
    let mut old: HashMap<String, (String, f64)> = HashMap::new();
    {
        let mut stmt =
            tx.prepare_cached("SELECT id, body, pos FROM records WHERE kind = ?1").map_err(|e| bug("prepare", e))?;
        let rows =
            stmt.query_map(params![kind], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?)))).map_err(|e| bug("read", e))?;
        for row in rows {
            let (id, v) = row.map_err(|e| bug("read row", e))?;
            old.insert(id, v);
        }
    }
    let rids = row_ids(items);
    let pos = positions(&rids, &old);
    let keep: HashSet<&str> = rids.iter().map(String::as_str).collect();
    for id in old.keys().filter(|id| !keep.contains(id.as_str())) {
        tx.prepare_cached("DELETE FROM records WHERE kind = ?1 AND id = ?2")
            .and_then(|mut s| s.execute(params![kind, id]))
            .map_err(|e| bug("delete", e))?;
        rep.rows_deleted += 1;
    }
    for ((rid, body), p) in rids.iter().zip(items).zip(pos) {
        // "Changed" is decided by the exact text, not the fingerprint: it is much cheaper than a canonical form and a
        // SHA-1 for every record on every save, and it sees what the fingerprint folds together (1 and 1.0), which a
        // re-import must write or its value check would refuse the file for good.
        let text = serde_json::to_string(body).map_err(|e| bug("serialize a record", e))?;
        #[allow(clippy::float_cmp)] // positions are stored and read back exactly: equal means unmoved
        if old.get(rid).is_some_and(|(t, q)| *t == text && *q == p) {
            continue;
        }
        #[allow(clippy::cast_possible_truncation)] // a time in ms read as a double: whole milliseconds are enough
        let at = atlas_rules::sync::own_time(body) as i64;
        let device = body.get("deviceId").and_then(Value::as_str).unwrap_or_default();
        match old.get(rid) {
            Some((t, _)) if *t == text => {
                // only its place changed: the index isn't touched (the trigger fires on `search` only)
                tx.prepare_cached("UPDATE records SET pos = ?3 WHERE kind = ?1 AND id = ?2")
                    .and_then(|mut s| s.execute(params![kind, rid, p]))
                    .map_err(|e| bug("move", e))?;
                rep.rows_written += 1;
            }
            Some(_) => {
                write_row(tx, kind, rid, body, &fingerprint(body), p, at, device, true)?;
                rep.rows_written += 1;
            }
            None => {
                write_row(tx, kind, rid, body, &fingerprint(body), p, at, device, false)?;
                rep.rows_written += 1;
            }
        }
    }
    Ok(())
}

/// Makes the store's legacy document exactly `doc`, writing only what differs.
fn replace_legacy(tx: &Connection, doc: &Value) -> Result<SaveReport, Failure> {
    let mut rep = SaveReport::default();
    let empty = Map::new();
    let top = doc.as_object().unwrap_or(&empty);
    let mut skel = Map::new();
    let mut rows = Vec::new();
    for (k, v) in top {
        let backed =
            (v.is_array() && LEGACY_ARRAYS.iter().any(|(f, _)| f == k)) || (v.is_object() && k == LEGACY_SETTINGS.0);
        if backed {
            rows.push(k.clone());
            skel.insert(k.clone(), Value::Null);
        } else {
            skel.insert(k.clone(), v.clone());
        }
    }
    let skel_text = Value::Object(skel).to_string();
    if meta_get(tx, "legacy.skeleton")?.as_deref() != Some(skel_text.as_str()) {
        meta_set(tx, "legacy.skeleton", &skel_text)?;
        rep.rows_written += 1;
    }
    let rows_text = json!(rows).to_string();
    if meta_get(tx, "legacy.rows")?.as_deref() != Some(rows_text.as_str()) {
        meta_set(tx, "legacy.rows", &rows_text)?;
    }
    for (f, kind) in LEGACY_ARRAYS {
        let items = top.get(f).and_then(Value::as_array).map_or(&[][..], Vec::as_slice);
        replace_kind(tx, kind, items, &mut rep)?;
    }
    let settings: Vec<Value> = top.get(LEGACY_SETTINGS.0).filter(|v| v.is_object()).cloned().into_iter().collect();
    replace_settings(tx, &settings, &mut rep)?;
    Ok(rep)
}

fn replace_settings(tx: &Connection, settings: &[Value], rep: &mut SaveReport) -> Result<(), Failure> {
    let kind = LEGACY_SETTINGS.1;
    let old: Option<String> = tx
        .query_row("SELECT body FROM records WHERE kind = ?1 AND id = ?2", params![kind, SETTINGS_ID], |r| r.get(0))
        .optional()
        .map_err(|e| bug("read settings", e))?;
    match (settings.first(), old) {
        (None, None) => {}
        (None, Some(_)) => {
            tx.execute("DELETE FROM records WHERE kind = ?1", params![kind]).map_err(|e| bug("delete settings", e))?;
            rep.rows_deleted += 1;
        }
        (Some(s), old) => {
            if old.as_deref() != Some(s.to_string().as_str()) {
                write_row(tx, kind, SETTINGS_ID, s, &fingerprint(s), 0.0, 0, "", old.is_some())?;
                rep.rows_written += 1;
            }
        }
    }
    Ok(())
}

/// The import (module docs, steps 1–2): one transaction, verified against the original before it commits.
fn import(conn: &mut Connection, doc: &Value, file_hash: &str, path: &Path, now: i64) -> Result<(), Failure> {
    let tx = conn.transaction().map_err(|e| bug("begin import", e))?;
    replace_legacy(&tx, doc)?;
    verify(&tx, doc)?; // an Err drops `tx`, which rolls everything back
    let name = path.file_name().map_or_else(|| "atlas-state.json".into(), |n| n.to_string_lossy().into_owned());
    meta_set(&tx, "imported_from", &name)?;
    meta_set(&tx, "has_legacy", "1")?;
    meta_set(&tx, "imported_at", &now.to_string())?;
    meta_set(&tx, "import_fingerprint", &fingerprint(doc))?;
    // the file is exactly the store now: it counts as the last mirror, so the store won't write it again needlessly
    meta_set(&tx, "mirror_hash", file_hash)?;
    meta_set(&tx, "mirror_next", "")?;
    meta_set(&tx, "mirror_earlier", "")?;
    meta_set(&tx, "mirror_dirty", "0")?;
    meta_set(&tx, "unreadable_hash", "")?;
    tx.commit().map_err(|e| bug("commit import", e))
}

/// The rebuilt document equals the original: per kind (count and every record's fingerprint, in order: P2-R7, P2-R8),
/// then as a whole (the other top-level fields in their order, the fingerprint, and the parsed values themselves).
fn verify(conn: &Connection, doc: &Value) -> Result<(), Failure> {
    let back = export_doc(conn)?;
    for (f, kind) in LEGACY_ARRAYS {
        let fps = |d: &Value| -> Option<Vec<String>> {
            d.get(f).and_then(Value::as_array).map(|a| a.iter().map(fingerprint).collect())
        };
        let (want, got) = (fps(doc), fps(&back));
        if want != got {
            let (w, g) = (want.map_or(0, |v| v.len()), got.map_or(0, |v| v.len()));
            return Err(Failure::bug(&format!("store: import check failed for {kind} ({w} in the file, {g} rebuilt)")));
        }
    }
    let same_keys =
        doc.as_object().map(|m| m.keys().collect::<Vec<_>>()) == back.as_object().map(|m| m.keys().collect::<Vec<_>>());
    // the fingerprint can't see differences its canonical form folds together (1 and 1.0): the parsed values must be
    // equal too (P2-R9)
    if !same_keys || fingerprint(doc) != fingerprint(&back) || back != *doc {
        return Err(Failure::bug("store: import check failed for the document as a whole"));
    }
    Ok(())
}

/// How many entries the phone's Log keeps (`Engine.kt`).
const LOG_MAX: usize = 500;

/// Whether importing `doc` would lose something the store has: a record it lacks, or has an older version of.
fn would_drop(conn: &Connection, doc: &Value) -> Result<bool, Failure> {
    let time = |v: &Value, k: &str| v.get(k).and_then(Value::as_f64);
    for (field, kind) in LEGACY_ARRAYS {
        let theirs = doc.get(field).and_then(Value::as_array).map(Vec::as_slice).unwrap_or_default();
        let by_id: HashMap<String, &Value> = row_ids(theirs).into_iter().zip(theirs).collect();
        // the Log keeps its newest LOG_MAX entries, so an old one that is gone from a full Log was only its turn
        let oldest = if kind == "log" && theirs.len() >= LOG_MAX {
            theirs.iter().filter_map(|v| time(v, "at")).reduce(f64::min)
        } else {
            None
        };
        for (id, body) in list_kind(conn, kind)? {
            let lost = match by_id.get(&id) {
                None => !matches!((oldest, time(&body, "at")), (Some(o), Some(at)) if at <= o),
                Some(v) if **v == body => false,
                Some(v) => match (time(v, "updatedAt"), time(&body, "updatedAt")) {
                    (Some(their), Some(own)) => their < own,
                    _ => true,
                },
            };
            if lost {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// The name for a new copy beside `path`: later than every copy there is, whatever the clock says ([`atlas_rules::kept`]), so it
/// never replaces one and is always the newest. The phone keeps some copies in `unopened/`, which count too.
fn kept_name(path: &Path, what: &str, now: i64) -> PathBuf {
    let dir = path.parent().unwrap_or(Path::new("."));
    let names = [dir.to_owned(), dir.join("unopened")].into_iter().filter_map(|d| std::fs::read_dir(d).ok()).flatten();
    let files = names.flatten().filter(|e| e.file_type().is_ok_and(|t| t.is_file()));
    let mut t = atlas_rules::kept::time(files.map(|e| e.file_name().to_string_lossy().into_owned()), now);
    loop {
        let name = path.with_file_name(format!("atlas-state.{what}-{t}.json"));
        if !name.is_file() {
            return name; // (only a folder that couldn't be listed gets past the first)
        }
        t += 1;
    }
}

/// Copies a damaged file aside (`atlas-state.unreadable-<ms>.json`); never moves it. No copy, no write: when it can't
/// be copied, the caller stops, and the file stays as it is (the rule of the phone's `SettingsFile`, R13).
fn copy_aside(path: &Path, now: i64) -> Result<(), Failure> {
    let bytes = std::fs::read(path).map_err(|e| bug("couldn't read the damaged legacy file", e))?;
    write_atomic(&kept_name(path, "unreadable", now), &bytes).map(|_| ())
}

/// What the newest copy of the store beside `path` holds, if there is one that can be read.
fn newest_store_copy(path: &Path) -> Option<Vec<u8>> {
    let names = std::fs::read_dir(path.parent()?).ok()?.flatten().map(|e| e.file_name().to_string_lossy().into_owned());
    let newest = names.filter(|n| n.starts_with("atlas-state.store-")).max_by_key(|n| atlas_rules::kept::time_of(n))?;
    std::fs::read(path.with_file_name(newest)).ok()
}

/// Writes through a temporary file, fsync, rename: a crash leaves the old file or the new one, never half of one.
/// Returns whether the new one is certain to be there after a power cut too ([`crate::disk::sync_folder`]).
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<bool, Failure> {
    use std::io::Write as _;
    let tmp = path.with_extension("json.tmp");
    let mut f = std::fs::File::create(&tmp).map_err(|e| bug("mirror temp file", e))?;
    let written = f.write_all(bytes).and_then(|()| f.sync_all()).map_err(|e| bug("mirror write", e));
    drop(f);
    if let Err(e) = written.and_then(|()| std::fs::rename(&tmp, path).map_err(|e| bug("mirror rename", e))) {
        let _ = std::fs::remove_file(&tmp); // a part of a file on a full disk only makes it fuller
        return Err(e);
    }
    path.parent().map_or(Ok(false), crate::disk::sync_folder).map_err(|e| bug("mirror folder sync", e))
}

/// The user's words as an FTS5 query: every run of letters or digits becomes a quoted prefix term, so nothing they
/// type is read as query syntax (`"`, `*`, `AND`, `NEAR(`, `-`…).
fn fts_query(query: &str) -> Option<String> {
    let terms: Vec<String> = query
        .split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .filter(|t| !t.is_empty())
        .take(16)
        .map(|t| format!("\"{t}\"*"))
        .collect();
    (!terms.is_empty()).then(|| terms.join(" "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("atlas-store-{tag}-{}-{}", std::process::id(), now_ms()));
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn store_in(dir: &Path) -> Store {
        let s = Store::open(dir.join("atlas.db")).unwrap();
        s.set_mirror_delay(None);
        s
    }

    fn doc() -> Value {
        json!({"schema": 1, "deviceId": "dev-1", "settings": {"name": "Anjy", "tone": "firm"},
               "tasks": [{"id": "t1", "title": "Gym", "x-future": {"kept": true}}, {"id": "t2", "title": "Read"}],
               "log": [{"id": "l1", "at": 5, "title": "done"}],
               "memories": [{"id": "m1", "text": "café au lait", "createdAt": 1}],
               "futureTopLevel": [1, 2, 3]})
    }

    /// R19-R1: read back from the store's own connection, since the setting belongs to a connection, not to the file.
    #[test]
    fn every_commit_is_forced_to_the_disk() {
        let dir = tmp("sync-full");
        assert_eq!(store_in(&dir).synchronous().unwrap(), 2, "FULL");
        assert_eq!(store_in(&dir).synchronous().unwrap(), 2, "and when it's opened again");
    }

    fn with_tasks(n: usize) -> Value {
        json!({"schema": 1, "deviceId": "d", "settings": {"name": "A"}, "log": [], "memories": [],
               "tasks": (0..n).map(|i| json!({"id": format!("t{i}"), "title": format!("Task {i}")})).collect::<Vec<_>>()})
    }

    /// R19-R2 (the reviewer's reproduction, for every write around the mirror): a write that fails there must not make
    /// the store take its own file for someone else's and import it over the next edit.
    #[test]
    fn a_failed_note_around_the_mirror_never_undoes_the_next_edit() {
        for (tag, when) in [
            ("before", "NEW.key = 'mirror_next' AND NEW.value <> ''"),
            ("after", "NEW.key = 'mirror_dirty' AND NEW.value = '0'"),
            ("hash", "NEW.key = 'mirror_hash'"),
        ] {
            let dir = tmp(tag);
            let file = dir.join("atlas-state.json");
            std::fs::write(&file, with_tasks(2).to_string()).unwrap();
            let s = store_in(&dir);
            s.attach_legacy(&file, 1).unwrap();
            s.save_legacy_state(&with_tasks(3)).unwrap();
            let other = Connection::open(dir.join("atlas.db")).unwrap();
            other
                .execute_batch(&format!(
                    "CREATE TRIGGER bad_u BEFORE UPDATE ON meta WHEN {when} BEGIN SELECT RAISE(ABORT, 'disk full'); END;
                     CREATE TRIGGER bad_i BEFORE INSERT ON meta WHEN {when} BEGIN SELECT RAISE(ABORT, 'disk full'); END;"
                ))
                .unwrap();
            assert!(s.flush_mirror().is_err(), "{tag}: the failure is reported");
            other.execute_batch("DROP TRIGGER bad_u; DROP TRIGGER bad_i;").unwrap();
            // Atlas starts again right then: its own file is still its own
            drop(s);
            let s = store_in(&dir);
            assert_eq!(s.attach_legacy(&file, 2).unwrap().action, Attach::Current, "{tag}");
            s.save_legacy_state(&with_tasks(4)).unwrap();
            assert!(matches!(s.flush_mirror().unwrap(), Mirror::Written(_)), "{tag}");
            assert_eq!(s.list_records("task").unwrap().len(), 4, "{tag}: the edit after the failure is still there");
            let on_disk: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
            assert_eq!(on_disk["tasks"].as_array().unwrap().len(), 4, "{tag}");
            // and a file someone else wrote is still theirs
            std::fs::write(&file, with_tasks(1).to_string()).unwrap();
            assert_eq!(s.attach_legacy(&file, 3).unwrap().action, Attach::Reimported, "{tag}");
        }
    }

    /// A folder that can't be opened for syncing, as on a file system that refuses it: files in it can still be made and
    /// replaced. (Windows never syncs folders, so there any folder is one.) False when it can't be set up (root).
    fn refuse_folder_sync(dir: &Path) -> bool {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o300)).unwrap();
        }
        matches!(crate::disk::sync_folder(dir), Ok(false))
    }

    /// R19-R2: a device whose file system doesn't let a folder be synced still works, and when a power cut there
    /// brings an older mirror back, it isn't taken for someone else's newer file (the records missing from it would be
    /// deleted on every device by the next sync).
    #[test]
    fn a_disk_that_cant_sync_folders_works_and_an_older_mirror_coming_back_loses_nothing() {
        let dir = tmp("no-folder-sync");
        let file = dir.join("atlas-state.json");
        std::fs::write(&file, with_tasks(2).to_string()).unwrap();
        if !refuse_folder_sync(&dir) {
            return;
        }
        let s = store_in(&dir);
        s.attach_legacy(&file, 1).unwrap();
        let mut older = vec![std::fs::read(&file).unwrap()];
        for n in 3..6 {
            s.save_legacy_state(&with_tasks(n)).unwrap();
            assert!(matches!(s.flush_mirror().unwrap(), Mirror::Written(_)), "{n}");
            older.push(std::fs::read(&file).unwrap());
        }
        let newest = older.pop().unwrap();
        drop(s);
        for (i, bytes) in older.iter().enumerate() {
            std::fs::write(&file, bytes).unwrap();
            let s = store_in(&dir);
            assert_eq!(s.attach_legacy(&file, 2).unwrap().action, Attach::Current, "mirror {i} came back");
            assert_eq!(s.list_records("task").unwrap().len(), 5, "mirror {i}: nothing is lost");
            assert_eq!(std::fs::read(&file).unwrap(), newest, "mirror {i}: and the file is current again");
        }
        // a file someone else wrote still wins
        std::fs::write(&file, with_tasks(1).to_string()).unwrap();
        assert_eq!(store_in(&dir).attach_legacy(&file, 3).unwrap().action, Attach::Reimported);
    }

    /// R13's rule for this file: a damaged one that can't be copied aside (a full disk) is never written over.
    #[test]
    fn a_damaged_file_that_cant_be_copied_is_left_alone() {
        let dir = tmp("no-copy");
        let file = dir.join("atlas-state.json");
        std::fs::write(&file, with_tasks(2).to_string()).unwrap();
        let s = store_in(&dir);
        s.attach_legacy(&file, 1).unwrap();
        s.save_legacy_state(&with_tasks(3)).unwrap();
        std::fs::write(&file, b"{\"tasks\": [{\"id\": \"t0\", \"ti").unwrap();
        let blocked = dir.join("atlas-state.unreadable-7.json");
        std::fs::create_dir(&blocked).unwrap();
        assert!(s.attach_legacy(&file, 7).is_err());
        assert!(std::fs::read(&file).unwrap().ends_with(b"\"ti"), "the damaged file is untouched");
        std::fs::remove_dir(&blocked).unwrap();
        assert_eq!(s.attach_legacy(&file, 7).unwrap().action, Attach::KeptStoreFileUnreadable);
        assert!(std::fs::read(&blocked).unwrap().ends_with(b"\"ti"), "kept aside first");
        assert_eq!(s.list_records("task").unwrap().len(), 3, "and the store lost nothing");
    }

    /// R19-S1, part 2: a file that is newer but doesn't have everything is taken in, and what the store had is kept as a
    /// copy first, also when nothing waited to be mirrored. No copy (a full disk), no import.
    #[test]
    fn an_import_that_would_drop_records_keeps_a_copy_first() {
        let dir = tmp("drops");
        let file = dir.join("atlas-state.json");
        std::fs::write(&file, with_tasks(3).to_string()).unwrap();
        let s = store_in(&dir);
        s.attach_legacy(&file, 1).unwrap();
        std::fs::write(&file, with_tasks(1).to_string()).unwrap();
        let blocked = dir.join("atlas-state.store-7.json.tmp");
        std::fs::create_dir(&blocked).unwrap();
        assert!(s.attach_legacy(&file, 7).is_err());
        assert_eq!(s.list_records("task").unwrap().len(), 3, "nothing was taken in");
        std::fs::remove_dir(&blocked).unwrap();
        assert_eq!(s.attach_legacy(&file, 7).unwrap().action, Attach::Reimported);
        assert_eq!(s.list_records("task").unwrap().len(), 1);
        let kept: Value =
            serde_json::from_slice(&std::fs::read(dir.join("atlas-state.store-7.json")).unwrap()).unwrap();
        assert_eq!(kept["tasks"].as_array().unwrap().len(), 3);
        // one that only adds needs no copy
        std::fs::write(&file, with_tasks(4).to_string()).unwrap();
        assert_eq!(s.attach_legacy(&file, 8).unwrap().action, Attach::Reimported);
        assert!(!dir.join("atlas-state.store-8.json").exists());
        // and one that has an older version of something does
        let mut newer = with_tasks(4);
        newer["tasks"][0]["updatedAt"] = json!(9);
        std::fs::write(&file, newer.to_string()).unwrap();
        s.attach_legacy(&file, 9).unwrap();
        std::fs::write(&file, with_tasks(4).to_string()).unwrap();
        s.attach_legacy(&file, 10).unwrap();
        assert!(dir.join("atlas-state.store-10.json").exists());
    }

    /// Two copies in the same millisecond, or after the clock was set back: the second used to replace the first, or to
    /// look older than one he had been told about.
    #[test]
    fn a_copy_never_replaces_another_and_is_always_the_newest() {
        let dir = tmp("clock");
        let file = dir.join("atlas-state.json");
        let kept = |what: &str| -> Vec<(i64, String)> {
            let mut all: Vec<(i64, String)> = std::fs::read_dir(&dir)
                .unwrap()
                .map(|e| e.unwrap().path())
                .filter_map(|p| {
                    let name = p.file_name().unwrap().to_string_lossy().into_owned();
                    let t = name.strip_prefix(what)?.strip_suffix(".json")?.parse().ok()?;
                    Some((t, std::fs::read_to_string(&p).unwrap()))
                })
                .collect();
            all.sort();
            all
        };
        std::fs::write(&file, with_tasks(3).to_string()).unwrap();
        let s = store_in(&dir);
        s.attach_legacy(&file, 1).unwrap();
        // (what the file has, the clock): the store has more each time
        for (theirs, now) in [(2, 7), (1, 7), (0, 3)] {
            std::fs::write(&file, with_tasks(theirs).to_string()).unwrap();
            assert_eq!(s.attach_legacy(&file, now).unwrap().action, Attach::Reimported);
        }
        let held: Vec<usize> = kept("atlas-state.store-")
            .iter()
            .map(|(_, t)| serde_json::from_str::<Value>(t).unwrap()["tasks"].as_array().unwrap().len())
            .collect();
        assert_eq!(held, [3, 2, 1], "all three are there, in the order they were made");
        for broken in ["{\"tasks\": [1", "{\"tasks\": [2"] {
            std::fs::write(&file, broken).unwrap();
            assert_eq!(s.attach_legacy(&file, 7).unwrap().action, Attach::KeptStoreFileUnreadable);
        }
        let held: Vec<String> = kept("atlas-state.unreadable-").into_iter().map(|(_, t)| t).collect();
        assert_eq!(held, ["{\"tasks\": [1", "{\"tasks\": [2"]);
    }

    /// KEPT-R4, KEPT-R5: an import that keeps failing makes one copy, not one at every start; and the same damage a second
    /// time, with a good file in between, is kept again.
    #[test]
    fn one_copy_for_each_time_something_happened() {
        let dir = tmp("again");
        let file = dir.join("atlas-state.json");
        let count = |what: &str| {
            let all = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name().to_string_lossy().into_owned());
            all.filter(|n| n.starts_with(what)).count()
        };
        std::fs::write(&file, with_tasks(3).to_string()).unwrap();
        let s = store_in(&dir);
        s.attach_legacy(&file, 1).unwrap();
        let other = Connection::open(dir.join("atlas.db")).unwrap();
        other
            .execute_batch(
                "CREATE TRIGGER full_u BEFORE UPDATE ON meta WHEN NEW.key = 'imported_at' BEGIN SELECT RAISE(ABORT, 'disk full'); END;
                 CREATE TRIGGER full_i BEFORE INSERT ON meta WHEN NEW.key = 'imported_at' BEGIN SELECT RAISE(ABORT, 'disk full'); END;",
            )
            .unwrap();
        std::fs::write(&file, with_tasks(1).to_string()).unwrap();
        for now in [7, 8, 9] {
            assert!(s.attach_legacy(&file, now).is_err());
        }
        assert_eq!(count("atlas-state.store-"), 1);
        other.execute_batch("DROP TRIGGER full_u; DROP TRIGGER full_i;").unwrap();
        assert_eq!(s.attach_legacy(&file, 10).unwrap().action, Attach::Reimported);
        assert_eq!(count("atlas-state.store-"), 1);
        for now in [11, 12] {
            std::fs::write(&file, b"").unwrap();
            assert_eq!(s.attach_legacy(&file, now).unwrap().action, Attach::KeptStoreFileUnreadable);
        }
        assert_eq!(count("atlas-state.unreadable-"), 2);
    }

    /// A full Log drops its oldest entries by itself: that is no loss, and he isn't told of one.
    #[test]
    fn a_log_that_only_moved_on_needs_no_copy() {
        let dir = tmp("log");
        let file = dir.join("atlas-state.json");
        let log = |from: usize| {
            let mut d = with_tasks(1);
            d["log"] = (from..from + LOG_MAX).map(|i| json!({"id": format!("l{i}"), "at": i})).collect();
            d
        };
        std::fs::write(&file, log(0).to_string()).unwrap();
        let s = store_in(&dir);
        s.attach_legacy(&file, 1).unwrap();
        std::fs::write(&file, log(9).to_string()).unwrap();
        assert_eq!(s.attach_legacy(&file, 2).unwrap().action, Attach::Reimported);
        assert!(!dir.join("atlas-state.store-2.json").exists());
        let mut gap = log(9);
        gap["log"].as_array_mut().unwrap().remove(100);
        std::fs::write(&file, gap.to_string()).unwrap();
        s.attach_legacy(&file, 3).unwrap();
        assert!(dir.join("atlas-state.store-3.json").exists());
    }

    /// A store that is closed lets go of its database at once, also with a mirror still to come.
    #[test]
    fn a_closed_store_lets_go_at_once() {
        let dir = tmp("closed");
        let file = dir.join("atlas-state.json");
        std::fs::write(&file, with_tasks(2).to_string()).unwrap();
        let s = store_in(&dir);
        s.set_mirror_delay(Some(Duration::from_secs(30)));
        s.attach_legacy(&file, 1).unwrap();
        s.save_legacy_state(&with_tasks(3)).unwrap();
        assert!(dir.join("atlas.db-wal").exists());
        drop(s);
        assert!(!dir.join("atlas.db-wal").exists(), "the last connection is closed");
        let s = store_in(&dir);
        s.attach_legacy(&file, 2).unwrap();
        let v: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
        assert_eq!(v["tasks"].as_array().unwrap().len(), 3, "the edit is written at the next start");
    }

    /// The old file is what the old code starts from, so a mirror that is asked for writes it when it's gone.
    #[test]
    fn a_missing_file_is_written_by_the_next_flush() {
        let dir = tmp("gone");
        let file = dir.join("atlas-state.json");
        std::fs::write(&file, with_tasks(2).to_string()).unwrap();
        let s = store_in(&dir);
        s.attach_legacy(&file, 1).unwrap();
        std::fs::remove_file(&file).unwrap();
        assert!(matches!(s.flush_mirror().unwrap(), Mirror::Written(_)));
        assert_eq!(s.flush_mirror().unwrap(), Mirror::Clean);
    }

    /// R27-R4: a file with a part missing is damaged. Importing it would drop his memories from the store as well.
    #[test]
    fn a_file_with_a_part_missing_is_damage_and_never_imported() {
        let dir = tmp("part");
        let file = dir.join("atlas-state.json");
        let mut d = with_tasks(2);
        d["memories"] = json!([{"id": "m1", "text": "tea"}]);
        std::fs::write(&file, d.to_string()).unwrap();
        let s = store_in(&dir);
        s.attach_legacy(&file, 1).unwrap();
        std::fs::write(&file, d.to_string().replace("\"memories\"", "\"memoriez\"")).unwrap();
        assert_eq!(s.attach_legacy(&file, 2).unwrap().action, Attach::KeptStoreFileUnreadable);
        assert_eq!(s.list_records("memory").unwrap().len(), 1);
        assert!(dir.join("atlas-state.unreadable-2.json").exists());
    }

    /// R19-R2: once the phone's old code writes the file itself, no mirror may land on top of it.
    #[test]
    fn a_stopped_mirror_never_writes_over_the_old_codes_file() {
        let dir = tmp("stopped");
        let file = dir.join("atlas-state.json");
        let s = store_in(&dir);
        s.attach_legacy(&file, 1).unwrap();
        s.save_legacy_state(&with_tasks(2)).unwrap();
        s.stop_mirror();
        assert_eq!(s.flush_mirror().unwrap(), Mirror::NotAttached);
        assert!(!file.exists());
        std::fs::write(&file, with_tasks(3).to_string()).unwrap();
        assert_eq!(s.flush_mirror().unwrap(), Mirror::NotAttached);
        assert_eq!(s.attach_legacy(&file, 2).unwrap().action, Attach::Reimported, "the file the old code wrote wins");
        assert_eq!(s.list_records("task").unwrap().len(), 3);
    }

    #[test]
    fn wal_and_migrations_are_idempotent() {
        let dir = tmp("wal");
        let s = Store::open(dir.join("atlas.db")).unwrap();
        assert_eq!(s.journal_mode().unwrap(), "wal");
        assert_eq!(s.schema_version().unwrap(), 1);
        drop(s);
        assert_eq!(Store::open(dir.join("atlas.db")).unwrap().schema_version().unwrap(), 1);
    }

    #[test]
    fn a_database_from_a_newer_atlas_is_refused_not_guessed_at() {
        let dir = tmp("newer");
        let s = Store::open(dir.join("atlas.db")).unwrap();
        s.lock().unwrap().execute("UPDATE meta SET value = '99' WHERE key = 'schema_version'", []).unwrap();
        drop(s);
        assert_eq!(Store::open(dir.join("atlas.db")).unwrap_err().kind, Kind::Bug);
    }

    #[test]
    fn secrets_never_enter_kv() {
        let s = Store::open_in_memory().unwrap();
        for k in ["sync_code", "keys_gemini", "key_openai", "vault_x", "broker_bybit", "oauth_google", "keyshare_meta"]
        {
            assert!(matches!(s.kv_set(k, "AIzaSecret").unwrap_err().kind, Kind::PermissionDenied(_)), "{k}");
        }
        s.kv_set("theme", "dark").unwrap();
        assert_eq!(s.kv_get("theme").unwrap().as_deref(), Some("dark"));
    }

    #[test]
    fn import_keeps_everything_and_the_file_untouched() {
        let dir = tmp("import");
        let path = dir.join("atlas-state.json");
        let original = serde_json::to_vec(&doc()).unwrap();
        std::fs::write(&path, &original).unwrap();
        let mtime = std::fs::metadata(&path).unwrap().modified().unwrap();
        let s = store_in(&dir);
        let r = s.attach_legacy(&path, 1000).unwrap();
        assert_eq!(r.action, Attach::Imported);
        assert_eq!(r.counts["task"], 2);
        assert_eq!(std::fs::read(&path).unwrap(), original, "the original is byte-for-byte untouched");
        assert_eq!(std::fs::metadata(&path).unwrap().modified().unwrap(), mtime);
        let back = s.export_legacy_atlas_state().unwrap();
        assert_eq!(back, doc(), "every field, unknown ones included, in order");
        assert_eq!(serde_json::to_string(&back).unwrap(), serde_json::to_string(&doc()).unwrap());
        // a second start: the file is the store's own (imported) copy, nothing happens
        assert_eq!(s.attach_legacy(&path, 2000).unwrap().action, Attach::Current);
        assert_eq!(std::fs::read(&path).unwrap(), original);
    }

    #[test]
    fn the_file_order_is_kept_not_the_id_order() {
        // P2-R7's reproduction: memories oldest -> newest with UUID-like ids; 4ca38ad's mirror listed them by id, so
        // 0.12's `memories.takeLast(25)` (the brain's brief) read effectively random ones after a rollback
        let dir = tmp("order");
        let path = dir.join("atlas-state.json");
        let d = json!({"schema": 1, "deviceId": "d", "settings": {}, "tasks": [], "log": [], "memories": [
            {"id": "e3b0c442", "text": "oldest"}, {"id": "9f86d081", "text": "middle"}, {"id": "1b4f0e98", "text": "newest"}]});
        std::fs::write(&path, d.to_string()).unwrap();
        let s = store_in(&dir);
        s.attach_legacy(&path, 1).unwrap();
        s.put_record("memory", "0000", &json!({"id": "0000", "text": "added after"}), 2, "d").unwrap();
        assert!(matches!(s.flush_mirror().unwrap(), Mirror::Written(_)));
        let on_disk: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        let texts: Vec<&str> =
            on_disk["memories"].as_array().unwrap().iter().map(|m| m["text"].as_str().unwrap()).collect();
        assert_eq!(texts, ["oldest", "middle", "newest", "added after"]);
    }

    #[test]
    fn a_reimport_takes_a_change_the_fingerprint_cant_see() {
        // someone else's file with 1.0 where the store has 1: the same fingerprint. Skipping the row by fingerprint left
        // the old value, the value check then refused the import, and every later start would have failed the same way
        let dir = tmp("folded");
        let path = dir.join("atlas-state.json");
        std::fs::write(&path, r#"{"settings":{"g":1},"tasks":[{"id":"a","n":1}],"log":[],"memories":[]}"#).unwrap();
        let s = store_in(&dir);
        s.attach_legacy(&path, 1).unwrap();
        std::fs::write(&path, r#"{"settings":{"g":1.0},"tasks":[{"id":"a","n":1.0}],"log":[],"memories":[]}"#).unwrap();
        assert_eq!(s.attach_legacy(&path, 2).unwrap().action, Attach::Reimported);
        let back = s.export_legacy_atlas_state().unwrap();
        assert!(back["tasks"][0]["n"].is_f64() && back["settings"]["g"].is_f64());
    }

    #[test]
    fn verification_sees_what_the_fingerprint_folds_together() {
        // 1 and 1.0 have the same canonical form; a store that turned one into the other must still fail the check
        let conn = Connection::open_in_memory().unwrap();
        migrate(&conn).unwrap();
        let d = json!({"tasks": [{"id": "a", "n": 1.0}]});
        replace_legacy(&conn, &d).unwrap();
        conn.execute(r#"UPDATE records SET body = '{"id":"a","n":1}'"#, []).unwrap();
        assert_eq!(fingerprint(&export_doc(&conn).unwrap()), fingerprint(&d), "the fingerprint alone is fooled");
        assert!(verify(&conn, &d).is_err());
    }

    #[test]
    fn duplicate_missing_and_odd_ids_are_not_lost() {
        // 4ca38ad keyed rows by the record's id alone: a duplicate id silently replaced the first record, and a
        // non-object element was skipped; the import "verified" because both sides collapsed the same way
        let dir = tmp("dups");
        let path = dir.join("atlas-state.json");
        let odd = json!({"schema": 1, "deviceId": "d", "settings": {}, "tasks": [
            {"id": "a", "title": "first"}, {"id": "a", "title": "second, same id"}, {"title": "no id"},
            {"id": "", "title": "empty id"}, {"id": "~0", "title": "tilde id"}, "not an object", null, 42,
            {"id": "task_3", "title": "looks like a made-up id"}], "log": [], "memories": []});
        std::fs::write(&path, odd.to_string()).unwrap();
        let s = store_in(&dir);
        assert_eq!(s.attach_legacy(&path, 1).unwrap().counts["task"], 9);
        assert_eq!(s.export_legacy_atlas_state().unwrap(), odd);
        assert_eq!(s.list_records("task").unwrap().len(), 9);
    }

    #[test]
    fn a_save_writes_only_what_changed() {
        let dir = tmp("save");
        let path = dir.join("atlas-state.json");
        std::fs::write(&path, doc().to_string()).unwrap();
        let s = store_in(&dir);
        s.attach_legacy(&path, 1).unwrap();
        let mut d = doc();
        assert_eq!(s.save_legacy_state(&d).unwrap(), SaveReport::default(), "the same document: nothing written");
        d["tasks"][1]["title"] = json!("Read 20 pages");
        assert_eq!(s.save_legacy_state(&d).unwrap(), SaveReport { rows_written: 1, rows_deleted: 0 });
        d["tasks"].as_array_mut().unwrap().push(json!({"id": "t3", "title": "new"}));
        assert_eq!(
            s.save_legacy_state(&d).unwrap(),
            SaveReport { rows_written: 1, rows_deleted: 0 },
            "an append is one row"
        );
        d["tasks"].as_array_mut().unwrap().remove(0);
        assert_eq!(
            s.save_legacy_state(&d).unwrap(),
            SaveReport { rows_written: 0, rows_deleted: 1 },
            "a delete moves nothing"
        );
        d["tasks"].as_array_mut().unwrap().insert(0, json!({"id": "t0", "title": "at the front"}));
        assert_eq!(
            s.save_legacy_state(&d).unwrap(),
            SaveReport { rows_written: 1, rows_deleted: 0 },
            "a front insert is one row"
        );
        d["tasks"].as_array_mut().unwrap().insert(2, json!({"id": "t9", "title": "in the middle"}));
        assert_eq!(s.save_legacy_state(&d).unwrap().rows_written, 1);
        assert_eq!(s.export_legacy_atlas_state().unwrap(), d);
        assert!(s.save_legacy_state(&json!({"no": "tasks"})).is_err());
        assert_eq!(s.export_legacy_atlas_state().unwrap(), d, "a refused save changes nothing");
    }

    #[test]
    fn positions_survive_many_inserts_at_one_spot() {
        let dir = tmp("pos");
        let s = store_in(&dir);
        let mut d = json!({"tasks": [{"id": "a"}, {"id": "z"}]});
        s.save_legacy_state(&d).unwrap();
        for i in 0..200 {
            // always just after the first: halves the same gap until doubles run out, then renumbers
            d["tasks"].as_array_mut().unwrap().insert(1, json!({"id": format!("n{i}")}));
            s.save_legacy_state(&d).unwrap();
        }
        assert_eq!(s.export_legacy_atlas_state().unwrap(), d);
    }

    #[test]
    fn the_mirror_follows_and_never_overwrites_someone_elses_file() {
        let dir = tmp("mirror");
        let path = dir.join("atlas-state.json");
        std::fs::write(&path, doc().to_string()).unwrap();
        let s = store_in(&dir);
        s.attach_legacy(&path, 1).unwrap();
        assert_eq!(s.flush_mirror().unwrap(), Mirror::Clean);
        let mut d = doc();
        d["memories"].as_array_mut().unwrap().push(json!({"id": "m2", "text": "new memory"}));
        s.save_legacy_state(&d).unwrap();
        assert!(matches!(s.flush_mirror().unwrap(), Mirror::Written(_)));
        let on_disk: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(on_disk, d, "the mirror is the store");
        assert_eq!(s.attach_legacy(&path, 2).unwrap().action, Attach::Current);

        // rollback: the previous Atlas (or the Kotlin fallback) edits the file; then the store gets a change too
        let mut theirs = d.clone();
        theirs["tasks"].as_array_mut().unwrap().push(json!({"id": "t-old-app", "title": "made after a rollback"}));
        std::fs::write(&path, theirs.to_string()).unwrap();
        s.put_record("log", "l9", &json!({"id": "l9", "at": 9}), 9, "x").unwrap();
        assert_eq!(s.flush_mirror().unwrap(), Mirror::Reimported, "their file is newer: imported, not overwritten");
        assert_eq!(s.export_legacy_atlas_state().unwrap(), theirs);
        let on_disk: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(on_disk, theirs);
        // the edit only the store had ("l9") is in the copy kept aside, not silently gone (P2-R12)
        let aside: Vec<PathBuf> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().path())
            .filter(|p| p.file_name().unwrap().to_string_lossy().starts_with("atlas-state.store-"))
            .collect();
        assert_eq!(aside.len(), 1);
        assert!(std::fs::read_to_string(&aside[0]).unwrap().contains("\"l9\""));
    }

    #[test]
    fn rollback_then_forward_imports_the_newer_file() {
        // 4ca38ad never imported again once `imported_from` was set, so after a rollback to 0.12 and back its mirror
        // would have written the old store over everything made in between
        let dir = tmp("rollforward");
        let path = dir.join("atlas-state.json");
        std::fs::write(&path, doc().to_string()).unwrap();
        let s = store_in(&dir);
        s.attach_legacy(&path, 1).unwrap();
        drop(s);
        let mut newer = doc();
        newer["tasks"][0]["title"] = json!("edited in 0.12 after a rollback");
        std::fs::write(&path, newer.to_string()).unwrap();
        let s = store_in(&dir);
        assert_eq!(s.attach_legacy(&path, 2).unwrap().action, Attach::Reimported);
        assert_eq!(s.export_legacy_atlas_state().unwrap(), newer);
        assert_eq!(serde_json::from_slice::<Value>(&std::fs::read(&path).unwrap()).unwrap(), newer);
    }

    #[test]
    fn unreadable_file_is_copied_aside_and_the_store_rewrites_a_good_one() {
        let dir = tmp("unreadable");
        let path = dir.join("atlas-state.json");
        std::fs::write(&path, b"{not json").unwrap();
        let s = store_in(&dir);
        assert!(s.attach_legacy(&path, 7).is_err(), "nothing imported yet: the Kotlin path decides");
        assert_eq!(std::fs::read(&path).unwrap(), b"{not json", "never changed");
        assert!(dir.join("atlas-state.unreadable-7.json").exists());
        std::fs::write(&path, doc().to_string()).unwrap();
        s.attach_legacy(&path, 8).unwrap();
        std::fs::write(&path, b"garbage").unwrap();
        assert_eq!(s.attach_legacy(&path, 9).unwrap().action, Attach::KeptStoreFileUnreadable);
        assert_eq!(std::fs::read(dir.join("atlas-state.unreadable-9.json")).unwrap(), b"garbage", "the copy is kept");
        assert_eq!(serde_json::from_slice::<Value>(&std::fs::read(&path).unwrap()).unwrap(), doc());
    }

    #[test]
    fn a_missing_file_is_written_again_from_the_store() {
        let dir = tmp("missing");
        let path = dir.join("atlas-state.json");
        let s = store_in(&dir);
        assert_eq!(s.attach_legacy(&path, 1).unwrap().action, Attach::Fresh);
        assert!(!path.exists(), "a fresh store writes nothing until there's something");
        s.save_legacy_state(&doc()).unwrap();
        s.flush_mirror().unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(s.attach_legacy(&path, 2).unwrap().action, Attach::RecreatedFile);
        assert_eq!(serde_json::from_slice::<Value>(&std::fs::read(&path).unwrap()).unwrap(), doc());
    }

    #[test]
    fn the_mirror_is_written_by_itself_after_a_change() {
        let dir = tmp("auto");
        let path = dir.join("atlas-state.json");
        let s = Store::open(dir.join("atlas.db")).unwrap();
        s.set_mirror_delay(Some(Duration::from_millis(50)));
        s.attach_legacy(&path, 1).unwrap();
        s.save_legacy_state(&doc()).unwrap();
        let mut d = doc();
        d["tasks"][0]["title"] = json!("second edit in the same burst");
        s.save_legacy_state(&d).unwrap();
        for _ in 0..100 {
            if path.exists() && serde_json::from_slice::<Value>(&std::fs::read(&path).unwrap()).ok() == Some(d.clone())
            {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("the mirror wasn't written");
    }

    #[test]
    fn search_finds_words_safely_and_follows_edits() {
        let s = Store::open_in_memory().unwrap();
        s.save_legacy_state(&doc()).unwrap();
        assert_eq!(s.search("cafe", None, 5).unwrap()[0].id, "m1", "accents ignored");
        assert_eq!(s.search("gy", Some("task"), 5).unwrap()[0].id, "t1", "prefixes match");
        for q in ["\"", "*", "AND", "NEAR(", "-", "a OR", "'; DROP TABLE records; --", ""] {
            assert!(s.search(q, None, 5).is_ok(), "{q}");
        }
        let mut d = doc();
        d["tasks"][0]["title"] = json!("Swim");
        s.save_legacy_state(&d).unwrap();
        assert!(s.search("gym", None, 5).unwrap().is_empty(), "the old text is out of the index");
        assert_eq!(s.search("swim", None, 5).unwrap()[0].id, "t1");
        s.put_chat_message("main", "c1", &json!({"id": "c1", "text": "Sourdough recipe"}), 1).unwrap();
        assert_eq!(s.search("sourdough", None, 5).unwrap()[0].kind, "chat");
        assert!(s.delete_record("chat", "c1").unwrap());
        assert!(s.search("sourdough", None, 5).unwrap().is_empty());
        // FTS5's own check that the index matches the records table exactly (an error if not)
        s.lock().unwrap().execute("INSERT INTO fts(fts, rank) VALUES('integrity-check', 1)", []).unwrap();
    }
}
