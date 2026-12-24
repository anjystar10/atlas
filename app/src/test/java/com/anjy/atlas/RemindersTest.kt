package com.anjy.atlas

import android.content.Context
import android.content.ContextWrapper
import com.anjy.atlas.core.Engine
import org.junit.After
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
 * Reminders when what's saved can't be read or saved (R27-R1, R27-R3): the real [Reminders.round] and [Store] on real
 * files. Only the phone itself (alarms, sounds, notifications) is a stand-in that writes down what it was asked.
 */
class RemindersTest {
    private lateinit var dir: File
    private lateinit var ctx: Context
    private val state get() = File(dir, "atlas-state.json")
    private val min = 60_000L; private val day = 86_400_000L
    /** Noon, so "the same time tomorrow" is never near a clock change. */
    private val t0 = java.time.LocalDate.of(2026, 7, 1).atTime(12, 0).atZone(Engine.zone).toInstant().toEpochMilli()

    private class FakePhone : Reminders.Phone {
        val rang = mutableListOf<String>(); val pinged = mutableListOf<String>(); val saved = mutableListOf<Boolean>()
        /** The alarm set now, as Android holds it. */
        var alarm: Long? = null; var look: Long? = null; var looked = 0; var rung = emptyList<String>()
        var broken = false
        override fun alarm(at: Long?, rung: List<String>) { alarm = at; this.rung = rung }
        override fun lookAgain(at: Long?, looked: Int, rung: List<String>) { look = at; this.looked = looked; this.rung = rung }
        override fun ring(due: List<Reminders.Due>, saved: Boolean) { if (broken) throw IllegalStateException("no sound"); rang += due.map { it.title }; this.saved += saved }
        override fun ping(due: Reminders.Due) { if (broken) throw IllegalStateException("no notification"); pinged += due.title }
    }
    private val phone = FakePhone()

    private fun set(on: Any, name: String, value: Any?) { on.javaClass.getDeclaredField(name).apply { isAccessible = true }.set(null, value) }
    /** Android closed Atlas: nothing in memory. */
    private fun restart() {
        set(Store, "cached", null); set(Store, "closed", false)
        try { (Reminders::class.java.getDeclaredField("rung").apply { isAccessible = true }.get(null) as MutableMap<*, *>).clear() } catch (_: NoSuchFieldException) {}
        try { set(Reminders, "noteRead", null); set(Reminders, "noteThere", false) } catch (_: NoSuchFieldException) {}
    }
    @Before fun up() {
        dir = Files.createTempDirectory("atlas-reminders").toFile()
        ctx = object : ContextWrapper(null) {
            override fun getFilesDir(): File = dir
            override fun getApplicationContext(): Context = this
        }
        restart()
    }
    @After fun down() { state.setReadable(true); restart(); dir.deleteRecursively() }

    private fun remind(title: String, at: Long, alarm: Boolean = false, repeat: String = "none") =
        Store.edit(ctx) { Engine.create(it, title, t0 - day, at, priority = if (alarm) "high" else "normal", recurrence = repeat).id }
    /** Saving fails, as with full storage (reading works): the new file can't be written. */
    private fun full(on: Boolean) { File(dir, "atlas-state.json.new").let { if (on) assertTrue(it.mkdirs()) else assertTrue(it.delete()) } }
    private fun unreadable() { assertTrue(state.setReadable(false)); assertFalse("this test needs a file it can't read (is it running as root?)", state.canRead()); restart() }
    /** Android starts Atlas again for the look that was set, with what that alarm carries. */
    private fun look() { restart(); Reminders.round(ctx, phone, phone.look!!, phone.looked, phone.rung) }

    @Test fun whatIsDueRingsAndTheNextOneIsSet() {
        remind("Medicine", t0, alarm = true); remind("Water", t0); remind("Gym", t0 + 60 * min)
        Reminders.round(ctx, phone, t0)
        assertEquals(listOf("Medicine"), phone.rang); assertEquals(listOf(true), phone.saved); assertEquals(listOf("Water"), phone.pinged)
        assertEquals(t0 + 60 * min, phone.alarm); assertNull("no need to look again", phone.look)
        Reminders.round(ctx, phone, t0 + min)
        assertEquals("once", listOf("Medicine"), phone.rang)
    }

    @Test fun itLooksAgainAfterAMinuteThenLessAndLessOften() {
        remind("Medicine", t0, alarm = true); unreadable()
        phone.alarm = t0 + 7   // set earlier, by a round that could read
        Reminders.round(ctx, phone, t0)
        assertEquals("the one-minute look", t0 + min, phone.look)
        assertEquals("the alarm already set stays", t0 + 7L, phone.alarm)
        val waits = (1..7).map { val before = phone.look!!; look(); (phone.look!! - before) / min }
        assertEquals("hourly at most, for good, also when Android closes Atlas in between", listOf(2L, 5L, 15L, 60L, 60L, 60L, 60L), waits)
        assertEquals(emptyList<String>(), phone.rang)
        state.setReadable(true); val at = phone.look!!; look()
        assertEquals("it rings as soon as it reads", listOf("Medicine"), phone.rang); assertNull("and stops looking", phone.look)
        unreadable(); Reminders.round(ctx, phone, at)
        assertEquals("starts at a minute again", at + min, phone.look)
    }

    @Test fun aFailedSaveSilencesNeitherTheDueReminderNorTheOnesAfterIt() {
        remind("Medicine", t0, alarm = true); remind("Water", t0); remind("Gym", t0 + 60 * min, alarm = true); full(true)
        Reminders.round(ctx, phone, t0)
        assertEquals(listOf("Medicine"), phone.rang); assertEquals(listOf("Water"), phone.pinged); assertEquals("the pop-up is told", listOf(false), phone.saved)
        assertEquals("the next one's alarm", t0 + 60 * min, phone.alarm); assertEquals(t0 + min, phone.look)
        Reminders.round(ctx, phone, t0 + 30_000)
        repeat(4) { look() }
        assertEquals("rung once, also after Android closed Atlas", listOf("Medicine"), phone.rang); assertEquals(listOf("Water"), phone.pinged)
        restart(); Reminders.round(ctx, phone, t0 + 60 * min, 0, phone.rung)
        assertEquals("the one after it rings too", listOf("Medicine", "Gym"), phone.rang)
        full(false); look()
        assertEquals("and once saved it's noted, not rung again", listOf("Medicine", "Gym"), phone.rang); assertNull(phone.look)
        assertTrue(Store.read(ctx) { s -> s.tasks.all { it.remindedAt != null } })
    }

    @Test fun aRepeatingOneRingsEveryDayAlsoWhileNothingCanBeSaved() {
        remind("Medicine", t0, alarm = true, repeat = "daily"); full(true)
        Reminders.round(ctx, phone, t0); assertEquals(t0 + day, phone.alarm)
        restart(); Reminders.round(ctx, phone, t0 + day, 0, phone.rung)
        restart(); Reminders.round(ctx, phone, t0 + 2 * day, 0, phone.rung)
        assertEquals(listOf("Medicine", "Medicine", "Medicine"), phone.rang); assertEquals(t0 + 3 * day, phone.alarm)
        restart(); Reminders.round(ctx, phone, t0 + 2 * day + min, 1, phone.rung); assertEquals(3, phone.rang.size)
        full(false); look()
        assertEquals(3, phone.rang.size); assertEquals(t0 + 3 * day, phone.alarm)
    }

    @Test fun aRingThatFailsStopsNothingElse() {
        remind("Medicine", t0, alarm = true); remind("Water", t0); remind("Gym", t0 + 60 * min); phone.broken = true
        Reminders.round(ctx, phone, t0)
        assertEquals(t0 + 60 * min, phone.alarm)
    }

    @Test fun anAnswerThatIsntSavedSaysSo() {
        val id = remind("Medicine", t0); full(true)
        for (a in listOf(Reminders.ACTION_DONE, Reminders.ACTION_SKIP, Reminders.ACTION_SNOOZE)) assertNotNull(a, Reminders.answer(ctx, id, a, t0, "no"))
        assertEquals("planned", Store.read(ctx) { it.tasks.single().status })
        full(false); assertNull(Reminders.answer(ctx, id, Reminders.ACTION_DONE, t0, "no"))
        assertEquals("done", Store.read(ctx) { it.tasks.single().status })
    }

    /** He opens Atlas again after Android closed it: no alarm brings what it carries. */
    private fun open(at: Long) { restart(); Reminders.round(ctx, phone, at) }
    private val note get() = File(dir, "reminders-rung.txt")

    @Test fun whatRangIsntRungAgainWhenAtlasIsOpenedAfterAFailedSave() {
        remind("Medicine", t0, alarm = true); remind("Water", t0); remind("Gym", t0 + 60 * min, alarm = true)
        Reminders.round(ctx, phone, t0 - 60 * min)
        restart(); full(true); Reminders.round(ctx, phone, t0, byAlarm = true)
        for (m in listOf(2, 10, 59)) open(t0 + m * min)
        assertEquals(listOf("Medicine"), phone.rang); assertEquals(listOf("Water"), phone.pinged)
        open(t0 + 60 * min); open(t0 + 65 * min)
        assertEquals("the next one still rings, once", listOf("Medicine", "Gym"), phone.rang)
        full(false); open(t0 + 70 * min); open(t0 + 71 * min)
        assertEquals(listOf("Medicine", "Gym"), phone.rang); assertEquals(listOf("Water"), phone.pinged)
        assertEquals("saved now, so the note is empty", "", note.readText().trim())
    }

    @Test fun withoutTheNoteOnlyAnAlarmRingsInFullAgain() {
        remind("Medicine", t0, alarm = true); full(true); assertTrue(note.mkdirs())   // it can't be made
        Reminders.round(ctx, phone, t0); assertEquals("at its time it rings", listOf("Medicine"), phone.rang)
        open(t0 + 2 * min)
        assertEquals("not rung again", listOf("Medicine"), phone.rang); assertEquals("shown quietly", listOf("Medicine"), phone.pinged)
        restart(); Reminders.round(ctx, phone, t0 + 3 * min, byAlarm = true)
        assertEquals("the alarm rings", listOf("Medicine", "Medicine"), phone.rang)
    }

    @Test fun theNoteIsMadeInAdvanceAndNeverGrows() {
        repeat(150) { remind("Pill $it", t0) }
        Reminders.round(ctx, phone, t0 - min * 5); assertEquals("made while there's space", 4096L, note.length())
        full(true); Reminders.round(ctx, phone, t0)
        assertEquals(150, phone.pinged.size); assertEquals("written in place", 4096L, note.length())
    }
}
