package com.anjy.atlas

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URLDecoder

/**
 * A service that turns a request down sometimes quotes the key it was sent ("Incorrect API key provided: …"). That
 * sentence is shown in the chat, saved, synced and logged, so the key must be out of it first. [KeyRouter.scrubKeys] knows
 * keys by their shape (sk-…, AIza…), but Mistral's, Cohere's and most custom services' keys have no telling shape. Here
 * the exact key that was sent is known, so that text is what gets replaced with [key] (review P3-R20):
 * - [mask]: for an error text. The whole key in any form it may come back in (as it is, URL-encoded, with JSON's "\/", in
 *   another case, after "Bearer "), and pieces of it: cut short, "abcd…wxyz", "ending in wxyz".
 * - [maskExact]: for an answer that worked, where only a whole, long key is worth looking for.
 * - [secretsIn]: what in a request is secret. [cleanSaved]: a saved JSON file from an older Atlas.
 *
 * The same rules as the PC's desktop/renderer/keyecho.js; tools/key-echo-fixtures.json holds both to the same answers.
 */
object KeyEcho {
    const val MASK = "[key]"
    /** Shorter than this isn't treated as a secret at all; shorter than WORDY only counts as a word of its own. */
    private const val LEAST = 4
    private const val WORDY = 8
    /** A key at least this long is also looked for in pieces; a piece this long (PIECE) is enough by itself. */
    private const val PIECES_FROM = 12
    private const val PIECE = 8
    /** In an answer that worked, and in saved chats, only whole keys this long are replaced: "local" may be a word. */
    private const val LONG = 16

    private fun alnum(c: Char?) = c != null && (c in 'A'..'Z' || c in 'a'..'z' || c in '0'..'9')
    /** Every byte that isn't a letter, digit or - _ . ~ as %XX (the strictest URL encoding; hex is matched in either case). */
    private fun pct(s: String) = s.toByteArray(Charsets.UTF_8).joinToString("") { b ->
        val c = (b.toInt() and 0xFF).toChar()
        if (alnum(c) || c in "_.~-") c.toString() else "%%%02X".format(b.toInt() and 0xFF)
    }
    private fun unpct(s: String) = try { URLDecoder.decode(s, "UTF-8") } catch (_: IllegalArgumentException) { s }

    private val LONGEST = compareByDescending<String> { it.length }.thenBy { it }
    private val SCHEME = Regex("^(bearer|basic|token|apikey|api-key|key|bot)\\s+(.+)$", RegexOption.IGNORE_CASE)

    /** The secrets themselves: trimmed, without "Bearer " before them, and the password out of a "Basic …" header. */
    private fun cores(secrets: Collection<String?>): List<String> {
        val out = LinkedHashSet<String>()
        for (s in secrets) {
            val raw = (s ?: "").trim()
            val m = SCHEME.find(raw)
            val core = m?.groupValues?.get(2)?.trim() ?: raw
            out.add(core)
            if (m != null && m.groupValues[1].equals("basic", true)) try {
                val plain = String(java.util.Base64.getDecoder().decode(core), Charsets.ISO_8859_1)
                val at = plain.indexOf(':')
                if (at >= 0) { out.add(plain); out.add(plain.substring(at + 1).ifEmpty { plain.substring(0, at) }) }
            } catch (_: IllegalArgumentException) {}
        }
        return out.filter { it.length >= LEAST }.sortedWith(LONGEST)
    }
    private fun formsOf(core: String) = listOf(core, pct(core), core.replace("/", "\\/")).distinct()

    private fun whole(text: String, list: List<String>, least: Int): String {
        var t = text
        for (f in list.filter { it.length >= least }.flatMap { formsOf(it) }.distinct().sortedWith(LONGEST)) {
            val e = Regex.escape(f)
            t = Regex(if (f.length < WORDY) "(?<![A-Za-z0-9])$e(?![A-Za-z0-9])" else e, RegexOption.IGNORE_CASE).replace(t) { MASK }
        }
        return t
    }

    private val GAP = Regex("(?:\\[?(?:\\.{2,}|\u2026)\\]?|\\*+|\u2022+|[xX]{4,}|\\#{3,})+")
    /** "abcd…wxyz", "abcd****wxyz", "...wxyz": what stands on either side of the gap, when it's the key's own start or end. */
    private fun gaps(text: String, key: String): String {
        val out = StringBuilder(); var last = 0; var from = 0
        while (true) {
            val m = GAP.find(text, from) ?: break
            val s = m.range.first; val e = m.range.last + 1
            from = e
            val head = (minOf(key.length, s - last) downTo 2).firstOrNull { n -> key.startsWith(text.substring(s - n, s)) && !alnum(text.getOrNull(s - n - 1)) } ?: 0
            val tail = (minOf(key.length, text.length - e) downTo 2).firstOrNull { n -> key.endsWith(text.substring(e, e + n)) && !alnum(text.getOrNull(e + n)) } ?: 0
            if (!(head > 0 && tail > 0) && maxOf(head, tail) < 4) continue
            out.append(text, last, s - head).append(MASK); last = e + tail; from = last
        }
        return out.append(text, last, text.length).toString()
    }

    private val NAMED = Regex("\\b(ending|ends|end|last|starting|starts|begins|beginning|prefix|suffix|key|token|secret|password|provided|credentials?)\\b" +
        "([^A-Za-z0-9]{0,4}(?:(?:in|with|is|are|was|of|by|characters?|digits?|four|4)\\b[^A-Za-z0-9]{1,4}){0,3})([A-Za-z0-9_-]{4,})", RegexOption.IGNORE_CASE)
    /** "ending in wxyz", "the key abcd": a short piece named as one, when it is the key's own start or end. */
    private fun named(text: String, key: String): String {
        val out = StringBuilder(); var last = 0; var from = 0
        while (true) {
            val m = NAMED.find(text, from) ?: break
            val piece = m.groupValues[3]
            val at = m.range.first + m.groupValues[1].length + m.groupValues[2].length
            if (!key.startsWith(piece) && !key.endsWith(piece)) { from = m.range.first + m.groupValues[1].length; continue }
            out.append(text, last, at).append(MASK); last = at + piece.length; from = last
        }
        return out.append(text, last, text.length).toString()
    }

    /** Any run of PIECE or more characters that is part of the key: a key that was cut in part. */
    private fun runs(text: String, key: String): String {
        if (key.length < PIECE) return text
        val grams = (0..key.length - PIECE).mapTo(HashSet()) { key.substring(it, it + PIECE) }
        val out = StringBuilder(); var last = 0; var i = 0
        while (i + PIECE <= text.length) {
            if (text.substring(i, i + PIECE) !in grams) { i++; continue }
            var e = i + PIECE; while (e < text.length && key.contains(text.substring(i, e + 1))) e++
            out.append(text, last, i).append(MASK); last = e; i = e
        }
        return out.append(text, last, text.length).toString()
    }

    /** An error text with every trace of [secrets] out of it. Mask first, shorten after: a cut key is harder to recognise. */
    fun mask(text: String?, secrets: Collection<String?>): String {
        var t = text ?: ""
        val list = cores(secrets)
        if (t.isEmpty() || list.isEmpty()) return t
        t = whole(t, list, LEAST)
        for (c in list) if (c.length >= PIECES_FROM) for (f in formsOf(c)) t = runs(named(gaps(t, f), f), f)
        return t
    }

    /** An answer that worked, with whole keys out of it (a service that shows back the request it got). */
    fun maskExact(text: String?, secrets: Collection<String?>): String = (text ?: "").let { if (it.isEmpty()) it else whole(it, cores(secrets), LONG) }

    /** [e] and what caused it, for the phone's own log (logcat), with [secrets] out of every message in it. */
    fun trace(e: Throwable, secrets: Collection<String?>): String = mask(e.stackTraceToString(), secrets)

    private val SECRET_NAME = Regex("auth|key|token|secret|pass|cookie|credential|session|signature|\\bsig\\b", RegexOption.IGNORE_CASE)
    private val PLAIN_NAME = Regex("(accept.*|content-.*|user-agent|referer|origin|host|http-referer|x-title)", RegexOption.IGNORE_CASE)
    private val NOT_A_TOKEN = Regex("\\s|\\\\|://|^/")
    private val USERINFO = Regex("^[a-z][a-z0-9+.-]*://([^/?#@]*)@", RegexOption.IGNORE_CASE)
    /**
     * What is secret in a request: headers named like one (or holding a long mixed value, for a service's own header name),
     * and in the address a password or a key in the query.
     */
    fun secretsIn(url: String?, headers: Map<String, String>): List<String> {
        val out = mutableListOf<String>()
        for ((k, v) in headers) {
            if (PLAIN_NAME.matches(k)) continue
            if (k.contains("cookie", true)) v.split(';').map { it.substring(it.indexOf('=') + 1).trim() }.filter { it.length >= PIECE }.forEach { out.add(it) }
            else if (SECRET_NAME.containsMatchIn(k) || (v.length >= 20 && !NOT_A_TOKEN.containsMatchIn(v) && v.any { it in '0'..'9' } && v.any { it in 'a'..'z' || it in 'A'..'Z' })) out.add(v)
        }
        val u = url ?: ""
        USERINFO.find(u)?.let { val who = it.groupValues[1]; out.add(unpct(if (':' in who) who.substringAfter(':') else who)) }
        if ('?' in u) for (part in u.substringAfter('?').substringBefore('#').split('&')) {
            val at = part.indexOf('=')
            if (at > 0 && SECRET_NAME.containsMatchIn(part.substring(0, at))) out.add(unpct(part.substring(at + 1)))
        }
        return out.filter { it.isNotBlank() }
    }

    /**
     * Sets a header that carries a key. Android's network code refuses a character it can't send, such as a "…" that came
     * along when the key was pasted, and quotes the whole header value in that error; [fail] gets the plain words instead.
     */
    fun header(con: HttpURLConnection, name: String, value: String, fail: (String) -> Exception = { IllegalArgumentException(it) }) {
        try { con.setRequestProperty(name, value) } catch (_: IllegalArgumentException) { throw fail("has a character in it that can't be sent. Paste it again in Me.") }
    }

    /**
     * A saved JSON file (a chat, the bots' journal) as an older Atlas may have left it: a whole key quoted in a reply, a
     * step or a report becomes [key]. The user's own messages stay as he wrote them, and a file with no key in it, or one
     * that isn't JSON, comes back untouched.
     */
    fun cleanSaved(text: String, keys: Collection<String?>): String {
        val list = cores(keys)
        if (list.isEmpty() || whole(text, list, LONG) == text) return text
        fun walk(v: Any?): Any? = when (v) {
            is String -> whole(v, list, LONG)
            is JSONArray -> { for (i in 0 until v.length()) v.put(i, walk(v.get(i))); v }
            is JSONObject -> { if (v.opt("user") != true && v.opt("from") != "user") for (k in v.keys().asSequence().toList()) v.put(k, walk(v.get(k))); v }
            else -> v
        }
        return try { walk(if (text.trimStart().startsWith("[")) JSONArray(text) else JSONObject(text)).toString() } catch (_: org.json.JSONException) { text }
    }
    /** [cleanSaved] with the AI keys on this phone. Any trouble reading them leaves the file as it was. */
    fun cleanSaved(ctx: Context, text: String): String = try { cleanSaved(text, Providers.everyKey(ctx)) } catch (_: Exception) { text }
}
