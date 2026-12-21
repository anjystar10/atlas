package com.anjy.atlas

import com.anjy.atlas.rust.BrainCallRequest
import com.anjy.atlas.rust.BrainException
import com.anjy.atlas.rust.BrainTurn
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
import org.json.JSONArray
import org.json.JSONObject
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.atomic.AtomicInteger

/**
 * Bridge from Kotlin (`KeyRouter`, `Gemini`, `Providers`) to the Rust `atlas-brain` crate through UniFFI.
 *
 * Keeps a per-provider switch back to Kotlin for one release (`setUseKotlin`), and counts every unexpected fallback
 * to Kotlin globally and per provider (never logging a key). Expected model/provider errors (`BrainException.CallFailed`)
 * are rethrown directly as `Gemini.Failure` without falling back to the Kotlin HTTP stack.
 */
object RustBrain {
    private val kotlinProviders = ConcurrentHashMap.newKeySet<String>()

    /** Global switch back to the Kotlin brain path (tests and emergency rollback). */
    @Volatile var forceKotlin = false

    /** Unexpected fallbacks from Rust to Kotlin across all brain calls. */
    val fallbacks = AtomicInteger()

    /** Unexpected fallbacks grouped by provider ID. */
    val fallbacksByProvider = ConcurrentHashMap<String, AtomicInteger>()

    /** Explicit per-provider Kotlin switch uses (separate from error fallbacks so Health distinguishes them). */
    val switchedByProvider = ConcurrentHashMap<String, AtomicInteger>()

    /** Switches [providerId] back to Kotlin (`true`) or Rust (`false`). */
    fun setUseKotlin(providerId: String, useKotlin: Boolean) {
        if (useKotlin) kotlinProviders.add(providerId) else kotlinProviders.remove(providerId)
    }

    /** Clears all per-provider Kotlin overrides (for tests). */
    fun clearOverrides() {
        forceKotlin = false
        kotlinProviders.clear()
    }

    /** Resets counters (for tests). */
    fun resetCounters() {
        fallbacks.set(0)
        fallbacksByProvider.clear()
        switchedByProvider.clear()
    }

    /** Whether [providerId] (or brain helpers when null) should execute in Rust. */
    fun useRust(providerId: String? = null): Boolean =
        !forceKotlin && RustCore.enabled && (providerId == null || !kotlinProviders.contains(providerId))

    fun recordFallback(providerId: String, op: String, t: Throwable? = null) {
        fallbacks.incrementAndGet()
        fallbacksByProvider.computeIfAbsent(providerId) { AtomicInteger() }.incrementAndGet()
        RustCore.fellBack("brain.$providerId.$op", t ?: IllegalStateException("fallback"))
    }

    private fun recordSwitch(providerId: String) {
        switchedByProvider.computeIfAbsent(providerId) { AtomicInteger() }.incrementAndGet()
    }

    inline fun <T> run(providerId: String, op: String, rust: () -> T, kotlin: () -> T): T {
        if (!useRust(providerId)) {
            if (!forceKotlin && RustCore.enabled) {
                switchedByProvider.computeIfAbsent(providerId) { AtomicInteger() }.incrementAndGet()
            }
            return kotlin()
        }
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

    private fun toTurn(t: BrainTurn): Gemini.Turn {
        val raw = JSONObject(t.rawContentJson)
        val calls = t.calls.map { c ->
            val args = try { JSONObject(c.argsJson) } catch (_: Exception) { JSONObject() }
            Gemini.Call(c.name, args, c.id)
        }
        return Gemini.Turn(raw, t.text, calls, t.finishReason)
    }

    private fun toFailure(e: BrainException.CallFailed): Gemini.Failure =
        Gemini.Failure(e.msg, offline = e.offline, code = e.code.toInt(), retryAfterMs = e.retryAfterMs.toLong())

    private fun listToJson(list: List<JSONObject>): String =
        JSONArray().apply { list.forEach { put(it) } }.toString()

    private fun jsonToList(text: String): List<JSONObject> {
        val a = JSONArray(text)
        return List(a.length()) { a.getJSONObject(it) }
    }

    // ---------------------------------------------------------------- KeyRouter helpers

    fun retryHint(body: String?, header: String?, kotlin: () -> Long): Long =
        run("router", "retryHint", { brainRetryHint(body, header).toLong() }, kotlin)

    fun waitFor(code: Int, retryAfterMs: Long, attempt: Int, kotlin: () -> Pair<Long, Boolean>): Pair<Long, Boolean> =
        run("router", "waitFor", {
            val w = brainWaitFor(u16(code), u64(retryAfterMs), u32(attempt))
            w.ms.toLong() to w.asked
        }, kotlin)

    fun keyProblem(message: String?, kotlin: () -> Boolean): Boolean =
        run("router", "keyProblem", { brainKeyProblem(message ?: "") }, kotlin)

    fun scrubKeys(text: String, kotlin: () -> String): String =
        run("router", "scrubKeys", { brainScrubKeys(text) }, kotlin)

    fun cause(code: Int, offline: Boolean, message: String, kotlin: () -> KeyRouter.Cause): KeyRouter.Cause =
        run("router", "cause", {
            when (brainCause(u16(code), offline, message)) {
                "key" -> KeyRouter.Cause.KEY
                "passing" -> KeyRouter.Cause.PASSING
                else -> KeyRouter.Cause.OTHER
            }
        }, kotlin)

    fun dailyResetMs(body: String?, now: Long, kotlin: () -> Long): Long =
        run("router", "dailyResetMs", { brainDailyResetMs(body, now).toLong() }, kotlin)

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

    fun openAiTools(decl: JSONArray, kotlin: () -> JSONArray): JSONArray =
        run("openai", "tools", { JSONArray(brainOpenaiTools(decl.toString())) }, kotlin)

    fun anthropicTools(decl: JSONArray, kotlin: () -> JSONArray): JSONArray =
        run("anthropic", "tools", { JSONArray(brainAnthropicTools(decl.toString())) }, kotlin)

    fun trimToolScreens(messages: List<JSONObject>, keep: Int, kotlin: () -> List<JSONObject>): List<JSONObject> =
        run("providers", "trimToolScreens", { jsonToList(brainTrimToolScreens(listToJson(messages), u32(keep))) }, kotlin)

    fun providerExplain(service: String, code: Int, body: String, kotlin: () -> String): String =
        run("providers", "explain", { brainProviderExplain(service, u16(code), body) }, kotlin)

    fun openAiBodyError(service: String, body: JSONObject, kotlin: () -> Gemini.Failure?): Gemini.Failure? =
        run("openai", "bodyError", {
            brainOpenaiBodyError(service, body.toString())?.let { f ->
                Gemini.Failure(f.message, offline = f.offline, code = f.code.toInt(), retryAfterMs = f.retryAfterMs.toLong())
            }
        }, kotlin)

    fun classifyToolAccess(name: String): String =
        run("tools", "classifyAccess", { brainClassifyToolAccess(name) }, { "write" })

    // ---------------------------------------------------------------- Gemini helpers

    fun geminiEndpoint(overrideUrl: String?, kotlin: () -> String): String =
        run("gemini", "endpoint", { brainGeminiEndpoint(overrideUrl) }, kotlin)

    fun geminiRequest(system: String, contents: List<JSONObject>, tools: JSONArray, model: String, kotlin: () -> JSONObject): JSONObject =
        run("gemini", "request", { JSONObject(brainGeminiRequest(system, listToJson(contents), tools.toString(), model)) }, kotlin)

    fun geminiParse(body: JSONObject, kotlin: () -> Gemini.Turn): Gemini.Turn {
        if (!useRust("gemini")) {
            if (!forceKotlin && RustCore.enabled) recordSwitch("gemini")
            return kotlin()
        }
        return try {
            toTurn(brainGeminiParse(body.toString()))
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
        kotlin: () -> Gemini.Turn,
    ): Gemini.Turn {
        if (!useRust(providerId)) {
            if (!forceKotlin && RustCore.enabled) recordSwitch(providerId)
            return kotlin()
        }
        return try {
            val req = BrainCallRequest(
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
            )
            toTurn(brainCallTurn(req))
        } catch (e: BrainException.CallFailed) {
            // Real provider/network failure: propagate directly, never double-send via Kotlin HTTP.
            throw toFailure(e)
        } catch (t: Throwable) {
            recordFallback(providerId, "callTurn", t)
            kotlin()
        }
    }
}
