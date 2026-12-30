package com.anjy.atlas

import android.content.ComponentName
import android.content.Context
import android.hardware.biometrics.BiometricManager
import android.hardware.biometrics.BiometricPrompt
import android.os.Build
import android.os.CancellationSignal
import android.os.Handler
import android.os.Looper
import android.os.SystemClock
import android.provider.Settings
import android.view.HapticFeedbackConstants
import android.view.InputDevice
import android.view.KeyEvent
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.ViewGroup
import android.view.accessibility.AccessibilityManager
import android.view.accessibility.AccessibilityNodeInfo
import android.widget.Toast

/**
 * Only his own hand says yes (R32; the PC's half is desktop/realhand.js).
 *
 * Another app he gave accessibility access can press buttons on the screen, Atlas's too, and one that may read
 * notifications can press what is on them. So:
 *  - A yes ([AllowTap.guard], and the yes of Atlas's own pop-ups: [needs]) counts at once only for a finger, a pen or a key
 *    that came from the phone's real touch screen or keyboard ([judge]), with nothing drawn over the button.
 *  - Pressed any other way (a screen reader does it so, but another app could too), Atlas asks who is there first, with
 *    Android's own fingerprint or PIN page, which no app can answer ([prove]). So TalkBack still has a way.
 *  - While an app that isn't an assistive tool has accessibility access ([strangers]), it works nothing in Atlas's
 *    windows: neither made touches nor presses through accessibility. Stop and Deny ([OwnScreen.always]) always do. It could
 *    still draw over Atlas, which Android doesn't mark for such an app, so a yes then asks for his fingerprint or PIN too.
 *  - A notification can say no, never yes: its yes opens the question in Atlas ([AnswerActivity]).
 *  - On Android 14 and later the yes buttons are also hidden from apps that don't say they are assistive tools.
 *
 * What this can't stop is written down in docs/rewrite/real-hand-phone.md.
 */
object RealHand {
    enum class By { HAND, COVERED, MADE }
    /**
     * KeyEvent.FLAG_IS_ACCESSIBILITY_EVENT, which Android sets but doesn't publish. MotionEvent has the same one, but there it doesn't say that a
     * service made the touch, only that it went through Android's accessibility filter: with any service on that may make gestures (Atlas's own is
     * one), every touch of his real finger has it (AOSP, MotionEventInjector.onMotionEvent). So touches go by where they came from: what such a
     * service makes comes from no input device (KeyCharacterMap.VIRTUAL_KEYBOARD).
     */
    private const val FROM_ACCESSIBILITY = 0x800

    /** Whose touch it is. [device]: did it come from an input device of the phone's? [exploring]: a screen reader handles touches itself, and may press with a copy of his last one, so none of them says who pressed. */
    fun judge(flags: Int, device: Boolean, exploring: Boolean): By = when {
        !device || exploring -> By.MADE
        // the touch went through another app's window. (A bubble or a dimmer that covers another part of Atlas sets only the "partially" mark: that isn't over his finger)
        flags and MotionEvent.FLAG_WINDOW_IS_OBSCURED != 0 -> By.COVERED
        else -> By.HAND
    }
    private fun real(id: Int) = id > 0 && InputDevice.getDevice(id)?.isVirtual == false
    /** On an emulator in a test, nobody's finger is there: only a test inside Atlas's own process can set this (RealHandTest looks that nothing else does). */
    @Volatile internal var standIn: ((MotionEvent) -> By?)? = null
    fun by(e: MotionEvent): By = standIn?.invoke(e) ?: judge(e.flags, real(e.deviceId), manager?.isTouchExplorationEnabled ?: true)
    @Volatile private var manager: AccessibilityManager? = null
    private fun by(e: KeyEvent): By = if (e.flags and (KeyEvent.FLAG_SOFT_KEYBOARD or FROM_ACCESSIBILITY) == 0 && real(e.deviceId)) By.HAND else By.MADE

    /** The last touch, or the last key that presses a button: one press is one click, in the place where it was. */
    class Presses {
        private var by = By.MADE; private var x = 0f; private var y = 0f; private var at = 0L; private var key = false; private var held = false
        fun down(x: Float, y: Float, by: By, now: Long) { this.by = by; this.x = x; this.y = y; at = now; key = false; held = true }
        /** The same touch goes on, or ends: it is only as good as its worst part. */
        fun more(x: Float, y: Float, by: By, now: Long, up: Boolean) { if (by > this.by) this.by = by; this.x = x; this.y = y; at = now; if (up) held = false }
        fun key(by: By, now: Long) { this.by = by; at = now; key = true; held = false }
        /** Whose a click [now] is, on a button that takes up [left]..[right] and [top]..[bottom], and [slop] around it (as far as Android lets a finger slip off). No press of its own: made. It's used up. */
        fun take(left: Int, top: Int, right: Int, bottom: Int, now: Long, slop: Int = 0): By {
            val fresh = at != 0L && now - at < (if (held) 60_000 else 1_000)
            val r = if (fresh && (key || (x >= left - slop && x < right + slop && y >= top - slop && y < bottom + slop))) by else By.MADE
            at = 0L; return r
        }
    }
    private val presses = Presses()
    /** Every touch in Atlas's windows (AllowTap.heard). */
    fun heard(e: MotionEvent) {
        val now = SystemClock.uptimeMillis()
        if (e.actionMasked == MotionEvent.ACTION_DOWN) presses.down(e.rawX, e.rawY, by(e), now)
        else presses.more(e.rawX, e.rawY, by(e), now, e.actionMasked == MotionEvent.ACTION_UP || e.actionMasked == MotionEvent.ACTION_CANCEL)
    }
    /** The keys that press a button. */
    private val PRESS = setOf(KeyEvent.KEYCODE_ENTER, KeyEvent.KEYCODE_NUMPAD_ENTER, KeyEvent.KEYCODE_SPACE, KeyEvent.KEYCODE_DPAD_CENTER)
    fun heard(e: KeyEvent) { if (e.keyCode in PRESS) presses.key(by(e), SystemClock.uptimeMillis()) }

    // ---------------------------------------------------------------- presses through accessibility

    private var through = 0   // a press is being made through accessibility right now
    private fun of(v: View): By {
        if (through > 0) return By.MADE
        val at = IntArray(2); v.getLocationOnScreen(at)
        return presses.take(at[0], at[1], at[0] + v.width, at[1] + v.height, SystemClock.uptimeMillis(), ViewConfiguration.get(v.context).scaledTouchSlop)
    }

    /** [v] is a yes. Its press is judged by [yes]; apps that aren't assistive tools don't even see it (Android 14 and later). */
    fun <V : View> needs(v: V): V {
        if (v.getTag(R.id.needs_hand) == false) { v.setOnTouchListener(null); v.setOnKeyListener(null) }   // (a pop-up's yes that gets a rule of its own: asked once, not twice)
        v.setTag(R.id.needs_hand, true); watch(v)
        if (Build.VERSION.SDK_INT >= 34) v.setAccessibilityDataSensitive(View.ACCESSIBILITY_DATA_SENSITIVE_YES)
        return v
    }

    /** [v] lets Atlas, or another device, do more from now on: [go] only for his own hand, as a yes to one request. */
    fun <V : View> guard(v: V, go: () -> Unit): V { needs(v); v.setOnClickListener { yes(it) { it.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY); go() } }; return v }

    /** The same for a choice that can go either way: [more] is asked as it's pressed, not when it was drawn, since another device may have changed it since. */
    fun <V : View> guardIf(v: V, more: () -> Boolean, go: () -> Unit): V { needs(v); v.setOnClickListener { if (more()) yes(it, go) else go() }; return v }

    /** A pop-up's own yes button, whose work belongs to Android's dialog: judged before it hears of the press (here, and [turnedAway]). */
    fun needsUnguarded(v: View) { needs(v); v.setTag(R.id.needs_hand, false)
        v.setOnTouchListener { x, e -> if (e.actionMasked != MotionEvent.ACTION_DOWN || (by(e) == By.HAND && !strangers(x.context))) false else { if (by(e) == By.COVERED) say(x.context, COVERED) else prove(x.context) { x.performClick() }; true } }
        v.setOnKeyListener { x, k, e -> if (k !in PRESS || (by(e) == By.HAND && !strangers(x.context))) false else { if (e.action == KeyEvent.ACTION_UP) prove(x.context) { x.performClick() }; true } } }

    /** A yes was pressed on [v]: [go] runs at once for his own hand, after his fingerprint or PIN for a press nobody can place or while [strangers] could be drawing over it, and not at all under another app's window. */
    fun yes(v: View, go: () -> Unit) = when (of(v)) {
        By.HAND -> if (strangers(v.context)) prove(v.context, go) else go()
        By.COVERED -> say(v.context, COVERED)
        By.MADE -> prove(v.context, go)
    }
    const val COVERED = "Another app is showing something over Atlas, so nothing was allowed. Close it, then tap again."
    const val NO_LOCK = "Atlas couldn't tell that this was your own finger, so nothing was allowed. Tap it yourself, answer on your laptop, or set a screen lock so Atlas can ask for it."
    const val NOT_TYPED = "Atlas couldn't tell that you wrote this yourself, so it gave no more budget. Write and send it with your own finger."
    const val STRANGER = "Another app tried to use Atlas's screen, and Atlas didn't let it. If that was you, tap with your finger."
    private var told = 0L
    private fun say(c: Context, s: String) { val now = SystemClock.uptimeMillis(); if (now - told < 2_000) return; told = now; Toast.makeText(c, s, Toast.LENGTH_LONG).show() }

    private var asking: CancellationSignal? = null
    /** Android's own page for the fingerprint, face or PIN: no app can press or read it. Only a real unlock runs [go]. */
    private fun prove(c: Context, go: () -> Unit) {
        val how = BiometricManager.Authenticators.BIOMETRIC_STRONG or BiometricManager.Authenticators.DEVICE_CREDENTIAL
        if (c.getSystemService(BiometricManager::class.java)?.canAuthenticate(how) != BiometricManager.BIOMETRIC_SUCCESS) return say(c, NO_LOCK)
        asking?.cancel(); val stop = CancellationSignal(); asking = stop
        try {
            BiometricPrompt.Builder(c).setTitle("Is this you?").setSubtitle(if (strangers(c)) "Another app with accessibility access is on" else "Something other than your finger pressed yes in Atlas")
                .setDescription(if (strangers(c)) "It could show or press things over Atlas. Unlock only if you pressed yes and know what it allows." else "Unlock only if you pressed it and know what it allows.")
                .setConfirmationRequired(true).setAllowedAuthenticators(how).build()
                .authenticate(stop, c.mainExecutor, object : BiometricPrompt.AuthenticationCallback() {
                    override fun onAuthenticationSucceeded(r: BiometricPrompt.AuthenticationResult?) { if (asking === stop) { asking = null; go() } }
                    override fun onAuthenticationError(code: Int, s: CharSequence?) { if (asking === stop) asking = null }
                })
        } catch (_: Exception) { say(c, NO_LOCK) }
    }

    /**
     * Apps with accessibility access that don't say they are assistive tools (TalkBack, Switch Access and Voice Access do).
     * One that Android names but can't describe counts as one of them; Atlas's own access has its own rules (OwnScreen).
     */
    fun strangers(c: Context): Boolean {
        val on = Settings.Secure.getString(c.contentResolver, Settings.Secure.ENABLED_ACCESSIBILITY_SERVICES)
        val tools = try { c.getSystemService(AccessibilityManager::class.java).getEnabledAccessibilityServiceList(-1).filter { it.isAccessibilityTool }.mapNotNull { ComponentName.unflattenFromString(it.id ?: "") } } catch (_: Exception) { emptyList() }
        return strangers(on, c.packageName, tools.map { it.flattenToString() })
    }
    internal fun strangers(enabled: String?, me: String, tools: Collection<String>): Boolean =
        enabled.orEmpty().split(':').filter { it.isNotBlank() }.any { name ->
            val pkg = name.substringBefore('/'); val cls = name.substringAfter('/', "")
            pkg != me && (if (cls.startsWith(".")) "$pkg/$pkg$cls" else name) !in tools
        }

    /** A made touch that Atlas's windows don't take at all (OwnScreen's gate). */
    fun turnedAway(c: Context, e: MotionEvent): Boolean = (by(e) == By.MADE && strangers(c)).also { if (it) say(c, STRANGER) }

    /** Presses, and text put in, through accessibility: noted, and turned away while [strangers]. The view's own rules come after. */
    private class Watch(private val before: View.AccessibilityDelegate?) : View.AccessibilityDelegate() {
        override fun performAccessibilityAction(v: View, action: Int, args: android.os.Bundle?): Boolean {
            val less = OwnScreen.isLess(v)
            if (action in WORKS && !less && strangers(v.context)) { say(v.context, STRANGER); return false }
            if (action == AccessibilityNodeInfo.ACTION_CLICK && v.getTag(R.id.needs_hand) == false) { prove(v.context) { v.performClick() }; return true }
            through++
            try { return before?.performAccessibilityAction(v, action, args) ?: super.performAccessibilityAction(v, action, args) }
            finally { through--; if (action in WRITES) v.setTag(R.id.text_not_his, (v as? android.widget.TextView)?.text?.isNotEmpty()) }
        }
        override fun onInitializeAccessibilityNodeInfo(v: View, i: AccessibilityNodeInfo) = before?.onInitializeAccessibilityNodeInfo(v, i) ?: super.onInitializeAccessibilityNodeInfo(v, i)
        override fun onInitializeAccessibilityEvent(v: View, e: android.view.accessibility.AccessibilityEvent) = before?.onInitializeAccessibilityEvent(v, e) ?: super.onInitializeAccessibilityEvent(v, e)
        override fun onPopulateAccessibilityEvent(v: View, e: android.view.accessibility.AccessibilityEvent) = before?.onPopulateAccessibilityEvent(v, e) ?: super.onPopulateAccessibilityEvent(v, e)
        override fun dispatchPopulateAccessibilityEvent(v: View, e: android.view.accessibility.AccessibilityEvent) = before?.dispatchPopulateAccessibilityEvent(v, e) ?: super.dispatchPopulateAccessibilityEvent(v, e)
        override fun sendAccessibilityEvent(v: View, t: Int) = before?.sendAccessibilityEvent(v, t) ?: super.sendAccessibilityEvent(v, t)
        override fun sendAccessibilityEventUnchecked(v: View, e: android.view.accessibility.AccessibilityEvent) = before?.sendAccessibilityEventUnchecked(v, e) ?: super.sendAccessibilityEventUnchecked(v, e)
        override fun onRequestSendAccessibilityEvent(p: ViewGroup, v: View, e: android.view.accessibility.AccessibilityEvent) = before?.onRequestSendAccessibilityEvent(p, v, e) ?: super.onRequestSendAccessibilityEvent(p, v, e)
        override fun getAccessibilityNodeProvider(v: View) = before?.getAccessibilityNodeProvider(v) ?: super.getAccessibilityNodeProvider(v)
    }
    private val WRITES = setOf(AccessibilityNodeInfo.ACTION_SET_TEXT, AccessibilityNodeInfo.ACTION_PASTE)
    private val WORKS = WRITES + setOf(AccessibilityNodeInfo.ACTION_CLICK, AccessibilityNodeInfo.ACTION_LONG_CLICK, android.R.id.accessibilityActionImeEnter)   // (its number: the object doesn't exist in a test without a phone)
    private fun watch(v: View) { if (manager == null) manager = v.context.applicationContext?.getSystemService(AccessibilityManager::class.java); val d = v.accessibilityDelegate; if (d !is Watch) v.accessibilityDelegate = Watch(d) }
    private fun watchAll(v: View) { if (v.isClickable || v.isLongClickable || v is android.widget.EditText) watch(v); if (v is ViewGroup) for (i in 0 until v.childCount) watchAll(v.getChildAt(i)) }
    /** Everything that can be pressed or written in under [root], now and after each time it's laid out anew. */
    fun watchWindow(root: View) { if (root.getTag(R.id.needs_hand) != null) return; root.setTag(R.id.needs_hand, true); watchAll(root); root.viewTreeObserver.addOnGlobalLayoutListener { watchAll(root) } }

    // ---------------------------------------------------------------- a yes typed in the chat

    /**
     * Was what's in [f] put there by his keyboard, and sent by his hand on [sent] (null: by the keyboard's own Send key)?
     * If not, the message still goes, and approves nothing (Situation.consent).
     */
    fun typed(f: android.widget.EditText, sent: View?): Boolean {
        val his = f.getTag(R.id.text_not_his) != true && through == 0 && (sent == null || of(sent) == By.HAND)
        f.setTag(R.id.text_not_his, null); return his
    }
}
