package com.anjy.atlas

import kotlin.math.abs

/** The plain rules of a voice that runs on the phone itself (no Android, so they're tested): how a reply is cut up, when a phone is too small or too slow, tidy sound. */
object VoiceRules {
    /** Every voice but the phone's own, best first. */
    val ENGINES = listOf(LocalVoice.ID, LaptopVoice.ID, ElevenLabs.ID, "gemini", "openai")
    /**
     * Which of [have] speaks. The voice on this phone is among them only after the user pressed Use on it: until then the choice is
     * exactly what it was before there were any, so an update never switches his voice.
     */
    fun pick(have: List<String>, chosen: String?, laptopOff: Boolean) = if (LocalVoice.ID in have) LocalVoice.ID else LaptopVoice.choose(have, chosen, laptopOff)

    /** [text] as [engine] is given it. A piece meant for a voice whose sound streams is long; one that sends it whole gets it in parts, so it starts soon. */
    fun forEngine(engine: String, text: String): List<String> = when {
        (engine == LocalVoice.ID || engine == LocalVoice.BACKUP) && text.length > MOST -> pieces(text)
        engine == LaptopVoice.ID && text.length > 340 -> Speech.chunks(text, 140, 320)
        else -> listOf(text)
    }

    /** Why a reply is on the screen only, in one line. [backup]: Daniel is on this phone. [problem]: why he, or the last voice, couldn't. */
    fun silence(english: Boolean, backup: Boolean, unfit: String?, problem: String?): String {
        val why = problem?.trim()?.trimEnd('.')?.takeIf { it.isNotEmpty() }?.let { " ($it)" } ?: ""
        return when {
            !english -> "This reply is on the screen only: none of your voices could say it$why, and Daniel, the backup voice, speaks only English."
            backup -> "This reply is on the screen only: Daniel, the backup voice, couldn't speak$why."
            unfit != null -> "This reply is on the screen only: none of your voices could speak$why. $unfit"
            else -> "This reply is on the screen only: none of your voices could speak$why. Download Daniel, the backup voice, in Me → Voices."
        }
    }

    /**
     * Questions sent to the voice's process and not answered yet. None may outlive the process: an answer that can never come would count as
     * "still at work", and the voice would never be put away (R21-R18).
     */
    class Asked<T> {
        private val open = java.util.concurrent.ConcurrentHashMap<Int, java.util.concurrent.CompletableFuture<T>>()
        val none get() = open.isEmpty()
        /** Asks with [send]; if that fails, nothing stays open. */
        fun ask(id: Int, send: () -> Unit): java.util.concurrent.CompletableFuture<T> {
            val f = java.util.concurrent.CompletableFuture<T>(); open[id] = f
            try { send() } catch (e: Exception) { open.remove(id); throw e }
            return f
        }
        fun answer(id: Int, with: T) { open.remove(id)?.complete(with) }
        /** The process is gone: everyone waiting is told [why]. */
        fun drop(why: Exception) = open.keys.toList().forEach { open.remove(it)?.completeExceptionally(why) }
    }

    /** At most this many of the phone's cores work on speech, however many it has: more is little faster and much hotter. */
    const val MAX_THREADS = 4
    fun threads(bigCores: Int) = bigCores.coerceIn(2, MAX_THREADS)

    /** A first sentence longer than this is cut at a strong pause, if it has one. */
    private const val LONG_SENTENCE = InStep.CLAUSE_AFTER
    /** An opener ("Sure.") takes the next sentence with it when both are this short: a longer one would keep him waiting. */
    private const val FIRST = 60
    private const val REST = 220
    /** The most the voice is given in one piece. */
    private const val MOST = 300

    /**
     * [text] in pieces to make one after another. A piece ends where a sentence ends, so the voice gets its tune right (King Anjy,
     * 30 December 2026): first the first whole sentence, so it starts soon; then a sentence or two at a time, each made while the one
     * before plays. Only a very long sentence is cut, where a speaker would stop ([Pauses]).
     */
    fun pieces(text: String): List<String> {
        val t = text.trim(); if (t.isEmpty()) return emptyList()
        val all = Speech.sentences(t); var first = all[0]; var used = 1
        if (first.length < InStep.OPENER && all.size > 1 && first.length + 1 + all[1].length <= FIRST) { first += " " + all[1]; used = 2 }
        val cut = if (first.length > LONG_SENTENCE) Pauses.strong(first).firstOrNull { it <= LONG_SENTENCE && VoiceNumbers.safeCut(first, it) } else null
        val rest = all.drop(used).joinToString(" ")
        if (cut != null) return listOf(first.substring(0, cut).trim()) + later((first.substring(cut) + " " + rest).trim())
        val opening = Speech.chunks(first, MOST, MOST)
        return opening + later(rest)
    }
    /** The pieces after the first. */
    fun later(text: String): List<String> = Speech.chunks(text, REST, REST, MOST)

    /** Why a phone can't run these voices, or null. (Android counts a "4 GB" phone as about 3,700 MB.) */
    fun unfit(ramMb: Long, abi: String): String? = when {
        abi != "arm64-v8a" && abi != "x86_64" -> "This phone's processor is too old for voices that run on the phone."
        ramMb in 1 until 3_500 -> "This phone has ${"%.1f".format(java.util.Locale.US, ramMb / 1024.0)} GB of memory and this voice needs a phone with 4 GB: it would push your other apps out."
        else -> null
    }
    /** Why not right now, or null: little free memory (loaded and speaking it takes up to about 420 MB), or the phone is hot ([thermal] as Android counts it: 3 is "severe"). */
    fun notNow(freeMb: Long, lineMb: Long, thermal: Int): String? = when {
        thermal >= 3 -> "the phone is too hot"
        freeMb >= 0 && freeMb < lineMb + 600 -> "the phone is short of memory"
        else -> null
    }

    /**
     * Whether the voice keeps up. A piece made slower than it plays leaves a gap before the next: one much slower, or two in a row,
     * and another voice says the rest. (Very short pieces don't count: getting going takes most of their time.)
     */
    class Pace {
        private var late = 0
        /** [madeMs] to make a piece that plays for [playsMs]: true when it's too slow. */
        fun tooSlow(madeMs: Long, playsMs: Long): Boolean {
            if (playsMs < 1200) return false
            val r = madeMs.toDouble() / playsMs
            late = if (r > 1.0) late + 1 else 0
            return r > 2.0 || late >= 2
        }
    }
    /** How long to wait for a piece once the voice is loaded, by its length (speech runs at about 70 ms a letter): a hung engine is given up on. */
    fun waitMs(first: Boolean, chars: Int) = (chars * (if (first) 88L else 200L)).coerceIn(8_000L, 20_000L)
    const val LOAD_WAIT_MS = 20_000L

    /**
     * What the voice made (-1..1) as 16-bit sound: the silence at both ends cut to a breath ([after] ms at the end, so sentences don't
     * run together), and turned down as a whole if anything would clip.
     */
    fun pcm(x: FloatArray, rate: Int, after: Int): ByteArray {
        var top = 0f; for (v in x) if (!v.isNaN() && abs(v) > top) top = abs(v)
        if (top < 1e-4f) return ByteArray(0)
        val quiet = maxOf(0.004f, top * 0.01f)
        val from = maxOf(0, x.indexOfFirst { abs(it) > quiet } - rate / 50)
        val to = minOf(x.size, x.indexOfLast { abs(it) > quiet } + 1 + rate / 50)
        val gain = if (top > 0.97f) 0.97f / top else 1f
        val out = ByteArray((to - from + rate * after / 1000) * 2)
        val edge = rate / 200   // 5 ms in and out, so a cut never clicks
        for (i in from until to) {
            val k = i - from; val fade = minOf(1f, minOf(k, to - 1 - i) / edge.toFloat())
            val v = (x[i] * gain * fade * 32767).toInt().coerceIn(-32768, 32767)
            out[2 * k] = v.toByte(); out[2 * k + 1] = (v shr 8).toByte()
        }
        return out
    }
    /** "Anjy = AN-jee" on each line → name to how it's said. A line that says nothing is skipped. */
    fun names(text: String): Map<String, String> = text.lines().mapNotNull { l -> l.split('=', limit = 2).map { it.trim() }.takeIf { it.size == 2 && it.all { x -> x.isNotEmpty() && x.length <= 60 } }?.let { it[0] to it[1] } }.take(200).toMap()

    /** The pause after a piece, by how it ends. */
    fun pauseMs(text: String) = when (text.trimEnd('"', '”', ')', '\'', '’', ' ').lastOrNull()) { '.', '!', '?', '…' -> 260; ',', ';', ':' -> 120; else -> 40 }

    private val LATIN = setOf(Character.UnicodeScript.LATIN, Character.UnicodeScript.COMMON, Character.UnicodeScript.INHERITED)
    /** These voices only speak English: whether [text] is, going by its letters (one word in another alphabet is enough: they'd leave it out in silence) and the language last heard ([heard]: "en", "yo", null). */
    fun english(text: String, heard: String?): Boolean {
        if (heard != null && !heard.lowercase().startsWith("en")) return false
        return text.codePoints().allMatch { !Character.isLetter(it) || Character.UnicodeScript.of(it) in LATIN }
    }
}
