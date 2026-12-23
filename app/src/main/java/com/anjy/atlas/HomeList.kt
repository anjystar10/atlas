package com.anjy.atlas

/**
 * What Home puts first, with no screen in it: what waits for the user, then what is due, then what got finished. The
 * PC's copy is desktop/renderer/homelist.js; both follow the same order and the same rules.
 */
object HomeList {
    /** The most of a request a row shows before Allow has to show it whole. */
    const val SHOWN = 100
    private const val DAY = 86_400_000L

    enum class Kind { APPROVAL, PC, QUESTION, CHECK, LATE, DUE, DONE }
    /** One row. [token]: for an approval, the request exactly as this row shows it (ApprovalId.token). */
    data class Item(val kind: Kind, val id: String, val title: String, val note: String, val token: String? = null)
    class Due(val id: String, val title: String, val at: Long?, val status: String)

    /** A request the user's PC waits on now (LinkTasks.waiting). */
    class Pc(val id: String, val what: String, val at: Long, val note: String = "Your PC is waiting for your OK")

    private fun clip(s: String?): String { val t = (s ?: "").replace(Regex("\\s+"), " ").trim(); return if (t.length > SHOWN) t.take(SHOWN - 1).trimEnd() + "…" else t }

    /** Waiting things are never left out; the rest fills up to [max]. */
    fun items(jobs: List<BotJob>, tasks: List<Due>, openStates: Set<String>, now: Long, nameOf: (BotJob) -> String?, whenSaid: (Long) -> String, max: Int = 4, pc: List<Pc> = emptyList()): List<Item> {
        val top = jobs.filter { it.parent == null }; fun who(j: BotJob) = nameOf(j)?.ifBlank { null } ?: "A bot"
        val waiting = (top.filter { it.state in BotRules.WAITING_ON_USER }.map { j ->
            val a = j.approval
            j.updatedAt to when {
                j.state == BotRules.AWAITING_APPROVAL && a != null -> Item(Kind.APPROVAL, j.id, clip(a.what), "${who(j)} is waiting for your OK", ApprovalId.token(a))
                j.state == BotRules.AWAITING_ANSWER -> Item(Kind.QUESTION, j.id, clip(j.question?.ifBlank { null } ?: "It has a question"), "${who(j)} is asking")
                else -> Item(Kind.CHECK, j.id, clip(j.goal), "${who(j)} needs you to check this")
            }
        } + pc.map { it.at to Item(Kind.PC, it.id, clip(it.what), it.note) }).sortedBy { it.first }.map { it.second }
        val open = tasks.filter { it.status in openStates && it.at != null && it.at < now + DAY }.sortedBy { it.at }
            .map { Item(if (it.at!! <= now) Kind.LATE else Kind.DUE, it.id, clip(it.title), whenSaid(it.at)) }
        val done = top.filter { it.state == BotRules.COMPLETED && now - it.updatedAt < DAY / 2 }.sortedByDescending { it.updatedAt }.map { Item(Kind.DONE, it.id, clip(it.goal), "${who(it)} finished") }
        return waiting + (open + done).take(maxOf(0, max - waiting.size))
    }

    private val WORDS = listOf("", "One thing.", "Two things.", "Three things.", "Four things.", "Five things.", "Six things.")
    /** The line under the greeting: how many there are, in words. */
    fun countLine(n: Int) = if (n == 0) "Nothing needs you." else WORDS.getOrNull(n) ?: "$n things."
    fun greeting(hour: Int) = when { hour < 5 -> "Still up"; hour < 12 -> "Good morning"; hour < 18 -> "Good afternoon"; else -> "Good evening" }

    /**
     * What a list on screen was last drawn from. A working bot says something several times a minute, and a list drawn
     * again under a finger loses the tap: the same words are left as they are.
     */
    class Drawn { private var says: Any? = null; fun isNew(now: Any): Boolean { if (now == says) return false; says = now; return true } }

    /** What a tap on Allow does with the request [a] waiting now, when the row showed [token]. */
    enum class Yes { CHANGED, SHOW_WHOLE, ALLOW }
    fun yes(a: Approval?, token: String?): Yes = when {
        a == null || a.decision != null || token == null || ApprovalId.token(a) != token -> Yes.CHANGED   // another one waits by now, or none
        a.detail.isNotEmpty() || a.what.length > SHOWN -> Yes.SHOW_WHOLE                                    // the row didn't show all of it
        else -> Yes.ALLOW
    }
}
