package com.anjy.atlas

import org.json.JSONArray
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import java.io.File
import java.net.InetAddress
import java.net.ServerSocket

/**
 * A service that quotes a key back (review P3-R20): no trace of it may reach the chat, a step, the Log or logcat. The
 * rules against the cases the PC shares (tools/key-echo-fixtures.json, desktop/test/keyecho.test.mjs), then the phone's
 * own request code against a stand-in on this machine that shows the key it got.
 */
class KeyEchoTest {
    private val fx: JSONObject by lazy {
        var dir: File? = File(System.getProperty("user.dir")).absoluteFile
        while (dir != null && !File(dir, "tools/key-echo-fixtures.json").exists()) dir = dir.parentFile
        JSONObject(File(dir!!, "tools/key-echo-fixtures.json").readText())
    }
    private fun cases(k: String) = fx.getJSONArray(k).let { a -> List(a.length()) { a.getJSONObject(it) } }
    private fun strings(a: JSONArray) = List(a.length()) { a.getString(it) }
    /** A JSON value with its fields in one fixed order, to compare two of them. */
    private fun same(v: Any?): String = when (v) {
        is JSONArray -> (0 until v.length()).joinToString(",", "[", "]") { same(v.get(it)) }
        is JSONObject -> v.keys().asSequence().toList().sorted().joinToString(",", "{", "}") { "$it=${same(v.get(it))}" }
        else -> "$v"
    }
    private val key = "made-up-key-q7Zt4mXvB2nRk9LsWd3F"   // made up, and no telling shape

    @Test fun masksAsThePcDoes() { for (c in cases("mask")) assertEquals(c.getString("name"), c.getString("out"), KeyEcho.mask(c.getString("text"), strings(c.getJSONArray("secrets")))) }

    @Test fun anAnswerThatWorked() { for (c in cases("exact")) assertEquals(c.getString("out"), KeyEcho.maskExact(c.getString("text"), strings(c.getJSONArray("secrets")))) }

    @Test fun whatInARequestIsSecret() {
        for (c in cases("request")) {
            val h = c.getJSONObject("headers"); val headers = h.keys().asSequence().associateWith { h.getString(it) }
            assertEquals(c.getString("url"), strings(c.getJSONArray("out")), KeyEcho.secretsIn(c.getString("url"), headers))
        }
    }

    @Test fun whatAnOlderAtlasSaved() {
        for (c in cases("saved")) {
            val out = JSONArray(KeyEcho.cleanSaved(c.getJSONArray("file").toString(), strings(c.getJSONArray("keys"))))
            assertEquals(c.getString("name"), same(c.getJSONArray("out")), same(out))
        }
        val same = "[ {\"text\": \"nothing here\"} ]"; assertEquals(same, KeyEcho.cleanSaved(same, listOf(key)))
        assertEquals("{not json $key", KeyEcho.cleanSaved("{not json $key", listOf(key)))
    }

    // ---- a service that quotes whatever it was sent, in the way the address asks for

    private lateinit var srv: ServerSocket
    private lateinit var at: String

    @Before fun start() {
        srv = ServerSocket(0, 50, InetAddress.getByName("127.0.0.1"))
        Thread {
            while (!srv.isClosed) {
                val sock = try { srv.accept() } catch (_: Exception) { break }
                try { sock.use { so ->
                    val inp = so.getInputStream().buffered()
                    fun line(): String { val b = StringBuilder(); while (true) { val c = inp.read(); if (c < 0 || c == '\n'.code) break; if (c != '\r'.code) b.append(c.toChar()) }; return b.toString() }
                    val path = line().split(" ").getOrNull(1) ?: return@use
                    val h = mutableMapOf<String, String>()
                    while (true) { val l = line(); if (l.isEmpty()) break; h[l.substringBefore(":").trim().lowercase()] = l.substringAfter(":").trim() }
                    val raw = ByteArray(h["content-length"]?.toIntOrNull() ?: 0); var got = 0; while (got < raw.size) { val r = inp.read(raw, got, raw.size - got); if (r < 0) break; got += r }
                    val sent = h["authorization"] ?: h["x-api-key"] ?: h["x-goog-api-key"] ?: h["x-bapi-api-key"] ?: try { JSONObject(String(raw)).optString("apiKey") } catch (_: Exception) { "" }
                    val bare = sent.removePrefix("Bearer ")
                    fun err(m: String) = JSONObject().put("error", JSONObject().put("message", m)).toString()
                    val (code, out) = when {
                        "/plain" in path -> 418 to "refused $sent"
                        "/cut" in path -> 401 to err("Incorrect API key provided: ${bare.take(15)}")
                        "/inside" in path -> 200 to JSONObject().put("error", JSONObject().put("code", 401).put("message", "no such key $bare")).toString()
                        "/v5/" in path -> 200 to JSONObject().put("retCode", 10003).put("retMsg", "API key $bare is invalid").toString()
                        "/api/" in path -> 200 to JSONObject().put("success", false).put("errorMessage", "no user with key $bare").toString()
                        else -> 401 to err("long words before it ".repeat(6) + "Incorrect API key provided: $bare")
                    }
                    val b = out.toByteArray()
                    so.getOutputStream().apply { write("HTTP/1.1 $code X\r\nContent-Type: application/json\r\nContent-Length: ${b.size}\r\nConnection: close\r\n\r\n".toByteArray()); write(b); flush() }
                } } catch (_: Exception) {}
            }
        }.apply { isDaemon = true }.start()
        at = "http://127.0.0.1:${srv.localPort}"
    }
    @After fun stop() { srv.close() }

    private fun clean(what: String, text: String?) {
        assertFalse("$what: nothing to check", text.isNullOrEmpty())
        for (i in 0..key.length - 6) assertFalse("$what still holds a piece of the key: $text", text!!.contains(key.substring(i, i + 6)))
    }
    private fun failure(run: () -> Unit): Exception { try { run() } catch (e: Exception) { return e }; throw AssertionError("it should have failed") }

    @Test fun theBrainSaysWhatWentWrongWithoutTheKey() {
        val p = Providers.Provider("c_test", "Mistral", "openai", at, "m", "", "", custom = true)
        for (path in listOf("", "/cut", "/plain", "/inside")) {
            val s = Providers.OpenAiSession(key, "m", at + path, p, emptyList(), "hello", tools = JSONArray())
            clean("openai$path", failure { s.call("system") }.message)
        }
        clean("claude", failure { Providers.AnthropicSession(key, "m", at, emptyList(), "hello", tools = JSONArray()).call("system") }.message)
        for (path in listOf("/", "/plain/", "/cut/")) clean("gemini$path", failure { Gemini.call(key, "m", JSONObject(), at + path) }.message)
    }

    /** Java's network code (and Android's) quotes a header it can't send, key and all. */
    @Test fun aKeyThatCantBeSentIsNotQuotedEither() {
        val odd = key.take(16) + "\n" + key.drop(16)
        val e = failure { Providers.post(at, mapOf("Authorization" to "Bearer $odd"), JSONObject(), "Mistral") }
        clean("a header that can't be sent", e.stackTraceToString())
        assertTrue(e is Gemini.Failure && KeyRouter.cause(e.code, e.offline, e.message ?: "") == KeyRouter.Cause.KEY)   // this key is set aside, the next one tries
    }

    @Test fun aBrokersRefusal() {
        clean("Bybit", failure { Trading.Bybit(key, "another-made-up-secret-77", at).account() }.message)
        clean("ProjectX", failure { Trading.ProjectX("atlas", key, at, 1L).remoteAccounts() }.message)
    }

    @Test fun aMailServerAndLogcat() {
        val e = IllegalStateException("BAD command LOGIN atlas $key", RuntimeException("sent $key"))
        clean("mail", MailText.friendlyError(e, null, listOf(key)))
        clean("logcat", KeyEcho.trace(e, listOf(key)))
    }

    @Test fun theVoicesAndHearing() {
        clean("ElevenLabs", ElevenLabs.explain(401, """{"detail":{"message":"bad key $key"}}""", listOf(key)))
        clean("ElevenLabs, not JSON", ElevenLabs.explain(418, "bad key $key", listOf(key)))
        clean("hearing", Providers.explain("Groq hearing", 401, """{"error":{"message":"bad key $key"}}""", listOf(key)))
    }
}
