package com.anjy.atlas

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Color
import android.graphics.Rect
import android.os.PowerManager
import android.util.Log
import android.view.Display
import android.view.MotionEvent
import android.view.ScaleGestureDetector
import android.view.View
import android.view.ViewConfiguration
import android.view.ViewTreeObserver
import android.view.accessibility.AccessibilityNodeInfo
import android.widget.FrameLayout
import android.widget.TextView
import kotlin.math.abs
import kotlin.math.hypot

/**
 * The Atlas Mind, Atlas's face: a star of light inside a shell that carries the voice, with a glowing cluster for each
 * part of Atlas. Every point in a cluster is something real (MindData.kt). The PC's is desktop/renderer/mind.js.
 *
 * Two kinds. [full] fills its box, can be turned, zoomed and tapped, and names its clusters. The small one is the same
 * Mind with far fewer points: the floating one, the chat's corner, the panel, alarms.
 *
 * Drawn by the graphics chip ([MindGl]). Its first frame is checked before it's shown; if the chip can't draw it (a black
 * square, nothing, far too slow, or no chip at all) one still picture is painted instead ([MindStill]), so no phone ever
 * shows a broken Mind. Reduce Motion ([still]) shows one frame for each thing it's doing and holds it.
 */
@SuppressLint("ViewConstructor")
class MindView(context: Context, val full: Boolean = false, /** On a light page: ink rather than light. */ @Volatile var day: Boolean = false) : FrameLayout(context) {
    /** What Atlas is doing. At rest a bot that needs the user turns it gold by itself ([MindMotion.showing]). */
    @Volatile var state = MindState.IDLE
        set(v) { if (field != v) { field = v; changed() } }
    /** Loudness of the voice it's hearing or speaking with, 0..1 (eased while drawing). */
    @Volatile var level = 0f
        set(v) { field = v.coerceIn(0f, 1f); picture?.level = field }
    /** Reduce Motion: holding still. */
    @Volatile var still = Prefs.reduceMotion(context)
        set(v) { field = v; changed() }
    /** A tap on the core. */
    var onCore: (() -> Unit)? = null
    /** A tap on a cluster (the full one). */
    var onOpen: ((MindData.Part) -> Unit)? = null
    /** It has the screen to itself: every drag turns it (on a page that scrolls, only sideways ones do). */
    var alone = false

    internal val motion = MindMotion(full)
    internal val shape get() = Mind.shape(full)
    @Volatile internal var scrolledAway = false; private set
    @Volatile private var touching = false
    @Volatile private var saver = false
    private val density = resources.displayMetrics.density
    private var gl: MindGl? = null
    private var picture: MindStill? = null

    init {
        clipChildren = false
        if (gpuBroken || remembersStill(context)) {
            if (!gpuBroken) { gpuBroken = true; gpuProblem = "software or too slow (found earlier)" }
            usePicture()
        } else MindGl(context, this) { reason -> post { onGpuFailed(reason) } }.let { gl = it; addView(it, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT)) }
    }

    internal fun showing() = MindMotion.showing(state, Mind.needs, Mind.busy)
    internal fun changed() {
        gl?.changed()
        // (no drawing thread moves the still one: where its clusters are is worked out here, for the names and for taps)
        picture?.let { if (width > 0) { step(0.0, true); drawnFrame() }; it.changed() }
    }
    override fun onSizeChanged(w: Int, h: Int, ow: Int, oh: Int) { super.onSizeChanged(w, h, ow, oh); if (picture != null) { step(0.0, true); drawnFrame() } }

    // ---- asked by the drawing thread
    /** The voice it moves with. Android doesn't say how loud Atlas's own voice is, so while Atlas speaks it is a steady lively beat. */
    private fun voice() = if (state == MindState.SPEAKING && level <= 0.02f) MindMotion.beat(motion.time) else level
    internal fun gapMs() = MindMotion.gapMs(showing(), level, touching, !full, saver, motion.calm)
    internal fun step(dt: Double, hold: Boolean) = synchronized(motion) {
        motion.touching = touching
        motion.step(showing(), if (hold) 0f else voice(), dt, (width / density).toDouble().coerceAtLeast(1.0), (height / density).toDouble().coerceAtLeast(1.0), shape.places, hold)
    }
    internal fun wake() = synchronized(motion) { motion.wake() }
    internal fun drawnFrame() { if (!placed) { placed = true; post(firstNames) } else if (naming || named) post(placeNames) }
    /** A frame has been drawn: until then nobody knows where the clusters are, and their names would lie in a corner of an empty screen. */
    @Volatile private var placed = false
    private var nameUntil = 0L
    private val firstNames = Runnable { val left = nameUntil - android.os.SystemClock.uptimeMillis(); nameUntil = 0L; if (left > 0) name(left) }

    // ---- is it seen
    private val onScroll = ViewTreeObserver.OnScrollChangedListener { lookAway() }
    private val onLayout = ViewTreeObserver.OnGlobalLayoutListener { lookAway() }
    /** Scrolled off, or pushed off by something that grew: either way no part of it is on screen. */
    private fun lookAway() { val away = isShown && !getGlobalVisibleRect(seenRect); if (away != scrolledAway) { scrolledAway = away; gl?.updatePaused() } }
    private val seenRect = Rect()

    // a watchdog: a Mind that is on screen but hasn't shown a frame within 4 s (say, in a window the graphics chip
    // doesn't draw) switches to the picture rather than leaving an empty space. Only one that could have drawn counts:
    // shown, in a visible window, with the screen on. Android draws nothing while the screen is off (Atlas on screen
    // started at boot or restarted in the night), so no frame could have come, and judging then put every one on the
    // processor until Atlas restarted.
    private val watchdog: Runnable = Runnable {
        val g = gl ?: return@Runnable
        if (g.hasShown) return@Runnable
        if (isAttachedToWindow && windowVisibility == View.VISIBLE && isShown && !scrolledAway && screenOn(this)) onGpuFailed("no frame within 4 s" + if (!isHardwareAccelerated) " (window not hardware-drawn)" else "")
        else postDelayed(watchdog, 4000)   // not on screen yet: check again later
    }

    override fun onAttachedToWindow() {
        super.onAttachedToWindow(); armWatchdog(); Mind.add(this); viewTreeObserver.addOnScrollChangedListener(onScroll); viewTreeObserver.addOnGlobalLayoutListener(onLayout)
        saver = context.getSystemService(PowerManager::class.java)?.isPowerSaveMode == true
    }
    override fun onDetachedFromWindow() {
        removeCallbacks(watchdog); removeCallbacks(unname); Mind.remove(this); if (viewTreeObserver.isAlive) { viewTreeObserver.removeOnScrollChangedListener(onScroll); viewTreeObserver.removeOnGlobalLayoutListener(onLayout) }
        super.onDetachedFromWindow()
    }
    override fun onWindowVisibilityChanged(visibility: Int) {
        super.onWindowVisibilityChanged(visibility); armWatchdog()
        if (visibility == View.VISIBLE) { saver = context.getSystemService(PowerManager::class.java)?.isPowerSaveMode == true; Mind.soon(context) }
    }
    override fun onVisibilityChanged(changedView: View, visibility: Int) { super.onVisibilityChanged(changedView, visibility); armWatchdog() }
    override fun onScreenStateChanged(screenState: Int) { super.onScreenStateChanged(screenState); armWatchdog() }
    private fun armWatchdog() { removeCallbacks(watchdog); if (gl?.hasShown == false && isAttachedToWindow) postDelayed(watchdog, 4000) }

    private fun onGpuFailed(reason: String) {
        if (gl == null) return
        removeCallbacks(watchdog)
        // a software chip won't change: remember it (for this version of Atlas) and don't try again. "Too slow" is not
        // remembered: frames are timed to the end of the chip's work, so a game or the camera busy on the chip makes
        // the Mind's frames slow for a while, and remembering that kept the old orb on the processor for good
        if (reason.startsWith("software graphics")) rememberStill(context)
        Log.w(TAG, "graphics chip can't draw the Mind ($reason); one still picture instead")
        gpuBroken = true; gpuProblem = reason
        gl?.let { removeView(it) }; gl = null
        usePicture()
    }

    private fun usePicture() {
        if (picture != null) return
        picture = MindStill(context, this).also { it.level = level; addView(it, 0, LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.MATCH_PARENT)) }
        if (width > 0) changed()
    }

    /** What it shows right now, for a page that is about to turn away (a page's own picture leaves a hole where it is). */
    fun snapshot(): android.graphics.Bitmap? = try { gl?.takeIf { it.hasShown && it.isAvailable }?.getBitmap((width / 3).coerceAtLeast(1), (height / 3).coerceAtLeast(1)) } catch (_: Throwable) { null }

    // ---- the names (the full one)

    private val names = if (!full) emptyList() else MindData.PARTS.mapIndexed { g, p ->
        TextView(context).apply {
            text = p.name; textSize = 14f; typeface = Type.semi(context); setPadding(dp(8), dp(3), dp(8), dp(3)); alpha = 0f; visibility = INVISIBLE
            setTextColor(if (day) Color.rgb(ink(p.color[0]), ink(p.color[1]), ink(p.color[2])) else Color.rgb(pale(p.color[0], 0.95f), pale(p.color[1], 0.97f), pale(p.color[2], 1f)))
            setOnClickListener { onOpen?.invoke(Mind.parts[g]) }
        }.also { addView(it, LayoutParams(LayoutParams.WRAP_CONTENT, LayoutParams.WRAP_CONTENT)) }
    }
    private fun pale(c: Float, white: Float) = ((c + (white - c) * 0.45f) * 255).toInt()
    private fun ink(c: Float) = (c * c * 105).toInt()
    private fun dp(v: Int) = (v * density).toInt()
    /** The names are wanted; still on screen. */
    @Volatile private var naming = false
    @Volatile private var named = false
    private val unname = Runnable { naming = false; names.forEach { n -> n.animate().alpha(0f).setDuration(500).withEndAction { if (!naming) { n.visibility = INVISIBLE; named = false } }.start() } }

    /** Shows what each cluster is, for [ms]. */
    fun name(ms: Long) {
        if (!full) return
        if (!placed || width == 0) { nameUntil = android.os.SystemClock.uptimeMillis() + ms; return }
        removeCallbacks(unname); postDelayed(unname, ms)
        if (naming) return
        naming = true; named = true; place(1f)
        names.forEach { it.visibility = VISIBLE; it.animate().alpha(1f).setDuration(400).withEndAction(null).start() }
    }
    private val placeNames = Runnable { place(0.25f) }
    /** Puts each name over its cluster, moving [part] of the way there so they glide, and none over another. */
    private fun place(part: Float) {
        val ps = Mind.parts
        val at = synchronized(motion) { shape.places.map { motion.toScreen(it[0], it[1], it[2]) } to motion.size }
        val wide = width / density.toDouble()
        val boxes = names.mapIndexed { g, n ->
            val q = at.first[g]; val w = (n.width.takeIf { it > 0 } ?: dp(84)) / density.toDouble(); val r = at.second * (0.45 + 0.55 * minOf(1.0, ps[g].count / 26.0))
            val above = q[1] - r * q[2] - 24; doubleArrayOf((q[0] - w / 2).coerceIn(4.0, maxOf(4.0, wide - w - 4)), if (above < 4) q[1] + r * 0.85 * q[2] else above, w)
        }
        val ys = MindMotion.apart(boxes)
        names.forEachIndexed { g, n -> n.translationX = (boxes[g][0] * density).toFloat(); val y = (ys[g] * density).toFloat(); n.translationY = if (part >= 1f) y else n.translationY + (y - n.translationY) * part }
    }

    // ---- turning, zooming, opening a cluster (the full one)

    private var downX = 0f; private var downY = 0f; private var lastX = 0f; private var lastY = 0f; private var moved = false
    private val slop = ViewConfiguration.get(context).scaledTouchSlop
    private val pinch = ScaleGestureDetector(context, object : ScaleGestureDetector.SimpleOnScaleGestureListener() {
        override fun onScale(d: ScaleGestureDetector): Boolean { synchronized(motion) { motion.pinch(d.scaleFactor) }; moved = true; changed(); return true }
    })

    @SuppressLint("ClickableViewAccessibility")   // (performClick is called, through tapped)
    override fun onTouchEvent(e: MotionEvent): Boolean {
        if (!full) return super.onTouchEvent(e)
        pinch.onTouchEvent(e)
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN -> { downX = e.x; downY = e.y; lastX = e.x; lastY = e.y; moved = false; parent?.requestDisallowInterceptTouchEvent(true); return true }
            MotionEvent.ACTION_POINTER_DOWN, MotionEvent.ACTION_POINTER_UP -> { val i = if (e.actionMasked == MotionEvent.ACTION_POINTER_UP && e.actionIndex == 0) 1 else 0; lastX = e.getX(i); lastY = e.getY(i) }
            MotionEvent.ACTION_MOVE -> {
                val dx = e.x - downX; val dy = e.y - downY
                if (!moved && hypot(dx, dy) > slop) {
                    // up and down is the page's
                    if (!alone && e.pointerCount == 1 && abs(dy) > abs(dx)) { parent?.requestDisallowInterceptTouchEvent(false); return true }
                    moved = true; touching = true; lastX = e.x; lastY = e.y; changed()
                }
                if (moved && e.pointerCount == 1) { synchronized(motion) { motion.drag((e.x - lastX) / density, if (alone) (e.y - lastY) / density else 0f) }; name(4000); if (still) changed() }
                lastX = e.x; lastY = e.y
            }
            MotionEvent.ACTION_UP -> { touching = false; if (!moved) tapped(e.x, e.y) }
            MotionEvent.ACTION_CANCEL -> touching = false
        }
        return true
    }

    private fun tapped(x: Float, y: Float) {
        val g = synchronized(motion) { motion.hit((x / density).toDouble(), (y / density).toDouble(), shape.places) }
        when {
            g == MindMotion.CORE -> performClick()
            g >= 0 -> { name(3000); onOpen?.invoke(Mind.parts[g]) }
            else -> name(5000)
        }
    }
    override fun performClick(): Boolean { val had = super.performClick(); onCore?.let { it(); return true }; return had }

    // a screen reader can't tap a cluster it can't see: each is an action of its own
    override fun onInitializeAccessibilityNodeInfo(i: AccessibilityNodeInfo) {
        super.onInitializeAccessibilityNodeInfo(i)
        if (full && onOpen != null) Mind.parts.forEachIndexed { g, p -> i.addAction(AccessibilityNodeInfo.AccessibilityAction(ACTIONS + g, "${p.name}, ${p.count}")) }
        if (onCore != null) { i.isClickable = true; i.addAction(AccessibilityNodeInfo.AccessibilityAction.ACTION_CLICK) }
    }
    override fun performAccessibilityAction(action: Int, arguments: android.os.Bundle?): Boolean {
        val g = action - ACTIONS; if (g in MindData.PARTS.indices) { onOpen?.invoke(Mind.parts[g]); return true }
        return super.performAccessibilityAction(action, arguments)
    }

    companion object {
        const val TAG = "AtlasMind"
        private const val ACTIONS = 0x0100_0000
        /** Set once the graphics chip has failed the first-frame check: every Mind then is a still picture. */
        @Volatile var gpuBroken = false; private set
        /** Why, for Me → Diagnostics. */
        @Volatile var gpuProblem: String? = null; private set
        private fun versionKey(ctx: Context) = "orb_cpu_" + try { ctx.packageManager.getPackageInfo(ctx.packageName, 0).longVersionCode } catch (_: Exception) { 0L }
        private fun remembersStill(ctx: Context) = Store.getFlag(ctx, versionKey(ctx))
        private fun rememberStill(ctx: Context) = Store.setFlag(ctx, versionKey(ctx), true)

        private val SOFTWARE = listOf("swiftshader", "llvmpipe", "softpipe", "software", "lavapipe")
        fun isSoftware(renderer: String) = SOFTWARE.any { renderer.contains(it, ignoreCase = true) }

        /**
         * What is wrong with a first frame, or null. [alpha] and [light]: the most in its middle row, [light] of any one
         * colour: gold by day has next to no blue, and looking for blue took every Mind that needs the user for a broken one.
         */
        fun wrong(alpha: Int, light: Int, corner: Int): String? = when {
            alpha < 90 -> "nothing drawn (alpha $alpha)"
            light < 50 -> "drew a shape with no light ($light)"
            corner > 40 -> "drew a filled square (corner alpha $corner)"
            else -> null
        }

        /**
         * Is frame number [n] a sign of a chip that can't keep up? The first two may include the driver preparing the
         * shaders: only an extreme time counts. After that, one very long frame or a slow average ([avg], 0 until there
         * are enough).
         */
        fun tooSlow(n: Int, ms: Float, avg: Float) = if (n < 2) ms > 800f else ms > 120f || avg > 18f
        /** The next lower sharpness; 0: give up and show the still picture. */
        fun lower(scale: Float) = when (scale) { 1f -> 0.6f; 0.6f -> 0.4f; else -> 0f }

        /** Whether the screen showing [v] is switched on (Android draws no window while it is off). */
        internal fun screenOn(v: View) = (v.display?.state ?: Display.STATE_ON) != Display.STATE_OFF
    }
}
