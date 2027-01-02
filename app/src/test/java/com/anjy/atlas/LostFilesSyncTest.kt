package com.anjy.atlas

import android.content.Context
import android.content.ContextWrapper
import android.content.SharedPreferences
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
 * conversations with bots (threads.json), the chat (chat.json), the bots' jobs (bots.json) and the other device's jobs (bot-mirror.json). Two made-up devices with
 * the real [Sync], one after the other in this process, and a pretend cloud between them ([PretendCloud]).
 */
open class LostFilesSyncTest {
    /** Which sync engine: Kotlin here, Rust in [RustLostFilesSyncTest]. */
    protected open fun engines() {}
    /** A settings file in memory. */
    private class Prefs : SharedPreferences {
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
    private class Device(name: String) {
        val prefs = HashMap<String, Prefs>()
        val dir: File = Files.createTempDirectory("atlas-lost-$name").toFile()
        val ctx: Context = object : ContextWrapper(null) {
            override fun getFilesDir(): File = dir
            override fun getApplicationContext(): Context = this
            override fun getSharedPreferences(name: String, mode: Int): SharedPreferences = prefs.getOrPut(name) { Prefs() }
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
        Conversation.messages.clear(); set(Conversation::class.java, "loaded", false); set(Conversation::class.java, "latest", null)
        for (c in listOf(Conversation::class.java to "closed", Bots::class.java to "held")) try { set(c.first, c.second, false) } catch (_: NoSuchFieldException) {}
    }
    @Before fun up() {
        KeptFile.retryMs = 0; engines()
        cloud = PretendCloud(); PretendCloud.now = cloud; start(phone)
        val box = object : SecretStore.Box { override fun seal(plain: ByteArray) = plain; override fun open(sealed: ByteArray) = sealed }
        val kv = SecretsTest.MapKv("plain"); kv.m["sync_code"] = code
        set(Secrets::class.java, "store", SecretStore(kv, SecretsTest.MapKv("sealed"), box, Secrets::isSecret, Secrets::obsolete, {}, { it.run() }))
        assertTrue(Sync.linked(ctx)); for (d in listOf(other, phone)) { start(d); Store.edit(ctx) { it.settings.name = "A" } }
    }
    @After fun down() {
        start(phone); KeptFile.retryMs = 2_000; PretendCloud.close(); PretendCloud.now = null; RustSync.testBase = null; RustParts.restartForTests(); set(Secrets::class.java, "store", null)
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
        theOthersJob(); shut("bot-mirror.json"); start(phone); sync()
        assertEquals(emptyList<String>(), cloud.deleted("botview")); assertEquals(1, BotMirror.others(ctx).size); assertEquals("out of the way, not deleted", 1, kept("bot-mirror.json").size)
    }

    private fun aJob(): ByteArray {
        file("bots.json").writeText(BotJob.listJson(listOf(BotJob("j1", "goal", "", System.currentTimeMillis()).apply { state = BotRules.COMPLETED; updatedAt = createdAt })))
        Bots.open(ctx); sync(); assertNotNull(cloud.rows["botview:j1"]); start(phone); return file("bots.json").readBytes()
    }
    @Test fun aDamagedJournalIsKeptAndItsJobsStillShowOnTheOtherDevice() {
        aJob(); val broken = breakIt("bots.json"); Bots.open(ctx); assertEquals(0, Bots.jobs.size); sync()
        assertEquals(emptyList<String>(), cloud.deleted("botview")); assertEquals(broken, kept("bots.json").single().readText())
        assertTrue(Bots.notice(), Bots.notice().orEmpty().contains("was damaged")); Bots.dismissNotice(); assertNull(Bots.notice())
    }
    /** V127-T3: it may be whole, so it's tried again, not moved. */
    @Test fun anUnreadJournalIsLeftAloneAndTriedAgain() {
        val before = aJob(); shut("bots.json"); Bots.open(ctx); sync(); assertEquals(0, Bots.jobs.size)
        assertTrue(Bots.notice(), Bots.notice().orEmpty().contains("couldn't read")); assertEquals(emptyList<File>(), kept("bots.json"))
        file("bots.json").setReadable(true); assertArrayEquals("nothing was written", before, file("bots.json").readBytes())
        assertNull(Bots.notice()); assertEquals(listOf("j1"), Bots.jobs.map { it.id }); sync(); assertEquals(emptyList<String>(), cloud.deleted("botview"))
    }

    /**
     * V127-T1: he opens a bot's conversation, or writes in it, before the first sync after the damage is over. It is made anew and newer than
     * the full one, and used to replace it in the cloud. [sentByPhone]: whose copy the cloud has must not matter.
     */
    private fun madeAnew(sentByPhone: Boolean) {
        val full = """{"v":2,"threads":[{"id":"dm-sp-a","kind":"direct","title":"A","participants":["user","sp-a"],"updatedAt":5,"messages":[{"id":"m1","at":5,"from":"user","text":"hello","mentions":[]}]}],"local":{"since":1,"seen":{}}}"""
        start(if (sentByPhone) phone else other); file("threads.json").writeText(full); Threads.open(ctx); sync()
        start(if (sentByPhone) other else phone); Threads.open(ctx); sync(); start(phone); Threads.open(ctx); sync(); start(phone)
        fun texts() = Threads.get("dm-sp-a")?.messages?.map { it.text }
        breakIt("threads.json"); Threads.open(ctx); assertNull(texts())
        Threads.direct("sp-a", "A").let { it.messages.add(ThreadRules.Msg("m2", System.currentTimeMillis(), "user", "new")); it.updatedAt = System.currentTimeMillis() }
        sync(); assertEquals("the phone", listOf("hello", "new"), texts())
        val row = cloud.rows.getValue("thread:dm-sp-a").item; assertEquals("the cloud", 2, JSONObject(Sync.decrypt(code, row.getString("payload"))).getJSONArray("messages").length())
        start(other); Threads.open(ctx); sync(); assertEquals("the other device", listOf("hello", "new"), texts())
    }
    @Test fun aConversationMadeAnewIsPutTogetherWithTheWholeOne() = madeAnew(true)
    @Test fun alsoWhenTheOtherDeviceHadSentIt() = madeAnew(false)

    private fun fromOther(kind: String, id: String, json: JSONObject) = cloud.put(JSONObject().put("kind", kind).put("id", id).put("updated_ms", System.currentTimeMillis()).put("device", "the-pc").put("payload", Sync.encrypt(code, json.toString())))
    private fun memories() = Store.read(ctx) { s -> s.memories.map { it.text } }

    /** V127-T4: what comes after a record whose file can't be read still arrives, and that record does once it can be. */
    @Test fun aFileThatStaysUnreadHoldsUpNothingElse() {
        talk(); shut("threads.json"); Threads.open(ctx)
        fromOther("thread", "th-1", JSONObject("""{"id":"th-1","kind":"group","title":"Plans","participants":["user","sp-a","sp-b"],"updatedAt":9,"messages":[{"id":"m1","at":5,"from":"user","text":"hello","mentions":[]},{"id":"m9","at":9,"from":"sp-a","text":"from the PC","mentions":[]}]}"""))
        fromOther("memory", "p1", JSONObject("""{"id":"p1","text":"Has a cat","createdAt":5}"""))
        sync(); assertEquals(listOf("Has a cat"), memories())
        file("threads.json").setReadable(true); sync(); assertEquals(listOf("hello", "from the PC"), said()); assertEquals(emptyList<String>(), cloud.deleted("thread"))
    }

    // ---- V127-T2: the chat

    private val picture get() = file("attachments/pic.jpg")
    private fun chat(): ByteArray {
        picture.parentFile!!.mkdirs(); picture.writeText("a picture"); picture.setLastModified(System.currentTimeMillis() - 86_400_000)
        file("chat.json").writeText("""[{"id":"c1","user":true,"text":"hello","source":"You","at":5,"steps":[],"media":[{"path":"${picture.absolutePath}","mime":"image/jpeg","name":"pic.jpg"}]},{"id":"c2","user":false,"text":"Hi.","source":"Atlas","at":6,"steps":[],"media":[]}]""")
        Conversation.load(ctx); sync(); assertNotNull(cloud.rows["chat:c1"]); start(phone); return file("chat.json").readBytes()
    }
    private fun texts() = Conversation.messages.map { it.text }
    /** A message that's saved, with time for the cleaning up behind it. */
    private fun more(text: String) { Conversation.postFromBot(ctx, text); Thread.sleep(700) }

    @Test fun aDamagedChatIsKeptWithItsPicturesAndComesBack() {
        chat(); val broken = breakIt("chat.json"); Conversation.load(ctx)
        assertTrue(Conversation.notice(ctx), Conversation.notice(ctx).orEmpty().contains("was damaged")); assertEquals(broken, kept("chat.json").single().readText())
        more("Done with it."); assertTrue("its picture stays", picture.exists())
        sync(); assertEquals(listOf("hello", "Hi.", "Done with it."), texts()); assertEquals(emptyList<String>(), cloud.deleted("chat"))
        Conversation.dismissNotice(ctx); assertNull(Conversation.notice(ctx))
    }
    @Test fun anUnreadChatIsLeftAloneWithItsPicturesAndTriedAgain() {
        val before = chat(); shut("chat.json"); Conversation.load(ctx); more("Done with it.")
        assertTrue(Conversation.notice(ctx), Conversation.notice(ctx).orEmpty().contains("couldn't read"))
        fromOther("memory", "p1", JSONObject("""{"id":"p1","text":"Has a cat","createdAt":5}""")); sync(); assertEquals("the rest still syncs", listOf("Has a cat"), memories())
        file("chat.json").setReadable(true); assertArrayEquals("nothing was written", before, file("chat.json").readBytes()); assertTrue("its picture stays", picture.exists())
        assertNull(Conversation.notice(ctx)); assertEquals(listOf("hello", "Hi.", "Done with it."), texts()); Conversation.saved(ctx); assertTrue(file("chat.json").readText().contains("Done with it."))
        assertEquals(1, Conversation.messages.first().media.size); assertEquals(emptyList<File>(), kept("chat.json"))
    }

    /** V127-T7: an empty copy names no picture, and a saved chat that can't be read now may still hold one. */
    @Test fun noPictureGoesWithAnEmptyChatFileOrAnUnreadSavedChat() {
        chat(); file("chat.json").writeText(""); Conversation.load(ctx); more("Done with it."); assertTrue("the chat's picture", picture.exists())
        file("unopened").deleteRecursively(); file("chats").mkdirs(); val saved = file("chats/c-1.json"); saved.writeText("""[{"id":"o1","user":true,"text":"old","at":1,"media":[{"path":"${picture.absolutePath}","mime":"image/jpeg","name":"pic.jpg"}]}]""")
        set(ChatArchive::class.java, "media", null); assertTrue(saved.setReadable(false)); more("And more."); assertTrue("the saved chat's picture", picture.exists())
        saved.setReadable(true); more("And more."); assertTrue("it is that chat's", picture.exists())
        assertTrue(saved.delete()); set(ChatArchive::class.java, "media", null); more("And more."); assertFalse("nothing speaks of it any more", picture.exists())
    }

    /** V127-T9: no new chat that the old one would come back into, and nothing that waits for a file here is said to need a newer Atlas. */
    @Test fun whileTheChatCantBeReadNewChatWaitsAndNothingNeedsANewerAtlas() {
        chat(); shut("chat.json"); Conversation.load(ctx); more("Done with it."); assertNull(Conversation.newChat(ctx)); assertEquals(listOf("Done with it."), texts())
        fromOther("chat", "c9", JSONObject("""{"id":"c9","user":true,"text":"from the PC","source":"You","at":7,"steps":[]}""")); fromOther("neverheardof", "n1", JSONObject("""{"id":"n1"}"""))
        sync(); assertEquals("only the one of a kind this Atlas doesn't know", 1, Sync.status(ctx).waitingKinds)
        file("chat.json").setReadable(true); sync(); assertTrue(texts().toString(), texts().containsAll(listOf("hello", "from the PC", "Done with it.")))
    }

    /** V127-T10: both write in the same conversation before they sync. */
    @Test fun whatIsSaidOnBothDevicesAtOnceIsOnBoth() {
        talk()
        fun say(text: String) { Threads.get("th-1")!!.let { it.messages.add(ThreadRules.Msg(text, System.currentTimeMillis(), "user", text)); it.updatedAt = System.currentTimeMillis() }; Threads.markSeen("th-1") }
        Threads.open(ctx); say("on the phone"); start(other); Threads.open(ctx); Thread.sleep(5); say("on the other"); sync()
        start(phone); Threads.open(ctx); sync(); assertEquals(listOf("hello", "on the phone", "on the other"), said())
        start(other); Threads.open(ctx); sync(); assertEquals(listOf("hello", "on the phone", "on the other"), said())
    }

    /** V127-T5: a file that is gone altogether was lost too. */
    @Test fun aMissingFileIsNoDeletionEither() {
        talk(); theOthersJob(); start(phone); assertTrue(file("threads.json").delete()); assertTrue(file("bot-mirror.json").delete()); assertTrue(file("botx.json").delete())
        Threads.open(ctx); sync(); assertEquals(emptyList<String>(), cloud.deleted("botview") + cloud.deleted("specialist")); assertEquals(1, BotMirror.others(ctx).size); bothHaveIt()
    }

    // ---- two saves at the same moment: the older one reaches the file last

    /** [older] makes its text and has to wait at the file ([of]'s own lock) while this phone syncs. Then it gets to write. */
    private fun anOlderSaveComesLast(of: Any, older: () -> Unit) {
        val t = Thread { try { older() } catch (_: Exception) {} }
        synchronized(of) {
            t.start(); val until = System.currentTimeMillis() + 10_000
            while (t.state != Thread.State.BLOCKED) { assertTrue("the older save never got there: ${t.state}", t.isAlive && System.currentTimeMillis() < until); Thread.sleep(2) }
            sync(1)
        }
        t.join(10_000); assertFalse(t.isAlive)
    }
    @Test fun aSkillSyncBroughtStaysInTheFileWhenAnOlderSaveComesLast() {
        sync(); fromOther("skill", "s1", JSONObject("""{"id":"s1","name":"s1","steps":"x","updatedAt":5}"""))
        anOlderSaveComesLast(BotExtras) { BotExtras.editPolicy { it.put("level", "careful") } }
        assertEquals(listOf("s1"), BotExtras.skills.map { it.optString("id") })
        start(phone); sync(); assertEquals("deleted for everyone", emptyList<String>(), cloud.deleted("skill")); assertEquals(listOf("s1"), BotExtras.skills.map { it.optString("id") })
        assertEquals("what he changed meanwhile too", "careful", BotExtras.policySnapshot().optString("level"))
    }
    @Test fun soDoesAConversation() {
        talk(); Threads.open(ctx); sync()
        fromOther("thread", "th-2", JSONObject("""{"id":"th-2","kind":"group","title":"New","participants":["user","sp-a","sp-b"],"updatedAt":9,"messages":[{"id":"n1","at":9,"from":"sp-a","text":"from the PC","mentions":[]}]}"""))
        anOlderSaveComesLast(Threads) { Threads.markSeen("th-1") }
        start(phone); Threads.open(ctx); sync(); assertEquals("deleted for everyone", emptyList<String>(), cloud.deleted("thread")); assertNotNull(Threads.get("th-2")); assertEquals(listOf("hello"), said())
    }
    /** What a trigger has started is not forgotten: after a restart it would start again. */
    @Test fun anOlderSaveOfTheTriggersNeverComesLast() {
        val at = java.util.concurrent.CountDownLatch(1); val go = java.util.concurrent.CountDownLatch(1); lateinit var slow: Thread
        val c = object : ContextWrapper(null) { override fun getFilesDir(): File { if (Thread.currentThread() === slow) { at.countDown(); go.await() }; return here.dir }; override fun getApplicationContext(): Context = this }
        val was = field(TrigRun::class.java, "state").get(null); val save = TrigRun::class.java.getDeclaredMethod("save").apply { isAccessible = true }
        try {
            set(TrigRun::class.java, "app", c); set(TrigRun::class.java, "state", JSONObject("""{"n":1}"""))
            slow = Thread { save.invoke(TrigRun) }; slow.start(); assertTrue(at.await(10, java.util.concurrent.TimeUnit.SECONDS))   // the older text is made
            set(TrigRun::class.java, "state", JSONObject("""{"n":2}""")); val next = Thread { save.invoke(TrigRun) }; next.start()
            val until = System.currentTimeMillis() + 10_000; while (next.isAlive && next.state != Thread.State.BLOCKED && System.currentTimeMillis() < until) Thread.sleep(2)
            go.countDown(); slow.join(10_000); next.join(10_000); assertEquals(2, JSONObject(file("triggers-state.json").readText()).getInt("n"))
        } finally { go.countDown(); set(TrigRun::class.java, "state", was) }
    }

    /** V127-T6: he is told what is true: nothing comes back by itself without another device, and a full disk is named. */
    @Test fun theWordsAreTrue() {
        talk(); breakIt("threads.json"); file("unopened").apply { deleteRecursively(); writeText("no room here") }; val before = file("threads.json").readBytes()
        Threads.open(ctx); assertTrue(Threads.notice(), Threads.notice().orEmpty().contains("storage may be full")); assertArrayEquals(before, file("threads.json").readBytes())
        file("unopened").delete(); assertTrue(Threads.notice(), Threads.notice().orEmpty().contains("Syncing brings back"))
        set(Secrets::class.java, "store", SecretStore(SecretsTest.MapKv("plain"), SecretsTest.MapKv("sealed"), object : SecretStore.Box { override fun seal(plain: ByteArray) = plain; override fun open(sealed: ByteArray) = sealed }, Secrets::isSecret, Secrets::obsolete, {}, { it.run() }))
        assertTrue(Threads.notice(), Threads.notice().orEmpty().contains("isn't linked"))
    }
}

/** The same with the Rust sync engine, over HTTP to the same [PretendCloud]. */
class RustLostFilesSyncTest : LostFilesSyncTest() {
    override fun engines() {
        assertTrue("the Rust core must load for this test: ${RustCore.failure}", RustCore.enabled)
        RustParts.restartForTests(); RustSync.fallbacks.set(0); RustSync.testBase = PretendCloud.serve()
    }
    @After fun itReallyRan() = assertEquals("the Kotlin sync stepped in", 0, RustSync.fallbacks.get())
}
