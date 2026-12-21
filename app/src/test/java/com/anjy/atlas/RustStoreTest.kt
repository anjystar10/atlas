package com.anjy.atlas

import com.anjy.atlas.rust.AtlasStore
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import java.io.File
import java.nio.file.Files
import java.security.MessageDigest

/**
 * The Rust core's store and sync crypto seen from the phone (rewrite phase 2), through UniFFI and the host library:
 *
 * - the phone opens every payload in tools/rust-crypto-vectors.json (sealed by Rust) and Rust opens the phone's;
 * - every seed state of the test rig (tools/seed_state.py, every theme with and without the alarm case, and the deep
 *   rig's odd data) goes through the store's import and comes back, read by [Store]'s own parser, as the same reminders,
 *   memories, Log and settings in the same order; the file is untouched by the import;
 * - an edit made the way [Store.save] makes it writes one row, and the mirror the store then writes is read by the
 *   previous Atlas (the same parser) as exactly the edited state.
 *
 * Parts of the first version of this file came from Google Antigravity (commit 4ca38ad); p2 rewrote it for the new
 * store API (docs/rewrite/phase-2.md).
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
        assertEquals("unexpected store fallbacks", 0, RustStore.fallbacks.get())
        assertEquals("unexpected core fallbacks", 0, RustCore.fallbacks.get())
    }

    private fun repo(): File {
        var dir: File? = File("").absoluteFile
        while (dir != null && !File(dir, "tools/seed_state.py").exists()) dir = dir.parentFile
        return dir!!
    }

    private fun sha(f: File) = MessageDigest.getInstance("SHA-256").digest(f.readBytes()).joinToString("") { "%02x".format(it) }

    @Test
    fun syncCryptoMatchesKotlinBothWays() {
        val code = "ATLS-ABCD-EFGH-JKMN-PQRS-TV23"
        assertEquals(Sync.normalizeKt("atls abcd efgh jkmn pqrs tv23"), Sync.normalize("atls abcd efgh jkmn pqrs tv23"))
        assertEquals(Sync.normalizeKt("invalid"), Sync.normalize("invalid"))
        assertEquals(Sync.ownerKt(code), Sync.owner(code))
        val plain = """{"id":"t1","title":"Ship Phase 2","notes":"Hello 🚀 — “quoted”"}"""
        assertEquals(plain, Sync.decryptKt(code, Sync.encrypt(code, plain)))
        assertEquals(plain, Sync.decrypt(code, Sync.encryptKt(code, plain)))
        // a payload made with another code is the crypto's own answer: it fails, and is not a fallback
        assertTrue(runCatching { Sync.decrypt("ATLS-ABCD-EFGH-JKMN-PQRS-TV24", Sync.encrypt(code, plain)) }.isFailure)
    }

    @Test
    fun thePhoneOpensWhatRustSealed() {
        val fx = JSONObject(File(repo(), "tools/rust-crypto-vectors.json").readText())
        val code = fx.getString("code")
        assertEquals(fx.getString("owner"), Sync.ownerKt(code))
        val cases = fx.getJSONArray("cases")
        assertTrue(cases.length() >= 5)
        for (i in 0 until cases.length()) {
            val c = cases.getJSONObject(i)
            assertEquals(c.getString("plain"), Sync.decryptKt(code, c.getString("payload")))
        }
    }

    /** Every seed state of the test rig, as files: (name, atlas-state.json). */
    private fun seeds(out: File): List<Pair<String, File>> {
        out.mkdirs()
        val list = mutableListOf<Pair<String, File>>()
        for (t in listOf("dark", "midnight", "graphite", "forest", "indigo")) for (theme in listOf(t, "$t-alarm")) {
            val f = File(out, "$theme.json")
            val p = ProcessBuilder("python3", File(repo(), "tools/seed_state.py").path, "1797000000000", theme, f.path).inheritIO().start()
            assertEquals("seed_state.py $theme", 0, p.waitFor())
            list.add("seed_state $theme" to f)
        }
        val deep = File(out, "deep")
        val p = ProcessBuilder("python3", File(repo(), "tools/deep/seed.py").path, "1797000000000", deep.path).inheritIO().start()
        assertEquals(0, p.waitFor())
        list.add("deep rig" to File(deep, "atlas-state.json"))
        return list
    }

    @Test
    fun everySeedStateComesBackTheSameThroughStoresOwnParser() {
        val tmp = Files.createTempDirectory("atlas-rust-store").toFile()
        try {
            val seeds = seeds(File(tmp, "seeds"))
            assertEquals(11, seeds.size)
            for ((name, src) in seeds) {
                val dir = File(tmp, name.replace(' ', '-')).apply { mkdirs() }
                val file = File(dir, "atlas-state.json"); src.copyTo(file)
                val before = sha(file)
                val original = JSONObject(file.readText())
                val store = AtlasStore.open(File(dir, "atlas.db").path, file.path)
                val a = store.attach(1L)
                assertEquals(name, "imported", a.action)
                assertEquals("$name: the file is untouched", before, sha(file))

                // what the previous Atlas would read from the file, and what the phone now reads from the store
                val fromFile = Store.toJson(Store.fromJson(original)).toString()
                val fromStore = Store.toJson(Store.fromJson(JSONObject(store.loadState()))).toString()
                assertEquals("$name: same reminders, memories, Log and settings, in the same order", fromFile, fromStore)
                assertEquals(name, "current", store.attach(2L).action)

                // an edit, made as Store.save makes it: the whole state in, one row written, the mirror is that state
                val state = Store.fromJson(JSONObject(store.loadState()))
                // the first save writes the records Kotlin serializes its own way (as 0.12's first save rewrote the
                // whole file in its format); after that an edit is one row
                store.saveState(Store.toJson(state).toString())
                assertEquals("$name: saving the same state again writes nothing", 0uL, store.saveState(Store.toJson(state).toString()).rowsWritten)
                state.tasks.first().title += " (edited)"
                val saved = Store.toJson(state)
                val rep = store.saveState(saved.toString())
                assertEquals("$name: rows for one edit", 1uL, rep.rowsWritten)
                assertTrue(name, store.flushMirror().startsWith("written:"))
                assertEquals("$name: the mirror", Store.toJson(Store.fromJson(JSONObject(file.readText()))).toString(), saved.toString())
            }
        } finally { tmp.deleteRecursively() }
    }

    @Test
    fun searchFindsMemoriesAndFollowsEdits() {
        val tmp = Files.createTempDirectory("atlas-rust-search").toFile()
        try {
            val file = File(tmp, "atlas-state.json")
            file.writeText("""{"schema":1,"deviceId":"d","settings":{"name":"A"},"tasks":[{"id":"t1","title":"Bake sourdough"}],"log":[],"memories":[{"id":"m1","text":"I like café au lait","createdAt":1}]}""")
            val store = AtlasStore.open(File(tmp, "atlas.db").path, file.path)
            store.attach(1L)
            assertEquals("m1", store.search("cafe", null, 5u).first().id)
            assertEquals("t1", store.search("sourd", "task", 5u).first().id)
            assertTrue(store.search("\" AND NEAR( *", null, 5u).isEmpty())
            assertTrue(store.deleteRecord("task", "t1"))
            assertTrue(store.search("sourdough", null, 5u).isEmpty())
        } finally { tmp.deleteRecursively() }
    }
}
