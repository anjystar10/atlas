package com.anjy.atlas

import android.content.Context
import android.content.SharedPreferences
import com.anjy.atlas.rust.BrainCallRequest
import com.anjy.atlas.rust.BrainException
import com.anjy.atlas.rust.BrainTurn
import com.anjy.atlas.rust.BrainWords
import com.anjy.atlas.rust.brainAnthropicTools
import com.anjy.atlas.rust.brainCallTurn
import com.anjy.atlas.rust.brainCause
import com.anjy.atlas.rust.brainClassifyToolAccess
import com.anjy.atlas.rust.brainDailyResetMs
import com.anjy.atlas.rust.brainGeminiEndpoint
import com.anjy.atlas.rust.brainGeminiExplain
import com.anjy.atlas.rust.brainGeminiParse
import com.anjy.atlas.rust.brainGeminiRequest
import com.anjy.atlas.rust.brainGeminiTrimScreens
import com.anjy.atlas.rust.brainGuessProvider
import com.anjy.atlas.rust.brainKeyProblem
import com.anjy.atlas.rust.brainKeyTarget
import com.anjy.atlas.rust.brainOpenaiBodyError
import com.anjy.atlas.rust.brainOpenaiTools
import com.anjy.atlas.rust.brainProviderExplain
import com.anjy.atlas.rust.brainRetryHint
import com.anjy.atlas.rust.brainScrubKeys
import com.anjy.atlas.rust.brainTrimToolScreens
import com.anjy.atlas.rust.brainWaitFor
import com.anjy.atlas.rust.brainWriteTurn
import org.json.JSONArray
import org.json.JSONObject
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicInteger

/**
 * Bridge from Kotlin (`KeyRouter`, `Gemini`, `Providers`) to the Rust `atlas-brain` crate through UniFFI.
 *
 * Keeps a persisted per-provider (and global) switch back to Kotlin for one release (`setUseKotlin` /
 * `setForceKotlin` + `syncFromStore`), and counts Rust entries, explicit switches, and unexpected fallbacks
 * globally and per provider (never logging a key).
 *
 * Post-send errors (`BrainException.CallFailed`, `BrainException.Panicked`, decode errors) NEVER fall back to
 * Kotlin HTTP, preventing double-sends (`P3-R15`). Only pre-send `BrainException.NotSent` falls back: a bad request
 * record, or no connection at all (`P3-R19`: a certificate Rust refuses, a Wi-Fi that needs the phone's proxy).
 * Kotlin then tries at once, and it counts as a fallback only when Kotlin gets an answer: with no internet both fail,
 * and nothing was wrong with Rust.
 */
object RustBrain {
    const val PREF_ALL = "brain_kotlin_all"
    private const val PREF_PREFIX = "brain_kotlin_"
    fun prefProvider(providerId: String): String = "$PREF_PREFIX$providerId"

    private fun plainPrefs(ctx: Context): SharedPreferences =
        ctx.getSharedPreferences(Secrets.PLAIN_FILE, Context.MODE_PRIVATE)

    private val kotlinProviders = ConcurrentHashMap.newKeySet<String>()
    @Volatile private var syncedFromStore = false

    /**
     * The brain's own switch in Me → About, as it was when this process started ([RustParts.apply]). Off until he turns it
     * on: then every call here goes to Kotlin, whatever the per-service switches below say.
     */
    @Volatile var allowed = false

    /** Global switch back to the Kotlin brain path (persisted via `brain_kotlin_all`). */
    @Volatile var forceKotlin = false

    /** Total calls that entered Rust brain functions (used by P3-R4 tests to prove switched providers enter 0 times). */
    val rustEntries = AtomicInteger()

    /** Rust entries grouped by provider ID. */
    val rustEntriesByProvider = ConcurrentHashMap<String, AtomicInteger>()

    /** Unexpected fallbacks from Rust to Kotlin across all brain calls. */
    val fallbacks = AtomicInteger()

    /** Unexpected fallbacks grouped by provider ID. */
    val fallbacksByProvider = ConcurrentHashMap<String, AtomicInteger>()

    /** Explicit per-provider Kotlin switch uses (separate from error fallbacks so Health distinguishes them). */
    val switchedByProvider = ConcurrentHashMap<String, AtomicInteger>()

    /**
     * Loads persisted `brain_kotlin_all` and every `brain_kotlin_<id>` flag from [prefs] once (or when [force] is
     * true). Scanning all preference keys guarantees custom user services (`c_...`) keep their flag even if this
     * runs before `Providers.load(ctx)` (`P3-R18`).
     */
    @Synchronized internal fun syncFromPrefs(prefs: SharedPreferences, force: Boolean = false) {
        if (syncedFromStore && !force) return
        forceKotlin = prefs.getBoolean(PREF_ALL, false)
        kotlinProviders.clear()
        for ((key, value) in prefs.all) {
            if (key.startsWith(PREF_PREFIX) && key != PREF_ALL && value == true) {
                val id = key.removePrefix(PREF_PREFIX)
                if (id.isNotEmpty()) kotlinProviders.add(id)
            }
        }
        syncedFromStore = true
    }

    /** Loads persisted `brain_kotlin_all` and `brain_kotlin_<id>` flags from [Store] once (or when [force] is true). */
    @Synchronized fun syncFromStore(ctx: Context, force: Boolean = false) {
        if (syncedFromStore && !force) return
        try {
            try { Providers.load(ctx) } catch (_: Throwable) {}
            syncFromPrefs(plainPrefs(ctx), force)
        } catch (_: Throwable) {
            // Tests without Android SharedPreferences ignore Store loading.
        }
    }

    internal fun setUseKotlin(providerId: String, useKotlin: Boolean, prefs: SharedPreferences) {
        if (useKotlin) kotlinProviders.add(providerId) else kotlinProviders.remove(providerId)
        prefs.edit().putBoolean(prefProvider(providerId), useKotlin).apply()
        syncedFromStore = true
    }

    /** Switches [providerId] back to Kotlin (`true`) or Rust (`false`), persisting to [Store] when [ctx] is given. */
    fun setUseKotlin(providerId: String, useKotlin: Boolean, ctx: Context? = null) {
        if (ctx != null) {
            setUseKotlin(providerId, useKotlin, plainPrefs(ctx))
        } else {
            if (useKotlin) kotlinProviders.add(providerId) else kotlinProviders.remove(providerId)
        }
    }

    internal fun setForceKotlin(useKotlin: Boolean, prefs: SharedPreferences) {
        forceKotlin = useKotlin
        prefs.edit().putBoolean(PREF_ALL, useKotlin).apply()
        syncedFromStore = true
    }

    /** Switches all providers back to Kotlin (`true`) or Rust (`false`), persisting to [Store] when [ctx] is given. */
    fun setForceKotlin(useKotlin: Boolean, ctx: Context? = null) {
        if (ctx != null) {
            setForceKotlin(useKotlin, plainPrefs(ctx))
        } else {
            forceKotlin = useKotlin
        }
    }

    /** List of provider IDs currently forced to Kotlin. */
    fun kotlinProviderIds(): List<String> = kotlinProviders.toList().sorted()

    internal fun clearOverrides(prefs: SharedPreferences) {
        forceKotlin = false
        kotlinProviders.clear()
        val editor = prefs.edit().putBoolean(PREF_ALL, false)
        for (key in prefs.all.keys) {
            if (key.startsWith(PREF_PREFIX) && key != PREF_ALL) {
                editor.remove(key)
            }
        }
        editor.apply()
        syncedFromStore = true
    }

    /** Clears all per-provider Kotlin overrides (for tests and `brain_kotlin=off`). */
    fun clearOverrides(ctx: Context? = null) {
        if (ctx != null) {
            clearOverrides(plainPrefs(ctx))
        } else {
            forceKotlin = false
            kotlinProviders.clear()
            syncedFromStore = false
        }
    }

    /** Resets counters (for tests). */
    fun resetCounters() {
        rustEntries.set(0)
        rustEntriesByProvider.clear()
        fallbacks.set(0)
        fallbacksByProvider.clear()
        switchedByProvider.clear()
        kotlinUntil.clear()
    }

    /** One-line summary for `SelfAware.status()` and bug reports (`P3-R4`). */
    fun status(): String {
        val mode = if (!allowed) "Kotlin (switched off)" else if (forceKotlin) "Kotlin (all forced)" else if (RustCore.enabled) "Rust" else "Kotlin (core off)"
        val pinned = kotlinProviderIds()
        val pinnedStr = if (pinned.isEmpty()) "" else ", kotlin=${pinned.joinToString(",")}"
        val fbBy = fallbacksByProvider.entries.filter { it.value.get() > 0 }.joinToString(",") { "${it.key}:${it.value.get()}" }
        val fbStr = if (fbBy.isEmpty()) "" else " ($fbBy)"
        val swBy = switchedByProvider.entries.filter { it.value.get() > 0 }.joinToString(",") { "${it.key}:${it.value.get()}" }
        val swStr = if (swBy.isEmpty()) "" else ", switched=[$swBy]"
        return "Brain: $mode$pinnedStr, ${rustEntries.get()} rust calls, ${fallbacks.get()} fallbacks$fbStr$swStr"
    }

    /** Whether [providerId] (or brain helpers when null) should execute in Rust. */
    fun useRust(providerId: String? = null): Boolean =
        allowed && !forceKotlin && RustCore.enabled && (providerId == null || !kotlinProviders.contains(providerId))

    private fun recordRustEntry(providerId: String) {
        rustEntries.incrementAndGet()
        rustEntriesByProvider.computeIfAbsent(providerId) { AtomicInteger() }.incrementAndGet()
    }

    fun recordFallback(providerId: String, op: String, t: Throwable? = null) {
        fallbacks.incrementAndGet()
        fallbacksByProvider.computeIfAbsent(providerId) { AtomicInteger() }.incrementAndGet()
        RustCore.fellBack("brain.$providerId.$op", t ?: IllegalStateException("fallback"), "brain")
    }

    /** Counts a call that a per-service switch sent to Kotlin (not one the whole brain's switch did). */
    private fun recordSwitch(providerId: String) {
        if (!allowed || forceKotlin || !RustCore.enabled) return
        switchedByProvider.computeIfAbsent(providerId) { AtomicInteger() }.incrementAndGet()
    }

    fun <T> run(providerId: String, op: String, rust: () -> T, kotlin: () -> T): T {
        if (!useRust(providerId)) {
            recordSwitch(providerId)
            return kotlin()
        }
        recordRustEntry(providerId)
        return try {
            rust()
        } catch (t: Throwable) {
            recordFallback(providerId, op, t)
            kotlin()
        }
    }

    private fun u16(code: Int): UShort = code.coerceIn(0, 65535).toUShort()
    private fun u64(ms: Long): ULong = ms.coerceAtLeast(0L).toULong()
    private fun u32(n: Int): UInt = n.coerceAtLeast(0).toUInt()

    private fun toTurn(t: BrainTurn, service: String): Gemini.Turn {
        val raw = JSONObject(t.rawContentJson)
        val calls = t.calls.map { c ->
            // what neither Rust's reader nor this one can read was cut short: never run with half its words, or none (R35-R8)
            val args = try { JSONObject(c.argsJson) } catch (_: Exception) { throw Providers.cutShort(service) }
            Gemini.Call(c.name, args, c.id)
        }
        return Gemini.Turn(raw, t.text, calls, t.finishReason, t.thoughtInText)
    }

    private fun toFailure(e: BrainException.CallFailed): Gemini.Failure =
        Gemini.Failure(e.msg, offline = e.offline, code = e.code.toInt(), retryAfterMs = e.retryAfterMs.toLong(), body = e.body, empty = e.empty)

    private fun listToJson(list: List<JSONObject>): String =
        JSONArray().apply { list.forEach { put(it) } }.toString()

    private fun jsonToList(text: String): List<JSONObject> {
        val a = JSONArray(text)
        return List(a.length()) { a.getJSONObject(it) }
    }

    // ---------------------------------------------------------------- KeyRouter helpers

    fun retryHint(body: String?, header: String?, providerId: String? = null, kotlin: () -> Long): Long =
        run(providerId ?: "router", "retryHint", { brainRetryHint(body, header).toLong() }, kotlin)

    fun waitFor(code: Int, retryAfterMs: Long, attempt: Int, providerId: String? = null, kotlin: () -> Pair<Long, Boolean>): Pair<Long, Boolean> =
        run(providerId ?: "router", "waitFor", {
            val w = brainWaitFor(u16(code), u64(retryAfterMs), u32(attempt))
            w.ms.toLong() to w.asked
        }, kotlin)

    fun keyProblem(message: String?, providerId: String? = null, kotlin: () -> Boolean): Boolean =
        run(providerId ?: "router", "keyProblem", { brainKeyProblem(message ?: "") }, kotlin)

    fun scrubKeys(text: String, providerId: String? = null, kotlin: () -> String): String =
        run(providerId ?: "router", "scrubKeys", { brainScrubKeys(text) }, kotlin)

    fun cause(code: Int, offline: Boolean, message: String, providerId: String? = null, kotlin: () -> KeyRouter.Cause): KeyRouter.Cause =
        run(providerId ?: "router", "cause", {
            when (brainCause(u16(code), offline, message)) {
                "key" -> KeyRouter.Cause.KEY
                "passing" -> KeyRouter.Cause.PASSING
                else -> KeyRouter.Cause.OTHER
            }
        }, kotlin)

    fun dailyResetMs(body: String?, now: Long, providerId: String? = null, kotlin: () -> Long): Long =
        run(providerId ?: "router", "dailyResetMs", { brainDailyResetMs(body, now).toLong() }, kotlin)

    // ---------------------------------------------------------------- Catalog & tools helpers

    fun guessProvider(key: String, kotlin: () -> String?): String? =
        run("catalog", "guess", { brainGuessProvider(key) }, kotlin)

    fun keyTarget(providers: List<Providers.Provider>, key: String, shownId: String, kotlin: () -> String): String =
        run("catalog", "keyTarget", {
            val json = JSONArray().apply {
                providers.forEach { p -> put(JSONObject().put("id", p.id).put("style", p.style)) }
            }.toString()
            brainKeyTarget(json, key, shownId)
        }, kotlin)

    fun openAiTools(decl: JSONArray, providerId: String? = null, kotlin: () -> JSONArray): JSONArray =
        run(providerId ?: "openai", "tools", { JSONArray(brainOpenaiTools(decl.toString())) }, kotlin)

    fun anthropicTools(decl: JSONArray, providerId: String? = null, kotlin: () -> JSONArray): JSONArray =
        run(providerId ?: "anthropic", "tools", { JSONArray(brainAnthropicTools(decl.toString())) }, kotlin)

    fun trimToolScreens(messages: List<JSONObject>, keep: Int, providerId: String? = null, kotlin: () -> List<JSONObject>): List<JSONObject> =
        run(providerId ?: "providers", "trimToolScreens", { jsonToList(brainTrimToolScreens(listToJson(messages), u32(keep))) }, kotlin)

    fun providerExplain(service: String, code: Int, body: String, providerId: String? = null, kotlin: () -> String): String =
        run(providerId ?: "providers", "explain", { brainProviderExplain(service, u16(code), body) }, kotlin)

    fun openAiBodyError(service: String, body: JSONObject, providerId: String? = null, kotlin: () -> Gemini.Failure?): Gemini.Failure? =
        run(providerId ?: "openai", "bodyError", {
            brainOpenaiBodyError(service, body.toString())?.let { f ->
                Gemini.Failure(f.message, offline = f.offline, code = f.code.toInt(), retryAfterMs = f.retryAfterMs.toLong())
            }
        }, kotlin)

    fun classifyToolAccess(name: String, providerId: String? = null): String =
        run(providerId ?: "tools", "classifyAccess", { brainClassifyToolAccess(name) }, { "write" })

    // ---------------------------------------------------------------- Gemini helpers

    fun geminiEndpoint(overrideUrl: String?, kotlin: () -> String): String =
        run("gemini", "endpoint", { brainGeminiEndpoint(overrideUrl) }, kotlin)

    fun geminiRequest(system: String, contents: List<JSONObject>, tools: JSONArray, model: String, kotlin: () -> JSONObject): JSONObject =
        run("gemini", "request", { JSONObject(brainGeminiRequest(system, listToJson(contents), tools.toString(), model)) }, kotlin)

    fun geminiParse(body: JSONObject, kotlin: () -> Gemini.Turn): Gemini.Turn {
        if (!useRust("gemini")) {
            recordSwitch("gemini")
            return kotlin()
        }
        recordRustEntry("gemini")
        return try {
            toTurn(brainGeminiParse(body.toString()), "Gemini")
        } catch (e: BrainException.CallFailed) {
            throw toFailure(e)
        } catch (t: Throwable) {
            recordFallback("gemini", "parse", t)
            kotlin()
        }
    }

    fun geminiExplain(code: Int, body: String, now: Long, zone: String?, kotlin: () -> String): String =
        run("gemini", "explain", { brainGeminiExplain(u16(code), body, now, zone) }, kotlin)

    fun geminiTrimScreens(contents: List<JSONObject>, keep: Int, kotlin: () -> List<JSONObject>): List<JSONObject> =
        run("gemini", "trimScreens", { jsonToList(brainGeminiTrimScreens(listToJson(contents), u32(keep))) }, kotlin)

    // ---------------------------------------------------------------- Live HTTP turn

    /** After Kotlin got through where Rust couldn't: Kotlin goes first this long, so a wait isn't sat out on every message. Then Rust is tried again, however much was said meanwhile (014-R7). */
    internal const val KOTLIN_FIRST_MS = 10 * 60_000L
    private val kotlinUntil = ConcurrentHashMap<String, Long>()

    /**
     * Kotlin's try at a call Rust sent nothing of (P3-R19). Any answer from the service, a refusal too, shows that Kotlin
     * connected where Rust couldn't: that is the fallback to count. When Kotlin can't connect either, the phone is offline.
     */
    private fun throughKotlin(providerId: String, nowMs: Long, why: Throwable, kotlin: () -> Gemini.Turn): Gemini.Turn {
        fun gotThrough() { kotlinUntil[providerId] = nowMs + KOTLIN_FIRST_MS; recordFallback(providerId, "callTurn.notSent", why) }
        val t = try { kotlin() } catch (f: Gemini.Failure) { if (!f.offline) gotThrough() else kotlinUntil.remove(providerId); throw f }
        gotThrough()
        return t
    }

    internal fun callTurnWith(
        style: String,
        providerId: String,
        serviceName: String,
        apiKey: String,
        model: String,
        baseUrl: String,
        system: String,
        messages: List<JSONObject>,
        tools: JSONArray,
        idleTimeoutMs: Long = 120_000L,
        nowMs: Long = System.currentTimeMillis(),
        zone: String? = null,
        extra: JSONObject? = null,
        thoughtInTextBefore: Boolean? = null,
        callRust: (BrainCallRequest) -> BrainTurn,
        kotlin: () -> Gemini.Turn,
    ): Gemini.Turn {
        if (!useRust(providerId)) {
            if (allowed && !forceKotlin && RustCore.failure != null) RustParts.notLoaded("brain")
            recordSwitch(providerId)
            return kotlin()
        }
        // still the failure that was counted when Rust couldn't connect. If Kotlin can't either now, that was the network: Rust is next again
        if (nowMs < (kotlinUntil[providerId] ?: 0L)) return try { kotlin() } catch (f: Gemini.Failure) { if (f.offline) kotlinUntil.remove(providerId); throw f }
        val req = try {
            BrainCallRequest(
                style = style,
                providerId = providerId,
                serviceName = serviceName,
                apiKey = apiKey,
                model = model,
                baseUrl = baseUrl,
                system = system,
                messagesJson = listToJson(messages),
                toolsJson = tools.toString(),
                idleTimeoutMs = u64(idleTimeoutMs),
                nowMs = nowMs,
                zone = zone,
                extraJson = extra?.toString(),
                thoughtInTextBefore = thoughtInTextBefore,
            )
        } catch (t: Throwable) {
            recordFallback(providerId, "callTurn.encode", t)
            return kotlin()
        }
        recordRustEntry(providerId)
        val rawTurn = try {
            callRust(req)
        } catch (e: BrainException.CallFailed) {
            // Real provider/network failure: propagate directly, never double-send via Kotlin HTTP.
            throw toFailure(e)
        } catch (e: BrainException.NotSent) {
            // nothing left the phone: Kotlin tries at once, and nothing can happen twice
            return throughKotlin(providerId, nowMs, e, kotlin)
        } catch (e: BrainException.Panicked) {
            // Panic may have happened after sending: count as fallback and throw without re-sending (P3-R15).
            recordFallback(providerId, "callTurn.panic", e)
            throw Gemini.Failure(e.msg, offline = false, code = 0, retryAfterMs = 0)
        } catch (e: TellingFailed) { throw e.cause!!
        } catch (t: Throwable) {
            // Unknown throwable crossing FFI: do NOT risk double-sending.
            recordFallback(providerId, "callTurn.ffi", t)
            throw Gemini.Failure("Couldn't reach $serviceName.", offline = false, code = 0, retryAfterMs = 0)
        }
        return try {
            toTurn(rawTurn, serviceName)
        } catch (f: Gemini.Failure) { throw f
        } catch (t: Throwable) {
            // Decode failed AFTER the request succeeded: count fallback, do NOT re-send (P3-R15).
            recordFallback(providerId, "callTurn.decode", t)
            throw Gemini.Failure("$serviceName sent back something unreadable.", offline = false, code = 0, retryAfterMs = 0)
        }
    }

    /** What was told the words broke, and not by a stop: that is passed on as it is, like on the Kotlin way. */
    private class TellingFailed(why: Throwable) : Exception(why)

    /**
     * The words of an answer on their way from Rust ([brainWriteTurn]) to [onText], which gets all of them so far each time, as from
     * [Sse]. Called on the thread that asked. When [onText] throws (he pressed Stop, [Writing.more]), the connection ends.
     */
    private class Hearing(private val onText: (String) -> Unit, private val onThinking: (() -> Unit)?) : BrainWords {
        private val soFar = StringBuilder()
        var broke: Throwable? = null; private set
        override fun words(text: String, instead: Boolean): Boolean = try {
            if (instead) soFar.setLength(0)
            soFar.append(text); onText(soFar.toString()); true
        } catch (t: Throwable) { broke = t; false }
        override fun thinking() { try { onThinking?.invoke() } catch (t: Throwable) { if (broke == null) broke = t } }
    }

    private fun write(req: BrainCallRequest, onText: (String) -> Unit, onThinking: (() -> Unit)?): BrainTurn {
        val h = Hearing(onText, onThinking)
        val t = try { brainWriteTurn(req, h) } catch (e: BrainException) { h.broke?.let { if (it !is java.io.IOException) throw TellingFailed(it) }; throw e }
        h.broke?.let { throw TellingFailed(it) }
        return t
    }

    /**
     * One round with a service. With [onText] its words are told as they're written, so the first sentence can be spoken early. [extra]: fields
     * for an OpenAI-style service (asking for no thinking); [thoughtInTextBefore]: how this model's thinking came the last time ([Thinking.Form]).
     */
    fun callTurn(
        style: String,
        providerId: String,
        serviceName: String,
        apiKey: String,
        model: String,
        baseUrl: String,
        system: String,
        messages: List<JSONObject>,
        tools: JSONArray,
        idleTimeoutMs: Long = 120_000L,
        nowMs: Long = System.currentTimeMillis(),
        zone: String? = null,
        extra: JSONObject? = null,
        thoughtInTextBefore: Boolean? = null,
        onText: ((String) -> Unit)? = null,
        onThinking: (() -> Unit)? = null,
        kotlin: () -> Gemini.Turn,
    ): Gemini.Turn = callTurnWith(
        style = style,
        providerId = providerId,
        serviceName = serviceName,
        apiKey = apiKey,
        model = model,
        baseUrl = baseUrl,
        system = system,
        messages = messages,
        tools = tools,
        idleTimeoutMs = idleTimeoutMs,
        nowMs = nowMs,
        zone = zone,
        extra = extra,
        thoughtInTextBefore = thoughtInTextBefore,
        callRust = { req -> if (onText == null) brainCallTurn(req) else write(req, onText, onThinking) },
        kotlin = kotlin,
    )
}
