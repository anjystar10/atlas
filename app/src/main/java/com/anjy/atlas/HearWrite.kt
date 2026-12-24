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
     * Whisper (Groq) is unsure, the next engine listens too ([HearSure.settle]). After an unsure laptop, a next engine
     * that hears nothing means nothing was said (the laptop can write noise down as the names it was told to expect),
     * and an unsure Whisper takes the laptop's place and is checked in its turn; but a no the laptop heard is kept. [go]: false once he has pressed Cancel; it's asked before anything is sent.
     */
    fun piece(engines: List<String>, go: () -> Boolean = { true }, ask: (Int) -> Speech.Transcript): Speech.Transcript {
        var last: Exception? = null
        var unsure: Speech.Transcript? = null
        var laptops = false   // the unsure words are the laptop's
        for ((i, id) in engines.withIndex()) {
            if (!go()) throw Stopped()
            try {
                val t = ask(i)
                val first = unsure
                if (first == null) {
                    if (t.text.isBlank() || !t.unsure || (id != "groq" && id != LaptopHear.ID)) return t
                    unsure = t; laptops = id == LaptopHear.ID   // a second opinion
                    continue
                }
                if (laptops && t.text.isBlank()) return if (Crew.refused(first.text)) first else t
                if (laptops && t.unsure && id == "groq") {
                    if (!Crew.refused(first.text) || Crew.refused(t.text)) unsure = t
                    laptops = false; continue
                }
                if (laptops && t.unsure && Crew.refused(t.text)) return t   // a no is never lost, whoever heard it
                return if (t.text.isBlank() || (t.unsure && id != "openai")) first else HearSure.settle(first, t)
            } catch (e: Stopped) { throw e } catch (e: Exception) { if ((last as? Gemini.Failure)?.offline != true) last = e }
        }
        return unsure ?: throw last ?: IllegalStateException("no speech model has a key")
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
