package com.anjy.atlas

/**
 * Long talk: one recording cut into overlapping pieces, each small enough for every speech service, and their words
 * joined again without doubling or losing any (board item R22). Pure: frames in, frames out. The PC's copy is
 * desktop/renderer/hearlong.js; both are held to tools/hearing-fixtures.json.
 *
 * Where to cut: in the longest pause between 35 and 55 seconds. Both pieces then share up to a second of that quiet, so
 * no word is cut or heard twice, and the words are simply put one after the other. When he never paused, the pieces
 * share 3 seconds of speech instead, and the words both of them have are kept once.
 */
object HearLong {
    /** The most he can say at once. He's told a minute before, and when it's reached. */
    const val LONGEST_MS = 10 * 60_000
    private const val PIECE = 55_000 / Speech.FRAME_MS
    private const val EARLIEST = 35_000 / Speech.FRAME_MS
    private const val PAUSE = 300 / Speech.FRAME_MS
    private const val QUIET_SHARE = 500 / Speech.FRAME_MS
    private const val VOICE_SHARE = 3000 / Speech.FRAME_MS

    /** Frames [from, to). [voiced]: it starts with speech the last piece has too. */
    data class Piece(val from: Int, val to: Int, val voiced: Boolean)

    /** [loud]: per frame, whether it was voice. */
    fun pieces(loud: BooleanArray): List<Piece> {
        val out = mutableListOf<Piece>()
        var s = 0; var voiced = false
        while (loud.size - s > PIECE) {
            var best = 0; var at = 0; var run = 0
            for (i in s + EARLIEST until s + PIECE) { run = if (loud[i]) 0 else run + 1; if (run > best) { best = run; at = i + 1 - run } }
            if (best >= PAUSE) {
                val mid = at + best / 2; val half = minOf(best / 2, QUIET_SHARE)
                out.add(Piece(s, mid + half, voiced)); s = mid - half; voiced = false
            } else { out.add(Piece(s, s + PIECE, voiced)); s += PIECE - VOICE_SHARE; voiced = true }
        }
        out.add(Piece(s, loud.size, voiced))
        // a piece with no voice in it (the quiet after a long talk) isn't sent: speech models invent words for silence
        return out.filter { voicedMs(loud, it) >= MIN_VOICE_MS }.ifEmpty { out }
    }
    private const val MIN_VOICE_MS = 150
    /** How much voice there is in a piece. */
    fun voicedMs(loud: BooleanArray, p: Piece): Int = (p.from until p.to).count { loud[it] } * Speech.FRAME_MS

    /**
     * When Atlas opened the microphone itself (after an answer, or while it works) nobody may be there, and a
     * television could hold it open. So after three minutes a pause of a second ends it, and after four, half a second:
     * always in a pause, never in the middle of a word. When he started it, he has the whole ten minutes and his own
     * pace.
     */
    const val EASY_MS = 3 * 60_000
    fun easyPause(ms: Int): Int = if (ms < EASY_MS) Int.MAX_VALUE else if (ms < EASY_MS + 60_000) 1000 else 500

    /** [doubt]: the shared words weren't the same in both pieces, or couldn't be found. */
    data class Joined(val text: String, val doubt: Boolean)
    private fun words(s: String) = s.trim().split(Regex("""\s+""")).filter { it.isNotEmpty() }
    private fun norm(w: String) = w.lowercase().replace(Regex("""[^\p{L}\p{N}]+"""), "")
    private const val REACH = 24
    private const val EDGE = 3
    private class Match(val i: Int, val j: Int, val k: Int, val spare: Int)

    /**
     * [a] then [b]. [voiced]: they share about 3 seconds of speech, so the words both have are kept once. At the edge
     * of a piece a word can be cut in half; up to 3 such words are dropped, because the other piece heard them whole.
     * When the shared words can't be found both are kept: a word twice is better than a word lost.
     */
    fun join(a: String, b: String, voiced: Boolean): Joined {
        val wa = words(a); val wb = words(b)
        if (wa.isEmpty() || wb.isEmpty()) return Joined((wa.ifEmpty { wb }).joinToString(" "), voiced)
        if (!voiced) return Joined((wa + wb).joinToString(" "), false)
        val x = wa.map { norm(it) }; val y = wb.map { norm(it) }
        var best: Match? = null
        for (i in maxOf(0, x.size - REACH) until x.size) for (j in 0..minOf(EDGE, y.size - 1)) {
            var k = 0
            while (i + k < x.size && j + k < y.size && k < REACH && x[i + k].isNotEmpty() && x[i + k] == y[j + k]) k++
            val spare = x.size - i - k + j
            if (k == 0 || x.size - i - k > EDGE || (k == 1 && (spare > 1 || x[i].length < 4))) continue
            val m = best
            if (m == null || k > m.k || (k == m.k && spare < m.spare)) best = Match(i, j, k, spare)
        }
        val m = best ?: return Joined((wa + wb).joinToString(" "), true)
        return Joined((wa.take(m.i + m.k) + wb.drop(m.j + m.k)).joinToString(" "), m.spare > 0)
    }
    /** The words of every piece as one text. [parts]: a piece's words, and whether it starts with shared speech. */
    fun joinAll(parts: List<Pair<String, Boolean>>): Joined {
        var all = Joined(parts.firstOrNull()?.first?.trim() ?: "", false)
        for ((text, voiced) in parts.drop(1)) { val r = join(all.text, text, voiced); all = Joined(r.text, all.doubt || r.doubt) }
        return all
    }

    const val OPENING = "Getting the microphone ready…"
    const val LISTENING = "Listening…"
    const val STILL = "Still listening…"
    const val SOON = "Still listening… pause and I’ll answer"
    const val LAST_MINUTE = "Still listening… less than a minute left"
    const val FULL = "That's 10 minutes, the most I can hear at once. Writing it down…"
    const val AGAIN = "That didn’t get through. Trying again…"
    const val WRITING = "…"
    private val CUES = setOf(OPENING, LISTENING, STILL, SOON, LAST_MINUTE, FULL, AGAIN)
    /** What to show while the microphone is open: [ms] since it opened, [pausing]: he has paused mid-sentence, [byItself]: Atlas opened it. */
    fun cue(ms: Int, pausing: Boolean, byItself: Boolean = false): String = if (ms >= LONGEST_MS - 60_000) LAST_MINUTE else if (byItself && ms >= EASY_MS) SOON else if (pausing || ms >= 45_000) STILL else LISTENING
    /** One of these lines, not words he said. */
    fun isCue(t: String?): Boolean = t in CUES
}
