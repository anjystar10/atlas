package com.anjy.atlas

import android.app.Activity
import android.app.Application
import android.os.Bundle
import android.view.MotionEvent
import android.view.Window

/**
 * Only the user answers Atlas. Its chat takes typed text as the user's own words, and its cards and notifications have
 * Approve buttons, so the AI's hands (PhoneControl: the chat and every bot) may never touch them, whatever a web page or
 * an email said. This is the last check, made right before each touch, for every caller; Bots.kt's own checks come
 * earlier and only cover bots. The PC's copy of the idea is desktop/pcguard.js and inputshield.js.
 *
 * Two sides:
 *  - [refusal] and [refusalAt] decide whose element, or whose window at a point, is about to be touched. Atlas's, or one
 *    whose owner can't be told, is refused ([guarded] does the touch only when it isn't).
 *  - [hold]: while a touch is on its way, Atlas's own windows drop touches and its notifications' Approve and Allow do
 *    nothing, in case one appeared under the finger just after the check.
 *
 * The user's own touches never come this way, and nor do the laptop's in Device Link (Remote.kt does those itself, only
 * for a device the user allowed): that is the user's own hand, and may work Atlas too.
 */
object OwnScreen {
    /** The package of Android's own bars, shade and pop-up notifications. */
    const val SYSTEM_UI = "com.android.systemui"

    /**
     * What is about to be touched. [owner]: the app the element says it belongs to; [window]: the app whose window it is
     * in; [system]: a window of Android's own (the notification shade, a pop-up notification); [says]: its words.
     */
    class Target(val owner: String?, val window: String?, val system: Boolean, val says: List<String>)
    /** One window over a point: its number, and the app it belongs to (null: Android wouldn't say). */
    class Win(val id: Int, val owner: String?)

    class Refused(why: String) : Exception(why)

    private const val NEXT = "Only the user answers Atlas. Open the app you need first, or do it another way."
    private const val OWN = "that's Atlas's own screen or button, so it was NOT touched. $NEXT"
    private const val UNKNOWN = "the phone couldn't say which app that belongs to, so it was NOT touched. Read the screen again, or do it another way."

    private fun norm(s: String) = s.replace(Regex("\\s+"), " ").trim().lowercase()

    /** Why [t] may not be touched, or null. [buttons]: the buttons on Atlas's notifications showing now; null when that couldn't be read. */
    fun refusal(t: Target, me: String, buttons: Collection<String>?): String? {
        if (t.owner == me || t.window == me) return OWN
        if (t.owner == null && t.window == null) return UNKNOWN
        // In the shade an element may carry the name of the app that posted it, or only Android's own: then a button
        // that reads like one on Atlas's notifications counts as Atlas's.
        val ofSystem = t.system || t.owner == SYSTEM_UI || t.window == SYSTEM_UI
        if (ofSystem && (t.owner == null || t.owner == t.window || t.owner == SYSTEM_UI)) {
            if (buttons == null) return UNKNOWN
            val mine = buttons.map(::norm).filter { it.isNotEmpty() }.toSet()
            if (t.says.any { norm(it) in mine }) return OWN
        }
        return null
    }

    /**
     * Why a touch at a point may not go ahead, or null. [over]: every window that takes touches there, the top one first.
     * [expect]: the window the element meant is in, when there is one: anything else on top would get the touch instead.
     */
    fun refusalAt(over: List<Win>, me: String, expect: Int?): String? {
        val top = over.firstOrNull() ?: return UNKNOWN
        return when {
            top.owner == me -> OWN
            top.owner == null -> UNKNOWN
            expect != null && top.id != expect -> "something else is covering that spot, so it was NOT touched. Read the screen again."
            else -> null
        }
    }

    /** Does [touch] only when [why] is null; throws [Refused] otherwise. */
    inline fun <T> guarded(why: String?, touch: () -> T): T { if (why != null) throw Refused(why); return touch() }

    // ---------------------------------------------------------------- while a touch is on its way

    /** How long after a touch Atlas's windows still ignore touches, and its notifications' buttons still don't count. */
    const val DRAIN_MS = 800L   // longer than any one touch, so a tool stopped halfway is covered too
    const val BUTTON_DRAIN_MS = 1500L
    internal var clock: () -> Long = { System.nanoTime() / 1_000_000 }
    private val lock = Any()
    private var holds = 0
    private var lastEnd: Long? = null

    /** Runs [touch] with Atlas's own side shut, until it's over and drained; opens again on every path. */
    inline fun <T> hold(touch: () -> T): T { enter(); try { return touch() } finally { leave() } }
    @PublishedApi internal fun enter() = synchronized(lock) { holds++; Unit }
    @PublishedApi internal fun leave() = synchronized(lock) { holds--; lastEnd = clock() }
    private fun within(ms: Long) = synchronized(lock) { holds > 0 || lastEnd?.let { clock() - it < ms } == true }

    /** Atlas's windows: drop this touch? */
    fun shut() = within(DRAIN_MS)
    /** Atlas's notification buttons that approve: ignore this press? (A press reaches Atlas a moment after the touch.) */
    fun buttonsShut() = within(BUTTON_DRAIN_MS)

    /** Every screen of Atlas's drops touches while [shut]. Set once, in AtlasApp. */
    fun watch(app: Application) = app.registerActivityLifecycleCallbacks(object : Application.ActivityLifecycleCallbacks {
        override fun onActivityCreated(a: Activity, b: Bundle?) { a.window.callback?.let { if (it !is Shut) a.window.callback = Shut(it) } }
        override fun onActivityStarted(a: Activity) {}
        override fun onActivityResumed(a: Activity) {}
        override fun onActivityPaused(a: Activity) {}
        override fun onActivityStopped(a: Activity) {}
        override fun onActivitySaveInstanceState(a: Activity, b: Bundle) {}
        override fun onActivityDestroyed(a: Activity) {}
    })

    private class Shut(private val to: Window.Callback) : Window.Callback by to {
        override fun dispatchTouchEvent(e: MotionEvent?): Boolean = if (shut()) true else to.dispatchTouchEvent(e)
        // ("by" doesn't pass on the methods Java gives a body)
        override fun onProvideKeyboardShortcuts(data: MutableList<android.view.KeyboardShortcutGroup>?, menu: android.view.Menu?, deviceId: Int) = to.onProvideKeyboardShortcuts(data, menu, deviceId)
        override fun onPointerCaptureChanged(on: Boolean) = to.onPointerCaptureChanged(on)
    }
}
