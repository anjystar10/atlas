package com.anjy.atlas

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** What Home puts first: the same rules, and the same cases, as the PC's (desktop/test/newlook.test.mjs). */
class HomeListTest {
    private val now = 1_800_000_000_000L; private val h = 3_600_000L
    private fun ask(id: String, what: String, at: Long = now, detail: String = "") = BotJob(id, "mail", "", at).apply { state = BotRules.AWAITING_APPROVAL; approval = Approval(what, "email_send", JSONObject().put("to", id), null, req = "r$id", detail = detail) }
    private fun done(id: String, goal: String, at: Long) = BotJob(id, goal, "", at).apply { state = BotRules.COMPLETED }
    private fun due(id: String, at: Long?, status: String = "planned") = HomeList.Due(id, id, at, status)
    private fun home(jobs: List<BotJob> = emptyList(), tasks: List<HomeList.Due> = emptyList()) = HomeList.items(jobs, tasks, setOf("planned"), now, { "Inbox bot" }, { "then" })

    @Test fun whatWaitsComesFirstAndIsNeverLeftOut() {
        val out = home((1..6).map { ask("j$it", "Send email $it", now - it) }, listOf(due("t", now + h)))
        assertEquals(6, out.size); assertTrue(out.all { it.kind == HomeList.Kind.APPROVAL }); assertEquals("who has waited longest first", "j6", out[0].id)
        val few = home(listOf(ask("a", "Send it"), done("d", "Compare laptops", now - h)), listOf(due("t", now + h)))
        assertEquals(listOf(HomeList.Kind.APPROVAL, HomeList.Kind.DUE, HomeList.Kind.DONE), few.map { it.kind })
        assertEquals("the rest fills up to four", 4, home(tasks = (1..9).map { due("t$it", now + it * h) }).size)
    }

    /** R20-R9: Home said "Nothing needs you." while the PC waited for an OK. */
    @Test fun aRequestOnThePcCountsAndComesFirst() {
        val pc = listOf(HomeList.Pc("t1", "Delete the old invoices?", now - 10)); fun list(jobs: List<BotJob>, tasks: List<HomeList.Due>) = HomeList.items(jobs, tasks, setOf("planned"), now, { "Inbox bot" }, { "then" }, pc = pc)
        assertEquals("One thing.", HomeList.countLine(list(emptyList(), emptyList()).size))
        val out = list(listOf(ask("a", "Send it", now - 5), done("d", "Compare", now - h)), listOf(due("t", now + h)))
        assertEquals(listOf(HomeList.Kind.PC, HomeList.Kind.APPROVAL, HomeList.Kind.DUE, HomeList.Kind.DONE), out.map { it.kind }); assertEquals("Delete the old invoices?", out[0].title); assertEquals("it is answered where all of it shows", null, out[0].token)
        // only one that is really waiting now
        val t = JSONObject().put("state", "awaiting_approval").put("askedAt", now - 60_000)
        assertTrue(LinkTasks.waitsNow(t, true, now)); assertFalse("that PC is offline", LinkTasks.waitsNow(t, false, now)); assertFalse("answered there", LinkTasks.waitsNow(JSONObject(t.toString()).put("state", "running"), true, now))
        assertFalse("too old", LinkTasks.waitsNow(JSONObject(t.toString()).put("askedAt", now - 30 * 24 * h), true, now))
        val m = JSONObject(); LinkTasks.asked(m, JSONObject().put("what", "Delete?").put("req", "r")); assertTrue(m.optLong("askedAt") > 0)
        assertTrue("the Mind turns gold too", MindData.partsFrom(MindData.Src(pcWaits = true))[MindData.BOTS].needs); assertFalse(MindData.partsFrom()[MindData.BOTS].needs)
        fun src(f: String) = java.io.File("src/main/java/com/anjy/atlas/$f").readText()
        assertTrue("and the bar's point", src("HomeUi.kt").contains("|| LinkTasks.waiting(a).isNotEmpty())")); assertTrue(src("Mind.kt").contains("pcWaits = try { LinkTasks.waiting(c)"))
    }

    /** R20-R11: a question a PC job asks waits for the user too, though it can only be answered there. */
    @Test fun aQuestionOnThePcWaitsToo() {
        val t = JSONObject().put("state", BotRules.AWAITING_ANSWER).put("title", "Book a table").put("approval", "an older request").put("askedAt", now - 60_000)
        assertTrue(LinkTasks.waitsNow(t, true, now)); assertFalse("offline", LinkTasks.waitsNow(t, false, now)); assertFalse("old", LinkTasks.waitsNow(JSONObject(t.toString()).put("askedAt", now - 30 * 24 * h), true, now))
        for (s in listOf("running", "sent", "denied")) assertFalse(s, LinkTasks.waitsNow(JSONObject(t.toString()).put("state", s), true, now))
        val (what, note) = LinkTasks.said(t); assertEquals("the job, never an older request", "Book a table", what); assertTrue(note, note.contains("only answer it there"))
        val row = HomeList.items(emptyList(), emptyList(), emptySet(), now, { "" }, { "" }, pc = listOf(HomeList.Pc("t", what, now, note))).single(); assertEquals(note, row.note); assertEquals(null, row.token)
        assertEquals("Delete?" to "Your PC is waiting for your OK", LinkTasks.said(JSONObject().put("state", BotRules.AWAITING_APPROVAL).put("approval", "Delete?")))
        assertTrue("the gold point goes on every page", java.io.File("src/main/java/com/anjy/atlas/MainActivity.kt").readText().contains("if (tab == HOME && !switching) refreshPage() else renderNav()"))
    }

    @Test fun allowCarriesTheRequestThatWasDrawn() {
        val j = ask("a", "x".repeat(300)); val it = home(listOf(j)).single()
        assertEquals(ApprovalId.token(j.approval!!), it.token); assertEquals("Inbox bot is waiting for your OK", it.note)
        assertEquals(HomeList.SHOWN, it.title.length); assertTrue("cut with a mark", it.title.endsWith("…"))
        assertNotEquals(it.token, home(listOf(ask("a", "Pay 500"))).single().token)
    }

    /** R16, R17: Home's Allow answers exactly the request its row showed, and a long one is shown whole first. */
    @Test fun aYesIsOnlyForWhatWasShown() {
        val a = ask("a", "Send the reply to Ada?").approval!!; val t = ApprovalId.token(a)
        assertEquals(HomeList.Yes.ALLOW, HomeList.yes(a, t))
        assertEquals("another request waits by now", HomeList.Yes.CHANGED, HomeList.yes(ask("a", "Pay 500 dollars").approval, t))
        a.args!!.put("to", "someone else"); assertEquals("changed since it was drawn", HomeList.Yes.CHANGED, HomeList.yes(a, t))
        assertEquals("nothing waits", HomeList.Yes.CHANGED, HomeList.yes(null, t)); assertEquals("nothing named", HomeList.Yes.CHANGED, HomeList.yes(ask("b", "x").approval, null))
        val answered = ask("c", "Send it").approval!!.apply { decision = "approved" }; assertEquals(HomeList.Yes.CHANGED, HomeList.yes(answered, ApprovalId.token(answered)))
        for (long in listOf(ask("d", "x".repeat(101)).approval!!, ask("e", "Send it", detail = "to: a stranger").approval!!)) assertEquals(HomeList.Yes.SHOW_WHOLE, HomeList.yes(long, ApprovalId.token(long)))
    }

    @Test fun lateTomorrowAndLater() {
        val tasks = listOf(due("later", now + 30 * h), due("soon", now + 2 * h), due("late", now - h), due("done", now, "done"), due("no time", null))
        val helper = ask("h", "no").apply { parent = "x" }
        val out = home(listOf(helper, done("old", "old", now - 20 * h)), tasks)
        assertEquals(listOf("late" to HomeList.Kind.LATE, "soon" to HomeList.Kind.DUE), out.map { it.id to it.kind })
    }

    @Test fun aQuestionAndACheckWaitToo() {
        val q = BotJob("q", "g", "", now - 2).apply { state = BotRules.AWAITING_ANSWER; question = "Which size?" }; val c = BotJob("c", "Book it", "", now - 1).apply { state = BotRules.NEEDS_REVIEW }
        val out = home(listOf(c, q)); assertEquals(listOf(HomeList.Kind.QUESTION to "Which size?", HomeList.Kind.CHECK to "Book it"), out.map { it.kind to it.title }); assertTrue(out.all { it.token == null })
        assertEquals("a question with no words", "It has a question", home(listOf(BotJob("e", "g", "", now).apply { state = BotRules.AWAITING_ANSWER })).single().title)
    }

    @Test fun theCountInWordsAndTheGreeting() {
        assertEquals("Nothing needs you.", HomeList.countLine(0)); assertEquals("Three things.", HomeList.countLine(3)); assertEquals("12 things.", HomeList.countLine(12))
        assertEquals(listOf("Still up", "Good morning", "Good afternoon", "Good evening"), listOf(4, 5, 12, 18).map { HomeList.greeting(it) })
    }

    @Test fun theListIsDrawnAgainOnlyWhenItSaysSomethingElse() {
        val j = ask("a", "Send it"); val work = BotJob("w", "Compare", "", now).apply { state = BotRules.RUNNING }; val d = HomeList.Drawn(); fun rows() = home(listOf(j, work))
        assertTrue(d.isNew(rows())); work.current = "Reading a page"; j.steps.add("x"); assertFalse("a tap on Allow would be lost", d.isNew(rows()))
        j.approval = ask("a", "Send it").approval!!.also { it.args!!.put("to", "someone else") }; assertTrue("the same words, but another request", d.isNew(rows()))
    }

    @Test fun aBotsRowSaysWhatItIsDoing() {
        val j = BotJob("j", "Compare six laptops", "", now).apply { state = BotRules.RUNNING; repeat(6) { plan.add(PlanItem("s$it", it < 4)) } }
        BotLines.of(j, "Finds things out", null).let { assertEquals("Compare six laptops", it.what); assertEquals("4 of 6 done", it.note); assertEquals(4f / 6, it.done!!, 0.001f) }
        assertEquals("Needs your OK", BotLines.of(ask("a", "Reply to Ada"), "r", null).what); assertEquals("Reply to Ada", BotLines.of(ask("a", "Reply to Ada"), "r", null).note)
        BotLines.of(null, "Finds things out", null).let { assertEquals("Finds things out", it.what); assertEquals(null, it.done) }
        assertEquals("Three bots at work", BotLines.title(3, 0)); assertEquals("One bot needs you", BotLines.title(3, 1)); assertEquals("Your team is ready", BotLines.title(0, 0))
    }
}
