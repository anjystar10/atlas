package com.anjy.atlas

import android.content.Context
import android.content.ContextWrapper
import android.content.SharedPreferences
import com.anjy.atlas.rust.StoreException
import org.json.JSONArray
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import java.io.File
import java.nio.file.Files

/**
 * The phone's own [Store], [RustStore], [RustParts] and the real core together, in a folder of their own: what is on the
 * disk when sync notes which records the phone has (R19-R1), which fallbacks reach the saved counts (R19-R3), and
 * switching back to the old code (R19-R4). Only Android's settings files are replaced, by maps.
 */
class RustPartsTest {
    /** A settings file in memory. */
    internal class Prefs : SharedPreferences {
        val m = HashMap<String, Any?>()
        override fun getAll(): MutableMap<String, *> = m
        override fun getString(k: String?, d: String?) = m[k] as String? ?: d
        @Suppress("UNCHECKED_CAST") override fun getStringSet(k: String?, d: MutableSet<String>?) = m[k] as MutableSet<String>? ?: d
        override fun getInt(k: String?, d: Int) = m[k] as Int? ?: d
        override fun getLong(k: String?, d: Long) = m[k] as Long? ?: d
        override fun getFloat(k: String?, d: Float) = m[k] as Float? ?: d
        override fun getBoolean(k: String?, d: Boolean) = m[k] as Boolean? ?: d
        override fun contains(k: String?) = m.containsKey(k)
        override fun registerOnSharedPreferenceChangeListener(l: SharedPreferences.OnSharedPreferenceChangeListener?) {}
        override fun unregisterOnSharedPreferenceChangeListener(l: SharedPreferences.OnSharedPreferenceChangeListener?) {}
        override fun edit() = object : SharedPreferences.Editor {
            private fun put(k: String?, v: Any?) = apply { m[k!!] = v }
            override fun putString(k: String?, v: String?) = put(k, v)
            override fun putStringSet(k: String?, v: MutableSet<String>?) = put(k, v)
            override fun putInt(k: String?, v: Int) = put(k, v)
            override fun putLong(k: String?, v: Long) = put(k, v)
            override fun putFloat(k: String?, v: Float) = put(k, v)
            override fun putBoolean(k: String?, v: Boolean) = put(k, v)
            override fun remove(k: String?) = apply { m.remove(k) }
            override fun clear() = apply { m.clear() }
            override fun commit() = true
            override fun apply() {}
        }
    }

    private lateinit var dir: File
    /** Called each time Atlas is about to use its folder. */
    @Volatile private var onFiles: (() -> Unit)? = null
    private lateinit var ctx: Context
    private val prefs = HashMap<String, Prefs>()
    private val counts get() = prefs.getValue("rust_counts").m

    @Before fun up() {
        dir = Files.createTempDirectory("atlas-rust-parts").toFile()
        ctx = object : ContextWrapper(null) {
            override fun getFilesDir(): File { onFiles?.invoke(); return dir }
            override fun getApplicationContext(): Context = this
            override fun getSharedPreferences(name: String, mode: Int): SharedPreferences = prefs.getOrPut(name) { Prefs() }
        }
        RustCore.forceKotlin = false; RustStore.forceKotlin = false; RustParts.forTests = true
        assertTrue("the Rust core must load for this test: ${RustCore.failure}", RustCore.enabled)
        file().writeText(JSONObject().put("schema", 1).put("deviceId", "phone").put("settings", JSONObject().put("name", "A"))
            .put("tasks", JSONArray()).put("log", JSONArray()).put("memories", JSONArray().put(memory("m0"))).toString())
        restart()
    }
    @After fun down() { onFiles = null; openDb(); restart(); RustParts.restartForTests(); RustParts.forTests = false; RustStore.fallbacks.set(0); dir.deleteRecursively() }

    /** Atlas starts again: nothing in memory. */
    private fun restart() {
        RustStore.closeForTests(); RustParts.restartForTests()
        Store::class.java.getDeclaredField("cached").apply { isAccessible = true }.set(null, null)
        Store::class.java.getDeclaredField("closed").apply { isAccessible = true }.set(null, false)
        if (::ctx.isInitialized) RustParts.init(ctx)
    }
    private fun memory(id: String) = JSONObject().put("id", id).put("text", "text of $id").put("createdAt", 5)
    private fun fromPc(id: String) = Store.merge(ctx, listOf(Triple("memory", id, memory(id))))
    private fun file() = File(dir, "atlas-state.json")
    /** What the old code would start with. */
    private fun oldCodeSees() = Store.fromJson(JSONObject(file().readText())).memories.map { it.id }
    /** The file can't be replaced: a folder is where the core writes its temporary copy. */
    private fun blockTheFile() = File(dir, "atlas-state.json.tmp").apply { delete(); assertTrue(mkdirs()) }

    @Test fun whatSyncNotesIsAlreadyInTheFileTheOldCodeReads() {
        val state = File(dir, "sync-state.json")
        fromPc("m1")
        RustSync.Host(ctx).savePlace("{}")                          // the Rust sync, before each note
        assertEquals(listOf("m0", "m1"), oldCodeSees())
        fromPc("m2")
        Sync.saveAll(ctx, Sync.begin()) { """{"v":3}""" }           // the Kotlin sync
        assertEquals(listOf("m0", "m1", "m2"), oldCodeSees())
        assertTrue(state.delete())
        blockTheFile(); fromPc("m3")
        assertThrows(StoreException::class.java) { RustSync.Host(ctx).savePlace("{}") }
        assertThrows(IllegalStateException::class.java) { Sync.saveAll(ctx, Sync.begin()) { "{}" } }
        assertFalse("nothing was noted", state.exists())
    }

    /** R13-R8 on the Rust sync: a file that turns out damaged in the middle of a sync stops it before anything is noted or sent. */
    @Test fun aFileFoundDamagedDuringASyncStopsIt() {
        val host = RustSync.Host(ctx)
        host.savePlace("""{"cursor":7}""")
        Sync.forgetProgress(ctx)
        assertThrows(StoreException::class.java) { host.savePlace("""{"cursor":8}""") }
        assertEquals("the next one starts afresh", "{}", RustSync.Host(ctx).place())
    }

    @Test fun aFileSomeoneElseWroteDoesntReplaceWhatAtlasShows() {
        fromPc("m1")
        file().writeText(file().readText().replace("text of m0", "someone else's"))
        Store.settle(ctx)
        assertEquals(listOf("m0", "m1"), oldCodeSees())
        assertTrue(file().readText().contains("text of m0"))
    }

    /** R13's rule for atlas-state.json with the store on: neither the store, its mirror, the import nor the old code writes over it. */
    @Test fun aFileThatCantBeReadIsNeverWrittenOverAndTheStoreComesBack() {
        for (imported in listOf(false, true)) {
            if (imported) { fromPc("m1"); Store.settle(ctx) }
            restart(); counts["n_store"] = "0"
            val before = file().readBytes()
            assertTrue(file().setReadable(false)); assertFalse("this test needs a file it can't read (is it running as root?)", file().canRead())
            try {
                repeat(5) { assertEquals(0, Store.read(ctx) { it.memories.size }) }
                assertNotNull("he is told", Store.notice(ctx))
                assertThrows(Store.Unread::class.java) { fromPc("m2") }
                assertThrows(Store.Unread::class.java) { Store.settle(ctx) }
                assertThrows(Store.Unread::class.java) { Sync.records(ctx) }
                assertThrows(IllegalStateException::class.java) { Sync.saveAll(ctx, Sync.begin()) { "{}" } }
                RustStore.flush(ctx)
                assertNotNull("no way back to the old code either", RustParts.setWanted(ctx, false))
            } finally { file().setReadable(true) }
            assertTrue("imported $imported: byte for byte what it was", before.contentEquals(file().readBytes()))
            assertEquals("one fallback, not one per use", "1", counts["n_store"])
            assertEquals(if (imported) listOf("m0", "m1") else listOf("m0"), Store.read(ctx) { s -> s.memories.map { it.id } })
            assertNull(Store.notice(ctx)); assertNull("on the store again", RustStore.problem(ctx))
            RustStore.fallbacks.set(0)
        }
    }

    /** An edit the file never got (Atlas died before the mirror) is still in the store when the file can be read again. */
    @Test fun anEditOnlyTheStoreHasSurvivesAFileThatCantBeRead() {
        fromPc("m1"); Store.settle(ctx); restart()
        val old = file().readBytes()
        com.anjy.atlas.rust.AtlasStore.open(File(dir, "atlas.db").path, file().path).putRecord("memory", "m3", memory("m3").toString(), 5)
        assertTrue(file().setReadable(false))
        try { assertThrows(Store.Unread::class.java) { fromPc("m4") } } finally { file().setReadable(true) }
        assertTrue(file().readBytes().contentEquals(old))
        assertEquals(listOf("m0", "m1", "m3"), Store.read(ctx) { s -> s.memories.map { it.id } })
        RustStore.fallbacks.set(0)
    }

    // ---------------------------------------------------------------- R19-S1: the database can't be opened

    private fun db(side: String = "") = File(dir, "atlas.db$side")
    /** The database can't be opened: this process may not read it. */
    private fun shutDb() { restart(); assertTrue(db().setReadable(false, false)); assertTrue(db().setWritable(false, false)); assertFalse("this test needs a file it can't read (is it running as root?)", db().canRead()) }
    /** As after a kill: the newest edit is only in atlas.db-wal, which a database that is closed properly wouldn't leave. */
    private fun killedAndShut() {
        fromPc("w1"); val d = db().readBytes(); val w = db("-wal").readBytes(); assertTrue("an edit must be in the side file", w.isNotEmpty())
        restart(); db().writeBytes(d); db("-wal").writeBytes(w); shutDb()
    }
    private fun openDb() { if (::dir.isInitialized) (dir.walk().filter { it.isFile && it.name.startsWith("atlas.db") }).forEach { it.setReadable(true); it.setWritable(true) } }
    private fun memories() = Store.read(ctx) { s -> s.memories.map { it.id } }
    private fun backup(vararg ids: String) = JSONObject().put("schema", 1).put("deviceId", "phone").put("settings", JSONObject().put("name", "A"))
        .put("tasks", JSONArray()).put("log", JSONArray()).put("memories", JSONArray(ids.map { memory(it) })).toString()
    /** Every memory that is still somewhere on the phone: in Atlas, or in a copy or a database that was set aside. */
    private fun anywhere(): Set<String> {
        openDb(); val all = memories().toMutableSet()
        dir.walk().filter { it.isFile && it.name.startsWith("atlas-state.store-") && it.name.endsWith(".json") }.forEach { f -> all += Store.fromJson(JSONObject(f.readText())).memories.map { it.id } }
        File(dir, "unopened").listFiles()?.filter { Regex("atlas\\.db\\.\\d+").matches(it.name) }?.forEach { f ->
            com.anjy.atlas.rust.AtlasStore.open(f.path, File(dir, "none.json").path).use { s -> all += Store.fromJson(JSONObject(s.loadState())).memories.map { it.id } } }
        return all
    }

    /** Part 1: no old file, but a database that can't be opened, is "can't be read", never "nothing saved yet". */
    @Test fun aDatabaseThatCantBeOpenedWithoutTheOldFileIsNotEmpty() {
        fromPc("m1"); Store.settle(ctx); shutDb(); assertTrue(file().delete())
        repeat(2) {
            assertEquals(emptyList<String>(), memories())
            assertNotNull("he is told", Store.notice(ctx))
            assertThrows(Store.Unread::class.java) { fromPc("m2") }
            assertThrows(Store.Unread::class.java) { Store.settle(ctx) }
            assertThrows(Store.Unread::class.java) { Store.importJson(ctx, backup("b1")) }
            assertThrows(Store.Unread::class.java) { Sync.records(ctx) }
            assertFalse("nothing is written", file().exists())
            restart()                                                 // also after a restart
        }
        assertEquals(emptyList<String>(), memories())
        openDb()
        assertEquals("back by itself", listOf("m0", "m1"), memories()); assertNull(Store.notice(ctx))
        fromPc("m2"); restart(); assertEquals(listOf("m0", "m1", "m2"), memories())
    }

    /** Only its side files are left, with edits in them: that isn't "nothing saved" either. */
    @Test fun theSideFilesOfTheDatabaseCountToo() {
        fromPc("m1"); Store.settle(ctx); restart(); assertTrue(file().delete()); assertTrue(db().delete() || !db().exists())
        db("-wal").writeText("edits"); RustStore.forceKotlin = true
        assertThrows(Store.Unread::class.java) { fromPc("m2") }
        assertFalse(file().exists()); assertEquals("edits", db("-wal").readText())
    }

    /** Part 2, and the reviewer's second way in: the file is damaged and the database can't be opened. What was in it is kept. */
    @Test fun whatAnImportWouldDropIsKept() {
        fromPc("m1"); Store.settle(ctx); shutDb(); file().writeText(file().readText().dropLast(30))
        fromPc("m2"); assertEquals(listOf("m2"), memories())
        restart(); openDb(); assertEquals("the newer file is taken in", listOf("m2"), memories())
        assertEquals("and what it didn't have is still there", setOf("m0", "m1", "m2"), anywhere())
        // and he's told, and can put it back
        assertTrue(Store.damage(ctx), Store.damage(ctx)!!.contains("Put Back What Was Kept")); assertTrue(Store.canPutBack(ctx))
        fromPc("p1"); assertNotNull("what sync brings doesn't put the message away", Store.damage(ctx))
        assertTrue(Store.askPutBack(ctx).words.contains("0 reminders and 2 memories"))
        assertEquals(2, Store.putBack(ctx)); assertEquals(setOf("m0", "m1", "m2", "p1"), memories().toSet())
        assertNull(Store.damage(ctx)); assertFalse(Store.canPutBack(ctx)); assertEquals(0, Store.putBack(ctx))
        restart(); assertEquals(setOf("m0", "m1", "m2", "p1"), memories().toSet())
    }

    /**
     * The same, but the clock was an hour ahead when the damaged file was kept, and was put right before the newer file was
     * taken in. He knew about the first copy, so the second one, which looked older, was kept and he was never told. (It
     * failed once by itself on CI, when the clock gave both copies no later a time: run 53278964971.)
     */
    @Test fun aClockSetBackDoesntHideWhatWasKept() {
        fromPc("m1"); Store.settle(ctx); shutDb(); file().writeText(file().readText().dropLast(30))
        fromPc("m2")
        val parked = File(dir, "unopened").listFiles()!!.single { it.name.startsWith("atlas-state.json.") }
        val ahead = "atlas-state.json.${parked.name.substringAfterLast('.').toLong() + 3_600_000}"
        val notes = File(dir, "state-notes.json"); val o = JSONObject(notes.readText())
        assertEquals("sync brought something, so he needs no message about the damage", parked.name, o.getString("told"))
        assertTrue(parked.renameTo(File(dir, "unopened/$ahead"))); notes.writeText(o.put("told", ahead).toString())
        restart(); openDb(); assertEquals(listOf("m2"), memories())
        assertTrue("${Store.damage(ctx)}", Store.damage(ctx).orEmpty().contains("Put Back What Was Kept"))
        assertEquals(2, Store.putBack(ctx)); assertEquals(setOf("m0", "m1", "m2"), memories().toSet())
    }

    /** Kept while the clock was far behind (a phone that starts after a power cut, before the network gives it the time): told all the same, until he has read it. */
    @Test fun aCopyWithAnOldDateIsStillNews() {
        fromPc("m1"); Store.settle(ctx); restart()
        file().writeText(JSONObject(file().readText()).put("memories", JSONArray().put(memory("m0"))).toString())
        assertEquals(listOf("m0"), memories()); assertNotNull(Store.damage(ctx))
        val copy = dir.listFiles()!!.single { it.name.startsWith("atlas-state.store-") }
        assertTrue(copy.renameTo(File(dir, "atlas-state.store-1735689600000.json"))); restart(); memories()
        assertTrue("${Store.damage(ctx)}", Store.damage(ctx).orEmpty().contains("Put Back What Was Kept"))
        Store.dismissDamage(ctx); assertNull(Store.damage(ctx)); assertTrue("the button stays", Store.canPutBack(ctx))
    }

    /** What a restore replaces is what "Put Back" offers first, also beside a copy from when the clock was ahead. */
    @Test fun afterARestoreItsOwnCopyIsPutBackFirst() {
        fromPc("m1"); File(dir, "atlas-state.store-${System.currentTimeMillis() + 3_600_000}.json").writeText(backup("old"))
        Store.importJson(ctx, backup("b1"))
        assertEquals(2, Store.putBack(ctx)); assertEquals(setOf("b1", "m0", "m1"), memories().toSet())
        assertEquals("then the other one", 1, Store.putBack(ctx)); assertFalse(Store.canPutBack(ctx))
    }

    // ---------------------------------------------------------------- KEPT-R2 to KEPT-R5

    private fun parked(start: String) = File(dir, "unopened").list().orEmpty().filter { it.startsWith(start) }
    private fun note(name: String, value: Any) { val f = File(dir, "state-notes.json"); f.writeText((if (f.exists()) JSONObject(f.readText()) else JSONObject()).put(name, value).toString()) }

    /** KEPT-R2: what a damaged file held came back by sync; a database copy he hasn't read about is still named. */
    @Test fun aSettledDamageDoesntHideADatabaseCopy() {
        fromPc("m1"); Store.settle(ctx); restart()
        file().writeText(JSONObject(file().readText()).put("memories", JSONArray().put(memory("m0"))).toString()); assertEquals(listOf("m0"), memories())
        shutDb(); file().writeText(file().readText().dropLast(30)); memories()
        val both = Store.damage(ctx).orEmpty(); assertTrue(both, both.contains("was damaged") && both.contains("Put Back What Was Kept"))
        fromPc("m2"); val one = Store.damage(ctx).orEmpty(); assertTrue(one, !one.contains("was damaged") && one.contains("Put Back What Was Kept"))
        Store.importJson(ctx, backup("b1")); assertTrue("nor does a restore", Store.damage(ctx).orEmpty().contains("Put Back What Was Kept"))
        Store.dismissDamage(ctx); assertNull(Store.damage(ctx)); restart(); assertNull(Store.damage(ctx))
    }

    /** KEPT-R3: with 0.12.7's files, whose message went after a week without a note. */
    @Test fun anOldDamageThatWasOverIsntSaidAgain() {
        File(dir, "unopened").mkdirs(); File(dir, "unopened/atlas-state.json.${System.currentTimeMillis() - 10 * 86_400_000L}").writeText("{"); note("device", "phone")
        assertNull(Store.damage(ctx))
        RustStore.forceKotlin = true; restart(); file().writeText(file().readText().dropLast(30)); memories()
        assertNotNull("a new one is", Store.damage(ctx)); RustStore.forceKotlin = false
    }

    /** KEPT-R4: copies don't pile up. */
    @Test fun copiesDontPileUp() {
        repeat(3) { Store.importJson(ctx, backup("b1")) }
        assertEquals("what was here first, and the backup once", 2, dir.list()!!.count { it.startsWith("atlas-state.store-") })
        while (Store.canPutBack(ctx)) Store.putBack(ctx)
        for (i in 1..7) { File(dir, "atlas-state.store-${System.currentTimeMillis() + i}.json").writeText(backup("x$i")); Store.putBack(ctx) }
        assertEquals(5, parked("atlas-state.store-").size); assertTrue("all of it is in Atlas", memories().containsAll((1..7).map { "x$it" }))
    }

    /** KEPT-R5: an empty file after a power cut, and later another one, with a good file in between. */
    @Test fun theSameDamageASecondTimeIsSaidAgain() {
        RustStore.forceKotlin = true
        try {
            file().writeText(""); repeat(3) { restart(); memories(); assertNotNull(Store.damage(ctx)) }
            assertEquals("found three times, one damage", 1, parked("atlas-state.json.").size)
            Store.dismissDamage(ctx); fromPc("m5"); restart(); assertNull(Store.damage(ctx))
            file().writeText(""); restart(); memories(); assertNotNull("he is told again", Store.damage(ctx)); assertEquals(2, parked("atlas-state.json.").size)
        } finally { RustStore.forceKotlin = false }
    }

    /** KEPT-R5: a damaged file, and "Restore Anyway", after the clock was an hour ahead: with Rust and with the line that stands in for it. */
    @Test fun everyCopyIsLaterThanOneFromAClockThatWasAhead() {
        try {
            for (kotlin in listOf(false, true)) for (there in listOf(true, false)) {
                down(); up(); RustStore.forceKotlin = true; RustCore.forceKotlin = kotlin; val why = "kotlin $kotlin, the older copy is there $there"
                val ahead = System.currentTimeMillis() + 3_600_000; val name = "atlas-state.json.$ahead"
                if (there) { File(dir, "unopened").mkdirs(); File(dir, "unopened/$name").writeText("{") }
                note("told", name); note("v", 2); assertNull(why, Store.damage(ctx))
                file().writeText(file().readText().dropLast(30)); restart(); memories()
                assertNotNull(why, Store.damage(ctx)); assertTrue(why, File(dir, "unopened/atlas-state.json.${ahead + 1}").exists())
                fromPc("m7"); restart(); assertTrue(file().setReadable(false))
                Store.importJson(ctx, backup("b1"), setAside = true); openDb()
                assertTrue(why, File(dir, "unopened/atlas-state.json.${ahead + 2}").exists()); assertNull(why, Store.damage(ctx))
            }
        } finally { RustCore.forceKotlin = false; RustStore.forceKotlin = false }
    }

    /** Part 3: "Restore Anyway?" sets the database aside with its side files, and deletes nothing. */
    @Test fun restoringAnywayMovesTheDatabaseAside() {
        fromPc("m1"); Store.settle(ctx); killedAndShut(); db("-shm").writeText("x"); assertTrue(file().delete())
        assertEquals(0, Store.importJson(ctx, backup("b1"), setAside = true)); assertEquals(listOf("b1"), memories()); assertNull(Store.notice(ctx))
        assertFalse("moved", db().exists()); assertFalse(db("-shm").exists())
        fromPc("m2"); restart(); assertEquals(listOf("b1", "m2"), memories())
        assertEquals(setOf("b1", "m2", "m0", "m1", "w1"), anywhere())
    }

    /** Killed at every use of the folder during it, and nothing can be moved (a full disk): whatever was saved is still somewhere. */
    @Test fun restoringAnywayLosesNothingWhereverItStops() {
        var n = 0; var killed = true
        while (killed) {
            n++; assertTrue("it never got to the end", n < 300); down(); up()
            fromPc("m1"); Store.settle(ctx); killedAndShut(); assertTrue(file().delete())
            var seen = 0; killed = false; onFiles = { if (++seen >= n) throw Error("killed") }
            try { Store.importJson(ctx, backup("b1"), setAside = true) } catch (e: Error) { if (e.message != "killed") throw e; killed = true }
            onFiles = null; restart(); memories()                     // the next start: the database still can't be opened
            restart(); openDb(); assertTrue("step $n: ${anywhere()}", anywhere().containsAll(listOf("m0", "m1", "w1")))
            restart(); assertTrue("step $n, once more", anywhere().containsAll(listOf("m0", "m1", "w1")))
        }
        assertTrue("too few steps: $n", n > 5)
        down(); up(); fromPc("m1"); Store.settle(ctx); shutDb(); assertTrue(file().delete()); File(dir, "unopened").writeText("nothing can go in here")
        try { Store.importJson(ctx, backup("b1"), setAside = true) } catch (_: Exception) {}
        restart(); openDb(); assertTrue(anywhere().containsAll(listOf("m0", "m1")))
    }

    /** R27-R11: what a restore replaces is kept first, and a yes to "move it aside" is no yes once it can be read again. */
    @Test fun aRestoreKeepsWhatItReplaces() {
        fromPc("m1"); restart(); assertTrue(file().setReadable(false)); assertTrue(Store.askRestore(ctx, backup("b1")).setAside); file().setReadable(true)
        assertThrows(IllegalStateException::class.java) { Store.importJson(ctx, backup("b1"), setAside = true) }
        assertEquals(listOf("m0", "m1"), memories())
        assertTrue(Store.askRestore(ctx, backup("b1")).words.contains("A copy of what's here now is kept first"))
        Store.importJson(ctx, backup("b1")); assertEquals(listOf("b1"), memories()); assertNull("he was told on the sheet", Store.damage(ctx))
        assertEquals(2, Store.putBack(ctx)); assertEquals(setOf("b1", "m0", "m1"), memories().toSet())
    }

    @Test fun switchingBackWaitsUntilTheOldCodesFileIsCurrent() {
        fromPc("m1")
        val blocked = blockTheFile()
        val why = RustParts.setWanted(ctx, false)
        assertNotNull("it says why", why); assertTrue(why, why!!.contains("stays on"))
        assertTrue("the switch stays on", RustParts.wanted(ctx)); assertFalse(RustParts.restartNeeded(ctx))
        blocked.delete()
        assertNull(RustParts.setWanted(ctx, false))
        assertFalse(RustParts.wanted(ctx)); assertTrue(RustParts.restartNeeded(ctx))
        assertEquals(listOf("m0", "m1"), oldCodeSees())
    }

    @Test fun aRealFallbackReachesTheSavedCounts() {
        File(dir, "atlas.db").mkdirs()                              // the store can't open
        assertNull(RustStore.loadState(ctx))
        assertEquals("1", counts["n_store"])
        assertTrue(RustParts.lines(ctx).toString(), RustParts.lines(ctx).any { it.startsWith("Storage: old code since Atlas started") })
        // a core that didn't load is counted for each part it leaves to the old code, once per start
        repeat(3) { RustParts.notLoaded("sync"); RustParts.notLoaded("link") }
        assertEquals("1", counts["n_sync"]); assertEquals("1", counts["n_link"])
        restart(); RustParts.notLoaded("sync")
        assertEquals("2", counts["n_sync"])
        assertTrue(RustParts.lines(ctx).any { it.startsWith("Sync: new engine. The old code stepped in 2 times") })
    }

    @Test fun timeOnTheOldCodeDoesntCountTowardsTheTwoWeeks() {
        counts["since"] = "1000"; RustParts.fellBack("sync")
        restart(); assertEquals("a normal start keeps it", "1000", counts["since"]); assertEquals("1", counts["n_sync"])
        assertNull(RustParts.setWanted(ctx, false)); restart()
        assertFalse("nothing is counted while it's off", RustParts.lines(ctx).any { it.startsWith("Counting") })
        assertNull(RustParts.setWanted(ctx, true))
        assertEquals("not yet: the old code runs until the next start", "1000", counts["since"])
        restart()
        assertTrue(counts["since"].toString().toLong() > 1000); assertEquals("0", counts["n_sync"])
        assertTrue(RustParts.lines(ctx).any { it.startsWith("Counting since") })
    }

    @Test fun theVoiceAndTheBrainHaveTheirWayBack() {
        val saved = prefs.getValue(Secrets.PLAIN_FILE).m
        fun start() { restart(); RustParts.apply(ctx) }
        fun line(name: String) = RustParts.lines(ctx).first { it.startsWith("$name:") }
        try {
            start()
            assertTrue("the voice helpers are on", RustVoice.allowed); assertFalse("the brain waits for his yes", RustBrain.allowed)
            assertEquals("Thinking: old code.", line("Thinking")); assertTrue(line("Voice").startsWith("Voice: new engine."))
            RustParts.setBrainWanted(ctx, true)
            assertTrue(RustParts.restartNeeded(ctx)); assertFalse("not in the middle of a run", RustBrain.allowed)
            start(); assertTrue(RustBrain.allowed)
            RustParts.fellBack("brain")
            assertTrue(line("Thinking"), line("Thinking").contains("stepped in once") && line("Thinking").contains("Counting since"))
            assertTrue(RustParts.lines(ctx).any { it.startsWith("Brain: ") })
            // "Use the New Engine" off takes both back with it
            assertNull(RustParts.setWanted(ctx, false)); start()
            assertFalse(RustVoice.allowed); assertFalse(RustBrain.allowed)
            assertEquals("Voice: old code.", line("Voice"))
            // someone who went back before the voice had a switch of its own meant the voice too
            saved.remove("rust_voice"); start(); assertFalse(RustVoice.allowed)
            assertNull(RustParts.setWanted(ctx, true)); start(); assertTrue(RustVoice.allowed)
            assertEquals("a new time with it on counts from zero", "0", counts["n_brain"])
        } finally { RustVoice.allowed = true; RustBrain.allowed = false }
    }

    /** 014-R7: a core that didn't load is counted for the voice too, and he's told what isn't counted at all. */
    @Test fun aVoiceWithoutTheCoreIsCountedOncePerStart() {
        fun core(name: String) = RustCore::class.java.getDeclaredField(name).apply { isAccessible = true }
        assertTrue(RustParts.lines(ctx).toString(), RustParts.lines(ctx).any { it.startsWith("Voice: new engine.") && it.contains("Hey Atlas") && it.contains("isn't counted") })
        val was = core("loaded").get(null)
        core("loaded").set(null, false); core("failure").set(null, "no library")
        try {
            repeat(3) { Speech.endsTalk("That's all, thanks."); Speech.isoName("English"); Speech.heardFrom("""{"text":"hi"}""") }
            assertEquals("1", counts["n_voice"])
            RustVoice.allowed = false; RustParts.restartForTests(); RustParts.init(ctx)
            Speech.endsTalk("That's all, thanks."); assertEquals("switched off isn't a failure", "1", counts["n_voice"])
        } finally { RustVoice.allowed = true; core("loaded").set(null, was); core("failure").set(null, null) }
    }

    @Test fun theTradingLineSaysWhatCouldntBeChecked() {
        val l = RustTrade.line(JSONObject().put("matched", 5).put("rejected", 3).put("recorderFailures", 2))
        assertEquals("Trading shadow: 5 matched, 0 differed, 3 couldn't be checked, 0 without the core, 0 with the keys locked, 2 recording problems", l)
    }

    @Test fun aRunThatCouldntBeRecordedIsKeptInTheCounts() {
        val broken = object : JSONObject() { override fun toString(): String = throw IllegalStateException("no") }
        val before = RustTrade.recorderFailures.get()
        RustTrade.begin(ctx, "trade_plan", broken, false, JSONObject())
        assertEquals(before + 1, RustTrade.recorderFailures.getAndSet(before))
        val f = File(dir, "bot/Trading/trading-shadow.json"); val until = System.currentTimeMillis() + 15_000
        while (!f.exists() && System.currentTimeMillis() < until) Thread.sleep(20)
        Thread.sleep(100)
        assertTrue(RustTrade.status(ctx), RustTrade.status(ctx).endsWith(", 1 recording problems"))
    }
}
