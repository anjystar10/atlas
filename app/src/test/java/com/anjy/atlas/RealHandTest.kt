package com.anjy.atlas

import com.anjy.atlas.RealHand.By
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** R32: only his own finger says yes. The rules; on a real screen, with another app trying: HandOnDevice.kt. */
class RealHandTest {
    private val src = File("src/main/java").walk().filter { it.extension == "kt" }.associate { it.name to it.readText().replace("\r\n", "\n") }

    @Test fun onlyWhatIsKnownToBeRealIs() {
        assertEquals(By.HAND, RealHand.judge(0, true)); assertEquals("no device behind it", By.MADE, RealHand.judge(0, false))
        assertEquals("an accessibility service made it", By.MADE, RealHand.judge(0x800, true)); assertEquals(By.MADE, RealHand.judge(0x801, true))
        assertEquals("another app's window over it", By.COVERED, RealHand.judge(1, true)); assertEquals("over a part of it", By.COVERED, RealHand.judge(2, true))
    }
    @Test fun onePressIsOneClickWhereItWas() {
        val p = RealHand.Presses(); fun take(now: Long, l: Int = 100) = p.take(l, 100, l + 100, 200, now)
        assertEquals("nobody pressed", By.MADE, take(1_000))
        p.down(150f, 150f, By.HAND, 2_000); p.more(151f, 150f, By.HAND, 2_100, true); assertEquals(By.HAND, take(2_110)); assertEquals("used up", By.MADE, take(2_120))
        p.down(150f, 150f, By.HAND, 3_000); p.more(150f, 150f, By.HAND, 3_100, true); assertEquals("somewhere else", By.MADE, take(3_110, 500))
        p.down(150f, 150f, By.HAND, 4_000); p.more(150f, 150f, By.HAND, 4_100, true); assertEquals("long ago", By.MADE, take(5_200))
        p.down(150f, 150f, By.HAND, 6_000); p.more(150f, 150f, By.COVERED, 6_100, true); assertEquals("covered as it ended", By.COVERED, take(6_110))
        p.down(150f, 150f, By.MADE, 7_000); p.more(150f, 150f, By.HAND, 7_100, true); assertEquals("a made beginning", By.MADE, take(7_110))
        p.key(By.HAND, 8_000); assertEquals(By.HAND, take(8_050)); p.key(By.MADE, 9_000); assertEquals(By.MADE, take(9_050))
    }
    @Test fun strangersAreAppsThatDoNotSayTheyAreTools() {
        val me = "com.anjy.atlas"; val tool = "com.google.talk/com.google.talk.Service"
        fun s(on: String?, vararg tools: String) = RealHand.strangers(on, me, tools.toList())
        assertFalse(s(null)); assertFalse(s("")); assertFalse("Atlas's own", s("$me/$me.AtlasAccess")); assertFalse(s(tool, tool)); assertFalse("the short way to write it", s("com.google.talk/.Service", "com.google.talk/com.google.talk.Service"))
        assertTrue(s("a.b/a.b.C")); assertTrue("one among good ones", s("$me/$me.AtlasAccess:$tool:a.b/a.b.C", tool)); assertTrue("Android names it but can't say what it is", s(tool))
    }
    @Test fun aTypedYesFromAnotherAppDoesNotCount() {
        Situation.heard("yes", hand = false); assertFalse(Situation.consent().yes); assertTrue(Situation.consent().why, Situation.consent().why.contains("their own hand"))
        Situation.heard("yes"); assertTrue(Situation.consent().yes); Situation.heard("")
        assertTrue("without a word about the hand, it was not his", src.getValue("Conversation.kt").contains("byHand: Boolean = false) {\n        val app"))
    }
    @Test fun noNotificationSaysYes() {
        // each yes is a page to open; its receiver turns it away before anything else, also from a card an older Atlas left
        val a = src.getValue("AnswerActivity.kt")
        for (y in listOf("BotReceiver.ACTION_APPROVE", "BotReceiver.ACTION_APPROVE_PLAN", "BotReceiver.ACTION_APPROVE_TODAY", "Autonomy.ACTION_ALWAYS", "Autonomy.ACTION_APPROVE_ALL", "LinkReceiver.ALLOW", "LinkReceiver.CTRL_ALLOW", "ScreenGate.ACTION_OK"))
            assertTrue(y, a.substringAfter("val YES = setOf(").substringBefore("fun orNow").contains(y))
        for (f in listOf("BotService.kt", "Autonomy.kt", "LinkTasks.kt")) assertTrue(f, src.getValue(f).contains("if (AnswerActivity.refused(intent)) return"))
        assertFalse(src.getValue("ScreenGate.kt").substringAfter("internal fun onReceive(").substringBefore("\n    }").contains("true)"))
        for ((f, t) in listOf("Bots.kt" to "BOT_ANSWER", "Autonomy.kt" to "AUTONOMY", "LinkTasks.kt" to "LAPTOP_ANSWER", "Remote.kt" to "CONTROL_ANSWER", "ScreenGate.kt" to "SCREEN_ANSWER"))
            assertTrue("$f $t", Regex("AnswerActivity\\.orNow\\([^\\n]*Notices\\.TapEach\\.$t\\b").containsMatchIn(src.getValue(f)))
        // a new button on a notification that says yes has to come here first: these are all the words on them
        val words = src.filterKeys { it != "Notices.kt" }.values.flatMap { Regex("Notification\\.Action\\.Builder\\(null[^,]*, \"([^\"$]*)").findAll(it).map { m -> m.groupValues[1].trim() } }.toSet()
        assertEquals(setOf("Undo", "Always Allow", "Keep Asking", "Approve All", "Start listening", "Pause", "Stop", "Approve", "Deny", "Approve Whole Plan", "Allow Today", "Doing it now", "Snooze 10 min", "Skip", "Go Ahead", "Not Now", "Stop All Trading"), words)
    }
    @Test fun nothingInAtlasStandsInForHisFinger() {
        for ((f, s) in src) if (f != "RealHand.kt") assertFalse(f, s.contains("standIn")); assertEquals(2, Regex("standIn").findAll(src.getValue("RealHand.kt")).count())
        assertTrue(src.getValue("AllowTap.kt").contains("RealHand.yes(it)") && src.getValue("AllowTap.kt").contains("RealHand.needs(v)")); assertTrue(src.getValue("OwnScreen.kt").contains("RealHand.needsUnguarded(it)"))
    }
}
