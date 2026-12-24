package com.anjy.atlas

import android.content.Context
import android.content.ContextWrapper
import com.anjy.atlas.core.Engine
import org.json.JSONArray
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
 * This phone lost its data but kept its id, and everything it had sent is still in the cloud: it comes back, and nothing is
 * deleted anywhere (R27-R7). The real [Sync.runOnce], [Store] and [BotExtras] against [PretendCloud]. The PC's half is
 * desktop/test/synclost.test.mjs.
 */
open class SyncLostTest {
    /** Which engine and which store: the Kotlin ones here (the Rust ones: [RustSyncLostTest], [RustStoreLostTest]). */
    protected open fun engines() {}
    private lateinit var dir: File
    private lateinit var ctx: Context
    private lateinit var cloud: PretendCloud
    private val code = Sync.newCode()
    private val state get() = File(dir, "atlas-state.json")
    private val place get() = File(dir, "sync-state.json")

    /** Atlas starts again: nothing in memory. */
    private fun afresh() { RustStore.closeForTests(); set(Store::class.java, "cached", null) }
    private fun set(c: Class<*>, name: String, value: Any?) = c.getDeclaredField(name).apply { isAccessible = true }.set(null, value)
    @Before fun up() {
        dir = Files.createTempDirectory("atlas-lost").toFile()
        ctx = object : ContextWrapper(null) { override fun getFilesDir(): File = dir; override fun getApplicationContext(): Context = this }
        cloud = PretendCloud(); PretendCloud.now = cloud; engines()
        val box = object : SecretStore.Box { override fun seal(plain: ByteArray) = plain; override fun open(sealed: ByteArray) = sealed }
        val kv = SecretsTest.MapKv("plain"); kv.m["sync_code"] = code
        set(Secrets::class.java, "store", SecretStore(kv, SecretsTest.MapKv("sealed"), box, Secrets::isSecret, Secrets::obsolete, {}, { it.run() }))
        afresh(); set(Sync::class.java, "owed", false); bots()
    }
    @After fun down() { PretendCloud.close(); PretendCloud.now = null; RustSync.testBase = null; RustParts.forTests = false; RustParts.restartForTests(); set(Secrets::class.java, "store", null); afresh(); bots(); dir.deleteRecursively() }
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
}
