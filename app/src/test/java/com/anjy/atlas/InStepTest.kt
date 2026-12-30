package com.anjy.atlas

import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test
import java.io.File

/** R35: what may be said and shown of an answer still being written, on the same cases as the PC (tools/voice-stream.json, desktop/test/instep.test.mjs). */
class InStepTest {
    private val cases by lazy {
        var dir: File? = File(".").absoluteFile
        while (dir != null && !File(dir, "tools/voice-stream.json").exists()) dir = dir.parentFile
        JSONObject(File(dir!!, "tools/voice-stream.json").readText())
    }
    private fun JSONArray.items() = (0 until length()).map { getJSONObject(it) }

    @Test fun whatMayBeSaid() {
        assertEquals(cases.getString("again"), InStep.AGAIN); assertEquals(cases.getInt("clauseAfter"), InStep.CLAUSE_AFTER); assertEquals(cases.getInt("opener"), InStep.OPENER); assertEquals(cases.getLong("openerWaitMs"), InStep.OPENER_WAIT_MS)
        val list = cases.getJSONArray("settled").items(); assertTrue(list.size > 30)
        val wrong = list.mapNotNull { c -> val got = InStep.settled(c.getString("raw")).lastOrNull()?.text ?: ""; if (got == c.getString("say")) null else "${c.getString("raw")} -> $got" }
        assertEquals(emptyList<String>(), wrong)
    }
    @Test fun whatMayBeShown() {
        val wrong = cases.getJSONArray("shown").items().mapNotNull { c -> val got = InStep.showable(c.getString("raw")); if (got == c.getString("show")) null else "${c.getString("raw")} -> $got" }
        assertEquals(emptyList<String>(), wrong)
    }
    @Test fun whereASentenceMayBeCut() {
        fun strings(a: JSONArray) = (0 until a.length()).map { a.getString(it) }
        for (c in cases.getJSONArray("pauses").items()) { val s = c.getString("s"); val at = listOf(0) + Pauses.strong(s) + s.length; assertEquals(strings(c.getJSONArray("pieces")), at.zipWithNext { a, b -> s.substring(a, b).trim() }) }
        for (c in cases.getJSONArray("chunks").items()) assertEquals(strings(c.getJSONArray("out")), Speech.chunks(c.getString("t"), c.getInt("limit"), c.getInt("rest")))
        assertEquals(cases.getString("manner"), Speech.manner(false))
        for (c in cases.getJSONArray("split").items()) assertEquals(strings(c.getJSONArray("out")), Speech.sentences(c.getString("s")))
    }
    /** What a voice makes its tune from gets through, all the way to the sounds of a voice on the phone. */
    @Test fun questionsAndWondersReachTheVoice() {
        for (c in cases.getJSONArray("said").items()) assertEquals(c.getString("said"), Plain.spoken(c.getString("t")))
        for (t in listOf("Really?", "Stop!", "Wait… what?", "He asked “why?”")) for (m in "?!…") assertEquals("$t $m", t.count { it == m }, VoiceNumbers.words(Plain.spoken(t)).count { it == m })
    }
    @Test fun noPieceOfAnyVoiceEndsInTheMiddleOfASentence() {
        val asked = cases.getJSONArray("pauses").items().map { it.getString("s") }
        val raw = "Sure. " + asked.joinToString(" ") + " Do you want the blue one, the green one, or the red one that Ada liked? It isn't the price that worries me, but the time."
        val answer = Plain.spoken(raw)
        val ends = Speech.sentences(answer).toSet()
        for (k in listOf(SpeakKind.CLOUD, SpeakKind.GEMINI, SpeakKind.WHOLE, SpeakKind.LAPTOP, SpeakKind.PHONE)) {
            val s = InStep.Script(); s.end(answer); val got = mutableListOf<String>()
            while (true) got.add((s.take(if (got.isEmpty()) k.first else k.rest, k.rest, k.whole, if (got.isEmpty()) k.opening else k.next) ?: break).text)
            assertEquals(answer, got.joinToString(" ")); for (p in got) assertTrue(p, Speech.sentences(p).all { it in ends })
        }
    }
    /** R34-R13: nothing is called done before it is. */
    @Test fun whatSaysThatSomethingWasDone() {
        val c = cases.getJSONObject("claims"); fun strings(a: JSONArray) = (0 until a.length()).map { a.getString(it) }
        assertEquals(emptyList<String>(), strings(c.getJSONArray("done")).filter { !Claims.claims(it) }); assertEquals(emptyList<String>(), strings(c.getJSONArray("fine")).filter { Claims.claims(it) })
        for (x in c.getJSONArray("seen").items()) assertEquals(x.getString("show"), InStep.seenEarly(x.getString("raw")))
        for (x in c.getJSONArray("beforeTool").items()) assertEquals(x.getString("left"), InStep.beforeTool(x.getString("t")))
        for (x in c.getJSONArray("listed").items()) { assertEquals(x.getString("s"), x.getBoolean("bare"), Claims.claims(x.getString("s"))); assertEquals(x.getString("s"), x.getBoolean("listed"), Claims.claims(x.getString("s"), listed = true)) }
        // money first (R34-R16): these wait for what the tool says, and a "no", "not" or "to" in another part of the sentence doesn't let them through
        assertEquals(emptyList<String>(), listOf("Payment made.", "The payment went through.", "Trade executed.", "Order placed", "Order placed.", "Position closed", "Position closed.", "Message delivered.", "App closed.", "Bob has your message.", "No problem, it's sent.", "To confirm, your table is booked.", "The note to Bob has been sent.", "Your payment to Ada has gone through.", "The transfer to savings is complete.", "Not to worry, the order is placed.", "Your order to buy Bitcoin was filled.", "Sold.", "Bought.", "Funds transferred.", "No worries — payment made.", "Your trade is closed.", "Money sent to Bob.", "The refund was processed.", "Transfer successful.").filter { !Claims.claims(it) })
        assertEquals(emptyList<String>(), listOf("The payment is due on Friday.", "Payment is by card.", "The message is short.", "Your position is up two percent.", "To send money, I need his account.", "The alarm goes off at six.", "The bill comes to forty pounds.").filter { Claims.claims(it) })
        // a full stop in Chinese or Japanese ends a sentence with no space after it (R34-R18)
        assertEquals("你好。今天下雨。", InStep.seenEarly("你好。今天下雨。明"))
        // typed chat: code, tables and long lists show line by line while they're written, whatever words are in them
        val code = "Here it is:\n```kotlin\nval started = true\nstopped = false\nset(x)\n"; assertEquals(code.trim(), InStep.seenEarly(code)); assertEquals(code.trim(), InStep.seenEarly(code + "clo"))
        val table = "| State | Count |\n|---|---|\n| Done | 3 |\n| Sent | 4 |\n"; assertEquals(table.trim(), InStep.seenEarly(table + "| Sav"))
        val list = "What it has:\n1. Saved searches\n2. Changed files\n- Sent mail\n"; assertEquals(list.trim(), InStep.seenEarly(list + "- Boo"))
        assertEquals("One.", InStep.seenEarly("One.\n- I've saved it.\n- Two\n")); assertEquals("```\na\n```", InStep.seenEarly("```\na\n```\nDone. Now "))
        // the tool that says a line at once is held to it too
        var dir: File? = File(".").absoluteFile; while (dir != null && !File(dir, "app/src/main/java").exists()) dir = dir.parentFile
        val src = File(dir!!, "app/src/main/java/com/anjy/atlas/Conversation.kt").readText()
        assertTrue(src.contains("if (line.isNotEmpty() && !early) (say ?: Voice.Reply(ctx)).line(line)")); assertTrue(src.contains("if (writing.held) Asks.planOnly(Plain.reply(it)) else InStep.beforeTool(it)")); assertTrue(src.contains("writing.held = Asks.action(q,"))
    }
    /** R34-R16: a reply to "send", "pay", "trade"… says and shows nothing before each turn is over. */
    @Test fun whetherHeAsksForSomethingToBeDone() {
        val a = cases.getJSONObject("asks"); fun strings(x: JSONArray) = (0 until x.length()).map { x.getString(it) }
        assertEquals(emptyList<String>(), strings(a.getJSONArray("action")).filter { !Asks.action(it) }); assertEquals(emptyList<String>(), strings(a.getJSONArray("none")).filter { Asks.action(it) })
        for (c in a.getJSONArray("after").items()) assertEquals(c.toString(), c.getBoolean("action"), Asks.action(c.getString("text"), c.getString("before")))
        for (c in a.getJSONArray("starts").items()) assertEquals(c.getString("early"), Asks.neutralStart(c.getString("t")))
        for (c in a.getJSONArray("plans").items()) assertEquals(c.getString("say"), Asks.planOnly(c.getString("t")))
        for (c in a.getJSONArray("tools").items()) assertEquals(c.toString(), c.getBoolean("changes"), Asks.changes(c.getString("name")))
        for (n in listOf("send_sms", "email_send", "trade_stop_all", "calendar_change", "tap", "answer_approval", "on_laptop", "someone_elses_tool")) assertTrue(n, Asks.changes(n))
        for (n in listOf("calendar_events", "email_read", "messages_recent", "find_contact", "say")) assertFalse(n, Asks.changes(n))
        assertEquals(a.getString("toolLine"), Asks.TOOL_LINE)
        for (c in a.getJSONArray("warnings").items()) assertEquals(c.getString("wrote"), c.getString("add"), Asks.lostWarning(c.getString("wrote"), c.getString("said"), c.getString("reply")))
        // whatever the words, and wherever they're cut
        val said = mutableListOf<String>(); val shown = mutableListOf<String>(); var clock = 0L; val w = Writing(emptyList(), { true }, { shown.add(it) }, { said.add(it) }, {}, { clock }); w.held = true; w.begin()
        val raw = "On it. Fifty pounds are winging their way to Bob. Anything else? "; for (n in 1..raw.length) { clock += 100; w.more(raw.take(n)) }
        assertEquals(setOf("", "On it. "), said.toSet()); assertEquals(setOf("", "On it."), shown.toSet())
        // fed while it still seemed a question, then a tool that changes something: what isn't on its way to the voice isn't said
        val s = InStep.Script(); s.feed("It is five. The trade looks good. "); assertEquals("It is five.", s.take(12)?.text); s.close("", keep = true); assertEquals("", s.left)
    }
    @Test fun scripts() {
        for (c in cases.getJSONArray("scripts").items()) {
            val s = InStep.Script(); var last: InStep.Take? = null; var handed = 0; val out = JSONArray(); val ops = c.getJSONArray("ops")
            for (i in 0 until ops.length()) { val o = ops.getJSONArray(i); when (o.getString(0)) {
                "feed" -> s.feed(o.getString(1)); "close" -> s.close(o.getString(1)); "end" -> out.put(s.end(o.getString(1)))
                "take" -> { val p = s.take(220, 900); if (p != null) { last = p; handed = p.to }; out.put(p?.text ?: JSONObject.NULL) }
                "restart" -> s.restart(if (o.getString(1) == "all") handed else last?.from ?: 0)
            } }
            assertEquals(c.getString("about"), c.getJSONArray("out").toString(), out.toString())
        }
    }
    @Test fun aKeySplitOverChunksIsNeverShown() {
        for (c in cases.getJSONArray("keys").items()) {
            val chunks = c.getJSONArray("chunks"); var t = ""
            for (i in 0 until chunks.length()) { t += chunks.getString(i); assertEquals(c.getJSONArray("shown").getString(i), KeyEcho.maskSoFar(t, listOf(c.getString("key")))) }
        }
    }
    @Test fun aKeyIsNeverShownOrSaidWhereverItIsCut() {
        // (the second ends with the letter it begins with, in the other case: R34-R1. Whatever is on screen when he presses Stop is saved and synced)
        for (key in listOf("Zx9" + "q7Lm2Vt8Rk4Ws6Yp1Bn", "Zx9" + "q7Lm2Vt8Rk4Ws6Yp1Bz", "aaXq7Lm2Vt8Rk4" + "Ws6Yp1Baa")) {
        val raw = "Your key is $key. Keep it safe. Then go on."   // made up, no telling shape
        for (step in 1..7) {
            val shown = mutableListOf<String>(); val said = mutableListOf<String>(); var clock = 0L
            val w = Writing(listOf(key), { true }, { shown.add(it) }, { r -> InStep.settled(r).lastOrNull()?.let { said.add(it.text) } }, {}, { clock })
            w.begin(); var n = step; while (true) { clock += 100; w.more(raw.take(n)); if (n >= raw.length) break; n += step }
            for (x in shown + said) for (k in 3..key.length) assertFalse("$step: $x", x.contains(key.take(k)))
            assertTrue(said.last().startsWith("Your key is [key]. Keep it safe."))
        }
        for (n in key.length..raw.length) { val x = KeyEcho.maskSoFar(raw.take(n), listOf(key)); for (k in 3..key.length) assertFalse("$n: $x", x.contains(key.take(k)) || x.contains(key.takeLast(k))) }
        }
    }
    /** However an answer is cut up on its way, what is said early is the start of how the whole of it sounds. */
    @Test fun saidEarlyIsAlwaysTheStartOfTheWhole() {
        val answers = listOf("**Plan.** First, call Dr. Obi at 9.30 a.m. Then e.g. rest.\n\n1. Eat well.\n2. Sleep 8 hours, i.e. early.\n- Done!",
            "See [the page](https://a.com/x_(y)). It's 3.5% up… Really? Yes.", "Here:\n```kotlin\nval a = 1. toInt()\n```\nThat's it. Bye.", "Costs 5–10 dollars. | A | B |\n|---|---|\n| 1. | 2 |\nEnd.")
        for (a in answers) for (clean in listOf<(String) -> String>(Plain::spoken, { t -> Plain.spoken(VoiceNumbers.keepSigns(t)) })) {
            val whole = clean(a)
            for (n in 1..a.length) InStep.settled(a.take(n), clean = clean).lastOrNull()?.let { assertTrue("${a.take(n)} -> ${it.text}\nwhole: $whole", whole.startsWith(it.text)) }
        }
    }
    @Test fun withFewRequestsLaterWordsBeforeAToolAreOnlyShown() {
        val s = InStep.Script(); s.feed("Let me look. I will "); s.take(900); s.close("Let me look. I will open it.", keep = false)
        assertEquals("", s.left); s.end("It is five."); assertEquals("It is five.", s.take(900)?.text)
        // but never half a sentence
        val t = InStep.Script(); val long = "I am going to look at your calendar for tomorrow and at the weather in the town where the first of the meetings is; the second one is here, so the road will be the same as always and there is nothing to look up for it"
        t.feed("$long. Another one. "); assertTrue(t.take(220, 900, whole = true)!!.text.endsWith("meetings is;")); t.close("$long. Another one.", keep = false)
        assertTrue(t.left, t.left.endsWith("look up for it.")); }
}
