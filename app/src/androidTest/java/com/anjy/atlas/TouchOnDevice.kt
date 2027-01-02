package com.anjy.atlas

import android.app.Activity
import android.app.Instrumentation
import android.os.Bundle
import android.view.MotionEvent
import android.view.View

/**
 * Touches a real [SwipeScrollView] with two fingers, on Android itself (the crash is inside Android's ScrollView, so a
 * JVM test can't show it). The random-touch rig found it: the second finger scrolls, the first swipes sideways, then
 * the second lifts: "invalid pointerIndex -1". Run by tools/https_on_device.sh through
 * [FilesOnDevice] (the Android build keeps only one runner per test APK), with "-e set touch".
 */
object TouchOnDevice {

    private fun event(action: Int, vararg fingers: Triple<Int, Float, Float>): MotionEvent = MotionEvent.obtain(1000, 1000, action, fingers.size,
        Array(fingers.size) { i -> MotionEvent.PointerProperties().apply { id = fingers[i].first; toolType = MotionEvent.TOOL_TYPE_FINGER } },
        Array(fingers.size) { i -> MotionEvent.PointerCoords().apply { x = fingers[i].second; y = fingers[i].third; pressure = 1f; size = 1f } },
        0, 0, 1f, 1f, 0, 0, 0x1002, 0)

    fun run(on: Instrumentation) {
        var drags = 0; var releases = 0; var failed: Throwable? = null
        on.runOnMainSync {
            try {
                val page = SwipeScrollView(on.targetContext, object : SwipeScrollView.Listener {
                    override fun onDrag(dx: Float, y: Float) { drags++ }
                    override fun onRelease(dx: Float, velocityX: Float, x: Float, y: Float) { releases++ }
                })
                page.addView(View(on.targetContext).apply { minimumHeight = 5000 })
                page.measure(View.MeasureSpec.makeMeasureSpec(1000, View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(1500, View.MeasureSpec.EXACTLY))
                page.layout(0, 0, 1000, 1500)
                val second = 1 shl MotionEvent.ACTION_POINTER_INDEX_SHIFT
                page.dispatchTouchEvent(event(MotionEvent.ACTION_DOWN, Triple(0, 200f, 700f)))
                page.dispatchTouchEvent(event(MotionEvent.ACTION_POINTER_DOWN or second, Triple(0, 200f, 700f), Triple(1, 600f, 700f)))
                // the second finger moves down, so Android's ScrollView starts scrolling with it...
                page.dispatchTouchEvent(event(MotionEvent.ACTION_MOVE, Triple(0, 200f, 700f), Triple(1, 600f, 950f)))
                // ...then the first one goes sideways: a swipe, so the ScrollView is told its touch is over
                page.dispatchTouchEvent(event(MotionEvent.ACTION_MOVE, Triple(0, 500f, 705f), Triple(1, 600f, 950f)))
                page.dispatchTouchEvent(event(MotionEvent.ACTION_POINTER_UP or second, Triple(0, 500f, 705f), Triple(1, 600f, 950f)))
                page.dispatchTouchEvent(event(MotionEvent.ACTION_MOVE, Triple(0, 520f, 705f)))
                page.dispatchTouchEvent(event(MotionEvent.ACTION_UP, Triple(0, 520f, 705f)))
            } catch (t: Throwable) { failed = t }
        }
        val ok = failed == null && drags == 2 && releases == 1 && NoInternet.failure() == null
        on.finish(if (ok) Activity.RESULT_OK else Activity.RESULT_CANCELED, Bundle().apply {
            putString("stream", "\n" + (if (ok) "TOUCH ON DEVICE OK" else "TOUCH ON DEVICE FAILED") + "  (drags $drags, releases $releases, ${failed ?: "no crash"}, ${NoInternet.failure() ?: "nothing tried to reach the internet"})")
        })
    }
}
