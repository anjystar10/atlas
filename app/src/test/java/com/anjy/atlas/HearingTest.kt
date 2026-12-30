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
        each("trust") { val h = Speech.heardFrom(it.getJSONObject("answer").toString()); assertEquals(it.getString("name"), trust(it.getString("trust")), h.trust); assertEquals(it.getString("name"), it.getBoolean("unsure"), h.unsure)
            assertEquals(it.getString("name"), trust(it.getString("trust")), HearSure.trustOf(it.getJSONObject("answer"))) }
        each("gemini") { assertEquals(it.toString(), trust(it.getString("trust")), HearSure.geminiTrust(it.getJSONObject("candidate"))) }
        each("phoneScore") { assertEquals(it.toString(), trust(it.getString("trust")), HearSure.phoneTrust(if (it.isNull("score")) null else it.getDouble("score").toFloat())) }
        each("second") { assertEquals(it.toString(), trust(it.getString("out")), HearSure.secondOpinion(it.getString("first"), it.getString("second"), trust(it.getString("trust")))) }
        each("settle") { val r = HearSure.settle(Speech.Transcript(it.getString("first"), null, true), Speech.Transcript(it.getString("second"), null, false, trust(it.getString("trust")))); assertEquals(it.toString(), it.getString("text") to trust(it.getString("out")), r.text to r.trust) }
        each("whole") { val l = it.getJSONArray("trusts"); assertEquals(it.toString(), trust(it.getString("out")), HearSure.whole(List(l.length()) { i -> trust(l.getString(i)) }, it.getBoolean("doubt"), it.getInt("speechMs"))) }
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
        assertTrue(src("AvatarService.kt").contains("onSpoken = {}, typed = true, byHand = his)"))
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
        each("cues") { assertEquals(it.toString(), it.getString("out"), HearLong.cue(it.getInt("ms"), it.getBoolean("pausing"), it.optBoolean("byItself"))) }
        each("television") { c ->
            val ep = Speech.Endpointer(byItself = c.getBoolean("byItself")); var v = Speech.Heard.GOING; val steps = c.getJSONArray("steps")
            for (i in 0 until steps.length()) { val s = steps.getJSONArray(i); repeat(s.getInt(1) / 20) { if (v == Speech.Heard.GOING) v = ep.feed(s.getDouble(0).toFloat()) } }
            assertEquals(c.getString("name"), c.getString("out"), v.name.lowercase())
        }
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
        val h = src("Hear.kt"); assertTrue(h.indexOf("HearLong.cue(ep.ms, ep.pausing, byItself)") > h.indexOf("r.read(buf, got, frame - got)"))
        assertTrue(src("VoiceInput.kt").contains("removeCallbacks(notReady); onPartial(HearLong.LISTENING)"))
        for (f in listOf("MainActivity.kt", "AssistActivity.kt")) assertFalse(f, src(f).contains("\"Listening…\""))
        assertTrue(src("AvatarService.kt").contains("say(HearLong.OPENING, who = \"You\", dim = true)"))
    }

    // ---- HearWrite, really run: a made-up recording and made-up services
    private fun rec(vararg runs: Pair<Boolean, Int>): Recording {
        val loud = runs.flatMap { (v, ms) -> List(ms / 20) { v } }.toBooleanArray()
        return Recording(ByteArray(loud.size * 640), loud, loud.count { it } * 20)
    }
    private fun said(text: String, t: HearSure.Trust = HearSure.Trust.SURE) = Speech.Transcript(text, "en", t == HearSure.Trust.UNSURE, t)
    private fun may(t: Speech.Transcript): Boolean { Situation.heard(t.text, spoken = true, trust = t.trust); return Situation.consent().yes.also { Situation.heard("") } }

    @Test fun aRecordingIsAsSureAsItsWorstPiece() {
        val long = rec(true to 40_000, false to 1000, true to 40_000)
        var n = 0
        val bad = HearWrite.down(long, "") { if (++n == 1) said("Go through the list") else said("yes", HearSure.Trust.UNSURE) }
        assertEquals("Go through the list yes", bad.text); assertEquals(HearSure.Trust.UNSURE, bad.trust); assertTrue(bad.unsure)
        n = 0; assertEquals(HearSure.Trust.SURE, HearWrite.down(rec(true to 40_000, false to 1000, true to 40_000), "") { said(if (++n == 1) "yes send that" else "and tell Ada") }.trust)
        n = 0; val doubt = HearWrite.down(rec(true to 80_000), "") { said(if (++n == 1) "yes send that" else "and tell Ada") }
        assertEquals("the shared words weren't found", HearSure.Trust.UNSURE, doubt.trust)
        val cough = HearWrite.down(rec(true to 300), "") { said("Okay.") }
        assertEquals("Okay.", cough.text); assertFalse("a cough written down as Okay", may(cough)); assertTrue(may(HearWrite.down(rec(true to 300), "") { said("yes") })); assertTrue(may(HearWrite.down(rec(true to 1000), "") { said("Okay.") }))
        assertEquals("Set a reminder", HearWrite.down(rec(true to 1000), "", afterWake = true) { said("las, set a reminder") }.text)
    }
    @Test fun silenceIsNotSentAndACoughIsJudgedByItself() {
        var n = 0; val a = HearWrite.down(rec(true to 54_600, false to 1400), "") { n++; said(if (n == 1) "words he said" else "Okay.") }
        assertEquals("words he said", a.text); assertEquals(1, n)
        n = 0; val b = HearWrite.down(rec(true to 54_600, false to 1000, true to 300, false to 1300), "") { n++; said(if (n == 1) "words he said" else "Thank you.") }
        assertEquals("words he said", b.text); assertEquals(2, n)
    }
    @Test fun twoEngines() {
        fun two(a: Speech.Transcript, b: Speech.Transcript) = HearWrite.piece(listOf("groq", "openai")) { if (it == 0) a else b }
        val u = HearSure.Trust.UNSURE
        assertTrue(may(two(said("yes", u), said("yes")))); assertFalse(may(two(said("guess", u), said("yes")))); assertFalse(may(two(said("yes", u), said("yes to all of them"))))
        two(said("no", u), said("now")).let { assertEquals("no", it.text); assertEquals(u, it.trust) }
        run { val asked = mutableListOf<Int>(); HearWrite.piece(listOf("groq", "openai")) { i -> asked.add(i); said("hello") }; assertEquals("one sure engine is enough", 1, asked.size) }
        assertEquals("the next one when the first fails", "hi", HearWrite.piece(listOf("groq", "gemini")) { if (it == 0) throw Gemini.Failure("busy", code = 429) else said("hi") }.text)
        try { HearWrite.piece(listOf("groq", "gemini")) { throw if (it == 0) Gemini.Failure("offline", offline = true) else Gemini.Failure("key", code = 401) }; fail() } catch (e: Gemini.Failure) { assertTrue(e.offline) }
    }
    @Test fun afterCancelNothingMoreIsSent() {
        var n = 0; var on = true
        try { HearWrite.down(rec(true to 300_000), "", go = { on }) { if (++n == 2) on = false; said("la la") }; fail() } catch (_: HearWrite.Stopped) {}
        assertEquals(2, n)
        n = 0; on = true
        try { HearWrite.piece(listOf("groq", "openai"), { on }) { n++; on = false; throw Gemini.Failure("busy", code = 503) }; fail() } catch (_: HearWrite.Stopped) {}
        assertEquals("the next engine was asked", 1, n)
        val h = src("Hear.kt"); assertTrue(h.contains("writeDown(ctx, said, usedTail) { !cancelled }"))
        val c = h.substring(h.indexOf("writeDown(ctx, said, usedTail)")); assertTrue("cancelled is looked at before keeping", c.indexOf("if (cancelled) return", c.indexOf("catch (e: Exception)")) in 0 until c.indexOf("HearKept.keep("))
    }
    @Test fun tryingAgainSendsOnlyWhatIsMissingAndIsAlwaysUnsure() {
        val r = rec(true to 40_000, false to 1000, true to 40_000, false to 1000, true to 40_000); var n = 0
        try { HearWrite.down(r, "") { if (++n == 3) throw Gemini.Failure("busy", code = 429); said("part $n") }; fail() } catch (_: Gemini.Failure) {}
        val back = Recording.of(r.bytes()); assertEquals("they survive being kept", 2, back.done.size)
        val sent = mutableListOf<Int>(); val got = HearSure.late(HearWrite.down(back, "") { sent.add(it.size); said("yes") })
        assertEquals("part 1 part 2 yes", got.text); assertEquals(1, sent.size); assertEquals(HearSure.Trust.UNSURE, got.trust); assertTrue(got.unsure)
        assertFalse("a yes said earlier", may(HearSure.late(said("yes"))))
        assertTrue(src("Hear.kt").contains("val got = try { HearSure.late(writeDown(ctx, rec)) }"))
    }
    @Test fun whatWasSaidWhileAtlasWorkedNeverPushesOutHis() {
        var now = 5_000_000L; val k = KeptFiles(File(tmp.root, "h2"), { Box() }) { now }
        val his = k.keep(rec(true to 200)); repeat(5) { now += 1000; k.keep(rec(true to 200), aside = true) }
        assertEquals(3, k.list().size); assertTrue(k.list().any { it.id == his.id })
        repeat(2) { now += 1000; k.keep(rec(true to 200)) }; assertEquals(0, k.list().count { it.aside }); assertTrue(k.list().any { it.id == his.id })
        val a = src("AvatarService.kt"); assertTrue(a.contains("Hear.open(this, byItself = true, aside = true,"))
    }
    /** Delete opens by itself: it needs a tap that counts, and not the AI's. */
    @Test fun deletingAKeptRecordingIsGuarded() {
        assertTrue(src("HearKept.kt").contains("secondaryLabel = \"Delete\", secondaryLess = false, secondaryAsks = \"kept:"))
        assertTrue(src("MainActivity.kt").contains("if (secondaryAsks != null) AllowTap.guard(this, { secondaryAsks })"))
        assertTrue(File("src/main/AndroidManifest.xml").readText().contains(".HearKeptReceiver")); assertTrue(src("HearKept.kt").contains("ELAPSED_REALTIME_WAKEUP"))
    }
    @Test fun refusalsAreRefusals() {
        for (t in listOf("leave it", "forget about it", "okay leave it", "no", "alright forget it", "yes but not that much", "stop", "ok abeg no", "leave the rest", "not for Bob", "later")) assertTrue(t, Crew.refused(t))
        for (t in listOf("yes", "100 more calls", "no wahala, carry go", "ok")) assertFalse(t, Crew.refused(t))
        assertTrue(src("Bots.kt").contains("if (Crew.refused(text)) { j.budgetStop"))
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
        assertTrue(src("Hear.kt").contains("val kept = keep && HearKept.keep(ctx, said, aside)"))
    }
}
