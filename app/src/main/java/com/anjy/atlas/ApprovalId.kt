package com.anjy.atlas

import org.json.JSONArray
import org.json.JSONObject
import java.security.MessageDigest

/**
 * Which request a "yes" answers (R17). Every request for the user's OK has a number of its own and a fingerprint of
 * exactly what was shown; an answer carries both, and counts only if they match the request waiting at that moment,
 * once. Without it a yes that arrives late (from the laptop, an old notification, a card drawn a moment ago) approves
 * whatever the job happens to be asking by then, a payment included.
 *
 * The PC's copy is desktop/renderer/approvalid.js; both are held to tools/link-fixtures.json ("approvals").
 */
object ApprovalId {
    /** Longest detail that is stored, shown and sent; what's cut still counts through the arguments' own hash. */
    const val DETAIL_MAX = 6000
    /** A notification or small card may offer Allow only when it shows all of it: up to this many characters. */
    const val NOTE_MAX = 600
    const val UPDATE_BOTH = "Update Atlas on both devices: this yes didn't say what it was for, so it didn't count."
    /** Said when a yes was for something that isn't waiting any more. */
    const val CHANGED = "That request changed or was already answered, so your OK didn't count. Look at what it asks now."

    fun sha256(text: String): String = MessageDigest.getInstance("SHA-256").digest(text.toByteArray(Charsets.UTF_8)).joinToString("") { "%02x".format(it) }

    private fun quote(s: String) = buildString {
        append('"')
        for (c in s) when (c) {
            '"' -> append("\\\""); '\\' -> append("\\\\"); '\n' -> append("\\n"); '\r' -> append("\\r"); '\t' -> append("\\t"); '\b' -> append("\\b"); '\u000c' -> append("\\f")
            else -> if (c < ' ') append("\\u%04x".format(c.code)) else append(c)
        }
        append('"')
    }
    /** A value as text that is the same whatever order its fields came in, and after being saved and read back. */
    fun canonical(v: Any?): String = when (v) {
        null, JSONObject.NULL -> "null"
        is JSONObject -> v.keys().asSequence().toList().sorted().joinToString(",", "{", "}") { quote(it) + ":" + canonical(v.opt(it)) }
        is JSONArray -> (0 until v.length()).joinToString(",", "[", "]") { canonical(v.opt(it)) }
        is Boolean -> v.toString()
        is Number -> { val d = v.toDouble(); if (d == Math.rint(d) && Math.abs(d) < 9e15) v.toLong().toString() else v.toString() }
        else -> quote(v.toString())
    }
    /** The action itself (the tool and every argument), as a hash. */
    fun actionHash(tool: String?, args: JSONObject?): String = sha256(canonical(JSONArray().put(tool ?: JSONObject.NULL).put(args ?: JSONObject())))

    // these only point at something on a page or screen, or at a draft; the sentence and [extra] say what it is
    private val pointers = setOf("target", "element", "draft_id")
    /**
     * What the sentence [what] leaves out: every argument in full (the whole text), one per line. [extra]: said instead,
     * where the arguments only name the thing (an email draft: who to, the subject, the text).
     */
    fun detailOf(tool: String?, args: JSONObject?, what: String, extra: String = "", max: Int = DETAIL_MAX): String {
        var d = extra
        if (d.isEmpty() && !tool.isNullOrEmpty() && !tool.startsWith("trade_") && args != null) {
            val vals = args.keys().asSequence().toList().sorted().filter { it !in pointers && !args.isNull(it) && args.opt(it) != "" }.map { k -> k to args.opt(k).let { if (it is String) it else canonical(it) } }
            if (vals.any { (_, v) -> !what.contains(v) }) d = vals.joinToString("\n") { (k, v) -> "$k: $v" }
        }
        return if (d.length > max) d.take(max) + "\n…(${d.length - max} more characters)" else d
    }
    /** The fingerprint of what was shown: the sentence, the detail and the action's hash. */
    fun fingerprint(what: String?, detail: String?, action: String?): String = sha256(listOf(what, detail, action).joinToString("|") { (it ?: "").let { t -> "${t.length}:$t" } })
    /** All that was shown fits in a notification or a small card. */
    fun fits(what: String, detail: String) = what.length + detail.length <= NOTE_MAX

    /** The request [a] as a button carries it: "number.fingerprint". Worked out afresh each time, so a changed action never matches. */
    fun token(a: Approval): String = a.req + "." + print(a)
    fun print(a: Approval): String = fingerprint(a.what, a.detail, actionHash(a.tool, a.args))

    /** A request as the laptop gets it: the sentence, everything it leaves out, and what a yes must name. */
    fun message(tid: String, a: Approval, what: String = a.what): JSONObject = JSONObject().put("tid", tid).put("what", what).put("category", a.category ?: "")
        .put("detail", a.detail).put("action", actionHash(a.tool, a.args)).put("req", a.req)
    /** The answer to a request that came from the laptop: [t] is what was stored and shown here. */
    fun reply(tid: String, allow: Boolean, t: JSONObject): JSONObject = JSONObject().put("tid", tid).put("allow", allow).apply { if (t.optString("req").isNotEmpty()) put("req", t.optString("req")).put("fp", t.optString("fp")) }

    enum class Say { APPROVE, DENY, UNNAMED, CHANGED, NONE }
    /**
     * What an answer from the other device means here. [req] and [fp]: the request waiting now (null: none). APPROVE only
     * when the yes names exactly that request. UNNAMED: a yes from a version that can't say what it answers. CHANGED: a
     * yes to something else. A no is safe, so it counts whatever it names.
     */
    fun judge(req: String?, fp: String?, m: JSONObject): Say {
        if (req == null) return Say.NONE
        if (m.opt("allow") != true) return Say.DENY
        val r = m.opt("req") as? String; val f = m.opt("fp") as? String
        if (r.isNullOrEmpty() || f.isNullOrEmpty()) return Say.UNNAMED
        return if (r == req && f == fp) Say.APPROVE else Say.CHANGED
    }
    /** The same, for what a job waits on ([a]: null, or already answered, is nothing). */
    fun judge(a: Approval?, m: JSONObject): Say = if (a == null || a.decision != null) Say.NONE else judge(a.req, print(a), m)

    // ---- a yes in the chat (typed or spoken): only for a request Atlas's last reply really put to the user (R16-R10)

    private fun plain(s: String) = s.replace(Regex("[*_`“”\"'‘’\\\\]"), "").replace(Regex("\\s+"), " ").trim().replace(Regex("[\\s?.!:]+$"), "").lowercase()
    /** Is [what] one whole line, or one whole quotation, of [reply]? Never just some of its words: "Pay 50" is not in "Pay 500 dollars". */
    fun saysWhole(reply: String, what: String): Boolean {
        val t = plain(what); if (t.isEmpty()) return false
        val parts = reply.split("\n").map { it.replace(Regex("^[\\s>*#-]+"), "").replace(Regex("^waiting for your ok:[\\s*]*", RegexOption.IGNORE_CASE), "") } +
            listOf(Regex("“([^”]*)”"), Regex("\"([^\"]*)\"")).flatMap { r -> r.findAll(reply).map { it.groupValues[1] }.toList() }
        return parts.any { plain(it) == t }
    }
    private val REF = Regex("\\[((?:bot|phone|laptop):[A-Za-z0-9_-]*|chat\\d+)\\]")
    /**
     * All of a request is shown, whatever its length. Only one longer than this, or one whose detail was cut or couldn't be read before it
     * came here ([detailOf], BrowserRules.UNREAD), isn't whole, and then a yes doesn't count (V127-R4, ONE-S2).
     */
    private const val ALL = 20_000
    private val CUT = Regex("\\n…\\((?:\\d+ more characters|not all of it could be read)\\)$")
    private fun whole(x: Item) = x.detail.length <= ALL && !CUT.containsMatchIn(x.detail)
    /** A link is shown as it's written, so its address is there to be read, not only its words (ONE-S5). */
    private fun withAddress(s: String) = s.replace(Regex("]\\((?=https?://)", RegexOption.IGNORE_CASE)) { "]\\(" }

    class Item(val token: String, val ref: String, val what: String, val detail: String)
    /**
     * The end of a reply: what it put to the user. [items]: the requests in the brief it was written from that still
     * wait. A request counts as put when the AI ends with its [ref] (in [raw], the reply as the AI wrote it) or gives its
     * whole sentence as a line or quotation of its own. [must]: the one it had to ask about (a yes was turned down for
     * it, or it was made just now). The app then shows each in full, word for word, and takes the refs out. Returns the
     * text, and the requests told: only those can be answered by the next plain yes, and only when it is one. If any of them couldn't be
     * shown whole, none is told: the text says so, and where it can be allowed.
     */
    fun closing(reply: String, items: List<Item>, must: String?, raw: String = reply): Pair<String, List<String>> {
        val refs = REF.findAll(raw).map { it.groupValues[1] }.toSet()
        var text = reply.replace(REF, "").replace(Regex("[ \\t]+$", RegexOption.MULTILINE), "").trim()
        val put = items.filter { plain(it.what).isNotEmpty() && (it.token == must || (must == null && it.ref in refs) || saysWhole(text, it.what)) }
        for (x in put) {
            if (x.detail.isNotEmpty() || !saysWhole(text, x.what)) text += (if (text.isEmpty()) "" else "\n\n") + "**Waiting for your OK:** ${x.what}" + if (x.detail.isEmpty()) "" else "\n${x.detail.take(ALL)}"
            if (!whole(x)) text += "\n\n**This isn't all of it, so a yes here doesn't count.** " + if (x.ref.startsWith("chat")) "It can't be allowed from the chat like this." else "Look at it on its card, and allow it there."
        }
        return (if (put.isEmpty()) text else withAddress(text)) to if (put.all { whole(it) }) put.map { it.token } else emptyList()
    }
    /** Which request a plain yes answers: the only one that was put to the user, if it still waits. null: none, or unclear. */
    fun answered(told: List<String>, waiting: List<String>): String? = told.singleOrNull()?.takeIf { it in waiting }

    private val level = Regex("\\b(careful|balanced|auto ?pilot|autonomy|permissions?|ask(ing)? (me )?less|without asking|stop asking|don'?t ask)\\b", RegexOption.IGNORE_CASE)
    private val budget = Regex("\\bbudget\\b|\\bmore (time|calls|minutes)\\b|\\b(give|let|allow)\\b.{0,40}\\bmore\\b", RegexOption.IGNORE_CASE)
    /** The user's own words are about how freely Atlas acts: a plain "yes" to something else must not turn the level up. */
    fun aboutLevel(text: String) = level.containsMatchIn(text)
    /** The user's own words are about a bot's budget. */
    fun aboutBudget(text: String) = budget.containsMatchIn(text)
}
