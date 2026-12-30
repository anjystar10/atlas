package com.anjy.atlas

import android.content.Context
import org.json.JSONObject
import java.net.URI

/**
 * Models that think before they answer (King Anjy's is NVIDIA Nemotron 3 Ultra). For a question he asked aloud every
 * second of thinking is silence, so the service is asked to leave it out, only where its own documentation says how
 * (read on 30 December 2026). A model that refuses is asked again without that wish, and it's remembered. What is typed
 * keeps its thinking. And thinking is never shown or spoken as the answer, wherever it arrives.
 */
object Thinking {
    /** What to add to a request for the least thinking, or null when this service hasn't said how: an address we don't know gets no field it may not know. */
    fun least(base: String, model: String): JSONObject? {
        val host = host(base)
        return when {
            // openrouter.ai/docs: "effort": "none" disables reasoning entirely; a model that must think refuses it
            host == "openrouter.ai" -> JSONObject().put("reasoning", JSONObject().put("effort", "none"))
            // docs.api.nvidia.com, Nemotron 3 Ultra: chat_template_kwargs {"enable_thinking": false}
            host == "integrate.api.nvidia.com" && model.contains("nemotron-3", true) -> JSONObject().put("chat_template_kwargs", JSONObject().put("enable_thinking", false))
            else -> null
        }
    }

    private fun host(base: String) = try { URI(base).takeIf { it.scheme.equals("https", true) }?.host?.lowercase() } catch (_: Exception) { null } ?: ""

    // ---- what each model turned out to be like (the same rules as the PC's thinking.js; tools/voice-stream.json holds both to them)

    private val NAMED = Regex("""\breasoning(?:[._ ]effort)?\b|\bthinking\b|\b(?:enable_thinking|chat_template(?:_kwargs)?)\b""", RegexOption.IGNORE_CASE)
    private val TOKENS = Regex("reasoning[ _]tokens?", RegexOption.IGNORE_CASE)
    private val NO = Regex("""\b(?:not|cannot|can't|doesn't|isn't|un(?:supported|known|recogni[sz]ed|expected)|invalid|mandatory|required|must|extra|forbidden)\b""", RegexOption.IGNORE_CASE)
    /** One part of [said] names the setting and says no to it ("context length exceeded; reasoning tokens 0" doesn't, R34-R17). */
    private fun saysNo(said: String) = said.replace(TOKENS, "").split(Regex("""[;\n]|\.\s""")).any { NAMED.containsMatchIn(it) && NO.containsMatchIn(it) }
    private val MESSAGE = Regex(""""(?:message|detail)"\s*:\s*"((?:[^"\\]|\\.)*)""")
    /**
     * Did the service turn the setting itself down, by name? Of its answer ([body]) only the message is read (and, behind OpenRouter, the host's own),
     * not the names of the fields around it (R34-R14). Anything else that went wrong once says nothing about the model (R34-R4).
     */
    fun refuses(body: String?): Boolean {
        val text = body ?: ""; if (!text.trimStart().startsWith("{")) return saysNo(text)
        val said = try {
            val o = JSONObject(text); val e = o.optJSONObject("error") ?: o
            listOf(o.opt("error"), e.opt("message"), e.optJSONObject("metadata")?.opt("raw"), o.opt("detail"), o.optJSONArray("detail")?.optJSONObject(0)?.let { it.optString("msg") + " " + it.opt("loc") }).filterIsInstance<String>().joinToString("\n")
        } catch (_: org.json.JSONException) { MESSAGE.find(text)?.groupValues?.get(1) ?: "" }
        return saysNo(said)
    }
    /** A model that wouldn't go without thinking: [misses] in a row, or [until] when it isn't asked again (0: it is). */
    class Miss(val misses: Int, val until: Long = 0)
    private const val DAY = 24 * 3_600_000L; private const val MISSES = 3
    fun mustThink(was: Miss?, now: Long) = was != null && now < was.until
    /** A refusal by name counts at once, any other failure after three in a row; it's forgotten after a day. */
    fun afterMiss(was: Miss?, named: Boolean, now: Long): Miss { val n = if (named) MISSES else (was?.takeIf { it.until == 0L }?.misses ?: 0) + 1; return if (n >= MISSES) Miss(0, now + DAY) else Miss(n) }

    private val THINKERS = Regex("""nemotron|deepseek|r1\b|qwq|qwen-?3|think|reason|glm|magistral|minimax|kimi|gpt-oss|gemma-?4""", RegexOption.IGNORE_CASE)
    /** Models known to think, by name. Until it has been seen how such a model's thinking arrives here, its first words are held back once. */
    fun thinker(model: String) = THINKERS.containsMatchIn(model)
    /** How a model's thinking arrives: in the [text] itself ([clean]: answers in a row without any), or never there. */
    class Form(val text: Boolean, val clean: Int = 0)
    /** [marked]: this finished answer had some in its text. */
    fun afterAnswer(was: Form?, marked: Boolean) = if (marked) Form(true) else if (was != null && was.text && was.clean < 4) Form(true, was.clean + 1) else Form(false)
    /** May the words so far be shown and said? [apart]: this answer's thinking came in a field of its own. */
    fun wordsReady(was: Form?, model: String, text: String, apart: Boolean) = "</think>" in text || (if (was != null) !was.text else apart || !thinker(model))

    /** Kept by service and model, nothing else. */
    internal fun name(base: String, model: String) = host(base) + "|" + model.trim()
    /** What is known of the models, and where it's kept. */
    open class Memory {
        private var all: JSONObject? = null
        protected open fun read(): String? = null
        protected open fun write(s: String) {}
        @Synchronized private fun at(kind: String, id: String): JSONObject? { val a = all ?: (try { JSONObject(read() ?: "{}") } catch (_: Exception) { JSONObject() }).also { all = it }; return a.optJSONObject("$kind $id") }
        @Synchronized private fun put(kind: String, id: String, v: JSONObject?) {
            if (at(kind, id)?.toString() == v?.toString()) return
            val a = all!!; a.remove("$kind $id"); if (v != null) a.put("$kind $id", v)
            for (k in a.keys().asSequence().toList().dropLast(60)) a.remove(k)
            write(a.toString())
        }
        fun miss(id: String) = at("miss", id)?.let { Miss(it.optInt("misses"), it.optLong("until")) }
        fun miss(id: String, m: Miss?) = put("miss", id, m?.let { JSONObject().put("misses", it.misses).put("until", it.until) })
        fun form(id: String) = at("form", id)?.let { Form(it.optBoolean("text"), it.optInt("clean")) }
        fun form(id: String, f: Form) = put("form", id, JSONObject().put("text", f.text).put("clean", f.clean))
    }
    @Volatile private var kept: Memory? = null
    private fun memory(ctx: Context): Memory = kept ?: ctx.applicationContext.let { a -> object : Memory() {
        override fun read() = Store.getString(a, "thinking_models")
        override fun write(s: String) = Store.putString(a, "thinking_models", s)
    } }.also { kept = it }

    /** Sets [s] up for one request: [spoken] asks for the least thinking, unless this model refused that lately. */
    fun prepare(ctx: Context, s: Providers.Session, spoken: Boolean) { (s as? Providers.OpenAiSession)?.let { it.memory = memory(ctx); it.quick = spoken } }

    private val CLOSED = Regex("""<think(?:ing)?>[\s\S]*?</think(?:ing)?>\s*""")
    private val OPEN = Regex("""<think(?:ing)?>"""); private val END = Regex("""</think(?:ing)?>\s*""")
    private val HALF = Regex("""</?[a-z]{0,8}$""")
    /**
     * The answer in [raw], a reply as far as it's written, without the thinking some hosts leave in it: "<think>…</think>", or only the
     * closing tag (their template opens it itself). [over]: [raw] is all of it.
     */
    fun answer(raw: String, over: Boolean = true): String {
        var t = CLOSED.replace(raw, "")
        END.findAll(t).lastOrNull()?.let { t = t.substring(it.range.last + 1) }
        OPEN.find(t)?.let { t = t.substring(0, it.range.first) }
        if (!over) HALF.find(t)?.let { h -> if ("<think>".startsWith(h.value) || "<thinking>".startsWith(h.value) || "</think>".startsWith(h.value) || "</thinking>".startsWith(h.value)) t = t.substring(0, h.range.first) }
        return if (t.length == raw.length) t else t.trimStart()
    }
}
