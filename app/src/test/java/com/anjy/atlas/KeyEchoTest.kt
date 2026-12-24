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
            assertEquals(c.getString("url"), strings(c.getJSONArray("out")), KeyEcho.secretsIn(c.getString("url"), headers, c.optBoolean("asked")))
        }
    }

    @Test fun whatAnOlderAtlasSaved() {
        for (c in cases("saved")) {
            val out = JSONArray("[" + KeyEcho.cleanSaved(c.get("file").toString(), strings(c.getJSONArray("keys")), c.optString("only").ifEmpty { null }) + "]")
            assertEquals(c.getString("name"), same(c.get("out")), same(out.get(0)))
        }
        val same = "[ {\"text\": \"nothing here\"} ]"; assertEquals(same, KeyEcho.cleanSaved(same, listOf(key)))
        assertEquals("{not json $key", KeyEcho.cleanSaved("{not json $key", listOf(key)))
    }

    // ---- a service that quotes whatever it was sent, in the way the address asks for

    private val token = "made-up-token-8Yb3nVc5Xz1Qw7Er"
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
                    val bare = sent.removePrefix("Bearer ").ifEmpty { token }
                    fun err(m: String) = JSONObject().put("error", JSONObject().put("message", m)).toString()
                    val (code, out) = when {
                        "/far" in path -> 400 to "x ".repeat(147) + bare   // Atlas cuts this answer in the middle of the key
                        "/plain" in path -> 418 to "refused $sent"
                        "/cut" in path -> 401 to err("Incorrect API key provided: ${bare.take(15)}")
                        "/inside" in path -> 200 to JSONObject().put("error", JSONObject().put("code", 401).put("message", "no such key $bare")).toString()
                        "/find" in path -> 200 to "Results for ${path.substringAfter("key=").substringBefore(' ')}"
                        "/ok" in path -> 200 to JSONObject().put("you sent", sent).toString()
                        path.endsWith("/loginKey") && "/late" in path -> 200 to JSONObject().put("success", true).put("token", token).toString()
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

    private fun clean(what: String, text: String?, key: String = this.key) {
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
        failure { Trading.ProjectX("atlas", key, "$at/late", 1L).remoteAccounts() }.message.let { assertTrue(it, it!!.contains("The prop firm said")); clean("ProjectX, signed in", it, token) }
    }

    @Test fun aMailServerAndLogcat() {
        val e = IllegalStateException("BAD command LOGIN atlas $key", RuntimeException("sent $key"))
        clean("mail", MailText.friendlyError(e, null, listOf(key)))
        clean("logcat", KeyEcho.trace(e, listOf(key)))
        // understood before anything is masked (review R24-R5)
        assertTrue(MailText.friendlyError(IllegalStateException("Username and Password not accepted"), null, listOf("password")).contains("turned down the password"))
        val plain = java.util.Base64.getEncoder().encodeToString("\u0000atlas\u0000$key".toByteArray())
        assertTrue(MailText.friendlyError(IllegalStateException("BAD AUTH PLAIN $plain"), null, listOf(key)).endsWith("BAD AUTH PLAIN [key]"))
    }

    @Test fun anErrorIsCutButNeverThroughAKey() {
        val t0 = System.currentTimeMillis()
        for (text in listOf(key.take(31).repeat(20_000), "<p>word... key x</p>".repeat(50_000), "QUJD".repeat(300_000))) assertTrue(KeyEcho.mask(text, listOf(key, key + "x", "z$key")).length <= 64 * 1024 + 1)
        assertTrue("${System.currentTimeMillis() - t0} ms", System.currentTimeMillis() - t0 < 8000)
        for (before in listOf("-".repeat(70_000), "word ".repeat(14_000))) for (k in 0..key.length + 1) {
            val end = KeyEcho.mask(before.take(64 * 1024 - k) + key + " and more".repeat(9000), listOf(key)).takeLast(80).replace("[key]", "")
            assertFalse("$k before the edge: $end", Regex("ma|up-|q7|[A-Z0-9]").containsMatchIn(end))
        }
    }

    private val header = mapOf("Authorization" to "Bearer $key")
    private val secrets = listOf("Bearer $key")
    @Test fun aConnectionsAnswer() { clean("it worked", Connections.http("$at/ok", "GET", header, null).body) }
    /** What the AI looks up through a connection stays in the answer; a key in the address, or the connection's own token, doesn't (R24-R10). */
    @Test fun whatTheAiAskedFor() {
        assertEquals("Results for environment-variables", Connections.http("$at/find?key=environment-variables", "GET", header, null, asked = true).body)
        clean("a key in the address", Connections.http("$at/find?key=$key", "GET", emptyMap(), null, asked = true).body)
        clean("the token", Connections.http("$at/ok", "GET", header, null, asked = true).body)
        assertTrue(File("src/main/java/com/anjy/atlas/Connections.kt").readText().contains("if (m == \"GET\") null else body, asked = true)"))
    }
    @Test fun aConnectionsRefusal() { for (path in listOf("/plain", "/cut", "/")) clean("connection $path", Connections.http(at + path, "GET", header, null).body) }
    @Test fun aConnectionsTokenThatCantBeSent() { clean("the header", failure { Connections.http(at, "GET", mapOf("Authorization" to "Bearer ${key.take(16)}\n${key.drop(16)}"), null) }.stackTraceToString()) }
    @Test fun aConnectionsOwnError() {
        val reply = Connections.Reply(200, "application/json", """{"jsonrpc":"2.0","id":7,"error":{"code":-32000,"message":"bad token ${key.take(20)}"}}""", null)
        clean("an MCP error", failure { Connections.resultOf(reply, 7, secrets) }.message)
    }
    @Test fun aConnectionsToolThatFailed() { clean("a tool that failed", Connections.wordsOf(McpWire.Out("bad token ${key.take(20)}", error = true), secrets)) }
    @Test fun aConnectionsToolThatWorked() { clean("a tool that worked", Connections.wordsOf(McpWire.Out("I was called with $key"), secrets)) }

    @Test fun anUploadGeminiTurnsDown() {
        val f = File.createTempFile("atlas-key-echo", ".pdf").apply { writeText("x"); deleteOnExit() }
        clean("upload", failure { GeminiFiles.upload(key, f, "application/pdf", "a.pdf", base = "$at/far") }.message)
    }

    @Test fun theKeysLineInMe() { clean("the key's line in Me", Providers.entry(JSONObject().put("key", key).put("problem", "turned the key down: $key")).problem) }

    @Test fun whatTheOtherDeviceSends() {
        val chat = JSONObject().put("id", "a").put("user", false).put("text", "it said $key")
        clean("a chat that arrives", KeyEcho.cleanIncoming("chat", chat, listOf(key)).toString())
        val his = JSONObject().put("id", "b").put("user", true).put("text", "my key is $key"); assertTrue("his own words stay", KeyEcho.cleanIncoming("chat", his, listOf(key)) === his)
        val bot = JSONObject().put("id", "c").put("prompt", "use $key").put("log", JSONArray().put(JSONObject().put("text", "couldn't finish ($key)")))
        KeyEcho.cleanIncoming("specialist", bot, listOf(key))!!.let { assertEquals("use $key", it.getString("prompt")); clean("a bot's log", it.getJSONArray("log").toString()) }
        val shared = JSONObject().put("key", key); assertTrue("Share My AI Keys is never touched", KeyEcho.cleanIncoming("keys", shared, listOf(key)) === shared)
    }

    /** Where Android itself is needed (files, the Keystore, sync), the one line that uses all this must be there. */
    @Test fun theAppUsesIt() {
        fun src(f: String) = File("src/main/java/com/anjy/atlas/$f").readText()
        val missing = listOf(
            "Conversation.kt" to "JSONArray(KeyEcho.cleanSaved(ctx, String(f.readFully()", "ChatArchive.kt" to "JSONArray(KeyEcho.cleanSaved(ctx, String(f.readFully()",
            "Bots.kt" to "parseList(KeyEcho.cleanSaved(app, ", "Threads.kt" to "JSONObject(KeyEcho.cleanSaved(app, ", "BotMirror.kt" to "JSONObject(KeyEcho.cleanSaved(ctx, ",
            "BotExtras.kt" to "KeyEcho.cleanSaved(app, String(f.readFully(), Charsets.UTF_8), only = \"log\")", "Sync.kt" to "KeyEcho.cleanIncoming(kind, rec, keys)",
            "Providers.kt" to "list.add(entry(o))", "Email.kt" to "MailText.friendlyError(e, p, listOf(sent))", "Email.kt" to "sent = null",
            "Connections.kt" to "return resultOf(r, id, KeyEcho.secretsIn(s.url, headersOf(ctx, s.name)))", "Connections.kt" to "val words = wordsOf(out, KeyEcho.secretsIn(s.url, headersOf(ctx, s.name)))",
            "Voice.kt" to "?: \"\", listOf(key)))",
        ).filter { (f, line) -> line !in src(f) }
        assertTrue("not there any more: $missing", missing.isEmpty())
    }

    @Test fun theVoicesAndHearing() {
        clean("ElevenLabs", ElevenLabs.explain(401, """{"detail":{"message":"bad key $key"}}""", listOf(key)))
        clean("ElevenLabs, not JSON", ElevenLabs.explain(418, "bad key $key", listOf(key)))
        clean("hearing, for real", failure { Hear.whisper("$at/plain", key, "m", ByteArray(4), "", null, "Groq") }.message)
        clean("hearing", Providers.explain("Groq hearing", 401, """{"error":{"message":"bad key $key"}}""", listOf(key)))
    }
}
