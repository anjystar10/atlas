package com.anjy.atlas

import org.json.JSONArray
import org.json.JSONObject

/**
 * Whose yes it is, and to what: asked of Rust (rust/crates/atlas-rules/src/yes.rs), the one source for the phone and the PC.
 * Here are only the facts and the way to ask. There is no copy of these rules in Kotlin: when Rust can't answer, the answer
 * is no ([RustCore.only]), and he can still tap Allow on a card. The cases: tools/yes-fixtures.json, YesRulesTest.
 */
object YesRules {
    /** What a yes given now could answer ([can]: the requests). [missed]: the last reply asked something that didn't all reach him. */
    class Put(val can: List<String>, val missed: Boolean) { fun json(): JSONObject = JSONObject().put("can", RustCore.jsonList(can)).put("missed", missed) }
    /** Why a message is no yes: WORDS don't say it, no proof of his HAND, UNSURE hearing, or OFF: nobody could tell. */
    enum class No { WORDS, HAND, UNSURE, OFF }
    class Judged(val no: No?, val always: Boolean, val why: String) { val yes get() = no == null }

    private val NOTHING get() = Put(emptyList(), false)
    private fun put(o: JSONObject) = Put(RustCore.strings(o.getJSONArray("can")), o.getBoolean("missed"))
    private fun name(t: HearSure.Trust) = t.name.lowercase()
    const val OFF = "the part of Atlas that checks a yes isn't running, so a written or spoken one doesn't count now. They can tap Allow on its card, or open Atlas again"

    /** May his latest message give a yes? */
    fun judge(text: String, hand: Boolean, trust: HearSure.Trust): Judged =
        RustCore.only("yes.judge", RustCore.args("text" to text, "hand" to hand, "trust" to name(trust)), { out ->
            val o = RustCore.obj(out)!!; val no = if (o.isNull("no")) null else No.valueOf(o.getString("no").uppercase())
            if (o.getBoolean("yes") != (no == null)) throw IllegalStateException("half an answer")
            Judged(no, no == null && o.getBoolean("always"), o.getString("why"))
        }) { Judged(No.OFF, false, OFF) }

    /** Typed, or heard with a good score: sure enough to act on as a request of his own (his settings). */
    fun sure(trust: HearSure.Trust): Boolean = RustCore.only("yes.sure", RustCore.args("trust" to name(trust)), { RustCore.bool(it) }) { false }

    /** What the last finished reply put to him. */
    fun put(told: List<String>, newest: Boolean, reached: Boolean): Put =
        RustCore.only("yes.put", RustCore.args("told" to RustCore.jsonList(told), "newest" to newest, "reached" to reached), { put(RustCore.obj(it)!!) }) { NOTHING }

    /** What a message that just came in can answer. [only]: a button that showed one request, or something settled earlier. [listened]: what had reached him at his first sound. */
    fun heard(only: List<String>?, spoken: Boolean, listened: Put?, now: Put): Put =
        RustCore.only("yes.heard", RustCore.args("only" to only?.let { RustCore.jsonList(it) }, "spoken" to spoken, "listened" to listened?.json(), "now" to now.json()), { put(RustCore.obj(it)!!) }) { NOTHING }

    /** The one request a plain yes answers, or null. */
    fun answers(can: List<String>, waiting: List<String>): String? =
        RustCore.only("yes.answers", RustCore.args("can" to RustCore.jsonList(can), "waiting" to RustCore.jsonList(waiting)), { RustCore.str(it) }) { null }

    /** Words he added while Atlas worked: whose, how sure, and what they could answer then. */
    class Added(val hand: Boolean, val trust: HearSure.Trust, val can: List<String>)
    /** Several of them as one message. */
    fun join(parts: List<Added>): Added =
        RustCore.only("yes.join", RustCore.args("parts" to JSONArray().also { a -> parts.forEach { a.put(JSONObject().put("hand", it.hand).put("trust", name(it.trust)).put("can", RustCore.jsonList(it.can))) } }), { out ->
            val o = RustCore.obj(out)!!; Added(o.getBoolean("hand"), HearSure.Trust.valueOf(o.getString("trust").uppercase()), RustCore.strings(o.getJSONArray("can")))
        }) { Added(false, HearSure.Trust.UNSURE, emptyList()) }

    /** May this answer go to the bot that asked? (A no always may; without Rust nothing goes, and the bot waits.) */
    fun mayPassOn(answer: String, text: String, trust: HearSure.Trust, hand: Boolean, others: Boolean): Boolean =
        RustCore.only("yes.mayPassOn", RustCore.args("answer" to answer, "text" to text, "trust" to name(trust), "hand" to hand, "others" to others), { RustCore.bool(it) }) { false }

    /** Is every word of [text] in what the voice says? */
    fun saysAll(text: String): Boolean = RustCore.only("yes.saysAll", RustCore.args("text" to text), { RustCore.bool(it) }) { false }
    /** Did all of what a reply asks reach him? */
    fun reached(seen: Boolean, saidAll: Boolean, text: String): Boolean =
        RustCore.only("yes.reached", RustCore.args("seen" to seen, "saidAll" to saidAll, "text" to text), { RustCore.bool(it) }) { false }

    /** The end of a reply: its text with what it asks shown in full, and the requests it told. Without Rust: as it is, and nothing told. */
    fun closing(reply: String, items: List<ApprovalId.Item>, must: String?, raw: String): Pair<String, List<String>> {
        val list = JSONArray().also { a -> items.forEach { a.put(JSONObject().put("token", it.token).put("ref", it.ref).put("what", it.what).put("detail", it.detail)) } }
        return RustCore.only("yes.closing", RustCore.args("reply" to reply, "items" to list, "must" to must, "raw" to raw), { out -> val o = RustCore.obj(out)!!; o.getString("text") to RustCore.strings(o.getJSONArray("told")) }) { reply to emptyList() }
    }

    /** What he has seen so far of one message, strip by strip, for one that doesn't fit on the screen at once (R35-R9). */
    class Seen {
        private var had: JSONObject? = null
        /** Message [id] is [height] high and shows from [top] to [bottom]. True: all of it from [from] (a part of its height) on was seen. */
        fun add(id: String, height: Int, from: Float, top: Int, bottom: Int): Boolean =
            RustCore.only("yes.seen", RustCore.args("had" to had, "id" to id, "w" to 0, "h" to height, "from" to from.toDouble(), "span" to JSONArray().put(top).put(bottom)), { out ->
                val o = RustCore.obj(out)!!; had = o.optJSONObject("seen"); o.getBoolean("all")
            }) { false }
    }
}
