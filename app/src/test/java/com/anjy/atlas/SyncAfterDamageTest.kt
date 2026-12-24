package com.anjy.atlas

import android.content.Context
import android.content.ContextWrapper
import com.anjy.atlas.core.Engine
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import java.io.File
import java.nio.file.Files

/**
 * What syncing does after this phone lost its data, or went back to a backup (R27-R7): the real [Sync.runOnce] and
 * [Store] on real files, with only the cloud pretended ([PretendCloud]). Nothing that was lost may ever read as deleted.
 */
open class SyncAfterDamageTest {
    /** Which sync engine: Kotlin here, Rust in [RustSyncAfterDamageTest]. */
    protected open fun engines() {}
    private lateinit var dir: File
    private lateinit var ctx: Context
    private lateinit var cloud: PretendCloud
    private val code = Sync.newCode()
    private val state get() = File(dir, "atlas-state.json")

    private fun set(c: Class<*>, name: String, value: Any?) = c.getDeclaredField(name).apply { isAccessible = true }.set(null, value)
    /** Atlas starts again: nothing in memory. */
    private fun restart() { set(Store::class.java, "cached", null); set(Store::class.java, "closed", false) }
    private fun link(code: String?) {
        val plainBox = object : SecretStore.Box { override fun seal(plain: ByteArray) = plain; override fun open(sealed: ByteArray) = sealed }
        val kv = SecretsTest.MapKv("plain"); if (code != null) kv.m["sync_code"] = code
        set(Secrets::class.java, "store", SecretStore(kv, SecretsTest.MapKv("sealed"), plainBox, Secrets::isSecret, Secrets::obsolete, {}, { it.run() }))
        assertEquals(code != null, Sync.linked(ctx))
    }

    @Before fun up() {
        dir = Files.createTempDirectory("atlas-sync").toFile()
        ctx = object : ContextWrapper(null) {
            override fun getFilesDir(): File = dir
            override fun getApplicationContext(): Context = this
        }
        cloud = PretendCloud(); PretendCloud.now = cloud; engines()
        restart(); link(code)
    }
    @After fun down() {
        PretendCloud.close(); PretendCloud.now = null; RustSync.testBase = null; RustParts.restartForTests(); set(Secrets::class.java, "store", null); set(BotExtras::class.java, "loaded", false)
        state.setReadable(true); restart(); dir.deleteRecursively()
    }

    private fun remember(what: String) = Store.edit(ctx) { Engine.remember(it, what, System.currentTimeMillis()).id }
    private fun memories() = Store.read(ctx) { s -> s.memories.map { it.text }.sorted() }
    /** The first sync after damage may be the one that finds it: it then stops, and asks for another. */
    private fun sync(times: Int = 1) = repeat(times) { var r = Sync.runOnce(ctx); if (r == "Syncing again.") r = Sync.runOnce(ctx); assertTrue(r, r.startsWith("Synced")) }
    private fun fromPc(id: String, text: String) = System.currentTimeMillis().let { t ->
        cloud.put(JSONObject().put("kind", "memory").put("id", id).put("updated_ms", t).put("device", "the-pc")
            .put("payload", Sync.encrypt(code, JSONObject().put("id", id).put("text", text).put("createdAt", t).toString())))
    }
    private fun damage() { restart(); state.writeText(state.readText().dropLast(40)) }
    private fun nothingLost(vararg expected: String) {
        assertEquals("deleted in the cloud, so on the PC", emptyList<String>(), cloud.deleted("memory") + cloud.deleted("task"))
        assertEquals(expected.toList().sorted(), memories())
    }

    @Test fun theCloudWorksARealDeletionReachesIt() {
        val id = remember("Likes tea"); remember("Likes chess"); fromPc("p1", "Has a cat"); sync()
        assertEquals(listOf("Has a cat", "Likes chess", "Likes tea"), memories())
        Store.edit(ctx) { Engine.forget(it, id, System.currentTimeMillis()) }; sync()
        assertEquals(listOf(id), cloud.deleted("memory"))
    }

    @Test fun afterDamageEverythingComesBackAndNothingIsDeleted() {
        remember("Likes tea"); remember("Likes chess"); fromPc("p1", "Has a cat")
        Store.edit(ctx) { Engine.create(it, "Gym", System.currentTimeMillis(), System.currentTimeMillis() + 3_600_000) }
        sync(2); damage(); sync(4)
        nothingLost("Likes tea", "Likes chess", "Has a cat")
        assertEquals(listOf("Gym"), Store.read(ctx) { s -> s.tasks.map { it.title } })
    }

    @Test fun alsoWhenTheFirstPullAfterItStopsHalfWay() {
        val all = (1..501).map { "Memory $it" }
        Store.edit(ctx) { s -> all.forEach { Engine.remember(s, it, System.currentTimeMillis()) } }
        sync(2); damage(); assertEquals(emptyList<String>(), memories())   // found by Atlas itself, before any sync
        cloud.pullsLeft = 1; assertFalse(Sync.runOnce(ctx).startsWith("Synced")); assertTrue("part of it came", memories().size in 1..500)
        cloud.pullsLeft = Int.MAX_VALUE; restart(); sync(3)
        nothingLost(*all.toTypedArray())
    }

    @Test fun aRestoreHeConfirmsDeletesNothingNewerThanTheBackup() {
        remember("Likes tea"); sync(); val backup = Store.exportJson(ctx)
        remember("Likes chess"); fromPc("p1", "Has a cat"); sync(2)
        restart(); assertTrue(state.setReadable(false)); assertFalse("this test needs a file it can't read (is it running as root?)", state.canRead())
        Store.importJson(ctx, backup, setAside = true); sync(4)
        nothingLost("Likes tea", "Likes chess", "Has a cat")
    }

    @Test fun aRestoreAfterDamageAndASyncDeletesNothingEither() {
        remember("Likes tea"); sync(); val backup = Store.exportJson(ctx)
        remember("Likes chess"); sync(2); damage(); sync(); fromPc("p1", "Has a cat"); sync(2)
        Store.importJson(ctx, backup); restart(); sync(4)
        nothingLost("Likes tea", "Likes chess", "Has a cat")
    }

    @Test fun anOrdinaryRestoreDeletesNothingNewerThanTheBackup() {
        remember("Likes tea"); sync(); val backup = Store.exportJson(ctx)
        remember("Likes chess"); fromPc("p1", "Has a cat"); sync(2)
        Store.importJson(ctx, backup); assertEquals(listOf("Likes tea"), memories()); sync(4)
        nothingLost("Likes tea", "Likes chess", "Has a cat")
    }

    @Test fun aPhoneThatIsntLinkedKeepsTheBackupsId() {
        link(null)
        remember("Likes tea"); val me = Store.read(ctx) { it.deviceId }; val backup = Store.exportJson(ctx)
        Store.importJson(ctx, backup); assertEquals("or its routines would stop", me, Store.read(ctx) { it.deviceId })
    }

    @Test fun aPhoneThatIsntLinkedKeepsItsIdAfterDamageAndLinkingAgainLosesNothing() {
        remember("Likes tea"); fromPc("p1", "Has a cat"); sync(2); val me = Store.read(ctx) { it.deviceId }
        link(null); Sync.forgetProgress(ctx)   // he unlinked it
        damage(); assertEquals("or its routines would stop", me, Store.read(ctx) { it.deviceId })
        remember("Likes chess"); restart(); assertEquals(me, Store.read(ctx) { it.deviceId })
        link(code); sync(4)
        nothingLost("Likes tea", "Likes chess", "Has a cat")
    }

    @Test fun beforeARestoreALinkedPhoneSaysWhatStaysDeletedAndThatIsWhatHappens() {
        val gym = Store.edit(ctx) { Engine.create(it, "Gym", System.currentTimeMillis(), System.currentTimeMillis() + 3_600_000).id }
        val tea = remember("Likes tea"); remember("Likes chess"); sync(2); val backup = Store.exportJson(ctx)
        Store.askRestore(ctx, backup).let { q -> assertFalse("nothing deleted, so no number", q.words.contains("at least")); assertFalse(q.setAside) }
        Thread.sleep(3); Store.edit(ctx) { Engine.forget(it, tea, System.currentTimeMillis()); Engine.delete(it, gym, System.currentTimeMillis()) }; remember("Has a cat"); sync(2)
        val q = Store.askRestore(ctx, backup)
        for (w in listOf("1 reminder and 2 memories", "newest edit of each thing wins", "Anything you deleted since this backup stays deleted, on this phone and your PC", "disappears again", "at least 2 things"))
            assertTrue("$w: ${q.words}", q.words.contains(w))
        assertEquals("asking changes nothing", listOf("Has a cat", "Likes chess"), memories())
        Store.importJson(ctx, backup); assertEquals(listOf("Likes chess", "Likes tea"), memories()); sync(4)
        assertEquals("as he was told", listOf("Has a cat", "Likes chess"), memories()); assertEquals(0, Store.read(ctx) { it.tasks.size })
        // the same words when what's saved can't be read
        restart(); assertTrue(state.setReadable(false))
        val any = Store.askRestore(ctx, backup)
        assertEquals("Restore Anyway?", any.title); assertTrue(any.setAside); assertTrue(any.words, any.words.contains("stays deleted, on this phone and your PC") && any.words.contains("moved aside"))
    }

    @Test fun aDeletionThatHasntReachedTheOthersIsUndoneByARestoreAsTheQuestionSays() {
        val tea = remember("Likes tea"); sync(2); val backup = Store.exportJson(ctx); Thread.sleep(3)
        Store.edit(ctx) { Engine.forget(it, tea, System.currentTimeMillis()) }; Sync.noteDeleted(ctx, "memory", listOf(tea))   // offline: no sync
        assertTrue(Store.askRestore(ctx, backup).words.contains("Only a deletion that hasn't reached your other devices yet is undone."))
        Store.importJson(ctx, backup); sync(4); nothingLost("Likes tea")
    }

    @Test fun beforeARestoreAPhoneThatIsntLinkedSaysWhatIsTrueThere() {
        link(null); val tea = remember("Likes tea"); val backup = Store.exportJson(ctx)
        Store.edit(ctx) { Engine.forget(it, tea, System.currentTimeMillis()) }; remember("Has a cat")
        val q = Store.askRestore(ctx, backup)
        assertFalse(q.words, q.words.contains("PC") || q.words.contains("stays deleted") || q.words.contains("sync"))
        for (w in listOf("will be gone", "comes back", "at least 1 thing.")) assertTrue("$w: ${q.words}", q.words.contains(w))
        Store.importJson(ctx, backup); assertEquals("as he was told", listOf("Likes tea"), memories())
    }

    /** No restore starts without the question: the one place that restores is the sheet's own button. */
    @Test fun onlyTheSheetsButtonRestores() {
        val src = File("src/main/java/com/anjy/atlas")
        val calls = src.walk().filter { it.extension == "kt" }.flatMap { f -> Regex("Store\\.importJson\\(").findAll(f.readText()).map { f.name } }.toList()
        assertEquals(listOf("MainActivity.kt"), calls)
        val m = File(src, "MainActivity.kt").readText()
        val ask = m.indexOf("Store.askRestore("); val sheet = m.indexOf("sheet(", ask); val tap = m.indexOf("onPrimary =", sheet); val go = m.indexOf("Store.importJson(")
        assertTrue(ask in 0 until sheet && sheet < tap && tap < go && go - ask < 900)
    }
}

/** The same with the Rust sync engine, over HTTP to the same [PretendCloud]. */
class RustSyncAfterDamageTest : SyncAfterDamageTest() {
    override fun engines() {
        assertTrue("the Rust core must load for this test: ${RustCore.failure}", RustCore.enabled)
        RustParts.restartForTests(); RustSync.fallbacks.set(0); RustSync.testBase = PretendCloud.serve()
    }
    @After fun itReallyRan() = assertEquals("the Kotlin sync stepped in", 0, RustSync.fallbacks.get())
}
