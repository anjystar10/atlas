package com.anjy.atlas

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

/** Whose yes it is, and to what: the cases the PC and Rust are held to as well (tools/yes-fixtures.json); and that without Rust nothing is a yes. */
class YesRulesTest {
    private val fx by lazy {
        var dir: File? = File(System.getProperty("user.dir") ?: ".").absoluteFile
        while (dir != null && !File(dir, "tools/yes-fixtures.json").exists()) dir = dir.parentFile
        JSONObject(File(dir!!, "tools/yes-fixtures.json").readText())
    }
    private fun <T> JSONArray.all(f: (JSONObject) -> T) = List(length()) { f(getJSONObject(it)) }
    private fun JSONObject.list(k: String) = RustCore.strings(optJSONArray(k))
    private fun JSONObject.orNull(k: String): JSONObject? = optJSONObject(k)
    private fun trust(o: JSONObject) = HearSure.Trust.valueOf(o.getString("trust").uppercase())
    private fun put(o: JSONObject) = YesRules.Put(o.list("can"), o.optBoolean("missed"))

    @Before fun on() { RustCore.forceKotlin = false; RustCore.fallbacks.set(0) }
    @After fun off() { RustCore.forceKotlin = false; Situation.told = emptyList(); Situation.heard("") }

    @Test fun theSharedCases() {
        var n = 0
        fx.getJSONArray("cases").all { c ->
            val a = c.getJSONObject("args"); val why = c.getString("name"); val out = c.opt("out")
            if (why.startsWith("nobody")) return@all   // (a fact that is missing: here the types don't let it)
            when (c.getString("rule")) {
                "yes.judge" -> YesRules.judge(a.getString("text"), a.getBoolean("hand"), trust(a)).let { j -> val o = out as JSONObject
                    assertEquals(why, o.getBoolean("yes"), j.yes); assertEquals(why, o.getBoolean("always"), j.always); assertEquals(why, o.getString("why"), j.why); assertEquals(why, if (o.isNull("no")) null else o.getString("no"), j.no?.name?.lowercase()) }
                "yes.put" -> YesRules.put(a.list("told"), a.getBoolean("newest"), a.getBoolean("reached")).let { p -> assertEquals(why, (out as JSONObject).list("can"), p.can); assertEquals(why, out.getBoolean("missed"), p.missed) }
                "yes.heard" -> YesRules.heard(if (a.isNull("only")) null else a.list("only"), a.getBoolean("spoken"), a.orNull("listened")?.let { put(it) }, put(a.getJSONObject("now"))).let { p -> assertEquals(why, (out as JSONObject).list("can"), p.can); assertEquals(why, out.getBoolean("missed"), p.missed) }
                "yes.answers" -> assertEquals(why, if (c.isNull("out")) null else out, YesRules.answers(a.list("can"), a.list("waiting")))
                "yes.join" -> { val parts = a.getJSONArray("parts"); if (parts.all { it.has("hand") && it.has("trust") }.any { !it }) return@all
                    YesRules.join(parts.all { YesRules.Added(it.getBoolean("hand"), trust(it), it.list("can")) }).let { j -> val o = out as JSONObject; assertEquals(why, o.getBoolean("hand"), j.hand); assertEquals(why, trust(o), j.trust); assertEquals(why, o.list("can"), j.can) } }
                "yes.mayPassOn" -> assertEquals(why, out, YesRules.mayPassOn(a.getString("answer"), a.getString("text"), trust(a), a.getBoolean("hand"), a.getBoolean("others")))
                "yes.sure" -> assertEquals(why, out, YesRules.sure(trust(a)))
                "yes.saysAll" -> assertEquals(why, out, Plain.saysAll(a.getString("text")))
                "yes.reached" -> assertEquals(why, out, YesRules.reached(a.optBoolean("seen"), a.optBoolean("saidAll"), a.getString("text")))
                else -> throw AssertionError("a rule nobody asks here: $c")
            }
            n++
        }
        assertTrue("$n", n > 35)
        fx.getJSONArray("views").all { v -> val s = YesRules.Seen()
            v.getJSONArray("steps").all { x -> val span = x.optJSONArray("span")
                // (the phone asks only by height; a message drawn narrower there is higher too)
                assertEquals("${v.getString("name")} $x", x.getBoolean("all"), s.add(x.optString("id"), x.getInt("h"), v.getDouble("from").toFloat(), span?.getInt(0) ?: 0, span?.getInt(1) ?: -10)) } }
        assertEquals("every answer came from Rust", 0, RustCore.fallbacks.get())
    }

    /** There is no second copy to fall back on: Atlas asks again, or he taps Allow. */
    @Test fun withoutRustNothingIsAYes() {
        RustCore.forceKotlin = true
        val typed = HearSure.Trust.TYPED; val j = YesRules.judge("yes", true, typed)
        assertFalse(j.yes); assertEquals(YesRules.No.OFF, j.no); assertTrue(j.why.contains("tap Allow"))
        assertTrue(YesRules.put(listOf("a"), true, true).can.isEmpty()); assertTrue(YesRules.heard(listOf("a"), false, null, YesRules.Put(listOf("a"), false)).can.isEmpty())
        assertNull(YesRules.answers(listOf("a"), listOf("a"))); assertFalse(YesRules.join(listOf(YesRules.Added(true, typed, listOf("a")))).hand)
        assertFalse(YesRules.mayPassOn("fifty", "fifty", typed, true, false)); assertFalse(YesRules.saysAll("hi")); assertFalse(YesRules.sure(typed)); assertFalse(YesRules.reached(true, true, "hi")); assertFalse(YesRules.Seen().add("m", 100, 0f, 0, 100))
        // the reply still comes and asks nothing; it says in the app's words why no yes counts, and shows what waits (ONE-S3)
        val end = ApprovalId.closing("Shall I? [chat1]", listOf(ApprovalId.Item("t", "chat1", "Email Bob", "Dear Bob")), null)
        assertEquals("Shall I?\n\nEmail Bob\nDear Bob\n\n" + YesRules.OFF, end.text); assertTrue(end.told.isEmpty()); assertNull(end.asks); assertEquals("Dear Bob", end.shown.single().detail); assertEquals("Hi.", ApprovalId.closing("Hi.", emptyList(), null).text)
        assertTrue(YesRules.missing()); assertTrue(YesRules.OFF.contains("Close Atlas and open it again")); assertTrue(Situation.notPassedOn().contains(YesRules.OFF)); assertFalse(Situation.notPassedOn().contains("speech engine"))
        Situation.told = listOf("gym"); assertTrue(Situation.heard("yes", trust = typed).isEmpty()); assertFalse(Situation.consent().yes); assertFalse(Situation.wantsLevel())
    }

    /** What Atlas did without asking is listed as done once it is, and only if it worked: in the chat and in a bot's job. */
    @Test fun aFailedActionIsNotListedAsDone() {
        fx.getJSONArray("listed").all { c -> if (!c.isNull("result")) assertEquals(c.toString(), if (c.isNull("out")) null else c.getString("out"), AutonomyRules.listed(c.getString("what"), c.getString("result"), if (c.isNull("step")) null else c.getString("step"))) }
        fun src(f: String) = File("src/main/java/com/anjy/atlas/$f").readText()
        assertTrue("every tool the chat runs is listened to", src("Conversation.kt").contains("Autonomy.noting(ctx) { Tools.run(ctx, c) }")); assertEquals(1, Regex("\\bTools\\.run\\(").findAll(src("Conversation.kt")).count())
        val a = src("Autonomy.kt"); assertEquals("noted in one place, after the result", 1, Regex("(?<!fun )noteDone\\(").findAll(a).count()); assertTrue(a.contains("AutonomyRules.listed(what, r.out, r.step)?.let { noteDone(ctx, it, kind) }"))
        assertEquals(3, Regex("; noteDone\\(a, out").findAll(src("Bots.kt")).count()); assertEquals(1, Regex("Autonomy\\.noteDone\\(").findAll(src("Bots.kt")).count())
    }

    /** V127-R4: a yes covers only what was shown, so all of it is shown; a long email has no card to look at. */
    @Test fun aLongRequestIsShownWholeOrAYesToItDoesNotCount() {
        fun ask(detail: String, ref: String = "chat1") = ApprovalId.closing("Shall I?", listOf(ApprovalId.Item("t", ref, "Send the email “Rent” to Ada", detail)), "t")
        val mail = (1..400).joinToString("\n") { "Line $it of the letter." }; val (text, told) = ask(mail).let { it.text to it.told }
        assertTrue(text.contains("Line 400 of the letter.")); assertFalse(text.contains("on its card")); assertEquals(listOf("t"), told)
        for ((d, r) in listOf("x".repeat(20_001) to "chat1", "text: hi\n…(50 more characters)" to "bot:1")) { val (t, none) = ask(d, r).let { it.text to it.told }; assertTrue(none.isEmpty()); assertTrue(t, t.contains("a yes here doesn't count")) }
    }

    /** ONE-S1, S2, S5: where it begins, every word of it, and what a page would send. */
    @Test fun aRequestIsShownWholeFromItsFirstWord() {
        fun JSONObject.text(k: String) = if (isNull(k)) null else getString(k)
        fx.getJSONArray("closing").all { c -> val a = c.getJSONObject("args"); val o = c.getJSONObject("out"); val why = c.getString("name")
            val e = ApprovalId.closing(a.getString("reply"), a.getJSONArray("items").all { ApprovalId.Item(it.getString("token"), it.getString("ref"), it.getString("what"), it.getString("detail")) }, a.text("must"))
            assertEquals(why, o.getString("text"), e.text); assertEquals(why, o.list("told"), e.told); assertEquals(why, if (o.isNull("asks")) null else o.getInt("asks"), e.asks); assertEquals(why, if (o.isNull("written")) null else o.getInt("written"), e.written)
            assertEquals(why, o.getJSONArray("shown").all { Triple(it.getString("what"), it.getString("detail"), it.getString("note")) }, e.shown.map { Triple(it.what, it.detail, it.note) }) }
        fx.getJSONArray("detail").all { c -> val a = c.getJSONObject("args"); if (!a.has("most")) assertEquals(c.getString("name"), c.getString("out"), YesRules.detail(a.getString("tool"), a.getJSONObject("args"), a.getString("what"), a.getString("extra"))) }
        fx.getJSONArray("page").all { c -> var record: JSONObject? = if (c.isNull("typed")) null else JSONObject().put("fields", JSONArray()).put("cut", false)
            c.optJSONArray("typed")?.all { f -> record = PageRules.typed(record!!, f) }
            assertEquals(c.getString("name"), c.getString("out"), PageRules.sends(record, c.optBoolean("earlier"), c.getString("press"), c.getString("page"), c.optString("link"), if (c.isNull("pay")) null else c.getBoolean("pay"))) }
        assertEquals("every answer came from Rust", 0, RustCore.fallbacks.get())
    }

    /** ONE-S2: every place that asks in the chat says what its sentence leaves out. A new one has to be looked at. */
    @Test fun everyRequestInTheChatBringsAllOfIt() {
        val asks = File("src/main/java/com/anjy/atlas").listFiles()!!.filter { it.name.endsWith(".kt") }.flatMap { f -> Regex("ChatAsk\\.add\\((.*)").findAll(f.readText()).map { f.name to it.groupValues[1] } }.sortedBy { it.first }
        assertEquals(listOf("Aware.kt", "Email.kt", "Messages.kt", "Self.kt"), asks.map { it.first })
        for ((f, call) in asks) assertTrue("$f: $call", if (f == "Self.kt") call.startsWith("say, \"\")") else if (f == "Aware.kt") call.startsWith("what, need.detail)") else call.startsWith("need, YesRules.detail(c.name, "))
        val long = "word ".repeat(60) + "end"; val args = JSONObject().put("to", "+234 1").put("text", long); val need = Messages.approval("send_sms", args)!!
        assertFalse(need.contains(long)); assertTrue(YesRules.detail("send_sms", args, need).contains(long))
    }

    /** ONE-S6 to S10: what a step on a page sends comes from Atlas's own record; no value is read off the page, and no request is made without it. */
    @Test fun aPageIsNeverAskedForItsValues() {
        fun src(f: String) = File("src/main/java/com/anjy/atlas/$f").readText()
        val b = src("BotBrowser.kt"); val part = b.substring(b.indexOf("private val typedBy"), b.indexOf("    fun site(): String =")); assertTrue(part.length > 800); assertFalse(Regex("\\.value\\b|innerText").containsMatchIn(part))
        for (f in listOf("Aware.kt", "Bots.kt", "RustBots.kt")) { assertFalse(f, src(f).contains("BrowserRules.approval(")); assertTrue(f, src(f).contains("BotBrowser.need(")) }
        assertEquals("the request and the look before it is done", 2, Regex("detailNow\\(j, a\\)").findAll(src("Bots.kt")).count())
        RustCore.forceKotlin = true
        assertEquals(PageRules.NOT_SURE, PageRules.sends(JSONObject(), false, "Send", "https://a.example")); assertTrue("hidden when nobody can tell", PageRules.hidden(JSONObject())); assertNull(PageRules.typed(JSONObject(), JSONObject()))
    }
}
