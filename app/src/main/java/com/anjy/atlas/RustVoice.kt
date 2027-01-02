package com.anjy.atlas

import com.anjy.atlas.rust.VoiceEngineInfo
import com.anjy.atlas.rust.VoiceException
import com.anjy.atlas.rust.voiceChunks
import com.anjy.atlas.rust.voiceDropWakeLeftover
import com.anjy.atlas.rust.voiceElevenlabsExplain
import com.anjy.atlas.rust.voiceEndsTalk
import com.anjy.atlas.rust.voiceEngineInfo
import com.anjy.atlas.rust.voiceFinishPcm16
import com.anjy.atlas.rust.voiceFixHeard
import com.anjy.atlas.rust.voiceHeardFrom
import com.anjy.atlas.rust.voiceHotwordCheck
import com.anjy.atlas.rust.voiceIsoName
import com.anjy.atlas.rust.voiceLaptopReply
import com.anjy.atlas.rust.voiceMinVoiceFor
import com.anjy.atlas.rust.voiceRequestStart
import com.anjy.atlas.rust.voiceSentences
import com.anjy.atlas.rust.voiceTtsRestMs
import com.anjy.atlas.rust.voiceWavData
import com.anjy.atlas.rust.voiceWhileWorking
import java.util.concurrent.atomic.AtomicInteger

/**
 * Bridge from Kotlin (`AudioFinish`, `Speech`, `ElevenLabs`, `Hotword`) to Rust `atlas-voice` and `atlas-engines`
 * through UniFFI.
 *
 * Keeps Vosk active by default (`useSherpaWakeWord = false`) until `tools/hotword_eval` shows `sherpa-onnx` beats
 * Vosk on recall and false accepts. Every switched helper keeps its original Kotlin copy as an automatic fallback
 * with counted fallbacks.
 */
object RustVoice {
    /** The switch in Me → About ("Use the New Engine"), as it was when this process started: [RustParts.apply]. */
    @Volatile var allowed = true

    /** Global switch back to Kotlin voice helpers (tests and emergency rollback). */
    @Volatile var forceKotlin = false

    /** Stays false until `tools/hotword_eval` shows sherpa-onnx beats Vosk (ARCHITECTURE.md §5). */
    @Volatile var useSherpaWakeWord = false

    /** Unexpected fallbacks from Rust to Kotlin across voice calls. */
    val fallbacks = AtomicInteger()

    /** Whether voice helpers should execute in Rust. */
    val enabled: Boolean get() = allowed && !forceKotlin && RustCore.enabled

    /** Whether the Kotlin copy answers. When that's because the core didn't load, it's counted, once per start (014-R7). */
    private fun off(): Boolean {
        if (enabled) return false
        if (allowed && !forceKotlin && RustCore.failure != null) RustParts.notLoaded("voice")
        return true
    }

    fun resetCounters() {
        fallbacks.set(0)
    }

    fun recordFallback(op: String, t: Throwable? = null) {
        fallbacks.incrementAndGet()
        RustCore.fellBack("voice.$op", t ?: IllegalStateException("fallback"), "voice")
    }

    fun <T> run(op: String, rust: () -> T, kotlin: () -> T): T {
        if (off()) return kotlin()
        return try {
            rust()
        } catch (t: Throwable) {
            recordFallback(op, t)
            kotlin()
        }
    }

    /** Compiled native engine capabilities (`atlas-engines`). */
    fun engineInfo(): VoiceEngineInfo? =
        if (off()) null else try { voiceEngineInfo() } catch (t: Throwable) { recordFallback("engineInfo", t); null }

    fun finishPcm16(pcm: ByteArray, rate: Int, kotlin: () -> ByteArray): ByteArray =
        run("finishPcm16", { voiceFinishPcm16(pcm, rate.coerceAtLeast(1).toUInt()) }, kotlin)

    fun minVoiceFor(level: Float?, kotlin: () -> Float): Float =
        run("minVoiceFor", { voiceMinVoiceFor(level) }, kotlin)

    fun heardFrom(json: String, kotlin: () -> Speech.Transcript): Speech.Transcript {
        if (off()) return kotlin()
        return try {
            said(voiceHeardFrom(json))
        } catch (e: VoiceException.InvalidInput) {
            // Android's reader takes some answers Rust's refuses (half an emoji, NaN). It's counted only when Kotlin can read it (014-R10)
            kotlin().also { recordFallback("heardFrom.read", e) }
        } catch (t: Throwable) {
            recordFallback("heardFrom", t)
            kotlin()
        }
    }

    private fun said(t: com.anjy.atlas.rust.VoiceTranscript) = Speech.Transcript(t.text, t.language, t.unsure, HearSure.Trust.valueOf(t.trust.uppercase()))

    /** The laptop's answer: its words, or why it has none ("unsupported", "busy", "broke", "no_words"). null: ask the Kotlin copy. */
    fun laptopReply(json: String): Pair<Speech.Transcript?, String?>? =
        run<Pair<Speech.Transcript?, String?>?>("laptopReply", { voiceLaptopReply(json).let { r -> r.heard?.let { said(it) } to r.fails } }) { null }

    fun isoName(lang: String?, kotlin: () -> String?): String? =
        run("isoName", { voiceIsoName(lang) }, kotlin)

    fun sentences(text: String, kotlin: () -> List<String>): List<String> =
        run("sentences", { voiceSentences(text) }, kotlin)

    fun chunks(text: String, first: Int, rest: Int, most: Int, kotlin: () -> List<String>): List<String> =
        run("chunks", { voiceChunks(text, first.coerceAtLeast(1).toUInt(), rest.coerceAtLeast(1).toUInt(), most.coerceAtLeast(1).toUInt()) }, kotlin)

    fun fixHeard(text: String?, speechMs: Int, hint: String, trust: HearSure.Trust?, kotlin: () -> String): String =
        run("fixHeard", { voiceFixHeard(text, speechMs, hint, trust?.name?.lowercase()) }, kotlin)

    fun endsTalk(text: String, kotlin: () -> Boolean): Boolean =
        run("endsTalk", { voiceEndsTalk(text) }, kotlin)

    fun whileWorking(text: String, kotlin: () -> Speech.WhileWorking): Speech.WhileWorking =
        run("whileWorking", {
            when (voiceWhileWorking(text)) {
                "stop" -> Speech.WhileWorking.STOP
                "end_talk" -> Speech.WhileWorking.END_TALK
                else -> Speech.WhileWorking.PASS_ON
            }
        }, kotlin)

    fun requestStart(voskJson: String?, kotlin: () -> Double?): Double? =
        run("requestStart", { voiceRequestStart(voskJson) }, kotlin)

    fun dropWakeLeftover(text: String, kotlin: () -> String): String =
        run("dropWakeLeftover", { voiceDropWakeLeftover(text) }, kotlin)

    fun wavData(bytes: ByteArray, kotlin: () -> Pair<Int, ByteArray>): Pair<Int, ByteArray> =
        run("wavData", {
            val r = voiceWavData(bytes)
            // sound that isn't a WAV file comes back as the very same array, as from Kotlin: callers tell by that whether its rate is known
            // (a copy made Gemini's streamed speech play at the wrong speed when its rate wasn't the usual one)
            r.sampleRate.toInt() to if (r.data.size == bytes.size) bytes else r.data
        }, kotlin)

    fun ttsRestMs(code: Int, message: String, retryAfterMs: Long?, kotlin: () -> Long): Long =
        run("ttsRestMs", { voiceTtsRestMs(code.coerceIn(0, 65535).toUShort(), message, retryAfterMs) }, kotlin)

    fun elevenLabsExplain(code: Int, body: String, kotlin: () -> String): String =
        run("elevenLabsExplain", { voiceElevenlabsExplain(code.coerceIn(0, 65535).toUShort(), body) }, kotlin)

    fun hotwordCheck(stage: String, json: String?, sensitive: Boolean = false, kotlin: () -> Boolean): Boolean =
        run("hotword.$stage", { voiceHotwordCheck(stage, json, sensitive) }, kotlin)
}
