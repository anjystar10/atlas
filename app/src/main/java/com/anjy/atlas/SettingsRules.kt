package com.anjy.atlas

import org.json.JSONArray
import org.json.JSONObject

/**
 * Atlas's own settings: finding one from his words, and deciding a change. The Rust core decides (atlas-rules
 * settings.rs, which says why each rule is there); the Kotlin below is its fallback, like the other rules', and gives the
 * same answers (tools/settings-fixtures.json). The list is the core's own, copied to resources/atlas-settings.json.
 */
object SettingsRules {
    private val all: List<JSONObject> by lazy {
        val text = SettingsRules::class.java.getResourceAsStream("/atlas-settings.json")?.bufferedReader()?.use { it.readText() } ?: return@lazy emptyList()
        JSONObject(text).getJSONArray("settings").let { a -> List(a.length()) { a.getJSONObject(it) } }
    }

    // ---------------------------------------------------------------- what the app calls

    fun find(words: String, device: String = ""): List<String> = RustCore.rule("settings.find", RustCore.args("words" to words, "device" to device),
        { RustCore.strings(JSONArray(it)) }) { findKt(words, device) }
    fun decide(x: JSONObject): JSONObject = RustCore.rule("settings.decide", x, { JSONObject(it) }) { decideKt(x) }
    fun undo(x: JSONObject): JSONObject = RustCore.rule("settings.undo", x, { JSONObject(it) }) { undoKt(x) }
    fun describe(x: JSONObject): String = RustCore.rule("settings.describe", x, { RustCore.str(it)!! }) { describeKt(x) }

    /** What each of his AI services is called, from its name and address: never more of an address than its host and port. */
    fun labels(list: List<Pair<String, String>>): List<String> = RustCore.rule("settings.labels",
        RustCore.args("list" to JSONArray().also { a -> list.forEach { (name, base) -> a.put(JSONObject().put("name", name).put("base", base)) } }), { RustCore.strings(JSONArray(it)) }) { labelsKt(list) }

    private val BASE = Regex("https?://([^/\\\\?#]*)([\\s\\S]*)", RegexOption.IGNORE_CASE)
    private val PORT = Regex("(.*):([^\\]]*)")
    private val SIX = Regex("\\[(?=[^\\]]*:)[0-9a-f:.]+\\]")
    private val LABEL = Regex("[a-z0-9-]{1,40}")
    internal fun addressKt(base: String): String {
        val m = BASE.matchEntire(base.trim(*BLANKS)) ?: return ""
        if ('@' in m.groupValues[2]) return ""   // unclear where the host begins
        val site = low(m.groupValues[1].substringAfterLast('@')); val p = PORT.matchEntire(site); val host = p?.groupValues?.get(1) ?: site
        if (p != null && !p.groupValues[2].let { it.length in 1..5 && it.all { c -> c in '0'..'9' } }) return ""
        return if (SIX.matches(host) || host.split('.').all { LABEL.matches(it) }) site else ""
    }
    internal fun labelsKt(list: List<Pair<String, String>>): List<String> {
        fun same(l: List<String>, t: String) = l.count { low(it.trim(' ')) == low(t.trim(' ')) }
        val names = list.map { it.first }
        val full = list.map { (name, base) -> val at = if (same(names, name) > 1) addressKt(base) else ""; if (at.isEmpty()) name else "$name at $at" }
        return full.mapIndexed { i, t -> if (same(full, t) > 1) "$t (number ${same(full.take(i + 1), t)})" else t }
    }

    /** The settings Atlas may change on [device], with or without his yes. */
    fun idsOn(device: String): List<String> = all.filter { may(it) && here(it, device) }.map { it.getString("id") }

    // ---------------------------------------------------------------- words

    private const val MAX_OWN = 300   // his own words longer than this are more likely pasted than said
    private val STOP = setOf("the", "my", "a", "to", "is", "it", "on", "off", "turn", "set", "setting", "settings", "change", "switch", "me", "of",
        "in", "for", "please", "atlas", "your", "i", "want", "open", "show", "what", "which", "are", "and")
    private val ASKS = setOf("is", "are", "what", "whats", "which", "how", "hows", "why", "does", "did", "when", "who", "where", "wheres")
    private val UNDO = listOf("undo", "revert", "put back", "change back", "set back", "bring back", "set as it was", "put as it was", "go back how it was", "change how it was")
    private val NOT_A_NAME = "tomorrow today tonight later now soon when if at in on up out back again after before by with for about the a an maybe whatever anything something not never no morning afternoon evening night noon midnight monday tuesday wednesday thursday friday saturday sunday week weekend hour hours minute minutes home work office mobile phone cell taxi cab uber doctor police please once every until".split(" ").toSet()
    private val FILL = "please can could would will you hey atlas ok okay now just i id im like want need to the a an my your it its be me for in into so lets let again thanks thank kindly mode setting settings go back this app one too abeg".split(" ").toSet()
    private val VERBS = "turn switch change set make put use enable disable start stop keep give get want need please".split(" ").toSet()
    private val HOLD = "dont never not no cancel wait nevermind mind actually unless if when whenever except but later tomorrow tonight until after before once every".split(" ").toSet()
    private val UNDO_WORDS = "undo revert restore put change go turn switch set bring back as was how like before that what last".split(" ").toSet()
    private val WAYS = listOf("on", "off", "enable", "disable", "start", "stop")
    private val BLANK = charArrayOf(' ', '\t', '\r')
    private val BLANKS = charArrayOf(' ', '\t', '\r', '\n')

    private fun tokens(text: String): List<String> = buildString(text.length) {
        for (c in text) when (c) {
            in 'a'..'z', in '0'..'9' -> append(c)
            in 'A'..'Z' -> append(c + 32)
            '\'', '’', '‘' -> {}
            else -> append(' ')
        }
    }.split(' ').filter { it.isNotEmpty() }

    private fun holds(said: Set<String>, phrase: String): Int = tokens(phrase).let { p -> if (p.isNotEmpty() && p.all { it in said }) p.sumOf { it.length } else 0 }

    private fun cutBetween(line: String, open: Char, close: Char): String {
        val out = StringBuilder(); var rest = line
        while (true) {
            val i = rest.indexOf(open); if (i < 0) break
            out.append(rest, 0, i).append(' ')
            val after = rest.substring(i + 1); val j = after.indexOf(close); if (j < 0) return out.toString()
            rest = after.substring(j + 1)
        }
        return out.append(rest).toString()
    }

    internal fun ownWords(text: String): String {
        val t = StringBuilder(); var rest = text
        while (true) {
            val i = rest.indexOf("```"); if (i < 0) break
            t.append(rest, 0, i).append(' ')
            val after = rest.substring(i + 3); val j = after.indexOf("```"); rest = if (j < 0) "" else after.substring(j + 3)
        }
        t.append(rest)
        val lines = t.split("\n").map { it.trim(*BLANK) }.filter { it.isNotEmpty() }
        var own = lines.singleOrNull() ?: return ""
        if (own.startsWith(">") || own.length > MAX_OWN) return ""
        for ((a, b) in listOf('`' to '`', '"' to '"', '“' to '”', '«' to '»')) own = cutBetween(own, a, b)
        return own.trim(*BLANK)
    }

    private class Clause(val text: String, val t: List<String>)
    private fun clauses(own: String): List<Clause> = own.split('.', ',', ';', ':', '!', '?', '…', '—', '–').flatMap { part ->
        val out = mutableListOf<Clause>(); val raw = mutableListOf<String>()
        for (w in part.split(' ', '\t').filter { it.isNotEmpty() } + "and") {
            if (w.length > 4 || tokens(w).singleOrNull() !in listOf("and", "then", "also") || w.any { it !in 'a'..'z' && it !in 'A'..'Z' }) { raw += w; continue }
            if (raw.isNotEmpty()) out += raw.joinToString(" ").let { Clause(it, tokens(it)) }
            raw.clear()
        }
        out
    }
    private fun unreadable(text: String) = text.any { it.code > 0x7f && it != '’' && it != '‘' }
    private fun placeIn(t: List<String>, phrase: String): IntRange? {
        val p = tokens(phrase); if (p.isEmpty()) return null
        for (i in 0..t.size - p.size) if (t.subList(i, i + p.size) == p) return i until i + p.size
        return null
    }
    private fun fill(t: List<String>) = t.all { it in FILL }

    // ---------------------------------------------------------------- the list

    /** A text field, or "" (Android's optString gives "null" for a JSON null). */
    private fun JSONObject.text(k: String): String = opt(k) as? String ?: ""
    private fun strs(v: Any?): List<String> = (v as? JSONArray)?.let { a -> (0 until a.length()).mapNotNull { a.opt(it) as? String } } ?: emptyList()
    private fun objs(v: Any?): List<JSONObject> = (v as? JSONArray)?.let { a -> (0 until a.length()).mapNotNull { a.opt(it) as? JSONObject } } ?: emptyList()
    private fun here(s: JSONObject, device: String) = s.getJSONObject("where").opt(device) is String
    private fun may(s: JSONObject) = s.text("who").let { it == "free" || it == "ask" }   // anything but a clear yes is a no
    private fun phrases(s: JSONObject) = listOf(s.text("name"), s.text("id").replace('_', ' ')) + strs(s.opt("words")) + strs(s.opt("reverse"))
    private fun score(s: JSONObject, said: Set<String>): Int = phrases(s).maxOf { holds(said, it) }

    internal fun findKt(words: String, device: String): List<String> {
        val said = tokens(words).toSet(); val on = all.filter { device.isEmpty() || here(it, device) }
        val hits = on.map { score(it, said) to it }.filter { it.first > 0 }.sortedByDescending { it.first }
        if (hits.isNotEmpty()) return hits.map { it.second.text("id") }
        val q = tokens(words).filter { it !in STOP }; if (q.isEmpty()) return emptyList()
        return on.filter { s -> val have = phrases(s).flatMap { tokens(it) }; q.all { w -> have.any { it.startsWith(w) } } }.map { it.text("id") }
    }

    private fun resolve(name: String): JSONObject? {
        val t = tokens(name); if (t.isEmpty()) return null
        all.firstOrNull { it.text("id") == t.joinToString("_") }?.let { return it }
        return all.filter { s -> phrases(s).any { tokens(it) == t } }.singleOrNull()
    }

    // ---------------------------------------------------------------- values

    private fun valuePhrases(v: JSONObject) = listOf(v.text("id")) + strs(v.opt("words"))
    private fun oneOf(s: JSONObject, value: String): String? {
        val t = tokens(value); val vs = objs(s.opt("values"))
        vs.firstOrNull { v -> valuePhrases(v).any { tokens(it) == t } }?.let { return it.text("id") }
        val set = t.toSet()
        return vs.filter { v -> valuePhrases(v).any { holds(set, it) > 0 } }.singleOrNull()?.text("id")
    }
    private fun pick(choices: List<String>, value: String): String? {
        val t = tokens(value); if (t.isEmpty()) return null
        choices.firstOrNull { tokens(it) == t }?.let { return it }
        return choices.filter { c -> val ct = tokens(c); ct.isNotEmpty() && (t.containsAll(ct) || ct.containsAll(t)) }.singleOrNull()
    }
    private fun low(t: String) = buildString(t.length) { for (c in t) append(if (c in 'A'..'Z') c + 32 else c) }
    private val HIDDEN = Regex("[\\u007f-\\u009f\\u00ad\\u061c\\u200b-\\u200f\\u2028-\\u202e\\u2060-\\u206f\\ufeff]")
    private fun hidden(v: String) = HIDDEN.containsMatchIn(v)
    private val CODE = Regex("[A-Za-z]{2,3}(-[A-Za-z]{2})?")
    private fun normal(s: JSONObject, value: String, choices: List<String>): String? = when (s.text("kind")) {
        "flag" -> when (tokens(value).joinToString(" ")) {
            "on", "true", "yes", "enable", "enabled", "1" -> "on"
            "off", "false", "no", "disable", "disabled", "0" -> "off"
            else -> null
        }
        "choice" -> oneOf(s, value)
        "pick" -> pick(choices, value)
        "language" -> value.trim(*BLANKS).let { v -> oneOf(s, v) ?: v.takeIf { CODE.matches(it) } }
        "text" -> if (hidden(value)) null else value.map { if (it < ' ') ' ' else it }.joinToString("").trim(' ').takeIf { it.isNotEmpty() && it.length <= s.optInt("max", 40) }
        "list" -> if (hidden(value)) null else {
            val items = mutableListOf<String>()
            for (i in value.split('\n', ',', ';').map { it.trim(*BLANKS) }.filter { it.isNotEmpty() }) if (items.none { low(it) == low(i) }) items += i
            items.joinToString("\n").takeIf { items.size in 1..60 && it.length <= 600 && items.all { i -> i.length <= 40 && i.none { c -> c < ' ' } } }
        }
        else -> null
    }
    private fun allowed(s: JSONObject, choices: List<String>): String = when (s.text("kind")) {
        "flag" -> "on or off"
        "choice" -> objs(s.opt("values")).joinToString(", ") { it.text("id") }
        "pick" -> if (choices.isEmpty()) "nothing to choose from right now" else choices.joinToString(", ")
        "language" -> "a language code such as en, en-GB, fr or yo, or auto"
        "list" -> "up to 60 words or names, with commas, each up to 40 characters and all of them up to 600"
        else -> "text of up to ${s.optInt("max", 40)} characters"
    }

    // ---------------------------------------------------------------- deciding

    private fun says(t: List<String>, list: Any?) = strs(list).any { p -> placeIn(t, p)?.let { fill(t.subList(0, it.first)) && fill(t.subList(it.last + 1, t.size)) } == true }
    private fun direction(s: JSONObject, t: List<String>): String? {
        val said = t.toSet(); var name = emptyList<String>(); var best = 0
        for (p in phrases(s)) { val n = holds(said, p); if (n > best) { best = n; name = tokens(p) } }
        val rest = t.toMutableList(); name.forEach { rest.remove(it) }
        fun has(vararg w: String) = rest.any { it in w }
        if (has("dont", "never", "no", "not")) return null   // "don't turn off X" must never turn X off
        val on = has("on", "enable", "start"); val off = has("off", "disable", "stop")
        return if (on == off) null else if (on) "on" else "off"
    }
    private fun reversed(s: JSONObject, t: List<String>): Boolean {
        val at = placeIn(t, s.text("name")); val said = (if (at == null) t else t.subList(0, at.first) + t.subList(at.last + 1, t.size)).toSet()
        return strs(s.opt("reverse")).any { holds(said, it) > 0 }
    }
    private fun valueSaid(s: JSONObject, v: String, text: String, t: List<String>, x: JSONObject): List<String>? {
        val said = t.toSet(); fun whole(w: String) = (!unreadable(w) || w in text) && holds(said, w) > 0
        return when (s.text("kind")) {
            "flag" -> if (direction(s, t) == v) WAYS else null
            "choice", "language" -> {
                var best: List<String>? = null; var n = 0
                for (p in objs(s.opt("values")).firstOrNull { it.text("id") == v }?.let { valuePhrases(it) } ?: listOf(v)) { val m = holds(said, p); if (m > 0 && m >= n) { best = tokens(p); n = m } }
                best
            }
            "pick" -> {
                val about = phrases(s).flatMap { tokens(it) }.toSet(); val choices = strs(x.opt("choices")).map { tokens(it) }
                tokens(v).takeIf { it.any { w -> w in said && w !in STOP && w !in about && choices.count { c -> w in c } == 1 } }
            }
            "text" -> tokens(v).takeIf { n -> whole(v) && n.size <= 3 && n.none { w -> w in NOT_A_NAME || w.any { it in '0'..'9' } } }
            else -> null
        }
    }
    private fun only(own: String, isIt: (Clause) -> Boolean): Boolean { val all = clauses(own); return all.any(isIt) && all.all { c -> isIt(c) || c.t.none { it in HOLD } } }
    private fun askedFor(s: JSONObject, v: String, own: String, x: JSONObject): Boolean = only(own) { c ->
        val t = c.t; val kind = s.text("kind")
        if (t.isEmpty() || t[0] in ASKS) return@only false
        if (unreadable(if (kind == "text") c.text.replace(v, "") else c.text)) return@only false
        (s.opt("says") as? JSONObject)?.let { known ->
            if (says(t, known.opt(v))) return@only true
            if (known.keys().asSequence().any { it != v && says(t, known.opt(it)) }) return@only false
        }
        if (reversed(s, t)) return@only false
        val start = strs(s.opt("starts")).firstNotNullOfOrNull { p -> placeIn(t, p)?.takeIf { fill(t.subList(0, it.first)) } }
        val rest = if (start == null) t else t.subList(start.last + 1, t.size)
        if (start == null && (score(s, t.toSet()) == 0 || t.none { it in VERBS })) return@only false
        val value = valueSaid(s, v, c.text, rest, x) ?: return@only false
        val name = phrases(s).flatMap { tokens(it) }.toSet()
        rest.all { w -> w in name || w in value || w in FILL || (w == "on" && kind == "choice") || (w in VERBS && (w != "stop" || kind == "flag")) }
    }
    private fun undoAsked(s: JSONObject, own: String): Boolean {
        val name = phrases(s).flatMap { tokens(it) }.toSet()
        return only(own) { c -> val said = c.t.toSet()
            !unreadable(c.text) && c.t.isNotEmpty() && c.t[0] !in ASKS && UNDO.any { holds(said, it) > 0 } && c.t.all { it in name || it in FILL || it in UNDO_WORDS } }
    }
    private fun whereOf(s: JSONObject, device: String): String = s.getJSONObject("where").let { w ->
        w.opt(device) as? String ?: w.opt(if (device == "pc") "phone" else "pc") as? String ?: "" }
    private fun shown(s: JSONObject, v: String) = if (s.text("kind") == "list") v.replace("\n", ", ") else v
    private fun answer(act: String, s: JSONObject?, value: String, why: String, where: String, say: String): JSONObject =
        JSONObject().put("do", act).put("id", s?.text("id") ?: "").put("value", value).put("why", why).put("where", where).put("say", say)
    private fun byHand(s: JSONObject, device: String) = whereOf(s, device).let { if (it in listOf("", "by asking Atlas", "nowhere yet")) "" else " By hand: $it." }
    private fun refuse(s: JSONObject, why: String, device: String): JSONObject {
        val name = s.text("name"); val where = whereOf(s, device)
        return answer("refuse", s, "", why, where, when {
            why == "elsewhere" && device == "pc" -> "$name is on your phone, not this PC: $where there."
            why == "elsewhere" -> "$name is on your PC, not this phone: $where there."
            where == "nowhere yet" -> "I can't change $name, and there's no page for it yet."
            else -> "I can't change $name myself. You can, by hand: $where."
        })
    }
    private fun barred(s: JSONObject, device: String): JSONObject? = if (!may(s)) refuse(s, "never", device) else if (here(s, device)) null else refuse(s, "elsewhere", device)
    private fun needsYes(s: JSONObject, v: String) = s.text("who") == "ask" || v in strs(s.opt("ask_when")) ||
        (s.opt("ask_unless") is JSONArray && low(v.substringBefore('-')) !in strs(s.opt("ask_unless")))
    private fun called(s: JSONObject, of: String) = if (s.opt("of") == true) "${s.text("name")} ($of)" else s.text("name")
    private fun wish(s: JSONObject, v: String, now: String?, of: String): String {
        val name = called(s, of); fun named(w: String) = if (w.isEmpty()) "not set" else shown(s, w)
        if (s.text("kind") == "flag") return "Turn $name $v (${if (now == null) "Atlas can't tell what it is now" else "it is ${named(now)} now"})"
        val out = "Change $name from ${if (now == null) "a value Atlas can't read" else named(now)} to ${named(v)}"
        if (s.text("kind") != "list") return out
        val had = (now ?: "").split("\n").filter { it.isNotEmpty() }; val want = v.split("\n").filter { it.isNotEmpty() }
        return "$out (adds ${want.filter { it !in had }.joinToString(", ").ifEmpty { "nothing" }}; takes out ${had.filter { it !in want }.joinToString(", ").ifEmpty { "nothing" }})"
    }
    private fun done(s: JSONObject, v: String, device: String, of: String) = "${called(s, of)} is now ${if (v.isEmpty()) "empty" else shown(s, v)}." +
        if (whereOf(s, device) == "by asking Atlas") " No page here shows it, so ask me to see or change it." else ""

    private class Aim(val of: String, val ofId: String, val valueId: String)
    private fun settle(x: JSONObject, s: JSONObject, v: String, now: String?, aim: Aim, why: String): JSONObject {
        val device = x.text("device"); val asks = wish(s, v, now, aim.of); val yes = x.opt("yes") as? JSONObject; val where = whereOf(s, device)
        val same = yes != null && yes.text("say") == asks && yes.text("of_id") == aim.ofId && yes.text("value_id") == aim.valueId
        return when {
            yes != null && !same -> answer("refuse", s, v, "moved", where, "That isn't what they said yes to any more: it would now be “$asks”. Nothing was changed.${byHand(s, device)}")
            yes == null && why.isNotEmpty() -> answer("ask", s, v, why, where, asks)
            else -> answer("change", s, v, "", where, done(s, v, device, aim.of))
        }.put("of", aim.of).put("of_id", aim.ofId).put("value_id", aim.valueId)
    }
    private fun noService(s: JSONObject, of: String, device: String): JSONObject? = if (s.opt("of") == true && of.isEmpty())
        answer("refuse", s, "", "service", whereOf(s, device), "${s.text("name")} belongs to a service, and none is in use now, so nothing was changed.${byHand(s, device)}") else null
    private fun sameValue(a: String?, b: String, aId: String, bId: String) = if (aId.isEmpty() || bId.isEmpty()) a == b else aId == bId

    internal fun decideKt(x: JSONObject): JSONObject {
        val device = x.text("device")
        val s = resolve(x.text("setting")) ?: return answer("refuse", null, "", "unknown", "", "There's no setting called that, so nothing was changed. All of them are in Me.")
        barred(s, device)?.let { return it }
        val where = whereOf(s, device); val choices = strs(x.opt("choices")); val of = x.text("of")
        val v = normal(s, x.text("value"), choices) ?: return answer("bad", s, "", "value", where, "${s.text("name")} can be: ${allowed(s, choices)}.${byHand(s, device)}")
        noService(s, of, device)?.let { return it }
        val now = x.opt("current") as? String
        val valueId = choices.indexOf(v).let { i -> if (i < 0) "" else (x.opt("choice_ids") as? JSONArray)?.opt(i) as? String ?: "" }
        if (sameValue(now, v, x.text("current_id"), valueId)) return answer("same", s, v, "", where, "${called(s, of)} is already ${shown(s, v)}.")
        return settle(x, s, v, now, Aim(of, x.text("of_id"), valueId), when {
            needsYes(s, v) -> "choice"
            x.opt("hand") != true -> "hand"
            x.opt("sure") != true -> "unsure"
            askedFor(s, v, ownWords(x.text("said")), x) -> ""
            else -> "words"
        })
    }

    private fun nothing(s: JSONObject?, history: List<JSONObject>, device: String): JSONObject {
        val l = history.firstOrNull()?.let { e -> all.firstOrNull { it.text("id") == e.text("id") } }?.takeIf { barred(it, device) == null }
        if (s != null && l != null) return answer("refuse", s, "", "nothing", whereOf(s, device),
            "I haven't changed ${s.text("name")}, so there's nothing to put back there. My last change was ${l.text("name")}: “put ${l.text("name")} back” undoes that.${byHand(s, device)}")
        return answer("refuse", null, "", "nothing", "", "There's no change of mine to put back. They can change anything by hand in Me.")
    }

    internal fun undoKt(x: JSONObject): JSONObject {
        val device = x.text("device"); val own = ownWords(x.text("said")); val said = tokens(own).toSet()
        val named = all.map { (if (may(it)) score(it, said) else 0) to it }.filter { it.first > 0 }.sortedByDescending { it.first }.map { it.second }
        // whatever stands first, even something that isn't a change: the same one as in Rust
        val history = (x.opt("history") as? JSONArray)?.let { a -> (0 until a.length()).map { a.opt(it) as? JSONObject ?: JSONObject() } } ?: emptyList()
        val e = history.firstOrNull { h -> named.isEmpty() || named.any { it.text("id") == h.text("id") } }
        val s = e?.let { h -> all.firstOrNull { it.text("id") == h.text("id") } } ?: return nothing(named.firstOrNull(), history, device)
        barred(s, device)?.let { return it }
        val id = s.text("id"); val name = s.text("name"); val where = whereOf(s, device); val way = byHand(s, device)
        fun at(k: String): Any? = (x.opt(k) as? JSONObject)?.opt(id)
        var v = e.text("from"); val fromId = e.text("from_id")
        if (s.text("kind") in listOf("flag", "choice", "language") && normal(s, v, emptyList()) != v) return nothing(null, history, device)
        if (fromId.isNotEmpty()) {   // the one he had, whatever it is called now
            val i = strs(at("choice_ids")).indexOf(fromId)
            v = (if (i < 0) null else (at("choices") as? JSONArray)?.opt(i) as? String) ?: return answer("refuse", s, "", "gone", where, "$v isn't there to go back to any more, so $name wasn't changed.$way")
        }
        val of = at("of") as? String ?: ""; val ofId = at("of_id") as? String ?: ""
        noService(s, of, device)?.let { return it }
        if (s.opt("of") == true && (e.text("of_id") != ofId || (ofId.isEmpty() && e.text("of") != of))) return answer("refuse", s, "", "service", where, "I changed $name for ${e.text("of").ifEmpty { "another service" }}, and $of is in use now, so there's nothing to put back there.$way")
        val now = at("now") as? String; val nowId = at("now_id") as? String ?: ""
        if (sameValue(now, v, nowId, fromId)) return answer("same", s, v, "", where, "${called(s, of)} is already back as it was.")
        return settle(x, s, v, now, Aim(of, ofId, fromId), when {
            needsYes(s, v) -> "choice"
            x.opt("hand") != true -> "hand"
            x.opt("sure") != true -> "unsure"
            !undoAsked(s, own) -> "words"
            !sameValue(now, e.text("to"), nowId, e.text("to_id")) -> "moved"
            else -> ""
        })
    }

    internal fun describeKt(x: JSONObject): String {
        val device = x.text("device"); val words = x.text("words")
        val found = if (words.isEmpty()) null else findKt(words, device)
        val nows = x.opt("now") as? JSONObject; val picks = x.opt("choices") as? JSONObject
        val out = mutableListOf<String>(); val his = mutableListOf<String>()
        for (s in all.filter { here(it, device) }) {
            val id = s.text("id"); val name = s.text("name")
            if (found != null && id !in found) continue
            if (!may(s)) { his += if (found != null) "$name (${whereOf(s, device)})" else name; continue }
            val values = when (s.text("kind")) { "flag" -> "on/off"; "choice", "pick" -> allowed(s, strs(picks?.opt(id))); else -> "text" }
            val now = (nows?.opt(id) as? String)?.let { shown(s, it).ifEmpty { "not set" } } ?: "not known"
            out += "- $id ($values): $name, ${s.text("about")} — now $now${if (s.text("who") == "ask") "; needs their yes" else ""}"
        }
        if (his.isNotEmpty()) out += "- Only they can change, by hand: ${his.joinToString(", ")}"
        return if (out.isEmpty()) "- No setting like that here." else out.joinToString("\n")
    }
}
