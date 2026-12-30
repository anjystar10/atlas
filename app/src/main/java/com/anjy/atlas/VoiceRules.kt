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
        fun drop(why: Exception) { for (id in open.keys) open.remove(id)?.completeExceptionally(why) }   // (never a copy of the keys first: an answer in that moment made the copying fail, and the voice wasn't put away)
    }

    /** At most this many of the phone's cores work on speech, however many it has: more is little faster and much hotter. */
    const val MAX_THREADS = 4
    fun threads(bigCores: Int) = bigCores.coerceIn(2, MAX_THREADS)

    private val CLAUSE = Regex("""[,;:.!?…]["'”’)]*\s""")
    private val JOIN = Regex("""\s(?=(?:and|but|because|so|which|while|when|if|then)\s)""")
    private val TITLE = Regex("""(?:^|\s)(?:\p{L}|Dr|Mr|Mrs|Ms|Prof|St|vs|No|approx|e\.g|i\.e|a\.m|p\.m)\.\s$""", RegexOption.IGNORE_CASE)
    /** The shortest opening worth saying alone (a word or two by itself sounds clipped), and the longest. */
    private const val FIRST_MIN = 16
    private const val FIRST_MAX = 90
    private const val SECOND = 160
    private const val REST = 220

    /**
     * [text] in pieces to make one after another: only its first clause first, so the voice starts as soon as it can; then a sentence or
     * two at a time, each made while the one before plays.
     */
    fun pieces(text: String): List<String> {
        val t = text.trim(); if (t.isEmpty()) return emptyList()
        fun cut(r: Regex, min: Int, max: Int) = r.findAll(t).map { it.range.last + 1 }.firstOrNull { it in min..max && !TITLE.containsMatchIn(t.substring(0, it)) && VoiceNumbers.safeCut(t, it) }
        val at = if (t.length <= FIRST_MAX / 2) null else cut(CLAUSE, FIRST_MIN, 60) ?: cut(JOIN, 30, FIRST_MAX) ?: cut(CLAUSE, 60, FIRST_MAX)
        if (at == null || t.length - at < 4) return Speech.chunks(t, SECOND, REST)
        return listOf(t.substring(0, at).trim()) + Speech.chunks(t.substring(at).trim(), SECOND, REST)
    }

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
    fun waitMs(first: Boolean, chars: Int) = if (first) 8_000L else (chars * 200L).coerceIn(8_000L, 20_000L)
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
