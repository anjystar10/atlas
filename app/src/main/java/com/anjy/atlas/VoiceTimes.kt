package com.anjy.atlas

import android.content.Context

/**
 * How long each part of a spoken reply took, from the end of what he said to the first sound of Atlas's voice, and the
 * longest silence in the middle of it. Numbers only, never a word of what was said, and only on this phone: the last
 * reply's are kept in the settings and shown in Me, under Voice.
 */
object VoiceTimes {
    const val KEY = "voice_times"

    /** What was heard last: how long the quiet was that ended it, and when that and its writing down were over (ms on [clock]). */
    @Volatile private var quietMs = -1L; @Volatile private var endedAt = 0L; @Volatile private var writtenAt = 0L
    private fun clock() = System.nanoTime() / 1_000_000

    /** He stopped talking: it was taken as the end after [quiet] ms of silence. */
    fun ended(quiet: Long) { quietMs = quiet; endedAt = clock(); writtenAt = 0L }
    /** His words are written down. */
    fun written() { writtenAt = clock() }

    /** The reply to what was just heard begins. */
    fun reply(spoken: Boolean): Round {
        val now = clock(); val fresh = spoken && quietMs >= 0 && writtenAt >= endedAt && now - writtenAt < 5_000
        return Round(if (fresh) quietMs else -1, if (fresh) writtenAt - endedAt else -1, if (fresh) writtenAt else now, ::clock).also { quietMs = -1 }
    }

    /** One reply. Each time is noted once, the first time it happens. */
    class Round(private val quiet: Long, private val writing: Long, private val from: Long, private val clock: () -> Long) {
        private val at = LongArray(5) { -1 }; private var gap = 0L; private var asks = 0
        @Synchronized private fun mark(i: Int) { if (at[i] < 0) at[i] = clock() }
        /** The AI began to think instead of answering. */
        fun thinking() { synchronized(this) { if (thought < 0 && at[0] < 0) thought = clock() } }
        private var thought = -1L
        /** The AI's first words; the first sentence is whole; the voice's first sound arrived; it could be heard. */
        fun words() = mark(0)
        fun sentence() = mark(1)
        fun asked() { synchronized(this) { asks++ }; mark(2) }
        fun audio() = mark(3)
        fun sound() = mark(4)
        @Synchronized fun gap(ms: Long) { gap = maxOf(gap, ms) }

        /** quiet, writing, AI, sentence, voice (asked for and made), start, longest gap, requests, and how much of the AI's part it was seen thinking; -1: not known. Null when nothing was heard. */
        @Synchronized fun numbers(): String? {
            if (at[4] < 0) return null
            var last = from; val parts = LongArray(5)
            for (i in 0 until 5) { val t = if (at[i] < 0) last else maxOf(last, at[i]); parts[i] = t - last; last = t }
            return listOf(quiet, writing, parts[0], parts[1], parts[2] + parts[3], parts[4], gap, asks.toLong(), if (thought < 0) 0L else maxOf(0L, maxOf(from, at[0]) - maxOf(from, thought))).joinToString(",")
        }
    }
    fun keep(ctx: Context, r: Round) { r.numbers()?.let { Store.putString(ctx, KEY, it) } }

    /** The last reply's times as one plain line, or null. The same words as the PC's timesLine (tools/voice-stream.json). */
    fun line(saved: String?): String? {
        val n = saved?.split(",")?.map { it.toLongOrNull() ?: return null }?.takeIf { it.size >= 8 } ?: return null
        return line(n[0], n[1], n[2], n[3], n[4] + n[5], n[6], n.getOrNull(8) ?: 0)
    }
    private fun s(ms: Long) = java.math.BigDecimal(maxOf(0, ms) / 1000.0).setScale(1, java.math.RoundingMode.HALF_UP).toPlainString() + " s"
    fun line(quiet: Long, writing: Long, ai: Long, sentence: Long, voice: Long, gap: Long, thinking: Long = 0): String {
        val spoke = quiet >= 0 && writing >= 0
        return "Last spoken reply: Atlas began ${s((if (spoke) quiet + writing else 0) + ai + sentence + voice)} after you ${if (spoke) "stopped talking" else "sent it"} (" +
            (if (spoke) "making sure you'd finished ${s(quiet)}, writing it down ${s(writing)}, " else "") + "the AI's first words ${s(ai)}${if (thinking > 0) " (${s(thinking)} of it thinking)" else ""}, its first sentence ${s(sentence)}, the voice ${s(voice)}). Longest gap while talking: ${s(gap)}."
    }
}
