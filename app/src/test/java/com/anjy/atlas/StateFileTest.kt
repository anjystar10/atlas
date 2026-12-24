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
    @Before fun up() {
        dir = Files.createTempDirectory("atlas-state").toFile()
        ctx = object : ContextWrapper(null) {
            override fun getFilesDir(): File = dir
            override fun getApplicationContext(): Context = this
        }
        RustStore.forceKotlin = true   // the old code by itself; with the store: RustPartsTest
        restart()
    }
    @After fun down() { state.setReadable(true); restart(); RustStore.forceKotlin = false; dir.deleteRecursively() }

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
        for ((what, text) in mapOf("cut off" to saved.dropLast(40), "empty" to "", "zeroed by a power cut" to "\u0000".repeat(200), "a list" to "[]", "no reminders list" to """{"memories":[]}""", "a reminder that isn't one" to """{"tasks":[7]}""")) {
            restart(); File(dir, "unopened").deleteRecursively()
            state.writeText(text); val before = state.readBytes()
            File(dir, "sync-state.json").writeText("""{"device":"this-phone","cursor":7}""")
            assertEquals(what, emptyList<String>(), memories())
            assertTrue(what, Store.notice(ctx)!!.contains("damaged"))
            remember("new")
            assertArrayEquals(what, before, aside().single().readBytes())
            assertFalse("$what: what's missing here wasn't deleted, so sync starts afresh", File(dir, "sync-state.json").exists())
            restart(); assertEquals(what, listOf("new"), memories())
            assertTrue("$what: he is told after a restart too", Store.notice(ctx)!!.contains("damaged"))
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
}
