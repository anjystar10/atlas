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
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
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
    private lateinit var server: ServerSocket
    private lateinit var dir: File

    @Before
    fun up() {
        dir = Files.createTempDirectory("atlas-rust-sync").toFile()
        server = ServerSocket(0, 50, InetAddress.getByName("127.0.0.1"))
        Thread { while (true) { val c = try { server.accept() } catch (_: Exception) { break }; Thread { c.use { serve(it) } }.apply { isDaemon = true }.start() } }.apply { isDaemon = true }.start()
    }

    /** One request, one answer, close (the Android test classpath has no HTTP server of its own). */
    private fun serve(c: Socket) {
        val inp = c.getInputStream().buffered()
        fun line(): String { val b = StringBuilder(); while (true) { val x = inp.read(); if (x < 0 || x == 10) break; if (x != 13) b.append(x.toChar()) }; return b.toString() }
        val fn = line().split(" ").getOrNull(1)?.removePrefix("/") ?: return
        var len = 0
        while (true) { val h = line(); if (h.isEmpty()) break; if (h.startsWith("content-length:", true)) len = h.substringAfter(':').trim().toInt() }
        val b = JSONObject(inp.readNBytes(len).toString(Charsets.UTF_8).ifEmpty { "{}" })
        val now = System.currentTimeMillis()
        val out = synchronized(rows) {
            when (fn) {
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
        c.getOutputStream().apply { write("HTTP/1.1 200 OK\r\nContent-Length: ${out.size}\r\nConnection: close\r\n\r\n".toByteArray()); write(out); flush() }
    }

    @After
    fun down() { server.close(); dir.deleteRecursively() }

    private class Phone(val recs: MutableMap<String, String>, val busy: Boolean = false, val full: Boolean = false) : SyncHost {
        lateinit var place: File
        override fun place() = if (place.exists()) place.readText() else ""
        override fun savePlace(text: String) { if (full) throw StoreException.Failed("the disk is full"); place.writeText(text) }
        override fun older() = recs.keys.filter { it.startsWith("chat:") || it.startsWith("log:") }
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

    private fun sync(me: String, host: Phone, port: Int = server.localPort) = syncRunOnce(host.also { it.place = File(dir, "$me.json") }, code, SyncConfig(
        "http://127.0.0.1:$port", "test", me, "android", me, "0.12.1", emptyList(), emptyList(), 0L))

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

    /** R19-R1: a phone that can't put its records on the disk doesn't note that it has them. */
    @Test
    fun aFullDiskStopsTheSyncBeforeItsNoteIsWritten() {
        sync("a", Phone(mutableMapOf("memory:m1" to """{"id":"m1","text":"x","createdAt":5}""")))
        val o = sync("b", Phone(mutableMapOf(), full = true))
        assertTrue(o.text, o.text.contains("the disk is full"))
        assertTrue("no note", !File(dir, "b.json").exists())
    }

    @Test
    fun offlineIsAnAnswerNotAFailure() {
        val port = ServerSocket(0).use { it.localPort }
        val o = sync("a", Phone(mutableMapOf()), port)
        assertEquals("offline", o.problem?.kind)
        assertEquals("Couldn't sync: offline", o.text)
        assertTrue("nothing was sent, so Kotlin may try", o.couldNotConnect)
    }
}
