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
    /** What he has seen of one message so far: here only how it stands on the screen now; what that comes to is [YesRules.Seen]. */
    class Seen {
        private val seen = YesRules.Seen()
        /** Adds what shows of [v], message [id], now. [floor]: from there down (on the window) something covers it. True: all of it from [from] on was seen. */
        fun add(id: String, v: View?, from: Float, floor: Int): Boolean {
            if (v == null || !v.isShown || v.height == 0 || v.windowVisibility != View.VISIBLE) return false
            val r = Rect(); val o = Point(); val any = v.getGlobalVisibleRect(r, o)
            return seen.add(id, v.height, from, if (any) r.top - o.y else 0, if (any) minOf(r.bottom, floor) - o.y else -10)   // (nothing of it: no strip)
        }
    }
    /** None of [t]'s text was left out with a "…". */
    fun uncut(t: TextView): Boolean { val l = t.layout ?: return false; return l.text.length == t.text.length && (0 until l.lineCount).none { l.getEllipsisCount(it) > 0 } && l.height <= t.height }
}
