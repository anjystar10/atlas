package com.anjy.atlas

import com.anjy.atlas.rust.StoreException
import com.anjy.atlas.rust.SyncApplied
import com.anjy.atlas.rust.SyncChange
import com.anjy.atlas.rust.SyncConfig
import com.anjy.atlas.rust.SyncGone
import com.anjy.atlas.rust.SyncHost
import com.anjy.atlas.rust.SyncRecord
import com.anjy.atlas.rust.SyncSnapshot
import com.anjy.atlas.rust.syncRunOnce
import com.sun.net.httpserver.HttpServer
import org.json.JSONArray
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import java.io.File
import java.net.InetSocketAddress
import java.nio.file.Files

/**
 * The Rust sync engine called as the phone calls it: through UniFFI, with a Kotlin [SyncHost] it calls back into, over
 * real HTTP to a small stand-in of the sync functions on 127.0.0.1 (never the live cloud). The engine's own rules are
 * tested in Rust and against the PC's code (desktop/test/two-device-sync.test.mjs); this is about the crossing: records
 * and deletions both ways, what Kotlin's crypto reads, and a host that can't answer.
 */
class RustSyncTest {
    private val code = "ATLS-ABCD-EFGH-JKMN-PQRS-TV23"
    private val rows = LinkedHashMap<String, JSONObject>()
    private var rev = 0L
    private lateinit var server: HttpServer
    private lateinit var dir: File

    @Before
    fun up() {
        dir = Files.createTempDirectory("atlas-rust-sync").toFile()
        server = HttpServer.create(InetSocketAddress("127.0.0.1", 0), 0)
        server.createContext("/") { x ->
            val b = JSONObject(x.requestBody.readBytes().toString(Charsets.UTF_8).ifEmpty { "{}" })
            val now = System.currentTimeMillis()
            val out = synchronized(rows) {
                when (x.requestURI.path.removePrefix("/")) {
                    "sync_time" -> now.toString()
                    "sync_pull" -> JSONArray(rows.values.filter { it.getLong("rev") > b.getLong("p_since") }.sortedBy { it.getLong("rev") }).toString()
                    "sync_push2" -> {
                        val a = b.getJSONArray("p_items")
                        for (i in 0 until a.length()) a.getJSONObject(i).let { rows[it.getString("kind") + ":" + it.getString("id")] = it.put("rev", ++rev) }
                        JSONObject().put("now", now).put("rejected", JSONArray()).toString()
                    }
                    else -> "{}"
                }
            }.toByteArray()
            x.sendResponseHeaders(200, out.size.toLong()); x.responseBody.use { it.write(out) }
        }
        server.start()
    }

    @After
    fun down() { server.stop(0); dir.deleteRecursively() }

    private class Phone(val recs: MutableMap<String, String>, val busy: Boolean = false) : SyncHost {
        var gone = listOf<SyncGone>()
        override fun records() = SyncSnapshot(recs.map { (k, v) -> SyncRecord(k.substringBefore(':'), k.substringAfter(':'), v) }, emptyList())
        override fun apply(changes: List<SyncChange>): SyncApplied {
            if (busy) throw StoreException.Failed("the chat was busy")
            changes.forEach { c -> val k = c.kind + ":" + c.id; val j = c.json; if (j == null) recs.remove(k) else recs[k] = j }
            return SyncApplied(emptyList(), emptyList())
        }
        override fun gone() = gone
        override fun dropGone(keys: List<String>) { gone = gone.filter { it.key !in keys } }
    }

    private fun sync(me: String, host: SyncHost, port: Int = server.address.port) = syncRunOnce(host, code, SyncConfig(
        "http://127.0.0.1:$port", "test", me, File(dir, "$me.json").path, "android", me, "0.12.1", emptyList(), emptyList(), 0L))

    @Test
    fun recordsEditsAndDeletionsCrossBothWays() {
        val a = Phone(mutableMapOf("memory:m1" to """{"id":"m1","text":"Ünïcødé 漢字 🚀","createdAt":5}""", "chat:c1" to """{"id":"c1","text":"hi","at":5}"""))
        val b = Phone(mutableMapOf("task:t1" to """{"id":"t1","title":"Gym","updatedAt":5}"""))
        val first = sync("a", a)
        assertNull(first.problem?.text, first.problem)
        // what went up opens with the phone's Kotlin crypto, field for field
        assertEquals("Ünïcødé 漢字 🚀", JSONObject(Sync.decryptKt(code, rows["memory:m1"]!!.getString("payload"))).getString("text"))
        assertEquals(2u, sync("b", b).got)
        assertEquals(1u, sync("a", a).got)
        assertEquals("Gym", JSONObject(a.recs["task:t1"]!!).getString("title"))
        assertNotNull("each knows the other", JSONObject(sync("a", a).devicesJson).optJSONObject("b"))
        // a New Chat on a: recorded, sent, forgotten; and gone on b
        a.recs.remove("chat:c1"); a.gone = listOf(SyncGone("chat:c1", System.currentTimeMillis()))
        sync("a", a)
        assertTrue(a.gone.isEmpty())
        sync("b", b)
        assertNull(b.recs["chat:c1"])
    }

    @Test
    fun aBusyHostStopsTheSyncAndLosesNothing() {
        sync("a", Phone(mutableMapOf("memory:m1" to """{"id":"m1","text":"x","createdAt":5}""")))
        val recs = mutableMapOf<String, String>()
        val o = sync("b", Phone(recs, busy = true))
        assertEquals("other", o.problem?.kind)
        assertEquals("Couldn't sync: the chat was busy", o.text)
        assertNull(sync("b", Phone(recs)).problem)
        assertNotNull("pulled again next time", recs["memory:m1"])
    }

    @Test
    fun offlineIsAnAnswerNotAFailure() {
        val port = java.net.ServerSocket(0).use { it.localPort }
        val o = sync("a", Phone(mutableMapOf()), port)
        assertEquals("offline", o.problem?.kind)
        assertEquals("Couldn't sync: offline", o.text)
    }
}
