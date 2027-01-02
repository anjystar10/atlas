package com.anjy.atlas

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** Where the records come from ([SyncPlan.sameRecords]): Rust decides, and the line that stands in for it in Kotlin says the same. */
class KeptRulesTest {
    @Test fun rustAndItsStandInAgree() {
        assertTrue("the Rust core must load for this test: ${RustCore.failure}", RustCore.enabled)
        val marks = listOf(0L, 1L, 5L, 1_798_848_000_000L, 1_798_848_000_001L)
        for (p in marks) for (r in marks) {
            assertEquals("$p $r", RustCore.bool(RustCore.call("sync.sameRecords", RustCore.args("place" to p, "records" to r))!!), SyncPlan.sameRecordsKt(p, r))
            for (now in marks) assertEquals("$p $r $now", (RustCore.value(RustCore.call("sync.nextMark", RustCore.args("place" to p, "records" to r, "now" to now))!!) as Number).toLong(), SyncPlan.nextMarkKt(p, r, now))
        }
        assertTrue("from before the marks", SyncPlan.sameRecords(0, 0)); assertTrue(SyncPlan.sameRecords(5, 6)); assertFalse(SyncPlan.sameRecords(6, 5)); assertFalse(SyncPlan.sameRecords(0, 5)); assertFalse(SyncPlan.sameRecords(5, 0))
    }
}
