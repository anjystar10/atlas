package com.anjy.atlas

import org.json.JSONArray
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import java.io.File
import java.nio.file.Files

/**
 * Parity and integration tests for [RustStore] calling `atlas-core::store` (SQLite WAL + FTS5) and
 * `atlas-sync::crypto` through UniFFI. Verifies zero unexpected fallbacks, Kotlin crypto cross-compatibility,
 * read-only legacy JSON import, FTS5 search, soft deletes, and atomic mirror round-trip.
 */
class RustStoreTest {
    @Before
    fun reset() {
        RustCore.forceKotlin = false
        RustCore.fallbacks.set(0)
        RustStore.forceKotlin = false
        RustStore.fallbacks.set(0)
    }

    @After
    fun noUnexpectedFallbacks() {
        RustStore.forceKotlin = false
        assertEquals("Unexpected RustStore fallbacks", 0, RustStore.fallbacks.get())
        assertEquals("Unexpected RustCore fallbacks", 0, RustCore.fallbacks.get())
    }

    @Test
    fun syncCryptoMatchesKotlinAndCrossDecrypts() {
        val code = "ATLS-ABCD-EFGH-JKMN-PQRS-TV23"
        val wrongCode = "ATLS-ABCD-EFGH-JKMN-PQRS-TV24"
        assertEquals(Sync.normalizeKt("atls abcd efgh jkmn pqrs tv23"), Sync.normalize("atls abcd efgh jkmn pqrs tv23"))
        assertEquals(Sync.normalizeKt("invalid"), Sync.normalize("invalid"))
        assertEquals(Sync.ownerKt(code), Sync.owner(code))

        val plain = """{"id":"t1","title":"Ship Phase 2","notes":"Hello 🚀"}"""
        val fromRust = Sync.encrypt(code, plain)
        val fromKt = Sync.encryptKt(code, plain)
        assertEquals(plain, Sync.decryptKt(code, fromRust))
        assertEquals(plain, Sync.decrypt(code, fromKt))
        assertEquals(plain, Sync.decrypt(code, fromRust))

        // Expected wrong-code failure throws without counting as a fallback.
        val bad = runCatching { Sync.decrypt(wrongCode, fromRust) }
        assertTrue(bad.isFailure)
        assertEquals(0, RustStore.fallbacks.get())
        assertEquals(0, RustCore.fallbacks.get())
    }

    @Test
    fun sqliteImportSearchAndMirrorRoundTrip() {
        val dir = Files.createTempDirectory("atlas-rust-store-test").toFile()
        try {
            val dbPath = File(dir, "atlas.db").absolutePath
            val legacyFile = File(dir, "atlas-state.json")
            val mirrorFile = File(dir, "atlas-mirror.json")
            val legacyJson = JSONObject()
                .put("schema", 1)
                .put("deviceId", "phone-test")
                .put("settings", JSONObject().put("name", "Anjy").put("tone", "firm").put("futureOpt", 42))
                .put(
                    "tasks",
                    JSONArray().put(
                        JSONObject()
                            .put("id", "t1")
                            .put("title", "Read 20 pages")
                            .put("notes", "Sourdough fermentation guide")
                            .put("updatedAt", 1000L),
                    ),
                )
                .put(
                    "memories",
                    JSONArray().put(
                        JSONObject()
                            .put("id", "m1")
                            .put("text", "Chess rating target 1500")
                            .put("createdAt", 900L),
                    ),
                )
                .put(
                    "log",
                    JSONArray().put(
                        JSONObject()
                            .put("id", "l1")
                            .put("at", 950L)
                            .put("title", "Check-in")
                            .put("detail", "Finished chapter 1"),
                    ),
                )
                .toString()
            legacyFile.writeText(legacyJson, Charsets.UTF_8)

            // First import reads legacy file read-only and verifies counts/fingerprints.
            val summary = RustStore.importLegacyJson(dbPath, legacyFile.absolutePath, 2000L)
            assertFalse(summary.alreadyImported)
            assertEquals(4UL, summary.total)
            assertTrue(summary.fingerprint.length == 40)
            assertEquals(legacyJson, legacyFile.readText(Charsets.UTF_8))

            // Second import is a no-op.
            val second = RustStore.importLegacyJson(dbPath, legacyFile.absolutePath, 3000L)
            assertTrue(second.alreadyImported)
            assertEquals(summary.fingerprint, second.fingerprint)

            // FTS5 search hits imported task and memory.
            val hits = RustStore.search(dbPath, "sourdough", null, 10)
            assertEquals(1, hits.size)
            assertEquals("task", hits[0].kind)
            assertEquals("t1", hits[0].id)

            // Upsert a new task, verify read/list/search.
            val t2 = JSONObject()
                .put("id", "t2")
                .put("title", "Buy espresso beans")
                .put("notes", "Ethiopian roast")
                .put("updatedAt", 2500L)
            RustStore.putRecord(dbPath, "task", "t2", t2, 2500L, "phone-test")
            assertEquals("Buy espresso beans", RustStore.getRecord(dbPath, "task", "t2")?.getString("title"))
            assertEquals(2, RustStore.listRecords(dbPath, "task").length())
            assertEquals("t2", RustStore.search(dbPath, "espresso", "task", 5).first().id)

            // Soft delete removes from active reads and FTS.
            RustStore.deleteRecord(dbPath, "task", "t1", 2600L)
            assertNull(RustStore.getRecord(dbPath, "task", "t1"))
            assertTrue(RustStore.search(dbPath, "sourdough", null, 10).isEmpty())

            // Atomic mirror exports the updated state and preserves unknown settings fields.
            val bytes = RustStore.writeLegacyMirror(dbPath, mirrorFile.absolutePath)
            assertTrue(bytes > 0L)
            val mirrored = JSONObject(mirrorFile.readText(Charsets.UTF_8))
            assertEquals(42, mirrored.getJSONObject("settings").getInt("futureOpt"))
            assertEquals(1, mirrored.getJSONArray("tasks").length())
            assertEquals("t2", mirrored.getJSONArray("tasks").getJSONObject(0).getString("id"))
            assertEquals(1, mirrored.getJSONArray("memories").length())
            assertEquals(1, mirrored.getJSONArray("log").length())
        } finally {
            dir.deleteRecursively()
        }
    }
}
