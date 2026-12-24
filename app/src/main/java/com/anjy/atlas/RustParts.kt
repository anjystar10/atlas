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
    /** The switches "Use the New Engine" sets ("on" / "off"; unset means on). */
    private val SWITCHES = listOf("rust_store", "rust_sync", "rust_link", VOICE)
    /** The voice helpers (splitting a reply, what was heard, the finish): [RustVoice]. */
    private const val VOICE = "rust_voice"
    /** The calls to the AI services: [RustBrain]. Its own switch, off until he turns it on; the main one off keeps it off. */
    private const val BRAIN = "rust_brain"
    private val decided = ConcurrentHashMap<String, Boolean>()

    private fun saved(ctx: Context, name: String): Boolean = try {
        val p = ctx.getSharedPreferences(Secrets.PLAIN_FILE, Context.MODE_PRIVATE)
        when (name) {
            BRAIN -> p.getString(BRAIN, null) == "on" && p.getString("rust_store", null) != "off"
            // someone who went back to the old code before the voice had a switch meant the voice too
            VOICE -> (p.getString(VOICE, null) ?: p.getString("rust_store", null)) != "off"
            else -> p.getString(name, null) != "off"
        }
    } catch (_: Exception) { name != BRAIN }

    /** Hands the voice and the brain their switches (AtlasApp, first thing in every process: Hey Atlas has its own). */
    fun apply(ctx: Context) { RustVoice.allowed = on(ctx, VOICE); RustBrain.allowed = on(ctx, BRAIN) }

    /** The brain's switch in Me: what the next start will use. */
    fun brainWanted(ctx: Context): Boolean = saved(ctx, BRAIN)
    fun setBrainWanted(ctx: Context, on: Boolean) =
        ctx.getSharedPreferences(Secrets.PLAIN_FILE, Context.MODE_PRIVATE).edit().putString(BRAIN, if (on) "on" else "off").apply()

    /**
     * Inside the real app. A unit test runs in a plain Java process, where the Rust engine has its own way to the internet that no
     * stand-in for Java's covers: there it stays off unless the test names its own address or folder ([forTests]).
     */
    fun inApp(ctx: Context): Boolean = forTests || ctx.applicationContext is AtlasApp
    @Volatile internal var forTests = false

    /** Whether the part behind [name] uses Rust in this process: the switch as it was when first asked. */
    fun on(ctx: Context, name: String): Boolean = decided.getOrPut(name) { saved(ctx, name) }

    /** The switch in Me: what the next start will use. */
    fun wanted(ctx: Context): Boolean = SWITCHES.all { saved(ctx, it) }

    /**
     * Sets it. Returns null, or why it stays as it was: the old code starts from atlas-state.json, so when that file
     * can't be brought up to date, switching back would start it from older data, and the next sync would take the records
     * missing there for deleted (R19-R4).
     */
    fun setWanted(ctx: Context, on: Boolean): String? {
        if (!on) try { Store.settle(ctx) } catch (_: Exception) {
            return "The new engine stays on: Atlas couldn't save your data where the old code reads it. Free up some space on your phone, then try again."
        }
        val e = ctx.getSharedPreferences(Secrets.PLAIN_FILE, Context.MODE_PRIVATE).edit()
        SWITCHES.forEach { e.putString(it, if (on) "on" else "off") }
        e.apply()
        return null
    }
    /** The switch was changed since Atlas started. */
    fun restartNeeded(ctx: Context): Boolean = (SWITCHES + BRAIN).any { on(ctx, it) != saved(ctx, it) }

    @Volatile private var kept: FallbackCounts? = null
    /** The kept counts, or null where there is no app yet (JVM tests). */
    private fun counts(): FallbackCounts? = kept
    /** Opens the kept counts (AtlasApp, at start), so the day counting began is the first start with this version. */
    fun init(ctx: Context) {
        if (kept != null) return
        val file = ctx.applicationContext.getSharedPreferences("rust_counts", Context.MODE_PRIVATE)
        kept = FallbackCounts({ file.getString(it, null) }, { m -> file.edit().apply { m.forEach { (k, v) -> putString(k, v) } }.apply() }, System::currentTimeMillis).also { it.started(wanted(ctx)); it.startedPart("brain", on(ctx, BRAIN)) }
    }
    /** For tests: a new start of Atlas. */
    internal fun restartForTests() { kept = null; decided.clear(); missing.clear() }

    private val missing = ConcurrentHashMap.newKeySet<String>()
    /** The core didn't load, so the old code does [part]'s work until Atlas starts again: counted once per start. */
    fun notLoaded(part: String) { if (missing.add(part)) fellBack(part) }
    /** The old code stepped in for [part] ("store", "sync", "link", "rules", "voice", "brain"). */
    fun fellBack(part: String) { try { counts()?.add(part) } catch (_: Throwable) {} }

    /** One plain line per part, and since when they count. */
    fun lines(ctx: Context): List<String> {
        init(ctx)
        val c = counts()
        fun of(part: String, name: String, rust: Boolean) =
            if (rust && RustCore.failure != null) "$name: old code since Atlas started (the new engine didn't load)."
            else line(name, rust, c?.count(part) ?: 0, c?.last(part)?.let { FallbackCounts.day(it) })
        return listOfNotNull(
            of("rules", "Shared rules", !RustCore.forceKotlin),
            RustStore.problem(ctx) ?: of("store", "Storage", RustStore.storeOn(ctx)),
            of("sync", "Sync", !RustSync.forceKotlin && on(ctx, "rust_sync")),
            of("link", "Device Link", !Link.forceKotlin && on(ctx, "rust_link")),
            // the wake word runs in its own process, which keeps no counts (AtlasApp)
            (on(ctx, VOICE) && !RustVoice.forceKotlin).let { rust -> of("voice", "Voice", rust) + if (rust) " Hey Atlas listens separately, and what happens there isn't counted." else "" },
            of("brain", "Thinking", on(ctx, BRAIN) && !RustBrain.forceKotlin) + (c?.startedPart("brain", on(ctx, BRAIN))?.let { " Counting since ${FallbackCounts.day(it)}." } ?: ""),
            if (on(ctx, BRAIN)) RustBrain.status() + "." else null,
            RustTrade.status(ctx) + ".",
            // while the switch is off nothing is counted; the day starts again with the first start after it's back on
            c?.takeIf { SWITCHES.all { s -> on(ctx, s) } }?.let { "Counting since ${FallbackCounts.day(it.since())}." },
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
