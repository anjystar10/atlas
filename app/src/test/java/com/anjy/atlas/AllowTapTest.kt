package com.anjy.atlas

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** R20-R1: an Allow counts only for a request that has been under it a while, and never as the second tap of two. On a real screen: TapsOnDevice.kt. */
class AllowTapTest {
    private val slop = 20

    @Test fun onlyWhatHasBeenThereAWhile() {
        val r = AllowTap.Rule(); assertFalse("never seen", r.counts(10_000, false))
        r.seen("a", 100, 500, slop, 1_000)
        assertFalse(r.counts(1_699, false)); assertTrue(r.counts(1_700, false)); assertFalse("the second of two", r.counts(9_000, true))
        r.seen("a", 104, 495, slop, 5_000); assertTrue("a few pixels are not a move", r.counts(5_100, false))
        r.seen("a", 100, 540, slop, 6_000); assertFalse("it moved", r.counts(6_100, false)); assertTrue(r.counts(6_700, false))
        r.seen("b", 100, 540, slop, 8_000); assertFalse("another request in the same place", r.counts(8_100, false))
        r.gone(); assertFalse("covered", r.counts(20_000, false)); r.seen("b", 100, 540, slop, 21_000); assertFalse(r.counts(21_500, false))
        r.gone(); r.seen(null, 1, 1, slop, 30_000); assertFalse("no request", r.counts(40_000, false))
        val slow = AllowTap.Rule(); slow.seen("a", 0, 0, slop, 0 + 1); slow.seen("a", slop, 0, slop, 5_000); slow.seen("a", 2 * slop, 0, slop, 5_100); assertFalse("a slow slide is a move too", slow.counts(5_200, false))
        val again = AllowTap.Rule(); again.seen("a", 5, 5, slop, 9_000, from = 2_000); assertTrue("the same one, only drawn again", again.counts(9_010, false))
    }

    /** Two requests, two quick taps: the first tap's work takes the phone a second, so the second is only looked at long after. */
    @Test fun aLateSecondTapIsJudgedByWhenTheFingerCameDown() {
        val t = AllowTap.Touches(); val a = AllowTap.Rule().apply { seen("a", 100, 500, slop, 1_000) }
        t.down(110f, 510f, 5_000, 5_001, 48f); t.of(5_060).let { (down, second) -> assertTrue(a.counts(down, second)) }
        val b = AllowTap.Rule().apply { seen("b", 100, 500, slop, 5_100) }
        t.down(110f, 510f, 5_120, 6_200, 48f); t.of(6_210).let { (down, second) -> assertEquals(5_120L, down); assertTrue(second); assertFalse(b.counts(down, second)); assertFalse("even alone it is too early", b.counts(down, false)) }
        t.down(110f, 510f, 7_000, 7_001, 48f); t.of(7_050).let { (down, second) -> assertTrue("a tap of its own, later", b.counts(down, second)) }
        t.down(110f, 900f, 7_200, 7_201, 48f); assertFalse("quick, but somewhere else", t.of(7_250).second); t.up(7_260)
        assertEquals("a screen reader's click has no touch", 60_000L to false, t.of(60_000))
    }

    /** R20-R10: the floating panel's Allow stays the same button when its request changes, so a long press began on one and ended on another. */
    @Test fun aLongPressBelongsToTheRequestItBeganOn() {
        val t = AllowTap.Touches(); val r = AllowTap.Rule().apply { seen("a", 100, 500, slop, 1_000) }
        t.down(110f, 510f, 5_000, 5_001, 48f); r.seen("b", 100, 500, slop, 5_300); t.up(6_200)
        t.of(6_210).let { (down, second) -> assertEquals(5_000L, down); assertFalse("the finger went down on the first", r.counts(down, second)) }
        val still = AllowTap.Rule().apply { seen("a", 100, 500, slop, 1_000) }; t.of(6_210).let { (down, second) -> assertTrue("held long, but the same one all along", still.counts(down, second)) }
        t.down(110f, 510f, 20_000, 20_001, 48f); assertEquals("still held", 20_000L, t.of(29_000).first); t.up(29_001); assertEquals("a screen reader's click, long after", 40_000L, t.of(40_000).first)
        assertTrue(src("AllowTap.kt").contains("ACTION_UP || e.actionMasked == MotionEvent.ACTION_CANCEL) touches.up("))
    }

    @Test fun turningTradingBackOnIsAYesToo() = assertTrue(Regex("\"Turn Trading Back On\\?\"[^\\n]*asks = ").containsMatchIn(src("TradingUi.kt")))

    @Test fun theShadeMovesUpToo() {
        AllowTap.again(1_000_000); assertTrue(AllowTap.again(1_000_300)); assertTrue(AllowTap.again(1_000_900)); assertFalse(AllowTap.again(1_001_600))
        for (f in listOf("BotService.kt", "LinkTasks.kt", "Autonomy.kt")) assertTrue(f, src(f).contains("(again || OwnScreen.buttonsShut())) return")); assertTrue(src("ScreenGate.kt").contains("!again && !OwnScreen.buttonsShut()"))
    }

    /** Every way to say yes goes through it, and Deny never does. */
    @Test fun everyAllowIsGuarded() {
        val code = File("src/main/java").walk().filter { it.extension == "kt" }.associate { it.name to it.readText() }
        for ((f, s) in code) for (line in s.lines()) {
            if (Regex("(pill|chip|button|primary)\\(\"Allow( Once)?\"").containsMatchIn(line)) assertTrue("$f: $line", line.contains("AllowTap.guard("))
            if (line.contains("primaryLabel = \"Allow\"") && !line.contains("asks = ")) throw AssertionError("$f: $line")
            assertFalse("$f: $line", Regex("AllowTap\\.guard\\((pill|chip|button|secondary)\\(\"Deny").containsMatchIn(line))
        }
        assertTrue(code.getValue("TradingUi.kt").contains("locked = true, asks = ")); assertTrue(code.getValue("MainActivity.kt").contains("if (yes != null) AllowTap.guard(it, { yes }, go)"))
        assertTrue("Always Allow's own pop-up", code.getValue("BotActivity.kt").contains("AllowTap.guard(it, { shown }) { allow(true); d.dismiss() }")); assertTrue("wider OKs", code.getValue("CrewActivity.kt").contains("AllowTap.guard(button(label) {}, { shown }) { allow(scope) }"))
        // every touch is heard before a button gets it
        assertTrue(code.getValue("OwnScreen.kt").contains("if (e != null) AllowTap.heard(e); return")); assertTrue(code.getValue("MiniPanel.kt").contains("AllowTap.heard(ev)"))
    }

    /** "Online" is what is true now, not what was true when this phone last heard. */
    @Test fun aDeviceIsOnlineOnlyWhileItIs() {
        assertTrue(LinkCore.online(10_000, 20_000)); assertFalse("this phone has heard nothing for an hour", LinkCore.online(10_000, 3_600_000)); assertFalse(LinkCore.online(80_000, 0)); assertFalse("the clock went back", LinkCore.online(0, -5))
        assertFalse(src("Mind.kt").contains("Named(\"This phone\", \"Online\")")); assertTrue(src("HomeUi.kt").contains("Src(devices = Mind.devices())"))
        val p = MindData.partsFrom(MindData.Src(devices = listOf(MindData.Named("Laptop", "Seen 2 h ago")))).first { it.id == "devices" }; assertEquals("Seen 2 h ago", p.items[0].note)
    }

    private fun src(f: String) = File("src/main/java/com/anjy/atlas/$f").readText()
}
