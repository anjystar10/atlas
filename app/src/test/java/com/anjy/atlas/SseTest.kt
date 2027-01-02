package com.anjy.atlas

import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test
import java.net.InetAddress
import java.net.ServerSocket
import java.util.concurrent.CopyOnWriteArrayList
import kotlin.concurrent.thread

/** R35: the services' answers read while they're written, over real HTTP from a stand-in on this machine. */
open class SseTest {
    /** Answers each request with the next of [answers]: its type, then its parts, [pause] ms apart. A null part breaks the connection. */
    protected class Server(val pause: Long, vararg val answers: Pair<String, List<String?>>) : AutoCloseable {
        private val socket = ServerSocket(0, 5, InetAddress.getByName("127.0.0.1")); val at = "http://127.0.0.1:${socket.localPort}"
        val asked = CopyOnWriteArrayList<Pair<String, JSONObject>>()
        init { thread(isDaemon = true) { for (a in answers) try { socket.accept().use { s ->
            val i = s.getInputStream(); val head = StringBuilder(); while (!head.endsWith("\r\n\r\n")) head.append(i.read().toChar())
            val n = Regex("(?i)content-length: (\\d+)").find(head)!!.groupValues[1].toInt(); val body = ByteArray(n); var got = 0; while (got < n) got += i.read(body, got, n - got)
            asked.add(head.lines()[0].split(' ')[1] to JSONObject(String(body)))
            val o = s.getOutputStream(); val (type, code) = a.first.split('|').let { it[0] to (it.getOrNull(1) ?: "200") }
            o.write("HTTP/1.1 $code X\r\nContent-Type: $type\r\nTransfer-Encoding: chunked\r\nConnection: close\r\n\r\n".toByteArray())
            for (p in a.second) { if (p == null) { o.flush(); return@use }; val b = p.toByteArray(); o.write("${b.size.toString(16)}\r\n".toByteArray()); o.write(b); o.write("\r\n".toByteArray()); o.flush(); Thread.sleep(pause) }
            o.write("0\r\n\r\n".toByteArray()); o.flush()
        } } catch (_: Exception) {} } }
        override fun close() = socket.close()
    }
    protected val SSE = "text/event-stream; charset=utf-8"
    protected fun ev(j: String) = "data: $j\n\n"
    private fun gem(parts: String, finish: String = "") = ev("""{"candidates":[{"content":{"parts":[$parts],"role":"model"}${if (finish.isEmpty()) "" else ""","finishReason":"$finish""""}}]}""")
    protected val tools = JSONArray()
    private fun gemini(s: Server) = Providers.GeminiSession("k", "gemini-3.8-flash", s.at + "/models/", emptyList(), "hi", tools = tools)

    @Test fun geminiWordsComeBeforeTheAnswerIsOver() = Server(300, SSE to listOf(gem("""{"text":"It is five. "}"""), gem("""{"text":"The shop "}"""), gem("""{"text":"is open."}"""), gem("""{"text":"","thoughtSignature":"SIG"}""", "STOP"))).use { s ->
        val session = gemini(s); val seen = mutableListOf<Pair<Long, String>>(); val t0 = System.nanoTime()
        fun ms() = (System.nanoTime() - t0) / 1_000_000
        session.onText = { seen.add(ms() to it) }
        val turn = session.call("sys"); val whole = ms()
        assertEquals(listOf("It is five. ", "It is five. The shop ", "It is five. The shop is open."), seen.map { it.second })
        SpeakStreamTest.note("MEASURED over HTTP: first words after ${seen[0].first} ms, the whole answer after $whole ms"); assertTrue(whole - seen[0].first > 600)
        assertEquals("It is five. The shop is open.", turn.text); assertTrue(s.asked[0].first.endsWith(":streamGenerateContent?alt=sse"))
        // the signature goes back in a part of its own, as Google asks
        val parts = turn.content.getJSONArray("parts"); assertEquals(2, parts.length()); assertEquals("SIG", parts.getJSONObject(1).getString("thoughtSignature"))
    }
    @Test fun geminiCallsAndThinking() = Server(5, SSE to listOf(gem("""{"text":"hmm","thought":true}"""), gem("""{"text":"Let me check."}"""), gem("""{"functionCall":{"name":"read_log","args":{"q":"x"}},"thoughtSignature":"S1"}"""), gem("""{"functionCall":{"name":"wait","args":{}}}""", "STOP"))).use { s ->
        val session = gemini(s); val seen = mutableListOf<String>(); session.onText = { seen.add(it) }; val t = session.call("sys")
        assertEquals(listOf("Let me check."), seen); assertEquals(listOf("read_log", "wait"), t.calls.map { it.name }); assertEquals("x", t.calls[0].args.getString("q"))
        assertEquals("S1", (0 until t.content.getJSONArray("parts").length()).map { t.content.getJSONArray("parts").getJSONObject(it) }.first { it.has("functionCall") }.getString("thoughtSignature"))
    }
    @Test fun anAnswerThatBreaksOffIsAFailureThatIsTriedAgain() {
        fun code(vararg parts: String?) = Server(5, SSE to parts.toList()).use { s -> val g = gemini(s); g.onText = {}; try { g.call("sys"); fail("it broke off"); null } catch (f: Gemini.Failure) { f } }!!
        for (f in listOf(code(gem("""{"text":"It is"}""")), code(gem("""{"text":"It is"}"""), null), code(gem("""{"text":"It is"}"""), ev("""{"error":{"code":503,"message":"busy"}}"""))))
            assertEquals(f.message, KeyRouter.Cause.PASSING, KeyRouter.cause(f.code, f.offline, f.message!!))
        assertEquals(KeyRouter.Cause.KEY, code(ev("""{"error":{"code":403,"message":"no"}}""")).let { KeyRouter.cause(it.code, it.offline, it.message!!) })
    }
    @Test fun aServiceThatSendsItWholeStillWorks() = Server(5, "application/json" to listOf("""{"candidates":[{"content":{"role":"model","parts":[{"text":"Hey."}]},"finishReason":"STOP"}]}""")).use { s ->
        val g = gemini(s); g.onText = {}; assertEquals("Hey.", g.call("sys").text)
    }
    /** R34-R7: the answer is whole, but the service leaves the line open; or it only ever says it's still there. */
    @Test fun aFinishedStreamIsFinishedAndSignsOfLifeArentWords() {
        val open = gem("""{"text":"It is five."}""", "STOP")
        Server(1500, SSE to List(6) { if (it == 0) open else ": still here\n\n" }).use { s -> val g = gemini(s); g.onText = {}; val t0 = System.nanoTime(); assertEquals("It is five.", g.call("sys").text); assertTrue((System.nanoTime() - t0) / 1_000_000 < 1400) }
        Server(1500, SSE to List(6) { if (it == 0) oa("""{"content":"Hi."}""", "\"stop\"") else ": still here\n\n" }).use { s ->
            val o = Providers.OpenAiSession("k", "m", s.at, custom, emptyList(), "hi", tools = tools); o.onText = {}; val t0 = System.nanoTime(); assertEquals("Hi.", o.call("sys").text); assertTrue((System.nanoTime() - t0) / 1_000_000 < 1400) }
        for (sign in listOf(": still here\n\n", "event: ping\ndata: {\"type\": \"ping\"}\n\n")) {
            val endless = object : java.io.InputStream() { var at = 0; override fun read(): Int { if (at % sign.length == 0) Thread.sleep(20); return sign[at++ % sign.length].code }
                override fun read(b: ByteArray, off: Int, len: Int): Int { b[off] = read().toByte(); return 1 } }
            val t0 = System.nanoTime(); try { Sse.read(endless, 300) { false }; fail() } catch (_: java.net.SocketTimeoutException) {}; assertTrue((System.nanoTime() - t0) / 1_000_000 < 3000)
        }
    }
    @Test fun aLongAnswerIsntGoneOverAgainAtEveryWord() {
        val a = Sse.OpenAi(); val t0 = System.nanoTime(); repeat(20_000) { a.add(JSONObject("""{"choices":[{"index":0,"delta":{"content":"word "}}]}""")) }
        assertEquals(100_000, a.text.length); assertTrue((System.nanoTime() - t0) / 1_000_000 < 3000)
    }
    protected val custom = Providers.Provider("c_x", "Mine", "openai", "", "m", "", "", custom = true)
    protected fun oa(delta: String, finish: String = "null") = ev("""{"object":"chat.completion.chunk","choices":[{"index":0,"delta":$delta,"finish_reason":$finish}]}""")
    @Test fun openAi() = Server(5, SSE to listOf(oa("""{"role":"assistant","content":""}"""), oa("""{"content":"Let me "}"""), oa("""{"content":"look."}"""),
        oa("""{"tool_calls":[{"index":0,"id":"c1","type":"function","extra_content":{"sig":"S"},"function":{"name":"read_log","arguments":""}}]}"""), oa("""{"tool_calls":[{"index":0,"function":{"arguments":"{\"q\":"}}]}"""), oa("""{"tool_calls":[{"index":0,"function":{"arguments":"\"x\"}"}}]}"""),
        oa("""{"tool_calls":[{"index":1,"id":"c2","type":"function","function":{"name":"wait","arguments":"{}"}}]}"""), oa("{}", "\"tool_calls\""), "data: [DONE]\n\n")).use { s ->
        val o = Providers.OpenAiSession("k", "m", s.at, custom, emptyList(), "hi", tools = tools); val seen = mutableListOf<String>(); o.onText = { seen.add(it) }; val t = o.call("sys")
        assertEquals(listOf("Let me ", "Let me look."), seen); assertEquals(listOf("read_log:c1", "wait:c2"), t.calls.map { "${it.name}:${it.id}" }); assertEquals("x", t.calls[0].args.getString("q"))
        assertEquals("S", t.content.getJSONArray("tool_calls").getJSONObject(0).getJSONObject("extra_content").getString("sig")); assertTrue(s.asked[0].second.getBoolean("stream"))
    }
    @Test fun aServiceThatCantStreamIsAskedAgainWithoutIt() = Server(5, "application/json|400" to listOf("""{"error":{"message":"stream is not supported with tools"}}"""), "application/json" to listOf("""{"choices":[{"message":{"content":"Hi."},"finish_reason":"stop"}]}""")).use { s ->
        val o = Providers.OpenAiSession("k", "m", s.at, custom, emptyList(), "hi", tools = tools); o.onText = {}; assertEquals("Hi.", o.call("sys").text); assertFalse(s.asked[1].second.has("stream"))
    }
    @Test fun thinkingIsNeverTheAnswer() {
        val mem = Thinking.Memory()
        fun run(model: String, vararg ev: String): Triple<List<String>, Int, String> = Server(5, SSE to ev.toList() + oa("{}", "\"stop\"")).use { s ->
            val o = Providers.OpenAiSession("k", model, s.at, custom, emptyList(), "hi", tools = tools); val seen = mutableListOf<String>(); var thought = 0
            o.memory = mem; o.onText = { seen.add(it) }; o.onThinking = { thought++ }; val said = o.call("sys").text; Triple(seen, thought, said) }
        // in a field of its own (NVIDIA; OpenRouter)
        run("m", oa("""{"reasoning_content":"He wants the time."}"""), oa("""{"reasoning":"Hm.","reasoning_details":[{"type":"reasoning.text","text":"Hm."}]}"""), oa("""{"content":"It is five."}""")).let { assertEquals(listOf("It is five."), it.first); assertEquals(2, it.second); assertEquals("It is five.", it.third) }
        // in the text, the tags cut anywhere
        run("m2", oa("""{"content":"<thi"}"""), oa("""{"content":"nk>He wants. The time</th"}"""), oa("""{"content":"ink>\n\nIt is"}"""), oa("""{"content":" five."}""")).let { assertEquals(listOf("It is", "It is five."), it.first); assertEquals("It is five.", it.third) }
        // only the closing tag: a model known to think has its words held back until it's known how they come, the very first time too (R34-R5)
        val bare = arrayOf(oa("""{"content":"He wants. "}"""), oa("""{"content":"The time.</think>It is five."}"""))
        repeat(2) { run("nemotron-x", *bare).let { assertEquals(listOf("It is five."), it.first); assertEquals("It is five.", it.third) } }
        // one that doesn't leave it there: whole the first time, as it's written from then on
        val clean = arrayOf(oa("""{"content":"It is "}"""), oa("""{"content":"five."}"""))
        run("nemotron-y", *clean).let { assertEquals(emptyList<String>(), it.first); assertEquals("It is five.", it.third) }; assertEquals(listOf("It is ", "It is five."), run("nemotron-y", *clean).first)
        assertEquals("a < b", Thinking.answer("a < b", over = false)); assertEquals("a ", Thinking.answer("a <th", over = false)); assertEquals("a <b", Thinking.answer("a <b", over = false))
    }
    private val shared by lazy {
        var dir: java.io.File? = java.io.File(".").absoluteFile
        while (dir != null && !java.io.File(dir, "tools/voice-stream.json").exists()) dir = dir.parentFile
        JSONObject(java.io.File(dir!!, "tools/voice-stream.json").readText()).getJSONObject("thinking")
    }
    private fun JSONArray.items() = (0 until length()).map { getJSONObject(it) }
    @Test fun thinkingAsOnThePc() {
        for (c in shared.getJSONArray("ask").items()) { assertEquals(c.toString(), if (c.isNull("add")) null else c.getJSONObject("add").toString(), Thinking.least(c.getString("base"), c.getString("model"))?.toString()); assertEquals(c.getString("id"), Thinking.name(c.getString("base"), c.getString("model"))) }
        for (c in shared.getJSONArray("streams").items()) Server(1, SSE to c.getJSONArray("chunks").items().map { ev(it.toString()) }).use { s ->
            val o = Providers.OpenAiSession("k", "m", s.at, custom, emptyList(), "hi", tools = tools); val seen = JSONArray(); var thought = false; o.onText = { seen.put(it) }; o.onThinking = { thought = true }
            assertEquals(c.getString("about"), c.getString("answer"), o.call("sys").text); assertEquals(c.getJSONArray("text").toString(), seen.toString()); assertEquals(c.getBoolean("thought"), thought) }
        fun form(o: JSONObject?) = o?.let { Thinking.Form(it.optBoolean("text"), it.optInt("clean")) }
        fun JSONArray.flags() = (0 until length()).map { getBoolean(it) }
        for (c in shared.getJSONArray("refuses").items()) assertEquals(c.getBoolean("named"), Thinking.refuses(c.getString("message")))
        for ((said, named) in listOf("""{"detail":"enable_thinking is not supported"}""" to true, """{"detail":[{"loc":["body","chat_template_kwargs"],"msg":"Extra inputs are not permitted"}]}""" to true,
            """{"error":{"message":"maximum context length exceeded; reasoning tokens 0"}}""" to false)) assertEquals(said, named, Thinking.refuses(said))
        for (c in shared.getJSONArray("misses").items()) { var was: Thinking.Miss? = null; for (n in c.getJSONArray("list").flags()) was = Thinking.afterMiss(was, n, c.getLong("now"))
            val want = c.getJSONObject("is"); assertEquals(want.getInt("misses") to want.optLong("until"), was!!.misses to was.until); assertEquals(c.getBoolean("mustThink"), Thinking.mustThink(was, 2000)); assertEquals(c.getBoolean("aDayLater"), Thinking.mustThink(was, 1000 + 24 * 3_600_000L)) }
        for (c in shared.getJSONArray("thinkers").items()) assertEquals(c.getBoolean("thinks"), Thinking.thinker(c.getString("model")))
        for (c in shared.getJSONArray("forms").items()) { val f = c.getJSONArray("marks").flags().fold(null as Thinking.Form?) { was, m -> Thinking.afterAnswer(was, m) }!!; val want = form(c.getJSONObject("is"))!!; assertEquals(want.text to want.clean, f.text to f.clean) }
        for (c in shared.getJSONArray("ready").items()) assertEquals(c.toString(), c.getBoolean("ready"), Thinking.wordsReady(form(c.optJSONObject("was")), c.getString("model"), c.getString("text"), c.getBoolean("apart")))
        for (c in shared.getJSONArray("inText").items()) assertEquals(Plain.reply(c.getString("answer")), Plain.reply(Thinking.answer(c.getString("t"))))
    }
    @Test fun leastThinkingOnlyWhereItIsDocumented() {
        assertEquals("""{"reasoning":{"effort":"none"}}""", Thinking.least("https://openrouter.ai/api/v1", "nvidia/nemotron-3-ultra-550b-a55b").toString())
        assertEquals("""{"chat_template_kwargs":{"enable_thinking":false}}""", Thinking.least("https://integrate.api.nvidia.com/v1", "nvidia/nemotron-3-ultra-550b-a55b").toString())
        for (b in listOf("https://integrate.api.nvidia.com/v1" to "meta/llama", "https://my.host/v1" to "nvidia/nemotron-3-ultra", "https://openrouter.ai.evil.com/v1" to "x", "" to "x")) assertNull(Thinking.least(b.first, b.second))
        // refused: once more without it, and it's remembered; the reply never fails over it. An error that has nothing to do with it isn't (R34-R4)
        for ((error, remembered) in listOf("Reasoning is mandatory for this endpoint and cannot be disabled." to true, "Provider returned error" to false))
            Server(5, "application/json|400" to listOf(JSONObject().put("error", JSONObject().put("message", error)).toString()), SSE to listOf(oa("""{"content":"Hi."}""", "\"stop\"")), SSE to listOf(oa("""{"content":"Yes."}""", "\"stop\""))).use { s ->
                val o = Providers.OpenAiSession("k", "m", s.at, custom, emptyList(), "hi", tools = tools); o.quick = true; o.least = { JSONObject("""{"reasoning":{"effort":"none"}}""") }; o.onText = {}
                assertEquals("Hi.", o.call("sys").text); assertEquals("Yes.", o.call("sys").text); assertEquals(listOf(true, false, !remembered), s.asked.map { it.second.has("reasoning") })
            }
        // an empty answer: once more, thinking as it likes; and typed chat never asks
        Server(5, SSE to listOf(oa("{}", "\"stop\"")), SSE to listOf(oa("""{"content":"Hi."}""", "\"stop\"")), SSE to listOf(oa("""{"content":"Yes."}""", "\"stop\""))).use { s ->
            val o = Providers.OpenAiSession("k", "m", s.at, custom, emptyList(), "hi", tools = tools); o.quick = true; o.least = { JSONObject("""{"reasoning":{"effort":"none"}}""") }; o.onText = {}
            assertEquals("Hi.", o.call("sys").text); o.quick = false; assertEquals("Yes.", o.call("sys").text); assertEquals(listOf(true, false, false), s.asked.map { it.second.has("reasoning") })
        }
    }
    private fun cl(j: String) = "event: x\n" + ev(j)
    @Test fun claude() = Server(5, SSE to listOf(cl("""{"type":"message_start","message":{"content":[]}}"""), cl("""{"type":"content_block_start","index":0,"content_block":{"type":"thinking","thinking":"","signature":""}}"""), cl("""{"type":"content_block_delta","index":0,"delta":{"type":"signature_delta","signature":"SG"}}"""),
        cl("""{"type":"content_block_start","index":1,"content_block":{"type":"text","text":""}}"""), cl("""{"type":"ping"}"""), cl("""{"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"One "}}"""), cl("""{"type":"content_block_delta","index":1,"delta":{"type":"text_delta","text":"moment."}}"""),
        cl("""{"type":"content_block_start","index":2,"content_block":{"type":"tool_use","id":"t1","name":"read_log","input":{}}}"""), cl("""{"type":"content_block_delta","index":2,"delta":{"type":"input_json_delta","partial_json":"{\"q\": \"x"}}"""), cl("""{"type":"content_block_delta","index":2,"delta":{"type":"input_json_delta","partial_json":"\"}"}}"""),
        cl("""{"type":"message_delta","delta":{"stop_reason":"tool_use"}}"""), cl("""{"type":"message_stop"}"""))).use { s ->
        val a = Providers.AnthropicSession("k", "m", s.at, emptyList(), "hi", tools = tools); val seen = mutableListOf<String>(); a.onText = { seen.add(it) }; val t = a.call("sys")
        assertEquals(listOf("One ", "One moment."), seen); assertEquals("x", t.calls.single().args.getString("q")); assertEquals("t1", t.calls.single().id)
        assertEquals("SG", t.content.getJSONArray("content").getJSONObject(0).getString("signature"))
    }
    /** R35-R8: an action whose details were cut off is refused, never run with none. */
    @Test fun aToolCallCutShortIsNotRun() {
        val start = cl("""{"type":"content_block_start","index":0,"content_block":{"type":"tool_use","id":"t1","name":"send_sms","input":{}}}"""); val half = cl("""{"type":"content_block_delta","index":0,"delta":{"type":"input_json_delta","partial_json":"{\"to\": \"Bo"}}""")
        fun end(why: String) = listOf(cl("""{"type":"message_delta","delta":{"stop_reason":"$why"}}"""), cl("""{"type":"message_stop"}"""))
        fun code(f: () -> Unit): Int { try { f() } catch (e: Gemini.Failure) { return e.code }; return 0 }
        for (parts in listOf(listOf(start, half) + end("tool_use"), listOf(start) + end("max_tokens"))) Server(5, SSE to parts).use { s ->
            val a = Providers.AnthropicSession("k", "m", s.at, emptyList(), "hi", tools = tools); a.onText = {}; assertEquals(502, code { a.call("sys") }) }
        for ((args, why) in listOf("{\\\"to\\\": \\\"Bo" to "tool_calls", "" to "length")) for (stream in listOf(true, false)) {
            val c = """[{"index":0,"id":"c1","type":"function","function":{"name":"send_sms","arguments":"$args"}}]"""
            Server(5, if (stream) SSE to listOf(oa("""{"tool_calls":$c}"""), oa("{}", "\"$why\"")) else "application/json" to listOf("""{"choices":[{"message":{"content":null,"tool_calls":$c},"finish_reason":"$why"}]}""")).use { s ->
                val o = Providers.OpenAiSession("k", "m", s.at, custom, emptyList(), "hi", tools = tools); o.onText = {}; assertEquals("$args $why", 502, code { o.call("sys") }) }
        }
        // one that simply has no details is fine
        Server(5, SSE to listOf(start) + end("tool_use")).use { s -> val a = Providers.AnthropicSession("k", "m", s.at, emptyList(), "hi", tools = tools); a.onText = {}; assertEquals("send_sms", a.call("sys").calls.single().name) }
    }
    @Test fun claudeOverloaded() = Server(5, SSE to listOf(cl("""{"type":"error","error":{"type":"overloaded_error","message":"Overloaded"}}"""))).use { s ->
        val a = Providers.AnthropicSession("k", "m", s.at, emptyList(), "hi", tools = tools); a.onText = {}
        try { a.call("sys"); fail() } catch (f: Gemini.Failure) { assertEquals(529, f.code) }
    }
    @Test fun stopEndsTheConnection() = Server(50, SSE to List(100) { gem("""{"text":"word "}""") }).use { s ->
        var on = true; val shown = mutableListOf<String>(); val w = Writing(emptyList(), { on }, { shown.add(it) }, {}, {}); val g = gemini(s); w.begin(); g.onText = { w.more(it); if (shown.size == 3) on = false }
        val t0 = System.nanoTime(); try { g.call("sys"); fail() } catch (_: Gemini.Failure) {}
        assertTrue((System.nanoTime() - t0) / 1_000_000 < 3000); assertEquals(3, shown.size)
    }
    @Test fun anotherTryStartsOver() {
        var again = 0; val w = Writing(emptyList(), { true }, {}, {}, { again++ })
        w.begin(); w.begin(); assertEquals("nothing had come yet", 0, again); w.more("It is"); w.begin(); assertEquals(1, again); w.more("It is five."); w.turnOver(); w.begin(); assertEquals(1, again)
    }
    @Test fun geminiSpeechAsItStreams() {
        val got = mutableListOf<Pair<Int, Int>>(); val h = Speech.StreamedSound { r, b -> got.add(r to b.size) }; val b64 = java.util.Base64.getEncoder().encodeToString(ByteArray(300))
        assertNull(h.event("""{"event_type":"step.start","index":0}""")); assertFalse(h.any)
        assertNull(h.event("""{"index":0,"delta":{"type":"audio","data":"$b64"},"event_type":"step.delta"}""")); assertNull(h.event("""{"delta":{"type":"audio","mime_type":"audio/l16;rate=16000","data":"$b64"},"event_type":"step.delta"}""")); assertNull(h.event("[DONE]"))
        assertEquals(listOf(24000 to 300, 16000 to 300), got); assertTrue(h.any)
        assertEquals(504, h.event("""{"error":{"message":"x","code":"gateway_timeout"},"event_type":"error"}""")!!.first)
    }
}

/**
 * The same tests with the phone's calls going through the Rust brain (the switch in Me, About): its words must come as early, and its
 * answers be the same, or that switch would silently take 0.12.7's quicker voice away. The Kotlin way stays behind it as the fallback.
 */
class SseRustTest : SseTest() {
    @org.junit.Before fun throughRust() { RustCore.forceKotlin = false; RustCore.fallbacks.set(0); RustBrain.clearOverrides(); RustBrain.resetCounters(); RustBrain.allowed = true }
    @org.junit.After fun andBack() { RustBrain.allowed = false; RustBrain.clearOverrides(); assertEquals("the Kotlin code had to step in", 0, RustBrain.fallbacks.get()) }
    /** Stop, and a mistake of Atlas's own while it shows the words, come out the same on both ways. */
    @Test fun stoppedAndBrokenTheSameOnBothWays() {
        fun why(rust: Boolean, t: Throwable): String { RustBrain.allowed = rust
            return Server(5, SSE to listOf(oa("""{"content":"It is "}"""), oa("""{"content":"five."}""", "\"stop\""))).use { s ->
                val o = Providers.OpenAiSession("k", "m", s.at, custom, emptyList(), "hi", tools = tools); o.onText = { throw t }
                try { o.call("sys"); "nothing" } catch (e: Exception) { "${e.javaClass.simpleName} ${e.message} ${(e as? Gemini.Failure)?.offline}" } } }
        for (t in listOf(java.io.InterruptedIOException("stopped"), IllegalStateException("a bug"))) assertEquals(why(false, t), why(true, t))
        assertEquals("one request each went through Rust", 2, RustBrain.rustEntriesByProvider["c_x"]?.get())
    }
}
