package com.anjy.atlas

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.nio.ByteBuffer

/** The new look (0.12.5): one face, one typeface, gold only for what needs the user, no shouting labels. Read from the source, as the PC's test does. */
class LookTest {
    private val code = File("src/main/java").walk().filter { it.extension == "kt" }.associate { it.name to it.readText() }
    private val fonts = File("src/main/res/font")

    @Test fun theOldOrbAndItsFontsAreGone() {
        for ((f, s) in code) assertFalse("$f still draws the orb", Regex("\\b(OrbView|GlOrbView|CpuOrbView|OrbPainter|orb\\.frag|orb_still)\\b").containsMatchIn(s))
        for (f in listOf("assets/orb.frag", "res/drawable-nodpi/orb_still.png")) assertFalse(f, File("src/main/$f").exists())
        assertEquals(setOf("onest_regular.ttf", "onest_medium.ttf", "onest_semibold.ttf", "geist_mono.ttf"), fonts.list()!!.toSet())
        for ((f, s) in code) for (m in Regex("R\\.font\\.(\\w+)").findAll(s)) assertTrue("$f: ${m.value}", File(fonts, m.groupValues[1] + ".ttf").exists())
        assertTrue("Onest's licence travels with it", File("src/main/assets/licenses/Onest-OFL.txt").readText().contains("SIL Open Font License"))
    }

    /** Each weight is a file of its own, so it is the same on every Android version and in a PDF. */
    @Test fun theWeightsAreReal() {
        for ((name, want) in listOf("regular" to 400, "medium" to 500, "semibold" to 600)) {
            val b = ByteBuffer.wrap(File(fonts, "onest_$name.ttf").readBytes()); val tables = HashMap<String, Int>()
            for (i in 0 until b.getShort(4)) { val at = 12 + i * 16; tables[String(ByteArray(4) { b.get(at + it) }, Charsets.US_ASCII)] = b.getInt(at + 8) }
            assertEquals(name, want, b.getShort(tables.getValue("OS/2") + 4).toInt()); assertFalse("$name varies", "fvar" in tables)
        }
    }

    /** A shader made of two took the emulator's graphics software down (GroundFade); two plain passes draw the same. */
    @Test fun noShaderIsMadeOfTwo() { for ((f, t) in code) assertFalse("$f makes a shader of two", Regex("\\bComposeShader\\(").containsMatchIn(t)) }

    @Test fun goldOnlyMeansNeedsYou() {
        assertEquals(0xFFFFC861.toInt(), Palette.NEEDS)
        for ((f, s) in code) if (f != "Design.kt") assertFalse("$f names the gold itself instead of Palette.NEEDS", s.contains("FFC861", ignoreCase = true))
        fun ratio(a: Int, b: Int): Double { val x = luminance(a); val y = luminance(b); return (maxOf(x, y) + 0.05) / (minOf(x, y) + 0.05) }
        assertTrue("words on it can be read", ratio(Palette.NEEDS, Palette.NEEDS_INK) > 7)
        // every Allow is gold, wherever it is offered
        assertTrue(code.getValue("HomeUi.kt").contains("pill(\"Allow\", gold = true)")); assertTrue(code.getValue("CrewActivity.kt").contains("button(\"Allow Once\", \"needs\")"))
        assertTrue(code.getValue("BotActivity.kt").contains("button(\"Allow Once\", needs = true)")); assertTrue(code.getValue("LinkUi.kt").contains("primary(\"Allow\", Palette.NEEDS)"))
    }

    /** One colour for the main button on every page, in every theme, and never gold. */
    @Test fun theMainButtonIsTheSameEverywhere() {
        val themes = org.json.JSONObject(File("../tools/themes.json").readText()).getJSONArray("themes"); var golden = 0
        for (i in 0 until themes.length()) for (mode in listOf("dark", "light")) {
            val t = themes.getJSONObject(i); val o = t.getJSONObject(mode); fun c(k: String) = o.getString(k).removePrefix("#").toInt(16) or (0xFF shl 24)
            val p = Palette(c("bg"), 0, 0, 0, c("fg"), 0, 0, 0, 0, 0, 0, 0, 0, c("primaryTop"), c("primaryBottom"), c("onPrimary"))
            if (p.main == p.primaryBottom) assertEquals(p.onPrimary, p.mainInk) else { golden++; assertEquals(p.fg, p.main); assertEquals(p.bg, p.mainInk); assertEquals("only the gold theme's nights", "midnight dark", "${t.getString("id")} $mode") }
        }
        assertEquals(1, golden)
        for ((f, s) in code) if (f.endsWith("Activity.kt") || f == "Focus.kt") assertFalse("$f fills a button by itself", Regex("Finish\\(BLUE|Finish\\([^\\n]*primaryBottom").containsMatchIn(s))
        val m = code.getValue("MainActivity.kt"); assertTrue(m.contains("val color = if (colorAsked == DONE || colorAsked == BLUE) MAIN else colorAsked")); assertTrue(m.contains("Finish(if (color == BLUE) MAIN else color,"))
        assertTrue(code.getValue("stoa_StoaUi.kt").contains("Finish(MAIN, -1f, dark, d)"))
    }

    /** Every word in a PDF is drawn with the one paint that keeps its letters readable. Read back for real by files-on-device.yml. */
    @Test fun aPdfsTextStaysText() {
        val s = code.getValue("DocPdf.kt"); assertTrue(s.contains("fontFeatureSettings = \"'calt' off\"")); assertEquals("one place makes text paint", 1, Regex("TextPaint\\(Paint").findAll(s).count())
        assertFalse(Regex("fontFeatureSettings").findAll(code.getValue("Markdown.kt")).any())
    }

    /** The space above a paragraph is above its first line only, whether Android measures each line afresh or passes the last one's numbers on. */
    @Test fun onlyTheFirstLineOfAParagraphHasSpaceAbove() {
        for (passedOn in listOf(true, false)) {
            val r = Markdown.Raise(26); var fm = -40; val lines = (0..3).map { i -> fm = r.of(i == 0, if (passedOn) fm else -40); fm }
            assertEquals("passed on: $passedOn", listOf(-66, -40, -40, -40), lines)
        }
    }

    @Test fun noShoutingAndNoBallsForFaces() {
        for ((f, s) in code) { assertFalse("$f has small capitals", s.contains("isAllCaps = true")); assertFalse(f, Regex("text\\(s\\.uppercase\\(\\)|text\\(\"[A-Z][A-Z ]{3,}\"").containsMatchIn(s)) }
        for (f in listOf("MainActivity.kt", "CrewActivity.kt", "HomeUi.kt")) assertFalse("$f paints a glossy ball", code.getValue(f).contains("DDE6FF"))
    }

    /** On Atlas's own screens the floating Mind would sit over the words (an alarm's, a bot's page), and be a second one to pay for. */
    @Test fun theFloatingMindStaysOffAtlasItself() {
        val app = code.getValue("AtlasApp.kt"); assertTrue(app.contains("onActivityResumed(a: android.app.Activity) = AvatarService.cover(a, true)")); assertTrue(app.contains("onActivityPaused(a: android.app.Activity) = AvatarService.cover(a, false)"))
        assertEquals("every place that shows the floating one asks", 3, Regex("mindFrame\\?\\.visibility = if \\(\\(?hidden\\b").findAll(code.getValue("AvatarService.kt")).count())
    }

    @Test fun homeIsFirstAndChatIsAPageOfItsOwn() {
        val m = code.getValue("MainActivity.kt")
        assertTrue(m.contains("get() = listOf(HOME, 0, 3, 2)")); assertTrue(m.contains("?: HOME\n")); assertTrue("a widget or an older link still finds Chat", m.contains("\"atlas\", \"chat\" -> 0"))
        assertTrue(code.getValue("HomeUi.kt").contains("listOf(MainActivity.HOME to \"Home\", 0 to \"Chat\", 3 to \"Bots\", 2 to \"Me\")"))
        // the panel sends a long request to where all of it is shown: Chat, not whatever page opens first
        assertTrue(Regex("detail\\?\\.isNotEmpty\\(\\) == true\\) \\{ startActivity\\(Intent\\(this, MainActivity::class\\.java\\)\\.putExtra\\(\"tab\", \"chat\"\\)").containsMatchIn(code.getValue("AvatarService.kt")))
    }
}
