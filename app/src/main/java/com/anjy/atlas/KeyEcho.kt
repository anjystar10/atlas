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
 * - [mask]: for an error text. The whole key in any form it may come back in (as it is, URL-encoded, with JSON's or HTML's
 *   escapes, in groups of four, inside base64, after "Bearer "), and pieces of it: cut short, "abcd…wxyz", "ending in
 *   wxyz". Capitals never matter. Only the first LIMIT characters are kept.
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
    /** An error is cut here: nobody reads further, and a hostile answer must not keep the app busy (review R24-R7). */
    private const val LIMIT = 64 * 1024
    /** What stands beside a gap ("abcd…") is looked at this far; longer pieces are found by themselves. */
    private const val BESIDE = 64

    private fun alnum(c: Char?) = c != null && (c in 'A'..'Z' || c in 'a'..'z' || c in '0'..'9')
    /** Small letters for A-Z only, so a text never changes its length. */
    private fun lower(s: String) = String(CharArray(s.length) { i -> s[i].let { if (it in 'A'..'Z') it + 32 else it } })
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
    private val HTML = mapOf('&' to "&amp;", '<' to "&lt;", '>' to "&gt;", '"' to "&quot;", '\'' to "&#39;")
    /** The ways a service writes the same key: as it is, in a web address, in JSON (three habits), on an HTML page. */
    private fun formsOf(core: String): List<String> {
        val json = core.replace("\\", "\\\\").replace("\"", "\\\"")
        return listOf(core, pct(core), core.replace("/", "\\/"), json, json.replace("/", "\\/"),
            json.map { if (it in "&<>") "\\u00%02x".format(it.code) else it.toString() }.joinToString(""), core.map { HTML[it] ?: it.toString() }.joinToString("")).distinct()
    }

    private fun whole(text: String, list: List<String>, least: Int): String {
        var t = text
        for (f in list.filter { it.length >= least }.flatMap { formsOf(it) }.distinct().sortedWith(LONGEST)) {
            val e = Regex.escape(f)
            t = Regex(if (f.length < WORDY) "(?<![A-Za-z0-9])$e(?![A-Za-z0-9])" else e, RegexOption.IGNORE_CASE).replace(t) { MASK }
        }
        return t
    }

    /** The key in groups of four, as app passwords are shown ("abcd efgh ijkl mnop"), whichever way it was sent. */
    private fun grouped(text: String, list: List<String>): String {
        var t = text
        for (c in list) {
            val bare = c.filter { it != ' ' && it != '\t' }
            if (bare.length < PIECES_FROM) continue
            t = Regex(bare.chunked(4).joinToString("[ \u00a0\\t\\r\\n-]{0,2}") { Regex.escape(it) }, RegexOption.IGNORE_CASE).replace(t) { MASK }
        }
        return t
    }

    private val BASE64 = Regex("[A-Za-z0-9+/_-]{11,}={0,2}")
    /** Base64 that holds the key, alone or among other things: a "Basic …" header, a mail sign-in's "AUTH PLAIN …". */
    private fun encoded(text: String, list: List<String>): String {
        val bytes = list.filter { it.length >= WORDY - 2 }.map { String(it.toByteArray(Charsets.UTF_8), Charsets.ISO_8859_1) }
        if (bytes.isEmpty()) return text
        return BASE64.replace(text) { m ->
            val b64 = m.value.trimEnd('=').replace('-', '+').replace('_', '/')
            val held = (0 until 4).any { at ->   // something may stand glued before it
                val part = b64.substring(at)
                val plain = try { String(java.util.Base64.getDecoder().decode(if (part.length % 4 == 1) part.dropLast(1) else part), Charsets.ISO_8859_1) } catch (_: IllegalArgumentException) { "" }
                val low = lower(plain)
                bytes.any { low.contains(lower(it)) || (it.length >= PIECES_FROM && runs(plain, it) != plain) }
            }
            if (held) MASK else m.value
        }
    }

    private val GAP = Regex("(?:\\[?(?:\\.{2,}|\u2026)\\]?|\\*+|\u2022+|[xX]{4,}|\\#{3,})+")
    /** "abcd…wxyz", "abcd****wxyz", "...wxyz": what stands on either side of the gap, when it's the key's own start or end. */
    private fun gaps(text: String, key: String): String {
        val low = lower(text); val k = lower(key)
        val out = StringBuilder(); var last = 0; var from = 0
        while (true) {
            val m = GAP.find(text, from) ?: break
            val s = m.range.first; val e = m.range.last + 1
            from = e
            val head = (minOf(k.length, s - last, BESIDE) downTo 2).firstOrNull { n -> low.regionMatches(s - n, k, 0, n) && !alnum(text.getOrNull(s - n - 1)) } ?: 0
            val tail = (minOf(k.length, text.length - e, BESIDE) downTo 2).firstOrNull { n -> low.regionMatches(e, k, k.length - n, n) && !alnum(text.getOrNull(e + n)) } ?: 0
            if (!(head > 0 && tail > 0) && maxOf(head, tail) < 4) continue
            out.append(text, last, s - head).append(MASK); last = e + tail; from = last
        }
        return out.append(text, last, text.length).toString()
    }

    private val NAMED = Regex("\\b(ending|ends|end|last|starting|starts|begins|beginning|prefix|suffix|key|token|secret|password|provided|credentials?)\\b" +
        "([^A-Za-z0-9]{0,4}(?:(?:in|with|is|are|was|of|by|characters?|digits?|four|4)\\b[^A-Za-z0-9]{1,4}){0,3})([A-Za-z0-9_-]{4,})", RegexOption.IGNORE_CASE)
    /** "ending in wxyz", "the key abcd": a short piece named as one, when it is the key's own start or end. */
    private fun named(text: String, key: String): String {
        val k = lower(key)
        val out = StringBuilder(); var last = 0; var from = 0
        while (true) {
            val m = NAMED.find(text, from) ?: break
            val piece = lower(m.groupValues[3])
            val at = m.range.first + m.groupValues[1].length + m.groupValues[2].length
            if (!k.startsWith(piece) && !k.endsWith(piece)) { from = m.range.first + m.groupValues[1].length; continue }
            out.append(text, last, at).append(MASK); last = at + piece.length; from = last
        }
        return out.append(text, last, text.length).toString()
    }

    /** Any run of PIECE or more characters that is part of the key: a key that was cut in part. */
    private fun runs(text: String, key: String): String {
        if (key.length < PIECE) return text
        val k = lower(key); val t = lower(text)
        val places = (0..k.length - PIECE).groupBy { k.substring(it, it + PIECE) }   // each PIECE of the key → where it stands in it
        val out = StringBuilder(); var last = 0; var i = 0
        while (i + PIECE <= t.length) {
            val at = places[t.substring(i, i + PIECE)]
            if (at == null) { i++; continue }
            val most = at.maxOf { p -> var n = PIECE; while (i + n < t.length && p + n < k.length && t[i + n] == k[p + n]) n++; n }
            out.append(text, last, i).append(MASK); i += most; last = i
        }
        return out.append(text, last, text.length).toString()
    }

    /**
     * The first LIMIT characters. The cut may fall inside a key, and what is left of it at the edge can be too short to be
     * recognised: so whatever stands at the edge and is the start of a key goes too, before anything else is looked at.
     */
    private fun shortened(text: String, list: List<String>): String {
        if (text.length <= LIMIT) return text
        var t = text.substring(0, LIMIT)
        val space = t.indexOfLast { it.isWhitespace() }
        if (space > LIMIT - 4096) t = t.substring(0, space)   // at a word's end when there is one near
        val forms = list.flatMap { formsOf(it) + it.chunked(4).joinToString(" ") }.map { lower(it) }
        do {
            val end = lower(t.takeLast(4096)); val was = t.length
            for (f in forms) {
                val n = (minOf(f.length - 1, end.length) downTo 1).firstOrNull { end.regionMatches(end.length - it, f, 0, it) } ?: continue
                t = t.dropLast(minOf(n, t.length))
            }
        } while (t.length < was && t.length > LIMIT - 8192)
        return t.trimEnd() + "\u2026"
    }

    /** An error text with every trace of [secrets] out of it. Mask first, shorten after: a cut key is harder to recognise. */
    fun mask(text: String?, secrets: Collection<String?>): String {
        var t = text ?: ""
        val list = cores(secrets)
        if (t.isEmpty() || list.isEmpty()) return t
        t = encoded(grouped(whole(shortened(t, list), list, LEAST), list), list)
        for (c in list) if (c.length >= PIECES_FROM) for (f in formsOf(c)) t = runs(named(gaps(t, f), f), f)
        return t
    }

    /** An answer that worked, with whole keys out of it (a service that shows back the request it got). */
    fun maskExact(text: String?, secrets: Collection<String?>): String = (text ?: "").let { if (it.isEmpty()) it else whole(it, cores(secrets), LONG) }

    /**
     * An answer still being written, as much of it as may be shown or said: whole keys out of it, and without an end that
     * may be the first part of one ("…your key is sk-ab"): that waits until the next words show what it is.
     */
    fun maskSoFar(text: String?, secrets: Collection<String?>): String {
        val raw = text ?: ""; val list = cores(secrets).filter { it.length >= LONG }
        if (raw.isEmpty() || list.isEmpty()) return raw
        // whole keys first: a key that ends with the letter it begins with would lose that one to what's held back, and show the rest (R34-R1)
        val t = whole(raw, list, LONG)
        val low = lower(t); var hold = 0
        for (f in list.flatMap { formsOf(it) }.map { lower(it) }.distinct())
            (minOf(f.length - 1, low.length) downTo hold + 1).firstOrNull { low.regionMatches(low.length - it, f, 0, it) }?.let { hold = it }
        return t.substring(0, t.length - hold)
    }

    /** [e] and what caused it, for the phone's own log (logcat), with [secrets] out of every message in it. */
    fun trace(e: Throwable, secrets: Collection<String?>): String = mask(e.stackTraceToString(), secrets)

    // a name's parts ("X-Api-Key", "access_token", "clientSecret") that make it a secret's; whole parts only: "keywords",
    // "author" and "monkey" are ordinary words, and addresses are full of them (review R24-R1)
    private val SECRET_PARTS = setOf("key", "token", "secret", "password", "passwd", "passphrase", "pass", "pwd", "pw", "pat", "auth", "authorization", "authentication", "jwt", "bearer",
        "credential", "credentials", "cookie", "sig", "signature", "apikey", "appkey", "authkey", "accesskey", "secretkey", "privatekey", "sessionkey", "accesstoken", "authtoken",
        "apitoken", "idtoken", "refreshtoken", "sessiontoken", "clientsecret", "apisecret", "appsecret", "apipassword", "pgpassword", "dbpassword")
    private val PLAIN_NAME = Regex("(accept.*|content-.*|user-agent|referer|origin|host|http-referer|x-title)", RegexOption.IGNORE_CASE)
    private val NOT_A_TOKEN = Regex("\\s|\\\\|://|^/")
    private val USERINFO = Regex("^[a-z][a-z0-9+.-]*://([^/?#]*)@", RegexOption.IGNORE_CASE)
    private fun nameParts(name: String) = name.replace(Regex("([a-z0-9])([A-Z])"), "$1 $2").split(Regex("[^A-Za-z0-9]+")).filter { it.isNotEmpty() }.map { lower(it) }
    private fun secretName(name: String) = nameParts(name).any { it.trimEnd { c -> c in '0'..'9' } in SECRET_PARTS }   // OPENAI_KEY1 too

    private val WORDS_AND_NUMBERS = Regex("(?:[A-Z]?[a-z]+|[0-9]{1,4})(?:[-_.+,][A-Z]?[a-z]+|[-_.+,][0-9]{1,4})+")
    /** Words rather than a key: no digit at all ("environment-variables"), or plain words and short numbers ("top-10-keyboards"). */
    private fun words(v: String) = v.none { it in '0'..'9' } || WORDS_AND_NUMBERS.matches(v)
    /**
     * What is secret in a web address: its password, and a query value under a secret's name (words with a space aren't one).
     * [asked]: the AI wrote this address, to call an API. There "key=" is often what it sorts or searches by, so a value
     * that reads as words is left alone (review R24-R10).
     */
    private fun inAddress(url: String?, asked: Boolean): List<String> {
        val out = mutableListOf<String>(); val u = url ?: ""
        USERINFO.find(u)?.let { val who = it.groupValues[1]; if (':' in who) out.add(unpct(who.substringAfter(':'))) else if (who.length >= LONG) out.add(unpct(who)) }
        if ('?' in u) for (part in u.substringAfter('?').substringBefore('#').split('&')) {
            val at = part.indexOf('='); if (at <= 0 || !secretName(unpct(part.substring(0, at)))) continue
            unpct(part.substring(at + 1)).let { v -> if (v.none { it.isWhitespace() } && !(asked && words(v))) out.add(v) }
        }
        return out
    }
    /**
     * What is secret in a request: headers named like one (or holding a long mixed value, for a service's own header name),
     * and in the address a password or a key in the query ([asked]: see [inAddress]).
     */
    fun secretsIn(url: String?, headers: Map<String, String>, asked: Boolean = false): List<String> {
        val out = mutableListOf<String>()
        for ((k, v) in headers) {
            if (PLAIN_NAME.matches(k)) continue
            if (k.contains("cookie", true)) v.split(';').map { it.substring(it.indexOf('=') + 1).trim() }.filter { it.length >= PIECE }.forEach { out.add(it) }
            else if (secretName(k) || nameParts(k).any { it == "sign" || it == "session" } || (v.length >= 20 && !NOT_A_TOKEN.containsMatchIn(v) && v.any { it in '0'..'9' } && v.any { it in 'a'..'z' || it in 'A'..'Z' })) out.add(v)
        }
        return (out + inAddress(url, asked)).filter { it.isNotBlank() }
    }

    /**
     * Sets a header that carries a key. Android's network code refuses a character it can't send, such as a "…" that came
     * along when the key was pasted, and quotes the whole header value in that error; [fail] gets the plain words instead.
     */
    fun header(con: HttpURLConnection, name: String, value: String, fail: (String) -> Exception = { IllegalArgumentException(it) }) {
        try { con.setRequestProperty(name, value) } catch (_: IllegalArgumentException) { throw fail("has a character in it that can't be sent. Paste it again in Me.") }
    }

    /** A record with whole keys out of its words; the very same object when there were none. */
    fun cleanRecord(rec: JSONObject, keys: Collection<String?>, only: String? = null): JSONObject =
        cleanSaved(rec.toString(), keys, only).let { if (it == rec.toString()) rec else JSONObject(it) }

    /** [cleanRecord] with the AI keys on this phone. Any trouble reading them leaves it as it was. */
    fun cleanSaved(ctx: Context, rec: JSONObject, only: String? = null): JSONObject = try { cleanRecord(rec, Providers.everyKey(ctx), only) } catch (_: Exception) { rec }

    /** Kinds of synced record that carry words a service may have said (null: of a bot, only its log). Never Share My AI Keys' own. */
    private val WORDS = mapOf("chat" to null, "thread" to null, "botview" to null, "specialist" to "log")
    /** What the other device sent: it may be on an older Atlas, which lets a quoted key through. */
    fun cleanIncoming(kind: String, rec: JSONObject?, keys: Collection<String?>): JSONObject? = if (rec == null || kind !in WORDS) rec else cleanRecord(rec, keys, WORDS[kind])

    /**
     * A saved JSON file (a chat, the bots' journal) as an older Atlas may have left it: a whole key quoted in a reply, a
     * step or a report becomes [key]. The user's own messages stay as he wrote them, and a file with no key in it, or one
     * that isn't JSON, comes back untouched. [only]: just what is inside fields of this name (a standing bot's "log": the
     * rest of its file is what he set up himself).
     */
    fun cleanSaved(text: String, keys: Collection<String?>, only: String? = null): String {
        val list = cores(keys)
        if (list.isEmpty() || whole(text, list, LONG) == text) return text
        var touched = false
        fun walk(v: Any?, on: Boolean): Any? = when (v) {
            is String -> if (on) whole(v, list, LONG).also { if (it != v) touched = true } else v
            is JSONArray -> { for (i in 0 until v.length()) v.put(i, walk(v.get(i), on)); v }
            is JSONObject -> { if (v.opt("user") != true && v.opt("from") != "user") for (k in v.keys().asSequence().toList()) v.put(k, walk(v.get(k), on || k == only)); v }
            else -> v
        }
        return try { walk(if (text.trimStart().startsWith("[")) JSONArray(text) else JSONObject(text), only == null).toString().let { if (touched) it else text } } catch (_: org.json.JSONException) { text }
    }
    /** [cleanSaved] with the AI keys on this phone. Any trouble reading them leaves the file as it was. */
    fun cleanSaved(ctx: Context, text: String, only: String? = null): String = try { cleanSaved(text, Providers.everyKey(ctx), only) } catch (_: Exception) { text }
}
