package com.anjy.atlas

import com.anjy.atlas.core.Engine
import org.json.JSONArray
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Before
import org.junit.Test
import java.net.InetAddress
import java.net.ServerSocket
import java.time.Instant
import java.time.ZoneId
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicReference

/**
 * Parity and integration tests for [RustBrain] calling `atlas-brain` through UniFFI.
 * Verifies Kotlin fallback parity, zero unexpected fallbacks, per-provider switching, and live loopback HTTP calls.
 */
class RustBrainTest {
    @Before
    fun reset() {
        RustCore.forceKotlin = false
        RustCore.fallbacks.set(0)
        RustBrain.clearOverrides()
        RustBrain.resetCounters()
    }

    @After
    fun noUnexpectedFallbacks() {
        RustBrain.clearOverrides()
        assertEquals("Unexpected RustBrain fallbacks", 0, RustBrain.fallbacks.get())
        assertEquals("Unexpected RustCore fallbacks", 0, RustCore.fallbacks.get())
    }

    @Test
    fun keyRouterMatchesKotlin() {
        assertEquals(KeyRouter.causeKt(400, false, "API key expired"), KeyRouter.cause(400, false, "API key expired"))
        assertEquals(KeyRouter.causeKt(400, false, "press_key failed"), KeyRouter.cause(400, false, "press_key failed"))
        assertEquals(KeyRouter.causeKt(529, false, ""), KeyRouter.cause(529, false, ""))
        assertEquals(KeyRouter.causeKt(0, true, "offline"), KeyRouter.cause(0, true, "offline"))
        assertEquals(KeyRouter.keyProblemKt("That Gemini key isn't valid."), KeyRouter.keyProblem("That Gemini key isn't valid."))
        assertEquals(KeyRouter.keyProblemKt("missing keywords"), KeyRouter.keyProblem("missing keywords"))
        assertEquals(KeyRouter.retryHintKt("Please try again in 1m30s", null), KeyRouter.retryHint("Please try again in 1m30s", null))
        assertEquals(KeyRouter.retryHintKt("{}", "8"), KeyRouter.retryHint("{}", "8"))
        assertEquals(KeyRouter.retryHintKt("retry after 500ms", null), KeyRouter.retryHint("retry after 500ms", null))
        val dailyBody = """{"error":{"details":[{"quotaId":"GenerateRequestsPerDayPerProjectPerModel-FreeTier"}]}}"""
        val now = Instant.parse("2026-11-25T10:00:00Z").toEpochMilli()
        assertEquals(KeyRouter.dailyResetMsKt(dailyBody, now), KeyRouter.dailyResetMs(dailyBody, now))
        assertEquals(KeyRouter.waitForKt(Gemini.Failure("x", code = 429, retryAfterMs = 12_000), 1), KeyRouter.waitFor(Gemini.Failure("x", code = 429, retryAfterMs = 12_000), 1))
        val scrubbed = KeyRouter.scrubKeys("bad AIzaSyFakeKey12345")
        assertFalse(scrubbed.contains("AIzaSyFakeKey12345"))
    }

    @Test
    fun providersAndGeminiMatchKotlin() {
        assertEquals(Providers.guessKt("AIzaSy123"), Providers.guess("AIzaSy123"))
        assertEquals(Providers.guessKt("sk-ant-123"), Providers.guess("sk-ant-123"))
        assertEquals(Providers.keyTargetKt("sk-123", "deepseek"), Providers.keyTarget("sk-123", "deepseek"))
        assertEquals(Providers.keyTargetKt("sk-proj-123", "anthropic"), Providers.keyTarget("sk-proj-123", "anthropic"))
        assertEquals(Providers.openAiToolsKt(Tools.declarations).length(), Providers.openAiTools(Tools.declarations).length())
        assertEquals(Providers.anthropicToolsKt(Tools.declarations).length(), Providers.anthropicTools(Tools.declarations).length())
        assertEquals(Providers.explainKt("Groq", 400, """{"error":{"message":"invalid api token"}}"""), Providers.explain("Groq", 400, """{"error":{"message":"invalid api token"}}"""))
        val bodyErrJson = JSONObject("""{"error":{"code":429,"message":"Rate limited. Please try again in 20s."}}""")
        val rErr = Providers.bodyError("OpenRouter", bodyErrJson)!!
        val kErr = Providers.bodyErrorKt("OpenRouter", bodyErrJson)!!
        assertEquals(kErr.code, rErr.code)
        assertEquals(kErr.retryAfterMs, rErr.retryAfterMs)

        val screen = "Tapped.\nScreen: Settings\n" + "[1] Row\n".repeat(40)
        val oaMsgs = listOf(
            JSONObject().put("role", "tool").put("tool_call_id", "1").put("content", screen),
            JSONObject().put("role", "tool").put("tool_call_id", "2").put("content", screen),
            JSONObject().put("role", "tool").put("tool_call_id", "3").put("content", screen),
        )
        assertEquals(Providers.trimToolScreensKt(oaMsgs)[0].getString("content"), Providers.trimToolScreens(oaMsgs)[0].getString("content"))

        assertEquals(Gemini.endpointKt("http://127.0.0.1:8765/"), Gemini.endpoint("http://127.0.0.1:8765/"))
        assertEquals(Gemini.endpointKt("https://evil.example/"), Gemini.endpoint("https://evil.example/"))

        val reqR = Gemini.request("sys", listOf(Gemini.userText("hi")), Tools.declarations, "gemini-3.8-flash")
        val reqK = Gemini.requestKt("sys", listOf(Gemini.userText("hi")), Tools.declarations, "gemini-3.8-flash")
        assertEquals(reqK.getJSONObject("generationConfig").toString(), reqR.getJSONObject("generationConfig").toString())

        val was = Engine.zone
        try {
            Engine.zone = ZoneId.of("Africa/Lagos")
            val now = Instant.parse("2026-11-25T10:00:00Z").toEpochMilli()
            val daily = """{"error":{"details":[{"quotaId":"GenerateRequestsPerDayPerProjectPerModel-FreeTier"}]}}"""
            assertEquals(Gemini.explainKt(429, daily, now), Gemini.explain(429, daily, now))
        } finally {
            Engine.zone = was
        }

        val okResp = JSONObject("""{"candidates":[{"content":{"role":"model","parts":[{"text":"hi"}]},"finishReason":"STOP"}]}""")
        assertEquals(Gemini.parseKt(okResp).text, Gemini.parse(okResp).text)
        assertEquals("read", RustBrain.classifyToolAccess("read_log"))
        assertEquals("write", RustBrain.classifyToolAccess("tap"))
    }

    @Test
    fun perProviderSwitchRoutesOnlySelectedProviderToKotlin() {
        RustBrain.setUseKotlin("openai", true)
        assertFalse(RustBrain.useRust("openai"))
        assertTrue(RustBrain.useRust("gemini"))
        var ranKt = false
        val out = RustBrain.run("openai", "test", { "rust" }, { ranKt = true; "kotlin" })
        assertTrue(ranKt)
        assertEquals("kotlin", out)
        assertEquals(1, RustBrain.switchedByProvider["openai"]?.get())
    }

    @Test
    fun geminiCallWorksOverLoopbackHttpWithoutFallbacks() {
        val srv = ServerSocket(0, 50, InetAddress.getByName("127.0.0.1"))
        val status = AtomicInteger(200)
        val body = AtomicReference("""{"candidates":[{"content":{"role":"model","parts":[{"text":"Loopback OK"}]},"finishReason":"STOP"}]}""")
        val worker = Thread {
            while (!srv.isClosed) {
                val sock = try { srv.accept() } catch (_: Exception) { break }
                sock.use { so ->
                    val inp = so.getInputStream().buffered()
                    fun line(): String {
                        val b = StringBuilder()
                        while (true) {
                            val c = inp.read()
                            if (c < 0 || c == '\n'.code) break
                            if (c != '\r'.code) b.append(c.toChar())
                        }
                        return b.toString()
                    }
                    val first = line().split(" ")
                    if (first.size < 2) return@use
                    val headers = mutableMapOf<String, String>()
                    while (true) {
                        val l = line()
                        if (l.isEmpty()) break
                        headers[l.substringBefore(":").trim().lowercase()] = l.substringAfter(":").trim()
                    }
                    val n = headers["content-length"]?.toIntOrNull() ?: 0
                    val raw = ByteArray(n)
                    var got = 0
                    while (got < n) {
                        val r = inp.read(raw, got, n - got)
                        if (r < 0) break
                        got += r
                    }
                    val bytes = body.get().toByteArray(Charsets.UTF_8)
                    val head = "HTTP/1.1 ${status.get()} X\r\nContent-Type: application/json\r\nContent-Length: ${bytes.size}\r\nConnection: close\r\n\r\n"
                        .toByteArray(Charsets.US_ASCII)
                    so.getOutputStream().apply {
                        write(head)
                        write(bytes)
                        flush()
                    }
                }
            }
        }.apply { isDaemon = true; start() }
        try {
            val base = "http://127.0.0.1:${srv.localPort}/v1beta/models/"
            val req = Gemini.request("sys", listOf(Gemini.userText("hi")), JSONArray(), "gemini-3.8-flash")

            val ok = Gemini.call("fake-key", "gemini-3.8-flash", req, base)
            assertEquals("Loopback OK", ok.text)

            status.set(429)
            body.set("""{"error":{"message":"limit","details":[{"retryDelay":"37s"}]}}""")
            try { Gemini.call("fake-key", "gemini-3.8-flash", req, base); fail("expected 429") }
            catch (f: Gemini.Failure) { assertEquals(429, f.code); assertEquals(37_000L, f.retryAfterMs) }

            status.set(400)
            body.set("""{"error":{"message":"API key not valid: AIzaSyLeaked12345"}}""")
            try { Gemini.call("fake-key", "gemini-3.8-flash", req, base); fail("expected 400") }
            catch (f: Gemini.Failure) { assertEquals(400, f.code); assertFalse(f.message!!.contains("AIzaSyLeaked12345")) }

            status.set(503)
            body.set("""{"error":{"message":"overloaded"}}""")
            try { Gemini.call("fake-key", "gemini-3.8-flash", req, base); fail("expected 503") }
            catch (f: Gemini.Failure) { assertEquals(503, f.code) }

            status.set(200)
            body.set("{cut-off")
            try { Gemini.call("fake-key", "gemini-3.8-flash", req, base); fail("expected malformed") }
            catch (f: Gemini.Failure) { assertTrue(f.message!!.contains("unreadable")) }
        } finally {
            srv.close()
            worker.join(2_000)
        }
    }
}
