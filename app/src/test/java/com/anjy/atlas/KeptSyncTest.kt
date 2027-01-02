package com.anjy.atlas

import android.content.Context
import android.content.ContextWrapper
import android.content.SharedPreferences
import com.anjy.atlas.core.Engine
import org.json.JSONArray
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import java.io.File
import java.nio.file.Files

/**
 * KEPT-R1: whenever this device's records come from somewhere else than last time (an older database, a file that was put back),
 * what they lack is never taken for deleted. Two made-up devices with the real [Store], its real database and the real [Sync], one
 * after the other in this process, and a pretend cloud between them ([PretendCloud]). Nothing leaves this process.
 */
open class KeptSyncTest {
    /** Which sync engine: Kotlin here, Rust in [RustKeptSyncTest]. */
    protected open fun engines() {}
    private class Device(val name: String) {
        val dir: File = Files.createTempDirectory("atlas-kept-$name").toFile()
        val prefs = HashMap<String, RustPartsTest.Prefs>()
        val ctx: Context = object : ContextWrapper(null) {
            override fun getFilesDir(): File = dir
            override fun getApplicationContext(): Context = this
            override fun getSharedPreferences(name: String, mode: Int): SharedPreferences = prefs.getOrPut(name) { RustPartsTest.Prefs() }
        }
        val file get() = File(dir, "atlas-state.json")
        val db get() = File(dir, "atlas.db")
        fun openDb() = dir.walk().filter { it.isFile }.forEach { it.setReadable(true); it.setWritable(true) }
        init { file.writeText(JSONObject().put("schema", 1).put("deviceId", name).put("settings", JSONObject().put("name", "A")).put("tasks", JSONArray()).put("log", JSONArray()).put("memories", JSONArray()).toString()) }
    }
    private val phone = Device("a-phone"); private val pc = Device("b-pc")
    private var now = phone
    private val ctx get() = now.ctx
    private lateinit var cloud: PretendCloud
    private val code = Sync.newCode()

    private fun set(c: Class<*>, name: String, value: Any?) = c.getDeclaredField(name).apply { isAccessible = true }.set(null, value)
    private fun clear(name: String) { when (val v = Threads::class.java.getDeclaredField(name).apply { isAccessible = true }.get(null)) { is MutableCollection<*> -> v.clear(); is MutableMap<*, *> -> v.clear() } }
    /** Atlas starts again: nothing in memory. */
    private fun restart() {
        RustStore.closeForTests(); RustParts.restartForTests(); RustParts.init(ctx)
        set(Store::class.java, "cached", null); set(Store::class.java, "closed", false); set(BotExtras::class.java, "loaded", false)
        for (n in listOf("threads", "links", "seen")) clear(n); set(Threads::class.java, "loaded", false); set(Threads::class.java, "closed", false); set(Threads::class.java, "aside", null); Sync.kinds.remove("thread")
    }
    private fun on(d: Device) { now = d; restart() }

    @Before fun up() {
        KeptFile.retryMs = 0; RustCore.forceKotlin = false; RustStore.forceKotlin = false; RustParts.forTests = true
        assertTrue("the Rust core must load for this test: ${RustCore.failure}", RustCore.enabled)
        cloud = PretendCloud(); PretendCloud.now = cloud
        val box = object : SecretStore.Box { override fun seal(plain: ByteArray) = plain; override fun open(sealed: ByteArray) = sealed }
        val kv = SecretsTest.MapKv("plain"); kv.m["sync_code"] = code
        set(Secrets::class.java, "store", SecretStore(kv, SecretsTest.MapKv("sealed"), box, Secrets::isSecret, Secrets::obsolete, {}, { it.run() }))
        on(phone); engines(); assertTrue(Sync.linked(ctx))
    }
    @After fun down() {
        for (d in listOf(phone, pc)) d.openDb()
        restart(); KeptFile.retryMs = 2_000; RustParts.restartForTests(); RustParts.forTests = false; RustStore.forceKotlin = false; RustStore.fallbacks.set(0)
        PretendCloud.close(); PretendCloud.now = null; RustSync.testBase = null; set(Secrets::class.java, "store", null)
        for (d in listOf(phone, pc)) d.dir.deleteRecursively()
    }

    private fun remember(what: String) = Store.edit(ctx) { Engine.remember(it, what, System.currentTimeMillis()).id }
    private fun memories() = Store.read(ctx) { s -> s.memories.map { it.text }.sorted() }
    private fun sync(times: Int = 2) = repeat(times) { var r = Sync.runOnce(ctx); if (r == "Syncing again.") r = Sync.runOnce(ctx); assertTrue(r, r.startsWith("Synced")) }
    private fun shutDb() { restart(); assertTrue(now.db.setReadable(false, false)); assertTrue(now.db.setWritable(false, false)); assertFalse("this test needs a file it can't read (is it running as root?)", now.db.canRead()) }
    private fun bothHave(vararg what: String) {
        on(phone); sync(3); assertEquals("deleted for everyone", emptyList<String>(), cloud.deleted("memory")); assertEquals("the phone", what.toList().sorted(), memories())
        on(pc); sync(3); assertEquals("deleted for everyone", emptyList<String>(), cloud.deleted("memory")); assertEquals("the PC", what.toList().sorted(), memories())
    }

    /** The reviewer's path: the database can't be opened, he adds something and it syncs; then that file is damaged, and the older database opens again. */
    @Test fun anOlderDatabaseThatOpensAgainDeletesNothing() {
        val tea = remember("Likes tea"); sync(); on(pc); sync(); assertEquals(listOf("Likes tea"), memories())
        on(phone); shutDb(); remember("Likes chess"); sync(); on(pc); sync(); assertEquals(listOf("Likes chess", "Likes tea"), memories())
        on(phone); phone.openDb(); phone.file.writeText(phone.file.readText().dropLast(40)); restart()
        assertEquals("the older database", listOf("Likes tea"), memories())
        val said = Store.damage(ctx)
        assertTrue("he is told: $said", said.orEmpty().contains("atlas-state.unreadable-") && said.orEmpty().contains("may be missing"))
        bothHave("Likes chess", "Likes tea")
        on(phone); assertNull("sync brought it back", Store.damage(ctx))
        // and what he deletes himself still goes, everywhere
        Store.edit(ctx) { Engine.forget(it, tea, System.currentTimeMillis()) }; sync(); assertEquals(listOf(tea), cloud.deleted("memory"))
        on(pc); sync(); assertEquals(listOf("Likes chess"), memories())
    }

    /** The core's own mirror damaged: the database has everything, so nothing starts over and nothing is said. */
    @Test fun aDamagedMirrorIsNoNews() {
        remember("Likes tea"); sync(); restart(); phone.file.writeText(phone.file.readText().dropLast(40)); restart()
        assertEquals(listOf("Likes tea"), memories()); assertNull(Store.damage(ctx)); assertTrue(Sync.place(ctx).has("cursor"))
        bothHave("Likes tea")
    }

    /** An older atlas-state.json that was put back (a copy of the phone's files), with the database and without. */
    @Test fun anOlderFileThatWasPutBackDeletesNothing() {
        for (old in listOf(false, true)) {
            RustStore.forceKotlin = old; on(phone); val n = if (old) "2" else "1"
            remember("Likes tea $n"); sync(); val before = phone.file.readBytes()
            remember("Likes chess $n"); sync(); on(pc); sync(); on(phone)
            phone.file.writeBytes(before); restart(); assertFalse("the older file", "Likes chess $n" in memories())
            bothHave(*(if (old) arrayOf("Likes tea 1", "Likes chess 1", "Likes tea 2", "Likes chess 2") else arrayOf("Likes tea 1", "Likes chess 1")))
        }
    }

    private val threads get() = File(now.dir, "threads.json")
    private fun talk() {
        threads.writeText("""{"v":2,"threads":[{"id":"th-1","kind":"group","title":"Plans","participants":["user","sp-a","sp-b"],"updatedAt":5,"messages":[{"id":"m1","at":5,"from":"user","text":"hello","mentions":[]}]}],"local":{"since":1,"seen":{}}}""")
        Threads.open(ctx); sync(); assertNotNull(cloud.rows["thread:th-1"])
    }

    /** One fault was enough, also in 0.12.6 and 0.12.7: the phone's damaged threads.json read as "no conversations", and sync deleted them on the PC. */
    @Test fun aDamagedConversationsFileDeletesNoConversation() {
        talk(); restart(); val broken = threads.readText().dropLast(20); threads.writeText(broken)
        Threads.open(ctx); sync(3)
        assertEquals(emptyList<String>(), cloud.deleted("thread")); assertEquals("hello", Threads.get("th-1")?.messages?.single()?.text)
        assertEquals("kept, byte for byte", broken, File(now.dir, "unopened").listFiles()!!.single { it.name.startsWith("threads.json.") }.readText())
    }

    /** And one that can't be read just now is left alone, and comes back by itself. */
    @Test fun anUnreadableConversationsFileIsLeftAlone() {
        talk(); restart(); val before = threads.readBytes(); assertTrue(threads.setReadable(false)); assertFalse("this test needs a file it can't read (is it running as root?)", threads.canRead())
        Threads.open(ctx); sync(3)
        threads.setReadable(true); assertArrayEquals(before, threads.readBytes()); assertEquals(emptyList<String>(), cloud.deleted("thread"))
        sync(); assertEquals("hello", Threads.get("th-1")?.messages?.single()?.text); assertEquals(emptyList<String>(), cloud.deleted("thread"))
    }
}

/** The same with the Rust sync engine, over HTTP to the same [PretendCloud]. */
class RustKeptSyncTest : KeptSyncTest() {
    override fun engines() { RustSync.fallbacks.set(0); RustSync.testBase = PretendCloud.serve() }
    @After fun itReallyRan() = assertEquals("the Kotlin sync stepped in", 0, RustSync.fallbacks.get())
}
