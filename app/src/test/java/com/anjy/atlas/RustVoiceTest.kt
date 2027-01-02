package com.anjy.atlas

import org.junit.After
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.PI
import kotlin.math.sin

/**
 * Parity tests for [RustVoice] calling `atlas-voice` and `atlas-engines` through UniFFI.
 * Verifies Kotlin fallback parity, zero unexpected fallbacks, and that Vosk remains the default wake-word backend.
 */
class RustVoiceTest {
    @Before
    fun reset() {
        RustCore.forceKotlin = false
        RustCore.fallbacks.set(0)
        RustVoice.forceKotlin = false
        RustVoice.useSherpaWakeWord = false
        RustVoice.resetCounters()
    }

    @After
    fun noUnexpectedFallbacks() {
        assertEquals("Unexpected RustVoice fallbacks", 0, RustVoice.fallbacks.get())
        assertEquals("Unexpected RustCore fallbacks", 0, RustCore.fallbacks.get())
    }

    /** What `hearing` and the laptop brought: one rule in Rust, and the Kotlin copy behind it gives the same answers. */
    @Test
    fun whatWasHeardReadsTheSameInBoth() {
        val fx = org.json.JSONObject(java.io.File(generateSequence(java.io.File("").absoluteFile) { it.parentFile }.first { java.io.File(it, "tools/hearing-fixtures.json").exists() }, "tools/hearing-fixtures.json").readText())
        fun each(key: String, f: (org.json.JSONObject) -> Unit) { val a = fx.getJSONArray(key); for (i in 0 until a.length()) f(a.getJSONObject(i)) }
        val more = listOf("hey at last.", "Hey, at last", "OKAY AT LAS set it", "hey atlas's what's up", "hey alas whatever happens", "yo outlast! send it", "hi atlassian is down",
            "hey atlas, less. what's up", "Less.", "hey las call Ada", "hey, lis, call Ada")
        fun texts(key: String) = mutableListOf<String>().also { l -> each(key) { l.add(it.getString("text")) } }
        for (t in texts("fixHeard") + texts("wakeLeftover") + more) {
            for (trust in listOf(null) + HearSure.Trust.entries) for (ms in listOf(300, 10_000)) assertEquals("$t $trust $ms", Speech.fixHeardKt(t, ms, "Atlas, Anjy", trust), Speech.fixHeard(t, ms, "Atlas, Anjy", trust))
            assertEquals(t, Speech.dropWakeLeftoverKt(t), Speech.dropWakeLeftover(t))
        }
        fun same(name: String, a: Speech.Transcript, b: Speech.Transcript) = assertEquals(name, listOf(a.text, a.language, a.unsure, a.trust), listOf(b.text, b.language, b.unsure, b.trust))
        each("trust") { val j = it.getJSONObject("answer").toString(); same(it.getString("name"), Speech.heardFromKt(j), Speech.heardFrom(j)) }
        fun read(f: () -> Speech.Transcript): Any = try { f() } catch (e: Exception) { e.javaClass.simpleName + ": " + e.message }
        each("laptopReply") {
            val r = it.getJSONObject("reply"); val a = read { LaptopHear.decodeKt(r) }; val b = read { LaptopHear.decode(r) }
            if (a is Speech.Transcript && b is Speech.Transcript) same(it.getString("name"), a, b) else assertEquals(it.getString("name"), a, b)
        }
    }

    /** 0.12.7's rules for cutting a reply into pieces are in Rust too, which is what the phone uses: the shared cases, and both copies on them. */
    @Test
    fun aReplyIsCutTheSameInBoth() {
        val fx = org.json.JSONObject(java.io.File(generateSequence(java.io.File("").absoluteFile) { it.parentFile }.first { java.io.File(it, "tools/voice-stream.json").exists() }, "tools/voice-stream.json").readText())
        fun texts(key: String, name: String) = fx.getJSONArray(key).let { a -> (0 until a.length()).map { a.getJSONObject(it).getString(name) } }
        fx.getJSONArray("split").let { a -> for (i in 0 until a.length()) assertEquals(a.getJSONObject(i).getJSONArray("out").toString(), org.json.JSONArray(Speech.sentences(a.getJSONObject(i).getString("s"))).toString()) }
        val all = texts("split", "s") + texts("chunks", "t") + texts("pauses", "s") + listOf("Well… Maybe… and then... no. “Wait…” he said. So...", "He came, and José left; the car — a red one — stayed, which is odd, but fine.")
        for (t in all + all.chunked(3).map { it.joinToString(" ") }) {
            assertEquals(t, Speech.sentencesKt(t), Speech.sentences(t))
            for ((first, rest, most) in listOf(Triple(140, 320, 320), Triple(220, 900, 900), Triple(220, 220, 300), Triple(60, 60, 60), Triple(300, 300, 300))) assertEquals("$first $rest $most: $t", Speech.chunksKt(t, first, rest, most), Speech.chunks(t, first, rest, most))
        }
    }

    /** 014-R10: Android's reader takes some answers Rust's refuses. Then Kotlin reads them, as strictly. */
    @Test
    fun anAnswerRustCantReadGoesToKotlin() {
        val half = Speech.heardFrom("""{"text":"call Ada \ud83d","language":"en"}""")
        assertTrue(half.text, half.text.startsWith("call Ada")); assertEquals("en", half.language)
        val nan = Speech.heardFrom("""{"text":"yes","segments":[{"start":0,"end":1,"avg_logprob":NaN,"compression_ratio":1,"no_speech_prob":0.01}]}""")
        assertEquals("yes", nan.text); assertEquals("a score that is no number is no good score", HearSure.Trust.UNSURE, nan.trust); assertTrue(nan.unsure)
        assertEquals("the old code stepped in", 2, RustVoice.fallbacks.get())
        for (bad in listOf("", "no", "[]")) assertTrue(bad, runCatching { Speech.heardFrom(bad) }.isFailure)
        assertEquals("nobody could read those", 2, RustVoice.fallbacks.get())
        RustVoice.resetCounters(); RustCore.fallbacks.set(0)
    }

    @Test
    fun engineInfoReportsVoskRemainsDefault() {
        val info = RustVoice.engineInfo()
        assertNotNull(info)
        assertFalse(RustVoice.useSherpaWakeWord)
        assertTrue(info!!.sherpaVersion.isNotBlank())
        assertTrue(info.targetTriple.isNotBlank())
    }

    @Test
    fun speechRulesMatchKotlin() {
        assertEquals(Speech.minVoiceForKt(null), Speech.minVoiceFor(null), 0f)
        assertEquals(Speech.minVoiceForKt(0.03f), Speech.minVoiceFor(0.03f), 1e-6f)
        assertEquals(Speech.minVoiceForKt(0.001f), Speech.minVoiceFor(0.001f), 1e-6f)

        val whisper = """{"text":" Set a reminder for six ","language":"english","segments":[{"start":0,"end":2.1,"avg_logprob":-0.18,"compression_ratio":1.1,"no_speech_prob":0.01}]}"""
        val kr = Speech.heardFromKt(whisper)
        val rr = Speech.heardFrom(whisper)
        assertEquals(kr.text, rr.text)
        assertEquals(kr.language, rr.language)
        assertEquals(kr.unsure, rr.unsure)

        assertEquals(Speech.isoNameKt("Yoruba"), Speech.isoName("Yoruba"))
        assertEquals(Speech.isoNameKt("en-GB"), Speech.isoName("en-GB"))
        assertEquals(Speech.isoNameKt("klingon"), Speech.isoName("klingon"))

        val sample = "Dr. Ade is at 3.5 km. Is that fine? Good!"
        assertEquals(Speech.sentencesKt(sample), Speech.sentences(sample))
        val longReply = (1..12).joinToString(" ") { "Sentence number $it of a fairly ordinary spoken reply from Atlas." }
        assertEquals(Speech.chunksKt(longReply, Speech.NATURAL_FIRST, Speech.NATURAL_REST), Speech.chunks(longReply, Speech.NATURAL_FIRST, Speech.NATURAL_REST))

        assertEquals(Speech.fixHeardKt("Thank you.", 300, ""), Speech.fixHeard("Thank you.", 300, ""))
        assertEquals(Speech.fixHeardKt("hey at last what's the time", 10_000, ""), Speech.fixHeard("hey at last what's the time", 10_000, ""))
        assertEquals(Speech.fixHeardKt("Ask Atlus to wait", 10_000, ""), Speech.fixHeard("Ask Atlus to wait", 10_000, ""))
        // P5-R6: non-consuming Unicode word boundaries
        assertEquals(Speech.fixHeardKt("atlus atlus stop", 10_000, ""), Speech.fixHeard("atlus atlus stop", 10_000, ""))
        assertEquals(Speech.fixHeardKt("atlus's timer", 10_000, ""), Speech.fixHeard("atlus's timer", 10_000, ""))

        // P5-R4: UTF-16 chunk parity for Cyrillic, French, Yoruba, and emoji
        val ruLong = (0 until 5).joinToString(" ") { "Это достаточно длинное предложение на русском языке для проверки границ." }
        assertEquals(Speech.chunksKt(ruLong, 140, 320), Speech.chunks(ruLong, 140, 320))
        val emojiLong = (0 until 8).joinToString(" ") { "Café déjà vu ẹ kú àárọ̀ 👍🏽" }
        assertEquals(Speech.chunksKt(emojiLong, 60, 120), Speech.chunks(emojiLong, 60, 120))

        assertEquals(Speech.endsTalkKt("That's all, thanks."), Speech.endsTalk("That's all, thanks."))
        assertEquals(Speech.endsTalkKt("That's all I know"), Speech.endsTalk("That's all I know"))
        assertEquals(Speech.whileWorkingKt("cancel that, Atlas"), Speech.whileWorking("cancel that, Atlas"))
        assertEquals(Speech.whileWorkingKt("that's all, thanks"), Speech.whileWorking("that's all, thanks"))
        assertEquals(Speech.whileWorkingKt("don't stop until you find it"), Speech.whileWorking("don't stop until you find it"))

        val voskJson = """{"result":[{"end":0.42,"start":0.1,"word":"hey"},{"end":1.05,"start":0.45,"word":"atlas"},{"end":1.4,"start":0.98,"word":"set"}]}"""
        assertEquals(Speech.requestStartKt(voskJson)!!, Speech.requestStart(voskJson)!!, 1e-9)
        assertEquals(Speech.dropWakeLeftoverKt("las, set a reminder for six"), Speech.dropWakeLeftover("las, set a reminder for six"))
        assertEquals(Speech.dropWakeLeftoverKt("Lisää muistutus"), Speech.dropWakeLeftover("Lisää muistutus"))
        assertEquals(Speech.dropWakeLeftoverKt("atlas's birthday"), Speech.dropWakeLeftover("atlas's birthday"))

        assertEquals(Speech.ttsRestMsKt(429, "Quota exceeded: PerDay", null), Speech.ttsRestMs(429, "Quota exceeded: PerDay", null))
        assertEquals(Speech.ttsRestMsKt(429, "rate limit", 20_000L), Speech.ttsRestMs(429, "rate limit", 20_000L))
        assertEquals(Speech.ttsRestMsKt(401, "unauthorized", null), Speech.ttsRestMs(401, "unauthorized", null))
    }

    @Test
    fun wavAndAudioFinishMatchKotlin() {
        val pcm = ByteArray(4800) // 0.1 s @ 24 kHz
        val bb = ByteBuffer.wrap(pcm).order(ByteOrder.LITTLE_ENDIAN)
        for (i in 0 until 2400) {
            val s = (0.2 * 32767.0 * sin(2.0 * PI * 440.0 * i / 24000.0)).toInt().toShort()
            bb.putShort(s)
        }
        val outRust = AudioFinish.apply(pcm, 24_000)
        val outKt = AudioFinish.applyKt(pcm, 24_000)
        assertEquals(outKt.size, outRust.size)
        assertTrue(outRust.any { it != 0.toByte() })
        val rustSamples = ByteBuffer.wrap(outRust).order(ByteOrder.LITTLE_ENDIAN)
        val ktSamples = ByteBuffer.wrap(outKt).order(ByteOrder.LITTLE_ENDIAN)
        var maxDiff = 0
        for (i in 0 until outKt.size / 2) {
            val diff = kotlin.math.abs(rustSamples.short.toInt() - ktSamples.short.toInt())
            if (diff > maxDiff) maxDiff = diff
        }
        assertTrue("PCM max diff $maxDiff LSB exceeds 2", maxDiff <= 2)

        val wav = ByteBuffer.allocate(44 + pcm.size).order(ByteOrder.LITTLE_ENDIAN)
        wav.put("RIFF".toByteArray())
        wav.putInt(36 + pcm.size)
        wav.put("WAVE".toByteArray())
        wav.put("fmt ".toByteArray())
        wav.putInt(16)
        wav.putShort(1)
        wav.putShort(1)
        wav.putInt(24_000)
        wav.putInt(48_000)
        wav.putShort(2)
        wav.putShort(16)
        wav.put("data".toByteArray())
        wav.putInt(pcm.size)
        wav.put(pcm)
        val wavBytes = wav.array()
        val (rr, rd) = Speech.wavData(wavBytes)
        val (kr, kd) = Speech.wavDataKt(wavBytes)
        assertEquals(kr, rr)
        assertArrayEquals(kd, rd)
    }

    @Test
    fun elevenLabsAndHotwordMatchKotlin() {
        val badKeyBody = """{"detail":{"message":"Invalid api key AIzaSySecretKey12345"}}"""
        val explainedR = ElevenLabs.explain(401, badKeyBody)
        val explainedK = ElevenLabs.explainKt(401, badKeyBody)
        assertEquals(explainedK, explainedR)
        assertFalse(explainedR.contains("AIzaSySecretKey12345"))

        assertEquals(Hotword.listenerHeardKt("""{"text":"hey atlas"}"""), Hotword.listenerHeard("""{"text":"hey atlas"}"""))
        assertEquals(Hotword.listenerHeardKt("""{"partial":"hey atlas"}"""), Hotword.listenerHeard("""{"partial":"hey atlas"}"""))
        assertEquals(Hotword.partialHeardKt("""{"partial":"hey atlas"}"""), Hotword.partialHeard("""{"partial":"hey atlas"}"""))
        assertEquals(Hotword.checkPassesKt("""{"text":"hey at las"}""", false), Hotword.checkPasses("""{"text":"hey at las"}""", false))
        assertEquals(Hotword.checkPassesKt("""{"text":"hey at las"}""", true), Hotword.checkPasses("""{"text":"hey at las"}""", true))
    }
}
