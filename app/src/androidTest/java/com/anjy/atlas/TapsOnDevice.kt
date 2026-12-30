package com.anjy.atlas

import android.app.Instrumentation
import android.content.Intent
import android.os.SystemClock
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.widget.TextView
import org.json.JSONObject

/**
 * R20-R1, for real: made-up requests on Home in the real app, and real touches through Android. Answering one request
 * moves the next one's Allow under the finger; a second quick tap there must not allow it. (No real bot, chat, account or
 * device is behind the requests, and the emulator has no AI key.)
 */
object TapsOnDevice {
    fun run(ins: Instrumentation, check: (String, Boolean, Any?) -> Unit) {
        val ctx = ins.targetContext
        for (p in listOf("POST_NOTIFICATIONS", "RECORD_AUDIO")) ins.uiAutomation.grantRuntimePermission(ctx.packageName, "android.permission.$p")
        fun <T> main(f: () -> T): T { var r: Result<T>? = null; ins.runOnMainSync { r = runCatching(f) }; return r!!.getOrThrow() }
        fun ask(id: String, what: String) = BotJob(id, what, "", System.currentTimeMillis()).apply {
            state = BotRules.AWAITING_APPROVAL; approval = Approval(what, null, JSONObject(), null, askedAt = System.currentTimeMillis(), req = "req-$id")
        }
        // (a job whose request was allowed is taken up again at once, and the request is gone from it)
        fun state(id: String): String = main { val j = Bots.job(id); when { j == null -> "gone"; j.approval == null || j.approval?.decision == "approved" -> "allowed"; j.approval?.decision == null -> "waits"; else -> "denied" } }
        fun put(vararg js: BotJob) = main { Bots.jobs.removeAll { it.id.startsWith("tap-") }; Bots.jobs.addAll(js); Unit }

        // R20-R8: a control whose rule knows its own screen is let go of with that screen
        class Screen { val key = android.widget.FrameLayout(ctx); var kind = "stop"; init { OwnScreen.always(key) { kind == "stop" } } }
        val screens = main { List(20) { java.lang.ref.WeakReference(Screen()) } }
        for (i in 1..10) { Runtime.getRuntime().gc(); System.runFinalization(); SystemClock.sleep(200); if (screens.all { it.get() == null }) break }
        check("closed screens leave memory", screens.count { it.get() != null } <= 1, "${screens.count { it.get() != null }} of 20 still there")

        RealHand.standIn = { RealHand.By.HAND }   // these touches stand for his finger; that only his finger counts is HandOnDevice's
        main { Bots.init(ctx) }
        put(ask("tap-a", "Say yes to the first"), ask("tap-b", "Say yes to the second"))
        val home = ins.startActivitySync(Intent(ctx, MainActivity::class.java).putExtra("tab", "home").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) as MainActivity
        try {
            fun texts(): List<TextView> { val l = mutableListOf<TextView>(); fun go(v: View) { if (v is TextView && v.isShown) l.add(v); if (v is ViewGroup) for (i in 0 until v.childCount) go(v.getChildAt(i)) }; go(home.window.decorView); return l }
            fun words(): List<String> = main { texts().map { it.text.toString() } }
            /** The middle of the first Allow on Home, the page brought up so that it can be seen. */
            fun allow(): Pair<Float, Float>? = main {
                texts().firstOrNull { it.text.toString() == "Allow" }?.let { v ->
                    v.requestRectangleOnScreen(android.graphics.Rect(0, -v.height, v.width, v.height * 5), true)
                    val at = IntArray(2); v.getLocationOnScreen(at); at[0] + v.width / 2f to at[1] + v.height / 2f
                }
            }
            fun settle(): Pair<Float, Float>? { allow(); SystemClock.sleep(2500); return allow() }
            fun tap(at: Pair<Float, Float>) {
                val t = SystemClock.uptimeMillis()
                for (a in listOf(MotionEvent.ACTION_DOWN, MotionEvent.ACTION_UP)) { val e = MotionEvent.obtain(t, SystemClock.uptimeMillis(), a, at.first, at.second, 0); ins.sendPointerSync(e); e.recycle() }
            }
            SystemClock.sleep(4000)
            val p = settle(); check("two requests wait on Home, with their Allow", p != null, words())
            if (p == null) return
            tap(p); SystemClock.sleep(120); tap(p); SystemClock.sleep(600)
            val a = state("tap-a"); val b = state("tap-b")
            check("two quick taps in one place allow only the first", a == "allowed" && b == "waits", "first $a, second $b")

            put(ask("tap-c", "Say yes to the third"), ask("tap-d", "Say yes to the fourth")); main { home.refreshPage() }
            val q = settle()!!
            // the one on top is answered on another device just as the finger comes down
            main { Bots.approve("tap-c", false); home.refreshPage() }; SystemClock.sleep(120); tap(q); SystemClock.sleep(600)
            check("a request that slides under the finger is not allowed", state("tap-d") == "waits", state("tap-d"))
            put(ask("tap-f", "Say yes to the sixth")); main { home.refreshPage() }
            tap(settle()!!); SystemClock.sleep(600)
            check("one tap on a request that has been there a while allows it", state("tap-f") == "allowed", state("tap-f"))

            // Allow for a long request opens it whole; its own Allow must not take the second tap either
            put(ask("tap-e", "Say yes to the fifth").apply { approval!!.detail = "All of it: " + "words ".repeat(20) }); main { home.refreshPage() }
            val r = settle()!!; tap(r); SystemClock.sleep(120); tap(r); SystemClock.sleep(900)
            check("two quick taps on a long one show it whole and allow nothing", state("tap-e") == "waits" && words().any { it == "Allow This?" }, "${state("tap-e")} ${words().takeLast(6)}")
        } finally { RealHand.standIn = null; put(); main { home.finish() } }
    }
}
