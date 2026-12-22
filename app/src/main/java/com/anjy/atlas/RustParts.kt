package com.anjy.atlas

import android.content.Context
import java.util.concurrent.ConcurrentHashMap

/**
 * The parts of Atlas that run in the Rust core with their old Kotlin code still behind them, for Me → About: what each
 * one runs on, how often the old code stepped in, and one switch back to the old code.
 *
 * A switch is read once per process and kept: a part that changed over while running could read on from the wrong place
 * (P2-R16). So the switch in Me takes effect the next time Atlas starts. Nothing is lost either way: both use the same
 * files on the phone and the same cloud records.
 */
object RustParts {
    /** The switches this screen sets ("on" / "off"; unset means on). */
    private val SWITCHES = listOf("rust_store", "rust_sync", "rust_link")
    private val decided = ConcurrentHashMap<String, Boolean>()

    private fun saved(ctx: Context, name: String): Boolean = try {
        ctx.getSharedPreferences(Secrets.PLAIN_FILE, Context.MODE_PRIVATE).getString(name, null) != "off"
    } catch (_: Exception) { true }

    /** Whether the part behind [name] uses Rust in this process: the switch as it was when first asked. */
    fun on(ctx: Context, name: String): Boolean = decided.getOrPut(name) { saved(ctx, name) }

    /** The switch in Me: what the next start will use. */
    fun wanted(ctx: Context): Boolean = SWITCHES.all { saved(ctx, it) }
    fun setWanted(ctx: Context, on: Boolean) {
        val e = ctx.getSharedPreferences(Secrets.PLAIN_FILE, Context.MODE_PRIVATE).edit()
        SWITCHES.forEach { e.putString(it, if (on) "on" else "off") }
        e.apply()
        RustStore.flush(ctx)          // the file the old code will read is current
    }
    /** The switch was changed since Atlas started. */
    fun restartNeeded(ctx: Context): Boolean = SWITCHES.any { on(ctx, it) != saved(ctx, it) }

    @Volatile private var kept: FallbackCounts? = null
    /** The kept counts, or null where there is no app yet (JVM tests). */
    private fun counts(): FallbackCounts? = kept
    /** Opens the kept counts (AtlasApp, at start), so the day counting began is the first start with this version. */
    fun init(ctx: Context) {
        if (kept != null) return
        val file = ctx.applicationContext.getSharedPreferences("rust_counts", Context.MODE_PRIVATE)
        kept = FallbackCounts({ file.getString(it, null) }, { m -> file.edit().apply { m.forEach { (k, v) -> putString(k, v) } }.apply() }, System::currentTimeMillis).also { it.since() }
    }
    /** The old code stepped in for [part] ("store", "sync", "link", "rules"). */
    fun fellBack(part: String) { try { counts()?.add(part) } catch (_: Throwable) {} }

    /** One plain line per part, and since when they count. A later part (the brain) adds its own here. */
    fun lines(ctx: Context): List<String> {
        init(ctx)
        val c = counts()
        fun of(part: String, name: String, rust: Boolean) = line(name, rust, c?.count(part) ?: 0, c?.last(part)?.let { FallbackCounts.day(it) })
        return listOfNotNull(
            if (RustCore.failure != null) "Shared rules: old code since Atlas started (the new engine didn't load)." else of("rules", "Shared rules", !RustCore.forceKotlin),
            RustStore.problem(ctx) ?: of("store", "Storage", RustStore.storeOn(ctx)),
            of("sync", "Sync", !RustSync.forceKotlin && on(ctx, "rust_sync")),
            of("link", "Device Link", !Link.forceKotlin && on(ctx, "rust_link")),
            RustTrade.status(ctx) + ".",
            c?.let { "Counting since ${FallbackCounts.day(it.since())}." },
        )
    }

    /** "Sync: new engine. The old code hasn't had to step in." */
    internal fun line(part: String, rust: Boolean, fallbacks: Int, last: String? = null): String {
        val stepped = "The old code stepped in ${if (fallbacks == 1) "once" else "$fallbacks times"}${last?.let { if (fallbacks == 1) ", on $it" else ", last on $it" } ?: ""}."
        return when {
            !rust -> "$part: old code."
            fallbacks == 0 -> "$part: new engine. The old code hasn't had to step in."
            else -> "$part: new engine. $stepped"
        }
    }
}
