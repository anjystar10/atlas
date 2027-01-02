package com.anjy.atlas

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject
import java.io.IOException
import java.net.HttpURLConnection
import java.net.SocketTimeoutException
import java.net.URL
import java.net.UnknownHostException

/**
 * Atlas can think with any of several AI services, using the user's own key. Each speaks a different dialect of
 * "chat with tools"; a [Session] hides that, so the conversation loop is the same for all of them.
 */
object Providers {
    /**
     * [style]: "gemini", "openai" (Chat Completions, used by many services) or "anthropic".
     * [note]: one line for the Brain page (what it's good for, what's free). [custom]: one the user added by hand.
     */
    class Provider(val id: String, val name: String, val style: String, val baseUrl: String, val defaultModel: String,
                   val keyUrl: String, val keyHint: String, val note: String = "", val custom: Boolean = false)

    /**
     * The built-in services. Every base address and default model below was checked against the service's own docs
     * (November 2026), and each default model supports tool calling, which Atlas needs. The order is the order Atlas
     * falls back in when a service runs out (free and fast first after the big three).
     */
    val builtIn = listOf(
        Provider("gemini", "Gemini", "gemini", Gemini.ENDPOINT, Gemini.DEFAULT_MODEL, "https://aistudio.google.com/apikey", "AIza…", "Google. Free tier with limits; the best all-rounder for Atlas"),
        Provider("openai", "OpenAI", "openai", "https://api.openai.com/v1", "gpt-6-sol", "https://platform.openai.com/api-keys", "sk-…", "Paid"),
        Provider("anthropic", "Claude", "anthropic", "https://api.anthropic.com/v1", "claude-sonnet-5-5", "https://console.anthropic.com/settings/keys", "sk-ant-…", "Paid"),
        Provider("openrouter", "OpenRouter", "openai", "https://openrouter.ai/api/v1", "openrouter/auto", "https://openrouter.ai/keys", "sk-or-…", "Many models behind one key; some free"),
        Provider("groq", "Groq", "openai", "https://api.groq.com/openai/v1", "openai/gpt-oss-120b", "https://console.groq.com/keys", "gsk_…", "Very fast; free tier with limits"),
        Provider("cerebras", "Cerebras", "openai", "https://api.cerebras.ai/v1", "gpt-oss-120b", "https://cloud.cerebras.ai", "your key", "Very fast; $5 trial credit for 30 days, then paid"),
        Provider("sambanova", "SambaNova", "openai", "https://api.sambanova.ai/v1", "gpt-oss-120b", "https://cloud.sambanova.ai", "your key", "Fast; free tier of 20 requests a day"),
        Provider("cohere", "Cohere", "openai", "https://api.cohere.ai/compatibility/v1", "command-a-plus-05-2026", "https://dashboard.cohere.com/api-keys", "your key", "Free trial key: 1,000 calls a month"),
        Provider("mistral", "Mistral", "openai", "https://api.mistral.ai/v1", "mistral-large-latest", "https://console.mistral.ai", "your key", "Paid (the API needs billing turned on)"),
        Provider("zai", "Z.AI (GLM)", "openai", "https://api.z.ai/api/paas/v4", "glm-5.3", "https://z.ai/model-api", "your key", "GLM models; paid"),
        Provider("fireworks", "Fireworks", "openai", "https://api.fireworks.ai/inference/v1", "accounts/fireworks/models/kimi-k2-instruct-0905", "https://fireworks.ai", "your key", "Open models; paid"),
        Provider("ovh", "OVHcloud AI", "openai", "https://oai.endpoints.kepler.ai.cloud.ovh.net/v1", "Qwen3.5-397B-A17B", "https://endpoints.ai.cloud.ovh.net", "your key", "European hosting; paid"),
        Provider("deepseek", "DeepSeek", "openai", "https://api.deepseek.com/v1", "deepseek-chat", "https://platform.deepseek.com/api_keys", "sk-…", "Cheap; paid"),
        Provider("xai", "xAI Grok", "openai", "https://api.x.ai/v1", "grok-4.7", "https://console.x.ai", "xai-…", "Paid"),
        Provider("custom", "Other (OpenAI-compatible)", "openai", "", "", "", "your key", "Any service that speaks the OpenAI chat format", custom = true),
    )

    /** Services the user added by hand (as many as they like), loaded from settings. */
    @Volatile private var customs: List<Provider> = emptyList()
    @Volatile private var customsLoaded = false

    /** Every service: built in, then the user's own. Call [load] first in a fresh process (the functions taking a Context do). */
    val all: List<Provider> get() = builtIn + customs

    fun byId(id: String?) = all.firstOrNull { it.id == id }

    fun load(ctx: Context) {
        if (customsLoaded) return
        customs = readCustoms(ctx); customsLoaded = true
    }

    private fun readCustoms(ctx: Context): List<Provider> = try {
        val a = JSONArray(Store.getString(ctx, "custom_services") ?: "[]")
        (0 until a.length()).mapNotNull { i ->
            val o = a.getJSONObject(i)
            val id = o.optString("id"); val name = o.optString("name").trim()
            if (!id.startsWith("c_") || name.isEmpty()) null
            else Provider(id, name, "openai", o.optString("base").trim().trimEnd('/'), o.optString("model").trim(), "", "your key", "Added by you", custom = true)
        }
    } catch (_: Exception) { emptyList() }

    private fun writeCustoms(ctx: Context, list: List<Provider>) {
        Store.putString(ctx, "custom_services", JSONArray().apply {
            list.forEach { put(JSONObject().put("id", it.id).put("name", it.name).put("base", it.baseUrl).put("model", it.defaultModel)) }
        }.toString())
        customs = list; customsLoaded = true
    }

    /** Adds a service of the user's own (an OpenAI-compatible address); returns it. */
    fun addCustom(ctx: Context, name: String, base: String, model: String): Provider {
        load(ctx)
        var id = "c_" + java.lang.Long.toString(System.currentTimeMillis(), 36)
        while (byId(id) != null) id += java.lang.Long.toString((Math.random() * 36).toLong(), 36)
        val p = Provider(id, name.trim().take(40), "openai",
            base.trim().trimEnd('/'), model.trim(), "", "your key", "Added by you", custom = true)
        writeCustoms(ctx, customs + p)
        return p
    }

    fun updateCustom(ctx: Context, id: String, name: String, base: String, model: String) {
        load(ctx)
        writeCustoms(ctx, customs.map { if (it.id == id) Provider(id, name.trim().take(40).ifEmpty { it.name }, "openai", base.trim().trimEnd('/'), model.trim(), "", "your key", "Added by you", custom = true) else it })
    }

    /** Removes a service the user added, with its keys. */
    fun removeCustom(ctx: Context, id: String) {
        load(ctx)
        if (!id.startsWith("c_")) return
        writeCustoms(ctx, customs.filter { it.id != id })
        Secrets.remove(ctx, poolName(id))   // its keys go with it
        if (Store.getString(ctx, "provider") == id) Store.putString(ctx, "provider", "")
    }

    /**
     * Which service a pasted key belongs to, from its shape. Only prefixes that belong to one service are used;
     * many services' keys have no telling shape (or look like OpenAI's), so those need choosing by hand.
     */
    fun guess(key: String): String? =
        RustBrain.guessProvider(key) { guessKt(key) }

    internal fun guessKt(key: String): String? {
        val k = key.trim()
        return when {
            k.startsWith("AIza") -> "gemini"
            k.startsWith("sk-ant-") -> "anthropic"
            k.startsWith("sk-or-") -> "openrouter"
            k.startsWith("gsk_") -> "groq"
            k.startsWith("xai-") -> "xai"
            k.startsWith("sk-") -> "openai"
            else -> null
        }
    }

    /**
     * Where a pasted key goes: the service its shape names, unless it only looks like an OpenAI key (many services
     * use "sk-…") while the user is on another OpenAI-style service's page, or has no telling shape at all.
     */
    fun keyTarget(key: String, shownId: String): String =
        RustBrain.keyTarget(all, key, shownId) { keyTargetKt(key, shownId) }

    internal fun keyTargetKt(key: String, shownId: String): String {
        val g = guessKt(key) ?: return shownId
        val shown = byId(shownId)
        return if (g == "openai" && shown != null && shown.id != "openai" && shown.style == "openai") shownId else g
    }

    // ---- keys: as many per service as you like (they stay on the phone, outside the backup, encrypted with the
    // Android Keystore since 0.12.1: see Secrets.kt) ----

    /** Where a service's pool is kept (one envelope per service), and where its single key was kept before pools. */
    private fun poolName(id: String) = "keys_$id"
    private fun legacyNames(id: String) = listOf("key_$id") + if (id == "gemini") listOf("gemini_key") else emptyList()

    /**
     * This service's saved keys couldn't be unlocked this run (Secrets.kt: the Keystore key gone, or a passing error).
     * Until the user adds a key (or Share My AI Keys brings the other device's), the pool reads as empty, nothing is
     * written over it, and Share My AI Keys leaves it alone rather than reading the keys as removed.
     */
    fun keysUnreadable(ctx: Context, id: String): Boolean = Secrets.unreadable(ctx, poolName(id)) ||
        (Secrets.get(ctx, poolName(id)) == null && legacyNames(id).any { Secrets.unreadable(ctx, it) })

    /**
     * One key in the pool. [restUntil]: when it ran out, Atlas rests it until then (free tiers refill); [bad]: the
     * service turned it down (wrong or revoked key), so it's skipped until you try it again. [fails]: runs in a row
     * that ran out, so the rest grows (2 min, 4, 8 … up to a day).
     */
    class KeyEntry(val key: String, var restUntil: Long = 0, var bad: Boolean = false, var fails: Int = 0, var problem: String = "") {
        fun usable(now: Long = System.currentTimeMillis()) = !bad && restUntil <= now
        fun json() = JSONObject().put("key", key).put("restUntil", restUntil).put("bad", bad).put("fails", fails).put("problem", problem)
    }

    /** A saved key of the pool. Its problem line may hold the key itself, quoted by the service and kept by an older Atlas. */
    internal fun entry(o: JSONObject) = KeyEntry(o.getString("key"), o.optLong("restUntil"), o.optBoolean("bad"), o.optInt("fails"), KeyEcho.mask(o.optString("problem"), listOf(o.getString("key"))))

    @Synchronized fun keys(ctx: Context, id: String): MutableList<KeyEntry> {
        val raw = Secrets.get(ctx, poolName(id))
        val list = mutableListOf<KeyEntry>()
        if (raw != null) try {
            val a = JSONArray(raw)
            for (i in 0 until a.length()) a.getJSONObject(i).let { o -> list.add(entry(o)) }
        } catch (_: Exception) {}
        if (raw == null && !keysUnreadable(ctx, id)) {
            // the one key saved before the pool existed: folded into the pool, then its own copy goes. (A service with
            // no keys at all saves nothing: each saved pool is one more envelope for the Keystore to open at start.)
            legacyNames(id).firstNotNullOfOrNull { Secrets.get(ctx, it)?.trim()?.takeIf { k -> k.isNotEmpty() } }?.let { list.add(KeyEntry(it)); saveKeys(ctx, id, list) }
        }
        // the pool is what counts: a pre-pool copy is never read again, so it goes (even of a key since removed from the pool)
        if (raw != null || list.isNotEmpty()) legacyNames(id).forEach { if (Secrets.get(ctx, it) != null) Secrets.remove(ctx, it) }
        return list
    }
    /** Whether [list] may be saved as a pool: never an empty one in place of keys that couldn't be unlocked ([unreadable]). */
    internal fun mayReplace(list: List<KeyEntry>, unreadable: Boolean) = list.isNotEmpty() || !unreadable
    @Synchronized private fun saveKeys(ctx: Context, id: String, list: List<KeyEntry>) {
        // nothing to put in place of keys that couldn't be unlocked: they stay as they are until the user replaces them
        // (removeKey, wakeKey, rest and worked all save the pool; on an unreadable one they'd otherwise save "[]")
        if (!mayReplace(list, keysUnreadable(ctx, id))) return
        Secrets.put(ctx, poolName(id), JSONArray().apply { list.forEach { put(it.json()) } }.toString())
        // the user's keys replaced ones that couldn't be unlocked: old single-key copies that couldn't be either go too
        legacyNames(id).forEach { if (Secrets.unreadable(ctx, it)) Secrets.remove(ctx, it) }
    }

    /** Every AI and voice key on this phone, working or not: for taking them out of saved words ([KeyEcho.cleanSaved]). */
    fun everyKey(ctx: Context): List<String> { load(ctx); return (all.map { it.id } + ElevenLabs.ID).distinct().flatMap { id -> keys(ctx, id).map { it.key } } }

    /** The key to use for [id] now: the first one not resting; if all are resting, the one that wakes soonest. */
    fun key(ctx: Context, id: String): String? {
        val list = keys(ctx, id).filter { !it.bad }
        if (list.isEmpty()) return null
        return (list.firstOrNull { it.usable() } ?: list.minByOrNull { it.restUntil })?.key
    }
    /** A key for [id] that is ready right now (not resting, not turned down), other than [except]. */
    fun readyKey(ctx: Context, id: String, except: String? = null): String? = keys(ctx, id).firstOrNull { it.usable() && it.key != except }?.key
    fun hasKeys(ctx: Context, id: String) = keys(ctx, id).any { !it.bad }

    /** Adds a key to the service's pool (or wakes it, if it's already there). */
    fun setKey(ctx: Context, id: String, key: String) = addKey(ctx, id, key)
    fun addKey(ctx: Context, id: String, key: String) {
        if (key.isBlank()) return
        // a key put in place of keys that couldn't be unlocked: Share My AI Keys forgets which keys it saw here before,
        // so they aren't read as removed (which would remove them from the other device too). Outside this object's
        // lock: KeyShare takes its own lock first, then this one, and so must every caller.
        if (keysUnreadable(ctx, id)) KeyShare.forgetSeen(ctx, id)
        addKeyNow(ctx, id, key)
    }
    @Synchronized private fun addKeyNow(ctx: Context, id: String, key: String) {
        val k = key.trim(); if (k.isEmpty()) return
        val list = keys(ctx, id)
        val have = list.firstOrNull { it.key == k }
        if (have != null) { have.bad = false; have.restUntil = 0; have.fails = 0; have.problem = "" } else list.add(KeyEntry(k))
        saveKeys(ctx, id, list)
    }
    @Synchronized fun removeKey(ctx: Context, id: String, key: String) { saveKeys(ctx, id, keys(ctx, id).filter { it.key != key }) }
    @Synchronized fun wakeKey(ctx: Context, id: String, key: String) { val l = keys(ctx, id); l.firstOrNull { it.key == key }?.apply { bad = false; restUntil = 0; fails = 0; problem = "" }; saveKeys(ctx, id, l) }

    /**
     * A key failed with [code]: rest it (ran out of quota or credit) or set it aside (turned down). [waitMs]: how long
     * the service said to wait ("try again in 7m12s", Gemini's daily limit until midnight Pacific); the rest is at least
     * that long, so Atlas doesn't come back to a key that is sure to fail again.
     */
    @Synchronized fun rest(ctx: Context, id: String, key: String, code: Int, problem: String, waitMs: Long = 0) {
        val list = keys(ctx, id)
        val e = list.firstOrNull { it.key == key } ?: return
        val now = System.currentTimeMillis()
        when (code) {
            401, 403, 400 -> { e.bad = true }
            402 -> { e.restUntil = now + 6 * 3_600_000L }
            else -> { e.fails++; e.restUntil = now + maxOf(minOf(24 * 3_600_000L, 120_000L shl minOf(e.fails - 1, 10)), waitMs.coerceIn(0, 24 * 3_600_000L)) }
        }
        e.problem = problem.take(160)
        saveKeys(ctx, id, list)
    }
    /** A call with this key worked: its run of failures is over. */
    @Synchronized fun worked(ctx: Context, id: String, key: String) {
        val list = keys(ctx, id); val e = list.firstOrNull { it.key == key } ?: return
        if (e.fails != 0 || e.problem.isNotEmpty()) { e.fails = 0; e.problem = ""; saveKeys(ctx, id, list) }
    }

    /** Whether a failure means "this key can't go on" (switch keys), rather than a passing hiccup. */
    fun keyExhausted(f: Gemini.Failure) = f.code == 429 || f.code == 402 || f.code == 401 || f.code == 403 ||
        (f.code == 400 && KeyRouter.keyProblem(f.message))

    /** The services that can take over, in list order: those with a key ready now. */
    /** A service Atlas can call: built in, or one of the user's with its address filled in. */
    fun reachable(ctx: Context, p: Provider) = !p.custom || baseUrl(ctx, p).isNotEmpty()
    fun fallbacks(ctx: Context, except: String): List<Provider> { load(ctx); return all.filter { it.id != except && reachable(ctx, it) && readyKey(ctx, it.id) != null } }
    fun model(ctx: Context, p: Provider): String =
        (Store.getString(ctx, "model_${p.id}") ?: if (p.id == "gemini") Store.getString(ctx, "gemini_model") else null)?.trim()?.takeIf { it.isNotEmpty() } ?: p.defaultModel
    fun setModel(ctx: Context, id: String, model: String) = Store.putString(ctx, "model_$id", model.trim())
    fun baseUrl(ctx: Context, p: Provider): String =
        if (p.id == "custom") (Store.getString(ctx, "base_custom") ?: "").trim().trimEnd('/') else p.baseUrl

    /** The service Atlas thinks with: the chosen one if it has a key, else the first that does. Null: none set up. */
    fun active(ctx: Context): Provider? {
        load(ctx)
        val chosen = byId(Store.getString(ctx, "provider"))
        if (chosen != null && hasKeys(ctx, chosen.id) && reachable(ctx, chosen)) {
            // the chosen service, unless all its keys are resting and another service has one ready
            // (with Don't Switch Services on, always the chosen service)
            if (readyKey(ctx, chosen.id) != null || KeyRouter.dontSwitch(ctx)) return chosen
            return fallbacks(ctx, chosen.id).firstOrNull() ?: chosen
        }
        return all.firstOrNull { readyKey(ctx, it.id) != null && reachable(ctx, it) }
            ?: all.firstOrNull { hasKeys(ctx, it.id) && reachable(ctx, it) }
    }
    fun choose(ctx: Context, id: String) = Store.putString(ctx, "provider", id)

    // ---- tool declarations in each dialect ----

    private fun params(f: JSONObject): JSONObject =
        f.optJSONObject("parameters") ?: JSONObject().put("type", "object").put("properties", JSONObject())

    fun openAiTools(decl: JSONArray): JSONArray =
        RustBrain.openAiTools(decl) { openAiToolsKt(decl) }

    internal fun openAiToolsKt(decl: JSONArray): JSONArray = JSONArray().apply {
        for (i in 0 until decl.length()) {
            val f = decl.getJSONObject(i)
            put(JSONObject().put("type", "function").put("function",
                JSONObject().put("name", f.getString("name")).put("description", f.getString("description")).put("parameters", params(f))))
        }
    }

    fun anthropicTools(decl: JSONArray): JSONArray =
        RustBrain.anthropicTools(decl) { anthropicToolsKt(decl) }

    internal fun anthropicToolsKt(decl: JSONArray): JSONArray = JSONArray().apply {
        for (i in 0 until decl.length()) {
            val f = decl.getJSONObject(i)
            put(JSONObject().put("name", f.getString("name")).put("description", f.getString("description")).put("input_schema", params(f)))
        }
    }

    /** What [p] is documented to remember of a request, decided in Rust ([Fast.policy]). */
    fun policy(ctx: Context, p: Provider): JSONObject = Fast.policy(p.id, p.style, baseUrl(ctx, p), model(ctx, p))

    // ---- one HTTP call, with errors in plain words ----

    fun post(url: String, headers: Map<String, String>, body: JSONObject, service: String, providerId: String? = null, useKotlin: Boolean = false): JSONObject =
        ask(url, headers, body, service, 120_000, providerId, useKotlin, null)!!

    /** The same for an answer that may come a little at a time: [each] gets the data of each event and says when it was the last (true), and then null comes back. A service that sends it whole gives it back whole. */
    fun ask(url: String, headers: Map<String, String>, body: JSONObject, service: String, waitMs: Int, providerId: String? = null, useKotlin: Boolean = false, each: ((String) -> Boolean)?): JSONObject? {
        val secrets = KeyEcho.secretsIn(url, headers)   // never in what's said about a failure (review P3-R20)
        val con = try { URL(url).openConnection() as HttpURLConnection } catch (e: Exception) { throw Gemini.Failure("The address for $service isn't valid: ${KeyEcho.mask(url, secrets)}") }
        try {
            con.requestMethod = "POST"
            con.connectTimeout = 15_000; con.readTimeout = waitMs
            con.doOutput = true
            con.setRequestProperty("Content-Type", "application/json; charset=utf-8")
            headers.forEach { (k, v) -> KeyEcho.header(con, k, v) { Gemini.Failure("That $service key isn't valid: it $it", code = 400) } }
            val bytes = body.toString().toByteArray(Charsets.UTF_8); val trip = Fast.trip?.takeIf { each != null && it.wait < 0 }   // (numbers only: where the time goes, R42)
            val t0 = System.nanoTime(); con.connect(); val t1 = System.nanoTime()
            con.outputStream.use { it.write(bytes) }
            val code = con.responseCode
            trip?.let { it.open = (t1 - t0) / 1_000_000; it.wait = (System.nanoTime() - t1) / 1_000_000; it.bytes = bytes.size.toLong() }
            if (each != null && code in 200..299 && Sse.isStream(con.contentType)) { Sse.read(con.inputStream, waitMs.toLong(), each); return null }
            val text = (if (code in 200..299) con.inputStream else con.errorStream)?.use { String(it.readBytes(), Charsets.UTF_8) } ?: ""
            if (code !in 200..299) {
                val msg = if (useKotlin) explainKt(service, code, text, secrets) else explain(service, code, text, secrets, providerId)
                val wait = if (useKotlin) KeyRouter.retryHintKt(text, con.getHeaderField("retry-after")) else KeyRouter.retryHint(text, con.getHeaderField("retry-after"), providerId)
                throw Gemini.Failure(msg, code = code, retryAfterMs = wait, body = text)
            }
            return try { JSONObject(text) } catch (e: Exception) { throw Gemini.Failure("$service sent back something unreadable.") }
        } catch (e: Gemini.Failure) { throw e
        } catch (e: UnknownHostException) { throw Gemini.Failure("No internet connection.", offline = true)
        } catch (e: SocketTimeoutException) { throw Gemini.Failure("$service took too long to answer.", offline = true)
        } catch (e: IOException) { throw Gemini.Failure("Couldn't reach $service: ${KeyEcho.mask(e.message ?: e.javaClass.simpleName, secrets)}", offline = true)
        } finally { con.disconnect() }
    }

    /**
     * A failure reported inside a 200 answer: OpenRouter (its docs) sends one when the model's provider fails after the
     * request was accepted, as a top-level "error" (often with no choices) or on choices[0].error beside partial text.
     * Read as the HTTP error it stands for (a passing 502 when it doesn't say), so it's retried or moved on from,
     * rather than shown as "an empty answer".
     */
    fun bodyError(service: String, r: JSONObject, secrets: List<String> = emptyList(), providerId: String? = null): Gemini.Failure? =
        RustBrain.openAiBodyError(service, if (secrets.isEmpty()) r else JSONObject(KeyEcho.mask(r.toString(), secrets)), providerId) { bodyErrorKt(service, r, secrets) }

    internal fun bodyErrorKt(service: String, r: JSONObject, secrets: List<String> = emptyList()): Gemini.Failure? {
        val e = r.optJSONObject("error") ?: r.optJSONArray("choices")?.optJSONObject(0)?.optJSONObject("error") ?: return null
        val code = e.optInt("code", 0).takeIf { it in 400..599 } ?: 502
        val body = JSONObject().put("error", e).toString()
        return Gemini.Failure(explainKt(service, code, body, secrets), code = code, retryAfterMs = KeyRouter.retryHintKt(body, null), body = body)
    }

    /** [secrets]: what the request was sent with, taken out word for word ([KeyEcho]) before anything is cut short. */
    fun explain(service: String, code: Int, body: String, secrets: List<String> = emptyList(), providerId: String? = null): String =
        KeyEcho.mask(body, secrets).let { b -> KeyEcho.mask(RustBrain.providerExplain(service, code, b, providerId) { explainKt(service, code, b, secrets) }, secrets) }

    internal fun explainKt(service: String, code: Int, body: String, secrets: List<String> = emptyList()): String {
        val msg = KeyEcho.mask(try {
            val o = JSONObject(body)
            o.optJSONObject("error")?.optString("message")?.takeIf { it.isNotBlank() } ?: o.optString("message")
        } catch (_: Exception) { "" }, secrets)
        return KeyRouter.scrubKeysKt(when (code) {
            401, 403 -> "$service turned the key down: ${msg.ifBlank { "not authorised" }.take(160)}"
            400 -> if (KeyRouter.keyProblemKt(msg) && (msg.contains("invalid", true) || msg.contains("not valid", true))) "That $service key isn't valid. Check it in Me."
                   else "$service didn't accept the request: ${msg.ifBlank { "bad request" }.take(180)}"
            404 -> "$service doesn't know the model set in Me: ${msg.take(160)}"
            402 -> "$service says the account has no credit left: ${msg.take(120)}"
            429 -> "The $service limit is used up for now. Wait a minute and try again."
            in 500..599 -> "$service is having trouble right now ($code). Try again shortly."
            else -> "$service error $code: ${msg.ifBlank { KeyEcho.mask(body, secrets) }.take(160)}"
        })   // no piece of a key the service quoted (review R12)
    }

    /** A tool call that was cut short isn't run; the answer is asked for again (502: it may pass). */
    internal fun cutShort(service: String) = Gemini.Failure("$service's answer broke off in the middle of an action, so nothing was done.", code = 502)

    // ---- a conversation with tools, one task long ----

    abstract class Session {
        /** The key it's using; swapped for another when one runs out partway through a task. */
        abstract var key: String
        /** One round: the model answers, maybe asking for tools. */
        abstract fun call(system: String): Gemini.Turn
        /** The answers to the tools it asked for, in order. */
        abstract fun results(results: List<Pair<Gemini.Call, String>>)
        /** The functions the model may call; more may come in the middle of a request ([Fast]). */
        abstract var tools: JSONArray
        /** What this service is documented to remember of a request, and the fields it wants for that ([Fast.policy]); null: nothing is said about it. */
        var keep: JSONObject? = null
        /** The words of this round so far, each time there are more (on the network's thread). Null: the answer comes in one go. */
        var onText: ((String) -> Unit)? = null
        /** It is thinking, not answering yet. */
        var onThinking: (() -> Unit)? = null
        /** The Kotlin way (Rust has its own, stream.rs): [body] sent so that its words come as they're written ([onText]), put together in [into]. */
        protected fun written(url: String, headers: Map<String, String>, body: JSONObject, service: String, into: Sse.Answer): JSONObject {
            val tell = onText ?: return post(url, headers, body, service, useKotlin = true)
            val r = try {
                ask(url, headers, JSONObject(body.toString()).put("stream", true), service, 120_000, useKotlin = true) { d ->
                    if (d.trim() == "[DONE]") { (into as? Sse.OpenAi)?.done(); return@ask true }
                    val e = try { JSONObject(d) } catch (_: Exception) { return@ask false }
                    val had = into.text; into.add(e)
                    if (into.text != had && into.text.isNotEmpty()) tell(into.text) else if (into.text.isEmpty() && (into as? Sse.OpenAi)?.thinking == true) onThinking?.invoke()
                    into.over
                }
            } catch (f: Gemini.Failure) {
                // a service that can't send it bit by bit
                if (f.code != 400 || into.text.isNotEmpty() || f.message?.contains("stream", true) != true) throw f
                return post(url, headers, body, service, useKotlin = true)
            }
            if (r != null) return r
            if (!into.over) throw Gemini.Failure("$service's answer broke off.", code = 502)
            return into.whole()
        }
    }

    /** A picture, video or PDF sent with a message: its type, its bytes as base64, and (for files) its name. */
    /** [fileUri]: a file already uploaded to Gemini's Files API (then [base64] is empty; Gemini only). */
    class Media(val mime: String, val base64: String, val name: String = "", val fileUri: String = "") {
        val video get() = mime.startsWith("video/")
        val pdf get() = mime == "application/pdf"
    }

    /**
     * [history]: earlier exchanges as (fromUser, text). [media]: pictures or a video sent with this message.
     * [tools]: the functions the model may call (Atlas Bot passes its own set).
     */
    fun session(ctx: Context, p: Provider, history: List<Pair<Boolean, String>>, user: String, media: List<Media> = emptyList(),
                tools: JSONArray = Tools.declarations, /** Another model of the same service, for this one. */ other: String? = null): Session {
        RustBrain.syncFromStore(ctx)
        val key = key(ctx, p.id) ?: throw Gemini.Failure("No key for ${p.name}.")
        val model = other ?: model(ctx, p)
        if (media.any { it.video } && p.style != "gemini") throw Gemini.Failure("${p.name} can't watch videos. Gemini can: switch to it in Me → Brain, or send a picture instead.")
        return when (p.style) {
            "gemini" -> GeminiSession(key, model, Conversation.endpoint(ctx), history, user, media, tools)
            "anthropic" -> AnthropicSession(key, model, p.baseUrl, history, user, media, tools)
            else -> OpenAiSession(key, model, baseUrl(ctx, p), p, history, user, media, tools)
        }
    }

    class GeminiSession(override var key: String, private val model: String, private val endpoint: String, history: List<Pair<Boolean, String>>, user: String,
                        media: List<Media> = emptyList(), override var tools: JSONArray = Tools.declarations) : Session() {
        private val contents = ArrayList<JSONObject>().apply {
            history.forEach { (u, t) -> add(if (u) Gemini.userText(t) else Gemini.modelText(t)) }
            if (media.isEmpty()) add(Gemini.userText(user)) else {
                val parts = JSONArray()
                media.forEach { m ->
                    if (m.fileUri.isNotEmpty()) parts.put(JSONObject().put("file_data", JSONObject().put("mime_type", m.mime).put("file_uri", m.fileUri)))
                    else parts.put(JSONObject().put("inline_data", JSONObject().put("mime_type", m.mime).put("data", m.base64)))
                }
                parts.put(JSONObject().put("text", user))
                add(JSONObject().put("role", "user").put("parts", parts))
            }
        }
        override fun call(system: String): Gemini.Turn {
            // P3-R10: hand untrimmed contents straight to RustBrain.callTurn (1 hop instead of 3);
            // trimScreensKt/requestKt run only on the Kotlin fallback path.
            val t = RustBrain.callTurn(
                style = "gemini",
                providerId = "gemini",
                serviceName = "Gemini",
                apiKey = key,
                model = model,
                baseUrl = endpoint,
                system = system,
                messages = contents,
                tools = tools,
                zone = com.anjy.atlas.core.Engine.zone.id,
                onText = onText,
            ) {
                val req = Gemini.requestKt(system, Gemini.trimScreensKt(contents), tools, model)
                Gemini.callKt(key, model, req, endpoint, onText)
            }
            contents.add(t.content)
            return t
        }
        override fun results(results: List<Pair<Gemini.Call, String>>) { contents.add(Gemini.toolResults(results)) }
    }

    class OpenAiSession(override var key: String, internal val model: String, internal val base: String, private val p: Provider,
                        history: List<Pair<Boolean, String>>, user: String, media: List<Media> = emptyList(),
                        override var tools: JSONArray = Tools.declarations) : Session() {
        private val messages = ArrayList<JSONObject>().apply {
            history.forEach { (u, t) -> add(JSONObject().put("role", if (u) "user" else "assistant").put("content", t)) }
            if (media.isEmpty()) add(JSONObject().put("role", "user").put("content", user)) else {
                val parts = JSONArray().put(JSONObject().put("type", "text").put("text", user))
                media.forEach { m ->
                    if (m.pdf) parts.put(JSONObject().put("type", "file").put("file", JSONObject().put("filename", m.name.ifBlank { "document.pdf" }).put("file_data", "data:application/pdf;base64,${m.base64}")))
                    else parts.put(JSONObject().put("type", "image_url").put("image_url", JSONObject().put("url", "data:${m.mime};base64,${m.base64}")))
                }
                add(JSONObject().put("role", "user").put("content", parts))
            }
        }
        /** What is known of how this model thinks, and whether to ask for the least of it ([Thinking.prepare]). */
        internal var memory = Thinking.Memory(); internal var quick = false
        internal var least: () -> JSONObject? = { Thinking.least(base, model) }
        /**
         * One round. Asked aloud ([quick]), the service is asked for no thinking first, where its documentation says how; a model that
         * refuses is asked once more as it likes, and that's remembered. The same whichever way ([RustBrain] or Kotlin) each request goes.
         */
        override fun call(system: String): Gemini.Turn {
            val id = Thinking.name(base, model); val now = System.currentTimeMillis(); var more = if (quick && !Thinking.mustThink(memory.miss(id), now)) least() else null
            fun form() = if (more == null) id else "$id|quick"
            fun ask(): Gemini.Turn { val was = memory.form(form()); val extra = with(more, keep?.optJSONObject("extra"))
                return RustBrain.callTurn(
                    style = "openai",
                    providerId = p.id,
                    serviceName = p.name,
                    apiKey = key,
                    model = model,
                    baseUrl = base,
                    system = system,
                    messages = messages,
                    tools = tools,
                    extra = extra,
                    thoughtInTextBefore = was?.text,
                    onText = onText,
                    onThinking = onThinking,
                ) { callKt(system, extra, was) } }
            var t: Gemini.Turn? = null; var miss: Boolean? = null   // it didn't answer without thinking: did it say that was why?
            if (more != null) {
                try { t = ask(); memory.miss(id, null) }
                catch (f: Gemini.Failure) {
                    if (f.empty != null) miss = false
                    else if ((f.code != 400 && f.code != 422) || KeyRouter.keyProblem(f.message)) throw f
                    else miss = Thinking.refuses(f.body.ifEmpty { f.message })
                }
                if (t == null) more = null   // once more, thinking as it likes
            }
            if (t == null) {
                t = try { ask() } catch (f: Gemini.Failure) { if (f.empty == true) memory.form(form(), Thinking.afterAnswer(memory.form(form()), true)); throw f }
                if (miss != null) memory.miss(id, Thinking.afterMiss(memory.miss(id), miss == true, now))
            }
            if (t.thoughtInText || (t.text.isNotEmpty() && Thinking.thinker(model))) memory.form(form(), Thinking.afterAnswer(memory.form(form()), t.thoughtInText))
            messages.add(t.content)
            return t
        }

        private fun with(a: JSONObject?, b: JSONObject?): JSONObject? = if (b == null || b.length() == 0) a else JSONObject(b.toString()).apply { a?.keys()?.forEach { put(it, a.get(it)) } }

        /** One request the Kotlin way. [extra]: fields that ask for no thinking; [was]: how this model's thinking came the last time. */
        internal fun callKt(system: String, extra: JSONObject? = null, was: Thinking.Form? = null): Gemini.Turn {
            if (base.isEmpty()) throw Gemini.Failure("Set the address of your service in Me.")
            if (model.isBlank()) throw Gemini.Failure("Choose a model for ${p.name} in Me.")
            val msgs = JSONArray().put(JSONObject().put("role", "system").put("content", system))
            trimToolScreensKt(messages).forEach { msgs.put(it) }
            val body = JSONObject().put("model", model).put("messages", msgs).put("tools", openAiToolsKt(tools))
            // OpenAI's GPT-6 models only call functions in this API with reasoning off (their docs)
            if (p.id == "openai" && model.startsWith("gpt-6")) body.put("reasoning_effort", "none")
            extra?.let { m -> m.keys().forEach { body.put(it, m.get(it)) } }
            val headers = mutableMapOf("Authorization" to "Bearer $key")
            if (p.id == "openrouter") { headers["HTTP-Referer"] = "https://github.com/anjystar10/atlas"; headers["X-Title"] = "Atlas" }
            val r = written("$base/chat/completions", headers, body, p.name, Sse.OpenAi { text, apart -> Thinking.wordsReady(was, model, text, apart) })
            bodyErrorKt(p.name, r, listOf(key))?.let { throw it }
            val choice = r.optJSONArray("choices")?.optJSONObject(0) ?: throw Gemini.Failure("${p.name} sent back an empty answer.", empty = false)
            val m = choice.optJSONObject("message") ?: throw Gemini.Failure("${p.name} sent back an empty answer.", empty = false)
            val said = if (m.isNull("content")) "" else m.optString("content", "")
            val text = Thinking.answer(said); val marked = "</think>" in said || "<think>" in said
            val calls = mutableListOf<Gemini.Call>()
            m.optJSONArray("tool_calls")?.let { a ->
                for (i in 0 until a.length()) {
                    val tc = a.getJSONObject(i); val f = tc.optJSONObject("function") ?: continue
                    val args = try { JSONObject(f.optString("arguments").ifBlank { "{}" }) } catch (_: Exception) { throw cutShort(p.name) }   // never run with half its words, or none (R35-R8)
                    calls.add(Gemini.Call(f.optString("name"), args, tc.optString("id").ifEmpty { "call_$i" }))
                }
            }
            if (calls.isNotEmpty() && choice.optString("finish_reason") == "length") throw cutShort(p.name)
            // keep the assistant turn as sent, minus fields some services refuse to get back
            val keep = JSONObject().put("role", "assistant").put("content", if (text.isEmpty() && calls.isNotEmpty()) JSONObject.NULL else text)
            m.optJSONArray("tool_calls")?.let { keep.put("tool_calls", it) }
            if (calls.isEmpty() && text.isBlank()) throw Gemini.Failure("${p.name} sent back an empty answer (${choice.optString("finish_reason")}).", empty = marked)
            return Gemini.Turn(keep, text.trim(), calls, choice.optString("finish_reason"), marked)
        }
        override fun results(results: List<Pair<Gemini.Call, String>>) {
            results.forEach { (c, out) -> messages.add(JSONObject().put("role", "tool").put("tool_call_id", c.id).put("content", out)) }
        }
    }

    class AnthropicSession(override var key: String, private val model: String, private val base: String,
                           history: List<Pair<Boolean, String>>, user: String, media: List<Media> = emptyList(),
                           override var tools: JSONArray = Tools.declarations) : Session() {
        private val messages = ArrayList<JSONObject>().apply {
            history.forEach { (u, t) -> add(JSONObject().put("role", if (u) "user" else "assistant").put("content", t)) }
            if (media.isEmpty()) add(JSONObject().put("role", "user").put("content", user)) else {
                val parts = JSONArray()
                media.forEach { m ->
                    parts.put(JSONObject().put("type", if (m.pdf) "document" else "image").put("source", JSONObject().put("type", "base64").put("media_type", m.mime).put("data", m.base64)))
                }
                parts.put(JSONObject().put("type", "text").put("text", user))
                add(JSONObject().put("role", "user").put("content", parts))
            }
            // Claude needs turns to alternate, starting with the user
            while (isNotEmpty() && first().optString("role") != "user") removeAt(0)
        }
        /** Where his request stands among them. Claude is told that everything before it stays the same: the tools and instructions, and the chat so far. */
        private val asked = messages.size - 1
        private val marks get() = keep?.optBoolean("marks") == true
        private fun mark(text: String) = JSONArray().put(JSONObject().put("type", "text").put("text", text).put("cache_control", JSONObject().put("type", "ephemeral")))
        override fun call(system: String): Gemini.Turn {
            val t = RustBrain.callTurn(
                style = "anthropic",
                providerId = "anthropic",
                serviceName = "Claude",
                apiKey = key,
                model = model,
                baseUrl = base,
                system = system,
                messages = messages,
                tools = tools,
                extra = if (marks) JSONObject().put("remember_to", asked - 1) else null,
                onText = onText,
            ) { callKt(system) }
            messages.add(t.content)
            return t
        }

        internal fun callKt(system: String): Gemini.Turn {
            val msgs = JSONArray(); trimToolScreensKt(messages).forEachIndexed { i, it -> msgs.put(if (marks && i == asked - 1 && it.opt("content") is String) JSONObject(it.toString()).put("content", mark(it.getString("content"))) else it) }
            val body = JSONObject().put("model", model).put("max_tokens", 4096).put("system", if (marks) mark(system) else system)
                .put("messages", msgs).put("tools", anthropicToolsKt(tools))
            val said = Sse.Claude()
            val r = written("$base/messages", mapOf("x-api-key" to key, "anthropic-version" to "2023-06-01"), body, "Claude", said)
            said.problem?.let { (code, e) -> throw Gemini.Failure(explainKt("Claude", code, e.toString(), listOf(key)), code = code) }
            // it ran out of room in the middle of an action, also in an answer that came in one go
            val last = r.optJSONArray("content")?.let { it.optJSONObject(it.length() - 1) }?.optString("type")
            if (said.broken || (r.optString("stop_reason") == "max_tokens" && last == "tool_use")) throw cutShort("Claude")
            val content = r.optJSONArray("content") ?: JSONArray()
            val text = StringBuilder(); val calls = mutableListOf<Gemini.Call>()
            for (i in 0 until content.length()) {
                val b = content.getJSONObject(i)
                when (b.optString("type")) {
                    "text" -> text.append(b.optString("text"))
                    "tool_use" -> calls.add(Gemini.Call(b.optString("name"), b.optJSONObject("input") ?: JSONObject(), b.optString("id")))
                }
            }
            val keep = JSONObject().put("role", "assistant").put("content", content)
            if (calls.isEmpty() && text.isBlank()) throw Gemini.Failure("Claude sent back an empty answer (${r.optString("stop_reason")}).")
            return Gemini.Turn(keep, text.toString().trim(), calls, r.optString("stop_reason"))
        }
        override fun results(results: List<Pair<Gemini.Call, String>>) {
            val parts = JSONArray()
            results.forEach { (c, out) -> parts.put(JSONObject().put("type", "tool_result").put("tool_use_id", c.id).put("content", out)) }
            messages.add(JSONObject().put("role", "user").put("content", parts))
        }
    }

    /**
     * Older screen readings within a task are cut to their first line (the same idea as [Gemini.trimScreens]) so long
     * phone tasks stay within limits. Works on both tool-message shapes; returns copies.
     */
    fun trimToolScreens(messages: List<JSONObject>, keep: Int = 2, providerId: String? = null): List<JSONObject> =
        RustBrain.trimToolScreens(messages, keep, providerId) { trimToolScreensKt(messages, keep) }

    internal fun trimToolScreensKt(messages: List<JSONObject>, keep: Int = 2): List<JSONObject> {
        fun isResult(m: JSONObject) = m.optString("role") == "tool" ||
            (m.optString("role") == "user" && m.optJSONArray("content")?.optJSONObject(0)?.optString("type") == "tool_result")
        val idx = messages.indices.filter { isResult(messages[it]) }
        val old = idx.dropLast(keep).toSet()
        if (old.isEmpty()) return messages
        fun cut(s: String): String { val nl = s.indexOf('\n'); return if (nl > 0 && s.length > 300) s.substring(0, nl) + " (older screen reading left out)" else s }
        return messages.mapIndexed { i, m ->
            if (i !in old) m else {
                val c = JSONObject(m.toString())
                if (c.optString("role") == "tool") c.put("content", cut(c.optString("content")))
                else c.optJSONArray("content")?.let { a -> for (k in 0 until a.length()) a.optJSONObject(k)?.let { b -> b.put("content", cut(b.optString("content"))) } }
                c
            }
        }
    }
}
