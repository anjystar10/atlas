//! # Phase 2 exports: the store and the link-code crypto, for the phone
//!
//! Thin, as every FFI module: it converts types and calls `atlas_core::store` and `atlas_sync`; no decision lives here.
//!
//! - [`AtlasStore`]: one object per database (the phone makes one, in `RustStore.kt`). `attach` connects it to
//!   `atlas-state.json` (imports it read-only and verified, or confirms the store is current); `load_state` /
//!   `save_state` are what Kotlin's `Store` calls instead of reading and rewriting the file; `flush_mirror` writes the
//!   file now (Atlas leaving the screen); `search` is FTS5 over memories, tasks, the Log and chats.
//! - The crypto helpers (`sync_encrypt_payload`, …) are byte-for-byte the phone's 0.12 crypto (`Sync.encrypt`), proven
//!   by vectors both ways (`tools/rust-crypto-vectors.json`, `tools/sync-fixtures.json`).
//!
//! Record bodies cross as JSON text so fields this version doesn't know survive the trip. Errors cross as
//! [`StoreError`] with words that are safe to log (never a record's content or a key).

use std::path::PathBuf;
use std::sync::Arc;

use atlas_core::Secret;
use atlas_core::store::{Attach, Mirror, Store};
use serde_json::{Value, json};

/// Why a store or crypto call failed. `why` is safe to log; the phone then uses its Kotlin path (and counts it).
#[derive(Debug, PartialEq, Eq, uniffi::Error)]
pub enum StoreError {
    /// The call failed.
    Failed {
        /// What went wrong, in words (never data or a key).
        why: String,
    },
}

impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StoreError::Failed { why } => f.write_str(why),
        }
    }
}

fn failed(f: &atlas_core::Failure) -> StoreError {
    let why = if f.id.is_empty() { f.words() } else { format!("{} [{:?}]", f.words(), f.kind) };
    StoreError::Failed { why }
}

/// What `attach` did.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct AttachSummary {
    /// "fresh", "imported", "reimported", "current", "recreated_file", "kept_store_file_unreadable".
    pub action: String,
    /// Tasks, memories, Log entries and settings now in the store's state.
    pub records: u64,
    /// The fingerprint of the whole state (the same canonical JSON + SHA-1 sync uses).
    pub fingerprint: String,
}

/// What `save_state` wrote.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct SaveSummary {
    /// Rows inserted or changed.
    pub rows_written: u64,
    /// Rows deleted.
    pub rows_deleted: u64,
}

/// One full-text search match.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct StoreSearchHit {
    /// "task", "memory", "log", "chat", …
    pub kind: String,
    /// The record's id.
    pub id: String,
    /// A short piece of the matching text, the match in `[brackets]`.
    pub snippet: String,
    /// BM25 rank (lower is better).
    pub score: f64,
}

/// The phone's store: one per database file.
#[derive(uniffi::Object)]
pub struct AtlasStore {
    store: Store,
    legacy: PathBuf,
}

#[uniffi::export]
#[allow(clippy::needless_pass_by_value)] // UniFFI hands over owned values
impl AtlasStore {
    /// Opens (or creates) the database at `db_path`; `legacy_path` is the `atlas-state.json` it mirrors.
    #[uniffi::constructor]
    pub fn open(db_path: String, legacy_path: String) -> Result<Arc<Self>, StoreError> {
        let store = Store::open(&db_path).map_err(|e| failed(&e))?;
        Ok(Arc::new(AtlasStore { store, legacy: PathBuf::from(legacy_path) }))
    }

    /// Connects to the legacy file: imports it (read-only, verified) when it's new or someone else wrote it since the
    /// last mirror; otherwise keeps the store and makes sure the file is current.
    pub fn attach(&self, now_ms: i64) -> Result<AttachSummary, StoreError> {
        let r = self.store.attach_legacy(&self.legacy, now_ms).map_err(|e| failed(&e))?;
        let action = match r.action {
            Attach::Fresh => "fresh",
            Attach::Imported => "imported",
            Attach::Reimported => "reimported",
            Attach::Current => "current",
            Attach::RecreatedFile => "recreated_file",
            Attach::KeptStoreFileUnreadable => "kept_store_file_unreadable",
        };
        Ok(AttachSummary {
            action: action.to_owned(),
            records: r.counts.values().map(|n| *n as u64).sum(),
            fingerprint: r.fingerprint,
        })
    }

    /// The state document (`atlas-state.json`'s shape) from the store, as JSON text.
    pub fn load_state(&self) -> Result<String, StoreError> {
        let doc = self.store.export_legacy_atlas_state().map_err(|e| failed(&e))?;
        Ok(doc.to_string())
    }

    /// Saves the whole state document (as Kotlin's `Store.toJson` writes it): only changed records are written.
    pub fn save_state(&self, json: String) -> Result<SaveSummary, StoreError> {
        let doc: Value =
            serde_json::from_str(&json).map_err(|_| StoreError::Failed { why: "the state isn't JSON".to_owned() })?;
        let r = self.store.save_legacy_state(&doc).map_err(|e| failed(&e))?;
        Ok(SaveSummary { rows_written: r.rows_written as u64, rows_deleted: r.rows_deleted as u64 })
    }

    /// Writes the legacy file now if the store has changes it doesn't. "clean", `"written:<bytes>"`, "reimported" or
    /// "not_attached".
    pub fn flush_mirror(&self) -> Result<String, StoreError> {
        Ok(match self.store.flush_mirror().map_err(|e| failed(&e))? {
            Mirror::NotAttached => "not_attached".to_owned(),
            Mirror::Clean => "clean".to_owned(),
            Mirror::Written(n) => format!("written:{n}"),
            Mirror::Reimported => "reimported".to_owned(),
        })
    }

    /// Records matching every word of `query`, best first; `kind` narrows it ("memory", "chat"…).
    pub fn search(&self, query: String, kind: Option<String>, limit: u32) -> Result<Vec<StoreSearchHit>, StoreError> {
        let hits = self.store.search(&query, kind.as_deref(), limit as usize).map_err(|e| failed(&e))?;
        Ok(hits
            .into_iter()
            .map(|h| StoreSearchHit { kind: h.kind, id: h.id, snippet: h.snippet, score: h.score })
            .collect())
    }

    /// Adds or changes one record (its body as JSON text). Returns whether a row was written.
    pub fn put_record(&self, kind: String, id: String, body_json: String, updated_at: i64) -> Result<bool, StoreError> {
        let body: Value = serde_json::from_str(&body_json)
            .map_err(|_| StoreError::Failed { why: "the record isn't JSON".to_owned() })?;
        self.store.put_record(&kind, &id, &body, updated_at, "").map_err(|e| failed(&e))
    }

    /// One record's body as JSON text, if it exists.
    pub fn get_record(&self, kind: String, id: String) -> Result<Option<String>, StoreError> {
        Ok(self.store.get_record(&kind, &id).map_err(|e| failed(&e))?.map(|v| v.to_string()))
    }

    /// Every record of `kind`, in order, as a JSON array of `{"id", "body"}`.
    pub fn list_records(&self, kind: String) -> Result<String, StoreError> {
        let rows = self.store.list_records(&kind).map_err(|e| failed(&e))?;
        Ok(Value::Array(rows.into_iter().map(|(id, body)| json!({"id": id, "body": body})).collect()).to_string())
    }

    /// Deletes one record. Returns whether it existed.
    pub fn delete_record(&self, kind: String, id: String) -> Result<bool, StoreError> {
        self.store.delete_record(&kind, &id).map_err(|e| failed(&e))
    }
}

/// A typed link code in its one form (`ATLS-XXXX-…`), or `None` when it isn't a code (`Sync.normalize`).
#[uniffi::export]
pub fn sync_normalize_code(code: &str) -> Option<String> {
    atlas_sync::normalize(code)
}

/// The owner hash the cloud files a link's rows under (`Sync.owner`).
#[uniffi::export]
pub fn sync_owner_id(code: &str) -> String {
    atlas_sync::owner(&Secret::from(code))
}

/// `plain` sealed with the link code's key: base64(iv ‖ ciphertext ‖ tag) (`Sync.encrypt`).
#[uniffi::export]
pub fn sync_encrypt_payload(code: &str, plain: &str) -> Result<String, StoreError> {
    atlas_sync::LinkKey::new(&Secret::from(code)).encrypt(plain).map_err(|e| StoreError::Failed { why: e.to_string() })
}

/// The text inside a payload sealed with the link code's key (`Sync.decrypt`); fails for another code or a changed
/// payload.
#[uniffi::export]
pub fn sync_decrypt_payload(code: &str, payload: &str) -> Result<String, StoreError> {
    atlas_sync::LinkKey::new(&Secret::from(code))
        .decrypt(payload)
        .map_err(|e| StoreError::Failed { why: e.to_string() })
}
