package com.anjy.atlas

import android.app.Activity
import android.app.Application
import android.os.Bundle
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.Window
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withTimeoutOrNull
import kotlin.coroutines.resume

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
 *    nothing, in case one appeared under the finger just after the check. Stop, Deny and Cancel ([always]) still work.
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

    // ---------------------------------------------------------------- Android's own screens about Atlas (R18)

    private val MANAGERS = listOf("settings", "packageinstaller", "permissioncontroller", "launcher", "safecenter", "securitycenter", "securitypermission", "phonemanager", "systemmanager", "com.android.vending")
    /** Whether [pkg] is one of Android's (or the maker's) apps that can uninstall an app or wipe its data. */
    fun manager(pkg: String?) = pkg != null && (pkg == "android" || MANAGERS.any { it in pkg.lowercase() })
    private val WIPES_PHONE = Regex("\\b(erase all|factory (data )?reset|reset (the |this )?(phone|device))\\b")
    private val REMOVES = Regex("\\b(uninstall|(clear|delete|wipe|erase) (all |the |this |user )?(app |app's |app’s )?(data|storage)|manage (space|storage)|force.?stop|disable|archive)\\b")
    private val ABOUT_REMOVING = Regex("\\b(uninstall|(app|app's|app’s) data|(clear|delete|wipe|erase) (all |user )?(data|storage)|force.?stop|disable)")
    private val YES = setOf("ok", "yes", "delete", "remove", "continue", "confirm", "clear", "erase", "turn off")
    private const val WIPE = "that could remove Atlas or wipe its data, so it was NOT touched, whatever was approved. Only the user can do that, by hand."
    private const val WHICH = "the phone's screen doesn't say which app that is for, and it could be Atlas, so it was NOT touched. Scroll until the app's name shows, then try again."

    /**
     * Uninstall and Clear Data on Atlas's page in Android's settings delete everything Atlas has: why an element that says
     * [says] there may not be touched, or null. [pkg]: the app whose screen it is; [page]: all the words on that app's
     * windows now; [me]: Atlas's name on the phone; [apps]: the other installed apps' names, asked for only when needed.
     */
    fun removalRefusal(pkg: String?, says: List<String>, page: List<String>, me: String, apps: () -> Collection<String>): String? {
        if (!manager(pkg)) return null
        val s = says.map(::norm).filter { it.isNotEmpty() }; val words = page.map(::norm)
        fun names(line: String, app: String) = Regex("(?<![\\p{L}\\p{N}])" + Regex.escape(norm(app)) + "(?![\\p{L}\\p{N}])").containsMatchIn(line)
        if (s.any { WIPES_PHONE.containsMatchIn(it) }) return WIPE
        // Atlas's row in a list of apps leads to its page, where the buttons (or a permission's switch) are
        if (!pkg!!.contains("launcher", true) && s.any { it.length <= 60 && it.startsWith(norm(me)) && names(it, me) }) return WIPE
        val removes = s.any { it.length <= 60 && REMOVES.containsMatchIn(it) } || (s.any { it in YES } && words.any { ABOUT_REMOVING.containsMatchIn(it) })
        if (!removes) return null
        if (words.any { names(it, me) }) return WIPE
        val others = apps().filter { it.length > 1 && norm(it) != norm(me) }
        return if (words.any { w -> others.any { names(w, it) } }) null else WHICH
    }

    /** Does [touch] only when [why] is null; throws [Refused] otherwise. */
    inline fun <T> guarded(why: String?, touch: () -> T): T { if (why != null) throw Refused(why); return touch() }

    // ---------------------------------------------------------------- while a touch is on its way

    /** How long after a touch Atlas's windows still ignore touches, and its notifications' buttons still don't count. */
    const val DRAIN_MS = 800L   // longer than any one touch, so a tool stopped halfway is covered too
    const val BUTTON_DRAIN_MS = 1500L
    /** No touch takes this long (the longest is under 3 s, its wait included): an older hold no longer counts, whatever became of it. The PC's MAX_MS is the same. */
    const val MAX_HOLD_MS = 6_000L
    /** How much longer than the touch itself Atlas waits for Android to say it's over. */
    const val REPLY_MS = 2_000L
    internal var clock: () -> Long = { System.nanoTime() / 1_000_000 }
    private val lock = Any()
    private val holds = HashMap<Long, Long>()   // number → when it began
    private var seq = 0L
    private var lastEnd: Long? = null
    private val past = ArrayDeque<LongRange>()   // when it was shut, lately

    /** Runs [touch] with Atlas's own side shut, until it's over and drained; opens again on every path, and by itself after [MAX_HOLD_MS]. */
    inline fun <T> hold(touch: () -> T): T { val n = enter(); try { return touch() } finally { leave(n) } }
    @PublishedApi internal fun enter(): Long = synchronized(lock) { seq++; holds[seq] = clock(); seq }
    @PublishedApi internal fun leave(n: Long) { synchronized(lock) { holds.remove(n)?.let { ended(it) } } }
    /** Phone Control was switched off, or Android restarted it: no touch is on its way any more. */
    fun releaseAll() { synchronized(lock) { holds.values.forEach { ended(it) }; holds.clear() } }
    private fun ended(from: Long) { val now = clock(); lastEnd = now; past.addLast(from..minOf(now, from + MAX_HOLD_MS) + DRAIN_MS); while (past.size > 50) past.removeFirst() }
    private fun within(ms: Long) = synchronized(lock) {
        val now = clock()
        holds.values.any { now - it in 0 until MAX_HOLD_MS } || lastEnd?.let { now - it in 0 until ms } == true   // (a time still to come never locks it)
    }

    /**
     * One real touch lasting [ms], with Atlas's side shut: checked by [why] right before [send] hands it to Android, which
     * says how it went through the function it's given. If it never does, the touch counts as failed soon after.
     */
    suspend fun touch(ms: Long, why: () -> String?, send: ((Boolean) -> Unit) -> Boolean): Boolean = hold {
        withTimeoutOrNull(ms + REPLY_MS) {
            suspendCancellableCoroutine<Boolean> { cont ->
                val done = { ok: Boolean -> if (cont.isActive) cont.resume(ok) }
                if (!guarded(why()) { send(done) }) done(false)
            }
        } ?: false
    }

    /**
     * Was Atlas shut when a touch was made ([at], as MotionEvent.downTime: the same clock)? One handled late, by a busy
     * app, after it opened again, is still the AI's.
     */
    fun wasShut(at: Long) = synchronized(lock) { past.any { at in it } || holds.values.any { at in it..it + MAX_HOLD_MS } }
    /** Atlas's windows: is a touch of the AI's on its way? */
    fun shut() = within(DRAIN_MS)
    /** Atlas's notification buttons that approve: ignore this press? (A press reaches Atlas a moment after the touch.) */
    fun buttonsShut() = within(BUTTON_DRAIN_MS)

    // ---- what still works while it's shut: Stop, Deny, Undo, Cancel. They only ever make Atlas do less.

    /** Marks a control that only makes Atlas do less ([now]: whether it does at this moment): it works at all times. */
    fun <V : View> always(v: V, now: () -> Boolean = { true }): V { v.setTag(R.id.does_less, now); return v }   // (on the view itself: in a list of ours, a rule that knows its own screen kept that screen in memory for good, R20-R8)
    /** Is [v] such a control now, or inside one? */
    fun isLess(v: View): Boolean = lessNow(v) || (v.parent as? View)?.let { isLess(it) } == true
    @Suppress("UNCHECKED_CAST") private fun lessNow(v: View) = (v.getTag(R.id.does_less) as? () -> Boolean)?.invoke() == true

    /** One view under a finger: whether it takes a tap, whether it's marked [always], and what's under the finger inside it. */
    class Spot(val takesTap: Boolean, val less: Boolean, val inside: List<Spot>) {
        fun holdsLess(): Boolean = less || inside.any { it.holdsLess() }
        /** Everything here that would take the tap is a marked control (or a container around one). */
        fun onlyLess(): Boolean = if (less) true else (!takesTap || holdsLess()) && inside.all { it.onlyLess() }
    }
    private fun spot(v: View, x: Float, y: Float): Spot? {
        if (v.visibility != View.VISIBLE) return null
        val at = IntArray(2); v.getLocationOnScreen(at)
        if (x < at[0] || y < at[1] || x >= at[0] + v.width || y >= at[1] + v.height) return null
        val kids = (v as? ViewGroup)?.let { g -> (0 until g.childCount).mapNotNull { spot(g.getChildAt(it), x, y) } }.orEmpty()
        return Spot(v.isClickable || v.isLongClickable, lessNow(v), kids)
    }

    /** One window's touches. Decided as the finger goes down, for the whole touch: one that began before isn't cut off. */
    class Gate {
        private var dropping = false
        /** A pop-up that says yes to something came up at this time: until it has been there a moment only its Cancel works (R20-R1, AllowTap). */
        var opened = 0L
        private fun early(e: MotionEvent) = opened != 0L && e.downTime - opened < AllowTap.SETTLE_MS
        fun drops(root: View?, e: MotionEvent): Boolean {
            if (e.actionMasked == MotionEvent.ACTION_DOWN) dropping = (shut() || wasShut(e.downTime) || early(e) || (root != null && RealHand.turnedAway(root.context, e))) && !(root?.let { spot(it, e.rawX, e.rawY) }?.let { it.holdsLess() && it.onlyLess() } ?: false)
            return dropping
        }
    }

    /** Every screen of Atlas's drops touches while [shut]. Set once, in AtlasApp. */
    fun watch(app: Application) = app.registerActivityLifecycleCallbacks(object : Application.ActivityLifecycleCallbacks {
        override fun onActivityCreated(a: Activity, b: Bundle?) = watch(a.window)
        override fun onActivityStarted(a: Activity) {}
        override fun onActivityResumed(a: Activity) = RealHand.watchWindow(a.window.decorView)
        override fun onActivityPaused(a: Activity) {}
        override fun onActivityStopped(a: Activity) {}
        override fun onActivitySaveInstanceState(a: Activity, b: Bundle) {}
        override fun onActivityDestroyed(a: Activity) {}
    })
    /** The same for one window: a pop-up dialog that can widen what Atlas may do has its own. */
    fun watch(w: Window?) { w?.callback?.let { if (it !is Shut) w.callback = Shut(w, it) } }

    /** Shows a pop-up dialog like Atlas's screens: the AI's touches don't reach it, its Cancel always works. (Android gives each its own window.) */
    fun <D : android.app.AlertDialog> show(d: D): D { d.show(); watch(d.window); d.window?.decorView?.let { RealHand.watchWindow(it) }
        // a pop-up that asks something: its yes is only for his own hand
        if (!d.getButton(android.app.AlertDialog.BUTTON_NEGATIVE)?.text.isNullOrEmpty()) d.getButton(android.app.AlertDialog.BUTTON_POSITIVE)?.let { RealHand.needsUnguarded(it) }
        if (!d.getButton(android.app.AlertDialog.BUTTON_POSITIVE)?.text.isNullOrEmpty()) (d.window?.callback as? Shut)?.gate?.opened = android.os.SystemClock.uptimeMillis()
        d.getButton(android.app.AlertDialog.BUTTON_NEGATIVE)?.let { always(it) }; return d }

    private class Shut(private val w: Window, private val to: Window.Callback) : Window.Callback by to {
        val gate = Gate()
        override fun dispatchTouchEvent(e: MotionEvent?): Boolean { if (e != null) AllowTap.heard(e); return if (e != null && gate.drops(w.peekDecorView(), e)) true else to.dispatchTouchEvent(e) }
        override fun dispatchKeyEvent(e: android.view.KeyEvent?): Boolean { if (e != null) RealHand.heard(e); return to.dispatchKeyEvent(e) }
        // ("by" doesn't pass on the methods Java gives a body)
        override fun onProvideKeyboardShortcuts(data: MutableList<android.view.KeyboardShortcutGroup>?, menu: android.view.Menu?, deviceId: Int) = to.onProvideKeyboardShortcuts(data, menu, deviceId)
        override fun onPointerCaptureChanged(on: Boolean) = to.onPointerCaptureChanged(on)
    }
}
