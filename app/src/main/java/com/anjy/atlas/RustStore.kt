package com.anjy.atlas

import com.anjy.atlas.rust.StoreException
import com.anjy.atlas.rust.StoreImportSummary
import com.anjy.atlas.rust.StoreSearchHit
import com.anjy.atlas.rust.storeDeleteRecord
import com.anjy.atlas.rust.storeExportLegacyJson
import com.anjy.atlas.rust.storeGetRecord
import com.anjy.atlas.rust.storeImportLegacyJson
import com.anjy.atlas.rust.storeListRecords
import com.anjy.atlas.rust.storePutRecord
import com.anjy.atlas.rust.storeSearch
import com.anjy.atlas.rust.storeWriteLegacyMirror
import com.anjy.atlas.rust.syncDecryptPayload
import com.anjy.atlas.rust.syncEncryptPayload
import com.anjy.atlas.rust.syncNormalizeCode
import com.anjy.atlas.rust.syncOwnerId
import org.json.JSONArray
import org.json.JSONObject
import java.util.concurrent.atomic.AtomicInteger

/**
 * Bridge from Kotlin (`Sync`, `Store`) to the Rust `atlas-core::store` (SQLite WAL + FTS5) and
 * `atlas-sync::crypto` (AES-256-GCM, link-code normalization, owner hash) through UniFFI.
 *
 * Keeps a switch back to Kotlin for one release (`forceKotlin`), and counts every unexpected native
 * fallback. Expected domain errors ([StoreException.Failed], e.g. wrong decryption key or corrupt
 * legacy JSON) are rethrown directly without incrementing fallbacks.
 */
object RustStore {
    /** Global switch back to the Kotlin path (tests and emergency rollback). */
    @Volatile var forceKotlin = false

    /** Unexpected fallbacks from Rust to Kotlin across store/sync calls. */
    val fallbacks = AtomicInteger()

    /** Whether store and sync crypto helpers should execute in Rust. */
    fun useRust(): Boolean = !forceKotlin && RustCore.enabled

    fun <T> run(op: String, rust: () -> T, kotlin: () -> T): T {
        if (!useRust()) return kotlin()
        return try {
            rust()
        } catch (e: StoreException.Failed) {
            // Expected crypto/store error: propagate directly without counting as a fallback.
            throw IllegalArgumentException(e.why, e)
        } catch (t: Throwable) {
            fallbacks.incrementAndGet()
            RustCore.fellBack("store.$op", t)
            kotlin()
        }
    }

    // ---------------------------------------------------------------- Sync crypto helpers

    fun normalizeCode(code: String, kotlin: () -> String?): String? =
        run("normalizeCode", { syncNormalizeCode(code) }, kotlin)

    fun ownerId(code: String, kotlin: () -> String): String =
        run("ownerId", { syncOwnerId(code) }, kotlin)

    fun encryptPayload(code: String, plain: String, kotlin: () -> String): String =
        run("encryptPayload", { syncEncryptPayload(code, plain) }, kotlin)

    fun decryptPayload(code: String, payload: String, kotlin: () -> String): String =
        run("decryptPayload", { syncDecryptPayload(code, payload) }, kotlin)

    // ---------------------------------------------------------------- SQLite WAL + FTS5 store

    fun importLegacyJson(
        dbPath: String,
        legacyJsonPath: String,
        nowMs: Long = System.currentTimeMillis(),
    ): StoreImportSummary = storeImportLegacyJson(dbPath, legacyJsonPath, nowMs)

    fun exportLegacyJson(dbPath: String): String = storeExportLegacyJson(dbPath)

    fun writeLegacyMirror(dbPath: String, legacyJsonPath: String): Long =
        storeWriteLegacyMirror(dbPath, legacyJsonPath).toLong()

    fun putRecord(
        dbPath: String,
        kind: String,
        id: String,
        body: JSONObject,
        updatedAt: Long,
        device: String,
    ) = storePutRecord(dbPath, kind, id, body.toString(), updatedAt, device)

    fun getRecord(dbPath: String, kind: String, id: String): JSONObject? =
        storeGetRecord(dbPath, kind, id)?.let { JSONObject(it) }

    fun listRecords(dbPath: String, kind: String): JSONArray =
        JSONArray(storeListRecords(dbPath, kind))

    fun deleteRecord(dbPath: String, kind: String, id: String, at: Long) =
        storeDeleteRecord(dbPath, kind, id, at)

    fun search(
        dbPath: String,
        query: String,
        kind: String? = null,
        limit: Int = 20,
    ): List<StoreSearchHit> = storeSearch(dbPath, query, kind, limit.coerceAtLeast(0).toUInt())
}
