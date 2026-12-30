package com.anjy.atlas

import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test
import java.io.File

/** R16: the AI's hands never touch Atlas's own screens, panel, Mind or notification buttons (OwnScreen.kt). */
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
        OwnScreen.hold { now += OwnScreen.MAX_HOLD_MS - 1; assertTrue("right up to the limit", OwnScreen.shut()); OwnScreen.hold { }; assertTrue("the outer one still holds", OwnScreen.shut()); assertTrue(OwnScreen.buttonsShut()) }
        assertTrue("draining", OwnScreen.shut())
        now += OwnScreen.DRAIN_MS; assertFalse(OwnScreen.shut()); assertTrue(OwnScreen.buttonsShut())
        now += OwnScreen.BUTTON_DRAIN_MS; assertFalse(OwnScreen.buttonsShut())
        // an end written by a clock ahead of this one (as another test here leaves behind) doesn't read as "still shut"
        OwnScreen.hold { }; now -= 500_000; assertFalse(OwnScreen.shut()); assertFalse(OwnScreen.buttonsShut()); now += 500_000 + OwnScreen.BUTTON_DRAIN_MS
        try { OwnScreen.hold { throw IllegalStateException() } } catch (_: IllegalStateException) {}
        now += OwnScreen.BUTTON_DRAIN_MS; assertFalse("opens again after an error", OwnScreen.buttonsShut())
    }

    /** R16-R1: Android never says how the touch went. Atlas gives up on it, and its windows open again. */
    @Test fun aTouchThatNeverReportsBackDoesNotLockAtlas() = runBlocking {
        var skew = 0L; OwnScreen.clock = { System.nanoTime() / 1_000_000 + skew }
        val t0 = System.nanoTime(); var sent = 0
        assertFalse(OwnScreen.touch(60, { null }) { sent++; true })
        val took = (System.nanoTime() - t0) / 1_000_000
        assertEquals(1, sent); assertTrue("$took ms", took in 2000..4000)
        skew += OwnScreen.BUTTON_DRAIN_MS; assertFalse(OwnScreen.shut()); assertFalse(OwnScreen.buttonsShut())
        // and the ordinary ends
        assertTrue(OwnScreen.touch(60, { null }) { done -> done(true); true })
        assertFalse(OwnScreen.touch(60, { null }) { done -> done(false); true })
        assertFalse("Android didn't take it", OwnScreen.touch(60, { null }) { false })
        try { OwnScreen.touch(60, { "no" }) { sent++; true }; fail("not refused") } catch (_: OwnScreen.Refused) {}
        assertEquals(1, sent)
        skew += OwnScreen.BUTTON_DRAIN_MS; assertFalse(OwnScreen.buttonsShut())
    }

    @Test fun aHoldThatNeverEndsOpensByItselfAndWhenPhoneControlStops() {
        var now = 50_000_000L; OwnScreen.clock = { now }
        val stuck = OwnScreen.enter()
        now += OwnScreen.MAX_HOLD_MS - 1; assertTrue(OwnScreen.shut())
        now += 1; assertFalse(OwnScreen.shut()); assertFalse(OwnScreen.buttonsShut())
        OwnScreen.leave(stuck); now += OwnScreen.BUTTON_DRAIN_MS
        val again = OwnScreen.enter(); OwnScreen.releaseAll(); now += OwnScreen.BUTTON_DRAIN_MS
        assertFalse(OwnScreen.shut()); assertFalse(OwnScreen.buttonsShut())
        OwnScreen.leave(again); assertFalse("a late end changes nothing", OwnScreen.shut())
        assertEquals("connect, unbind, destroy", 3, Regex("OwnScreen\\.releaseAll\\(\\)").findAll(src("PhoneControl.kt")).count())
    }

    /** R16-R6: a touch made while it was shut, but only handled once it had opened. */
    @Test fun aTouchHandledLateIsStillDropped() {
        var now = 90_000_000L; OwnScreen.clock = { now }
        val before = now - 1; val n = OwnScreen.enter(); now += 60; val made = now
        assertTrue("on its way", OwnScreen.wasShut(made)); now += 100; OwnScreen.leave(n)
        now += 60_000; assertFalse(OwnScreen.shut())
        assertTrue(OwnScreen.wasShut(made)); assertFalse("the user's, before", OwnScreen.wasShut(before)); assertFalse("the user's, now", OwnScreen.wasShut(now))
        val stuck = OwnScreen.enter(); val late = now + OwnScreen.MAX_HOLD_MS + OwnScreen.DRAIN_MS + 1; now += 3_600_000; OwnScreen.leave(stuck)
        assertFalse("a stuck hold covers only its first seconds", OwnScreen.wasShut(late))
        assertTrue(src("OwnScreen.kt").contains("wasShut(e.downTime)"))
    }

    /** R16-R2: Stop, Deny and Cancel work at all times, but never as a way through to what's over or beside them. */
    @Test fun onlyControlsThatDoLessWorkWhileShut() {
        fun s(tap: Boolean, less: Boolean = false, vararg inside: OwnScreen.Spot) = OwnScreen.Spot(tap, less, inside.toList())
        fun ok(v: OwnScreen.Spot) = v.holdsLess() && v.onlyLess()
        val stop = s(true, true); val approve = s(true)
        assertTrue(ok(s(false, false, stop))); assertTrue("in a card that takes taps", ok(s(true, false, stop)))
        assertFalse(ok(s(false, false, approve))); assertFalse("nothing marked there", ok(s(false)))
        assertFalse("Approve over Stop", ok(s(false, false, stop, s(false, false, approve))))
        // what carries the mark, in the source
        val marked = File("src/main/java").walk().filter { it.extension == "kt" }.flatMap { Regex("OwnScreen\\.always\\((?:button|chip|secondary|text|pill)\\(\"([^\"]+)\"").findAll(it.readText()).map { m -> m.groupValues[1] } }.toSet()
        assertEquals(setOf("Deny", "Stop", "Pause", "Stop Now", "Stop All Trading", "Undo"), marked)
    }

    // ---- wired in: read from the source, since the accessibility service itself only runs on a phone

    private fun src(f: String) = File("src/main/java/com/anjy/atlas/$f").readText()

    @Test fun everyTouchTheAiMakesIsChecked() {
        val s = src("PhoneControl.kt")
        for ((call, guard) in listOf(".performAction(" to "OwnScreen.guarded(OwnScreen.refusal(", ".dispatchGesture(" to "OwnScreen.touch(ms, { OwnScreen.refusalAt(")) {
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

    /** R18: Uninstall and Clear Data for Atlas in Android's own screens would delete all it has. */
    @Test fun atlasCannotBeRemovedOrWipedFromAndroidsScreens() {
        val settings = "com.android.settings"; val installer = "com.google.android.packageinstaller"
        fun no(pkg: String, says: String, vararg page: String) = OwnScreen.removalRefusal(pkg, listOf(says), page.toList() + says, "Atlas") { listOf("Atlas", "Instagram", "Maps") }
        for (b in listOf("Uninstall", "Force stop", "Clear data", "CLEAR STORAGE", "Clear app data", "Manage space", "Disable")) assertNotNull(b, no(settings, b, "App info", "Atlas"))
        assertNotNull(no(installer, "OK", "Atlas", "Do you want to uninstall this app?")); assertNotNull(no("com.oppo.launcher", "Uninstall", "Uninstall “Atlas”?"))
        assertNotNull("the dialog over its page", no(settings, "Delete", "Atlas", "Delete app data?")); assertNotNull("its row in the list", no(settings, "Atlas 212 MB", "Apps", "Instagram"))
        assertNotNull("nothing says which app", no(settings, "Uninstall", "App info")); assertNotNull(no(settings, "Erase all data (factory reset)", "Reset options"))
        for (b in listOf("Uninstall", "Clear data")) assertNull("another app", no(settings, b, "App info", "Instagram"))
        assertNull(no(installer, "OK", "Instagram", "Do you want to uninstall this app?")); assertNull(no(settings, "Wi-Fi", "Atlas", "Settings")); assertNull(no(settings, "OK", "Set time zone?"))
        assertNull("a name that only starts the same", no(settings, "Uninstall", "Maps", "Atlassian")); assertNull("not Android's screen", no("com.whatsapp", "Delete", "Atlas", "Clear data"))
        assertNull("opening apps", no("com.oppo.launcher", "Atlas", "Maps"))
        val s = src("PhoneControl.kt"); assertTrue(s.contains("?: removal(s, n, own)")); assertTrue(s.contains("if (press) OwnScreen.guarded(removal(s, n, t))"))
    }

    /** R20-R8: a rule that knows its own screen (Stop on the talking screen) must not keep that screen in memory. For real: TapsOnDevice.kt. */
    @Test fun whatWorksAtAllTimesIsKeptOnTheViewItself() {
        val s = src("OwnScreen.kt"); assertTrue(s.contains("v.setTag(R.id.does_less, now)")); assertFalse(Regex("(Map|Set|List)<View\\b").containsMatchIn(s)); assertFalse(Regex("(Map|Set|List)<View\\b").containsMatchIn(src("AllowTap.kt")))
    }

    @Test fun approvingButtonsAndAtlasWindowsAskFirst() {
        for (f in listOf("BotService.kt", "Autonomy.kt", "LinkTasks.kt")) assertTrue(f, src(f).contains("if (AnswerActivity.refused(intent)) return"))   // a notification says no yes at all (RealHandTest)
        assertTrue(src("AvatarService.kt").contains("if (OwnScreen.shut() || OwnScreen.wasShut(ev.downTime)) return")); assertTrue(src("MiniPanel.kt").contains("if (gate.drops(this, ev)) return true"))
        assertTrue("the Always Allow dialog", src("BotActivity.kt").contains("OwnScreen.show(d)"))
        assertTrue(src("AtlasApp.kt").contains("OwnScreen.watch(this)"))
        // Home, Chat and the talking screen are pages of MainActivity's own window, which AtlasApp's watch covers; nothing here opens a window of its own
        for (f in listOf("HomeUi.kt", "TalkUi.kt", "MindView.kt", "MindGl.kt")) assertFalse(f, Regex("WindowManager|\\.addView\\([^\\n]*WindowManager|PopupWindow|Dialog\\(").containsMatchIn(src(f)))
        assertTrue("Deny works at all times", src("HomeUi.kt").contains("OwnScreen.always(pill(\"Deny\")")); assertTrue("Stop too, but not Talk", src("TalkUi.kt").contains("OwnScreen.always(key) { keyKind == \"stop\" }"))
        assertFalse("Allow is never let through", src("HomeUi.kt").contains("OwnScreen.always(pill(\"Allow\""))
    }
}
