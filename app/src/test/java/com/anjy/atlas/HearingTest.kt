package com.anjy.atlas

import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File

/** R22: how the phone hears, on the same cases as the PC (tools/hearing-fixtures.json, desktop/test/hearing.test.mjs). */
class HearingTest {
    @get:Rule val tmp = TemporaryFolder()
    private val fx: JSONObject by lazy {
        var dir: File? = File("").absoluteFile
        while (dir != null && !File(dir, "tools/hearing-fixtures.json").exists()) dir = dir.parentFile
        JSONObject(File(dir!!, "tools/hearing-fixtures.json").readText())
    }
    private fun each(key: String, f: (JSONObject) -> Unit) { val a = fx.getJSONArray(key); assertTrue(key, a.length() > 0); for (i in 0 until a.length()) f(a.getJSONObject(i)) }
    private fun trust(s: String) = HearSure.Trust.valueOf(s.uppercase())
    private fun src(name: String) = File("src/main/java/com/anjy/atlas/$name").readText()

    @Test fun realWordsAreNotRewritten() {
        each("fixHeard") { assertEquals(it.toString(), it.getString("out"), Speech.fixHeard(it.getString("text"), it.optInt("speechMs", 10_000), it.optString("hint"), it.optString("trust").ifEmpty { null }?.let { t -> trust(t) })) }
        each("wakeLeftover") { assertEquals(it.toString(), it.getString("out"), Speech.dropWakeLeftover(it.getString("text"))) }
    }

    @Test fun howSureItWas() {
        each("trust") { val h = Speech.heardFrom(it.getJSONObject("answer").toString()); assertEquals(it.getString("name"), trust(it.getString("trust")), h.trust); assertEquals(it.getString("name"), it.getBoolean("unsure"), h.unsure) }
        each("gemini") { assertEquals(it.toString(), trust(it.getString("trust")), HearSure.geminiTrust(it.getJSONObject("candidate"))) }
        each("phoneScore") { assertEquals(it.toString(), trust(it.getString("trust")), HearSure.phoneTrust(if (it.isNull("score")) null else it.getDouble("score").toFloat())) }
        each("second") { assertEquals(it.toString(), trust(it.getString("out")), HearSure.secondOpinion(it.getString("first"), it.getString("second"), trust(it.getString("trust")))) }
        each("worst") { val l = it.getJSONArray("list"); assertEquals(it.toString(), trust(it.getString("out")), HearSure.worst(List(l.length()) { i -> trust(l.getString(i)) })) }
    }

    /** Where an approval is decided (Situation.consent), with the words as they reach it. */
    @Test fun anUnsureHearingNeverApproves() {
        each("approves") {
            val t = trust(it.getString("trust")); val text = it.getString("text")
            Situation.heard(text, spoken = t != HearSure.Trust.TYPED, trust = t)
            val c = Situation.consent()
            assertEquals(it.toString(), it.getBoolean("yes") to it.getBoolean("always"), c.yes to c.always)
            assertEquals(it.toString(), Crew.consent(text).yes && !c.yes, Situation.unsureYes())
        }
        Situation.heard("yes, set yourself to autopilot", spoken = true, trust = HearSure.Trust.UNSURE); assertFalse(Situation.wantsLevel())
        Situation.heard("yes, set yourself to autopilot", spoken = true, trust = HearSure.Trust.SURE); assertTrue(Situation.wantsLevel())
        Situation.heard("fifty", spoken = true, trust = HearSure.Trust.UNSURE); assertTrue(Situation.unsureAnswer("fifty")); assertFalse("a no always counts", Situation.unsureAnswer("no"))
        val again = Situation.askAgain(Pending("chat1", "Email Bob the invoice", "you", token = "t")); assertTrue(again, again.contains("Email Bob the invoice") && again.contains("not allowed"))
        Situation.heard("")
    }

    @Test fun onlyWhatWasJustHeardHasATrustOfItsOwn() {
        Hear.note("yes", "en", false, HearSure.Trust.SURE)
        Situation.heard("yes", spoken = true); assertTrue(Situation.consent().yes)
        Situation.heard("yes, pay it", spoken = true); assertFalse("words nobody heard", Situation.consent().yes)
        Hear.note("yes", "en", false, HearSure.Trust.UNSURE)
        Situation.heard("yes", spoken = true); assertFalse(Situation.consent().yes); assertTrue(Hear.unsureNow())
        Situation.heard("yes"); assertTrue("typed", Situation.consent().yes)
        Situation.heard("Yes, allow it.", spoken = true, can = listOf("shown")); assertTrue("a tap on Allow", Situation.consent().yes)
        Situation.heard("")
    }

    @Test fun everyWayInCarriesIt() {
        val a = src("Aware.kt"); val approve = a.substring(a.indexOf("private suspend fun approve("))
        val gate = approve.indexOf("if (Situation.unsureYes()) return Tools.Result(Situation.askAgain(p))")
        assertTrue(gate in 0 until approve.indexOf("Bots.approve(id, yes")); assertTrue(gate < approve.indexOf("LinkTasks.answer(id, yes")); assertTrue(gate < approve.indexOf("ask.run(ctx)"))
        assertTrue("more budget goes through the same checks", a.contains("if (budget != null) approve(ctx,"))
        assertTrue(src("Conversation.kt").contains("trust = HearSure.worst(late.map { it.trust })"))
        assertTrue(src("AvatarService.kt").contains("onSpoken = {}, typed = true)"))
        assertTrue(src("VoiceInput.kt").contains("Hear.note(t, Hear.lastLanguage, trust == HearSure.Trust.UNSURE, trust)"))
        assertTrue(src("Hear.kt").contains("field(\"include[]\", \"logprobs\")"))
    }

    @Test fun longTalkIsCutAndJoined() {
        each("pieces") { c ->
            val runs = c.getJSONArray("runs"); val loud = (0 until runs.length()).flatMap { i -> val r = runs.getJSONArray(i); List(r.getInt(1) / 20) { r.getInt(0) == 1 } }.toBooleanArray()
            val out = c.getJSONArray("out"); fun row(a: JSONArray) = HearLong.Piece(a.getInt(0), a.getInt(1), a.getBoolean(2))
            assertEquals(c.getString("name"), List(out.length()) { row(out.getJSONArray(it)) }, HearLong.pieces(loud))
        }
        each("join") { assertEquals(it.getString("name"), HearLong.Joined(it.getString("text"), it.getBoolean("doubt")), HearLong.join(it.getString("a"), it.getString("b"), it.getBoolean("voiced"))) }
        each("cues") { assertEquals(it.toString(), it.getString("out"), HearLong.cue(it.getInt("ms"), it.getBoolean("pausing"))) }
        val ps = HearLong.pieces(BooleanArray(HearLong.LONGEST_MS / 20) { true })
        assertEquals(0, ps.first().from); assertEquals(30_000, ps.last().to); ps.zipWithNext { a, b -> assertTrue(b.from < a.to) }
    }

    @Test fun talkingPastAMinuteIsNotCutOff() {
        val ep = Speech.Endpointer(); var v = Speech.Heard.GOING
        repeat(150_000 / 20) { if (v == Speech.Heard.GOING) v = ep.feed(0.1f) }
        assertEquals(Speech.Heard.GOING, v)
        repeat(460_000 / 20) { if (v == Speech.Heard.GOING) v = ep.feed(0.1f) }
        assertEquals(Speech.Heard.DONE, v); assertTrue(ep.full); assertEquals(HearLong.LONGEST_MS, ep.ms)
    }

    /** "Listening…" comes from the first sound, and nothing on screen says it before. */
    @Test fun listeningShowsOnlyOnceTheMicrophoneIsOpen() {
        val h = src("Hear.kt"); assertTrue(h.indexOf("HearLong.cue(ep.ms, ep.pausing)") > h.indexOf("r.read(buf, got, frame - got)"))
        assertTrue(src("VoiceInput.kt").contains("removeCallbacks(notReady); onPartial(HearLong.LISTENING)"))
        for (f in listOf("MainActivity.kt", "AssistActivity.kt")) assertFalse(f, src(f).contains("\"Listening…\""))
        assertTrue(src("AvatarService.kt").contains("say(HearLong.OPENING, who = \"You\", dim = true)"))
    }

    private class Box : SecretStore.Box {
        override fun seal(plain: ByteArray) = ByteArray(plain.size) { (plain[it].toInt() xor 0x5a).toByte() }
        override fun open(sealed: ByteArray) = seal(sealed)
    }
    @Test fun aRecordingIsKeptEncryptedAndGoesByItself() {
        var now = 1_000_000L; val dir = File(tmp.root, "hearing"); val k = KeptFiles(dir, { Box() }) { now }
        val said = ByteArray(6400) { (it % 7).toByte() }; val rec = Recording(said, BooleanArray(10) { it > 2 }, 140)
        val one = k.keep(rec)
        val raw = File(dir, one.id).readBytes(); assertFalse("the sound is readable on disk", String(raw, Charsets.ISO_8859_1).contains(String(said.copyOf(64), Charsets.ISO_8859_1)))
        val back = k.open(one.id)!!; assertArrayEquals(said, back.pcm); assertArrayEquals(rec.loud, back.loud); assertEquals(140, back.speechMs)
        k.drop(one.id); assertTrue(k.list().isEmpty()); assertNull(k.open(one.id))
        repeat(4) { k.keep(rec) }; assertEquals("three at most", 3, k.list().size); assertEquals(3, dir.listFiles()!!.size)
        now += KeptFiles.KEEP_MS + 10; assertTrue(k.list().isEmpty()); assertEquals("nothing left on disk", 0, dir.listFiles()!!.size)
        k.drop("../else"); assertNull(k.open("../else"))
        // it's never sent anywhere by itself, nor logged
        val h = src("HearKept.kt"); assertFalse(h.contains("Sync.")); assertTrue(h.contains("noBackupFilesDir"))
        assertTrue(src("Hear.kt").contains("val kept = keep && HearKept.keep(ctx, said)"))
    }
}
