package com.anjy.atlas

import com.anjy.atlas.core.Engine
import com.sun.net.httpserver.HttpServer
import org.json.JSONArray
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Before
import org.junit.Test
import java.net.InetSocketAddress
import java.time.Instant
import java.time.ZoneId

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
        val server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
        var status = 200
        var body = """{"candidates":[{"content":{"role":"model","parts":[{"text":"Loopback OK"}]},"finishReason":"STOP"}]}"""
        server.createContext("/") { ex ->
            ex.requestBody.use { it.readBytes() }
            val bytes = body.toByteArray(Charsets.UTF_8)
            ex.responseHeaders.add("Content-Type", "application/json")
            ex.responseHeaders.add("Connection", "close")
            ex.sendResponseHeaders(status, bytes.size.toLong())
            ex.responseBody.use { it.write(bytes) }
        }
        server.start()
        try {
            val base = "http://127.0.0.1:${server.address.port}/v1beta/models/"
            val req = Gemini.request("sys", listOf(Gemini.userText("hi")), JSONArray(), "gemini-3.8-flash")

            val ok = Gemini.call("fake-key", "gemini-3.8-flash", req, base)
            assertEquals("Loopback OK", ok.text)

            status = 429
            body = """{"error":{"message":"limit","details":[{"retryDelay":"37s"}]}}"""
            try { Gemini.call("fake-key", "gemini-3.8-flash", req, base); fail("expected 429") }
            catch (f: Gemini.Failure) { assertEquals(429, f.code); assertEquals(37_000L, f.retryAfterMs) }

            status = 400
            body = """{"error":{"message":"API key not valid: AIzaSyLeaked12345"}}"""
            try { Gemini.call("fake-key", "gemini-3.8-flash", req, base); fail("expected 400") }
            catch (f: Gemini.Failure) { assertEquals(400, f.code); assertFalse(f.message!!.contains("AIzaSyLeaked12345")) }

            status = 503
            body = """{"error":{"message":"overloaded"}}"""
            try { Gemini.call("fake-key", "gemini-3.8-flash", req, base); fail("expected 503") }
            catch (f: Gemini.Failure) { assertEquals(503, f.code) }

            status = 200
            body = "{cut-off"
            try { Gemini.call("fake-key", "gemini-3.8-flash", req, base); fail("expected malformed") }
            catch (f: Gemini.Failure) { assertTrue(f.message!!.contains("unreadable")) }
        } finally {
            server.stop(0)
        }
    }
}
