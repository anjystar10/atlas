package com.anjy.atlas

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotSame
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Test
import java.util.concurrent.Callable
import java.util.concurrent.CyclicBarrier
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicInteger

/** Device Link's relay client is made once per link code, whoever asks first (P2-R13). */
class LinkPathTest {
    @Test
    fun manyThreadsAskingAtOnceGetTheSameClient() {
        val made = AtomicInteger()
        val path = LinkPath<Any> { made.incrementAndGet(); Thread.sleep(20); Any() }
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
        val path = LinkPath<Any> { made.incrementAndGet(); Any() }
        val a = path.get("ATLS-1")!!
        val b = path.get("ATLS-2")!!
        assertNotSame(a, b)
        path.leave(a)                       // an old code's client: nothing to do with this one
        assertSame(b, path.get("ATLS-2"))
        path.leave(b)
        assertNull("no second client for a code whose first one failed", path.get("ATLS-2"))
        assertEquals(2, made.get())
        val off = LinkPath<Any> { made.incrementAndGet(); null }
        assertNull(off.get("x")); assertNull(off.get("x"))
        assertEquals("'no Rust client' is decided once too", 3, made.get())
    }
}
