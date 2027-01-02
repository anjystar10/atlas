package com.anjy.atlas

import android.content.Context
import android.content.ContextWrapper
import com.anjy.atlas.rust.BotHost
import com.anjy.atlas.rust.BotRuntime
import com.anjy.atlas.rust.botApprovalToken
import kotlinx.coroutines.delay
import kotlinx.coroutines.runBlocking
import org.json.JSONArray
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import java.io.File
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.atomic.AtomicLong

/** The bots runtime in Rust through UniFFI, with this test as the app: callbacks both ways, and one journal both runtimes read. */
class RustBotsTest {
    private lateinit var dir: File
    @Before fun folder() { dir = File.createTempFile("atlas-bots", "").also { it.delete(); it.mkdirs() } }
    @After fun clean() { dir.deleteRecursively() }

    /** [next]: the model's turn, from the brief. */
    private class App(val next: (String) -> JSONArray) : BotHost {
        val ran = CopyOnWriteArrayList<String>(); val posts = CopyOnWriteArrayList<String>(); val alerts = CopyOnWriteArrayList<String>()
        val briefs = java.util.concurrent.ConcurrentHashMap<ULong, String>()
        val ids = AtomicLong()
        @Volatile var policy = "{}"
        /** The user makes Atlas careful at the very moment a permission is being stored. */
        @Volatile var meddle = false
        @Volatile var look = "{}"
        override fun provider(): String? = """{"id":"gemini","name":"Gemini"}"""
        override fun openSession(provider: String, brief: String, tools: String): ULong? = ids.incrementAndGet().toULong().also { briefs[it] = brief }
        override suspend fun sessionCall(session: ULong, system: String): String {
            delay(2)
            val brief = briefs[session]!!
            val calls = if (brief.startsWith("You are checking")) JSONArray().put(JSONObject().put("name", "verdict").put("args", JSONObject().put("ok", true))) else next(brief)
            return JSONObject().put("ok", JSONObject().put("text", "").put("calls", calls)).toString()
        }
        override fun sessionResults(session: ULong, results: String) {}
        override fun sessionClose(session: ULong) { briefs.remove(session) }
        override fun systemPrompt(job: String) = "sys"
        override fun tools() = """[{"name":"web_search"},{"name":"forget"}]"""
        override suspend fun runTool(call: String, approved: Boolean, approvedWhat: String?, job: String): String {
            ran.add("${JSONObject(call).getString("name")}:$approved"); return """{"out":"done","step":"Did it"}"""
        }
        override fun labelFor(call: String): String? = null
        override suspend fun look(job: String, call: String) = look
        override suspend fun approvalExtra(job: String, call: String) = ""
        override suspend fun labelNow(job: String, call: String): String? = null
        override fun notify(title: String, body: String, job: String, alert: String) { alerts.add("$alert:$title") }
        override fun cancelAlert(job: String) {}
        override fun post(markdown: String) { posts.add(markdown) }
        override suspend fun countdown(what: String): Boolean? = null
        override fun batch(pending: String) {}
        override fun offerAlways(kind: String, count: Long) {}
        override fun onFinal(job: String) {}
        override fun reportFooter(job: String) = ""
        override fun voiceMemo(job: String) {}
        override fun slots() = 2u
        override fun deviceId() = "phone-1"
        override fun newId() = "m" + ids.incrementAndGet()
        @Volatile var bots: String? = "[]"
        /** The app's own answer, instead of [bots]. */
        var ask: (() -> String?)? = null
        override fun bots(): String? = ask?.let { it() } ?: if (ask != null) null else bots
        override fun skills() = "[]"
        override fun skillText(skill: String) = ""
        override fun specialistNote(botId: String, text: String, forget: Boolean) = ""
        override fun legacyAllows(bot: String, tool: String) = true
        override fun policy(): String? = policy
        override fun swapPolicy(old: String, new: String): Boolean { if (meddle) { meddle = false; policy = """{"level":"careful"}""" }; return (policy == old).also { if (it) policy = new } }
        override fun approvalCounts() = "{}"
        override fun swapApprovalCounts(old: String, new: String) = true
        override fun noteDone(what: String, kind: String) {}
        override fun draftRecipients(draftId: String): String? = null
        override fun onEvent(event: String) {}
        override suspend fun mailList(folder: String) = "[]"
        override suspend fun quote(symbol: String, account: String) = ""
        override suspend fun claim(key: String): Boolean? = null
    }

    private fun turn(name: String, args: JSONObject = JSONObject()) = JSONArray().put(JSONObject().put("name", name).put("args", args))
    private fun until(rt: BotRuntime, id: String, state: String): BotJob = runBlocking {
        var j: BotJob? = null
        for (i in 0 until 500) { j = RustBots.jobs(rt.jobs()).firstOrNull { it.id == id }; if (j?.state == state) break; delay(10) }
        assertEquals("steps: ${j?.steps}, error: ${j?.error}", state, j?.state); j!!
    }

    @Test fun aMissionAsksRunsOnlyOnceApprovedAndLeavesAJournalKotlinReads() {
        val app = App { b -> if (b.contains("Approved and done")) turn("finish", JSONObject().put("report", "Forgot it.")) else turn("forget", JSONObject().put("text", "x")) }
        val rt = BotRuntime(app, dir.path, "com.anjy.atlas")
        runBlocking { rt.init() }
        val id = BotJob.from(JSONObject(rt.deploy("Forget that", "", "{}"))).id
        val a = until(rt, id, BotRules.AWAITING_APPROVAL).approval!!
        assertEquals("Delete a saved memory", a.what); assertEquals(emptyList<String>(), app.ran.toList())
        val shown = botApprovalToken(BotJob.approvalJson(a).toString())!!
        assertEquals("both runtimes name the same request the same way", ApprovalId.token(a), shown)
        assertEquals("read again, it's still the same request", ApprovalId.token(a), ApprovalId.token(until(rt, id, BotRules.AWAITING_APPROVAL).approval!!))
        assertFalse(rt.approve(id, "other." + ApprovalId.print(a), true, false, null))   // an answer to some other ask
        assertFalse(rt.approve(id, null, true, false, null))                             // a yes that doesn't say to what
        assertTrue(rt.approveAll(emptyList()).isEmpty())
        runBlocking { delay(50) }
        assertEquals(emptyList<String>(), app.ran.toList())
        assertTrue(rt.approve(id, shown, true, false, null))
        assertFalse("once", rt.approve(id, shown, true, false, null))
        val done = until(rt, id, BotRules.COMPLETED)
        assertEquals(listOf("forget:true"), app.ran.toList())
        assertEquals("passed", done.verifyStatus); assertEquals("phone-1", done.device); assertNull(done.bot)
        assertTrue(app.posts.single().startsWith("**Atlas Bot finished:** Forget that"))
        assertTrue("approval:Atlas Bot needs your OK" in app.alerts)
        runBlocking { for (i in 0 until 200) { if (File(dir, "bots.json").readText().contains("\"completed\"")) break; delay(10) } }
        val saved = BotJob.parseList(File(dir, "bots.json").readText()).single()
        assertEquals(done.report, saved.report); assertEquals(BotRules.COMPLETED, saved.state)
    }

    @Test fun aSmallNumberIsTheSameRequestToRustHoweverKotlinWritesIt() {
        val fromRust = """{"what":"BUY 0.0005 BTC","tool":"trade_order","args":{"qty":0.0005,"price":12345678.5},"req":"r1","detail":""}"""
        val copy = BotJob.approvalOf(JSONObject(fromRust))
        assertEquals(botApprovalToken(fromRust), botApprovalToken(BotJob.approvalJson(copy).toString()))
        copy.args!!.put("qty", 0.0006)
        assertFalse(botApprovalToken(fromRust) == botApprovalToken(BotJob.approvalJson(copy).toString()))
        assertNull(botApprovalToken("garbage"))
    }

    @Test fun theUsersOwnPolicyChangeIsNeverLost() {
        val app = App { b -> if (b.contains("Approved and done")) turn("finish", JSONObject().put("report", "ok")) else turn("forget") }
        val rt = BotRuntime(app, dir.path, "com.anjy.atlas")
        runBlocking { rt.init() }
        val id = BotJob.from(JSONObject(rt.deploy("Forget", "", "{}"))).id
        val a = until(rt, id, BotRules.AWAITING_APPROVAL).approval!!
        app.meddle = true
        rt.approve(id, botApprovalToken(BotJob.approvalJson(a).toString()), true, true, null)
        until(rt, id, BotRules.COMPLETED)
        val p = JSONObject(app.policy)
        assertEquals("careful", p.getString("level")); assertEquals("forget_memory", p.getJSONArray("grants").getJSONObject(0).getString("kind"))
    }

    @Test fun aJournalKotlinWroteIsPickedUpAndAHalfDoneActionWaitsForACheck() {
        val half = BotJob("half", "Send it", "", 1).also { it.state = BotRules.RUNNING; it.pending = "Tapping" }
        val between = BotJob("between", "Look", "", 2).also { it.state = BotRules.RUNNING }
        File(dir, "bots.json").writeText(BotJob.listJson(listOf(half, between)))
        val app = App { turn("finish", JSONObject().put("report", "ok")) }
        val rt = BotRuntime(app, dir.path, "com.anjy.atlas")
        assertEquals("the lists are full before any work starts", 2, RustBots.jobs(rt.jobs()).size)
        runBlocking { rt.init() }
        until(rt, "between", BotRules.COMPLETED)
        until(rt, "half", BotRules.NEEDS_REVIEW)
        assertTrue("plain:Needs a check" in app.alerts); assertTrue(app.ran.isEmpty())
    }

    @Test fun noAnswerAboutTheBotsMeansNothingRuns() {
        for (none in listOf(null, "garbage")) {
            val app = App { turn("web_search") }
            app.bots = none
            val rt = BotRuntime(app, File(dir, "n$none").path, "com.anjy.atlas")
            runBlocking { rt.init() }
            val id = BotJob.from(JSONObject(rt.deploy("Look", "", "{}"))).id
            assertEquals("Atlas couldn't read your bots.", until(rt, id, BotRules.WAITING_RETRY).error)
            assertTrue(app.briefs.isEmpty()); assertTrue(app.ran.isEmpty())
        }
    }

    /**
     * 014-R3: the phone's real answer while botx.json can't be read is "I can't say", never "there are none": his bots' jobs
     * wait for the file, and wait too when his bot isn't in the file that comes back.
     */
    @Test fun whileTheBotsFileIsHeldHisBotsJobsWait() {
        val ctx = object : ContextWrapper(null) {
            override fun getFilesDir(): File = dir
            override fun getApplicationContext(): Context = this
        }
        fun set(name: String, v: Any?) = BotExtras::class.java.getDeclaredField(name).apply { isAccessible = true }.set(null, v)
        fun take() = BotExtras::class.java.getDeclaredMethod("take").apply { isAccessible = true }.invoke(BotExtras)
        fun reset() { for (l in listOf(BotExtras.skills, BotExtras.routines, BotExtras.specialists)) l.clear(); set("app", ctx); set("closed", false); set("seeded", false); set("loaded", true) }
        val phone = Class.forName("com.anjy.atlas.RustBots\$Phone").declaredConstructors.first { it.parameterCount == 1 }.apply { isAccessible = true }.newInstance(ctx) as BotHost
        val f = File(dir, "botx.json")
        val scout = """{"id":"s1","name":"Scout","v":2,"access":{"web":"write"},"budget":{"minutesPerDay":60,"callsPerDay":50,"moneyPerDay":0}}"""
        f.writeText("""{"skills":[],"routines":[],"specialists":[$scout],"policy":{},"seeded":true}""")
        assertTrue(f.setReadable(false)); assertFalse("this test needs a file it can't read (is it running as root?)", f.canRead())
        try {
            reset(); take()
            assertTrue(BotExtras.isClosed()); assertNull("not \"none\"", phone.bots())
            val app = App { b -> if (b.contains("Did it")) turn("finish", JSONObject().put("report", "ok")) else turn("web_search", JSONObject().put("query", "x")) }
            app.ask = { phone.bots() }
            val rt = BotRuntime(app, File(dir, "held").path, "com.anjy.atlas")
            runBlocking { rt.init() }
            val id = BotJob.from(JSONObject(rt.deploy("Look", "", """{"bot":"s1"}"""))).id
            until(rt, id, BotRules.WAITING_RETRY); assertTrue(app.ran.isEmpty())
            f.setReadable(true); take()
            assertEquals("s1", JSONArray(phone.bots()).getJSONObject(0).getString("id"))
            // after damage his bot isn't in the list any more: its job waits as well
            f.writeText("{"); reset(); take()
            assertFalse(JSONArray(phone.bots()).toString().contains("\"s1\""))
            val later = BotJob.from(JSONObject(rt.deploy("Look again", "", """{"bot":"s1"}"""))).id
            until(rt, later, BotRules.WAITING_RETRY); assertTrue(app.ran.isEmpty())
        } finally { f.setReadable(true); f.delete(); reset(); set("loaded", false) }
    }

    @Test fun anActionTheAppCouldntCheckIsNotDone() {
        val n = AtomicLong()
        val app = App { if (n.incrementAndGet() == 1L) turn("web_search", JSONObject().put("query", "x")) else turn("finish", JSONObject().put("report", "ok")) }
        app.look = ""
        val rt = BotRuntime(app, dir.path, "com.anjy.atlas")
        runBlocking { rt.init() }
        val id = BotJob.from(JSONObject(rt.deploy("Look", "", "{}"))).id
        until(rt, id, BotRules.COMPLETED)
        assertTrue(app.ran.isEmpty())
    }
}
