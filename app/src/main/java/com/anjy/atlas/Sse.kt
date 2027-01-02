package com.anjy.atlas

import org.json.JSONArray
import org.json.JSONObject
import java.io.InputStream

/**
 * Answers that arrive a few words at a time (server-sent events), put back together into exactly what the same service
 * sends in one go, so everything after it stays as it was. The formats were checked against the services' own docs on
 * 30 December 2026: Gemini streamGenerateContent?alt=sse, OpenAI chat.completion.chunk, Claude's message events.
 */
object Sse {
    /** Whether an answer comes as events. A service that ignores the wish to stream sends the whole answer, as always. */
    fun isStream(contentType: String?) = contentType?.contains("event-stream", true) == true

    /**
     * Each event's data, as it arrives, until the stream ends or [each] says it's finished (true): a service may leave the line open after its
     * last word. One that only says "still here" for [quietMs] counts as silent (silence itself is the connection's own time limit).
     */
    fun read(input: InputStream, quietMs: Long = 120_000, each: (String) -> Boolean) {
        val data = StringBuilder(); var finished = false; var heard = System.nanoTime()
        fun give() { if (data.isNotEmpty()) { val d = data.toString(); data.clear(); if (!PING.containsMatchIn(d)) heard = System.nanoTime(); finished = each(d) } }
        input.bufferedReader(Charsets.UTF_8).use { r ->
            while (!finished) {
                val l = r.readLine() ?: break
                if ((System.nanoTime() - heard) / 1_000_000 > quietMs) throw java.net.SocketTimeoutException("nothing but signs of life")
                if (l.isEmpty()) give() else if (l.startsWith("data:")) { if (data.isNotEmpty()) data.append('\n'); data.append(l.substring(5).removePrefix(" ")) }
            }
        }
        if (!finished) give()
    }
    private val PING = Regex("""^\s*\{\s*"type"\s*:\s*"ping"""")

    /** One answer being put together. [text]: its words so far (never the AI's thinking). */
    abstract class Answer {
        protected val words = StringBuilder()
        val text get() = words.toString()
        /** The service said it's finished: without that, the connection broke off in the middle. */
        var over = false; protected set
        abstract fun add(e: JSONObject)
        /** The whole answer, as the service would have sent it in one go. */
        abstract fun whole(): JSONObject
    }

    class Gemini : Answer() {
        private var last = JSONObject(); private val parts = ArrayList<JSONObject>(); private var finish = ""; private var blocked: JSONObject? = null
        override fun add(e: JSONObject) {
            last = e
            e.optJSONObject("promptFeedback")?.let { if (it.optString("blockReason").isNotEmpty()) { blocked = it; over = true } }
            val c = e.optJSONArray("candidates")?.optJSONObject(0) ?: return
            c.optString("finishReason").takeIf { it.isNotEmpty() }?.let { finish = it; over = true }
            val ps = c.optJSONObject("content")?.optJSONArray("parts") ?: return
            for (i in 0 until ps.length()) {
                val p = ps.optJSONObject(i) ?: continue; val before = parts.lastOrNull()
                if (p.has("text") && !p.optBoolean("thought")) words.append(p.optString("text"))
                // plain words join the words before them; a part with a signature stays as it came (Google: never merge those)
                if (before != null && plain(p) && plain(before) && p.optBoolean("thought") == before.optBoolean("thought")) before.put("text", before.optString("text") + p.optString("text"))
                else if (!(plain(p) && p.optString("text").isEmpty())) parts.add(JSONObject(p.toString()))
            }
        }
        private fun plain(p: JSONObject) = p.has("text") && p.keys().asSequence().all { it == "text" || it == "thought" }
        override fun whole(): JSONObject = JSONObject().apply {
            blocked?.let { put("promptFeedback", it) }
            if (blocked == null) put("candidates", JSONArray().put(JSONObject().put("finishReason", finish).put("content", JSONObject().put("role", "model").put("parts", JSONArray(parts)))))
        }
    }

    /** [ready]: may the words so far count, given all of them and whether thinking came in a field of its own ([Thinking.wordsReady])? */
    class OpenAi(private val ready: (String, Boolean) -> Boolean = { _, _ -> true }) : Answer() {
        private val raw = StringBuilder(); private var tags = false; private var open = false; private var apart = false
        /** The AI is thinking, in a field of its own or in the text. */
        var thinking = false; private set
        private val calls = ArrayList<JSONObject>(); private var finish = ""; private var refusal: JSONObject? = null
        override fun add(e: JSONObject) {
            if (e.has("error") && !e.isNull("error")) { refusal = e; over = true; return }
            val c = e.optJSONArray("choices")?.optJSONObject(0) ?: return
            if (c.optJSONObject("error") != null) { refusal = e; over = true; return }
            if (!c.isNull("finish_reason") && c.optString("finish_reason").isNotEmpty()) { finish = c.optString("finish_reason"); over = true }
            val d = c.optJSONObject("delta") ?: return
            if (THOUGHTS.any { k -> !d.isNull(k) && d.optString(k).let { it.isNotEmpty() && it != "[]" } }) { thinking = true; apart = true }   // OpenRouter, NVIDIA; never the answer
            if (!d.isNull("content") && d.optString("content").isNotEmpty()) {
                val new = d.optString("content"); raw.append(new); val end = raw.substring(maxOf(0, raw.length - new.length - 12))
                if (!open) open = ready(raw.toString(), apart)
                // (only an answer with a tag in it is gone over again: a long one comes in thousands of pieces, R34-R10)
                if (open && !tags && '<' !in end) { if (words.length + new.length == raw.length) words.append(new) else { words.setLength(0); words.append(raw) } }
                else {
                    if ("think" in end) { tags = true; if (!open) open = ready(raw.toString(), apart) }
                    val t = if (open) Thinking.answer(raw.toString(), over = false) else ""
                    if (t.isEmpty()) thinking = true
                    words.setLength(0); words.append(t)
                }
            }
            val tc = d.optJSONArray("tool_calls") ?: return
            for (i in 0 until tc.length()) {
                val t = tc.optJSONObject(i) ?: continue; val id = if (t.isNull("id")) "" else t.optString("id")
                // a call's pieces share an index; a service that leaves it out begins each call with a new id
                val at = if (t.has("index")) t.optInt("index") else if (id.isNotEmpty() && calls.none { it.optString("id") == id }) calls.size else maxOf(0, calls.size - 1)
                while (calls.size <= at) calls.add(JSONObject().put("type", "function").put("function", JSONObject().put("name", "").put("arguments", "")))
                val whole = calls[at]; val f = whole.getJSONObject("function")
                for (k in t.keys()) if (k != "index" && k != "function" && !t.isNull(k) && t.opt(k) != "") whole.put(k, t.get(k))   // also a service's own extras, such as a signature
                t.optJSONObject("function")?.let { g ->
                    if (!g.isNull("name") && g.optString("name").isNotEmpty()) f.put("name", g.optString("name"))
                    if (!g.isNull("arguments")) f.put("arguments", f.optString("arguments") + g.optString("arguments"))
                }
            }
        }
        fun done() { over = true }
        override fun whole(): JSONObject = refusal ?: JSONObject().put("choices", JSONArray().put(JSONObject().put("finish_reason", finish)
            .put("message", JSONObject().put("role", "assistant").put("content", raw.toString()).apply { if (calls.isNotEmpty()) put("tool_calls", JSONArray(calls)) })))
    }

    private val THOUGHTS = listOf("reasoning_content", "reasoning", "reasoning_details")

    class Claude : Answer() {
        private val blocks = java.util.TreeMap<Int, JSONObject>(); private val inputs = HashMap<Int, StringBuilder>(); private var stop = ""
        /** An "error" event: what went wrong, as the HTTP status it stands for. */
        var problem: Pair<Int, JSONObject>? = null; private set
        /** A tool call in it was cut short. */
        var broken = false; private set
        override fun add(e: JSONObject) {
            val i = e.optInt("index")
            when (e.optString("type")) {
                "content_block_start" -> e.optJSONObject("content_block")?.let { blocks[i] = it; if (it.optString("type") == "text") words.append(it.optString("text")) }
                "content_block_delta" -> { val d = e.optJSONObject("delta") ?: return; val b = blocks[i] ?: return
                    fun more(k: String) { b.put(k, b.optString(k) + d.optString(k)) }
                    when (d.optString("type")) {
                        "text_delta" -> { more("text"); words.append(d.optString("text")) }
                        "input_json_delta" -> inputs.getOrPut(i) { StringBuilder() }.append(d.optString("partial_json"))
                        "thinking_delta" -> more("thinking")
                        "signature_delta" -> more("signature")
                    } }
                "message_delta" -> e.optJSONObject("delta")?.let { if (!it.isNull("stop_reason")) stop = it.optString("stop_reason") }
                "message_stop" -> over = true
                "error" -> { over = true; problem = when (e.optJSONObject("error")?.optString("type")) { "overloaded_error" -> 529; "rate_limit_error" -> 429; "authentication_error" -> 401; "invalid_request_error" -> 400; else -> 500 } to e }
            }
        }
        override fun whole(): JSONObject {
            // a tool call cut short must never run with half its words, or none (R35-R8)
            for ((i, s) in inputs) if (s.isNotBlank()) try { blocks[i]?.put("input", JSONObject(s.toString())) } catch (_: org.json.JSONException) { broken = true }
            if (stop == "max_tokens" && blocks.values.lastOrNull()?.optString("type") == "tool_use") broken = true
            return JSONObject().put("stop_reason", stop).put("content", JSONArray(blocks.values))
        }
    }
}
