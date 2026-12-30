package com.anjy.atlas

import android.app.Instrumentation
import android.content.Intent
import android.os.SystemClock
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.widget.TextView
import java.io.File

/**
 * R22 on real Android: a recording kept with the real Keystore opens again, its sheet opens by itself, and a tap on
 * Delete counts only once the sheet has been there a moment. The recording is made-up silence; the microphone is never
 * opened and nothing is sent. A picture of the sheet is left in files/pdf-check, which the workflow collects.
 */
object HearingOnDevice {
    fun run(ins: Instrumentation, check: (String, Boolean, Any?) -> Unit) {
        val ctx = ins.targetContext
        fun <T> main(f: () -> T): T { var r: Result<T>? = null; ins.runOnMainSync { r = runCatching(f) }; return r!!.getOrThrow() }
        val rec = Recording(ByteArray(640 * 2100) { (it % 5).toByte() }, BooleanArray(2100) { true }, 42_000)
        rec.done[0] = Speech.Transcript("made up", "en", false, HearSure.Trust.SURE)
        check("a recording is kept", HearKept.keep(ctx, rec), "42 s")
        val k = HearKept.latest(ctx); if (k == null) { check("it is there", false, null); return }
        val back = HearKept.open(ctx, k.id)
        check("the Keystore opens it again, with what was written down", back != null && back.pcm.contentEquals(rec.pcm) && back.done[0]?.text == "made up", back?.seconds)
        val a = ins.startActivitySync(Intent(ctx, MainActivity::class.java).putExtra(HearKept.EXTRA, true).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) as MainActivity
        val v0 = 0f
        RealHand.standIn = { RealHand.By.HAND }   // these touches stand for his finger; that only his finger counts is HandOnDevice's
        try {
            fun delete(): Pair<Float, Float>? = main {
                var hit: TextView? = null
                fun go(v: View) { if (v is TextView && v.isShown && v.text.toString() == "Delete") hit = v; if (v is ViewGroup) for (i in 0 until v.childCount) go(v.getChildAt(i)) }
                go(a.window.decorView)
                hit?.takeIf { it.isLaidOut && it.width > 0 }?.let { v -> val at = IntArray(2); v.getLocationOnScreen(at); at[0] + v.width / 2f to at[1] + v.height / 2f }?.takeIf { it.first > v0 && it.second > v0 }
            }
            fun tap(at: Pair<Float, Float>) { val t = SystemClock.uptimeMillis(); for (x in listOf(MotionEvent.ACTION_DOWN, MotionEvent.ACTION_UP)) { val e = MotionEvent.obtain(t, SystemClock.uptimeMillis(), x, at.first, at.second, 0); ins.sendPointerSync(e); e.recycle() } }
            var at: Pair<Float, Float>? = null
            for (i in 1..200) { at = delete(); if (at != null) break; SystemClock.sleep(50) }
            check("its sheet opens by itself", at != null, at); if (at == null) return
            tap(at); SystemClock.sleep(600)
            check("a tap the moment it appears deletes nothing", HearKept.latest(ctx) != null, HearKept.latest(ctx)?.id)
            SystemClock.sleep(4000)
            ins.uiAutomation.takeScreenshot()?.let { b -> File(ctx.filesDir, "pdf-check").mkdirs(); File(ctx.filesDir, "pdf-check/kept-sheet.png").outputStream().use { b.compress(android.graphics.Bitmap.CompressFormat.PNG, 100, it) } }
            val then = delete(); check("the sheet is still there", then != null, then); if (then == null) return
            tap(then); SystemClock.sleep(800)
            check("a tap after a look deletes it", HearKept.latest(ctx) == null, HearKept.latest(ctx)?.id)
        } finally { RealHand.standIn = null; main { a.finish() } }
    }
}
