package com.anjy.atlas

import android.content.Context
import org.json.JSONObject
import java.util.UUID
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicReference

/**
 * Hearing from the laptop: when this phone is linked to the PC and the PC runs Atlas Hearing (Qwen3-ASR on its graphics
 * card, desktop/hear-server), the laptop writes down what he said before any cloud service is asked. The sound goes only
 * over the Device Link (end-to-end encrypted); neither it nor the words are ever logged. When the laptop isn't sure of
 * what it heard, a cloud service listens too. When it is off, asleep, slow, busy or doesn't know the language, the same recording goes straight on to the next engine ([HearWrite.piece]).
 *
 * The messages: this phone sends "hear_req" {tid, part, parts, wav, hint, language}, one per slice of the WAV file; the
 * laptop answers one "hear_reply" {tid, text, language, unsure} or {tid, error, unsupported, busy}.
 */
object LaptopHear {
    const val ID = "laptop"
    /** The most base64 characters of sound in one message (the relay takes about 1.5 MB, and encrypting adds a third). */
    const val PART_CHARS = 900_000
    /** The bytes that make them: a multiple of 3, so every slice but the last is encoded without padding. */
    const val PART_BYTES = PART_CHARS / 4 * 3
    private const val REST_MS = 120_000L
    private const val FRESH_MS = 90_000L
    /** How often a wait looks whether he has pressed Cancel. */
    private const val LOOK_MS = 100L

    /** The laptop doesn't know this language. It isn't a fault: the laptop stays first for the next thing he says. */
    class Unsupported : Exception("the laptop doesn't know this language")

    /** On unless he switched it off in Me, Voice. */
    fun enabled(ctx: Context) = Store.getFlag(ctx, "hear_laptop", true)
    fun setEnabled(ctx: Context, on: Boolean) = Store.setFlag(ctx, "hear_laptop", on)

    /** "I Also Speak Yoruba, Hausa or Igbo": the laptop would write those down as something else ([Hear.order]). Off unless he says so. */
    fun alsoSpeaks(ctx: Context) = Store.getFlag(ctx, "hear_also_ng", false)
    fun setAlsoSpeaks(ctx: Context, on: Boolean) = Store.setFlag(ctx, "hear_also_ng", on)

    /** After a failure the laptop rests for a while, so only one recording waits for a laptop that has gone. */
    @Volatile private var restUntil = 0L
    internal fun resting(now: Long = System.currentTimeMillis()) = now < restUntil
    internal fun rested() { restUntil = 0L }

    /** Pure: does a peer's beat say its hearing engine is ready? */
    fun canHear(info: JSONObject?): Boolean {
        val caps = info?.optJSONArray("caps") ?: return false
        return (0 until caps.length()).any { caps.optString(it) == "hear" }
    }

    // Hausa, Yoruba and Igbo, by their two- and three-letter codes
    private val NOT_KNOWN = setOf("ha", "hau", "yo", "yor", "ig", "ibo")
    /** Pure: may the laptop be asked at all, for this language setting? (null: he hasn't said, so it works it out.) */
    fun knows(language: String?): Boolean = language.orEmpty().trim().lowercase().split('-', '_').first() !in NOT_KNOWN

    /** Pure: everything that must hold before the laptop is asked. */
    internal fun ready(enabled: Boolean, linked: Boolean, online: Boolean, beatAgeMs: Long, info: JSONObject?, language: String?, now: Long = System.currentTimeMillis()): Boolean =
        enabled && linked && online && beatAgeMs in 0 until FRESH_MS && canHear(info) && knows(language) && !resting(now)

    private fun peer(): Link.Peer? = Link.peers.filter { it.platform != "android" }.let { l -> l.firstOrNull { it.online && canHear(it.info) } ?: l.firstOrNull() }

    /** The laptop can hear right now. In memory only: safe on the main thread. */
    fun available(ctx: Context): Boolean {
        val lap = try { Link.init(ctx); peer() } catch (_: Exception) { null } ?: return false
        return ready(enabled(ctx), Sync.linked(ctx), lap.online, Link.beatAgeMs(), lap.info, Hear.language(ctx))
    }

    /** He uses it: worth finding out whether the laptop is there. */
    fun wanted(ctx: Context) = enabled(ctx) && Sync.linked(ctx) && knows(Hear.language(ctx))

    /** Asks the relay who is there, unless that was heard a moment ago. Blocking (network). */
    fun lookUp(ctx: Context) {
        try { Link.init(ctx); if (wanted(ctx) && Link.beatAgeMs() > 20_000) Link.beat() } catch (_: Exception) {}
    }

    /** Pure: the longest wait for a recording of [wavBytes], sending it included: 5 s and 0.4 s for each second said, 30 s at most. */
    fun waitMs(wavBytes: Int): Long = (5_000L + wavBytes / (Hear.RATE * 2L / 1000) * 2 / 5).coerceAtMost(30_000L)

    /** Pure: the messages that carry [wav]. */
    internal fun messages(wav: ByteArray, hint: String, language: String?, tid: String): List<JSONObject> {
        val n = maxOf(1, (wav.size + PART_BYTES - 1) / PART_BYTES)
        return List(n) { i ->
            val slice = wav.copyOfRange(i * PART_BYTES, minOf(wav.size, (i + 1) * PART_BYTES))
            JSONObject().put("tid", tid).put("part", i).put("parts", n).put("wav", java.util.Base64.getEncoder().encodeToString(slice))
                .put("hint", hint).put("language", language?.trim()?.ifEmpty { null } ?: "auto")
        }
    }

    /**
     * Pure: the laptop's answer. Never better than [HearSure.Trust.NONE]: measured on 2026-12-24, Qwen3-ASR's own score
     * doesn't tell right words from wrong ones, so nothing it hears approves more than a short plain yes. An answer that
     * doesn't say whether it was unsure counts as unsure.
     */
    internal fun decode(reply: JSONObject): Speech.Transcript {
        val (heard, fails) = RustVoice.laptopReply(reply.toString()) ?: return decodeKt(reply)
        return heard ?: throw when (fails) {
            "unsupported" -> Unsupported()
            // loading its engine, or writing something else down: like a busy cloud service, worth asking again in a moment
            "busy" -> Gemini.Failure("The laptop is busy.", code = 503)
            "no_words" -> IllegalStateException("the laptop sent no words")
            else -> IllegalStateException("the laptop couldn't write that down")
        }
    }
    internal fun decodeKt(reply: JSONObject): Speech.Transcript {
        if (reply.optBoolean("unsupported")) throw Unsupported()
        // loading its engine, or writing something else down: like a busy cloud service, worth asking again in a moment
        if (reply.optBoolean("busy")) throw Gemini.Failure("The laptop is busy.", code = 503)
        // (the laptop's own words for what went wrong aren't passed on: they could hold something he said)
        if (reply.has("error") && !reply.isNull("error")) throw IllegalStateException("the laptop couldn't write that down")
        val text = reply.opt("text") as? String ?: throw IllegalStateException("the laptop sent no words")
        val unsure = reply.opt("unsure") != false
        return Speech.Transcript(text.trim(), Speech.isoName(reply.opt("language") as? String), unsure, if (unsure) HearSure.Trust.UNSURE else HearSure.Trust.NONE)
    }

    /** The way to the laptop and back, for one recording. */
    internal interface Wire {
        /** Sends one message (blocking). */
        fun send(message: JSONObject)
        /** The answer, or null when it hasn't come within [ms]. */
        fun await(ms: Long): JSONObject?
    }

    /**
     * One piece of sound to words over [wire], within [limitMs] whatever happens. Sending runs beside the wait, so a slow
     * network can't stretch it, and an answer that comes early (a language it doesn't know) stops the rest being sent.
     * After Cancel ([go] is false) or the time limit no further message goes out. A failure rests the laptop.
     */
    internal fun ask(wire: Wire, messages: List<JSONObject>, limitMs: Long, go: () -> Boolean): Speech.Transcript {
        val over = AtomicBoolean(false)
        val failed = AtomicReference<Throwable?>()
        try {
            if (!go()) throw HearWrite.Stopped()
            val until = System.nanoTime() + limitMs * 1_000_000
            Thread({
                try { for (m in messages) { if (over.get() || !go()) break; wire.send(m) } } catch (e: Throwable) { failed.set(e) }
            }, "atlas-hear-send").apply { isDaemon = true; start() }
            while (true) {
                val left = (until - System.nanoTime()) / 1_000_000
                val reply = wire.await(left.coerceIn(0, LOOK_MS))
                if (!go()) throw HearWrite.Stopped()
                if (reply != null) return decode(reply)
                if (failed.get() != null) throw IllegalStateException("the laptop couldn't be reached")
                if (left <= 0) throw IllegalStateException("the laptop didn't answer in time")
            }
        } catch (e: HearWrite.Stopped) { throw e
        } catch (e: Unsupported) { throw e
        } catch (e: Gemini.Failure) { throw e   // busy: it's there, so it doesn't rest
        } catch (e: Exception) { restUntil = System.currentTimeMillis() + REST_MS; throw e
        } finally { over.set(true) }
    }

    /** [wav] written down by the laptop. Blocking (network): call off the main thread. */
    fun transcribe(ctx: Context, wav: ByteArray, hint: String, language: String?, go: () -> Boolean): Speech.Transcript {
        Link.init(ctx)
        val lap = peer() ?: throw IllegalStateException("no laptop linked")
        val tid = UUID.randomUUID().toString()
        val answer = Link.expect("hear_reply", tid)   // before anything is sent, so the quickest answer isn't missed
        Link.setActive(true)                          // listen continuously until it comes
        try {
            return ask(object : Wire {
                override fun send(message: JSONObject) { Link.send(lap.device, "hear_req", message) }
                override fun await(ms: Long) = answer.await(ms)
            }, messages(wav, hint, language, tid), waitMs(wav.size), go)
        } finally { answer.close(); Link.setActive(false) }
    }
}
