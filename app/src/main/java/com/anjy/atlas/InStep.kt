package com.anjy.atlas

/**
 * Speaking while the answer is still being written (R35): from the text so far, what can already be said and in which
 * pieces, and what may be shown. Plain logic: no clock, no network, no sound ([Speaker] has the clock).
 *
 * What has been said is always the start of what the finished answer would have sounded like: a piece is only handed
 * over once nothing that may still come can change how it reads. If the finished answer turns out different after all, it
 * is said again from the start, after a word of warning.
 *
 * The same rules as the PC's desktop/renderer/instep.js; tools/voice-stream.json holds both to the same answers.
 */
object InStep {
    /** Said before an answer that replaces one he has already heard part of. */
    const val AGAIN = "Let me start again."
    /** A first sentence longer than this may be cut where a speaker would stop ([Pauses]); any shorter one is said whole. */
    const val CLAUSE_AFTER = 200
    /** An opener shorter than this ("Sure.") waits this long for the next sentence, so they're said in one breath. */
    const val OPENER = 25
    const val OPENER_WAIT_MS = 400L

    /** [raw]: how much of the answer as written; [say]: that much as spoken characters; [text]: everything spoken so far. */
    class Mark(val raw: Int, val say: Int, val text: String)
    /** A piece to say, and where it stands in the script's line. */
    class Take(val text: String, val from: Int, val to: Int)

    private val FENCES = Regex("```")
    private val TOKEN = Regex("""<\|[^|>]{0,40}$""")
    private val DID = Regex("""\(What I did:[^)]*$""")
    private val LINK = Regex("""\]\([^)]*$""")
    private val QUESTION = Regex("""\?["')”’*_]*\s*$""")
    private const val NOTE = "(What I did:"

    /** Something is still open at the end of [t] that may yet swallow or change it: thinking, code, a tool call, a link. */
    private fun open(t: String): Boolean {
        if (FENCES.findAll(t).count() % 2 == 1) return true
        if (t.lastIndexOf("<think>") > t.lastIndexOf("</think>") || TOKEN.containsMatchIn(t) || DID.containsMatchIn(t)) return true
        val line = t.substring(t.lastIndexOf('\n') + 1)
        return Plain.opensToolCall(line) || line.lastIndexOf('[') > line.lastIndexOf(']') || LINK.containsMatchIn(line)
    }
    /** How [t] sounds when more follows it, or null when that can't be told yet. [gap]: what stood after it. */
    private fun steady(t: String, gap: String, clean: (String) -> String): String? =
        if (open(t)) null else clean(t + gap + "Zq").let { if (it.endsWith(" Zq.")) it.dropLast(4) else null }

    /**
     * Where [raw], an answer still being written, can be said up to: a mark for each sentence that is finished. It stops
     * before the first question: a question may be one his "yes" would answer, so it is only said once the whole answer is
     * known. [clause]: with no whole sentence yet, a very long opening may be cut at a strong pause. [from]: the marks found before.
     */
    fun settled(raw: String, clause: Boolean = false, from: List<Mark> = emptyList(), clean: (String) -> String = Plain::spoken): List<Mark> {
        val out = from.toMutableList(); val start = out.lastOrNull()?.raw ?: 0
        for (end in Speech.sentenceEnds(raw)) {
            if (end <= start) continue
            if (QUESTION.containsMatchIn(raw.substring(0, end))) return out
            val s = steady(raw.substring(0, end), if (raw.getOrNull(end) == '\n') "\n" else " ", clean) ?: continue
            if (s.isNotEmpty() && s.length > (out.lastOrNull()?.say ?: 0)) out.add(Mark(end, s.length, s))
        }
        if (clause && out.isEmpty() && raw.length > CLAUSE_AFTER && '?' !in raw) for (n in Pauses.strong(raw).asReversed()) {
            val cut = raw.substring(0, n).trimEnd(); val s = steady(cut, " ", clean)
            if (!s.isNullOrEmpty()) { out.add(Mark(cut.length, s.length, s)); break }
        }
        return out
    }

    private val TAG = Regex("""<[|/a-z_]{0,45}$""")
    private val TOOL_CODE = Regex("""^```(?:tool_\w*|[a-z]*)?\n?\s*(?:$|[{\[]|\w*\(?$)""")
    private val FENCE_TOP = Regex("""^```\w*\n?""")
    private val ID = Regex("""\s*(?:\[\s*|\(\s*(?:id[:\s]+)?|#)[0-9a-fA-F-]{0,36}$""")
    /** What may be shown of an answer still being written: never half a tool call, an id, a token, or the AI's thinking. */
    fun showable(raw: String): String {
        var t = raw
        fun cut(at: Int) { if (at >= 0) t = t.substring(0, at) }
        fun cut(r: Regex) = cut(r.find(t)?.range?.first ?: -1)
        if (t.lastIndexOf("<think>") > t.lastIndexOf("</think>")) cut(t.lastIndexOf("<think>"))
        cut(TAG); cut(TOKEN)
        val did = t.lastIndexOf('(')
        if (did >= 0 && t.indexOf(')', did) < 0 && (NOTE.startsWith(t.substring(did)) || t.startsWith(NOTE, did))) cut(did)
        if (FENCES.findAll(t).count() % 2 == 1) {
            val at = t.lastIndexOf("```"); val code = t.substring(at)
            if (TOOL_CODE.containsMatchIn(code) || Plain.opensToolCall(FENCE_TOP.replace(code, ""))) cut(at)
        }
        cut(ID)
        val nl = t.lastIndexOf('\n') + 1
        if (Plain.opensToolCall(t.substring(nl))) cut(nl)
        return Plain.reply(t)
    }

    /** [t], cut anywhere, with bold that was still open closed, so no stars are seen. */
    fun closed(t: String): String { val x = t.trimEnd().trimEnd('*', '_', '#', '`').trimEnd(); return if (t.isBlank()) "" else if (Regex("""\*\*""").findAll(t).count() % 2 == 1) (if (x.endsWith("**") || Regex("""\*\*""").findAll(x).count() % 2 == 0) x else "$x**") else t }

    /**
     * The answer as it will be said, growing as the AI writes: [feed] with the text so far, [take] for the next piece.
     * Nothing is said twice: an answer that opens with words already said goes on after them.
     */
    class Script(private val clean: (String) -> String = Plain::spoken) {
        /** Everything to say, and how much of it was handed over. */
        private var line = ""; private var taken = 0
        /** The part of the line before this turn; what the turn before said; whether that was this same turn, begun again. */
        private var done = ""; private var before = ""; private var redo = false
        private var marks = listOf<Mark>(); private var ended = false; private var held = false
        /** How many letters stand in the line before this turn's own words, less those left out because they had been said. */
        private var shift = 0

        /** What isn't handed over yet ("" when only signs are left). */
        val left: String get() = line.substring(minOf(taken, line.length)).trim().let { if (it.any { c -> c.isLetterOrDigit() }) it else "" }

        /** [say]: this turn as speech so far. False when it doesn't continue what was already handed over. */
        private fun put(say: String, whole: Boolean): Boolean {
            var s = say; val b = before; var cut = 0
            if (b.isNotEmpty()) {
                if (s == b || s.startsWith("$b ")) { s = s.substring(b.length).trim(); cut = if (s.isEmpty()) -b.length else -b.length - 1 }
                else if (b.startsWith(s) && (!whole || !redo)) s = ""   // maybe the same words again: wait and see
                else if (redo) { s = "$AGAIN $s"; cut = AGAIN.length + 1 }
            }
            val l = if (done.isNotEmpty() && s.isNotEmpty()) "$done $s" else done + s
            if (!l.startsWith(line.substring(0, taken))) return false
            line = l; shift = done.length + (if (done.isNotEmpty() && s.isNotEmpty()) 1 else 0) + cut; return true
        }
        fun feed(raw: String): Boolean {
            if (ended || held) return true
            marks = settled(raw, clause = line.isEmpty(), from = marks, clean = clean)
            if (put(marks.lastOrNull()?.text ?: return true, false)) return true
            held = true; return false   // it reads differently now: nothing more until the whole answer is known
        }
        /** The turn ended with a tool call; what it said stands, the answer follows. [keep] false: what wasn't handed over yet is left unsaid. */
        fun close(raw: String, keep: Boolean = true) {
            val all = Speech.sentences(clean(raw)); val q = all.indexOfFirst { QUESTION.containsMatchIn(it) }
            if (!held) put((if (q < 0) all else all.subList(0, q)).joinToString(" "), true)
            // what's left unsaid begins after the sentence being said, never in the middle of it
            if (!keep) line = line.substring(0, if (taken <= done.length || line.substring(0, taken).trimEnd().last() in ".!?…\"”’)") taken else Speech.sentenceEnds("$line ").firstOrNull { it >= taken } ?: line.length)
            turn()
        }
        private fun turn() { before = line.substring(done.length).trim(); done = line; redo = false; marks = emptyList(); held = false }
        /** A line of its own, between two turns. */
        fun aside(text: String) { val s = clean(text); if (s.isEmpty() || s == before) return; line = if (line.isEmpty()) s else "$line $s"; turn() }
        /** The AI dropped out and begins again; only the first [heard] characters were really said. */
        fun restart(heard: Int = taken) {
            val at = maxOf(heard, done.length)
            taken = minOf(taken, heard); marks = emptyList(); held = false
            if (at > done.length) { before = line.substring(done.length, at).trim(); redo = true; done = line.substring(0, at) }
            line = done
        }
        /** The finished answer. False when it isn't the one being said: [restart], then [end] again. */
        fun end(text: String): Boolean {
            val say = clean(text); if (!put(say, true)) return false
            marks = marks.filter { it.say < say.length && it.raw < text.length } + Mark(text.length, say.length, say); ended = true; return true
        }
        /**
         * The voice has got to [at] in the line: how much of the answer as written that is, or null when this answer hasn't
         * begun to be said (what's heard still belongs to the words before it).
         */
        fun written(at: Int): Int? {
            val say = at - shift; if (say <= 0) return if (at > 0 && at >= line.length && ended) marks.lastOrNull()?.raw else null
            var a = 0; var b = 0
            for (m in marks) { if (say <= m.say) return b + ((m.raw - b).toLong() * (say - a) / maxOf(1, m.say - a)).toInt(); a = m.say; b = m.raw }
            return b
        }
        /** The next piece to say, of at most [limit] characters where sentences allow, or null. [whole]: this voice sends a piece only once it's all made. [opening]: another way to cut it. */
        fun take(limit: Int, rest: Int = limit, whole: Boolean = false, opening: ((String) -> String)? = null): Take? {
            if (left.isEmpty()) return null
            while (taken < line.length && (line[taken].isWhitespace() || line[taken] in ".,;:!?")) taken++   // a full stop a line's end added after what was already said
            val lead = line.substring(taken); val full = opening?.invoke(lead) ?: Speech.chunks(lead, limit, rest).first()
            // a voice that sends nothing until all of it is made: a very long first sentence is cut here too
            val cut = if (whole && opening == null && taken == 0 && full.length > CLAUSE_AFTER && Speech.sentences(full).size == 1) Pauses.strong(full).firstOrNull { it <= CLAUSE_AFTER } else null
            val text = if (cut != null) full.substring(0, cut).trim() else full
            val from = taken + maxOf(0, lead.indexOf(text)); taken = from + text.length
            return Take(text, from, taken)
        }
        /** Only an opener is there yet ("Sure."), and more may be on its way. */
        val opener get() = !ended && taken == 0 && left.length < OPENER
        /** The rest will be said some other way, or not at all. */
        fun skip() { taken = line.length }
    }
}
