package com.anjy.atlas

import android.content.Context
import org.json.JSONObject
import java.net.URI
import java.util.concurrent.ConcurrentHashMap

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

    // ---- what each model turned out to be like, kept (names of models only)
    private const val KEY = "thinking_models"
    private val known = ConcurrentHashMap.newKeySet<String>()
    @Volatile private var loaded = false
    private fun load(ctx: Context) { if (!loaded) { Store.getString(ctx, KEY)?.split('\n')?.filter { it.isNotEmpty() }?.let { known.addAll(it) }; loaded = true } }
    private const val DAY = 24 * 3_600_000L
    /** Each line: when it was seen, then what. It counts for a day: a model may change, and a mistake here would bring the wait back for good (R34-R4). */
    private fun note(ctx: Context, what: String) { known.removeAll { it.substringAfter(' ') == what }; known.add("${System.currentTimeMillis()} $what"); Store.putString(ctx, KEY, known.filter(::fresh).takeLast(60).joinToString("\n")) }
    internal fun fresh(line: String, now: Long = System.currentTimeMillis()) = now - (line.substringBefore(' ').toLongOrNull() ?: 0L) in 0..DAY
    private fun knows(what: String) = known.any { it.substringAfter(' ') == what && fresh(it) }
    private val NAMED = Regex("reasoning|thinking|chat_template", RegexOption.IGNORE_CASE)
    /** Whether a refusal says that thinking was what it was about. */
    fun refused(message: String?) = NAMED.containsMatchIn(message ?: "")
    internal fun name(base: String, model: String) = host(base) + "|" + model.trim()

    /** Sets [s] up for one request: [spoken] asks for the least thinking, unless this model refused that before. */
    fun prepare(ctx: Context, s: Providers.Session, spoken: Boolean) {
        val o = s as? Providers.OpenAiSession ?: return
        load(ctx); val n = name(o.base, o.model)
        if (spoken && !knows("no $n")) o.less = least(o.base, o.model)
        o.bare = knows("bare $n")
        o.learned = { what -> note(ctx, "$what $n") }
    }

    private val CLOSED = Regex("""<think(?:ing)?>[\s\S]*?</think(?:ing)?>\s*""")
    private val OPEN = Regex("""<think(?:ing)?>"""); private val END = Regex("""</think(?:ing)?>\s*""")
    private val HALF = Regex("""</?[a-z]{0,8}$""")
    /**
     * The answer in [raw], a reply as far as it's written, without the thinking some hosts leave in it: "<think>…</think>", or only the
     * closing tag (their template opens it itself). [bare]: this model does that, so nothing counts until the tag has come. [over]: [raw] is all of it.
     */
    fun answer(raw: String, bare: Boolean = false, over: Boolean = true): String {
        var t = CLOSED.replace(raw, "")
        END.findAll(t).lastOrNull()?.let { t = t.substring(it.range.last + 1) } ?: if (bare && !over && !CLOSED.containsMatchIn(raw)) return "" else Unit
        OPEN.find(t)?.let { t = t.substring(0, it.range.first) }
        if (!over) HALF.find(t)?.let { h -> if ("<think>".startsWith(h.value) || "<thinking>".startsWith(h.value) || "</think>".startsWith(h.value) || "</thinking>".startsWith(h.value)) t = t.substring(0, h.range.first) }
        return if (t.length == raw.length) t else t.trimStart()
    }
    /** Only the closing tag is there. */
    fun isBare(raw: String) = END.find(raw)?.let { e -> OPEN.find(raw)?.let { it.range.first > e.range.first } ?: true } ?: false
}
