package com.anjy.atlas

import org.json.JSONArray
import org.json.JSONObject
import java.io.IOException
import java.net.HttpURLConnection
import java.net.SocketTimeoutException
import java.net.URL
import java.net.UnknownHostException

/**
 * Atlas's online brain: Google's Gemini API (generateContent, REST), called with the user's own key.
 * Request building and response reading are plain functions so they're unit-tested without a network.
 */
object Gemini {
    const val DEFAULT_MODEL = "gemini-3.8-flash"
    const val ENDPOINT = "https://generativelanguage.googleapis.com/v1beta/models/"

    /** A reply from one call: the model's turn exactly as sent (thought signatures included), its words, and its tool calls. */
    /** [thoughtInText]: some of the model's thinking stood in its words; it's out of [text] ([Thinking]). */
    class Turn(val content: JSONObject, val text: String, val calls: List<Call>, val finish: String, val thoughtInText: Boolean = false)
    class Call(val name: String, val args: JSONObject, val id: String?)

    /** Something went wrong talking to Gemini. [offline] means the phone couldn't reach it at all. */
    /** [retryAfterMs]: how long the service asked us to wait before trying again (0 if it didn't say). */
    /** [body]: the service's own answer, to look into; it may quote a key, so it's never shown, kept or logged. */
    /** [empty]: the answer came but had nothing in it; true when all it held was the model's thinking. */
    class Failure(message: String, val offline: Boolean = false, val code: Int = 0, val retryAfterMs: Long = 0, val body: String = "", val empty: Boolean? = null) : Exception(message)

    fun request(system: String, contents: List<JSONObject>, tools: JSONArray, model: String): JSONObject =
        RustBrain.geminiRequest(system, contents, tools, model) { requestKt(system, contents, tools, model) }

    internal fun requestKt(system: String, contents: List<JSONObject>, tools: JSONArray, model: String): JSONObject = JSONObject().apply {
        put("systemInstruction", JSONObject().put("parts", JSONArray().put(JSONObject().put("text", system))))
        put("contents", JSONArray().apply { contents.forEach { put(it) } })
        put("tools", JSONArray().put(JSONObject().put("functionDeclarations", tools)))
        // Gemini 3 models think before answering; "low" keeps replies quick. Older models don't take this setting.
        if (model.startsWith("gemini-3")) put("generationConfig", JSONObject().put("thinkingConfig", JSONObject().put("thinkingLevel", "low")))
        // Google's adjustable content filters at their most open setting (the user's choice); the model's own limits still apply
        put("safetySettings", JSONArray().apply {
            for (c in listOf("HARM_CATEGORY_HARASSMENT", "HARM_CATEGORY_HATE_SPEECH", "HARM_CATEGORY_SEXUALLY_EXPLICIT", "HARM_CATEGORY_DANGEROUS_CONTENT"))
                put(JSONObject().put("category", c).put("threshold", "BLOCK_NONE"))
        })
    }

    fun userText(text: String): JSONObject =
        JSONObject().put("role", "user").put("parts", JSONArray().put(JSONObject().put("text", text)))

    fun modelText(text: String): JSONObject =
        JSONObject().put("role", "model").put("parts", JSONArray().put(JSONObject().put("text", text)))

    /** The answers to the model's tool calls, in the order it asked, as one user turn. */
    fun toolResults(results: List<Pair<Call, String>>): JSONObject {
        val parts = JSONArray()
        results.forEach { (c, out) ->
            val fr = JSONObject().put("name", c.name).put("response", JSONObject().put("result", out))
            if (c.id != null) fr.put("id", c.id)
            parts.put(JSONObject().put("functionResponse", fr))
        }
        return JSONObject().put("role", "user").put("parts", parts)
    }

    /**
     * Every action returns a full reading of the screen, and the whole task is sent with each step. Only the latest
     * [keep] readings are useful: older ones are cut to their first line ("Tapped “Send”."), which keeps long tasks
     * within the free tier's limits. Returns a new list; the turns themselves aren't changed.
     */
    fun trimScreens(contents: List<JSONObject>, keep: Int = 2): List<JSONObject> =
        RustBrain.geminiTrimScreens(contents, keep) { trimScreensKt(contents, keep) }

    internal fun trimScreensKt(contents: List<JSONObject>, keep: Int = 2): List<JSONObject> {
        val withResults = contents.indices.filter { i -> contents[i].optJSONArray("parts")?.let { p -> (0 until p.length()).any { p.optJSONObject(it)?.has("functionResponse") == true } } == true }
        val old = withResults.dropLast(keep).toSet()
        if (old.isEmpty()) return contents
        return contents.mapIndexed { i, c ->
            if (i !in old) c else {
                val copy = JSONObject(c.toString())
                val parts = copy.getJSONArray("parts")
                for (k in 0 until parts.length()) {
                    val resp = parts.optJSONObject(k)?.optJSONObject("functionResponse")?.optJSONObject("response") ?: continue
                    val r = resp.optString("result")
                    val nl = r.indexOf('\n')
                    if (nl > 0 && r.length > 300) resp.put("result", r.substring(0, nl) + " (older screen reading left out)")
                }
                copy
            }
        }
    }

    /** Reads a generateContent response. Throws [Failure] when there's no usable answer. */
    fun parse(body: JSONObject): Turn =
        RustBrain.geminiParse(body) { parseKt(body) }

    internal fun parseKt(body: JSONObject): Turn {
        body.optJSONObject("promptFeedback")?.optString("blockReason")?.takeIf { it.isNotEmpty() }?.let {
            throw Failure("Gemini refused that message ($it).")
        }
        val cands = body.optJSONArray("candidates")
        if (cands == null || cands.length() == 0) throw Failure("Gemini sent back an empty answer.")
        val cand = cands.getJSONObject(0)
        val finish = cand.optString("finishReason", "")
        val content = cand.optJSONObject("content") ?: JSONObject().put("role", "model").put("parts", JSONArray())
        if (!content.has("role")) content.put("role", "model")
        val parts = content.optJSONArray("parts") ?: JSONArray().also { content.put("parts", it) }
        val text = StringBuilder()
        val calls = mutableListOf<Call>()
        for (i in 0 until parts.length()) {
            val p = parts.optJSONObject(i) ?: continue
            if (p.optBoolean("thought", false)) continue
            p.optJSONObject("functionCall")?.let { fc ->
                calls.add(Call(fc.optString("name"), fc.optJSONObject("args") ?: JSONObject(), fc.optString("id").takeIf { it.isNotEmpty() }))
            }
            if (p.has("text")) text.append(p.optString("text"))
        }
        if (calls.isEmpty() && text.isBlank()) {
            throw Failure(when (finish) {
                "SAFETY", "PROHIBITED_CONTENT", "BLOCKLIST", "SPII" -> "Gemini wouldn't answer that one."
                "MAX_TOKENS" -> "Gemini ran out of room before answering."
                "MALFORMED_FUNCTION_CALL" -> "Gemini got muddled calling a tool. Try asking again."
                else -> "Gemini sent back an empty answer${if (finish.isNotEmpty()) " ($finish)" else ""}."
            })
        }
        return Turn(content, text.toString().trim(), calls, finish)
    }

    /** Turns an error body into one plain sentence. */
    fun explain(code: Int, body: String, now: Long = System.currentTimeMillis(), secrets: List<String> = emptyList()): String =
        KeyEcho.mask(body, secrets).let { b -> KeyEcho.mask(RustBrain.geminiExplain(code, b, now, com.anjy.atlas.core.Engine.zone.id) { explainKt(code, b, now, secrets) }, secrets) }

    /** [secrets]: the key that was sent, taken out word for word ([KeyEcho], review P3-R20). */
    internal fun explainKt(code: Int, body: String, now: Long = System.currentTimeMillis(), secrets: List<String> = emptyList()): String {
        val msg = KeyEcho.mask(try { JSONObject(body).optJSONObject("error")?.optString("message").orEmpty() } catch (_: Exception) { "" }, secrets)
        val daily = if (code == 429) KeyRouter.dailyResetMsKt(body, now) else 0L
        if (daily > 0) return "Today's free Gemini limit is used up for this key. It resets at ${com.anjy.atlas.core.When.fmtLong(now + daily, com.anjy.atlas.core.Engine.zone).substringAfter(", ")} your time (midnight Pacific time)."
        return KeyRouter.scrubKeysKt(when (code) {   // no piece of a key the service quoted (review R12)
            400 -> if (msg.contains("API key", true)) "That Gemini key isn't valid. Check it in Me." else "Gemini didn't accept the request: ${msg.ifBlank { "bad request" }.take(180)}"
            401, 403 -> "Gemini turned the key down: ${msg.ifBlank { "permission denied" }.take(160)}"
            404 -> "Gemini doesn't know the model name set in Me: ${msg.take(160)}"
            429 -> "The free Gemini limit is used up for now. Wait a minute and try again."
            in 500..599 -> "Gemini is having trouble right now ($code). Try again shortly."
            else -> "Gemini error $code: ${msg.ifBlank { KeyEcho.mask(body, secrets) }.take(160)}"
        })
    }

    /**
     * Where requests go. Always Google, except that the emulator test may point it at a stand-in running on the
     * same phone (127.0.0.1 only, so a key can never be sent anywhere else).
     */
    fun endpoint(override: String?): String =
        RustBrain.geminiEndpoint(override) { endpointKt(override) }

    internal fun endpointKt(override: String?): String = override?.takeIf { it.startsWith("http://127.0.0.1:") } ?: ENDPOINT

    /** One call to generateContent. Network work: never call on the main thread. [onText]: the words so far, as they're written. */
    fun call(key: String, model: String, req: JSONObject, endpoint: String = ENDPOINT, onText: ((String) -> Unit)? = null): Turn {
        val system = req.optJSONObject("systemInstruction")?.optJSONArray("parts")?.optJSONObject(0)?.optString("text") ?: ""
        val contentsArr = req.optJSONArray("contents") ?: JSONArray()
        val contents = List(contentsArr.length()) { contentsArr.getJSONObject(it) }
        val tools = req.optJSONArray("tools")?.optJSONObject(0)?.optJSONArray("functionDeclarations") ?: JSONArray()
        return RustBrain.callTurn(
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
        ) { callKt(key, model, req, endpoint, onText) }
    }

    internal fun callKt(key: String, model: String, req: JSONObject, endpoint: String = ENDPOINT, onText: ((String) -> Unit)? = null): Turn {
        val url = URL(endpoint + model.trim() + if (onText == null) ":generateContent" else ":streamGenerateContent?alt=sse")
        val con = try { url.openConnection() as HttpURLConnection } catch (e: IOException) { throw Failure("Couldn't reach Gemini.", offline = true) }
        try {
            con.requestMethod = "POST"
            con.connectTimeout = 15_000; con.readTimeout = 120_000
            con.doOutput = true
            con.setRequestProperty("Content-Type", "application/json; charset=utf-8")
            KeyEcho.header(con, "x-goog-api-key", key.trim()) { Failure("That Gemini key isn't valid: it $it", code = 400) }
            val bytes = req.toString().toByteArray(Charsets.UTF_8); val trip = Fast.trip?.takeIf { onText != null && it.wait < 0 }
            val t0 = System.nanoTime(); con.connect(); val t1 = System.nanoTime()
            con.outputStream.use { it.write(bytes) }
            val code = con.responseCode
            trip?.let { it.open = (t1 - t0) / 1_000_000; it.wait = (System.nanoTime() - t1) / 1_000_000; it.bytes = bytes.size.toLong() }
            if (code in 200..299 && onText != null && Sse.isStream(con.contentType)) {
                val a = Sse.Gemini()
                Sse.read(con.inputStream) { d ->
                    val e = try { JSONObject(d) } catch (_: Exception) { return@read false }
                    e.optJSONObject("error")?.let { x -> val c = x.optInt("code", 500); throw Failure(explainKt(c, d, secrets = listOf(key)), code = c, retryAfterMs = KeyRouter.retryHintKt(d, null)) }
                    val had = a.text.length; a.add(e); if (a.text.length > had) onText(a.text)
                    a.over
                }
                if (!a.over) throw Failure("Gemini's answer broke off.", code = 502)
                return parseKt(a.whole())
            }
            val stream = if (code in 200..299) con.inputStream else con.errorStream
            val body = stream?.use { String(it.readBytes(), Charsets.UTF_8) } ?: ""
            if (code !in 200..299) {
                // the daily limit's own wait (until it resets), not the misleading "retryDelay" that comes with it
                val wait = KeyRouter.dailyResetMsKt(body, System.currentTimeMillis()).takeIf { code == 429 && it > 0 } ?: KeyRouter.retryHintKt(body, con.getHeaderField("retry-after"))
                throw Failure(explainKt(code, body, secrets = listOf(key)), code = code, retryAfterMs = wait)
            }
            // a page that isn't JSON (a network's sign-in page, a proxy) is said plainly, not shown as a parser error
            val json = try { JSONObject(body) } catch (_: Exception) { throw Failure("Gemini sent back something unreadable.") }
            return parseKt(json)
        } catch (e: Failure) { throw e
        } catch (e: UnknownHostException) { throw Failure("No internet connection.", offline = true)
        } catch (e: SocketTimeoutException) { throw Failure("Gemini took too long to answer.", offline = true)
        } catch (e: IOException) { throw Failure("Couldn't reach Gemini: ${KeyEcho.mask(e.message ?: e.javaClass.simpleName, listOf(key))}", offline = true)
        } finally { con.disconnect() }
    }
}
