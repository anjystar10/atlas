//! # Phase 2 UniFFI exports (`atlas-core::store` + `atlas-sync::crypto`)
//!
//! Thin boundary layer between Kotlin (`RustStore.kt`) and the SQLite WAL store / sync crypto.
//! No business logic lives here; database handles are cached per path so repeated FFI calls reuse
//! the open WAL connection instead of re-opening SQLite on every call.

use std::collections::HashMap;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};

use atlas_core::Secret;
use atlas_core::store::Store;
use serde_json::{Value, json};

/// Error returned across UniFFI for store and sync crypto calls.
/// Field is named `why` (never `message`) so UniFFI's generated Kotlin exception does not clash with `Throwable.message`.
#[derive(Debug, PartialEq, Eq, uniffi::Error)]
pub enum StoreError {
    /// Store or crypto operation failed.
    Failed {
        /// Plain explanation safe to log or fall back from.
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

/// Summary returned by [`store_import_legacy_json`].
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct StoreImportSummary {
    /// Total number of imported records across all kinds.
    pub total: u64,
    /// Overall SHA-1 verification fingerprint across sorted `kind:id=fp` lines.
    pub fingerprint: String,
    /// True when `meta.imported_from` was already recorded and nothing was re-imported.
    pub already_imported: bool,
}

/// One full-text search hit returned by [`store_search`].
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct StoreSearchHit {
    /// Record kind (`task`, `memory`, `log`, ...).
    pub kind: String,
    /// Record ID within its kind.
    pub id: String,
    /// Short snippet from the matched content.
    pub snippet: String,
    /// BM25 relevance score (lower is better in SQLite FTS5).
    pub score: f64,
}

fn cache() -> &'static Mutex<HashMap<String, Arc<Store>>> {
    static CACHE: OnceLock<Mutex<HashMap<String, Arc<Store>>>> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

fn open_cached(db_path: &str) -> Result<Arc<Store>, StoreError> {
    let key = std::fs::canonicalize(db_path).map_or_else(|_| db_path.to_owned(), |p| p.to_string_lossy().into_owned());
    let mut map = cache().lock().map_err(|_| StoreError::Failed { why: "store cache lock poisoned".to_owned() })?;
    if let Some(existing) = map.get(&key) {
        return Ok(existing.clone());
    }
    let store = Arc::new(Store::open(db_path).map_err(|e| StoreError::Failed { why: e.words() })?);
    let canonical_after =
        std::fs::canonicalize(db_path).map_or_else(|_| key.clone(), |p| p.to_string_lossy().into_owned());
    map.insert(canonical_after, store.clone());
    Ok(store)
}

/// Imports a legacy `atlas-state.json` file read-only inside one verified SQLite transaction.
#[uniffi::export]
pub fn store_import_legacy_json(
    db_path: &str,
    legacy_json_path: &str,
    now_ms: i64,
) -> Result<StoreImportSummary, StoreError> {
    let store = open_cached(db_path)?;
    let rep = store
        .import_legacy_atlas_state(Path::new(legacy_json_path), now_ms)
        .map_err(|e| StoreError::Failed { why: e.words() })?;
    Ok(StoreImportSummary {
        total: rep.total() as u64,
        fingerprint: rep.fingerprint,
        already_imported: rep.already_imported,
    })
}

/// Exports the full legacy `atlas-state.json` document as a JSON string.
#[uniffi::export]
pub fn store_export_legacy_json(db_path: &str) -> Result<String, StoreError> {
    let store = open_cached(db_path)?;
    let val = store.export_legacy_atlas_state().map_err(|e| StoreError::Failed { why: e.words() })?;
    serde_json::to_string(&val).map_err(|e| StoreError::Failed { why: e.to_string() })
}

/// Atomically writes the legacy JSON mirror file and returns bytes written.
#[uniffi::export]
pub fn store_write_legacy_mirror(db_path: &str, legacy_json_path: &str) -> Result<u64, StoreError> {
    let store = open_cached(db_path)?;
    let bytes =
        store.write_legacy_mirror(Path::new(legacy_json_path)).map_err(|e| StoreError::Failed { why: e.words() })?;
    Ok(bytes as u64)
}

/// Upserts one record into SQLite and updates its FTS5 index row.
#[uniffi::export]
pub fn store_put_record(
    db_path: &str,
    kind: &str,
    id: &str,
    body_json: &str,
    updated_at: i64,
    device: &str,
) -> Result<(), StoreError> {
    let store = open_cached(db_path)?;
    let val: Value = serde_json::from_str(body_json).map_err(|e| StoreError::Failed { why: e.to_string() })?;
    store.put_record(kind, id, &val, updated_at, device).map_err(|e| StoreError::Failed { why: e.words() })
}

/// Reads an active record by `(kind, id)` as JSON text, or `None` if missing/deleted.
#[uniffi::export]
pub fn store_get_record(db_path: &str, kind: &str, id: &str) -> Result<Option<String>, StoreError> {
    let store = open_cached(db_path)?;
    let got = store.get_record(kind, id).map_err(|e| StoreError::Failed { why: e.words() })?;
    Ok(got.map(|v| v.to_string()))
}

/// Lists all active records of `kind` as a JSON array of `{"id": ..., "body": ...}` objects.
#[uniffi::export]
pub fn store_list_records(db_path: &str, kind: &str) -> Result<String, StoreError> {
    let store = open_cached(db_path)?;
    let rows = store.list_records(kind).map_err(|e| StoreError::Failed { why: e.words() })?;
    let arr: Vec<Value> = rows.into_iter().map(|(id, body)| json!({ "id": id, "body": body })).collect();
    Ok(Value::Array(arr).to_string())
}

/// Soft-deletes a record and removes its FTS5 entry.
#[uniffi::export]
pub fn store_delete_record(db_path: &str, kind: &str, id: &str, at: i64) -> Result<(), StoreError> {
    let store = open_cached(db_path)?;
    store.delete_record(kind, id, at).map_err(|e| StoreError::Failed { why: e.words() })
}

/// Searches indexed records via SQLite FTS5.
#[uniffi::export]
#[allow(clippy::needless_pass_by_value)] // UniFFI requires owned Option<String>
pub fn store_search(
    db_path: &str,
    query: &str,
    kind: Option<String>,
    limit: u32,
) -> Result<Vec<StoreSearchHit>, StoreError> {
    let store = open_cached(db_path)?;
    let hits =
        store.search(query, kind.as_deref(), limit as usize).map_err(|e| StoreError::Failed { why: e.words() })?;
    Ok(hits
        .into_iter()
        .map(|h| StoreSearchHit { kind: h.kind, id: h.id, snippet: h.snippet, score: h.score })
        .collect())
}

/// Normalizes a typed sync link code to canonical `ATLS-XXXX-...` form, or `None` if invalid.
#[uniffi::export]
pub fn sync_normalize_code(code: &str) -> Option<String> {
    atlas_sync::normalize(code)
}

/// Computes the hex SHA-256 owner ID hash from a sync link code.
#[uniffi::export]
pub fn sync_owner_id(code: &str) -> String {
    let secret = Secret::from(code);
    atlas_sync::owner(&secret)
}

/// Encrypts `plain` with AES-256-GCM using the key derived from `code`.
#[uniffi::export]
pub fn sync_encrypt_payload(code: &str, plain: &str) -> Result<String, StoreError> {
    let secret = Secret::from(code);
    let key = atlas_sync::LinkKey::new(&secret);
    key.encrypt(plain).map_err(|e| StoreError::Failed { why: e.to_string() })
}

/// Decrypts an AES-256-GCM sync `payload` using the key derived from `code`.
#[uniffi::export]
pub fn sync_decrypt_payload(code: &str, payload: &str) -> Result<String, StoreError> {
    let secret = Secret::from(code);
    let key = atlas_sync::LinkKey::new(&secret);
    key.decrypt(payload).map_err(|e| StoreError::Failed { why: e.to_string() })
}
