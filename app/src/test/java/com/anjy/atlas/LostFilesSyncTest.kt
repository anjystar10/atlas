package com.anjy.atlas

import android.content.Context
import android.content.ContextWrapper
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
 * A file of the phone's that is damaged or can't be read never looks like "nothing here", which sync would pass on as deletions: the
 * conversations with bots (threads.json), the bots' jobs (bots.json) and the other device's jobs (bot-mirror.json). Two made-up devices with
 * the real [Sync], one after the other in this process, and a pretend cloud between them ([PretendCloud]).
 */
class LostFilesSyncTest {
    private class Device(name: String) {
        val dir: File = Files.createTempDirectory("atlas-lost-$name").toFile()
        val ctx: Context = object : ContextWrapper(null) {
            override fun getFilesDir(): File = dir
            override fun getApplicationContext(): Context = this
        }
    }
    private val phone = Device("phone"); private val other = Device("other")
    private var here = phone
    private val ctx get() = here.ctx
    private lateinit var cloud: PretendCloud
    private val code = Sync.newCode()

    private fun field(c: Class<*>, name: String) = c.getDeclaredField(name).apply { isAccessible = true }
    private fun set(c: Class<*>, name: String, value: Any?) = field(c, name).set(null, value)
    /** Atlas starts again on [d]: nothing in memory. */
    private fun start(d: Device) {
        here = d; set(Store::class.java, "cached", null); set(Store::class.java, "closed", false); set(BotExtras::class.java, "loaded", false)
        for (n in listOf("threads", "links", "seen")) when (val v = field(Threads::class.java, n).get(null)) { is MutableCollection<*> -> v.clear(); is MutableMap<*, *> -> v.clear() }
        for (n in listOf("closed" to false, "aside" to null)) try { set(Threads::class.java, n.first, n.second) } catch (_: NoSuchFieldException) {}
        set(Threads::class.java, "loaded", false); Sync.kinds.remove("thread"); Bots.jobs.clear(); set(Bots::class.java, "loaded", false)
    }
    @Before fun up() {
        cloud = PretendCloud(); PretendCloud.now = cloud; start(phone)
        val box = object : SecretStore.Box { override fun seal(plain: ByteArray) = plain; override fun open(sealed: ByteArray) = sealed }
        val kv = SecretsTest.MapKv("plain"); kv.m["sync_code"] = code
        set(Secrets::class.java, "store", SecretStore(kv, SecretsTest.MapKv("sealed"), box, Secrets::isSecret, Secrets::obsolete, {}, { it.run() }))
        assertTrue(Sync.linked(ctx)); for (d in listOf(other, phone)) { start(d); Store.edit(ctx) { it.settings.name = "A" } }
    }
    @After fun down() {
        start(phone); PretendCloud.now = null; set(Secrets::class.java, "store", null)
        for (d in listOf(phone, other)) { d.dir.walk().forEach { it.setReadable(true) }; d.dir.deleteRecursively() }
    }
    private fun sync(times: Int = 3) = repeat(times) { var r = Sync.runOnce(ctx); if (r == "Syncing again.") r = Sync.runOnce(ctx); assertTrue(r, r.startsWith("Synced")) }
    private fun file(name: String) = File(here.dir, name)
    private fun shut(name: String) { assertTrue(file(name).setReadable(false)); assertFalse("this test needs a file it can't read (is it running as root?)", file(name).canRead()) }
    private fun breakIt(name: String): String = file(name).readText().dropLast(20).also { file(name).writeText(it) }
    private fun kept(name: String) = file("unopened").listFiles().orEmpty().filter { it.name.startsWith("$name.") }
    private fun said() = Threads.get("th-1")?.messages?.map { it.text }

    /** A conversation made on the phone, and on the other device too. */
    private fun talk() {
        file("threads.json").writeText("""{"v":2,"threads":[{"id":"th-1","kind":"group","title":"Plans","participants":["user","sp-a","sp-b"],"updatedAt":5,"messages":[{"id":"m1","at":5,"from":"user","text":"hello","mentions":[]}]}],"local":{"since":1,"seen":{}}}""")
        Threads.open(ctx); sync(); start(other); Threads.open(ctx); sync(); assertEquals(listOf("hello"), said()); start(phone)
    }
    private fun bothHaveIt() {
        assertEquals("deleted for everyone", emptyList<String>(), cloud.deleted("thread")); assertEquals("the phone", listOf("hello"), said())
        start(other); Threads.open(ctx); sync(); assertEquals("the other device", listOf("hello"), said()); start(phone)
    }

    @Test fun damagedConversationsComeBackAndHeIsTold() {
        talk(); val broken = breakIt("threads.json"); Threads.open(ctx)
        assertTrue(Threads.notice(), Threads.notice().orEmpty().contains("was damaged")); assertEquals("kept, byte for byte", broken, kept("threads.json").single().readText())
        sync(); bothHaveIt()
        Threads.open(ctx); assertNotNull("also after a restart, until he has read it", Threads.notice()); Threads.dismissNotice(); start(phone); Threads.open(ctx); assertNull(Threads.notice())
        assertEquals(listOf("hello"), said())
    }

    @Test fun unreadConversationsAreLeftAloneAndTriedAgain() {
        talk(); val before = file("threads.json").readBytes(); shut("threads.json"); Threads.open(ctx); sync()
        assertTrue(Threads.notice(), Threads.notice().orEmpty().contains("couldn't read"))
        file("threads.json").setReadable(true); assertArrayEquals("nothing was written", before, file("threads.json").readBytes()); assertEquals(emptyList<String>(), cloud.deleted("thread"))
        sync(); bothHaveIt(); assertEquals(emptyList<File>(), kept("threads.json"))
    }

    @Test fun aConversationHeDeletesStillGoesEverywhere() {
        talk(); Threads.open(ctx); Threads.remove("th-1"); sync(); assertEquals(listOf("th-1"), cloud.deleted("thread"))
        start(other); Threads.open(ctx); sync(); assertNull(said())
    }

    private fun theOthersJob() {
        cloud.put(JSONObject().put("kind", "botview").put("id", "j9").put("updated_ms", System.currentTimeMillis()).put("device", "the-pc")
            .put("payload", Sync.encrypt(code, JSONObject().put("id", "j9").put("device", "the-pc").put("goal", "g").put("createdAt", 5).toString())))
        sync(); assertEquals(1, BotMirror.others(ctx).size)
    }
    @Test fun theOtherDevicesJobsAreNotDeletedWithADamagedFile() {
        theOthersJob(); breakIt("bot-mirror.json"); start(phone); sync()
        assertEquals(emptyList<String>(), cloud.deleted("botview")); assertEquals(1, BotMirror.others(ctx).size)
    }
    @Test fun norWithOneThatCantBeReadNow() {
        theOthersJob(); shut("bot-mirror.json"); start(phone); sync(); file("bot-mirror.json").setReadable(true); sync()
        assertEquals(emptyList<String>(), cloud.deleted("botview")); assertEquals(1, BotMirror.others(ctx).size)
    }

    @Test fun jobsInADamagedJournalAreKeptAndStillShownOnTheOtherDevice() {
        for (unread in listOf(false, true)) {
            val id = "j-$unread"; val job = BotJob(id, "goal", "", 5); file("bots.json").writeText(BotJob.listJson(listOf(job)))
            Bots.jobs.clear(); Bots.jobs.addAll(Bots.journal(ctx)); set(Bots::class.java, "loaded", true); sync(); assertNotNull(cloud.rows["botview:$id"])
            start(phone); if (unread) shut("bots.json") else breakIt("bots.json")
            Bots.jobs.addAll(Bots.journal(ctx)); set(Bots::class.java, "loaded", true); assertEquals(0, Bots.jobs.size); sync()
            assertEquals("unread $unread", emptyList<String>(), cloud.deleted("botview")); assertEquals(if (unread) 2 else 1, kept("bots.json").size); start(phone)
        }
    }
}
