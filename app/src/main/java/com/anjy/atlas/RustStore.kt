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
 * - When Atlas leaves the screen, [flush] writes the mirror at once rather than in two seconds. Before sync notes which
 *   records this phone has, [Store.settle] does (R19-R1).
 * - When the Kotlin path takes over, the core stops mirroring first, so it can't write an older state over Kotlin's.
 * - The sync crypto helpers run in Rust too (byte-for-byte the same, proven by vectors both ways); a wrong code is an
 *   ordinary failure, not a fallback.
 *
 * Kotlin decides nothing here: it hands the state over and takes it back.
 */
object RustStore {
    private const val TAG = "AtlasCore"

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

    /** Whether the store switch is on (Me → About, read once per process: [RustParts]) and not forced off. */
    fun storeOn(ctx: Context): Boolean = !forceKotlin && RustParts.inApp(ctx) && RustParts.on(ctx, "rust_store")

    /** The store for this app's files, opened and attached once per process. */
    private fun store(ctx: Context): AtlasStore? = synchronized(lock) {
        val dir = ctx.filesDir
        handle?.takeIf { openedFor == dir.path }?.let { return it }
        undoHalfMove(ctx)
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
        if (!storeOn(ctx) || movedAside == ctx.filesDir.path) { rustThisProcess = false; return null }
        val doc = try {
            if (!core()) throw IllegalStateException("the core library didn't load")
            val s = store(ctx) ?: throw IllegalStateException("the store didn't open")
            if (attached == null) {
                // a retry: the file may have become readable, or the failure passed
                val a = s.attach(System.currentTimeMillis()); attached = a.action; failure = null
            }
            JSONObject(s.loadState())
        } catch (t: Throwable) { stopMirror(); if (!loadCounted) { loadCounted = true; fellBack("load", t) }; null }
        if (doc != null) loadCounted = false
        rustThisProcess = doc != null
        return doc
    }

    /**
     * Saves the whole state; only changed records are written. False: [Store] writes the file itself, for the rest of
     * the process (its in-memory state is complete, so the file it writes is too, and the store imports it at the next
     * start because someone else wrote it).
     */
    fun saveState(ctx: Context, state: JSONObject): Boolean {
        if (rustThisProcess != true || forceKotlin) return false
        return try {
            val s = store(ctx) ?: throw IllegalStateException("the store didn't open")
            s.saveState(state.toString())
            true
        } catch (t: Throwable) { rustThisProcess = false; stopMirror(); fellBack("save", t); false }
    }

    /** The Kotlin path for the rest of this process (the state came from the file after all), counted. */
    fun useKotlinThisProcess(why: String) {
        rustThisProcess = false; failure = why; stopMirror()
        fellBack("load", IllegalStateException(why))
    }

    /** A load that keeps failing (the file can't be read, and every use tries again) is one fallback, not hundreds. */
    @Volatile private var loadCounted = false
    /**
     * Neither the store nor Kotlin could use the file, so nothing is decided for this process: the next load asks the
     * store first again. It may hold edits the file never got.
     */
    fun tryAgain() { stopMirror(); rustThisProcess = null }

    // ---------------------------------------------------------------- the database itself (R19-S1)

    private const val DB = "atlas.db"
    /** SQLite's own files beside the database. The newest edits can be in the first, so it goes with its database or not at all. */
    private val SIDES = listOf("-wal", "-shm", "-journal")
    /** The folder whose database was set aside in this process: Kotlin goes on there, and the next start makes a new one. */
    @Volatile private var movedAside: String? = null

    /** Whether there is a database here, or a part of one, that may hold what he saved. Says nothing about whether it opens. */
    fun databaseThere(ctx: Context): Boolean { val dir = ctx.filesDir; return File(dir, DB).length() > 0 || File(dir, "$DB-wal").length() > 0 || File(dir, "$DB-journal").length() > 0 }

    /**
     * Moves the database to unopened/atlas.db.<[t]>, with its side files; nothing is deleted. The side files go first and the
     * database last, so a move that was cut short shows: [undoHalfMove] puts them back before anything opens the database.
     * Throws when it can't be moved: then it's all where it was.
     */
    fun setAside(ctx: Context, t: Long) = synchronized(lock) {
        stopMirror(); movedAside = ctx.filesDir.path; rustThisProcess = false
        // closed first: SQLite removes "atlas.db-wal" by name when a database is closed, whichever file has that name then
        try { handle?.destroy() } finally { handle = null; openedFor = null }
        undoHalfMove(ctx)
        val dir = File(ctx.filesDir, SealedFile.PARKED_DIR).apply { mkdirs() }
        // side files with no database: named so that they are never put beside another one
        val whole = File(ctx.filesDir, DB).exists()
        for (side in SIDES + "") {
            val f = File(ctx.filesDir, DB + side)
            if (f.exists() && !f.renameTo(File(dir, if (whole) "$DB.$t$side" else "$DB.$t.alone$side"))) {
                undoHalfMove(ctx); throw java.io.IOException("the database couldn't be moved aside")
            }
        }
    }

    /** Side files in unopened/ whose database never followed go back beside it. Throws when they can't: it must not be opened without them. */
    private fun undoHalfMove(ctx: Context) {
        val dir = File(ctx.filesDir, SealedFile.PARKED_DIR)
        for (name in dir.list() ?: return) {
            val m = Regex("(atlas\\.db\\.\\d+)(-wal|-shm|-journal)").matchEntire(name) ?: continue
            if (File(dir, m.groupValues[1]).exists() || !File(ctx.filesDir, DB).exists()) continue
            if (!File(dir, name).renameTo(File(ctx.filesDir, DB + m.groupValues[2]))) throw java.io.IOException("$DB${m.groupValues[2]} couldn't be put back")
        }
    }

    /** Kotlin writes atlas-state.json itself from here on: when this returns, no mirror is on its way over it (R19-R2). */
    private fun stopMirror() { attached = null; try { handle?.stopMirror() } catch (t: Throwable) { log("the mirror couldn't be stopped: ${t.javaClass.simpleName}") } }

    /**
     * Brings atlas-state.json up to date with the store, now. True: it is (or Kotlin writes it itself in this process).
     * False: the store took in a file someone else had written instead. Throws when it can't be written.
     */
    internal fun mirror(ctx: Context): Boolean {
        if (rustThisProcess != true) return true
        val s = store(ctx) ?: throw IllegalStateException("the store didn't open")
        val did = s.flushMirror()
        return did == "clean" || did.startsWith("written:")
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

    /** For Me → About: this process uses the old code although the store is on, and why; null when all is well. */
    fun problem(ctx: Context): String? =
        if (storeOn(ctx) && rustThisProcess == false) "Storage: old code since Atlas started (${failure ?: "the new engine couldn't load your data"})." else null

    /** For tests: forget the open store (the next call opens it again). */
    internal fun closeForTests() = synchronized(lock) { try { handle?.destroy() } catch (_: Throwable) {}; movedAside = null; handle = null; openedFor = null; attached = null; failure = null; rustThisProcess = null; loadCounted = false }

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
        fallbacks.incrementAndGet(); RustParts.fellBack("store")
        // a StoreException's words are the core's own (never data); other messages could quote a record, so not those
        val why = if (t is StoreException) t.message else ""
        log("Rust store.$op failed, the Kotlin path answered: ${t.javaClass.simpleName} $why")
    }

    private fun log(msg: String) {
        try { android.util.Log.i(TAG, msg) } catch (_: Throwable) { System.err.println("$TAG: $msg") }
    }
}
