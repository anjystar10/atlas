package com.anjy.atlas

import android.content.Context
import com.anjy.atlas.rust.StoreException
import com.anjy.atlas.rust.SyncApplied
import com.anjy.atlas.rust.SyncChange
import com.anjy.atlas.rust.SyncConfig
import com.anjy.atlas.rust.SyncGone
import com.anjy.atlas.rust.SyncHost
import com.anjy.atlas.rust.SyncOutcome
import com.anjy.atlas.rust.SyncRecord
import com.anjy.atlas.rust.SyncSnapshot
import com.anjy.atlas.rust.syncRunOnce
import org.json.JSONObject
import java.util.concurrent.atomic.AtomicInteger

/**
 * One sync run by the Rust core (rewrite phase 2, `rust/crates/atlas-sync/src/engine.rs`): the same steps, rules and
 * `sync-state.json` as [Sync.runOnce]'s Kotlin body, which stays as the fallback for one release.
 *
 * What stays here, because only the phone has it: the records (read from [Store], the chat and every registered kind,
 * exactly as the Kotlin body reads them) and applying what came in (through [Sync.apply], the same code). The core
 * decides what is new, what wins and what goes up; it talks to the cloud over its HTTPS client.
 *
 * [runOnce] returns null when the Rust path is off or the core couldn't run the sync at all (counted in [fallbacks]);
 * then [Sync] runs its Kotlin body, which reads and writes the same state file, so nothing is lost or sent twice.
 * A cloud that refuses, or doesn't answer what was sent, is not a fallback: it is the sync's answer, with the same words.
 * When the core couldn't connect at all, nothing was sent, and the Kotlin body tries at once from the same state file.
 */
object RustSync {
    private const val TAG = "AtlasCore"
    @Volatile var forceKotlin = false
    /** For tests: the stand-in cloud's address. */
    @Volatile internal var testBase: String? = null
    /** Times the Kotlin body synced because the core couldn't. */
    val fallbacks = AtomicInteger()
    private fun countFallback() { fallbacks.incrementAndGet(); RustParts.fellBack("sync") }

    /** What follows a sync the core couldn't connect for (P2-R15): see [SyncHandover]. */
    private val handover = SyncHandover({ countFallback() }) { android.os.SystemClock.elapsedRealtime() }

    /** The phone's side of a sync, for the core. */
    internal class Host(val ctx: Context) : SyncHost {
        private val began = Sync.begin()
        override fun place(): String = Sync.place(ctx).toString()
        override fun older(): List<String> = try { Sync.olderToo(ctx).toList() } catch (e: Exception) { throw StoreException.Failed("the records couldn't be read") }
        override fun savePlace(text: String) {
            try { Sync.saveAll(ctx, began) { text } } catch (e: Exception) { throw StoreException.Failed(e.message ?: e.javaClass.simpleName) }
            // something was lost here since this sync began: what's missing wasn't deleted, so its place wasn't saved
            if (Sync.begin() != began) throw StoreException.Failed("something here was damaged and set aside; Atlas syncs again from the start")
        }

        override fun records(): SyncSnapshot {
            val (recs, skip) = try { Sync.records(ctx, null) } catch (e: Exception) { throw StoreException.Failed("the records couldn't be read") }
            // everything in that list is on the disk now, and what he deleted before it is noted: the core asks for that next ([gone])
            try { Sync.onDisk { Sync.saveData(ctx) } } catch (e: Exception) { throw StoreException.Failed(e.message ?: e.javaClass.simpleName) }
            return SyncSnapshot(recs.map { SyncRecord(it.kind, it.id, it.json.toString()) }, skip.toList())
        }

        override fun apply(changes: List<SyncChange>): SyncApplied {
            Sync.keptMine.clear()
            val failed = try {
                Sync.onDisk { Sync.apply(ctx, changes.map { Triple(it.kind, it.id, it.json?.let { j -> JSONObject(j) }) }) }
            } catch (e: Exception) {
                // the chat was busy (as the Kotlin body: stop here, the records are pulled again next time)
                throw StoreException.Failed(e.message ?: e.javaClass.simpleName)
            }
            val kept = synchronized(Sync.keptMine) { Sync.keptMine.toList().also { Sync.keptMine.clear() } }
            return SyncApplied(failed.toList(), kept)
        }

        override fun gone(): List<SyncGone> = Sync.readGone(ctx).map { (k, at) -> SyncGone(k, at) }

        override fun dropGone(keys: List<String>) = Sync.dropGone(ctx, keys)
    }

    /** The Kotlin body ran after [runOnce] returned null; [reached]: it got through to the cloud. */
    fun kotlinRan(reached: Boolean) {
        if (handover.kotlinEnded(reached)) try { android.util.Log.i(TAG, "Rust couldn't connect but the Kotlin sync could: Kotlin syncs for a while") } catch (_: Throwable) {}
    }

    /** One sync in Rust; null: run the Kotlin body instead (off, or the core couldn't run it: counted). */
    fun runOnce(ctx: Context, code: String): SyncOutcome? {
        // never the real cloud from a unit test: only an address the test gave ([RustParts.inApp])
        val base = testBase ?: if (ctx.applicationContext is AtlasApp) Sync.URL_BASE else return null
        if (forceKotlin || !RustParts.on(ctx, "rust_sync")) return null
        if (!RustCore.enabled) { RustParts.notLoaded("sync"); return null }
        if (handover.kotlinsTurn()) return null
        return try {
            val me = Store.read(ctx) { it.deviceId }
            val app = try { ctx.packageManager.getPackageInfo(ctx.packageName, 0).versionName ?: "" } catch (_: Exception) { "" }
            val cfg = SyncConfig(
                baseUrl = base, apiKey = Sync.KEY, me = me,
                platform = "android", name = "${android.os.Build.MANUFACTURER} ${android.os.Build.MODEL}".trim(), app = app,
                registered = Sync.kinds.keys.toList(),
                implicit = Sync.kinds.filterValues { it.absentMeansDeleted }.keys.toList(),
                bootBaseMs = System.currentTimeMillis() - android.os.SystemClock.elapsedRealtime(),
            )
            syncRunOnce(Host(ctx), code, cfg).takeUnless { handover.rustEnded(it.couldNotConnect) }
        } catch (t: Throwable) {
            countFallback()
            try { android.util.Log.i(TAG, "Rust sync couldn't run, the Kotlin sync runs: ${t.javaClass.simpleName}") } catch (_: Throwable) {}
            null
        }
    }
}

/**
 * "Rust can't connect" told apart from "the phone is offline" (P2-R15): the Kotlin sync tries right after, one after the
 * other and never side by side. If it gets through, Rust was the problem: counted, and Kotlin does the syncs for the
 * next half hour (each counted) before Rust is tried again, so a phone where Rust can't connect isn't slowed down by it
 * every time. If Kotlin can't get through either, the phone is offline, and nothing is counted.
 */
internal class SyncHandover(private val count: () -> Unit, private val now: () -> Long) {
    private var trying = false
    private var kotlinUntil = Long.MIN_VALUE

    /** Whether Kotlin has the next sync (it lately got through where Rust didn't). */
    @Synchronized fun kotlinsTurn(): Boolean = (now() < kotlinUntil).also { if (it) count() }
    /** Rust ended; true: it never connected, and the Kotlin body runs now. */
    @Synchronized fun rustEnded(couldNotConnect: Boolean): Boolean { trying = couldNotConnect; return couldNotConnect }
    /** The Kotlin body ended; true: this was a fallback (it got through where Rust hadn't). */
    @Synchronized fun kotlinEnded(reached: Boolean): Boolean {
        val was = trying && reached
        if (was) { count(); kotlinUntil = now() + RETRY_RUST_MS }
        trying = false
        return was
    }
    companion object { const val RETRY_RUST_MS = 30 * 60_000L }
}
