package com.anjy.atlas

import org.json.JSONArray
import org.json.JSONObject
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.io.IOException
import java.net.HttpURLConnection
import java.net.Proxy
import java.net.URL
import java.net.URLConnection
import java.net.URLStreamHandler

/**
 * A cloud in memory for the real [Sync.runOnce]: it answers the same three calls the Supabase project does (sync_time,
 * sync_pull, sync_push2), where Java opens https addresses. So Sync.kt runs unchanged, and no test in this JVM can reach
 * the live database: any other https address is refused too.
 */
class PretendCloud {
    class Row(val rev: Long, val item: JSONObject) { val deleted get() = item.optBoolean("deleted") }
    /** "kind:id" to its row. */
    val rows = LinkedHashMap<String, Row>()
    private var rev = 0L
    /** How many more pulls are answered before the connection breaks. */
    var pullsLeft = Int.MAX_VALUE

    fun put(item: JSONObject) { rows[item.getString("kind") + ":" + item.getString("id")] = Row(++rev, item) }
    fun deleted(kind: String) = rows.filter { it.key.startsWith("$kind:") && it.value.deleted }.keys.map { it.substringAfter(':') }

    @Synchronized private fun answer(fn: String, b: JSONObject): String = when (fn) {
        "sync_time" -> System.currentTimeMillis().toString()
        "sync_pull" -> {
            if (pullsLeft-- <= 0) throw IOException("the connection broke")
            JSONArray(rows.values.filter { it.rev > b.getLong("p_since") }.sortedBy { it.rev }.take(b.getInt("p_limit")).map { JSONObject(it.item.toString()).put("rev", it.rev) }).toString()
        }
        "sync_push2" -> {
            val rejected = JSONArray(); val items = b.getJSONArray("p_items")
            for (i in 0 until items.length()) {
                val it = items.getJSONObject(i); val old = rows[it.getString("kind") + ":" + it.getString("id")]
                if (old != null && old.item.optLong("updated_ms") > it.optLong("updated_ms")) rejected.put(JSONObject().put("kind", it.getString("kind")).put("id", it.getString("id"))) else put(it)
            }
            JSONObject().put("now", System.currentTimeMillis()).put("rejected", rejected).toString()
        }
        else -> throw IOException("the pretend cloud doesn't know $fn")
    }

    private class Call(url: URL) : HttpURLConnection(url) {
        private val out = ByteArrayOutputStream()
        private val text by lazy {
            val c = now
            if (c == null || !url.toString().startsWith(Sync.URL_BASE + "/")) throw IOException("tests never reach the internet")
            c.answer(url.path.substringAfterLast('/'), JSONObject(out.toString("UTF-8")))
        }
        override fun getOutputStream() = out
        override fun getResponseCode(): Int { text; return 200 }
        override fun getInputStream() = ByteArrayInputStream(text.toByteArray())
        override fun connect() {}
        override fun disconnect() {}
        override fun usingProxy() = false
    }

    companion object {
        /** The cloud that answers now; null: https goes nowhere. */
        @Volatile var now: PretendCloud? = null

        // the same cloud over plain HTTP on this computer, for the Rust engine: it has its own way to the internet, which the
        // handler below doesn't cover
        private var server: java.net.ServerSocket? = null
        /** How many calls came in over HTTP since [serve]. */
        @Volatile var served = 0; private set
        /** Starts it; its address. */
        fun serve(): String {
            close(); served = 0
            val s = java.net.ServerSocket(0, 50, java.net.InetAddress.getByName("127.0.0.1")); server = s
            kotlin.concurrent.thread(isDaemon = true) { while (true) { val c = try { s.accept() } catch (_: IOException) { break }; kotlin.concurrent.thread(isDaemon = true) { try { c.use { one(it) } } catch (_: IOException) {} } } }
            return "http://127.0.0.1:${s.localPort}"
        }
        fun close() { server?.close(); server = null }
        /** One request; no answer at all when the cloud breaks the connection. */
        private fun one(c: java.net.Socket) {
            val inp = c.getInputStream().buffered()
            fun line(): String { val b = StringBuilder(); while (true) { val x = inp.read(); if (x < 0 || x == 10) break; if (x != 13) b.append(x.toChar()) }; return b.toString() }
            val fn = line().split(" ").getOrNull(1)?.removePrefix("/") ?: return
            var n = 0; while (true) { val h = line(); if (h.isEmpty()) break; if (h.startsWith("content-length:", true)) n = h.substringAfter(':').trim().toInt() }
            val body = String(inp.readNBytes(n), Charsets.UTF_8); served++
            val out = (now ?: return).answer(fn, JSONObject(body.ifEmpty { "{}" })).toByteArray(Charsets.UTF_8)
            c.getOutputStream().apply { write("HTTP/1.1 200 OK\r\nContent-Length: ${out.size}\r\nConnection: close\r\n\r\n".toByteArray()); write(out); flush() }
        }
        init {
            // can be set once in a JVM, for all its tests
            URL.setURLStreamHandlerFactory { protocol -> if (protocol != "https") null else object : URLStreamHandler() {
                override fun getDefaultPort() = 443
                override fun openConnection(u: URL): URLConnection = Call(u)
                override fun openConnection(u: URL, p: Proxy?): URLConnection = Call(u)
            } }
        }
    }
}
