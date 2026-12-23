package com.anjy.atlas

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import kotlin.math.abs

/** The Atlas Mind (MindData.kt, MindShape.kt, MindMotion.kt): only real things, the same shape as the PC's, and quiet at rest. */
class MindTest {
    private fun job(state: String, bot: String? = null, parent: String? = null) = MindData.Job(state, bot, parent)

    // the PC's test: "the Mind shows only what is really there" (desktop/test/newlook.test.mjs)
    @Test fun itShowsOnlyWhatIsReallyThere() {
        val none = MindData.partsFrom()
        assertEquals(listOf("memories", "reminders", "bots", "trading", "devices", "apps"), none.map { it.id })
        assertTrue(none.all { it.count == 0 && !it.busy && !it.needs })
        val some = MindData.partsFrom(MindData.Src(listOf("a", "  ", null), listOf(MindData.Task("x", "planned"), MindData.Task("y", "done")), setOf("planned"), listOf(MindData.Named("Inbox bot", id = "b")),
            listOf(job(BotRules.AWAITING_APPROVAL, "b"), job(BotRules.RUNNING, parent = "p")), BotRules.WAITING_ON_USER, BotRules.RUNNING))
        assertEquals(listOf(1, 1, 1, 0, 0, 0), some.map { it.count })
        assertTrue(some[2].needs); assertFalse("a helper is not a job of its own", some[2].busy); assertEquals("Needs you", some[2].items[0].note)
        val many = MindData.partsFrom(MindData.Src(List(5000) { "m$it" }))
        assertEquals("the true number", 5000, many[0].count); assertTrue(MindData.shapeOf(many).startsWith("memories:${MindData.MAX_NODES}|"))
        assertEquals("the newest first", "m4999", many[0].items[0].title)
    }

    @Test fun anEmptyClusterIsOneFaintPoint() {
        val s = MindShape.build(MindData.partsFrom(), true)
        fun points(g: Int) = (0 until s.points).filter { s.pts[it * MindShape.PT + 7].toInt() == g }
        for (g in 0..5) { val p = points(g); assertEquals("cluster $g", 1, p.size); assertTrue("faint", (3..5).all { s.pts[p[0] * MindShape.PT + it] <= 0.41f }) }
        val two = MindShape.build(MindData.partsFrom(MindData.Src(listOf("a", "b"))), true)
        assertEquals("its middle and one for each thing", 3, (0 until two.points).count { two.pts[it * MindShape.PT + 7].toInt() == 0 })
    }

    /** The numbers are what desktop/renderer/mind.js builds from the same lists: 100 memories, 3 reminders, 12 bots, 1 app. */
    @Test fun itIsTheSameMindAsThePcs() {
        val many = { n: Int -> List(n) { MindData.Named("x$it") } }
        val p = MindData.partsFrom(MindData.Src(List(100) { "x$it" }, List(3) { MindData.Task("x$it", "o") }, setOf("o"), many(12), apps = many(1)))
        for ((small, n, m, a, b) in listOf(listOf(false, 2950, 4531, 35314.46, 44746.13), listOf(true, 992, 1188, 11862.99, 10994.38))) {
            val s = MindShape.build(p, small as Boolean)
            assertEquals(n, s.points); assertEquals(m, s.lines)
            assertEquals(a as Double, s.pts.sumOf { it.toDouble() }, 0.5); assertEquals(b as Double, s.seg.sumOf { it.toDouble() }, 0.5)
        }
        val small = MindShape.build(p, true); val full = MindShape.build(p, false)
        assertTrue("less to draw when it's small", small.lines * 3 < full.lines && small.points * 2 < full.points)
    }

    @Test fun goldOnlyWhenSomethingNeedsTheUser() {
        val S = MindState.entries
        for (s in S) assertEquals("nothing waits: $s", s == MindState.NEEDS, MindMotion.showing(s, needs = false, busy = true) == MindState.NEEDS)
        assertEquals(MindState.NEEDS, MindMotion.showing(MindState.IDLE, needs = true, busy = true)); assertEquals(MindState.WORKING, MindMotion.showing(MindState.IDLE, needs = false, busy = true))
        for (s in listOf(MindState.LISTENING, MindState.THINKING, MindState.SPEAKING)) assertEquals("never in the middle of talking", s, MindMotion.showing(s, needs = true, busy = true))
        for (s in S) { val m = MindMotion(false); m.step(s, 0f, 0.0, 84.0, 84.0, emptyList(), hold = true); assertEquals("$s", s == MindState.NEEDS, m.gold.any { it > 0f }) }
    }

    /** Gold ink by day is (232, 153, 13): opening Atlas on a light page with a request waiting froze the Mind into the still picture. */
    @Test fun aGoldMindByDayIsNotABrokenOne() {
        assertEquals(null, MindView.wrong(255, 232, 0)); assertTrue(src("MindGl.kt").contains("for (i in 0..2) light = maxOf(light, row.get(x * 4 + i)")); assertFalse(src("MindGl.kt").contains("maxB"))
        for ((a, l, c) in listOf(Triple(10, 0, 0), Triple(255, 20, 0), Triple(255, 200, 255))) assertNotNull(MindView.wrong(a, l, c))
    }

    @Test fun atRestItDrawsAtMost24TimesASecond() {
        for (s in listOf(MindState.IDLE, MindState.WORKING, MindState.NEEDS)) {
            assertTrue("$s", 1000.0 / MindMotion.gapMs(s, 0f, false, small = false) <= 24.0)
            assertTrue("$s, small", 1000.0 / MindMotion.gapMs(s, 0f, false, small = true) <= 16.0)
            assertTrue("$s, Battery Saver", 1000.0 / MindMotion.gapMs(s, 0f, false, small = false, saver = true) <= 10.0)
        }
        assertTrue("it can think for minutes", 1000.0 / MindMotion.gapMs(MindState.THINKING, 0f, false, false) <= 31)
        for (small in listOf(true, false)) { assertEquals(16L, MindMotion.gapMs(MindState.LISTENING, 0.3f, false, small)); assertEquals("a finger on it", 16L, MindMotion.gapMs(MindState.IDLE, 0f, true, small)) }
    }

    /** Left alone it drifts more slowly and draws far less; a touch, a voice or something to do and it is lively again at once. */
    @Test fun leftAloneItIsCalmUntilSomebodyComes() {
        val m = MindMotion(true); val places = MindShape.build(MindData.partsFrom(), true).places
        fun run(s: MindState, seconds: Double, voice: Float = 0f): Double { val t = m.time; val n = (seconds * 10).toInt(); repeat(n) { m.step(s, voice, 0.1, 372.0, 250.0, places) }; return (m.time - t) / seconds }
        assertEquals("lively first", 1.0, run(MindState.IDLE, 7.0), 0.001); assertFalse(m.calm)
        run(MindState.IDLE, 10.0); assertTrue(m.calm); assertEquals(MindMotion.CALM_PACE, run(MindState.IDLE, 5.0), 0.02)
        for (small in listOf(true, false)) {
            assertEquals(160L, MindMotion.gapMs(MindState.IDLE, 0f, false, small, calm = true)); assertEquals("a voice is never slowed", 16L, MindMotion.gapMs(MindState.LISTENING, 0.3f, false, small, calm = true))
        }
        assertTrue("no frame moves it further than a lively one of 15 a second", 0.160 * MindMotion.CALM_PACE <= 0.066)
        run(MindState.LISTENING, 0.1); assertFalse("somebody spoke", m.calm); assertTrue(run(MindState.LISTENING, 1.0) > 0.8)
        run(MindState.NEEDS, 9.0); assertTrue(m.calm); m.touching = true; m.step(MindState.NEEDS, 0f, 0.1, 372.0, 250.0, places); assertFalse("touched", m.calm)
        m.touching = false; run(MindState.NEEDS, 9.0); m.wake(); assertFalse("seen again", m.calm); assertTrue(src("MindGl.kt").contains("recent.fill(0f); owner.wake() }"))
    }

    /** Wired in: nothing drawn while it can't be seen, the screen is off, or it is scrolled away, and one thing at a time decides that. */
    @Test fun nothingIsDrawnWhileItCantBeSeen() {
        val gl = src("MindGl.kt"); val v = src("MindView.kt")
        assertTrue(gl.contains("thread?.paused = !(isShown && windowVisibility == View.VISIBLE && screenOn && !owner.scrolledAway)"))
        assertTrue(gl.contains("while (running && (paused || (owner.still && drewStill))) { lock.wait()"))
        for (f in listOf("onVisibilityChanged", "onWindowVisibilityChanged", "onScreenStateChanged")) assertTrue(f, Regex("override fun $f\\([^\\n]*updatePaused\\(").containsMatchIn(gl))
        assertTrue(v.contains("scrolledAway = away; gl?.updatePaused()")); assertTrue("pushed off without a scroll", v.contains("OnGlobalLayoutListener { lookAway() }")); assertTrue("under a page of its own", src("stoa_Pages.kt").contains("pagesShown(false)"))
        assertTrue("software chips get the picture", v.contains("usePicture()") && gl.contains("if (!soft && MindView.isSoftware(renderer)) throw"))
        val main = src("MainActivity.kt"); assertTrue("Home's stops under the talking screen", src("TalkUi.kt").contains("a.pagesShown(false)")); assertTrue(main.contains("(pageHost.parent as View).visibility = if (on) View.VISIBLE else View.INVISIBLE")); assertTrue(main.contains("if (keepScroll && page?.fits(tab, pageLook()) == true) { refreshPage(); return }"))
    }

    @Test fun aSlowChipGetsFewerPixelsThenThePicture() {
        assertFalse(MindView.tooSlow(0, 700f, 0f)); assertTrue(MindView.tooSlow(0, 900f, 0f)); assertTrue(MindView.tooSlow(5, 130f, 0f)); assertTrue(MindView.tooSlow(20, 10f, 19f)); assertFalse(MindView.tooSlow(20, 10f, 9f))
        assertEquals(listOf(0.6f, 0.4f, 0f), listOf(1f, 0.6f, 0.4f).map { MindView.lower(it) })
        for (r in listOf("Google SwiftShader", "llvmpipe (LLVM 17)", "Android Emulator OpenGL ES Translator (Google SwiftShader)")) assertTrue(r, MindView.isSoftware(r))
        assertFalse(MindView.isSoftware("Adreno (TM) 710 Qualcomm"))
    }

    @Test fun reduceMotionHoldsItStill() {
        val m = MindMotion(true); val places = MindShape.build(MindData.partsFrom(), true).places
        fun look() = m.turn.toList() + m.act.toList() + listOf(m.time.toFloat(), m.glow.toFloat(), m.flare.toFloat(), m.level.toFloat())
        m.step(MindState.LISTENING, 0f, 0.05, 372.0, 250.0, places, hold = true); val a = look()
        repeat(20) { m.step(MindState.LISTENING, 0f, 0.05, 372.0, 250.0, places, hold = true) }
        assertEquals(a, look())
        m.step(MindState.THINKING, 0f, 0.05, 372.0, 250.0, places, hold = true); assertTrue("but it shows what Atlas is doing", a != look())
        repeat(20) { m.step(MindState.THINKING, 0f, 0.05, 372.0, 250.0, places) }; assertTrue("without it, it moves", abs(m.time - 21.0) < 0.01)
    }

    @Test fun aTapFindsTheCoreOrTheClusterUnderIt() {
        val m = MindMotion(true); val places = MindShape.build(MindData.partsFrom(), true).places
        m.step(MindState.IDLE, 0f, 0.0, 372.0, 420.0, places, hold = true)
        assertEquals(MindMotion.CORE, m.hit(m.cx, m.cy, places))
        places.forEachIndexed { g, p -> val q = m.toScreen(p[0], p[1], p[2]); assertEquals(MindData.PARTS[g].name, g, m.hit(q[0], q[1], places)); assertTrue("on the screen", q[0] in 0.0..372.0 && q[1] in 0.0..420.0) }
        assertEquals(-1, m.hit(2.0, 2.0, places))
    }

    /** The names wait for the first frame: before it every cluster is at the top left corner of an empty screen. */
    @Test fun namesWaitForTheFirstFrame() {
        val m = MindMotion(true); val at = MindShape.build(MindData.partsFrom(), true).places.map { m.toScreen(it[0], it[1], it[2]) }; assertTrue("in the corner", at.all { abs(it[0]) < 5 && abs(it[1]) < 5 })
        val v = src("MindView.kt"); assertTrue(v.contains("if (!placed || width == 0) { nameUntil = ")); assertTrue(v.contains("if (!placed) { placed = true; post(firstNames) }")); assertEquals("nowhere else", 1, Regex("placed = true").findAll(v).count())
    }

    @Test fun namesNeverCoverEachOther() {
        val y = MindMotion.apart(listOf(doubleArrayOf(10.0, 100.0, 80.0), doubleArrayOf(50.0, 95.0, 80.0), doubleArrayOf(200.0, 98.0, 60.0)))
        assertEquals(95.0, y[1], 0.0); assertEquals("the lower one moves down", 117.0, y[0], 0.0); assertEquals("beside them, it stays", 98.0, y[2], 0.0)
    }

    /** The shaders are the PC's, but for the soft edge (which the PC does in CSS) and how finely pictures are read. */
    @Test fun theShadersAreThePcs() {
        val pc = File("../desktop/renderer/mindshaders.js").takeIf { it.exists() }?.readText() ?: return
        val phone = src("MindShaders.kt").replace("precision mediump sampler2D;", "")
        for (name in listOf("COMMON", "LV", "PV", "PF", "QV", "BF")) {
            val body = Regex("(?:export )?const $name=(?:COMMON\\+)?`(.*?)`(?:\\+OUT\\+`(.*?)`)?;\\n", RegexOption.DOT_MATCHES_ALL).find(pc); assertNotNull(name, body)
            body!!.groupValues.drop(1).filter { it.isNotEmpty() }.forEach { assertTrue("$name isn't the PC's any more", phone.contains(it)) }
        }
    }

    private fun src(f: String) = File("src/main/java/com/anjy/atlas/$f").readText()
}
