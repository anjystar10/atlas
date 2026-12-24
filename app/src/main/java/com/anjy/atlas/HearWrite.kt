package com.anjy.atlas

/**
 * Turning a recording into words, without the network or Android (board item R22): which pieces are sent, which engine's
 * words are used, how far the result can be trusted, and that nothing more is sent after Cancel. Hear.kt gives it the
 * services; HearingTest runs it with made-up ones. The PC does the same in voice.js (writeDown, writePiece).
 */
object HearWrite {
    /** He pressed Cancel. */
    class Stopped : Exception("cancelled")

    /**
     * One piece, written down by the first of [engines] that manages it ([ask] throws when it can't). When the laptop or
     * Whisper (Groq) is unsure, the next engine listens too, and its words are weighed against each unsure one
     * ([HearSure.settle]). [go]: false once he has pressed Cancel; it's asked before anything is sent.
     */
    fun piece(engines: List<String>, go: () -> Boolean = { true }, ask: (Int) -> Speech.Transcript): Speech.Transcript {
        var last: Exception? = null
        val unsure = mutableListOf<Speech.Transcript>()
        // nobody was surer: the first engine's words, unless another heard a no
        fun best() = unsure.firstOrNull { Crew.refused(it.text) } ?: unsure.first()
        for ((i, id) in engines.withIndex()) {
            if (!go()) throw Stopped()
            try {
                val t = ask(i)
                if (unsure.isEmpty() && (t.text.isBlank() || !t.unsure)) return t
                if (t.text.isBlank()) return best()
                if (t.unsure && (id == LaptopHear.ID || id == "groq")) { unsure.add(t); continue }   // the next one's opinion too
                if (unsure.isEmpty()) return t
                return if (t.unsure && id != "openai") best() else unsure.foldRight(t) { u, r -> HearSure.settle(u, r) }
            } catch (e: Stopped) { throw e } catch (e: Exception) { if ((last as? Gemini.Failure)?.offline != true) last = e }
        }
        return if (unsure.isNotEmpty()) best() else throw last ?: IllegalStateException("no speech model has a key")
    }

    /**
     * The words of [rec], piece by piece when it's long ([HearLong]). What each piece said stays with the recording
     * ([Recording.done]), so trying again sends only the pieces still missing. [afterWake]: it may start with what's
     * left of "Hey Atlas". [ear]: one piece's sound to its words.
     */
    fun down(rec: Recording, hint: String, afterWake: Boolean = false, go: () -> Boolean = { true }, ear: (ByteArray) -> Speech.Transcript): Speech.Transcript {
        val step = Hear.RATE * Speech.FRAME_MS / 1000 * 2
        val pieces = HearLong.pieces(rec.loud)
        val heard = pieces.map { p ->
            rec.done[p.from] ?: run {
                if (!go()) throw Stopped()
                ear(rec.pcm.copyOfRange((p.from * step).coerceAtMost(rec.pcm.size), (p.to * step).coerceAtMost(rec.pcm.size))).also { rec.done[p.from] = it }
            }
        }
        val all = HearLong.joinAll(heard.mapIndexed { i, t -> Speech.fixHeard(t.text, HearLong.voicedMs(rec.loud, pieces[i]), hint, t.trust) to pieces[i].voiced })
        val trust = HearSure.whole(heard.map { it.trust }, all.doubt, rec.speechMs)
        var text = Speech.fixHeard(all.text, rec.speechMs, hint, trust)
        if (afterWake) text = Speech.dropWakeLeftover(text)
        return Speech.Transcript(text, heard.firstNotNullOfOrNull { it.language }, all.doubt || heard.any { it.unsure }, trust)
    }
}
