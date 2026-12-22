package com.anjy.atlas

import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test
import java.io.File

/** R16: the AI's hands never touch Atlas's own screens, panel, orb or notification buttons (OwnScreen.kt). */
class OwnScreenTest {
    private val me = "com.anjy.atlas"
    private val ui = OwnScreen.SYSTEM_UI
    private val buttons = listOf("Approve", "Deny", "Allow Today", "Go Ahead")
    private fun t(owner: String?, window: String?, vararg says: String, system: Boolean = false) = OwnScreen.Target(owner, window, system, says.toList())

    @After fun reset() { OwnScreen.clock = { System.nanoTime() / 1_000_000 } }

    @Test fun atlasItselfIsNeverTouched() {
        assertNotNull(OwnScreen.refusal(t(me, me, "Send"), me, buttons))
        assertNotNull("whatever window it's in", OwnScreen.refusal(t(me, ui, "Snooze", system = true), me, emptyList()))
        assertNotNull(OwnScreen.refusal(t(null, me), me, buttons))
        assertNotNull(OwnScreen.refusal(t("com.other", me), me, buttons))
    }

    @Test fun anUnknownOwnerIsRefused() {
        assertNotNull(OwnScreen.refusal(t(null, null, "OK"), me, buttons))
        assertNotNull("own buttons unreadable, in the shade", OwnScreen.refusal(t(ui, ui, "Clear all", system = true), me, null))
    }

    @Test fun atlasNotificationButtonsAreRefusedInTheShade() {
        for (l in listOf("Approve", "APPROVE", " allow  today ", "Go Ahead")) for (owner in listOf(ui, null))
            assertNotNull("$owner $l", OwnScreen.refusal(t(owner, ui, l, system = true), me, buttons))
        assertNull("another app's notification", OwnScreen.refusal(t("com.whatsapp", ui, "Approve", system = true), me, buttons))
        assertNull("the shade's own controls", OwnScreen.refusal(t(ui, ui, "Wi-Fi", system = true), me, buttons))
    }

    @Test fun otherAppsStillWork() {
        assertNull(OwnScreen.refusal(t("com.whatsapp", "com.whatsapp", "Send"), me, buttons))
        assertNull("the same word in an app is that app's", OwnScreen.refusal(t("com.bank", "com.bank", "Approve"), me, buttons))
        assertNull(OwnScreen.refusal(t("com.bank", "com.bank", "Approve"), me, null))
        assertNull("an app that doesn't name itself, in a window that does", OwnScreen.refusal(t(null, "com.game", "Play"), me, buttons))
    }

    @Test fun aTouchGoesOnlyToTheWindowItWasMeantFor() {
        val app = OwnScreen.Win(1, "com.whatsapp"); val orb = OwnScreen.Win(2, me)
        assertNull(OwnScreen.refusalAt(listOf(app), me, 1)); assertNull(OwnScreen.refusalAt(listOf(app), me, null))
        assertNotNull("the orb or panel on top", OwnScreen.refusalAt(listOf(orb, app), me, 1))
        assertNotNull(OwnScreen.refusalAt(listOf(orb, app), me, null))
        assertNull("Atlas underneath gets nothing", OwnScreen.refusalAt(listOf(app, OwnScreen.Win(3, me)), me, 1))
        assertNotNull("a pop-up notification over the app", OwnScreen.refusalAt(listOf(OwnScreen.Win(4, ui), app), me, 1))
        assertNotNull("nobody says whose", OwnScreen.refusalAt(listOf(OwnScreen.Win(5, null), app), me, null))
        assertNotNull("no window known", OwnScreen.refusalAt(emptyList(), me, null))
    }

    @Test fun aRefusedTouchIsNotMade() {
        var touched = 0
        try { OwnScreen.guarded("no") { touched++ }; fail("not refused") } catch (_: OwnScreen.Refused) {}
        assertEquals(0, touched)
        OwnScreen.guarded(null) { touched++ }; assertEquals(1, touched)
    }

    @Test fun whileATouchIsOnItsWayAtlasTakesNoneAndThenItDoesAgain() {
        var now = 1_000_000L; OwnScreen.clock = { now }
        assertFalse(OwnScreen.shut()); assertFalse(OwnScreen.buttonsShut())
        OwnScreen.hold { now += 5_000; assertTrue(OwnScreen.shut()); OwnScreen.hold { }; assertTrue("the outer one still holds", OwnScreen.shut()); assertTrue(OwnScreen.buttonsShut()) }
        assertTrue("draining", OwnScreen.shut())
        now += OwnScreen.DRAIN_MS; assertFalse(OwnScreen.shut()); assertTrue(OwnScreen.buttonsShut())
        now += OwnScreen.BUTTON_DRAIN_MS; assertFalse(OwnScreen.buttonsShut())
        try { OwnScreen.hold { throw IllegalStateException() } } catch (_: IllegalStateException) {}
        now += OwnScreen.BUTTON_DRAIN_MS; assertFalse("opens again after an error", OwnScreen.buttonsShut())
    }

    // ---- wired in: read from the source, since the accessibility service itself only runs on a phone

    private fun src(f: String) = File("src/main/java/com/anjy/atlas/$f").readText()

    @Test fun everyTouchTheAiMakesIsChecked() {
        val s = src("PhoneControl.kt")
        for ((call, guard) in listOf(".performAction(" to "OwnScreen.guarded(OwnScreen.refusal(", ".dispatchGesture(" to "OwnScreen.guarded(OwnScreen.refusalAt(")) {
            val at = Regex(Regex.escape(call)).findAll(s).map { it.range.first }.toList()
            assertTrue("$call is used", at.isNotEmpty())
            for (i in at) {
                val fn = s.lastIndexOf("private ", i).let { s.substring(it, i) }
                assertTrue("$call without a check: …${fn.takeLast(120)}", fn.contains(guard))
            }
        }
        // the laptop's own hand (Device Link) is the only other one that touches the phone, and only the link drives it
        val others = File("src/main/java").walk().filter { it.extension == "kt" && it.name != "PhoneControl.kt" }
            .filter { f -> f.readText().let { ".performAction(" in it || ".dispatchGesture(" in it } }.map { it.name }.toList()
        assertEquals(listOf("Remote.kt"), others)
        assertFalse(src("Remote.kt").contains("OwnScreen.refusal"))
    }

    @Test fun approvingButtonsAndAtlasWindowsAskFirst() {
        for (f in listOf("BotService.kt", "Autonomy.kt", "LinkTasks.kt", "ScreenGate.kt")) assertTrue(f, src(f).contains("OwnScreen.buttonsShut()"))
        for (f in listOf("MiniPanel.kt", "AvatarService.kt")) assertTrue(f, src(f).contains("if (OwnScreen.shut()) return"))
        assertTrue(src("AtlasApp.kt").contains("OwnScreen.watch(this)"))
    }
}
