package com.anjy.atlas

import android.content.Context
import android.content.ContextWrapper
import com.anjy.atlas.core.Engine
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertArrayEquals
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
 * atlas-state.json (reminders, memories, the Log, settings) when it can't be read or is damaged: R13's rule for the
 * phone's most important file. The real [Store] on real files; a read error is a file this process may not read.
 */
class StateFileTest {
    private lateinit var dir: File
    private lateinit var ctx: Context
    private val state get() = File(dir, "atlas-state.json")
    private val saved = """{"schema":1,"deviceId":"this-phone","settings":{"name":"Anjy"},"tasks":[{"id":"t1","title":"Gym"}],"log":[],"memories":[{"id":"m1","text":"Likes tea","createdAt":5}]}"""

    private fun set(name: String, value: Any?) { try { Store::class.java.getDeclaredField(name).apply { isAccessible = true }.set(null, value) } catch (_: NoSuchFieldException) {} }
    /** Atlas starts again: nothing in memory. */
    private fun restart() { RustStore.closeForTests(); set("cached", null); set("closed", false) }
    private var back = 0
    private val whenBack = Store.whenBack
    @Before fun up() {
        dir = Files.createTempDirectory("atlas-state").toFile()
        ctx = object : ContextWrapper(null) {
            override fun getFilesDir(): File = dir
            override fun getApplicationContext(): Context = this
        }
        RustStore.forceKotlin = true   // the old code by itself; with the store: RustPartsTest
        Store.whenBack = { back++ }
        restart()
    }
    @After fun down() { state.setReadable(true); restart(); RustStore.forceKotlin = false; Store.whenBack = whenBack; dir.deleteRecursively() }

    private fun unreadable(body: () -> Unit) {
        assertTrue(state.setReadable(false)); assertFalse("this test needs a file it can't read (is it running as root?)", state.canRead())
        try { body() } finally { state.setReadable(true) }
    }
    private fun remember(what: String) { Store.edit(ctx) { Engine.remember(it, what, 10L) } }
    private fun memories() = Store.read(ctx) { s -> s.memories.map { it.text } }
    private fun aside() = File(dir, "unopened").listFiles()?.filter { it.name.startsWith("atlas-state.json.") } ?: emptyList()

    @Test fun whatCantBeReadIsNeverWrittenOverAndComesBackWithoutARestart() {
        state.writeText(saved); val before = state.readBytes()
        File(dir, "sync-state.json").writeText("""{"device":"this-phone","cursor":7}""")
        unreadable {
            assertEquals(emptyList<String>(), memories())
            runCatching { remember("x") }   // first of all: does it write over the file? (the rest says how it refuses)
            state.setReadable(true); assertArrayEquals("not written over", before, state.readBytes()); state.setReadable(false)
            assertEquals("the PC doesn't see a new phone", "this-phone", Store.read(ctx) { it.deviceId })
            assertNotNull("he is told", Store.notice(ctx))
            assertThrows(Store.Unread::class.java) { remember("x") }
            assertThrows(Store.Unread::class.java) { Store.merge(ctx, listOf(Triple("memory", "m2", JSONObject("""{"id":"m2","text":"from the PC","createdAt":6}""")))) }
            assertThrows(Store.Unread::class.java) { Store.importJson(ctx, saved.replace("tea", "coffee")) }
            // sync reads this: it gets no records at all rather than none: "none" would read as all deleted, on the PC too
            assertThrows(Store.Unread::class.java) { Store.exportJson(ctx) }
        }
        assertArrayEquals("the file is byte for byte what it was", before, state.readBytes())
        assertEquals(emptyList<File>(), aside())
        assertNull(Store.notice(ctx))
        assertEquals("back by itself", listOf("Likes tea"), memories())
        remember("Likes chess")
        restart()
        assertEquals(listOf("Likes tea", "Likes chess"), memories())
        assertTrue("sync goes on where it was", File(dir, "sync-state.json").exists())
    }

    @Test fun aDamagedFileIsKeptAsideBeforeAnythingReplacesIt() {
        for ((what, text) in mapOf("cut off" to saved.dropLast(40), "empty" to "", "zeroed by a power cut" to "\u0000".repeat(200), "a list" to "[]", "no reminders list" to """{"memories":[]}""",
            "a section's name changed" to saved.replace("memories", "memoriez"), "no settings" to saved.replace("\"settings\"", "\"x\""), "the Log isn't a list" to saved.replace("\"log\":[]", "\"log\":{}"), "a reminder that isn't one" to """{"tasks":[7]}""")) {
            restart(); File(dir, "unopened").deleteRecursively()
            state.writeText(text); val before = state.readBytes()
            File(dir, "sync-state.json").writeText("""{"device":"this-phone","cursor":7}""")
            assertEquals(what, emptyList<String>(), memories())
            assertTrue(what, Store.damage(ctx)!!.contains("damaged"))
            assertNull("$what: what's here now is known", Store.notice(ctx))
            remember("new")
            assertArrayEquals(what, before, aside().single().readBytes())
            assertFalse("$what: what's missing here wasn't deleted, so sync starts afresh", File(dir, "sync-state.json").exists())
            restart(); assertEquals(what, listOf("new"), memories())
            assertTrue("$what: he is told after a restart too", Store.damage(ctx)!!.contains("damaged"))
        }
    }

    @Test fun aDamagedFileThatCantBeCopiedIsLeftAlone() {
        state.writeText(saved.dropLast(40)); val before = state.readBytes()
        val block = File(dir, "unopened").apply { writeText("a file where the folder should be") }
        assertThrows(Store.Unread::class.java) { remember("x") }
        assertArrayEquals(before, state.readBytes())
        assertTrue(block.delete())
        remember("x")
        assertArrayEquals(before, aside().single().readBytes())
    }

    @Test fun noFileIsJustEmpty() {
        assertEquals(emptyList<String>(), memories()); assertNull(Store.notice(ctx))
        remember("first"); restart()
        assertEquals(listOf("first"), memories())
    }

    @Test fun aChangeThatCouldntBeSavedDoesntStayInMemory() {
        state.writeText(saved); assertEquals(listOf("Likes tea"), memories())
        val block = File(dir, "atlas-state.json.new").apply { assertTrue(mkdirs()) }   // where the new file is written first
        assertTrue(runCatching { remember("x") }.isFailure)
        assertTrue(runCatching { Store.importJson(ctx, saved.replace("tea", "coffee")) }.isFailure)
        assertEquals(listOf("Likes tea"), memories())
        block.delete(); remember("y")
        assertEquals(listOf("Likes tea", "y"), memories())
    }

    private val broken get() = saved.dropLast(40)
    private val memory = JSONObject("""{"id":"m2","text":"from the PC","createdAt":6}""")

    @Test fun afterDamageTheListIsKnownAndHeIsToldOnceUntilTheRecordsAreBack() {
        fun damaged() { restart(); File(dir, "unopened").deleteRecursively(); File(dir, "state-notes.json").delete(); state.writeText(broken); memories(); assertNotNull(Store.damage(ctx)) }
        damaged()
        assertFalse(Tools.logContext(ctx), Tools.logContext(ctx).startsWith("Not known"))
        assertTrue("the AI hears of it all the same", Tools.logContext(ctx).contains("older entries may be missing"))
        assertTrue(Tools.readLog(ctx, "dentist", 10), Tools.readLog(ctx, "dentist", 10).startsWith("Nothing in the Log matches \"dentist\"."))
        Store.dismissDamage(ctx)
        assertNull("he put it away", Store.damage(ctx)); restart(); assertNull("also after a restart", Store.damage(ctx))
        assertFalse(Tools.logContext(ctx).contains("missing"))

        damaged(); assertEquals(1, Store.importJson(ctx, saved))
        assertNull("a restore brought them back", Store.damage(ctx)); assertNull(Store.notice(ctx))
        assertEquals("Nothing in the Log matches \"dentist\".", Tools.readLog(ctx, "dentist", 10))

        damaged(); Store.merge(ctx, listOf(Triple("memory", "m1", null)))
        assertNotNull("a deletion brings nothing back", Store.damage(ctx))
        Store.merge(ctx, listOf(Triple("memory", "m2", memory)))
        assertNull("sync brought them back", Store.damage(ctx))
    }

    @Test fun whileItCantBeReadTheListIsNotKnown() {
        state.writeText(saved)
        unreadable {
            assertTrue(Tools.logContext(ctx).startsWith("Not known right now"))
            assertFalse(Tools.readLog(ctx, "dentist", 10).contains("matches"))
        }
    }

    /** Not the old id, however well known: with it, sync deletes on the PC what was lost here (SyncAfterDamageTest runs that sync). */
    @Test fun afterDamageItIsANewPhone() {
        state.writeText(saved); memories(); restart()
        File(dir, "sync-state.json").writeText("""{"device":"this-phone","cursor":7}"""); state.writeText(broken)
        assertFalse("this-phone" == Store.read(ctx) { it.deviceId })
        assertFalse(File(dir, "sync-state.json").exists())
    }

    @Test fun ifSyncsPlaceCantBeDeletedItBecomesANewPhoneSoNothingReadsAsDeleted() {
        state.writeText(saved); memories(); restart(); state.writeText(broken)
        File(dir, "sync-state.json/x").apply { parentFile!!.mkdirs(); writeText("a folder with something in it can't be deleted") }
        assertFalse("this-phone" == Store.read(ctx) { it.deviceId })
    }

    @Test fun whileItCantBeReadTheLastSettingsHold() {
        state.writeText(saved); Store.edit(ctx) { it.settings.avatarOn = false; it.settings.wakeWord = true; it.settings.sound = false }
        restart()
        unreadable { Store.read(ctx) { assertFalse("the orb stays off", it.settings.avatarOn); assertTrue("Hey Atlas stays on", it.settings.wakeWord); assertFalse(it.settings.sound) } }
        File(dir, "state-notes.json").delete(); restart()
        unreadable { Store.read(ctx) { assertFalse("not known: nothing appears by itself", it.settings.avatarOn); assertFalse(it.settings.wakeWord) } }
        assertEquals(0, back); Store.read(ctx) { assertTrue(it.settings.wakeWord) }
        assertEquals("the orb and Hey Atlas are brought in line", 1, back)
    }

    @Test fun aDamagedFileThatCantBeCopiedSaysSo() {
        state.writeText(broken); File(dir, "unopened").writeText("a file where the folder should be")
        val e = assertThrows(Store.Unread::class.java) { remember("x") }
        assertTrue(e.message, e.message!!.contains("damaged") && e.message!!.contains("storage"))
        assertEquals(e.message, Store.notice(ctx))
    }

    @Test fun aRestoreHeConfirmsMovesAFileThatNeverReadsAside() {
        state.writeText(saved); val before = state.readBytes()
        File(dir, "sync-state.json").writeText("""{"device":"this-phone","cursor":7}""")
        val backup = saved.replace("tea", "coffee")
        assertTrue(state.setReadable(false))
        assertThrows(Store.Unread::class.java) { Store.importJson(ctx, backup) }
        // it can't be saved: the old file goes back where it was
        val block = File(dir, "atlas-state.json.new").apply { assertTrue(mkdirs()) }
        assertTrue(runCatching { Store.importJson(ctx, backup, setAside = true) }.isFailure)
        assertTrue(state.exists()); assertEquals(emptyList<File>(), aside()); block.delete()
        assertEquals(1, Store.importJson(ctx, backup, setAside = true))
        aside().single().let { it.setReadable(true); assertArrayEquals("kept, byte for byte", before, it.readBytes()) }
        assertNull(Store.notice(ctx)); assertNull(Store.damage(ctx))
        restart(); assertEquals(listOf("Likes coffee"), memories())
        assertFalse("a new phone to sync", "this-phone" == Store.read(ctx) { it.deviceId })
        assertFalse("what the backup lacks wasn't deleted, so sync starts afresh", File(dir, "sync-state.json").exists())
    }
}
