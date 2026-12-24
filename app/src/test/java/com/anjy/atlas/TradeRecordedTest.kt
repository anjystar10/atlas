package com.anjy.atlas

import org.json.JSONArray
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import java.io.File
import java.net.InetAddress
import java.net.ServerSocket

/**
 * tools/trade-recorded.json through the phone's own broker classes (Trading.Bybit, Trading.ProjectX): recorded Bybit V5
 * and ProjectX replies (errors, partial fills, garbage, the bracket fallback) and what Kotlin makes of them. The same
 * file drives rust/crates/atlas-trade/tests/recorded.rs, so the Rust clients the shadow uses and the Kotlin ones that
 * trade today agree case by case: same answer, same words, same orders sent.
 *
 * A local stand-in serves each case's replies in order. Every request must be the one the case expects next (by its op,
 * through RustTrade.opOf, the recorder's own labelling), and the orders' bodies are compared with the case's.
 */
class TradeRecordedTest {
    private lateinit var srv: ServerSocket
    private lateinit var base: String
    private val replies = ArrayDeque<JSONObject>()
    private val seen = mutableListOf<JSONObject>()
    private val problems = mutableListOf<String>()
    /** The op of the last reply that was a dropped connection (HttpURLConnection may quietly retry it once). */
    @Volatile private var dropped: String? = null

    @Before fun start() {
        srv = ServerSocket(0, 50, InetAddress.getByName("127.0.0.1"))
        Thread {
            while (!srv.isClosed) {
                val sock = try { srv.accept() } catch (_: Exception) { break }
                sock.use { so ->
                    val inp = so.getInputStream().buffered()
                    fun line(): String { val b = StringBuilder(); while (true) { val c = inp.read(); if (c < 0 || c == '\n'.code) break; if (c != '\r'.code) b.append(c.toChar()) }; return b.toString() }
                    val first = line().split(" "); if (first.size < 2) return@use
                    val headers = mutableMapOf<String, String>()
                    while (true) { val l = line(); if (l.isEmpty()) break; headers[l.substringBefore(":").trim().lowercase()] = l.substringAfter(":").trim() }
                    val n = headers["content-length"]?.toIntOrNull() ?: 0
                    val raw = ByteArray(n); var got = 0; while (got < n) { val r = inp.read(raw, got, n - got); if (r < 0) break; got += r }
                    val path = first[1].substringBefore("?"); val op = RustTrade.opOf(path)
                    val r = synchronized(replies) { replies.removeFirstOrNull() }
                    if (r == null && op == dropped) return@use   // the client's own retry of a dropped connection
                    if (r == null || r.optString("op") != op) {
                        synchronized(problems) { problems.add("request $op ($path), expected ${r?.optString("op") ?: "nothing"}") }
                        return@use   // closing without an answer: Kotlin sees no connection
                    }
                    synchronized(seen) { seen.add(JSONObject().put("op", op).put("body", String(raw, Charsets.UTF_8))) }
                    if (r.has("io")) { dropped = op; return@use }
                    val b = r.optString("body").toByteArray()
                    so.getOutputStream().apply { write("HTTP/1.1 ${r.optInt("code", 200)} X\r\nContent-Type: application/json\r\nContent-Length: ${b.size}\r\nConnection: close\r\n\r\n".toByteArray()); write(b); flush() }
                }
            }
        }.apply { isDaemon = true }.start()
        base = "http://127.0.0.1:${srv.localPort}"
    }
    @After fun stop() { srv.close() }

    /** JSON equality as the phone means it: numbers by value, null and a missing key alike. */
    private fun same(a: Any?, b: Any?): Boolean {
        val x = if (a == JSONObject.NULL) null else a; val y = if (b == JSONObject.NULL) null else b
        return when {
            x == null || y == null -> x == null && y == null
            x is Number && y is Number -> x.toDouble() == y.toDouble()
            x is JSONObject && y is JSONObject -> (x.keys().asSequence().toSet() + y.keys().asSequence().toSet()).all { k -> same(x.opt(k), y.opt(k)) }
            x is JSONArray && y is JSONArray -> x.length() == y.length() && (0 until x.length()).all { same(x.opt(it), y.opt(it)) }
            else -> x == y
        }
    }

    private fun fixture(): JSONObject {
        var dir: File? = File("").absoluteFile
        while (dir != null && !File(dir, "tools/trade-recorded.json").exists()) dir = dir.parentFile
        return JSONObject(File(dir!!, "tools/trade-recorded.json").readText())
    }

    private fun call(c: JSONObject): Any? {
        val a = c.getJSONObject("args")
        fun placed(p: Pair<String, List<String>>) = JSONObject().put("id", p.first).put("notes", JSONArray(p.second))
        if (c.optString("broker") == "bybit") {
            val b = Trading.Bybit("k1", "s1", base)
            return when (c.optString("call")) {
                "inst" -> b.inst(a.optString("symbol")); "quote" -> b.quote(a.optString("symbol")); "account" -> b.account()
                "place" -> placed(b.place(a.getJSONObject("order"), a.optString("tag")) {})
                "cancel" -> { b.cancel(a.optString("id"), a.optString("symbol")); null }
                "closeOrder" -> b.closeOrder(a.optString("symbol"))
                else -> error("no call")
            }
        }
        val p = Trading.ProjectX("jane", "pk1", base, if (c.isNull("account")) null else c.optLong("account"))
        return when (c.optString("call")) {
            "inst" -> p.inst(a.optString("symbol")); "quote" -> p.quote(a.optString("symbol")); "account" -> p.account()
            "place" -> placed(p.place(a.getJSONObject("order"), a.optString("tag")) {})
            "cancel" -> { p.cancel(a.optString("id"), a.optString("symbol")); null }
            "closeContract" -> { p.closeContract(a.optString("id")); null }
            "closeOrder" -> p.closeOrder(a.optString("symbol"))
            else -> error("no call")
        }
    }

    @Test fun recordedRepliesReadTheSameInKotlin() {
        val cases = fixture().getJSONArray("cases")
        assertTrue(cases.length() >= 50)
        val failures = mutableListOf<String>()
        for (i in 0 until cases.length()) {
            val c = cases.getJSONObject(i); val name = c.optString("name")
            synchronized(replies) { replies.clear(); val r = c.getJSONArray("replies"); for (j in 0 until r.length()) replies.addLast(r.getJSONObject(j)) }
            synchronized(seen) { seen.clear() }; synchronized(problems) { problems.clear() }; dropped = null
            val want = c.getJSONObject("expect")
            val got: Any? = try { call(c) } catch (e: Trading.TradeError) { e } catch (e: Exception) { e }
            val ok = when {
                want.has("value") -> got !is Exception && same(got, want.opt("value"))
                want.has("error") -> got is Trading.TradeError && got.unsure == want.optBoolean("unsure") &&
                    (got.message ?: "").let { m -> if (m.startsWith("Couldn't reach ")) m.replace(Regex("\\(\\w+\\)\\.$"), "(IO).") else m } == want.optString("error")
                else -> got is Exception && got !is Trading.TradeError
            }
            if (!ok) { failures.add("$name: want $want, got $got"); continue }
            synchronized(problems) { if (problems.isNotEmpty()) failures.add("$name: $problems") }
            synchronized(replies) { if (replies.isNotEmpty()) failures.add("$name: replies never asked for: ${replies.map { it.optString("op") }}") }
            if (c.has("requests")) {
                val sent = synchronized(seen) { seen.filter { it.optString("op") in setOf("bybit.create", "bybit.cancel", "px.place", "px.cancel", "px.closeContract") } }
                val reqs = c.getJSONArray("requests")
                val bodies = JSONArray(sent.map { JSONObject().put("op", it.optString("op")).put("body", JSONObject(it.optString("body"))) })
                if (!same(bodies, reqs)) failures.add("$name: orders\n  want $reqs\n  got  $bodies")
            }
        }
        assertEquals("${failures.size} of ${cases.length()} cases differ:\n" + failures.joinToString("\n"), 0, failures.size)
    }
}
