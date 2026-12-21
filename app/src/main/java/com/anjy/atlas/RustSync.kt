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
import java.io.File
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
 * A cloud that is offline or refuses is not a fallback: it is the sync's answer, with the same words.
 */
object RustSync {
    private const val TAG = "AtlasCore"
    /** The default for the sync switch; Settings ("rust_sync" = "on" / "off") overrides it. */
    private const val DEFAULT_ON = true

    @Volatile var forceKotlin = false
    /** Times the Kotlin body synced because the core couldn't. */
    val fallbacks = AtomicInteger()

    private fun switchOn(ctx: Context): Boolean = try {
        when (ctx.getSharedPreferences(Secrets.PLAIN_FILE, Context.MODE_PRIVATE).getString("rust_sync", null)) {
            "on" -> true
            "off" -> false
            else -> DEFAULT_ON
        }
    } catch (_: Exception) { DEFAULT_ON }

    /** The phone's side of a sync, for the core. */
    private class Host(val ctx: Context) : SyncHost {
        override fun records(): SyncSnapshot {
            val (recs, skip) = try { Sync.records(ctx, null) } catch (e: Exception) { throw StoreException.Failed("the records couldn't be read") }
            return SyncSnapshot(recs.map { SyncRecord(it.kind, it.id, it.json.toString()) }, skip.toList())
        }

        override fun apply(changes: List<SyncChange>): SyncApplied {
            Sync.keptMine.clear()
            val failed = try {
                Sync.apply(ctx, changes.map { Triple(it.kind, it.id, it.json?.let { j -> JSONObject(j) }) })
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

    /** One sync in Rust; null: run the Kotlin body instead (off, or the core couldn't run it: counted). */
    fun runOnce(ctx: Context, code: String): SyncOutcome? {
        if (forceKotlin || !switchOn(ctx) || !RustCore.enabled) return null
        return try {
            val me = Store.read(ctx) { it.deviceId }
            val app = try { ctx.packageManager.getPackageInfo(ctx.packageName, 0).versionName ?: "" } catch (_: Exception) { "" }
            val cfg = SyncConfig(
                baseUrl = Sync.URL_BASE, apiKey = Sync.KEY, code = code, me = me,
                statePath = File(ctx.filesDir, "sync-state.json").path,
                platform = "android", name = "${android.os.Build.MANUFACTURER} ${android.os.Build.MODEL}".trim(), app = app,
                registered = Sync.kinds.keys.toList(),
                implicit = Sync.kinds.filterValues { it.absentMeansDeleted }.keys.toList(),
                bootBaseMs = System.currentTimeMillis() - android.os.SystemClock.elapsedRealtime(),
            )
            syncRunOnce(Host(ctx), cfg)
        } catch (t: Throwable) {
            fallbacks.incrementAndGet()
            try { android.util.Log.i(TAG, "Rust sync couldn't run, the Kotlin sync runs: ${t.javaClass.simpleName}") } catch (_: Throwable) {}
            null
        }
    }
}
