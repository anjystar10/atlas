package com.anjy.atlas

import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Before
import org.junit.Test
import java.io.File
import java.util.concurrent.CopyOnWriteArrayList

/** The laptop hears first (LaptopHear.kt): what is sent, how far its words are trusted, and what happens when it fails. */
class LaptopHearTest {
    private val fx: JSONObject by lazy {
        var dir: File? = File("").absoluteFile
        while (dir != null && !File(dir, "tools/hearing-fixtures.json").exists()) dir = dir.parentFile
        JSONObject(File(dir!!, "tools/hearing-fixtures.json").readText())
    }
    private fun each(key: String, f: (JSONObject) -> Unit) { val a = fx.getJSONArray(key); assertTrue(key, a.length() > 0); for (i in 0 until a.length()) f(a.getJSONObject(i)) }
    private fun src(name: String) = File("src/main/java/com/anjy/atlas/$name").readText()
    private fun said(text: String, t: HearSure.Trust) = Speech.Transcript(text, "en", t == HearSure.Trust.UNSURE, t)
    private fun yes(t: Speech.Transcript): Crew.Consent { Situation.heard(t.text, spoken = true, trust = t.trust); return Situation.consent().also { Situation.heard("") } }
    private val none = HearSure.Trust.NONE; private val sure = HearSure.Trust.SURE; private val unsure = HearSure.Trust.UNSURE

    /** A made-up laptop. [answer]: what it says after the message it is given, or null. */
    private class Fake(val answer: (Int) -> JSONObject? = { null }, val sending: (Int) -> Unit = {}) : LaptopHear.Wire {
        val sent = CopyOnWriteArrayList<JSONObject>()
        @Volatile var reply: JSONObject? = null
        override fun send(message: JSONObject) { sending(sent.size); sent.add(message); answer(sent.size)?.let { reply = it } }
        override fun await(ms: Long): JSONObject? { val end = System.nanoTime() + ms * 1_000_000; while (reply == null && System.nanoTime() < end) Thread.sleep(2); return reply }
    }
    private fun words(text: String, unsure: Boolean = false) = JSONObject().put("tid", "t").put("text", text).put("language", "en").put("unsure", unsure)
    private fun three() = LaptopHear.messages(ByteArray(LaptopHear.PART_BYTES * 2 + 10), "Atlas", "en-GB", "t")

    @Before fun awake() { LaptopHear.rested() }

    @Test fun itsWordsApproveNoMoreThanAShortPlainYes() = each("laptopReply") {
        val name = it.getString("name"); val r = it.getJSONObject("reply")
        if (it.has("fails")) {
            val e = try { LaptopHear.decode(r); null } catch (e: Exception) { e }
            assertNotNull(name, e); assertEquals(name, it.getString("fails") == "unsupported", e is LaptopHear.Unsupported)
            if (r.has("error")) assertFalse("$name: the laptop's own message is passed on", e!!.message!!.contains(r.getString("error")))
        } else {
            val t = LaptopHear.decode(r)
            assertEquals(name, it.getString("text"), t.text); assertEquals(name, if (it.isNull("language")) null else it.getString("language"), t.language)
            assertEquals(name, HearSure.Trust.valueOf(it.getString("trust").uppercase()), t.trust); assertEquals(name, t.trust == unsure, t.unsure)
            val c = yes(t); assertEquals(name, it.getBoolean("approves") to it.getBoolean("always"), c.yes to c.always)
        }
    }

    @Test fun theSoundIsCutToFitAndNothingIsLost() {
        each("laptopParts") {
            val wav = ByteArray(it.getInt("bytes")) { i -> (i * 31 + i / 7).toByte() }; val want = it.getJSONArray("chars")
            val m = LaptopHear.messages(wav, "Atlas, Ada", "en-GB", "t1")
            assertEquals(it.toString(), List(want.length()) { i -> want.getInt(i) }, m.map { p -> p.getString("wav").length })
            assertArrayEquals(it.toString(), wav, m.map { p -> java.util.Base64.getDecoder().decode(p.getString("wav")) }.fold(ByteArray(0)) { a, b -> a + b })
            m.forEachIndexed { i, p ->
                assertEquals(setOf("tid", "part", "parts", "wav", "hint", "language"), p.keys().asSequence().toSet())
                assertEquals(i, p.getInt("part")); assertEquals(m.size, p.getInt("parts")); assertEquals("t1", p.getString("tid")); assertEquals("Atlas, Ada", p.getString("hint")); assertEquals("en-GB", p.getString("language"))
            }
        }
    }

    @Test fun hausaYorubaAndIgboNeverGoToIt() = each("laptopLanguage") {
        val l = if (it.isNull("language")) null else it.getString("language")
        assertEquals(it.toString(), it.getBoolean("asked"), LaptopHear.knows(l))
        assertEquals(it.toString(), it.getBoolean("asked"), LaptopHear.ready(true, true, true, 1000, caps("hear"), l))
        if (it.has("sent")) assertEquals(it.getString("sent"), LaptopHear.messages(ByteArray(44), "", l, "t")[0].getString("language"))
    }

    private fun caps(vararg c: String) = JSONObject().put("caps", JSONArray(c.toList()))
    @Test fun itIsAskedOnlyWhenItIsThere() {
        val on = caps("tasks", "voice", "hear")
        assertTrue(LaptopHear.ready(true, true, true, 1000, on, null))
        assertFalse("switched off", LaptopHear.ready(false, true, true, 1000, on, null))
        assertFalse("not linked", LaptopHear.ready(true, false, true, 1000, on, null))
        assertFalse("offline", LaptopHear.ready(true, true, false, 1000, on, null))
        assertFalse("an old beat", LaptopHear.ready(true, true, true, 90_000, on, null))
        assertFalse("its engine isn't ready", LaptopHear.ready(true, true, true, 1000, caps("tasks", "voice"), null))
        assertFalse(LaptopHear.ready(true, true, true, 1000, null, null))
    }

    @Test fun aLaptopThatHasGoneCostsOneBoundedWait() {
        val f = Fake(); val t0 = System.nanoTime()
        try { LaptopHear.ask(f, three(), 300) { true }; fail() } catch (_: IllegalStateException) {}
        assertTrue((System.nanoTime() - t0) / 1_000_000 in 250..3000)
        val on = caps("hear"); val now = System.currentTimeMillis()
        assertFalse("it rests", LaptopHear.ready(true, true, true, 1000, on, null, now))
        assertFalse(LaptopHear.ready(true, true, true, 1000, on, null, now + 110_000)); assertTrue("two minutes", LaptopHear.ready(true, true, true, 1000, on, null, now + 121_000))
        // short for a few words, longer for a minute, never without end
        assertEquals(5_800L, LaptopHear.waitMs(2 * 32_000)); assertEquals(29_000L, LaptopHear.waitMs(60 * 32_000)); assertEquals(30_000L, LaptopHear.waitMs(600 * 32_000))
    }

    @Test fun aSlowNetworkDoesNotStretchTheWait() {
        val f = Fake(sending = { Thread.sleep(1000) }); val t0 = System.nanoTime()
        try { LaptopHear.ask(f, three(), 200) { true }; fail() } catch (_: IllegalStateException) {}
        assertTrue((System.nanoTime() - t0) / 1_000_000 < 900)
        Thread.sleep(2500); assertEquals("after the time limit no further part goes out", 1, f.sent.size)
    }

    @Test fun aFailureRestsItAndAnUnknownLanguageDoesNot() {
        try { LaptopHear.ask(Fake({ JSONObject().put("error", "language not supported").put("unsupported", true) }), three(), 3000) { true }; fail() } catch (_: LaptopHear.Unsupported) {}
        assertFalse(LaptopHear.resting())
        assertEquals("hello", LaptopHear.ask(Fake({ if (it == 3) words("hello") else null }), three(), 3000) { true }.text); assertFalse(LaptopHear.resting())
        try { LaptopHear.ask(Fake({ JSONObject().put("error", "x").put("unsupported", false) }), three(), 3000) { true }; fail() } catch (_: IllegalStateException) {}
        assertTrue(LaptopHear.resting()); LaptopHear.rested()
        val t0 = System.nanoTime()
        try { LaptopHear.ask(Fake(sending = { throw java.io.IOException("offline") }), three(), 20_000) { true }; fail() } catch (_: IllegalStateException) {}
        assertTrue("a relay that can't be reached isn't waited for", (System.nanoTime() - t0) / 1_000_000 < 5000); assertTrue(LaptopHear.resting())
    }

    /** Loading or busy (R28-R16): this recording goes to the cloud, the next one to the laptop again. */
    @Test fun aBusyLaptopIsNotRested() {
        val busy = JSONObject().put("error", "still loading").put("unsupported", false).put("busy", true)
        val rec = Recording(ByteArray(640 * 50), BooleanArray(50) { true }, 1000)
        val t = HearWrite.down(rec, "") { wav -> HearWrite.piece(listOf("laptop", "groq")) { if (it == 0) LaptopHear.ask(Fake({ busy }), LaptopHear.messages(wav, "", null, "t"), 3000) { true } else said("book a table", sure) } }
        assertEquals("book a table", t.text); assertFalse(LaptopHear.resting())
        try { LaptopHear.ask(Fake({ busy }), three(), 3000) { true }; fail() } catch (e: Exception) { assertEquals("with no cloud it's asked again in a moment", 503, (e as? Gemini.Failure)?.code) }
    }

    /** R28-R14: with the language on "Any" the laptop would write Yoruba down as something else. */
    @Test fun whoAlsoSpeaksYorubaIsHeardByTheCloud() {
        assertEquals(listOf("groq", "openai", "gemini"), Hear.order(true, true) { keys[it] }.map { it.first })
        assertEquals("no cloud key: the laptop is better than nothing", listOf("laptop"), Hear.order(true, true) { null }.map { it.first })
        assertEquals("laptop", Hear.order(true, false) { keys[it] }.first().first)
        assertTrue("only when the language is on Any", src("Hear.kt").contains("LaptopHear.alsoSpeaks(ctx) && language(ctx) == null"))
        assertTrue("off by default", src("LaptopHear.kt").contains("Store.getFlag(ctx, \"hear_also_ng\", false)"))
        assertTrue(src("MainActivity.kt").contains("\"I Also Speak Yoruba, Hausa or Igbo\""))
    }

    @Test fun heIsToldThatTheCloudMayListenToo() {
        val m = src("MainActivity.kt"); val row = m.substring(m.indexOf("\"Hearing on My Laptop\""), m.indexOf("\"Language You Speak\""))
        assertEquals("both lines say it", 2, Regex("isn't sure what it heard[^\"]*a cloud service listens too").findAll(row).count())
        for (f in listOf("MainActivity.kt", "Self.kt", "Hear.kt")) for (l in src(f).lines()) if (Regex("(leaves?|stays on) (your|the|this) laptop").containsMatchIn(l)) assertTrue(l, l.contains("a cloud service listens too"))
    }

    @Test fun anEarlyAnswerStopsTheRest() {
        val f = Fake({ if (it == 1) JSONObject().put("error", "no").put("unsupported", true) else null }, { if (it > 0) Thread.sleep(400) })
        try { LaptopHear.ask(f, three(), 5000) { true }; fail() } catch (_: LaptopHear.Unsupported) {}
        Thread.sleep(1300); assertTrue("${f.sent.size}", f.sent.size <= 2)
    }

    @Test fun afterCancelNothingMoreIsSent() {
        var on = false; val none = Fake()
        try { LaptopHear.ask(none, three(), 3000) { on }; fail() } catch (_: HearWrite.Stopped) {}
        Thread.sleep(100); assertEquals(0, none.sent.size)
        on = true; val f = Fake({ on = false; null }); val t0 = System.nanoTime()
        try { LaptopHear.ask(f, three(), 10_000) { on }; fail() } catch (_: HearWrite.Stopped) {}
        assertTrue("Cancel doesn't wait for the laptop", (System.nanoTime() - t0) / 1_000_000 < 3000)
        Thread.sleep(100); assertEquals(1, f.sent.size); assertFalse("Cancel isn't a failure", LaptopHear.resting())
        // nor does the cloud get it
        val asked = mutableListOf<Int>()
        try { HearWrite.piece(listOf("laptop", "groq")) { i -> asked.add(i); throw HearWrite.Stopped() }; fail() } catch (_: HearWrite.Stopped) {}
        assertEquals(listOf(0), asked)
    }

    // ---- where it stands among the others

    private val keys = mapOf("groq" to "g", "openai" to "o", "gemini" to "m")
    @Test fun theLaptopGoesFirstAndTheRestStaysAsItWas() {
        assertEquals(listOf("laptop", "groq", "openai", "gemini"), Hear.order(true) { keys[it] }.map { it.first })
        assertEquals(listOf("groq" to "g", "openai" to "o", "gemini" to "m"), Hear.order(false) { keys[it] })
        assertEquals("no key at all", listOf("laptop"), Hear.order(true) { assertNotEquals("laptop", it); null }.map { it.first })
        assertTrue(Hear.order(false) { null }.isEmpty())
    }

    @Test fun aModelIsUsedWithTheLaptopAloneTheCloudAloneOrBoth() {
        val l = listOf("laptop"); val c = listOf("groq"); val both = l + c
        for (e in listOf(l, c, both)) assertTrue("$e", Hear.modelUsable(e, 100, 0, 0))
        assertFalse(Hear.modelUsable(emptyList(), 100, 0, 0))
        assertTrue("the cloud being down doesn't stop the laptop", Hear.modelUsable(both, 100, 0, 200)); assertTrue(Hear.modelUsable(l, 100, 0, 200))
        assertFalse(Hear.modelUsable(c, 100, 0, 200)); assertFalse("the phone hears after everything failed", Hear.modelUsable(l, 100, 200, 0)); assertFalse(Hear.modelUsable(both, 100, 200, 200))
        assertTrue(Hear.modelUsable(both, 100, 200, 0))
    }

    @Test fun whatHeIsToldIsRight() {
        val alone = Hear.describe(listOf("laptop")); assertTrue(alone, alone.contains("your laptop") && alone.contains("the phone's own as backup") && !alone.contains("Groq") && !alone.contains("key"))
        val both = Hear.describe(listOf("laptop", "groq", "gemini")); assertTrue(both, both.indexOf("your laptop") in 0 until both.indexOf("Groq") && both.indexOf("Groq") < both.indexOf("the phone's own last"))
        val cloud = Hear.describe(listOf("groq")); assertTrue(cloud, cloud.contains("Groq") && !cloud.contains("laptop") && cloud.contains("the phone's own as backup"))
        assertTrue(Hear.describe(emptyList()).startsWith("the phone's own speech recognition"))
    }

    @Test fun whenItFailsTheSameSoundGoesStraightOn() {
        val rec = Recording(ByteArray(640 * 50) { (it % 9).toByte() }, BooleanArray(50) { true }, 1000)
        val got = mutableListOf<Pair<String, ByteArray>>(); val e = listOf("laptop", "groq")
        for (why in listOf(IllegalStateException("late"), LaptopHear.Unsupported())) {
            got.clear(); rec.done.clear()
            val t = HearWrite.down(rec, "") { sound -> HearWrite.piece(e) { i -> got.add(e[i] to sound); if (i == 0) throw why else said("book a table", sure) } }
            assertEquals("book a table", t.text); assertEquals(e, got.map { it.first }); assertArrayEquals(rec.pcm, got[1].second)
        }
        try { HearWrite.piece(e) { i -> throw if (i == 0) IllegalStateException("late") else Gemini.Failure("busy", code = 503) }; fail() }
        catch (x: Gemini.Failure) { assertEquals("the cloud's own trouble decides whether to try again", 503, x.code) }
    }

    @Test fun whenItIsUnsureTheNextOneListensToo() {
        fun of(vararg t: Speech.Transcript): Pair<Speech.Transcript, Int> { var n = 0; val r = HearWrite.piece(listOf("laptop", "groq", "openai").take(t.size)) { n++; t[it] }; return r to n }
        of(said("book a table", none), said("x", sure)).let { (r, n) -> assertEquals("one hearing is enough when it isn't unsure", 1, n); assertEquals(none, r.trust) }
        of(said("look a table", unsure), said("book a table", sure)).let { (r, n) -> assertEquals(2, n); assertEquals("book a table", r.text); assertEquals(sure, r.trust) }
        of(said("guess", unsure), said("yes", sure)).let { (r, _) -> assertFalse("a yes only one of them heard", yes(r).yes) }
        of(said("no", unsure), said("now", sure)).let { (r, _) -> assertEquals("a no is never lost", "no", r.text); assertEquals(unsure, r.trust) }
        of(said("yes", unsure)).let { (r, _) -> assertEquals("nobody else to ask", unsure, r.trust); assertFalse(yes(r).yes) }
        // a no that only Gemini heard, both unsure (R28-R18)
        HearWrite.piece(listOf("laptop", "gemini")) { if (it == 0) said("go on", unsure) else said("no, don't", unsure) }.let { assertEquals("no, don't", it.text); assertTrue(it.unsure) }
        // Groq unsure as well: OpenAI is asked, as it was before there was a laptop
        of(said("book a cable", unsure), said("look a table", unsure), said("book a table", sure)).let { (r, n) -> assertEquals(3, n); assertEquals("book a table", r.text) }
        of(said("no", unsure), said("now", unsure), said("now", sure)).let { (r, _) -> assertEquals("no", r.text) }
        of(said("guess", unsure), said("yes", unsure), said("yes", sure)).let { (r, _) -> assertTrue("two others heard it, as without a laptop", yes(r).yes) }
        of(said("guess", unsure), said("guess", unsure), said("yes", sure)).let { (r, _) -> assertFalse(yes(r).yes) }
        of(said("look a table", unsure), said("book a table", unsure)).let { (r, _) -> assertEquals("Groq's words", "book a table", r.text); assertEquals(unsure, r.trust) }
        // noise written down as the names it was told to expect: the next one hears nothing, so nothing was said
        of(said("Atlas, Anjy, Stoa.", unsure), said("", none), said("x", sure)).let { (r, n) -> assertEquals("", r.text); assertEquals(2, n) }
        of(said("no", unsure), said("", none)).let { (r, _) -> assertEquals("a no is never lost", "no", r.text); assertEquals(unsure, r.trust) }
        // Groq first: as it always was
        assertEquals("hm", HearWrite.piece(listOf("groq", "openai")) { if (it == 0) said("hm", unsure) else said("", none) }.text)
        of(said("know", unsure), said("no", unsure), said("", none)).let { (r, _) -> assertEquals("no", r.text) }
    }

    @Test fun tryingAgainSendsTheLaptopOnlyWhatIsMissing() {
        val loud = BooleanArray(2000) { true } + BooleanArray(50) + BooleanArray(2000) { true }
        val rec = Recording(ByteArray(loud.size * 640), loud, 80_000); var n = 0
        try { HearWrite.down(rec, "") { HearWrite.piece(listOf("laptop")) { if (++n == 2) throw IllegalStateException("late"); said("first", none) } }; fail() } catch (_: IllegalStateException) {}
        n = 0; val t = HearWrite.down(rec, "") { HearWrite.piece(listOf("laptop")) { n++; said("second", none) } }
        assertEquals(1, n); assertEquals("first second", t.text); assertEquals(none, t.trust)
        assertTrue("a recording in a language it doesn't know isn't sent to it piece by piece", src("Hear.kt").contains("{ rec.notForLaptop = true; throw e }") && src("Hear.kt").contains("!rec.notForLaptop"))
    }

    /** The answer can come before the last part has been sent: it's caught all the same. */
    @Test fun aQuickAnswerIsNotMissed() {
        val a = Link.expect("hear_reply", "t9")
        Link.handle(JSONObject().put("k", "hear_reply").put("tid", "other").put("text", "not this one")); assertNull(a.await(0))
        Link.handle(JSONObject().put("k", "hear_reply").put("tid", "t9").put("text", "hello")); assertEquals("hello", a.await(0)?.optString("text")); a.close()
        val s = src("LaptopHear.kt"); assertTrue(s.indexOf("Link.expect(\"hear_reply\", tid)") in 0 until s.indexOf("Link.send(lap.device, \"hear_req\""))
    }

    @Test fun nothingHeardIsLoggedOrLeavesByAnotherWay() {
        val s = src("LaptopHear.kt"); for (w in listOf("Log.", "println", "URL(", "Http", "Store.putString", "File(")) assertFalse(w, s.contains(w))
        assertEquals("the one way out", 1, Regex("Link\\.send\\w*\\(").findAll(s).count())
        assertTrue(s.contains("Store.getFlag(ctx, \"hear_laptop\", true)")); assertTrue(src("MainActivity.kt").contains("LaptopHear.setEnabled(this, on)"))
    }
}
