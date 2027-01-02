package com.anjy.atlas

import org.json.JSONArray
import org.json.JSONObject
import java.util.concurrent.atomic.AtomicInteger

/**
 * The Rust core (rust/, docs/rewrite/ARCHITECTURE.md): one implementation of every rule the phone and the PC share,
 * proven against the PC's JavaScript. The rule objects (Crew, AutonomyRules, TradeRules, TriggerRules, …) call it
 * through here and keep their Kotlin code one release longer as the fallback: if libatlas_ffi.so can't load, or a call
 * fails, the Kotlin copy answers and the fallback is counted and logged. Phase 8 deletes the Kotlin copies once no
 * fallback has been used for two weeks.
 *
 * Calls are synchronous and take microseconds; the library loads on the first call (AtlasApp warms it up off the main
 * thread at start, and records how long that took).
 */
object RustCore {
    @Volatile private var loaded: Boolean? = null
    /** Milliseconds the first call took (loading the library included); -1 before it. */
    @Volatile var firstCallMs: Double = -1.0; private set
    /** Why the core couldn't load, if it couldn't. */
    @Volatile var failure: String? = null; private set
    /** Times a rule answered from Kotlin because the core couldn't. */
    val fallbacks = AtomicInteger()
    /** A switch back to the Kotlin rules (tests, and a rollback if a Rust rule is ever wrong). */
    @Volatile var forceKotlin = false

    /**
     * Whether rules answer from Rust now. Loading takes a moment (142-328 ms on the CI emulator, JNA included), so
     * the main thread never waits for it: until the core is loaded, a call there gets the Kotlin copy (the same
     * answer) and the load carries on in the background.
     */
    val enabled: Boolean get() = !forceKotlin && (loaded ?: if (onMainThread()) { loadInBackground(); false } else load())

    private fun onMainThread(): Boolean = try { android.os.Looper.getMainLooper()?.thread === Thread.currentThread() } catch (_: Throwable) { false }
    private val loading = java.util.concurrent.atomic.AtomicBoolean()
    private fun loadInBackground() {
        if (loading.compareAndSet(false, true)) Thread({ load() }, "atlas-core-load").apply { isDaemon = true }.start()
    }

    @Synchronized private fun load(): Boolean {
        loaded?.let { return it }
        val t0 = System.nanoTime()
        val ok = try { com.anjy.atlas.rust.coreVersion().isNotEmpty() } catch (t: Throwable) { failure = t.toString(); false }
        firstCallMs = (System.nanoTime() - t0) / 1e6
        loaded = ok
        if (!ok) RustParts.notLoaded("rules")
        val zones = if (ok) try { com.anjy.atlas.rust.rulesCall("when.zoneRules", "{}") } catch (t: Throwable) { t.toString() } else ""
        log(if (ok) "Rust core ${version()} ready; first call took ${"%.2f".format(firstCallMs)} ms; time zones from $zones" else "Rust core unavailable, the Kotlin rules answer: $failure")
        return ok
    }

    /** Loads the core now (AtlasApp calls this on a background thread at start). */
    fun warmUp() { loading.set(true); enabled }

    fun version(): String = try { com.anjy.atlas.rust.coreVersion() } catch (_: Throwable) { "" }

    /** One line for bug reports and "about Atlas". */
    fun status(): String = when {
        forceKotlin -> "Rust core off (Kotlin rules)"
        loaded == true -> "Rust core ${version()} (first call ${"%.1f".format(firstCallMs)} ms, ${fallbacks.get()} fallbacks${differed.get().let { if (it > 0) ", $it differed" else "" }})"
        loaded == false -> "Rust core unavailable: $failure"
        else -> "Rust core not loaded yet"
    }

    /** For tests only: a pretended Rust, which answers in place of the real one (null: Kotlin answers). */
    @Volatile internal var pretend: ((String, JSONObject) -> String?)? = null

    /** Times both copies were asked, or Rust's yes was looked at again, and it didn't fit: the stricter answer was used. */
    val differed = AtomicInteger()
    /** [what]: where they differ, never what is in it. */
    fun differs(rule: String, what: String) { differed.incrementAndGet(); RustParts.fellBack("rules"); log("Rust rule $rule: $what; the stricter answer holds") }

    /** Runs [rule] in Rust with [args]; null when the core is off or the call failed (then the caller uses Kotlin). */
    fun call(rule: String, args: JSONObject): String? {
        pretend?.let { return it(rule, args) }
        if (!enabled) return null
        return try { com.anjy.atlas.rust.rulesCall(rule, args.toString()) } catch (t: Throwable) { fellBack(rule, t); null }
    }

    /** [rule] in Rust, its JSON answer read by [read]; [kotlin] answers when the core can't. */
    inline fun <T> rule(rule: String, args: JSONObject, read: (String) -> T, kotlin: () -> T): T {
        val out = call(rule, args) ?: return kotlin()
        return try { read(out) } catch (t: Throwable) { fellBack(rule, t); kotlin() }
    }

    /** For what has no Kotlin copy: Rust alone answers, and when it can't, [no] does, which never allows anything ([YesRules]). */
    inline fun <T> only(rule: String, args: JSONObject, read: (String) -> T, no: () -> T): T = rule(rule, args, read, no)

    /** The same for the typed exports. */
    inline fun <T> typed(rule: String, rust: () -> T, kotlin: () -> T): T {
        if (!enabled) return kotlin()
        return try { rust() } catch (t: Throwable) { fellBack(rule, t); kotlin() }
    }

    /** [part]: which of [RustParts]' lines counts it. */
    fun fellBack(rule: String, t: Throwable, part: String = "rules") {
        fallbacks.incrementAndGet(); RustParts.fellBack(part)
        log("Rust rule $rule failed, the Kotlin rule answered: $t")
    }

    private fun log(msg: String) {
        try { android.util.Log.i("AtlasCore", msg) } catch (_: Throwable) { System.err.println("AtlasCore: $msg") }
    }

    // ---------------------------------------------------------------- small JSON helpers for the rule objects

    /** Arguments for a rule. Lists and maps must be passed as JSONArray / JSONObject (Android's org.json doesn't wrap
     *  them); a NaN or infinite number goes as "NaN" / "Infinity", which the core's Number() reads back the same. */
    fun args(vararg kv: Pair<String, Any?>): JSONObject = JSONObject().also { o ->
        for ((k, v) in kv) o.put(k, when {
            v == null -> JSONObject.NULL
            v is Double && !v.isFinite() -> v.toString()
            v is Float && !v.isFinite() -> v.toString()
            else -> v
        })
    }
    fun strings(a: JSONArray?): List<String> = if (a == null) emptyList() else List(a.length()) { a.optString(it) }
    fun jsonList(list: List<String>): JSONArray = JSONArray().also { a -> list.forEach { a.put(it) } }
    /** A JSON value from the core: null for JSON null, else the string, number, boolean, object or array. */
    fun value(text: String): Any? = JSONArray("[$text]").opt(0)?.takeIf { it != JSONObject.NULL }
    fun str(text: String): String? = value(text) as? String
    fun bool(text: String): Boolean = value(text) as Boolean
    fun obj(text: String): JSONObject? = value(text) as? JSONObject
}
