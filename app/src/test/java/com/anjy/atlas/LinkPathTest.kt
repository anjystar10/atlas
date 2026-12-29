package com.anjy.atlas

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import com.anjy.atlas.rust.StoreException
import org.junit.Assert.assertThrows
import org.junit.Test
import java.io.IOException
import java.util.concurrent.Callable
import java.util.concurrent.CyclicBarrier
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicInteger

/** Device Link's relay client is made once per link code, whoever asks first (P2-R13). */
class LinkPathTest {
    @Test
    fun manyThreadsAskingAtOnceGetTheSameClient() {
        val made = AtomicInteger()
        val path = LinkPath<Any>(make = { made.incrementAndGet(); Thread.sleep(20); Any() })
        val pool = Executors.newFixedThreadPool(8)
        try {
            val together = CyclicBarrier(8)
            val got = pool.invokeAll(List(8) { Callable { together.await(); path.get("ATLS-1") } }).map { it.get() }
            assertEquals("clients made for one code", 1, made.get())
            got.forEach { assertSame(got[0], it) }
            assertSame("and it stays", got[0], path.get("ATLS-1"))
        } finally { pool.shutdownNow() }
    }

    @Test
    fun aNewCodeGetsANewClientAndTheKotlinPathStaysOnceTaken() {
        val made = AtomicInteger()
        val path = LinkPath<Any>(make = { made.incrementAndGet(); Any() })
        val a = path.get("ATLS-1")!!
        val b = path.get("ATLS-2")!!
        assertNotSame(a, b)
        path.leave(a)                       // an old code's client: nothing to do with this one
        assertSame(b, path.get("ATLS-2"))
        path.leave(b)
        assertNull("no second client for a code whose first one failed", path.get("ATLS-2"))
        assertEquals(2, made.get())
        val off = LinkPath<Any>(make = { made.incrementAndGet(); null })
        assertNull(off.get("x")); assertNull(off.get("x"))
        assertEquals("'no Rust client' is decided once too", 3, made.get())
    }

    /** R19-S3: this phone's id can change while Atlas runs, so each use says it, on the same client. */
    @Test
    fun everyUseSaysWhoThisPhoneIs() {
        var me = "a"; val said = mutableListOf<String>(); var made = 0
        val path = LinkPath<Any>(ready = { said.add(me) }) { made++; Any() }
        path.call("ATLS-1", "beat", {}, {}); me = "b"
        path.call("ATLS-1", "send", {}, {}); path.pull("ATLS-1", {}, { 0L }, { 0L }, {}, {})
        assertEquals(listOf("a", "b", "b"), said); assertEquals(1, made)
    }

    private val cantConnect = StoreException.CantConnect("No connection")

    @Test
    fun whenRustCantConnectKotlinSendsOnceAndOnlyThenItCounts() {
        val counted = mutableListOf<String>()
        val path = LinkPath<String>({ counted.add(it) }) { "rust" }
        val sent = mutableListOf<String>()
        assertEquals("kt", path.call("c", "send", { throw cantConnect }) { sent.add("kt"); "kt" })
        assertEquals(listOf("send"), counted)
        // really offline: Kotlin can't connect either; that is the answer, and no fallback
        assertThrows(IOException::class.java) { path.call<String>("c", "send", { throw cantConnect }) { throw IOException("offline") } }
        assertEquals(1, counted.size)
        // Rust sent it but heard nothing back: Kotlin must not send it again
        assertThrows(IllegalStateException::class.java) { path.call("c", "send", { throw StoreException.Failed("took too long") }) { sent.add("twice"); "kt" } }
        assertEquals(listOf("kt"), sent)
        assertEquals("rust", path.get("c"))
    }

    /** A relay with numbered messages; each client reads on from its own position. */
    @Test
    fun readingMovesToKotlinWithoutSkippingOrRepeatingAMessage() {
        val relay = mutableListOf(1L, 2L)
        val handled = mutableListOf<Long>()
        var rustAt = 0L; var ktAt = -1L; var rustUp = true; var online = true; var counted = 0
        val path = LinkPath<String>({ counted++ }) { "rust" }
        fun pull() = path.pull("c", {
            if (!rustUp || !online) throw cantConnect
            relay.filter { it > rustAt }.forEach { handled.add(it); rustAt = it }
        }, { rustAt }, { ktAt }, { ktAt = it }) {
            if (!online) throw IOException("offline")
            if (ktAt < 0) ktAt = relay.last()
            relay.filter { it > ktAt }.forEach { handled.add(it); ktAt = it }
        }
        pull()
        relay.add(3); online = false
        assertThrows(IOException::class.java) { pull() }
        assertEquals("offline is no fallback, and Rust keeps its place", 0, counted)
        online = true; pull()
        relay.add(4); rustUp = false; pull()
        assertEquals(1, counted)
        relay.add(5); rustUp = true; pull()            // Rust could connect again, but Kotlin owns the place now
        assertEquals(listOf(1L, 2L, 3L, 4L, 5L), handled)
        assertNull(path.get("c"))
    }

    @Test
    fun syncCountsAFallbackOnlyWhenKotlinGotThrough() {
        val n = AtomicInteger(); var t = 0L
        val h = SyncHandover({ n.incrementAndGet() }) { t }
        assertEquals(false, h.kotlinsTurn())
        h.rustEnded(true); h.kotlinEnded(reached = false)
        assertEquals("offline", 0, n.get()); assertEquals(false, h.kotlinsTurn())
        h.rustEnded(false); h.kotlinEnded(reached = true)
        assertEquals("the Kotlin body ran for another reason", 0, n.get())
        h.rustEnded(true); h.kotlinEnded(reached = true)
        assertEquals(1, n.get())
        assertEquals("Kotlin syncs for a while", true, h.kotlinsTurn()); assertEquals(2, n.get())
        t += SyncHandover.RETRY_RUST_MS
        assertEquals("then Rust is tried again", false, h.kotlinsTurn())
    }

    @Test
    fun theLinesInAbout() {
        assertEquals("Sync: new engine. The old code hasn't had to step in.", RustParts.line("Sync", true, 0))
        assertEquals("Sync: new engine. The old code stepped in once.", RustParts.line("Sync", true, 1))
        assertEquals("Sync: new engine. The old code stepped in 3 times, last on 14 Dec 2026.", RustParts.line("Sync", true, 3, "14 Dec 2026"))
        assertEquals("Sync: old code.", RustParts.line("Sync", false, 3))
    }

    @Test
    fun fallbackCountsAndTheirFirstDayOutliveARestart() {
        val file = mutableMapOf<String, String>(); var t = 1_000L
        fun start() = FallbackCounts({ file[it] }, { file.putAll(it) }) { t }     // a new process, the same file
        assertEquals(1_000L, start().since())
        t = 5_000L; start().add("sync"); t = 6_000L; start().add("sync")
        t = 9_000L
        val later = start()
        assertEquals(2, later.count("sync")); assertEquals(6_000L, later.last("sync"))
        assertEquals("the day counting began stays", 1_000L, later.since())
        assertEquals(0, later.count("link")); assertNull(later.last("link"))
        assertEquals("22 Dec 2026", FallbackCounts.day(1_797_897_600_000L, java.time.ZoneId.of("UTC")))
    }
}
