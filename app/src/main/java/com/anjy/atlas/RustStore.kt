package com.anjy.atlas

import android.content.Context
import com.anjy.atlas.rust.AtlasStore
import com.anjy.atlas.rust.StoreException
import com.anjy.atlas.rust.StoreSearchHit
import com.anjy.atlas.rust.coreVersion
import com.anjy.atlas.rust.syncDecryptPayload
import com.anjy.atlas.rust.syncEncryptPayload
import com.anjy.atlas.rust.syncNormalizeCode
import com.anjy.atlas.rust.syncOwnerId
import org.json.JSONObject
import java.io.File
import java.util.concurrent.atomic.AtomicInteger

/**
 * The phone's state (reminders, memories, the Log, settings) kept by the Rust core's store (rewrite phase 2,
 * `rust/crates/atlas-core/src/store.rs`): SQLite in WAL mode, one row per record, full-text search. Until now [Store]
 * rewrote the whole `atlas-state.json` on every edit; with this on, an edit writes the records that changed and the
 * core keeps `atlas-state.json` current behind it (the "mirror", a couple of seconds later), so the previous Atlas, or
 * the Kotlin path, always finds everything there.
 *
 * How it fits in:
 * - [Store.load] asks [loadState] first and [Store.save] asks [saveState]; null / false means "the Kotlin path does
 *   it", exactly as before this file existed, and is counted in [fallbacks] (Health shows them; phase 8 deletes the
 *   Kotlin path after two weeks without one).
 * - The first call opens `files/atlas.db` and attaches it to `files/atlas-state.json`: the first time, the file is
 *   imported read-only in one verified transaction; after that the core only checks the file is still its own last
 *   mirror, and imports it again if someone else wrote it (a rollback to the previous Atlas, the Kotlin fallback).
 * - When Atlas leaves the screen, [flush] writes the mirror at once rather than in two seconds.
 * - The sync crypto helpers run in Rust too (byte-for-byte the same, proven by vectors both ways); a wrong code is an
 *   ordinary failure, not a fallback.
 *
 * Kotlin decides nothing here: it hands the state over and takes it back.
 */
object RustStore {
    private const val TAG = "AtlasCore"
    /** The default for the store switch; Settings ("rust_store" = "on" / "off") overrides it. */
    private const val DEFAULT_ON = true

    /** A switch back to the Kotlin path (tests, and a rollback if the store ever misbehaves). */
    @Volatile var forceKotlin = false
    /** Times the Kotlin path did the work because the Rust one couldn't. */
    val fallbacks = AtomicInteger()
    /** Why the store couldn't open or attach, if it couldn't. */
    @Volatile var failure: String? = null; private set
    /** What attaching did ("imported", "current", "reimported", …), for Health. */
    @Volatile var attached: String? = null; private set

    @Volatile private var handle: AtlasStore? = null
    @Volatile private var openedFor: String? = null
    private val lock = Any()

    /**
     * Which path this process uses for the state, decided at the first load and kept: true Rust, false Kotlin. One
     * path per process, so a state loaded from the file by Kotlin is never saved over a store that was ahead of the
     * file (an edit made in the last two seconds before the previous process ended, not yet mirrored).
     */
    @Volatile private var rustThisProcess: Boolean? = null
    @Volatile private var coreLoaded: Boolean? = null

    /**
     * The core, loaded now if it isn't yet. Unlike the rules (where Kotlin gives the same answer while the library
     * loads in the background), the state must come from the store when the store is on: the store may hold edits
     * the file doesn't have yet. So the first load waits for the library (once per process, about 150-300 ms on the
     * CI emulator, far less on a phone).
     */
    private fun core(): Boolean = coreLoaded ?: synchronized(lock) {
        coreLoaded ?: (try { coreVersion().isNotEmpty() } catch (t: Throwable) { failure = t.javaClass.simpleName; false })
            .also { coreLoaded = it }
    }

    /** Whether the store switch is on (Settings "rust_store", else the default) and not forced off. */
    fun storeOn(ctx: Context): Boolean = !forceKotlin && switchOn(ctx)

    private fun switchOn(ctx: Context): Boolean = try {
        when (ctx.getSharedPreferences(Secrets.PLAIN_FILE, Context.MODE_PRIVATE).getString("rust_store", null)) {
            "on" -> true
            "off" -> false
            else -> DEFAULT_ON
        }
    } catch (_: Exception) { DEFAULT_ON }

    /** The store for this app's files, opened and attached once per process. */
    private fun store(ctx: Context): AtlasStore? = synchronized(lock) {
        val dir = ctx.filesDir
        handle?.takeIf { openedFor == dir.path }?.let { return it }
        val s = AtlasStore.open(File(dir, "atlas.db").path, File(dir, "atlas-state.json").path)
        handle = s; openedFor = dir.path
        try {
            val a = s.attach(System.currentTimeMillis())
            attached = a.action; failure = null
            log("store attached: ${a.action}, ${a.records} records")
        } catch (e: StoreException) {
            // the first load tries once more; if it fails again, this process uses the Kotlin path (counted)
            attached = null; failure = e.message
            log("store couldn't attach: ${e.message}")
        }
        s
    }

    /** The state document from the store, or null: then [Store] reads the file itself, for the whole process. */
    fun loadState(ctx: Context): JSONObject? {
        if (!storeOn(ctx)) { rustThisProcess = false; return null }
        val doc = try {
            if (!core()) throw IllegalStateException("the core library didn't load")
            val s = store(ctx) ?: throw IllegalStateException("the store didn't open")
            if (attached == null) {
                // a retry: the file may have become readable, or the failure passed
                val a = s.attach(System.currentTimeMillis()); attached = a.action; failure = null
            }
            JSONObject(s.loadState())
        } catch (t: Throwable) { fellBack("load", t); null }
        rustThisProcess = doc != null
        return doc
    }

    /**
     * Saves the whole state; only changed records are written. False: [Store] writes the file itself, for the rest of
     * the process (its in-memory state is complete, so the file it writes is too, and the store imports it at the next
     * start because someone else wrote it).
     */
    fun saveState(ctx: Context, state: JSONObject): Boolean {
        if (rustThisProcess != true || !storeOn(ctx)) return false
        return try {
            val s = store(ctx) ?: throw IllegalStateException("the store didn't open")
            s.saveState(state.toString())
            true
        } catch (t: Throwable) { rustThisProcess = false; fellBack("save", t); false }
    }

    /** The Kotlin path for the rest of this process (the state came from the file after all), counted. */
    fun useKotlinThisProcess(why: String) {
        rustThisProcess = false; failure = why
        fellBack("load", IllegalStateException(why))
    }

    /** Writes the mirror now if the store has changes the file doesn't (Atlas leaving the screen). */
    fun flush(ctx: Context) {
        val s = handle ?: return
        try { s.flushMirror() } catch (t: Throwable) { fellBack("flush", t) }
    }

    /** Memories, tasks, Log entries and chats matching every word of [query], best first (empty when off). */
    fun search(ctx: Context, query: String, kind: String? = null, limit: Int = 20): List<StoreSearchHit> {
        if (rustThisProcess != true) return emptyList()
        return try { store(ctx)?.search(query, kind, limit.coerceAtLeast(0).toUInt()) ?: emptyList() } catch (t: Throwable) { fellBack("search", t); emptyList() }
    }

    /** One line for Health and bug reports. */
    fun status(ctx: Context): String = when {
        forceKotlin || !switchOn(ctx) -> "Store: Kotlin (switched off)"
        rustThisProcess == false -> "Store: Kotlin this run (${failure ?: "the store didn't load"}), ${fallbacks.get()} fallbacks"
        handle == null -> "Store: not opened yet"
        attached != null -> "Store: SQLite ($attached), ${fallbacks.get()} fallbacks"
        else -> "Store: SQLite, not attached ($failure), ${fallbacks.get()} fallbacks"
    }

    /** For tests: forget the open store (the next call opens it again). */
    internal fun closeForTests() = synchronized(lock) { handle = null; openedFor = null; attached = null; failure = null; rustThisProcess = null }

    // ---------------------------------------------------------------- the sync crypto

    /**
     * [rust] when the core is on, else [kotlin]. A [StoreException] is the crypto's own answer (a payload made with
     * another code, a damaged one) and is thrown on as Kotlin's would be; anything else is a fallback, counted.
     */
    private inline fun <T> crypto(op: String, rust: () -> T, kotlin: () -> T): T {
        if (forceKotlin || !RustCore.enabled) return kotlin()
        return try { rust() } catch (e: StoreException) { throw IllegalArgumentException(e.message, e) } catch (t: Throwable) { fellBack(op, t); kotlin() }
    }

    fun normalizeCode(code: String, kotlin: () -> String?): String? = crypto("normalizeCode", { syncNormalizeCode(code) }, kotlin)
    fun ownerId(code: String, kotlin: () -> String): String = crypto("ownerId", { syncOwnerId(code) }, kotlin)
    fun encryptPayload(code: String, plain: String, kotlin: () -> String): String = crypto("encrypt", { syncEncryptPayload(code, plain) }, kotlin)
    fun decryptPayload(code: String, payload: String, kotlin: () -> String): String = crypto("decrypt", { syncDecryptPayload(code, payload) }, kotlin)

    private fun fellBack(op: String, t: Throwable) {
        fallbacks.incrementAndGet()
        // a StoreException's words are the core's own (never data); other messages could quote a record, so not those
        val why = if (t is StoreException) t.message else ""
        log("Rust store.$op failed, the Kotlin path answered: ${t.javaClass.simpleName} $why")
    }

    private fun log(msg: String) {
        try { android.util.Log.i(TAG, msg) } catch (_: Throwable) { System.err.println("$TAG: $msg") }
    }
}
