package com.anjy.atlas

import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** R17: a yes only ever approves the request it was given for, on the phone as on the PC (desktop/test/approvals.test.mjs). */
class ApprovalIdTest {
    private val fx: JSONObject by lazy {
        var dir: File? = File("").absoluteFile
        while (dir != null && !File(dir, "tools/link-fixtures.json").exists()) dir = dir.parentFile
        JSONObject(File(dir!!, "tools/link-fixtures.json").readText()).getJSONObject("approvals")
    }
    private fun each(key: String, f: (JSONObject) -> Unit) { val a = fx.getJSONArray(key); assertTrue(key, a.length() > 0); for (i in 0 until a.length()) f(a.getJSONObject(i)) }
    private fun strs(a: JSONArray) = List(a.length()) { a.getString(it) }
    private fun JSONObject.orNull(k: String) = if (isNull(k)) null else getString(k)
    private fun items(a: JSONArray) = List(a.length()) { a.getJSONObject(it).let { o -> ApprovalId.Item(o.getString("token"), o.getString("ref"), o.getString("what"), o.getString("detail")) } }

    @Test fun everyAnswerIsWhatThePcSays() {
        each("sha256") { assertEquals(it.getString("hex"), ApprovalId.sha256(it.getString("text"))) }
        each("fingerprints") { assertEquals(it.getString("fp"), ApprovalId.fingerprint(it.getString("what"), it.getString("detail"), it.getString("action"))) }
        each("details") { assertEquals(it.getString("detail"), ApprovalId.detailOf(it.orNull("tool"), it.getJSONObject("args"), it.getString("what"), it.getString("extra"))) }
        each("fits") { assertEquals(it.getBoolean("fits"), ApprovalId.fits("x".repeat(it.getInt("what")), "y".repeat(it.getInt("detail")))) }
        each("answers") { c -> val w = c.optJSONObject("waiting"); assertEquals(c.toString(), c.getString("out").uppercase(), ApprovalId.judge(w?.getString("req"), w?.getString("fp"), c.getJSONObject("m")).name) }
        each("closing") { c -> val (text, told) = ApprovalId.closing(c.getString("reply"), items(c.getJSONArray("items")), c.orNull("must"))
            assertEquals(c.getJSONObject("out").getString("text"), text); assertEquals(strs(c.getJSONObject("out").getJSONArray("told")), told) }
        each("answered") { assertEquals(it.orNull("out"), ApprovalId.answered(strs(it.getJSONArray("told")), strs(it.getJSONArray("waiting")))) }
        each("words") { assertEquals(it.toString(), it.getBoolean("level") to it.getBoolean("budget"), it.getString("text").let { t -> ApprovalId.aboutLevel(t) to ApprovalId.aboutBudget(t) }) }
    }

    @Test fun oneRequestIsNeverFoundInsideAnother() {
        assertFalse(ApprovalId.saysWhole("Shall I pay 500 dollars?", "Pay 50")); assertTrue(ApprovalId.saysWhole("Next:\n- Pay 50?", "Pay 50"))
        assertTrue(ApprovalId.closing("Pay 500 dollars", listOf(ApprovalId.Item("x", "chat1", "Pay 50", "")), null).second.isEmpty())
    }

    /** R16-R13: what a message can answer is settled when it's said, or by the one request a button showed. */
    /** ONE-S2, V127-R4: all of what is sent is in the request, or a yes doesn't count. The PC's approvals and typed tests. */
    @Test fun aRequestShowsEverythingThatIsSent() {
        fun one(detail: String, ref: String = "chat1") = ApprovalId.closing("OK?", listOf(ApprovalId.Item("x", ref, "Send it", detail)), "x")
        val letter = (1..400).joinToString("\n") { "line $it" }; assertTrue(one(letter).first.endsWith("line 400")); assertEquals(listOf("x"), one(letter).second)
        for (d in listOf("z".repeat(20_001), "a\n…(3 more characters)", BrowserRules.LOST)) { assertTrue(one(d).second.isEmpty()); assertTrue(one(d).first.contains("a yes here doesn't count")) }
        val text = "word ".repeat(200) + "end"
        for (a in listOf("send_sms" to JSONObject().put("to", "+2348012345678").put("text", text), "reply_message" to JSONObject().put("id", "gone").put("text", text))) assertTrue(a.first, Messages.detail(a.first, a.second, Messages.approval(a.first, a.second)!!).endsWith(text))
        assertEquals("a short one is whole in its sentence", "", JSONObject().put("to", "+234").put("text", "hi").let { Messages.detail("send_sms", it, Messages.approval("send_sms", it)!!) })
        // what Atlas typed on a site (S6 to S8): in full, by field; the PC's typed.test.mjs
        fun f(k: String, l: String, secret: Boolean = false) = BrowserRules.Field(k, l, secret)
        val t = BrowserRules.Typed(); val long = "4111 1111 1111 1111 $text"
        t.put("a.example", f("1", "Message"), "first"); t.put("a.example", f("2", "Code", true), "4321"); t.put("b.example", f("3", "Search"), "shoes"); t.put("a.example", f("1", "Message"), long)
        val rest = "Anything else already on this page isn't shown here. If you're not sure, say no and do it yourself."
        assertEquals("Page: a.example/x\nCode: (hidden: this is a field for a password, a card or a code)\nMessage: $long\n$rest", t.sent("a.example", BrowserRules.page("https://a.example/x?y=1"), "", null, false))
        t.sent("a.example", "p", "https://a.example/z", f("1", "Message") to "now", true).let { assertTrue(it, it.contains("Link: https://a.example/z\n") && it.contains("payment page") && it.contains("- Message") && !it.contains("now") && !it.contains("4321")) }
        repeat(61) { t.put("a.example", f("f$it", "F"), "x") }; assertTrue(t.sent("a.example", "p", "", null, false).endsWith(BrowserRules.LOST))
        assertTrue("used by the messages", src("Messages.kt").contains("ChatAsk.add(need, detail(c.name, c.args, need))")); assertTrue("never left out", src("Aware.kt").contains("fun add(what: String, detail: String, run:"))
    }
    @Test fun aLateOrTappedYesAnswersOnlyWhatItWasGivenFor() {
        assertEquals(listOf("shown"), Situation.heard("Yes, allow it.", can = listOf("shown")))
        assertEquals("said while Atlas worked, sent once it had finished", emptyList<String>(), Situation.heard("yes", spoken = true, can = emptyList()))
        val c = src("Conversation.kt"); assertTrue(c.contains("live.add(Said(t, can, Situation.heardTrust, !typed || byHand, m))")); assertTrue(c.contains("Situation.heard(text.trim(), spoken, can, trust, ")); assertTrue(c.contains("can = late.map { it.can }.reduce"))
        assertTrue(src("AvatarService.kt").contains("spoken = talking, can = listOfNotNull(panelShows))")); assertTrue(src("Hear.kt").contains("Situation.listening()"))
    }

    private fun ask(req: String, what: String, args: JSONObject? = null, tool: String? = null) = Approval(what, tool, args, null, req = req, detail = ApprovalId.detailOf(tool, args, what))
    /** The laptop's side: it stores and shows the message, and its user answers that. */
    private fun laptopSays(allow: Boolean, a: Approval): JSONObject { val t = JSONObject(); LinkTasks.asked(t, ApprovalId.message("t1", a)); return ApprovalId.reply("t1", allow, t) }

    /** This phone does the job; the yes to Bob comes twice, the second after the bot has gone on to the payment. */
    @Test fun bobThenThePaymentWithThePhoneAsReceiver() {
        val bob = ask("r1", "Email Bob"); val pay = ask("r2", "Pay 500 dollars", JSONObject().put("amount", 500).put("to", "Shop"), "pay")
        val yes = laptopSays(true, bob)
        assertEquals(ApprovalId.Say.APPROVE, ApprovalId.judge(bob, yes))
        assertEquals("the late yes", ApprovalId.Say.CHANGED, ApprovalId.judge(pay, yes))
        assertEquals(ApprovalId.Say.APPROVE, ApprovalId.judge(pay, laptopSays(true, pay)))
        assertEquals("used up", ApprovalId.Say.NONE, ApprovalId.judge(bob.apply { decision = "approved" }, yes)); assertEquals(ApprovalId.Say.NONE, ApprovalId.judge(null, yes))
        // the number alone, or what was shown alone, isn't enough; an older laptop's yes names nothing; a no always counts
        assertEquals(ApprovalId.Say.CHANGED, ApprovalId.judge(ask("r2", "Pay 900 dollars"), laptopSays(true, pay)))
        assertEquals(ApprovalId.Say.CHANGED, ApprovalId.judge(ask("r3", pay.what, pay.args, "pay"), laptopSays(true, pay)))
        assertEquals(ApprovalId.Say.UNNAMED, ApprovalId.judge(pay, JSONObject().put("tid", "t1").put("allow", true)))
        assertEquals(ApprovalId.Say.DENY, ApprovalId.judge(pay, JSONObject().put("tid", "t1").put("allow", false))); assertEquals(ApprovalId.Say.DENY, ApprovalId.judge(pay, laptopSays(false, bob)))
    }

    @Test fun anOlderLaptopsRequestCantBeAllowedFromHere() {
        val t = JSONObject(); LinkTasks.asked(t, JSONObject().put("tid", "t").put("what", "Pay").put("from", "pc"))
        assertNull(LinkTasks.token(t)); assertFalse(ApprovalId.reply("t", true, t).has("req"))
        LinkTasks.asked(t, ApprovalId.message("t", ask("r9", "Pay"))); assertEquals(ApprovalId.token(ask("r9", "Pay")), LinkTasks.token(t))
    }

    @Test fun theArgumentsShownAreTheOnesThatRun_andSavingKeepsTheNumber() {
        val args = JSONObject().put("to", "+234801").put("text", "hi").put("n", 2).put("x", 1.5).put("list", JSONArray().put("a").put(3))
        val a = ask("r1", "Text +234801: “hi”", args, "send_sms"); val t = ApprovalId.token(a)
        val j = BotJob("j", "g", "", 1).apply { state = BotRules.AWAITING_APPROVAL; approval = a.apply { ok = t } }
        val back = BotJob.from(JSONObject(j.json().toString())).approval!!
        assertEquals(t, ApprovalId.token(back)); assertEquals(t, back.ok); assertEquals(a.detail, back.detail)
        args.put("to", "+234999"); assertNotEquals("changed in between", t, ApprovalId.token(a))
        // saved by 0.12.2, without a number: it gets one, so it can still be answered (R16-R11)
        val old = j.json().apply { getJSONObject("approval").apply { remove("req"); remove("detail"); remove("ok") } }
        val o = BotJob.from(JSONObject(old.toString())).approval!!; assertTrue(o.req.isNotEmpty()); assertNull(o.ok)
        assertEquals("the same each time it's read", o.req, BotJob.from(JSONObject(old.toString())).approval!!.req)
        assertTrue("and its detail is worked out when the jobs are loaded", src("Bots.kt").contains("it.detail.isEmpty() }?.let { it.detail = detailFor(it) }"))
    }

    private fun src(f: String) = File("src/main/java/com/anjy/atlas/$f").readText()

    @Test fun everyPlaceThatCanSayYesPassesOnWhatItShowed() {
        for (f in File("src/main/java").walk().filter { it.extension == "kt" && it.name != "Bots.kt" }) {
            val s = f.readText()
            for (m in Regex("Bots\\.approve\\([^\\n]*").findAll(s)) if (!m.value.contains(", false)")) assertTrue("${f.name}: ${m.value}", m.value.contains("shown = "))
            assertFalse(f.name, s.contains("Bots.approveAll()"))
        }
        // Home and the talking screen: one way to say yes, with the row's own token, and Bots checks it again
        val home = src("HomeUi.kt")
        assertEquals("one place on Home approves", 1, Regex("Bots\\.approve\\([^)]*true").findAll(home).count()); assertTrue(home.contains("Bots.approve(job, true, shown = token)"))
        assertTrue(home.contains("when (HomeList.yes(a, token))")); assertTrue(home.contains("AllowTap.guard(pill(\"Allow\", gold = true) {}, { token }) { allowShown(job, token) }"))
        assertTrue("shown whole first", Regex("SHOW_WHOLE -> sheet\\(null, \"Allow This\\?\", null, content = text\\(a!!\\.what \\+ if \\(a\\.detail\\.isEmpty\\(\\)\\) \"\" else \"\\\\n\\\\n\" \\+ a\\.detail").containsMatchIn(home))
        assertTrue(home.contains("approvalKeys(it.id, it.token)")); assertTrue(src("TalkUi.kt").contains("a.approvalKeys(it.id, it.token)")); assertFalse(src("TalkUi.kt").contains("Bots.approve("))
        // a button's intent is its own, so a newer request can't change what an old notification answers
        assertTrue(src("Notices.kt").contains("Intent(i).setIdentifier(key)")); for (f in listOf("Bots.kt", "LinkTasks.kt", "Autonomy.kt")) assertTrue(f, src(f).contains("Notices.button("))   // (NoticesTest: with which key)
        assertTrue(src("Bots.kt").contains("if (yes && (shown == null || shown != ApprovalId.token(a))) return false")); assertTrue(src("Bots.kt").contains("if (!stillShown(j, a))"))
        assertTrue(src("LinkTasks.kt").contains("when (ApprovalId.judge(a, m))")); assertTrue(src("Conversation.kt").contains("Situation.finishReply("))
        // R16-R9: every pop-up dialog is shut to the AI's touches too
        for (f in File("src/main/java").walk().filter { it.extension == "kt" }) for (m in Regex("AlertDialog\\.Builder\\(").findAll(f.readText()))
            assertTrue("${f.name}: a dialog not shown through OwnScreen.show", f.readText().substring(maxOf(0, m.range.first - 40), m.range.first).let { "OwnScreen.show(" in it || "val d = " in it })
    }

    /** R34-R2: an answer still being written is on the screen, but only a finished one can be answered. */
    @Test fun aYesToAHalfWrittenAnswerApprovesNothing() {
        Situation.told = listOf("bob")
        assertEquals("his next message may still answer it", listOf("bob"), Situation.heard("How does my week look?", trust = HearSure.Trust.TYPED))
        assertEquals("typed while the new answer is being written, or after Stop", emptyList<String>(), Situation.heard("yes", trust = HearSure.Trust.TYPED))
        Situation.told = listOf("bob"); Situation.heard("How does my week look?", spoken = true, trust = HearSure.Trust.SURE)
        Situation.listening(); assertEquals("said", emptyList<String>(), Situation.heard("yes", spoken = true, trust = HearSure.Trust.SURE))
        // the microphone opened before he typed something else: what was asked by then still counts for what he says into it
        Situation.told = listOf("bob"); Situation.listening(); assertEquals(listOf("bob"), Situation.heard("yes", spoken = true, trust = HearSure.Trust.SURE)); assertEquals(emptyList<String>(), Situation.told)
    }
}
