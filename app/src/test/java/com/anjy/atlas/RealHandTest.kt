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
        fun judge(flags: Int, device: Boolean, exploring: Boolean = false) = RealHand.judge(flags, device, exploring)
        assertEquals(By.HAND, judge(0, true)); assertEquals("no device behind it", By.MADE, judge(0, false)); assertEquals("a service's gesture", By.MADE, judge(0x800, false))
        // seen on Android 13: every touch of a real finger has this mark while any service that may make gestures is on, Atlas's own too
        assertEquals("his finger, through Android's filter", By.HAND, judge(0x800, true)); assertEquals(By.COVERED, judge(0x801, true))
        assertEquals("a screen reader makes presses of its own from his last touch", By.MADE, judge(0x800, true, exploring = true)); assertEquals(By.MADE, judge(0, true, exploring = true))
        assertEquals("another app's window over it", By.COVERED, judge(1, true)); assertEquals("a chat bubble somewhere else over Atlas: his finger is still his", By.HAND, judge(2, true)); assertEquals(By.COVERED, judge(3, true))
        assertTrue("not known yet: as if one were on", src.getValue("RealHand.kt").contains("manager?.isTouchExplorationEnabled ?: true"))
    }
    @Test fun onePressIsOneClickWhereItWas() {
        val p = RealHand.Presses(); fun take(now: Long, l: Int = 100) = p.take(l, 100, l + 100, 200, now)
        assertEquals("nobody pressed", By.MADE, take(1_000))
        p.down(150f, 150f, By.HAND, 2_000); p.more(151f, 150f, By.HAND, 2_100, true); assertEquals(By.HAND, take(2_110)); assertEquals("used up", By.MADE, take(2_120))
        p.down(150f, 150f, By.HAND, 3_000); p.more(150f, 150f, By.HAND, 3_100, true); assertEquals("somewhere else", By.MADE, take(3_110, 500))
        p.down(150f, 150f, By.HAND, 4_000); p.more(150f, 150f, By.HAND, 4_100, true); assertEquals("long ago", By.MADE, take(5_200))
        p.down(150f, 150f, By.HAND, 6_000); p.more(150f, 150f, By.COVERED, 6_100, true); assertEquals("covered as it ended", By.COVERED, take(6_110))
        p.down(150f, 150f, By.MADE, 7_000); p.more(150f, 150f, By.HAND, 7_100, true); assertEquals("a made beginning", By.MADE, take(7_110))
        // Android lets a finger slip a little off the button it pressed, and a pressed button shrinks a little: still that button, not the one beside it
        p.down(196f, 150f, By.HAND, 7_500); p.more(205f, 150f, By.HAND, 7_600, true); assertEquals("slipped off its edge", By.HAND, p.take(100, 100, 200, 200, 7_610, 8))
        p.down(230f, 150f, By.HAND, 7_700); p.more(230f, 150f, By.HAND, 7_800, true); assertEquals("beside it", By.MADE, p.take(100, 100, 200, 200, 7_810, 8))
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
        assertTrue("without a word about the hand, it was not his", src.getValue("Conversation.kt").contains("byHand: Boolean = false,\n"))
    }
    /** Written while Atlas was busy, and read only afterwards: whose hand it was goes along, as what it may answer does. */
    @Test fun aLateMessageKeepsWhoseHandItWas() {
        val c = src.getValue("Conversation.kt")
        assertTrue(c.contains("live.add(Said(t, can, Situation.heardTrust, !typed || byHand, m))")); assertTrue(c.contains("YesRules.join(late.map { YesRules.Added(it.hand, it.trust, it.can) })"))
        assertTrue("what was settled then isn't settled again", c.contains("hand = hand ?: (spoken || can != null || byHand)"))
        Situation.heard("yes", spoken = true, can = listOf("x"), trust = HearSure.Trust.TYPED, hand = false); assertFalse(Situation.consent().yes); Situation.heard("")
        assertTrue("says why", Situation.unsureAnswer("50").let { Situation.heard("50", hand = false); Situation.notPassedOn().contains("their own hand") }); Situation.heard("")
    }
    /** 0.12.7: a typed yes needs both, his own hand (R32) and all of the request in front of him or said to its end, with nothing newer below it (R35). */
    @Test fun aTypedYesNeedsHisHandAndTheWholeRequest() {
        val was = Situation.reached
        try {
            fun yes(hand: Boolean, reached: Boolean): Boolean { Situation.told = listOf("gym"); Situation.reached = { reached }; return Situation.heard("yes", trust = HearSure.Trust.TYPED, hand = hand) == listOf("gym") && Situation.consent().yes }
            assertTrue("both", yes(true, true)); assertFalse("another app typed it", yes(false, true)); assertFalse("he hadn't seen or heard it", yes(true, false)); assertFalse(yes(false, false))
            Situation.told = listOf("gym"); Situation.reached = { true }; Situation.heard("What time is it?"); assertEquals("until the next reply is finished, a yes answers nothing", emptyList<String>(), Situation.heard("yes"))
        } finally { Situation.reached = was; Situation.told = emptyList(); Situation.heard("") }
        // the tool that gives the yes asks for both, and each way a message comes in says whose hand it was
        val tool = src.getValue("Aware.kt").substringAfter("private suspend fun approve(", "").substringBefore("private suspend fun web("); assertTrue(tool.contains("Situation.consent()")); assertTrue(tool.contains("Situation.notTold("))
        assertTrue("what waited goes with its own proof", Regex("send\\(app, late\\.joinToString[^}]*\\}[\\s\\S]{0,300}can = all\\.can, trust = all\\.trust, hand = all\\.hand, added = ").containsMatchIn(src.getValue("Conversation.kt")))
        fun count(re: String) = src.mapValues { (_, s) -> Regex(re).findAll(s).count() }.filterValues { it > 0 }
        assertEquals(mapOf("Conversation.kt" to 2), count("Situation\\.heard\\(")); assertEquals(mapOf("AssistActivity.kt" to 1, "AvatarService.kt" to 5, "HearKept.kt" to 1, "MainActivity.kt" to 1), count("Conversation\\.(?:send|interject)\\("))
    }
    /** V127-R2: what another app added stays "not his" for the whole request it goes along with, though his own message took it along. */
    @Test fun wordsTakenAlongKeepWhoseTheyWere() {
        try {
            Situation.heard("What time is it?", hand = true); Situation.othersWords = true
            assertTrue(Situation.unsureAnswer("fifty")); assertTrue(Situation.notPassedOn().contains("their own hand")); assertFalse("a no always counts", Situation.unsureAnswer("no"))
            Situation.othersWords = false; assertFalse(Situation.unsureAnswer("fifty"))
        } finally { Situation.othersWords = false; Situation.heard("") }
        val c = src.getValue("Conversation.kt"); assertEquals("taken along, and read mid-work", 2, Regex("Situation\\.othersWords = ").findAll(c).count())
    }
    /** "Heard" needs every word said; for code and an address the voice says something else. The PC's onscreen.test.mjs. */
    @Test fun heardOnlyWhenTheVoiceSaysEveryWord() {
        for (t in listOf("Pay Bob 50 dollars", "**Waiting for your OK:** Send “hi”\nTo: bob@example.com")) assertTrue(t, Plain.saysAll(t))
        for (t in listOf("Run ```rm```", "Open https://a.example/x", "Open www.example.com", "See [this](https://a.example)")) assertFalse(t, Plain.saysAll(t))
    }
    /** Not only a yes to one request: whatever lets Atlas, or another device, do more from now on (on the PC, all of Me). */
    @Test fun lettingAtlasDoMoreNeedsHisHandToo() {
        fun has(f: String, re: String) = assertTrue("$f: $re", Regex(re).containsMatchIn(src.getValue(f)))
        fun says(f: String, vararg what: String) = what.forEach { assertTrue("$f: $it", src.getValue(f).contains(it)) }
        says("PermissionCenter.kt", "if (more) RealHand.guard(c)"); says("LinkUi.kt", "\"Reachable From Your Laptop\", Link.reachable(this), wider = true"); says("EmailUi.kt", "content = col, wider = true, primaryLabel = \"Connect\""); says("MainActivity.kt", "RealHand.guard(primary(\"Link a New Device\") {})")
        says("CrewActivity.kt", "RealHand.guard(button(\"Give It More Today\")", "RealHand.guardIf(chip(\"\$n ·", "RealHand.guardIf(chip(l, v == k2) {}", "if (!on) RealHand.guard(it) { flip() }", "RealHand.guard(add)", "if (paused) RealHand.guard(it)", "RealHand.guard(button(\"Duplicate\")", "RealHand.guard(button(\"Create Bot\"")
        says("BotExtrasActivity.kt", "RealHand.guardIf(chip(l, m == k) {}", "if (!on) RealHand.guard(it) { BotExtras.enableRoutine", "RealHand.guard(button(\"Remove\") {}) { BotExtras.removeRule(r) }")
        // decided, and saved, by what is so now, not by what the page drew a while ago
        assertFalse("an old copy of the bot is never saved over it", Regex("JSONObject\\(b!*\\.toString\\(\\)\\)\\.put\\(\"(access|budget|state|home|triggers)").containsMatchIn(src.getValue("CrewActivity.kt")))
        says("BotExtrasActivity.kt", "BotExtras.listen(onChange); render() }"); says("stoa_SlideSwitch.kt", "Handler(android.os.Looper.getMainLooper()).postDelayed({ busy = false; try { onChange(next) }")
        // a new place that widens something fails here until it is guarded and counted
        fun count(re: String) = src.mapValues { (_, s) -> Regex(re).findAll(s).count() }.filterValues { it > 0 }
        assertEquals(mapOf("PermissionCenter.kt" to 1, "Aware.kt" to 1), count("Autonomy\\.setLevel\\(")); assertEquals(mapOf("BotExtrasActivity.kt" to 1), count("BotExtras\\.setMode\\("))
        assertEquals(mapOf("CrewActivity.kt" to 1), count("Bots\\.giveMore\\(")); assertEquals(mapOf("LinkUi.kt" to 1), count("Remote\\.setAllowed\\(")); assertEquals(mapOf("AnswerActivity.kt" to 1, "Bots.kt" to 5), count("Autonomy\\.grant\\("))
        assertEquals(mapOf("CrewActivity.kt" to 3, "BotExtrasActivity.kt" to 1), count("BotExtras\\.saveSpecialist\\(")); assertEquals(mapOf("CrewActivity.kt" to 1), count("BotExtras\\.editSpecialist\\("))
        says("RealHand.kt", "By.HAND -> if (strangers(v.context)) prove(v.context, go) else go()"); assertEquals("a pop-up's yes too, touched and by key", 2, Regex("by\\(e\\) == By\\.HAND && !strangers\\(x\\.context\\)").findAll(src.getValue("RealHand.kt")).count()); assertEquals(mapOf("CrewActivity.kt" to 1, "BotExtrasActivity.kt" to 1, "Tools.kt" to 1), count("BotExtras\\.saveRoutine\\("))
        assertEquals(mapOf("CrewActivity.kt" to 1, "BotExtrasActivity.kt" to 2), count("BotExtras\\.enableRoutine\\(")); assertEquals(mapOf("BotExtrasActivity.kt" to 1), count("BotExtras\\.removeRule\\("))
        // an answer can give a bot more for today
        has("Bots.kt", "if \\(!his && job\\(id\\)\\?\\.budgetStop == true && !Crew\\.refused\\(text\\)\\) return false"); has("BotActivity.kt", "Bots\\.answer\\(j\\.id, t, his\\)"); has("CrewActivity.kt", "RealHand\\.typed\\(e, send\\)"); has("Threads.kt", "Bots\\.answer\\(target\\.first, m\\.text, his\\)")
        has("LinkUi.kt", "Control This Phone\"[^\\n]*wider = true"); has("MainActivity.kt", "\"Share My AI Keys\"[^\\n]*wider = true"); has("stoa_SlideSwitch.kt", "if \\(wider && next\\) RealHand\\.yes\\(it\\)")
        for ((f, title) in listOf("ConnectionsUi.kt" to "\"Add an MCP Server\"", "ConnectionsUi.kt" to "\"Paste a Setup\"", "ConnectionsUi.kt" to "\"Add a Web API\"", "ConnectionsUi.kt" to "s.name, s.url", "VaultUi.kt" to "\"Add a Sign-in\" else",
            "TradingUi.kt" to "\"Connect a Trading Account\" else", "TradingUi.kt" to "\"LIVE\" else \"PAPER\"} ·", "MainActivity.kt" to "\"Enter Your Link Code\"", "MainActivity.kt" to "\"Add a Service\" else", "MainActivity.kt" to "\"Service Address\""))
            assertTrue("$f: $title", src.getValue(f).lines().any { it.contains("sheet(null,") && it.contains(title) && it.contains("wider = true") })
        assertTrue(src.getValue("MainActivity.kt").contains("if (yes != null) AllowTap.guard(it, { yes }, go) else if (wider) RealHand.guard(it, go)"))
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
        for ((f, s) in src) if (f != "RealHand.kt") assertFalse(f, s.contains("RealHand.standIn") || s.contains("import com.anjy.atlas.RealHand.")); assertEquals(2, Regex("standIn").findAll(src.getValue("RealHand.kt")).count())
        assertTrue(src.getValue("AllowTap.kt").contains("RealHand.yes(it)") && src.getValue("AllowTap.kt").contains("RealHand.needs(v)")); assertTrue(src.getValue("OwnScreen.kt").contains("RealHand.needsUnguarded(it)"))
    }
}
