package com.anjy.atlas

import android.graphics.Point
import android.graphics.Rect
import android.view.View
import android.widget.TextView

/** Whether he can really see something: a "yes" only counts for a request that was in front of him (R35-R1). */
internal object OnScreen {
    /** [v] can be seen from [from] of its height (0: its top) down to its end; what a list scrolled away or a small pane cut off doesn't count. */
    fun end(v: View?, from: Float = 0f): Boolean {
        if (v == null || !v.isShown || v.height == 0 || v.windowVisibility != View.VISIBLE) return false
        val r = Rect(); val o = Point(); if (!v.getGlobalVisibleRect(r, o)) return false
        return r.top - o.y <= v.height * from + 1 && r.bottom - o.y >= v.height - 2
    }
    /**
     * What he has seen of one message so far, for one that doesn't fit on the screen at once (R35-R9): each strip of it
     * counts once it was wholly in view, so he can scroll through it, in any order. A strip that never was, doesn't count.
     */
    class Seen {
        private var of = ""; private var height = 0; private val strips = java.util.BitSet(N)
        /** Adds what shows of [v], message [id], now. [floor]: from there down (on the window) something covers it. True: all of it from [from] on was seen. */
        fun add(id: String, v: View?, from: Float, floor: Int): Boolean {
            if (v == null || !v.isShown || v.height == 0 || v.windowVisibility != View.VISIBLE) return false
            if (id != of || v.height != height) { of = id; height = v.height; strips.clear() }   // laid out anew: the strips aren't the same words any more
            val r = Rect(); val o = Point()
            if (v.getGlobalVisibleRect(r, o)) show(r.top - o.y, minOf(r.bottom, floor) - o.y)
            return all(from)
        }
        private fun show(top: Int, bottom: Int) { for (i in 0 until N) if (i.toLong() * height / N >= top - 1 && (i + 1L) * height / N <= bottom + 2) strips.set(i) }
        private fun all(from: Float) = strips.nextClearBit((from * N).toInt().coerceIn(0, N - 1)) >= N
        private companion object { const val N = 200 }
    }
    /** None of [t]'s text was left out with a "…". */
    fun uncut(t: TextView): Boolean { val l = t.layout ?: return false; return l.text.length == t.text.length && (0 until l.lineCount).none { l.getEllipsisCount(it) > 0 } && l.height <= t.height }
}
