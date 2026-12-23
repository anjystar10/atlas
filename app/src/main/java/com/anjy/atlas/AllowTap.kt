package com.anjy.atlas

import android.os.SystemClock
import android.view.HapticFeedbackConstants
import android.view.MotionEvent
import android.view.View
import android.view.ViewTreeObserver
import kotlin.math.abs

/**
 * When a tap on Allow counts (R20-R1). Answering one request moves the next one up, with its own Allow right under the
 * finger: the second tap of a double tap then allowed something nobody had read. So an Allow counts only when that button,
 * for that request, had been in that place on screen for [SETTLE_MS] before the finger came down, and never as the second
 * tap of two. It is judged where the tap is handled, by when the finger touched the glass, however late a busy app gets to
 * it. Deny, Stop and the rest are never held up.
 */
object AllowTap {
    const val SETTLE_MS = 700L
    /** Two touches in one place closer together than this are a double tap. */
    const val DOUBLE_MS = 400L
    const val TOO_SOON = "That had only just appeared or moved, so nothing was allowed. Look at it, then tap again."

    /** One Allow button: which request it has been for, where, and since when. All times are SystemClock.uptimeMillis. */
    class Rule {
        private var request: String? = null
        private var x = 0; private var y = 0
        var since = 0L; private set
        /** It is on screen now, for [request], at [x], [y]. [from]: since when, if it is a redrawn copy of one that was already there. */
        fun seen(request: String?, x: Int, y: Int, slop: Int, now: Long, from: Long = now) {
            if (since != 0L && request == this.request && abs(x - this.x) <= slop && abs(y - this.y) <= slop) return
            this.request = request; this.x = x; this.y = y; since = from
        }
        fun where() = Triple(request, x, y)
        /** Not to be seen, or covered: it starts again. */
        fun gone() { since = 0L }
        /** Does a tap whose finger came down at [down] count? */
        fun counts(down: Long, second: Boolean) = request != null && since != 0L && !second && down - since >= SETTLE_MS
    }

    /** The user's touches, one after the other. */
    class Touches {
        private var x = 0f; private var y = 0f
        private var down = 0L; private var heard = 0L
        private var second = false; private var held = false
        /** A finger came down at [at]; Atlas hears of it [now]. */
        fun down(x: Float, y: Float, at: Long, now: Long, near: Float) {
            second = down != 0L && at - down < DOUBLE_MS && abs(x - this.x) <= near && abs(y - this.y) <= near
            this.x = x; this.y = y; down = at; heard = now; held = true
        }
        /** It was lifted (or taken away): the click it makes comes right after. However long it was held, it began when it came down. */
        fun up(now: Long) { held = false; heard = now }
        /** The touch a click [now] comes from: when it began, and whether it was the second of two. A click with no touch (a screen reader's) begins now. */
        fun of(now: Long): Pair<Long, Boolean> = if (down != 0L && now - heard < (if (held) 60_000 else 1_000)) down to second else now to false
    }

    private val touches = Touches()
    /** Every touch in Atlas's windows, before any button gets it (OwnScreen's windows, and the floating panel). */
    fun heard(e: MotionEvent) {
        if (e.actionMasked == MotionEvent.ACTION_UP || e.actionMasked == MotionEvent.ACTION_CANCEL) touches.up(SystemClock.uptimeMillis())
        else if (e.actionMasked == MotionEvent.ACTION_DOWN) touches.down(e.rawX, e.rawY, e.downTime, SystemClock.uptimeMillis(), 48 * android.content.res.Resources.getSystem().displayMetrics.density)
    }

    private class Left(val x: Int, val y: Int, val since: Long, val at: Long)
    /** Buttons a redraw has just taken away: the same one, for the same request in the same place, carries on. */
    private val left = HashMap<String, Left>()

    /** Makes [v] an Allow for whatever [request] names now (a token): [yes] runs only for a tap that counts. */
    fun <V : View> guard(v: V, request: () -> String?, yes: () -> Unit): V {
        val rule = Rule(); val at = IntArray(2); val slop = (8 * v.resources.displayMetrics.density).toInt()
        fun name(r: String?) = "${(v as? android.widget.TextView)?.text}|$r"
        fun look() {
            val p = v.parent as? View; val now = SystemClock.uptimeMillis()
            if (p == null || !v.isShown || v.windowVisibility != View.VISIBLE || v.width == 0 || covered(v)) return rule.gone()
            // where the page puts it: its own small shrink under a finger is not a move
            p.getLocationOnScreen(at); val x = at[0] + v.left - p.scrollX; val y = at[1] + v.top - p.scrollY; val r = request()
            val was = left[name(r)]?.takeIf { now - it.at < 250 && abs(x - it.x) <= slop && abs(y - it.y) <= slop }
            rule.seen(r, x, y, slop, now, was?.since ?: now)
        }
        val draw = ViewTreeObserver.OnPreDrawListener { look(); true }
        // back from behind a dialog, the shade or another app
        val focus = ViewTreeObserver.OnWindowFocusChangeListener { if (it) { rule.gone(); look() } }
        var on: ViewTreeObserver? = null
        fun start() { on = v.viewTreeObserver.also { it.addOnPreDrawListener(draw); it.addOnWindowFocusChangeListener(focus) } }
        v.addOnAttachStateChangeListener(object : View.OnAttachStateChangeListener {
            override fun onViewAttachedToWindow(x: View) { rule.gone(); start() }
            override fun onViewDetachedFromWindow(x: View) {
                on?.takeIf { it.isAlive }?.let { it.removeOnPreDrawListener(draw); it.removeOnWindowFocusChangeListener(focus) }; on = null
                val now = SystemClock.uptimeMillis(); left.values.removeAll { now - it.at > 250 }
                if (rule.since != 0L) { val (r, px, py) = rule.where(); left[name(r)] = Left(px, py, rule.since, now) }
                rule.gone()
            }
        })
        if (v.isAttachedToWindow) start()
        v.isClickable = true
        v.setOnClickListener {
            look(); val (down, second) = touches.of(SystemClock.uptimeMillis())
            if (rule.counts(down, second)) { it.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY); yes() }
            else if (!second) android.widget.Toast.makeText(it.context, TOO_SOON, android.widget.Toast.LENGTH_LONG).show()   // (after a double tap the first tap's own answer is on screen)
        }
        return v
    }

    /** Is a pop-up, or another page, over the middle of [v] in Atlas's own window? What can't be seen isn't being read. */
    private fun covered(v: View): Boolean {
        val at = IntArray(2); v.getLocationOnScreen(at); val x = at[0] + v.width / 2; val y = at[1] + v.height / 2; var c: View = v
        while (true) {
            val p = c.parent as? android.view.ViewGroup ?: return false
            for (i in p.indexOfChild(c) + 1 until p.childCount) {
                val s = p.getChildAt(i); if (s.visibility != View.VISIBLE || !s.isClickable) continue
                s.getLocationOnScreen(at); if (x in at[0] until at[0] + s.width && y in at[1] until at[1] + s.height) return true
            }
            c = p
        }
    }

    private var pressed = 0L
    /**
     * A button on one of Atlas's notifications was pressed: is it too soon after another? Answering one moves the next one's
     * buttons up in the shade, and Atlas can't see where those are.
     */
    @Synchronized fun again(now: Long = SystemClock.uptimeMillis()): Boolean { val soon = pressed != 0L && now - pressed < SETTLE_MS; pressed = now; return soon }
}
