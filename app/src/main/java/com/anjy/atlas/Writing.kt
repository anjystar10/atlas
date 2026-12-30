package com.anjy.atlas

import java.io.InterruptedIOException

/**
 * The words of an answer on their way from the AI to the screen and the voice. Each time there are more, every key on
 * this phone is taken out first, also one that is only half there yet ([KeyEcho.maskSoFar]); then [show] gets what may be
 * on screen and [say] what the voice may choose from ([InStep]). [again]: the AI dropped out in the middle and starts
 * over, so what comes next isn't the rest of what came before. Runs on the network's thread.
 */
class Writing(private val keys: List<String>, private val wanted: () -> Boolean, private val show: (String) -> Unit, private val say: (String) -> Unit,
              private val again: () -> Unit, private val now: () -> Long = { System.nanoTime() / 1_000_000 }) {
    /** He asked for something to be done, or it is being done: nothing counts before the turn is over but a first "On it." ([Asks]). */
    @Volatile var held = false
    private var had = 0            // how much of this turn was written before
    private var lookedAt = -1L
    private var seen = 0

    /** The AI is asked (or asked again: another try, another key or service). */
    fun begin() { if (had > 0) again(); had = 0; seen = 0; lookedAt = -1L }
    fun turnOver() { had = 0 }

    /** The answer so far, as the service wrote it. Throws once nobody wants it, which ends the connection. */
    fun more(text: String) {
        if (!wanted()) throw InterruptedIOException("stopped")
        val fresh = text.substring(minOf(seen, text.length)); had = text.length
        // words can come many times a second: looked at when a sentence may have ended, and otherwise a few times a second
        // (a long one less often: each look goes over all of it)
        val ends = text.length < 2000 && (fresh.any { it in ".!?…\n,;" } || (seen > 0 && text[seen - 1] in ".!?…,;"))
        if (lookedAt >= 0 && !ends && now() - lookedAt < maxOf(EVERY_MS, text.length / 20L)) return
        seen = text.length; lookedAt = now()
        val t = KeyEcho.maskSoFar(text, keys)
        if (held) { val now = Asks.neutralStart(t); say(if (now.isEmpty()) "" else "$now "); show(now) } else { say(t); show(InStep.seenEarly(t)) }
    }
    private companion object { const val EVERY_MS = 80L }
}
