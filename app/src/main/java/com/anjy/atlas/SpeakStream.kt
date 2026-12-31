package com.anjy.atlas

/** How a voice likes its words: how soon to start, how long a piece may be, how far ahead to make the next. */
class SpeakKind(
    /** Wait this long after the first sentence, in case the whole reply is there by then: it saves a request (Gemini allows few). */
    val graceMs: Long,
    /** The longest first piece and the longest after it, in letters. */
    val first: Int, val rest: Int,
    /** Pieces made at the same time. */
    val atOnce: Int,
    /** The next piece is asked for when less than this is left to hear; [soonMs] while the reply is still being written. */
    val aheadMs: Long, val soonMs: Long,
    /** Its own way of choosing the first piece from whole sentences, if it has one. */
    val opening: ((String) -> String)? = null,
    /** The same for the pieces after it. */
    val next: ((String) -> String)? = null,
    /** It sends a piece only once all of it is made. */
    val whole: Boolean = false,
) {
    companion object {
        /** Sound that arrives as it's made: a long piece starts as soon as a short one, so there's no need for many requests. */
        val CLOUD = SpeakKind(0, Speech.NATURAL_REST, Speech.NATURAL_REST, 2, 9_000, 4_000)
        val GEMINI = SpeakKind(250, Speech.NATURAL_REST, Speech.NATURAL_REST, 2, 9_000, 4_000)
        /** OpenAI's comes whole too, and one request at a time (it closes on 6 January 2027; then the next voice speaks). */
        val WHOLE = SpeakKind(0, Speech.NATURAL_FIRST, Speech.NATURAL_REST, 1, 20_000, 20_000, whole = true)
        /** Each piece comes whole, so the first is short; no limit on how many. */
        val LAPTOP = SpeakKind(0, 140, 320, 1, 20_000, 20_000, whole = true)
        val PHONE = SpeakKind(0, 60, 220, 1, 30_000, 30_000, { VoiceRules.pieces(it).first() }, { VoiceRules.later(it).first() }, whole = true)
        fun of(engine: String?) = when (engine) { LocalVoice.ID, LocalVoice.BACKUP -> PHONE; LaptopVoice.ID -> LAPTOP; "gemini" -> GEMINI; "openai" -> WHOLE; else -> CLOUD }
    }
}

/**
 * Speaks a reply piece by piece while it's being written: [InStep] says which words may be said, this decides when to
 * have them made and plays them one after another. [make] has one piece spoken (blocking, on a thread of its own),
 * handing over the sound as it comes; [out] is the loudspeaker. No Android and no network, so it is tested with a
 * pretend AI and a pretend voice (SpeakStreamTest).
 *
 * What it promises: nothing is said twice or left out, nothing sounds after [stop], and [Tell.done] comes exactly once,
 * after the last sound, unless it was stopped.
 */
class Speaker(private val kind: SpeakKind, clean: (String) -> String, private val make: Make, private val out: Out, private val tell: Tell) {
    /** Someone who can speak a piece. Throws when no voice could; [Broke] when they gave up part-way. */
    fun interface Make { fun speak(text: String, before: String?, after: String?, sink: Sink) }
    /** Where the sound of a piece goes. [gone]: nobody wants it any more. */
    interface Sink { val gone: Boolean; fun sound(rate: Int, speed: Float, pcm: ByteArray) }
    /** The loudspeaker: [play] returns once the sound is on its way, holding back when it's well ahead. */
    interface Out {
        fun play(rate: Int, speed: Float, pcm: ByteArray)
        /** How much of what it was given is still to be heard, in ms of listening. */
        fun leftMs(): Long
        /** Returns when all of it has been heard (or [stop] was called). */
        fun drain()
        fun stop()
    }
    interface Tell {
        /** Sound starts, after a silence. */
        fun sound() {}
        /** Nothing to say just now, but more may come (Atlas is working). */
        fun quiet() {}
        /** All of it has been said. */
        fun done() {}
        /** No voice could say [rest], the end of the reply. [done] isn't called. */
        fun cant(rest: String) {}
        /** The voice ran dry for [ms] in the middle. */
        fun gap(ms: Long) {}
        /** The first words that can be said are known; a piece was asked for; the first sound came. Quick work only: [Speaker] waits for these. */
        fun firstWords() {}
        fun asked() {}
        fun firstAudio() {}
    }
    /** No voice could go on: [rest] of the piece wasn't said. */
    class Broke(val rest: String, why: String?) : Exception(why)

    private class Bit(val rate: Int, val speed: Float, val pcm: ByteArray)
    /** [from] and [to]: where it stands in the script's line. */
    private inner class Piece(val text: String, val from: Int, val to: Int) : Sink {
        /** When it began and how long it is, in ms of the whole reply's sound. */
        var began = 0L; val plays get() = if (over) maxOf(1L, gotMs) else maxOf(gotMs + 1, (text.length * perLetter).toLong())
        val bits = ArrayDeque<Bit>(); var gotMs = 0L; var over = false; var broke: String? = null; var started = false; var dropped = false; var making = true
        val hereMs get() = bits.sumOf { ms(it.rate, it.speed, it.pcm.size) }
        override val gone get() = synchronized(lock) { dropped || stopped }
        override fun sound(rate: Int, speed: Float, pcm: ByteArray) {
            if (pcm.isEmpty()) return
            synchronized(lock) {
                if (dropped || stopped) return
                if (!anyAudio) { anyAudio = true; tell.firstAudio() }
                // in small steps, so Stop is heard at once
                val step = maxOf(2, rate * SLICE_MS / 1000 * 2); var i = 0
                while (i < pcm.size) { bits.add(Bit(rate, speed, pcm.copyOfRange(i, minOf(pcm.size, i + step)))); i += step }
                gotMs += ms(rate, speed, pcm.size); lock.notifyAll()
            }
        }
    }

    private val lock = Object()
    private val script = InStep.Script(clean)
    private var stopped = false; private var ended = false; private var anyAudio = false
    private var readyAt = -1L             // when there was first something to say
    private var resting = false           // the AI is using a tool: silence isn't a gap
    private val queue = ArrayList<Piece>()
    private var asking = 0; private var asks = 0; private var last: String? = null
    private var heardTo = 0               // how far in the line his ears have got, or will with the piece now playing
    private var given = 0L                // how much sound the loudspeaker was given, in ms
    private val begun = ArrayList<Piece>()   // the pieces begun, for [written]
    private var perLetter = 66.0          // ms of listening a letter takes, learned from the pieces made
    /** How many pieces were asked for. */
    val requests get() = synchronized(lock) { asks }
    val live get() = synchronized(lock) { !stopped }

    private fun now() = System.nanoTime() / 1_000_000
    private fun ms(rate: Int, speed: Float, bytes: Int) = (bytes / 2 * 1000L / rate / speed).toLong()

    init {
        Thread({ plan() }, "atlas-say-plan").apply { isDaemon = true }.start()
        Thread({ play() }, "atlas-say").apply { isDaemon = true }.start()
    }

    private fun <T> change(f: () -> T): T? = synchronized(lock) {
        if (stopped || ended) return@synchronized null
        f().also { if (readyAt < 0 && script.left.isNotEmpty()) { readyAt = now(); tell.firstWords() }; lock.notifyAll() }
    }
    /** The answer as far as it's written. */
    fun feed(raw: String) { change { resting = false; script.feed(raw) } }
    /**
     * The words so far were followed by a tool call. The first ones after his question are said ("Let me check."), so he
     * hears at once that Atlas is on it. With a voice that allows few requests, later ones not asked for yet are only shown.
     */
    fun close(raw: String) { change { script.close(raw, keep = asks == 0 || kind.graceMs == 0L); resting = true } }
    /** The AI dropped out and begins its answer again (another try, another key or service). */
    fun again() { change { takeBack() } }
    /** Pieces he hasn't begun to hear are taken back: what comes instead may differ. */
    private fun takeBack() {
        queue.filter { !it.started }.forEach { it.dropped = true; queue.remove(it); if (it.making) { it.making = false; asking-- } }
        script.restart(heardTo)
    }
    /** A line said now, on its own (the `say` tool); the answer goes on after it. */
    fun line(text: String) { change { script.aside(text); resting = true } }
    /** The reply as it finally is. If it isn't what was being said, Atlas says so and starts again. */
    fun end(text: String) { change { if (!script.end(text)) { takeBack(); script.end(text) }; resting = false; ended = true } }
    /**
     * How much of the answer as written his ears have got to, [leadMs] ahead of the sound so a word is on screen as it's
     * said; null before any of it is heard, [ALL] while Atlas works.
     */
    fun written(leadMs: Long = 250): Int? = synchronized(lock) {
        if (resting) return ALL
        if (begun.isEmpty()) return null
        val at = given - out.leftMs() + leadMs; val p = begun.lastOrNull { it.began <= at } ?: begun[0]
        script.written(p.from + ((p.to - p.from) * (at - p.began).coerceIn(0, p.plays) / p.plays).toInt())
    }
    /** Silence, now and for good. */
    fun stop() { synchronized(lock) { if (stopped) return; stopped = true; (queue + begun).forEach { it.bits.clear() }; queue.clear(); begun.clear(); lock.notifyAll() }; out.stop() }

    // ---- which words next

    private fun aheadMs(): Long = out.leftMs() + queue.sumOf { p -> if (p.over) p.hereMs else maxOf(p.hereMs, p.hereMs + (p.text.length * perLetter).toLong() - p.gotMs) }

    private fun plan() = synchronized(lock) {
        while (!stopped && !(ended && script.left.isEmpty())) {
            val wait = look()
            if (wait == 0L) lock.wait() else if (wait > 0) lock.wait(wait)
        }
        lock.notifyAll()
    }
    /** Asks for the next piece if it's time (-1); else how long until it might be (0: when something changes). */
    private fun look(): Long {
        val ready = script.left; val first = asks == 0
        if (ready.isEmpty() || asking >= kind.atOnce) return 0
        if (!first) { val soon = if (ended) kind.aheadMs else kind.soonMs; val a = aheadMs(); if (a > soon) return a - soon }
        else if (!ended && !resting) {
            // "Sure.": said in one breath with what follows, if that comes in a moment (a voice on the phone makes the next one while it says this)
            val need = if (script.opener && kind.opening == null) InStep.OPENER_WAIT_MS else kind.graceMs; val waited = now() - readyAt
            if (waited < need) return need - waited
        }
        val p = script.take(if (first) kind.first else kind.rest, kind.rest, kind.whole, if (first) kind.opening else kind.next) ?: return 0
        ask(p); return -1
    }
    private fun ask(t: InStep.Take) {
        val p = Piece(t.text, t.from, t.to); val before = last; val after = script.left.ifEmpty { null }
        queue.add(p); last = t.text; asking++; asks++; tell.asked()
        Thread({
            var why: String? = null; var rest = t.text
            try { make.speak(t.text, before, after, p) } catch (e: Broke) { why = e.message ?: ""; rest = e.rest } catch (e: Exception) { why = e.message ?: e.javaClass.simpleName }
            synchronized(lock) {
                if (p.making) { p.making = false; asking-- }
                p.over = true
                if (why != null) p.broke = rest
                else if (t.text.length >= 20 && p.gotMs > 0) perLetter = perLetter * 0.5 + 0.5 * (p.gotMs.toDouble() / t.text.length).coerceIn(30.0, 150.0)
                lock.notifyAll()
            }
        }, "atlas-say-make").apply { isDaemon = true }.start()
    }

    // ---- playing them

    private fun play() {
        var sounding = false; var dryAt = 0L
        while (true) {
            val p = synchronized(lock) {
                while (!stopped && queue.isEmpty() && !(ended && script.left.isEmpty())) {
                    // Atlas is working, and what it said has been heard: the microphone may listen again
                    val left = if (resting && sounding) out.leftMs() else 0
                    if (resting && sounding && left <= 0) { sounding = false; out.drain(); tell.quiet() } else if (left > 0) lock.wait(left) else lock.wait()
                }
                if (stopped) return
                queue.firstOrNull()
            }
            if (p == null) { out.drain(); if (live) tell.done(); return }
            while (true) {
                val b = synchronized(lock) {
                    // a moment of sound in hand before it starts, so a slow delivery doesn't stutter
                    while (!stopped && !p.over && !p.dropped && (p.bits.isEmpty() || (!p.started && p.gotMs < HEAD_MS))) lock.wait()
                    if (stopped) return
                    if (p.dropped) null else p.bits.removeFirstOrNull()?.also { if (!p.started) { p.started = true; p.began = given; begun.add(p) }; given += ms(it.rate, it.speed, it.pcm.size); heardTo = maxOf(heardTo, p.to) }
                } ?: break
                if (sounding) (now() - dryAt).let { if (it > 0) tell.gap(it) }
                try { out.play(b.rate, b.speed, b.pcm) } catch (e: Exception) { synchronized(lock) { p.over = true; p.broke = p.text; p.bits.clear() }; break }   // the loudspeaker itself failed
                dryAt = now() + out.leftMs()
                if (!sounding) { sounding = true; if (live) tell.sound() }
            }
            val rest = synchronized(lock) {
                if (stopped) return
                if (p.dropped) return@synchronized null
                queue.remove(p); lock.notifyAll()
                val broke = p.broke ?: return@synchronized null
                // no voice can go on: the rest is known once the reply is
                while (!stopped && !ended) lock.wait()
                if (stopped) return
                (listOf(broke) + queue.map { it.text } + script.left).filter { it.isNotEmpty() }.joinToString(" ").also { queue.forEach { it.dropped = true }; queue.clear(); script.skip(); lock.notifyAll() }
            } ?: continue
            out.drain(); if (live) tell.cant(rest)
            return
        }
    }

    companion object {
        const val ALL = Int.MAX_VALUE
        private const val SLICE_MS = 100
        private const val HEAD_MS = 200L
        /**
         * A voice broke off after about [chars] letters of [text]: where the next voice picks it up. At the start of the
         * sentence it broke off in (or a strong pause in it), as a person would: nothing is lost, and its tune is right.
         */
        fun resume(text: String, chars: Int): Int {
            if (chars >= text.length) return text.length
            var from = 0; var best = 0
            for (s in Speech.sentences(text)) {
                from = text.indexOf(s, from); if (from > chars) break
                best = from + (Pauses.strong(s).lastOrNull { from + it <= chars } ?: 0); from += s.length
            }
            return best
        }
    }
}
