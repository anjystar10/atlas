package com.anjy.atlas

import android.app.Activity
import android.app.Instrumentation
import android.os.Bundle
import android.view.MotionEvent
import android.view.View

/**
 * Touches a real [SwipeScrollView] with two fingers, on Android itself (the crash is inside Android's ScrollView, so a
 * JVM test can't show it). The random-touch rig found it: both fingers down, a sideways swipe, then the second finger
 * lifts: "invalid pointerIndex -1". Run by tools/https_on_device.sh.
 */
class TouchOnDevice : Instrumentation() {
    override fun onCreate(arguments: Bundle?) { super.onCreate(arguments); start() }

    private fun event(action: Int, vararg fingers: Triple<Int, Float, Float>): MotionEvent = MotionEvent.obtain(1000, 1000, action, fingers.size,
        Array(fingers.size) { i -> MotionEvent.PointerProperties().apply { id = fingers[i].first; toolType = MotionEvent.TOOL_TYPE_FINGER } },
        Array(fingers.size) { i -> MotionEvent.PointerCoords().apply { x = fingers[i].second; y = fingers[i].third; pressure = 1f; size = 1f } },
        0, 0, 1f, 1f, 0, 0, 0x1002, 0)

    override fun onStart() {
        var drags = 0; var releases = 0; var failed: Throwable? = null
        runOnMainSync {
            try {
                val page = SwipeScrollView(targetContext, object : SwipeScrollView.Listener {
                    override fun onDrag(dx: Float, y: Float) { drags++ }
                    override fun onRelease(dx: Float, velocityX: Float, x: Float, y: Float) { releases++ }
                })
                page.addView(View(targetContext).apply { minimumHeight = 5000 })
                page.measure(View.MeasureSpec.makeMeasureSpec(1000, View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(1500, View.MeasureSpec.EXACTLY))
                page.layout(0, 0, 1000, 1500)
                val second = 1 shl MotionEvent.ACTION_POINTER_INDEX_SHIFT
                page.dispatchTouchEvent(event(MotionEvent.ACTION_DOWN, Triple(0, 200f, 700f)))
                page.dispatchTouchEvent(event(MotionEvent.ACTION_POINTER_DOWN or second, Triple(0, 200f, 700f), Triple(1, 600f, 700f)))
                page.dispatchTouchEvent(event(MotionEvent.ACTION_MOVE, Triple(0, 500f, 705f), Triple(1, 900f, 705f)))
                page.dispatchTouchEvent(event(MotionEvent.ACTION_POINTER_UP or second, Triple(0, 500f, 705f), Triple(1, 900f, 705f)))
                page.dispatchTouchEvent(event(MotionEvent.ACTION_MOVE, Triple(0, 520f, 705f)))
                page.dispatchTouchEvent(event(MotionEvent.ACTION_UP, Triple(0, 520f, 705f)))
            } catch (t: Throwable) { failed = t }
        }
        val ok = failed == null && drags == 2 && releases == 1
        finish(if (ok) Activity.RESULT_OK else Activity.RESULT_CANCELED, Bundle().apply {
            putString("stream", "\n" + (if (ok) "TOUCH ON DEVICE OK" else "TOUCH ON DEVICE FAILED") + "  (drags $drags, releases $releases, ${failed ?: "no crash"})")
        })
    }
}
