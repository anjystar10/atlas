package com.anjy.atlas

import android.content.Context
import android.content.ContextWrapper
import com.anjy.atlas.core.Engine
import org.json.JSONArray
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import java.io.File
import java.nio.file.Files

/**
 * This phone lost its data but kept its id, and everything it had sent is still in the cloud: it comes back, and nothing is
 * deleted anywhere (R27-R7). The real [Sync.runOnce], [Store] and [BotExtras] against [PretendCloud]. The PC's half is
 * desktop/test/synclost.test.mjs.
 */
open class SyncLostTest {
    /** Which engine and which store: the Kotlin ones here (the Rust ones: [RustSyncLostTest], [RustStoreLostTest]). */
    protected open fun engines() {}
    /** Where a new [name] is written first: a folder there, and it can't be saved. */
    protected open fun blocks(name: String) = "$name.new"
    /** Reminders and memories are saved in atlas-state.json itself, so blocking it means they aren't saved. */
    protected open val fileIsTheStore = true
    private lateinit var dir: File
    private lateinit var ctx: Context
    private lateinit var cloud: PretendCloud
    private val code = Sync.newCode()
    /** Called each time Atlas is about to use a file. */
    @Volatile private var onFiles: (() -> Unit)? = null
    private val state get() = File(dir, "atlas-state.json")
    private val place get() = File(dir, "sync-state.json")

    /** Atlas starts again: nothing in memory. */
    private fun afresh() { RustStore.closeForTests(); set(Store::class.java, "cached", null) }
    private fun set(c: Class<*>, name: String, value: Any?) = c.getDeclaredField(name).apply { isAccessible = true }.set(null, value)
    @Before fun up() {
        dir = Files.createTempDirectory("atlas-lost").toFile()
        ctx = object : ContextWrapper(null) { override fun getFilesDir(): File { onFiles?.invoke(); return dir }; override fun getApplicationContext(): Context = this }
        cloud = PretendCloud(); PretendCloud.now = cloud; engines()
        val box = object : SecretStore.Box { override fun seal(plain: ByteArray) = plain; override fun open(sealed: ByteArray) = sealed }
        val kv = SecretsTest.MapKv("plain"); kv.m["sync_code"] = code
        set(Secrets::class.java, "store", SecretStore(kv, SecretsTest.MapKv("sealed"), box, Secrets::isSecret, Secrets::obsolete, {}, { it.run() }))
        afresh(); set(Sync::class.java, "owed", false); bots()
    }
    @After fun down() { onFiles = null; PretendCloud.close(); PretendCloud.now = null; RustSync.testBase = null; RustParts.forTests = false; RustParts.restartForTests(); set(Secrets::class.java, "store", null); afresh(); bots(); dir.deleteRecursively() }
    /** The bots' file is read again at the next sync, as after a restart. */
    private fun bots() { set(BotExtras::class.java, "loaded", false); set(BotExtras::class.java, "closed", false); set(BotExtras::class.java, "held", null); set(BotExtras::class.java, "seeded", false) }

    private fun remember(what: String) = Store.edit(ctx) { Engine.remember(it, what, System.currentTimeMillis()).id }
    private fun memories() = Store.read(ctx) { s -> s.memories.map { it.text }.sorted() }
    private fun sync(times: Int = 1) = repeat(times) { Thread.sleep(3); val r = Sync.runOnce(ctx); assertTrue(r, r.startsWith("Synced")) }
    /** What's on the phone is changed under Atlas (the id stays), and Atlas starts again. */
    private fun becomes(f: (JSONObject) -> Unit) { val o = JSONObject(Store.exportJson(ctx)); f(o); state.writeText(o.toString()); afresh() }
    private fun lose() { val me = Store.read(ctx) { it.deviceId }; becomes { for (k in listOf("tasks", "memories", "log")) it.put(k, JSONArray()) }; assertEquals(me, Store.read(ctx) { it.deviceId }); Sync.forgetProgress(ctx) }
    private fun backup(text: String) { lose(); state.writeText(text); afresh() }
    private fun deleted() = cloud.rows.filter { it.value.deleted }.keys.toList()
    private fun inCloud(k: String) = JSONObject(Sync.decrypt(code, cloud.rows.getValue(k).item.getString("payload")))

    @Test fun whatWasLostComesBackAndNothingIsDeleted() {
        remember("tea"); remember("chess"); Store.edit(ctx) { Engine.create(it, "Gym", System.currentTimeMillis(), System.currentTimeMillis() + 3_600_000) }
        sync(2); lose(); assertEquals(emptyList<String>(), memories()); sync(4)
        assertEquals(listOf("chess", "tea"), memories()); assertEquals(listOf("Gym"), Store.read(ctx) { s -> s.tasks.map { it.title } }); assertEquals(emptyList<String>(), deleted())
    }

    @Test fun alsoWhenTheFirstPullStopsBetweenTwoPages() {
        val all = (1..620).map { "m$it" }; Store.edit(ctx) { s -> all.forEach { Engine.remember(s, it, System.currentTimeMillis()) } }; sync(2); lose()
        cloud.pullsLeft = 1; assertFalse(Sync.runOnce(ctx).startsWith("Synced")); assertTrue(memories().size in 1 until 620); afresh()
        cloud.pullsLeft = Int.MAX_VALUE; sync(3); assertEquals(all.sorted(), memories()); assertEquals(emptyList<String>(), deleted())
    }

    @Test fun aBackupOlderThanTheCloudLosesNothing() {
        val id = remember("tea"); Store.edit(ctx) { s -> repeat(520) { Engine.remember(s, "m$it", System.currentTimeMillis()) } }; sync(2); val old = Store.exportJson(ctx); Thread.sleep(3)
        becomes { o -> o.getJSONArray("memories").let { a -> for (i in 0 until a.length()) if (a.getJSONObject(i).getString("id") == id) a.getJSONObject(i).put("text", "green tea") } }
        remember("chess"); sync(2); assertEquals("green tea", inCloud("memory:$id").getString("text"))
        for (stops in listOf(false, true)) {
            backup(old); assertTrue("tea" in memories())
            if (stops) { cloud.pullsLeft = 1; assertFalse(Sync.runOnce(ctx).startsWith("Synced")); cloud.pullsLeft = Int.MAX_VALUE; afresh() }
            sync(4)
            assertTrue("$stops", memories().containsAll(listOf("green tea", "chess", "m0", "m519"))); assertEquals(522, memories().size)
            assertEquals("green tea", inCloud("memory:$id").getString("text")); assertEquals(emptyList<String>(), deleted())
        }
    }

    @Test fun aDeletionHeReallyMadeStillDeletesAndDoesntComeBack() {
        val id = remember("tea"); remember("chess"); sync(2); val old = Store.exportJson(ctx)
        Store.edit(ctx) { Engine.forget(it, id, System.currentTimeMillis()) }; sync(3); assertEquals(listOf("memory:$id"), deleted()); assertEquals(listOf("chess"), memories())
        lose(); sync(3); assertEquals(listOf("chess"), memories()); backup(old); sync(3); assertEquals(listOf("chess"), memories()); assertEquals(listOf("memory:$id"), deleted())
        // sent, but the answer never came; deleted before the next sync
        val late = remember("late"); sync()
        val st = JSONObject(place.readText()); val fp = st.getJSONObject("sent").remove("memory:$late") as String; st.getJSONObject("seen").remove("memory:$late")
        st.getJSONObject("dirty").put("memory:$late", JSONObject().put("at", System.currentTimeMillis() - 5).put("fp", fp).put("up", true)); place.writeText(st.toString())
        Store.edit(ctx) { Engine.forget(it, late, System.currentTimeMillis()) }; sync(3); assertEquals(listOf("chess"), memories()); assertTrue("memory:$late" in deleted())
    }

    private fun fromPc(kind: String, id: String, json: JSONObject?) = cloud.put(JSONObject().put("kind", kind).put("id", id).put("updated_ms", System.currentTimeMillis()).put("device", "the-pc")
        .put("deleted", json == null).put("payload", if (json == null) "" else Sync.encrypt(code, json.toString())))
    private fun memory(id: String, text: String) = JSONObject().put("id", id).put("text", text).put("createdAt", 5L)
    private fun skill(id: String) = JSONObject().put("id", id).put("name", id).put("steps", "x").put("updatedAt", 5L)
    /** Atlas was killed: nothing is left in memory, and what's on the disk stays. */
    private fun startAgain() { onFiles = null; RustSync.fallbacks.set(0); afresh(); bots() }

    /** Killed at any use of a file while a sync brings things in: nothing is lost here, and nothing is deleted elsewhere (SY-R1). */
    @Test fun killedAtAnyStepNothingIsLostOrDeleted() {
        var n = 0; var killed = true
        while (killed) {
            n++; assertTrue("it never got to the end", n < 600); down(); up()
            remember("mine"); val bye = remember("bye"); sync(2)
            for (i in 1..5) fromPc("memory", "p$i", memory("p$i", "one")); fromPc("skill", "s1", skill("s1")); fromPc("task", "t1", JSONObject().put("id", "t1").put("title", "Gym").put("createdAt", 5L).put("updatedAt", 5L).put("status", "planned"))
            Store.edit(ctx) { Engine.forget(it, bye, System.currentTimeMillis()) }; Thread.sleep(3)
            var seen = 0; killed = false; onFiles = { if (++seen >= n) throw Error("killed") }   // and nothing works from then on
            try { Sync.runOnce(ctx) } catch (e: Error) { if (e.message != "killed") throw e; killed = true }
            val d1 = try { place.readText() } catch (e: Exception) { "$e" }; val d2 = try { File(dir, "botx.json").readText() } catch (e: Exception) { "$e" }; val app1 = System.identityHashCode(BotExtras::class.java.getDeclaredField("app").apply { isAccessible = true }.get(null))
            Thread.sleep(3); startAgain(); fromPc("memory", "p1", memory("p1", "two")); Thread.sleep(3); sync(3)
            if (BotExtras.skills.map { it.getString("id") } != listOf("s1")) BotExtras.diag("STEP $n ${javaClass.simpleName} ctx=${System.identityHashCode(ctx)} appThen=$app1 deleted=${deleted()} PLACE $d1 BOTX $d2 NOW ${File(dir, "botx.json").readText()}", true)
            assertEquals("step $n", listOf("mine", "one", "one", "one", "one", "two"), memories()); assertEquals("step $n", listOf("s1"), BotExtras.skills.map { it.getString("id") }); assertEquals("step $n", listOf("Gym"), Store.read(ctx) { s -> s.tasks.map { it.title } })
            assertEquals("step $n", listOf("memory:$bye"), deleted()); assertEquals("step $n", "two", inCloud("memory:p1").getString("text"))
        }
        assertTrue("too few steps ($n): is it still killed where it should be?", n > 10)
        BotExtras.diag("DONE ${javaClass.simpleName} steps=$n", true)
    }

    /** A file that can't be written: the sync stops, and its place doesn't say it has what isn't saved. */
    @Test fun whatCantBeSavedIsNotNotedAsHere() {
        for (name in listOf("atlas-state.json", "botx.json")) {
            down(); up(); remember("mine"); sync(2); val before = JSONObject(place.readText()).getLong("cursor")
            for (i in 1..3) fromPc("memory", "p$i", memory("p$i", "one")); fromPc("skill", "s1", skill("s1")); val blocked = File(dir, blocks(name)); assertTrue(blocked.mkdir())
            repeat(2) { val r = Sync.runOnce(ctx); assertTrue("$name: $r", r.contains("couldn't save")) }; assertEquals(name, before, JSONObject(place.readText()).getLong("cursor"))
            assertTrue(blocked.delete()); startAgain(); sync(3)
            assertEquals(name, listOf("mine", "one", "one", "one"), memories()); assertEquals(name, listOf("s1"), BotExtras.skills.map { it.getString("id") }); assertEquals(name, emptyList<String>(), deleted())
        }
    }

    /** What he deleted stays deleted when sync's place is lost before it was sent: tried or not (SY-R2). */
    @Test fun aDeletionNotSentYetSurvivesTheLossOfThePlace() {
        for (tried in listOf(true, false)) {
            down(); up(); val id = remember("tea"); remember("chess"); sync(2); Store.edit(ctx) { Engine.forget(it, id, System.currentTimeMillis()) }
            if (tried) { cloud.pullsLeft = 0; assertFalse(Sync.runOnce(ctx).startsWith("Synced")); cloud.pullsLeft = Int.MAX_VALUE } else try { Sync.noteDeleted(ctx, "memory", listOf(id)) } catch (_: RuntimeException) {}   // (noted, then a sync is asked for, which a JVM test can't)
            Sync.forgetProgress(ctx); sync(3); assertEquals("$tried", listOf("chess"), memories()); assertEquals("$tried", listOf("memory:$id"), deleted())
        }
        // one that couldn't be saved is not noted: it would be back here after a restart, and gone from the PC
        down(); up(); File(dir, "botx.json").writeText("""{"skills":[${skill("s1")}],"routines":[],"specialists":[],"policy":{"level":"careful"},"seeded":true}"""); remember("tea"); sync(2); val tea = Store.read(ctx) { it.memories.single().id }
        val gone = File(dir, "sync-gone.json"); val blocked = listOf("botx.json.new", "atlas-state.json.new").map { File(dir, it).also { b -> assertTrue(b.mkdir()) } }
        fun removeSkill() = try { BotExtras.removeSkill("s1") } catch (_: RuntimeException) {}
        removeSkill(); if (fileIsTheStore) try { Store.edit(ctx) { Engine.forget(it, tea, System.currentTimeMillis()) }; Sync.noteDeleted(ctx, "memory", listOf(tea)) } catch (_: Exception) {}
        assertFalse("nothing is noted", gone.exists()); blocked.forEach { assertTrue(it.delete()) }; startAgain(); Sync.forgetProgress(ctx); sync(3)
        assertEquals(listOf("tea"), memories()); assertEquals(listOf("s1"), BotExtras.skills.map { it.getString("id") }); assertEquals(emptyList<String>(), deleted())
        removeSkill(); assertTrue("once it's saved, it is", gone.readText().contains("skill:s1")); sync(2); assertEquals(listOf("skill:s1"), deleted())
        val src = generateSequence(File(System.getProperty("user.dir")!!).absoluteFile) { it.parentFile }.first { File(it, "tools/offer-fixtures.json").exists() }
        for (f in listOf("Tools.kt", "MainActivity.kt")) { val t = File(src, "app/src/main/java/com/anjy/atlas/$f").readText(); assertEquals(f, Regex("Engine\\.(forget|delete)\\(").findAll(t).count(), Regex("Engine\\.(forget|delete)\\([^\n]*Sync\\.noteDeleted\\(").findAll(t).count()) }   // on the same line after the save, which throws when it fails
    }

    /** R19-S1 on a linked phone: the database can't be opened and the old file is gone. No sync goes on without it, and nothing is deleted. */
    @Test fun aDatabaseThatCantBeOpenedStopsTheSync() {
        remember("tea"); remember("chess"); sync(2); if (fileIsTheStore) return   // (no database there)
        val late = remember("not sent yet"); Store.settle(ctx); afresh()
        val db = File(dir, "atlas.db"); assertTrue(db.setReadable(false, false) && db.setWritable(false, false)); assertTrue(state.delete())
        // a change of his in between is what used to start a new file and lose what wasn't sent
        assertThrows(Store.Unread::class.java) { remember("in between") }
        repeat(2) { assertFalse(Sync.runOnce(ctx).startsWith("Synced")); afresh() }
        assertFalse(state.exists()); db.setReadable(true); db.setWritable(true); sync(3)
        assertEquals(listOf("chess", "not sent yet", "tea"), memories()); assertEquals(emptyList<String>(), deleted()); assertTrue("memory:$late" in cloud.rows)
    }

    @Test fun aDamagedBotsFileGetsItsSkillsAndBotsBack() {
        val f = File(dir, "botx.json"); val t = System.currentTimeMillis() - 1000
        f.writeText("""{"skills":[{"id":"sk1","name":"Skill","steps":"x","updatedAt":$t}],"routines":[],"specialists":[{"id":"sp1","v":2,"name":"Scout","access":{"web":"read","trading":"off"},"updatedAt":$t},{"id":"sp-finance","v":2,"name":"Finance Bot","access":{"web":"write","trading":"off"},"updatedAt":$t}],"policy":{"level":"careful","modes":{},"rules":[],"updatedAt":$t},"seeded":true}""")
        sync(2); assertTrue(cloud.rows.keys.containsAll(listOf("skill:sk1", "specialist:sp1", "specialist:sp-finance")))
        f.writeText(f.readText().dropLast(30)); bots(); sync(4)
        assertEquals(listOf("sk1"), BotExtras.skills.map { it.getString("id") }); assertEquals("off", BotExtras.specialistById("sp1")!!.getJSONObject("access").getString("trading"))
        val fin = BotExtras.specialistById("sp-finance")!!; assertFalse(fin.optBoolean("remade")); assertEquals("write", fin.getJSONObject("access").getString("web")); assertEquals(emptyList<String>(), deleted())
    }
}

/** The same losses with the Rust sync engine: it reaches the same [PretendCloud], over HTTP on this computer. */
open class RustSyncLostTest : SyncLostTest() {
    override fun engines() {
        assertTrue("the Rust core must load for this test: ${RustCore.failure}", RustCore.enabled)
        RustParts.restartForTests(); RustSync.fallbacks.set(0); RustSync.testBase = PretendCloud.serve()
    }
    @After fun itReallyRan() { assertEquals("the Kotlin sync stepped in", 0, RustSync.fallbacks.get()); assertTrue("the Rust sync was never asked", PretendCloud.served > 0) }
}

/** And with the Rust store underneath as well. */
class RustStoreLostTest : RustSyncLostTest() {
    override fun engines() { super.engines(); RustParts.forTests = true }
    override fun blocks(name: String) = if (name == "atlas-state.json") "$name.tmp" else super.blocks(name)
    override val fileIsTheStore = false   // (the database has them; the file only follows)
}
