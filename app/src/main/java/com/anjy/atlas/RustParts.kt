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

    /** One plain line per part. Later parts add theirs here (RustTrade.status, RustBrain.status). */
    fun lines(ctx: Context): List<String> = listOf(
        RustStore.status(ctx),
        line("Sync", !RustSync.forceKotlin && on(ctx, "rust_sync"), RustSync.fallbacks.get()),
        line("Device Link", !Link.forceKotlin && on(ctx, "rust_link"), Link.rustFallbacks.get()),
    )

    /** "Sync: new engine. The old code never had to step in." */
    internal fun line(part: String, rust: Boolean, fallbacks: Int): String = when {
        !rust -> "$part: old code."
        fallbacks == 0 -> "$part: new engine. The old code hasn't had to step in."
        else -> "$part: new engine. The old code stepped in ${if (fallbacks == 1) "once" else "$fallbacks times"}."
    }
}
