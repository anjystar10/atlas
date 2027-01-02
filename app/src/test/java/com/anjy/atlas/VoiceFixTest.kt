package com.anjy.atlas

import org.junit.Assert.*
import org.junit.Test

/** The two reasons the voice never seemed to change: a voice remembered forever, and failures nobody saw. */
class VoiceFixTest {
    private val C = Speech.VoiceCache
    private val rev = C.rev("design one", "gemini-3.8-flash-tts")

    @Test fun aRememberedVoiceIsUsedForTheSameRevisionAndKey() {
        val e = C.entry(rev, "abc123", "voice_x", 1000)
        assertEquals(Speech.VoiceCache.Hit.Use("voice_x"), C.read(e, rev, "abc123", 5000))
    }

    @Test fun aNewDesignMakesTheVoiceAfresh() {
        val e = C.entry(rev, "abc123", "voice_x", 1000)
        assertEquals(Speech.VoiceCache.Hit.Miss, C.read(e, C.rev("design two", "gemini-3.8-flash-tts"), "abc123", 5000))
    }

    @Test fun theOldForeverFormatIsNeverTrustedAgain() {
        // before: "abc123|voice_old" or "-" kept for good, so the voice could never change
        assertEquals(Speech.VoiceCache.Hit.Miss, C.read("abc123|voice_old", rev, "abc123", 5000))
        assertEquals(Speech.VoiceCache.Hit.Miss, C.read("-", rev, "abc123", 5000))
        assertEquals(Speech.VoiceCache.Hit.Miss, C.read(null, rev, "abc123", 5000))
    }

    @Test fun anotherKeyMakesItsOwn() {
        assertEquals(Speech.VoiceCache.Hit.Miss, C.read(C.entry(rev, "abc123", "voice_x", 1000), rev, "zzz999", 5000))
    }

    @Test fun aRefusalIsOnlyRememberedForAFewHours() {
        val e = C.entry(rev, "abc123", null, 1000)
        assertEquals(Speech.VoiceCache.Hit.Refused, C.read(e, rev, "abc123", 1000 + 60_000))
        assertEquals(Speech.VoiceCache.Hit.Miss, C.read(e, rev, "abc123", 1000 + C.RETRY_MS + 1))
    }

    @Test fun usedUpLimitsAndTurnedDownKeysTryTheNextKey() {
        assertTrue(Speech.ttsKeyProblem(429)); assertTrue(Speech.ttsKeyProblem(403)); assertTrue(Speech.ttsKeyProblem(401))
        assertFalse(Speech.ttsKeyProblem(400)); assertFalse(Speech.ttsKeyProblem(500)); assertFalse(Speech.ttsKeyProblem(0))
    }

    @Test fun aDailyLimitRestsLongerThanAPerMinuteOne() {
        val day = Speech.ttsRestMs(429, "Quota exceeded: GenerateRequestsPerDayPerProjectPerModel", null)
        val minute = Speech.ttsRestMs(429, "Quota exceeded for requests per minute", 20_000)
        assertTrue(day >= 60 * 60_000L)
        assertTrue(minute in 30_000L..10 * 60_000L)
        assertEquals(0L, Speech.ttsRestMs(400, "bad", null))
    }

    @Test fun naturalVoicesUseFewerRequests() {
        val reply = (1..12).joinToString(" ") { "This is sentence number $it of a fairly ordinary spoken reply from Atlas." }
        val before = Speech.chunks(reply).size
        val now = Speech.chunks(reply, Speech.NATURAL_FIRST, Speech.NATURAL_REST)
        assertTrue("was $before pieces, now ${now.size}", now.size < before)
        assertTrue(now.first().length <= Speech.NATURAL_FIRST)
        assertEquals(reply.replace(" ", ""), now.joinToString("").replace(" ", ""))
    }

    /** King Anjy, 30 December 2026: Android's own voice never speaks again; Daniel is the backup, and silence always says why. */
    @Test fun aReplyNobodyCouldSaySaysWhy() {
        var dir: java.io.File? = java.io.File(".").absoluteFile
        while (dir != null && !java.io.File(dir, "tools/voice-stream.json").exists()) dir = dir.parentFile
        val f = org.json.JSONObject(java.io.File(dir!!, "tools/voice-stream.json").readText()); val d = f.getJSONObject("daniel")   // the PC's words too
        assertEquals(d.getString("id"), LocalVoice.DANIEL); assertEquals(d.getString("delete"), VoiceRules.DANIEL_DELETE)
        assertEquals(d.getJSONObject("offer").getString("title"), VoiceRules.DANIEL_OFFER); assertEquals(d.getJSONObject("offer").getString("body"), VoiceRules.DANIEL_ABOUT)
        for (c in d.getJSONArray("quiet").let { a -> (0 until a.length()).map { a.getJSONObject(it) } }) assertEquals(c.getString("line"), VoiceRules.quietNote(VoiceRules.Quiet.valueOf(c.getString("why").uppercase()), c.getString("problem"), c.getBoolean("some")))
        for (c in d.getJSONArray("spoke").let { a -> (0 until a.length()).map { a.getJSONObject(it) } }) assertEquals(c.getString("line"), VoiceRules.fallbackNote(if (c.isNull("problem")) null else c.getString("problem")))
        assertEquals(VoiceRules.Quiet.MISSING, VoiceRules.quiet(true, false)); assertEquals("Daniel couldn't say it either (R34-R9)", VoiceRules.Quiet.ENGLISH, VoiceRules.quiet(false, false)); assertEquals(VoiceRules.Quiet.ENGLISH, VoiceRules.quiet(false, true)); assertEquals(VoiceRules.Quiet.FAILED, VoiceRules.quiet(true, true))
        assertTrue(VoiceRules.quietNote(VoiceRules.Quiet.MISSING, null, unfit = "This phone's processor is too old for voices that run on the phone.").let { "too old" in it && "downloaded" !in it })
        for (c in f.getJSONArray("times").let { a -> (0 until a.length()).map { a.getJSONObject(it) } }) {
            val x = c.getJSONObject("t"); if (!x.has("sound")) continue
            fun g(k: String) = x.getLong(k)
            val spoke = x.has("closed"); val from = if (spoke) g("words") else g("end")
            assertEquals(c.getString("line"), VoiceTimes.line(if (spoke) g("closed") - g("end") else -1, if (spoke) g("words") - g("closed") else -1, g("ai") - from, g("sentence") - g("ai"), g("sound") - g("sentence"), g("gap"), if (x.has("think")) g("ai") - g("think") else 0))
        }
    }
    @Test fun androidsOwnVoiceIsGone() {
        var dir: java.io.File? = java.io.File(".").absoluteFile
        while (dir != null && !java.io.File(dir, "app/src/main/java").exists()) dir = dir.parentFile
        val all = java.io.File(dir!!, "app/src/main/java").walk().filter { it.extension == "kt" }.toList(); assertTrue(all.size > 100)
        assertEquals(emptyList<String>(), all.filter { "android.speech.tts" in it.readText() }.map { it.name })
        // he's in Atlas's list, runs on the phone, and only a press downloads him
        assertTrue(java.io.File(dir, "tools/voices.json").readText().contains("\"${LocalVoice.DANIEL}\""))
        assertEquals(listOf("VoicesUi.kt"), all.filter { "LocalVoice.download(" in it.readText() }.map { it.name })
    }
    @Test fun aLongPieceForAVoiceThatSendsItWholeIsCutUp() {
        val long = (1..12).joinToString(" ") { "This is sentence number $it of a fairly ordinary spoken reply from Atlas." }
        for (e in listOf(LocalVoice.BACKUP, LaptopVoice.ID)) { val p = VoiceRules.forEngine(e, long); assertTrue(p.size > 2); assertEquals(long, p.joinToString(" ")) }
        assertEquals(listOf(long), VoiceRules.forEngine("gemini", long))
    }
}
