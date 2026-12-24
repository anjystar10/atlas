package com.anjy.atlas

import android.content.SharedPreferences
import com.anjy.atlas.core.Engine
import com.anjy.atlas.rust.BrainException
import com.anjy.atlas.rust.BrainTurn
import kotlinx.coroutines.runBlocking
import org.json.JSONArray
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Before
import org.junit.Test
import java.io.File
import java.net.InetAddress
import java.net.ServerSocket
import java.time.Instant
import java.time.ZoneId
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicReference

/**
 * Differential parity, failover, switch-isolation, and loopback HTTP tests for [RustBrain] calling `atlas-brain`
 * through UniFFI.
 *
 * Covers `P3-R3`, `P3-R4`, `P3-R5`, `P3-R6`, `P3-R11`, `P3-R12`, `P3-R13`, and `P3-R15`.
 */
class RustBrainTest {
    @Before
    fun reset() {
        RustCore.forceKotlin = false
        RustCore.fallbacks.set(0)
        RustBrain.allowed = true
        RustBrain.clearOverrides()
        RustBrain.resetCounters()
    }

    @After
    fun noUnexpectedFallbacks() {
        RustBrain.allowed = false   // as the app has it until he turns it on
        RustBrain.clearOverrides()
        assertEquals("Unexpected RustBrain fallbacks", 0, RustBrain.fallbacks.get())
        assertEquals("Unexpected RustCore fallbacks", 0, RustCore.fallbacks.get())
    }

    private fun loadStubFixtures(): JSONObject {
        val f = listOf(
            File("../tools/brain-stub-fixtures.json"),
            File("tools/brain-stub-fixtures.json"),
        ).firstOrNull { it.exists() } ?: error("tools/brain-stub-fixtures.json not found")
        return JSONObject(f.readText(Charsets.UTF_8))
    }

    private fun assertJsonEquals(expected: Any?, actual: Any?, path: String = "$") {
        when {
            expected == null || expected === JSONObject.NULL ->
                assertTrue("$path expected null but got $actual", actual == null || actual === JSONObject.NULL)
            expected is JSONObject -> {
                assertTrue("$path expected object but got $actual", actual is JSONObject)
                val a = actual as JSONObject
                val ek = expected.keys().asSequence().toSet()
                val ak = a.keys().asSequence().toSet()
                assertEquals("$path keys", ek, ak)
                for (k in ek) assertJsonEquals(expected.get(k), a.get(k), "$path.$k")
            }
            expected is JSONArray -> {
                assertTrue("$path expected array but got $actual", actual is JSONArray)
                val a = actual as JSONArray
                assertEquals("$path length", expected.length(), a.length())
                for (i in 0 until expected.length()) assertJsonEquals(expected.get(i), a.get(i), "$path[$i]")
            }
            expected is Number && actual is Number ->
                assertEquals("$path number", expected.toDouble(), actual.toDouble(), 0.0)
            else -> assertEquals(path, expected, actual)
        }
    }

    private fun assertTurnEquals(expected: Gemini.Turn, actual: Gemini.Turn, label: String) {
        assertEquals("$label text", expected.text, actual.text)
        assertEquals("$label finish", expected.finish, actual.finish)
        assertEquals("$label calls.size", expected.calls.size, actual.calls.size)
        for (i in expected.calls.indices) {
            assertEquals("$label calls[$i].name", expected.calls[i].name, actual.calls[i].name)
            assertEquals("$label calls[$i].id", expected.calls[i].id, actual.calls[i].id)
            assertJsonEquals(expected.calls[i].args, actual.calls[i].args, "$label.calls[$i].args")
        }
        assertJsonEquals(expected.content, actual.content, "$label.content")
    }

    private fun assertFailureEquals(expected: Gemini.Failure, actual: Gemini.Failure, label: String) {
        assertEquals("$label code", expected.code, actual.code)
        assertEquals("$label offline", expected.offline, actual.offline)
        assertEquals("$label retryAfterMs", expected.retryAfterMs, actual.retryAfterMs)
        assertEquals("$label message", expected.message, actual.message)
    }

    private class LoopbackServer(val handler: (Map<String, String>) -> Triple<Int, String, String>) : AutoCloseable {
        val srv = ServerSocket(0, 50, InetAddress.getByName("127.0.0.1"))
        val port get() = srv.localPort
        val seenKeys = mutableListOf<String>()
        private val worker = Thread {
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
                    val k = headers["x-goog-api-key"] ?: headers["x-api-key"] ?: headers["authorization"]?.removePrefix("Bearer ") ?: ""
                    synchronized(seenKeys) { seenKeys.add(k) }
                    val (code, ctype, body) = handler(headers)
                    val bytes = body.toByteArray(Charsets.UTF_8)
                    val head = "HTTP/1.1 $code X\r\nContent-Type: $ctype\r\nContent-Length: ${bytes.size}\r\nConnection: close\r\n\r\n"
                        .toByteArray(Charsets.US_ASCII)
                    so.getOutputStream().apply {
                        write(head)
                        write(bytes)
                        flush()
                    }
                }
            }
        }.apply { isDaemon = true; start() }

        override fun close() {
            srv.close()
            worker.join(2_000)
        }
    }

    @Test
    fun keyRouterAndBroaderScrubMatchKotlin() {
        assertEquals(KeyRouter.causeKt(400, false, "API key expired"), KeyRouter.cause(400, false, "API key expired"))
        assertEquals(KeyRouter.causeKt(400, false, "press_key failed"), KeyRouter.cause(400, false, "press_key failed"))
        assertEquals(KeyRouter.causeKt(529, false, ""), KeyRouter.cause(529, false, ""))
        assertEquals(KeyRouter.causeKt(0, true, "offline"), KeyRouter.cause(0, true, "offline"))
        assertEquals(KeyRouter.keyProblemKt("That Gemini key isn't valid."), KeyRouter.keyProblem("That Gemini key isn't valid."))
        assertEquals(KeyRouter.keyProblemKt("missing keywords"), KeyRouter.keyProblem("missing keywords"))
        assertEquals(KeyRouter.retryHintKt("Please try again in 1m30s", null), KeyRouter.retryHint("Please try again in 1m30s", null))
        assertEquals(KeyRouter.retryHintKt("try again in\n20s", null), KeyRouter.retryHint("try again in\n20s", null))
        assertEquals(KeyRouter.retryHintKt("{}", "8"), KeyRouter.retryHint("{}", "8"))
        assertEquals(KeyRouter.retryHintKt("retry after 500ms", null), KeyRouter.retryHint("retry after 500ms", null))
        val dailyBody = """{"error":{"details":[{"quotaId":"GenerateRequestsPerDayPerProjectPerModel-FreeTier"}]}}"""
        val now = Instant.parse("2026-11-25T10:00:00Z").toEpochMilli()
        assertEquals(KeyRouter.dailyResetMsKt(dailyBody, now), KeyRouter.dailyResetMs(dailyBody, now))
        assertEquals(KeyRouter.waitForKt(Gemini.Failure("x", code = 429, retryAfterMs = 12_000), 1), KeyRouter.waitFor(Gemini.Failure("x", code = 429, retryAfterMs = 12_000), 1))

        // P3-R5: Rust scrubKeys uses atlas_core::scrub (intentionally broader than Kotlin KEY_SHAPED).
        assertFalse(KeyRouter.scrubKeys("bad AIzaSyFakeKey12345").contains("AIzaSyFakeKey12345"))
        assertFalse(KeyRouter.scrubKeys("Authorization: Bearer eyJhbGciOiJIUzI1NiJ9.aaa.bbb").contains("eyJhbGciOiJIUzI1NiJ9"))
        assertFalse(KeyRouter.scrubKeys("x-api-key: sk-ant-secret-9999").contains("sk-ant-secret-9999"))
        assertFalse(KeyRouter.scrubKeys("https://example.com?key=AIzaSyQuerySecret123").contains("AIzaSyQuerySecret123"))
    }

    @Test
    fun providersToolsAndGeminiMatchKotlinFully() {
        assertEquals(Providers.guessKt("AIzaSy123"), Providers.guess("AIzaSy123"))
        assertEquals(Providers.guessKt("sk-ant-123"), Providers.guess("sk-ant-123"))
        assertEquals(Providers.keyTargetKt("sk-123", "deepseek"), Providers.keyTarget("sk-123", "deepseek"))
        assertEquals(Providers.keyTargetKt("sk-proj-123", "anthropic"), Providers.keyTarget("sk-proj-123", "anthropic"))

        // P3-R5: full JSON equality on openAiTools & anthropicTools over real Tools.declarations
        assertJsonEquals(Providers.openAiToolsKt(Tools.declarations), Providers.openAiTools(Tools.declarations), "openAiTools")
        assertJsonEquals(Providers.anthropicToolsKt(Tools.declarations), Providers.anthropicTools(Tools.declarations), "anthropicTools")

        // P3-R12 (H12): duplicate declarations preserved & null parameters -> empty object schema
        val dupDecls = JSONArray("""[{"name":"dup","description":"first","parameters":null},{"name":"dup","description":"second"}]""")
        assertJsonEquals(Providers.openAiToolsKt(dupDecls), Providers.openAiTools(dupDecls), "dupOpenAiTools")
        assertJsonEquals(Providers.anthropicToolsKt(dupDecls), Providers.anthropicTools(dupDecls), "dupAnthropicTools")

        assertEquals(Providers.explainKt("Groq", 400, """{"error":{"message":"invalid api token"}}"""), Providers.explain("Groq", 400, """{"error":{"message":"invalid api token"}}"""))
        assertEquals(Providers.explainKt("Groq", 401, """{"error":{"message":"   "}}"""), Providers.explain("Groq", 401, """{"error":{"message":"   "}}"""))

        // P3-R5 & P3-R13: full Failure equality on bodyError including string & float codes
        for (bodyErrStr in listOf(
            """{"error":{"code":429,"message":"Rate limited. Please try again in 20s."}}""",
            """{"error":{"code":"429","message":"limit"}}""",
            """{"error":{"code":429.0,"message":"limit"}}""",
        )) {
            val bodyErrJson = JSONObject(bodyErrStr)
            assertFailureEquals(
                Providers.bodyErrorKt("OpenRouter", bodyErrJson)!!,
                Providers.bodyError("OpenRouter", bodyErrJson)!!,
                "bodyError($bodyErrStr)"
            )
        }

        // P3-R11 (H5): Cyrillic UTF-16 boundary & long ASCII trim parity
        val cyrillic = "Ok\n" + "П".repeat(175)
        val asciiLong = "Tapped.\nScreen: Settings\n" + "[1] Row\n".repeat(40)
        for (sample in listOf(cyrillic, asciiLong)) {
            val oaMsgs = listOf(
                JSONObject().put("role", "tool").put("tool_call_id", "1").put("content", sample),
                JSONObject().put("role", "tool").put("tool_call_id", "2").put("content", sample),
                JSONObject().put("role", "tool").put("tool_call_id", "3").put("content", sample),
            )
            assertJsonEquals(Providers.trimToolScreensKt(oaMsgs)[0], Providers.trimToolScreens(oaMsgs)[0], "trimToolScreens")
            val gMsgs = listOf(
                JSONObject().put("role", "user").put("parts", JSONArray().put(JSONObject().put("functionResponse", JSONObject().put("name", "read_screen").put("response", JSONObject().put("result", sample))))),
                JSONObject().put("role", "user").put("parts", JSONArray().put(JSONObject().put("functionResponse", JSONObject().put("name", "read_screen").put("response", JSONObject().put("result", sample))))),
                JSONObject().put("role", "user").put("parts", JSONArray().put(JSONObject().put("functionResponse", JSONObject().put("name", "read_screen").put("response", JSONObject().put("result", sample))))),
            )
            assertJsonEquals(Gemini.trimScreensKt(gMsgs)[0], Gemini.trimScreens(gMsgs)[0], "geminiTrimScreens")
        }

        assertEquals(Gemini.endpointKt("http://127.0.0.1:8765/"), Gemini.endpoint("http://127.0.0.1:8765/"))
        assertEquals(Gemini.endpointKt("https://evil.example/"), Gemini.endpoint("https://evil.example/"))

        // P3-R5: full JSON equality on Gemini.request
        val reqR = Gemini.request("sys", listOf(Gemini.userText("hi")), Tools.declarations, "gemini-3.8-flash")
        val reqK = Gemini.requestKt("sys", listOf(Gemini.userText("hi")), Tools.declarations, "gemini-3.8-flash")
        assertJsonEquals(reqK, reqR, "Gemini.request")

        val was = Engine.zone
        try {
            Engine.zone = ZoneId.of("Africa/Lagos")
            val now = Instant.parse("2026-11-25T10:00:00Z").toEpochMilli()
            val daily = """{"error":{"details":[{"quotaId":"GenerateRequestsPerDayPerProjectPerModel-FreeTier"}]}}"""
            assertEquals(Gemini.explainKt(429, daily, now), Gemini.explain(429, daily, now))
            assertEquals(Gemini.explainKt(400, """{"message":"top-level"}""", now), Gemini.explain(400, """{"message":"top-level"}""", now))
        } finally {
            Engine.zone = was
        }

        // P3-R5 & P3-R13: full Turn equality on Gemini.parse including thoughtSignature & null functionCall skip
        for (bodyStr in listOf(
            """{"candidates":[{"content":{"role":"model","parts":[{"text":"thinking","thought":true},{"functionCall":{"name":"open_app","args":{"name":"Settings"},"id":"c1"},"thoughtSignature":"SIG-1"},{"text":"hi"}]},"finishReason":"STOP"}]}""",
            """{"candidates":[{"content":{"role":"model","parts":[{"functionCall":null},{"text":"ok"}]},"finishReason":"STOP"}]}""",
        )) {
            val resp = JSONObject(bodyStr)
            assertTurnEquals(Gemini.parseKt(resp), Gemini.parse(resp), "Gemini.parse")
        }

        assertEquals("read", RustBrain.classifyToolAccess("read_log"))
        assertEquals("read", RustBrain.classifyToolAccess("calendar_events"))
        assertEquals("read", RustBrain.classifyToolAccess("about_atlas"))
        assertEquals("write", RustBrain.classifyToolAccess("calendar_add"))
        assertEquals("write", RustBrain.classifyToolAccess("tap"))
        assertEquals("write", RustBrain.classifyToolAccess("spawn_agent"))
        assertEquals("write", RustBrain.classifyToolAccess("delegate"))
        assertEquals("write", RustBrain.classifyToolAccess("bot_remember"))
        assertEquals("write", RustBrain.classifyToolAccess("bot_forget"))
        assertEquals("write", RustBrain.classifyToolAccess("trade_stop_all"))
        assertEquals("write", RustBrain.classifyToolAccess("finish"))
        assertEquals("write", RustBrain.classifyToolAccess("wait_for_helpers"))
        assertEquals("write", RustBrain.classifyToolAccess("verdict"))
        assertEquals("write", RustBrain.classifyToolAccess("mcp__demo__ping"))
        assertEquals("write", RustBrain.classifyToolAccess("unknown_tool"))
    }

    @Test
    fun perProviderSwitchCausesZeroRustEntriesAcrossWholePath() {
        val status = AtomicInteger(401)
        val body = AtomicReference("""{"error":{"message":"invalid api key"}}""")
        LoopbackServer {
            Triple(status.get(), "application/json", body.get())
        }.use { srv ->
            val groq = Providers.builtIn.first { it.id == "groq" }
            val base = "http://127.0.0.1:${srv.port}/v1"
            RustBrain.setUseKotlin("groq", true)
            RustBrain.resetCounters()
            assertFalse(RustBrain.useRust("groq"))
            assertTrue(RustBrain.useRust("gemini"))

            val sess = Providers.OpenAiSession("fake-key", groq.defaultModel, base, groq, emptyList(), "hi")
            try {
                runBlocking {
                    val pool = object : KeyRouter.Pool {
                        override fun readyKey(id: String, except: String): String? = null
                        override fun rest(id: String, key: String, code: Int, problem: String, waitMs: Long) {}
                        override fun worked(id: String, key: String) {}
                        override fun fallback(except: String): Providers.Provider? = null
                        override val dontSwitch: Boolean = false
                    }
                    KeyRouter.run(pool, groq, { sess.key }, { sess.key = it }, {}, {}) { sess.call("sys") }
                }
                fail("expected 401")
            } catch (f: Gemini.Failure) {
                assertEquals(401, f.code)
            }
            // P3-R4: with groq switched to Kotlin, ZERO Rust functions were entered.
            assertEquals("Switched provider must never enter Rust", 0, RustBrain.rustEntries.get())
            assertTrue((RustBrain.switchedByProvider["groq"]?.get() ?: 0) >= 1)
        }
    }

    @Test
    fun differentialLoopbackMatchesKotlinAcrossAllThreeDialectsAndModes() {
        val fixtures = loadStubFixtures()
        val styles = fixtures.getJSONObject("styles")
        val status = AtomicInteger(200)
        val ctype = AtomicReference("application/json")
        val body = AtomicReference("")
        val wasZone = Engine.zone
        Engine.zone = ZoneId.of("Africa/Lagos")
        try {
            LoopbackServer {
                Triple(status.get(), ctype.get(), body.get())
            }.use { srv ->
                val modes = listOf("ok", "md", "long", "429", "500", "503", "400key", "403", "html502", "malformed", "empty", "maxtokens", "tool")
                val providers = listOf(
                    "gemini" to Providers.builtIn.first { it.id == "gemini" },
                    "openai" to Providers.builtIn.first { it.id == "openai" },
                    "anthropic" to Providers.builtIn.first { it.id == "anthropic" },
                )
                for ((styleKey, p) in providers) {
                    val styleObj = styles.getJSONObject(styleKey)
                    val base = if (styleKey == "gemini") "http://127.0.0.1:${srv.port}/v1beta/models/" else "http://127.0.0.1:${srv.port}/v1"
                    for (mode in modes) {
                        val entry = styleObj.getJSONObject(mode)
                        status.set(entry.getInt("status"))
                        ctype.set(entry.getString("content_type"))
                        body.set(entry.getString("body"))

                        fun invoke(): Result<Gemini.Turn> = try {
                            val s: Providers.Session = when (styleKey) {
                                "gemini" -> Providers.GeminiSession("fake-key", p.defaultModel, base, emptyList(), "hi")
                                "anthropic" -> Providers.AnthropicSession("fake-key", p.defaultModel, base, emptyList(), "hi")
                                else -> Providers.OpenAiSession("fake-key", p.defaultModel, base, p, emptyList(), "hi")
                            }
                            Result.success(s.call("sys"))
                        } catch (f: Gemini.Failure) {
                            Result.failure(f)
                        }

                        RustBrain.setUseKotlin(p.id, false)
                        val rustRes = invoke()
                        RustBrain.setUseKotlin(p.id, true)
                        val ktRes = invoke()
                        RustBrain.setUseKotlin(p.id, false)

                        assertEquals("$styleKey/$mode success?", ktRes.isSuccess, rustRes.isSuccess)
                        if (ktRes.isSuccess) {
                            assertTurnEquals(ktRes.getOrThrow(), rustRes.getOrThrow(), "$styleKey/$mode")
                        } else {
                            assertFailureEquals(
                                ktRes.exceptionOrNull() as Gemini.Failure,
                                rustRes.exceptionOrNull() as Gemini.Failure,
                                "$styleKey/$mode"
                            )
                        }
                    }
                }

                // P3-R3 (H4): OpenAI tool arguments sent as JSON object
                status.set(200)
                ctype.set("application/json")
                body.set("""{"choices":[{"finish_reason":"tool_calls","message":{"role":"assistant","content":null,"tool_calls":[{"id":"c1","function":{"name":"open_app","arguments":{"name":"Settings"}}}]}}]}""")
                val openai = Providers.builtIn.first { it.id == "openai" }
                val base = "http://127.0.0.1:${srv.port}/v1"
                RustBrain.setUseKotlin("openai", false)
                val tR = Providers.OpenAiSession("fake", openai.defaultModel, base, openai, emptyList(), "hi").call("sys")
                RustBrain.setUseKotlin("openai", true)
                val tK = Providers.OpenAiSession("fake", openai.defaultModel, base, openai, emptyList(), "hi").call("sys")
                RustBrain.setUseKotlin("openai", false)
                assertTurnEquals(tK, tR, "openai/object-args")
                assertEquals("Settings", tR.calls[0].args.getString("name"))
            }
        } finally {
            Engine.zone = wasZone
        }
    }

    @Test
    fun keyRouterRunFailoverMatchesKotlinForDeadAndDailyKeys_p3r6() {
        val gemini = Providers.builtIn.first { it.id == "gemini" }
        val cases = listOf(
            Triple("400key", 400, """{"error":{"message":"API key not valid. Please pass a valid API key."}}"""),
            Triple("401", 401, """{"error":{"message":"unauthorized"}}"""),
            Triple("402", 402, """{"error":{"message":"no credit"}}"""),
            Triple("403", 403, """{"error":{"message":"forbidden"}}"""),
            Triple("daily429", 429, """{"error":{"code":429,"message":"quota","details":[{"quotaId":"GenerateRequestsPerDayPerProjectPerModel-FreeTier"},{"retryDelay":"1s"}]}}"""),
        )

        for ((label, badCode, badBody) in cases) {
            fun runWith(useKotlin: Boolean): Pair<String, List<Triple<String, Int, Boolean>>> {
                RustBrain.setUseKotlin("gemini", useKotlin)
                val rested = mutableListOf<Triple<String, Int, Boolean>>()
                val keys = listOf("dead-key", "good-key")
                val pool = object : KeyRouter.Pool {
                    override fun readyKey(id: String, except: String): String? = keys.firstOrNull { it != except }
                    override fun rest(id: String, key: String, code: Int, problem: String, waitMs: Long) {
                        rested.add(Triple(key, code, waitMs >= 60_000L))
                    }
                    override fun worked(id: String, key: String) {}
                    override fun fallback(except: String): Providers.Provider? = null
                    override val dontSwitch: Boolean = false
                }
                LoopbackServer { headers ->
                    val k = headers["x-goog-api-key"] ?: ""
                    if (k == "dead-key") {
                        Triple(badCode, "application/json", badBody)
                    } else {
                        Triple(200, "application/json", """{"candidates":[{"content":{"role":"model","parts":[{"text":"Second key ok"}]},"finishReason":"STOP"}]}""")
                    }
                }.use { srv ->
                    val base = "http://127.0.0.1:${srv.port}/v1beta/models/"
                    val sess = Providers.GeminiSession("dead-key", gemini.defaultModel, base, emptyList(), "hi")
                    val turn = runBlocking {
                        KeyRouter.run(pool, gemini, { sess.key }, { sess.key = it }, {}, {}) { sess.call("sys") }
                    }
                    return turn.text to rested
                }
            }

            val rustRes = runWith(false)
            val ktRes = runWith(true)
            RustBrain.setUseKotlin("gemini", false)
            assertEquals("$label reply", "Second key ok", rustRes.first)
            assertEquals("$label matches kotlin", ktRes, rustRes)
            assertEquals("$label rested count", 1, rustRes.second.size)
            assertEquals("$label rested code", badCode, rustRes.second[0].second)
            if (label == "daily429") {
                assertTrue("$label daily wait must be > 60 s", rustRes.second[0].third)
            }
        }
    }

    private class FakeSharedPreferences : SharedPreferences {
        private val data = LinkedHashMap<String, Any?>()

        override fun getAll(): MutableMap<String, *> = LinkedHashMap(data)
        override fun getString(key: String?, defValue: String?): String? = data[key] as? String ?: defValue
        @Suppress("UNCHECKED_CAST")
        override fun getStringSet(key: String?, defValues: MutableSet<String>?): MutableSet<String>? =
            (data[key] as? Set<String>)?.toMutableSet() ?: defValues
        override fun getInt(key: String?, defValue: Int): Int = data[key] as? Int ?: defValue
        override fun getLong(key: String?, defValue: Long): Long = data[key] as? Long ?: defValue
        override fun getFloat(key: String?, defValue: Float): Float = data[key] as? Float ?: defValue
        override fun getBoolean(key: String?, defValue: Boolean): Boolean = data[key] as? Boolean ?: defValue
        override fun contains(key: String?): Boolean = data.containsKey(key)
        override fun edit(): SharedPreferences.Editor = EditorImpl()
        override fun registerOnSharedPreferenceChangeListener(listener: SharedPreferences.OnSharedPreferenceChangeListener?) {}
        override fun unregisterOnSharedPreferenceChangeListener(listener: SharedPreferences.OnSharedPreferenceChangeListener?) {}

        private inner class EditorImpl : SharedPreferences.Editor {
            private val pending = LinkedHashMap<String, Any?>()
            private var clearAll = false

            override fun putString(key: String?, value: String?) = apply { if (key != null) pending[key] = value }
            override fun putStringSet(key: String?, values: MutableSet<String>?) = apply {
                if (key != null) pending[key] = values?.toSet()
            }
            override fun putInt(key: String?, value: Int) = apply { if (key != null) pending[key] = value }
            override fun putLong(key: String?, value: Long) = apply { if (key != null) pending[key] = value }
            override fun putFloat(key: String?, value: Float) = apply { if (key != null) pending[key] = value }
            override fun putBoolean(key: String?, value: Boolean) = apply { if (key != null) pending[key] = value }
            override fun remove(key: String?) = apply { if (key != null) pending[key] = REMOVED }
            override fun clear() = apply { clearAll = true }
            override fun commit(): Boolean {
                apply()
                return true
            }
            override fun apply() {
                if (clearAll) data.clear()
                for ((k, v) in pending) {
                    if (v === REMOVED) data.remove(k) else data[k] = v
                }
            }
        }

        private companion object {
            val REMOVED = Any()
        }
    }

    @Test
    fun refusedConnectionReportsCouldntReachNotNoInternet_p3r17() {
        val srv = ServerSocket(0, 1, InetAddress.getByName("127.0.0.1"))
        val closedPort = srv.localPort
        srv.close()

        val providers = listOf(
            "gemini" to Providers.builtIn.first { it.id == "gemini" },
            "openai" to Providers.builtIn.first { it.id == "openai" },
            "anthropic" to Providers.builtIn.first { it.id == "anthropic" },
        )
        for ((styleKey, p) in providers) {
            val base = if (styleKey == "gemini") {
                "http://127.0.0.1:$closedPort/v1beta/models/"
            } else {
                "http://127.0.0.1:$closedPort/v1"
            }
            fun runOnce(useKotlin: Boolean): Gemini.Failure {
                RustBrain.setUseKotlin(p.id, useKotlin)
                val s: Providers.Session = when (styleKey) {
                    "gemini" -> Providers.GeminiSession("fake-key", p.defaultModel, base, emptyList(), "hi")
                    "anthropic" -> Providers.AnthropicSession("fake-key", p.defaultModel, base, emptyList(), "hi")
                    else -> Providers.OpenAiSession("fake-key", p.defaultModel, base, p, emptyList(), "hi")
                }
                return try {
                    s.call("sys")
                    throw AssertionError("$styleKey (kotlin=$useKotlin) unexpectedly succeeded")
                } catch (f: Gemini.Failure) {
                    f
                } finally {
                    RustBrain.setUseKotlin(p.id, false)
                }
            }
            val rustErr = runOnce(false)
            val ktErr = runOnce(true)
            assertEquals("$styleKey code", 0, rustErr.code)
            assertEquals("$styleKey offline", ktErr.offline, rustErr.offline)
            assertTrue("$styleKey offline true", rustErr.offline)
            assertEquals("$styleKey retryAfterMs", 0L, rustErr.retryAfterMs)
            assertEquals("$styleKey: no connection, so Kotlin tried too and says why (P3-R19)", ktErr.message, rustErr.message)
            assertTrue("$styleKey kt msg prefix", (ktErr.message ?: "").startsWith("Couldn't reach "))
        }
    }

    @Test
    fun notSentPanickedAndPostSendFailuresNeverDoubleSend_p3r15_p3r18() {
        val openai = Providers.builtIn.first { it.id == "openai" }
        val status = AtomicInteger(200)
        val body = AtomicReference("{cut")
        try {
            LoopbackServer {
                Triple(status.get(), "application/json", body.get())
            }.use { srv ->
                val base = "http://127.0.0.1:${srv.port}/v1"

                // 1) Post-send HTTP 200 malformed body and HTTP 500: strictly 1 HTTP request, 0 fallbacks.
                for ((code, payload) in listOf(200 to "{cut", 500 to """{"error":{"message":"boom"}}""")) {
                    status.set(code)
                    body.set(payload)
                    srv.seenKeys.clear()
                    RustBrain.resetCounters()
                    RustCore.fallbacks.set(0)
                    try {
                        Providers.OpenAiSession("fake", openai.defaultModel, base, openai, emptyList(), "hi").call("sys")
                        fail("expected failure for HTTP $code")
                    } catch (_: Gemini.Failure) {
                        // expected
                    }
                    assertEquals("HTTP $code must send exactly once", 1, srv.seenKeys.size)
                    assertEquals("HTTP $code must not record fallback", 0, RustBrain.fallbacks.get())
                }

                // 2) Real UniFFI BrainException.NotSent (unknown style): 0 Rust sends, 1 counted fallback, Kotlin called once.
                status.set(200)
                body.set("""{"choices":[{"finish_reason":"stop","message":{"role":"assistant","content":"from kotlin"}}]}""")
                srv.seenKeys.clear()
                RustBrain.resetCounters()
                RustCore.fallbacks.set(0)
                val notSentTurn = RustBrain.callTurn(
                    style = "unknown_dialect",
                    providerId = "openai",
                    serviceName = "OpenAI",
                    apiKey = "fake",
                    model = openai.defaultModel,
                    baseUrl = base,
                    system = "sys",
                    messages = emptyList(),
                    tools = JSONArray(),
                ) {
                    Providers.OpenAiSession("fake", openai.defaultModel, base, openai, emptyList(), "hi").let { s ->
                        RustBrain.setUseKotlin("openai", true)
                        try { s.call("sys") } finally { RustBrain.setUseKotlin("openai", false) }
                    }
                }
                assertEquals("from kotlin", notSentTurn.text)
                assertEquals("NotSent falls back to 1 Kotlin send", 1, srv.seenKeys.size)
                assertEquals("NotSent increments fallbacks", 1, RustBrain.fallbacks.get())

                // 3) Post-send toTurn decode failure: 1 send, kotlin() never runs, 1 counted fallback.
                srv.seenKeys.clear()
                RustBrain.resetCounters()
                RustCore.fallbacks.set(0)
                val kotlinCallsDecode = AtomicInteger(0)
                try {
                    RustBrain.callTurnWith(
                        style = "openai",
                        providerId = "openai",
                        serviceName = "OpenAI",
                        apiKey = "fake",
                        model = openai.defaultModel,
                        baseUrl = base,
                        system = "sys",
                        messages = emptyList(),
                        tools = JSONArray(),
                        callRust = {
                            srv.seenKeys.add("rust-sent")
                            BrainTurn(rawContentJson = "{bad-json", text = "ok", calls = emptyList(), finishReason = "stop")
                        },
                        kotlin = {
                            kotlinCallsDecode.incrementAndGet()
                            throw AssertionError("kotlin fallback must not run after send")
                        },
                    )
                    fail("expected decode Gemini.Failure")
                } catch (f: Gemini.Failure) {
                    assertEquals("OpenAI sent back something unreadable.", f.message)
                    assertEquals(0, f.code)
                }
                assertEquals(1, srv.seenKeys.size)
                assertEquals(0, kotlinCallsDecode.get())
                assertEquals(1, RustBrain.fallbacks.get())

                // 4) BrainException.Panicked: kotlin() never runs, 1 counted fallback, throws Gemini.Failure.
                RustBrain.resetCounters()
                RustCore.fallbacks.set(0)
                val kotlinCallsPanic = AtomicInteger(0)
                try {
                    RustBrain.callTurnWith(
                        style = "openai",
                        providerId = "openai",
                        serviceName = "OpenAI",
                        apiKey = "fake",
                        model = openai.defaultModel,
                        baseUrl = base,
                        system = "sys",
                        messages = emptyList(),
                        tools = JSONArray(),
                        callRust = { throw BrainException.Panicked("boom") },
                        kotlin = {
                            kotlinCallsPanic.incrementAndGet()
                            throw AssertionError("kotlin fallback must not run on panic")
                        },
                    )
                    fail("expected panic Gemini.Failure")
                } catch (f: Gemini.Failure) {
                    assertEquals("boom", f.message)
                    assertFalse(f.offline)
                    assertEquals(0, f.code)
                }
                assertEquals(0, kotlinCallsPanic.get())
                assertEquals(1, RustBrain.fallbacks.get())
            }
        } finally {
            // Reset intentional fallbacks so @After checks 0 unexpected fallbacks across the suite.
            RustBrain.resetCounters()
            RustCore.fallbacks.set(0)
        }
    }

    @Test
    fun storeFlagPersistenceCustomProviderAndUnknownIdValidation_p3r4_p3r18() {
        val prefs = FakeSharedPreferences()
        val knownIds = Providers.builtIn.mapTo(LinkedHashSet()) { it.id }.apply { add("c_mybox") }

        fun applyCmd(value: String): String = Self.changeBrainKotlinForTest(
            rawValue = value,
            knownIds = knownIds,
            onForceAll = { RustBrain.setForceKotlin(true, prefs) },
            onClearAll = { RustBrain.clearOverrides(prefs) },
            onSetProvider = { id, on -> RustBrain.setUseKotlin(id, on, prefs) },
        )

        val typo1 = applyCmd("gemni")
        val typo2 = applyCmd("gemni:on")
        assertTrue("typo refused: $typo1", typo1.startsWith("Error: Unknown AI service \"gemni\""))
        assertTrue("typo:on refused: $typo2", typo2.startsWith("Error: Unknown AI service \"gemni\""))
        assertTrue(RustBrain.kotlinProviderIds().isEmpty())
        assertTrue(prefs.all.isEmpty())

        assertEquals("Brain engine for groq switched to Kotlin.", applyCmd("groq"))
        assertEquals("Brain engine for c_mybox switched to Kotlin.", applyCmd("c_mybox:on"))
        assertTrue(prefs.getBoolean("brain_kotlin_groq", false))
        assertTrue(prefs.getBoolean("brain_kotlin_c_mybox", false))

        // Simulate restart in memory BEFORE custom providers are loaded: prefs still holds saved flags.
        RustBrain.clearOverrides()
        assertTrue(RustBrain.useRust("groq"))
        assertTrue(RustBrain.useRust("c_mybox"))
        RustBrain.syncFromPrefs(prefs, force = true)
        assertFalse(RustBrain.useRust("groq"))
        assertFalse(RustBrain.useRust("c_mybox"))
        assertTrue(RustBrain.useRust("gemini"))
        assertEquals(listOf("c_mybox", "groq"), RustBrain.kotlinProviderIds())

        // Persist "all" and reload across restart.
        assertEquals("Brain engine switched to Kotlin for all services.", applyCmd("all"))
        RustBrain.clearOverrides()
        RustBrain.syncFromPrefs(prefs, force = true)
        assertFalse(RustBrain.useRust("gemini"))

        // Persist "off" and verify custom provider key is cleared too.
        assertEquals("Brain engine switched back to Rust.", applyCmd("off"))
        RustBrain.clearOverrides()
        RustBrain.syncFromPrefs(prefs, force = true)
        assertTrue(RustBrain.useRust("groq"))
        assertTrue(RustBrain.useRust("c_mybox"))
        assertTrue(RustBrain.useRust("gemini"))
    }

    // ---------------------------------------------------------------- P3-R19

    /** A call through the real Rust core to [base]; Kotlin's try is [kotlin]. */
    private fun throughRust(base: String, now: Long = 1_000_000L, kotlin: () -> Gemini.Turn) =
        RustBrain.callTurn("openai", "mistral", "Mistral", "made-up-key-q7Zt4mXvB2nRk9LsWd3F", "m", base, "sys", emptyList(), JSONArray(), idleTimeoutMs = 3_000, nowMs = now, kotlin = kotlin)
    private fun turn(text: String) = Gemini.Turn(JSONObject(), text, emptyList(), "stop")
    private fun failure(run: () -> Unit): Gemini.Failure { try { run() } catch (f: Gemini.Failure) { return f }; throw AssertionError("it should have failed") }

    /** A server that takes a connection and answers it with nonsense, so TLS never starts and no request is ever sent. */
    private fun <T> brokenTls(block: (String) -> T): T = ServerSocket(0, 50, InetAddress.getByName("127.0.0.1")).use { srv ->
        Thread {
            while (true) try { srv.accept().use { s -> s.getInputStream().read(ByteArray(16)); s.getOutputStream().write("not TLS".toByteArray()) } } catch (_: Exception) { if (srv.isClosed) break }
        }.apply { isDaemon = true }.start()
        block("https://127.0.0.1:${srv.localPort}")
    }

    @Test
    fun noConnectionFromRustGoesToKotlinOnceAndCountsOnlyWhenKotlinGetsThrough_p3r19() = brokenTls { base ->
        val asked = AtomicInteger()
        assertEquals("from kotlin", throughRust(base) { asked.incrementAndGet(); turn("from kotlin") }.text)
        assertEquals(1, asked.get()); assertEquals(1, RustBrain.fallbacks.get())
        // for a while Kotlin goes first, without Rust's failing wait. That was one failure, however much he says meanwhile,
        // and what he says doesn't put off Rust's next chance (014-R7)
        val entries = RustBrain.rustEntries.get()
        for (minute in 1..9) assertEquals("again", throughRust(base, now = 1_000_000L + minute * 60_000) { turn("again") }.text)
        assertEquals(entries, RustBrain.rustEntries.get()); assertEquals(1, RustBrain.fallbacks.get())
        // ten minutes after the failure Rust is tried again
        throughRust(base, now = 1_000_000L + RustBrain.KOTLIN_FIRST_MS) { turn("later") }
        assertEquals(entries + 1, RustBrain.rustEntries.get()); assertEquals(2, RustBrain.fallbacks.get())

        // the service answered Kotlin with a refusal: Kotlin did get through
        RustBrain.resetCounters()
        assertEquals(401, failure { throughRust(base) { throw Gemini.Failure("no", code = 401) } }.code)
        assertEquals(1, RustBrain.fallbacks.get())
        // neither can connect: the phone is offline, which says nothing about Rust
        RustBrain.resetCounters()
        assertTrue(failure { throughRust(base) { throw Gemini.Failure("No internet connection.", offline = true) } }.offline)
        assertEquals(0, RustBrain.fallbacks.get())
        RustBrain.resetCounters(); RustCore.fallbacks.set(0)
    }

    @Test
    fun aRequestThatMayHaveArrivedIsNeverSentAgain_p3r19() {
        // the server takes the whole request and hangs up without a word
        ServerSocket(0, 50, InetAddress.getByName("127.0.0.1")).use { srv ->
            val got = AtomicInteger()
            Thread {
                while (true) try { srv.accept().use { s -> if (s.getInputStream().read(ByteArray(65536)) > 0) got.incrementAndGet() } } catch (_: Exception) { if (srv.isClosed) break }
            }.apply { isDaemon = true }.start()
            val f = failure { throughRust("http://127.0.0.1:${srv.localPort}") { throw AssertionError("Kotlin must not send it again") } }
            assertTrue(f.offline); assertEquals(1, got.get()); assertEquals(0, RustBrain.fallbacks.get())
        }
        // an address nobody may use stays refused, without asking Kotlin
        val f = failure { throughRust("http://192.0.2.1:9") { throw AssertionError("not for Kotlin either") } }
        assertTrue(f.message, f.message!!.contains("not permitted"))
    }

    /** P3-R20: the same shared cases as KeyEchoTest, through the live path. */
    @Test
    fun aQuotedKeyIsNotInWhatRustSays_p3r20() {
        val key = "made-up-key-q7Zt4mXvB2nRk9LsWd3F"
        for ((code, body) in listOf(401 to """{"error":{"message":"Incorrect API key provided: $key"}}""", 418 to "refused Bearer $key", 200 to """{"error":{"code":401,"message":"no such key ${key.take(20)}"}}"""))
            LoopbackServer { Triple(code, "application/json", body) }.use { srv ->
                val said = failure { throughRust("http://127.0.0.1:${srv.port}") { throw AssertionError("not Kotlin") } }.message!!
                assertTrue(said, said.contains("[key]")); for (i in 0..key.length - 6) assertFalse(said, said.contains(key.substring(i, i + 6)))
            }
    }

    @Test
    fun switchedOffNothingEntersRust_p5r10() {
        RustBrain.allowed = false
        assertEquals("from kotlin", throughRust("http://127.0.0.1:1") { turn("from kotlin") }.text)
        assertEquals("gemini", Providers.guess("AIzaMadeUp"))
        assertEquals(0, RustBrain.rustEntries.get()); assertTrue(RustBrain.switchedByProvider.isEmpty())
        assertTrue(RustBrain.status(), RustBrain.status().contains("switched off"))
    }
}
