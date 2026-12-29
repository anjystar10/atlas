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
    /// No connection could be made, so nothing was sent: the phone's own client may do the call instead (P2-R15).
    CantConnect {
        /// What went wrong, in words.
        why: String,
    },
}

impl std::fmt::Display for StoreError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StoreError::Failed { why } | StoreError::CantConnect { why } => f.write_str(why),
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

    /// The phone's old code writes `atlas-state.json` itself from now on: no mirror is written after this returns, until
    /// the store is attached again.
    pub fn stop_mirror(&self) {
        self.store.stop_mirror();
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

// ---------------------------------------------------------------------------------------------------- sync

/// One record that syncs, as the phone reads it (its JSON as text).
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct SyncRecord {
    /// "task", "memory", "log", "profile", "chat" or a registered kind.
    pub kind: String,
    /// Its id.
    pub id: String,
    /// The record as JSON text.
    pub json: String,
}

/// Everything that syncs right now, and the kinds that couldn't be read just now.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct SyncSnapshot {
    /// Every record in the synced window (the device's presence is added by the core).
    pub records: Vec<SyncRecord>,
    /// Kinds that couldn't be read just now (left exactly as they are).
    pub skip: Vec<String>,
}

/// A record from the other device to apply here; `json` is `None` for a deletion.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct SyncChange {
    /// Its kind.
    pub kind: String,
    /// Its id.
    pub id: String,
    /// The record as JSON text, or `None` to delete it.
    pub json: Option<String>,
}

/// What applying the changes did (`kind:id` keys).
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct SyncApplied {
    /// Records a screen couldn't take in just now (parked, tried again next time).
    pub failed: Vec<String>,
    /// Records where a screen kept its own, newer copy (it goes back up).
    pub kept_mine: Vec<String>,
}

/// A deletion Atlas recorded itself.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct SyncGone {
    /// `kind:id`.
    pub key: String,
    /// When, by this device's clock.
    pub at: i64,
}

/// The phone's side of a sync (Kotlin implements it): reading the records from the screens' own stores and applying
/// the ones that came in. Called on the thread that called [`sync_run_once`].
#[uniffi::export(with_foreign)]
pub trait SyncHost: Send + Sync {
    /// Every record that syncs, read now.
    fn records(&self) -> Result<SyncSnapshot, StoreError>;
    /// Applies records from the other device. An error stops the sync (nothing is lost: they're pulled again).
    fn apply(&self, changes: Vec<SyncChange>) -> Result<SyncApplied, StoreError>;
    /// Deletions Atlas recorded itself.
    fn gone(&self) -> Vec<SyncGone>;
    /// Forgets recorded deletions the cloud now has.
    fn drop_gone(&self, keys: Vec<String>);
    /// `kind:id` of every chat message and Log entry here, also those too old for the synced part.
    fn older(&self) -> Result<Vec<String>, StoreError>;
    /// `sync-state.json`'s text, or empty when there's none or it was reset.
    fn place(&self) -> String;
    /// Saves `sync-state.json`, after the records it describes are on the disk, in the store and in `atlas-state.json`.
    /// An error stops the sync, with nothing saved.
    fn save_place(&self, text: String) -> Result<(), StoreError>;
}

/// What one sync needs besides the records and the link code (which is its own argument, never in a record: a record
/// prints all its fields in Rust's `Debug` and Kotlin's `toString()`; P2-R14).
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct SyncConfig {
    /// The cloud's RPC address (`https://<project>.supabase.co/rest/v1/rpc`).
    pub base_url: String,
    /// The project's publishable key.
    pub api_key: String,
    /// This device's id.
    pub me: String,
    /// "android".
    pub platform: String,
    /// The device's name ("OPPO CPH2…").
    pub name: String,
    /// The app's version.
    pub app: String,
    /// Kinds screens registered beyond the built-in ones.
    pub registered: Vec<String>,
    /// Registered kinds whose absence means deleted.
    pub implicit: Vec<String>,
    /// `currentTimeMillis - elapsedRealtime`.
    pub boot_base_ms: i64,
}

/// A sync problem in the phone's words.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct SyncProblem {
    /// "offline", "paused", "refused", "outdated", "cloud", "other".
    pub kind: String,
    /// What the user reads.
    pub text: String,
    /// What the user can do, if anything.
    pub fix: Option<String>,
}

/// How a sync went.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct SyncOutcome {
    /// The line the phone shows.
    pub text: String,
    /// Records taken in.
    pub got: u32,
    /// Records sent.
    pub put: u32,
    /// Sync again soon (the cloud had a newer edit).
    pub again: bool,
    /// Edits the cloud doesn't have yet.
    pub pending: u32,
    /// Records too big for the cloud.
    pub too_big: u32,
    /// Records parked.
    pub parked: u32,
    /// Every device as it last said, as a JSON object (`id` → presence).
    pub devices_json: String,
    /// The cloud's clock minus this device's.
    pub skew: i64,
    /// When it finished (0 when it failed).
    pub last_at: i64,
    /// It stopped because no connection could be made; the request it stopped at was never sent, so the phone's own
    /// sync may carry on from the state file.
    pub could_not_connect: bool,
    /// What went wrong, if it did.
    pub problem: Option<SyncProblem>,
}

struct HostBridge(Arc<dyn SyncHost>);

fn parse_obj(text: &str) -> Result<Value, String> {
    serde_json::from_str::<Value>(text).map_err(|_| "a record from the phone isn't JSON".to_owned())
}

impl atlas_sync::engine::Host for HostBridge {
    fn older(&self) -> Result<std::collections::HashSet<String>, String> {
        self.0.older().map(|v| v.into_iter().collect()).map_err(|e| e.to_string())
    }

    fn place(&self) -> String {
        self.0.place()
    }

    fn save_place(&self, text: &str) -> Result<(), String> {
        self.0.save_place(text.to_owned()).map_err(|e| e.to_string())
    }

    fn records(&self) -> Result<atlas_sync::engine::Snapshot, String> {
        let s = self.0.records().map_err(|e| e.to_string())?;
        let mut records = Vec::with_capacity(s.records.len());
        for r in s.records {
            records.push(atlas_sync::engine::Record { kind: r.kind, id: r.id, json: parse_obj(&r.json)? });
        }
        Ok(atlas_sync::engine::Snapshot { records, skip: s.skip })
    }

    fn apply(&self, changes: Vec<atlas_sync::engine::Change>) -> Result<atlas_sync::engine::Applied, String> {
        let out = changes
            .into_iter()
            .map(|c| SyncChange { kind: c.kind, id: c.id, json: c.json.map(|v| v.to_string()) })
            .collect();
        let a = self.0.apply(out).map_err(|e| e.to_string())?;
        Ok(atlas_sync::engine::Applied { failed: a.failed, kept_mine: a.kept_mine })
    }

    fn gone(&self) -> std::collections::HashMap<String, i64> {
        self.0.gone().into_iter().map(|g| (g.key, g.at)).collect()
    }

    fn drop_gone(&self, keys: Vec<String>) {
        self.0.drop_gone(keys);
    }
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

/// One sync (`Sync.runOnce`'s work), in Rust: the phone's records through `host`, the cloud over the core's HTTPS
/// client, `sync-state.json` in the format the Kotlin path reads. Blocks the calling thread (a background one) until
/// done; never panics on the cloud's or the phone's data.
#[uniffi::export]
pub fn sync_run_once(host: Arc<dyn SyncHost>, code: String, config: SyncConfig) -> SyncOutcome {
    let cloud = atlas_sync::cloud::HttpCloud::new(&config.base_url, &config.api_key);
    let mut presence = serde_json::Map::new();
    presence.insert("platform".into(), json!(config.platform));
    presence.insert("name".into(), json!(config.name));
    presence.insert("app".into(), json!(config.app));
    let cfg = atlas_sync::engine::RunConfig {
        code: Secret::from(code),
        me: config.me,
        presence,
        registered: config.registered,
        implicit: config.implicit,
        boot_base_ms: config.boot_base_ms,
    };
    let o = atlas_sync::engine::run_once(&cloud, &HostBridge(host), &cfg);
    SyncOutcome {
        text: o.text,
        got: count(o.got),
        put: count(o.put),
        again: o.again,
        pending: count(o.pending),
        too_big: count(o.too_big),
        parked: count(o.parked),
        devices_json: Value::Object(o.devices).to_string(),
        skew: o.skew,
        last_at: o.last_at,
        could_not_connect: o.could_not_connect,
        problem: o.problem.map(|p| SyncProblem { kind: p.kind, text: p.text, fix: p.fix }),
    }
}

// ---------------------------------------------------------------------------------------------------- Device Link

/// A peer on the link, as it last said.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct LinkPeer {
    /// Its device id.
    pub device: String,
    /// Its name.
    pub name: String,
    /// "windows", "android", …
    pub platform: String,
    /// How long ago it checked in (relay clock).
    pub ago_ms: i64,
    /// Everything it said about itself, as JSON text.
    pub info_json: String,
}

/// A newest screen frame of a device.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct LinkFrame {
    /// Its sequence number.
    pub seq: i64,
    /// The frame as JSON text.
    pub json: String,
}

/// One link code's Device Link client (`Link.kt`'s relay calls). Make a new one when the code changes.
#[derive(uniffi::Object)]
pub struct LinkRelay {
    client: atlas_sync::link::LinkClient,
}

fn link_failed(e: &atlas_sync::link::LinkError) -> StoreError {
    let why = e.failure.words();
    if e.not_sent { StoreError::CantConnect { why } } else { StoreError::Failed { why } }
}

#[uniffi::export]
#[allow(clippy::needless_pass_by_value)] // UniFFI hands over owned values
impl LinkRelay {
    /// A client for `code` on device `me`, talking to the relay at `base_url`.
    #[uniffi::constructor]
    pub fn new(base_url: String, api_key: String, code: String, me: String) -> Arc<Self> {
        let cloud = Arc::new(atlas_sync::cloud::HttpCloud::with_idle(
            &base_url,
            &api_key,
            atlas_sync::cloud::HttpCloud::LINK_IDLE,
        ));
        Arc::new(LinkRelay { client: atlas_sync::link::LinkClient::new(cloud, &Secret::from(code), &me) })
    }

    /// This device's id from here on (it changes after damage or a restore); the place in the relay stays.
    pub fn set_me(&self, me: String) {
        self.client.set_me(&me);
    }

    /// Says this device is here (`info_json`: name, platform, caps…) and learns who else is.
    pub fn beat(&self, info_json: String) -> Result<Vec<LinkPeer>, StoreError> {
        let Ok(Value::Object(info)) = serde_json::from_str::<Value>(&info_json) else {
            return Err(StoreError::Failed { why: "the device note isn't a JSON object".to_owned() });
        };
        let peers = self.client.beat(info).map_err(|e| link_failed(&e))?;
        Ok(peers
            .into_iter()
            .map(|p| LinkPeer {
                device: p.device,
                name: p.name,
                platform: p.platform,
                ago_ms: p.ago_ms,
                info_json: p.info.to_string(),
            })
            .collect())
    }

    /// Messages for this device since the last pull (decrypted, accepted, never twice), as JSON texts.
    pub fn pull(&self, wait_ms: i64) -> Result<Vec<String>, StoreError> {
        Ok(self.client.pull(wait_ms).map_err(|e| link_failed(&e))?.into_iter().map(|m| m.to_string()).collect())
    }

    /// How far this client has read in the relay (-1: not started), for the Kotlin calls to carry on from.
    pub fn cursor(&self) -> i64 {
        self.client.cursor()
    }

    /// Sends one message of kind `k` to `to` with `fields_json`; returns the message as sent (JSON text).
    pub fn send(&self, to: String, k: String, fields_json: String) -> Result<String, StoreError> {
        let Ok(Value::Object(fields)) = serde_json::from_str::<Value>(&fields_json) else {
            return Err(StoreError::Failed { why: "the message fields aren't a JSON object".to_owned() });
        };
        Ok(self.client.send(&to, &k, fields).map_err(|e| link_failed(&e))?.to_string())
    }

    /// Puts this device's newest screen frame.
    pub fn frame_put(&self, seq: i64, frame_json: String) -> Result<(), StoreError> {
        let frame = serde_json::from_str::<Value>(&frame_json)
            .map_err(|_| StoreError::Failed { why: "the frame isn't JSON".to_owned() })?;
        self.client.frame_put(seq, &frame).map_err(|e| link_failed(&e))
    }

    /// The newest frame of `device` after `after`, waiting up to `wait_ms`.
    pub fn frame_get(&self, device: String, after: i64, wait_ms: i64) -> Result<Option<LinkFrame>, StoreError> {
        Ok(self
            .client
            .frame_get(&device, after, wait_ms)
            .map_err(|e| link_failed(&e))?
            .map(|(seq, v)| LinkFrame { seq, json: v.to_string() }))
    }
}
