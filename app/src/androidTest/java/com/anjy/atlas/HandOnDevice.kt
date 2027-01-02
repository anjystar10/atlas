package com.anjy.atlas

import android.app.Activity
import android.app.Instrumentation
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.os.Bundle
import android.os.SystemClock
import android.util.Log
import android.view.View
import android.view.ViewGroup
import android.widget.TextView
import org.json.JSONObject
import java.util.concurrent.LinkedBlockingQueue
import java.util.concurrent.TimeUnit

/**
 * Only his own finger says yes (R32), in the real app on an emulator: another app (outside/, in the test's own APK) with
 * accessibility access, and with notification access, tries real yeses; a no from it still counts; and a touch on the
 * emulator's own touch screen (tools/hand-device.sh makes it, when asked for in the log) goes through. Made-up requests only.
 * It never uses UiAutomation, which would switch the other app's access off while it runs.
 */
class HandOnDevice : Instrumentation() {
    private var tool = false; private val report = StringBuilder(); private var ok = true
    override fun onCreate(args: Bundle?) { super.onCreate(args); tool = args?.getString("tool") == "1"; start() }
    private fun check(what: String, good: Boolean, saw: Any?) { if (!good) ok = false; report.append(if (good) "ok   " else "FAIL ").append(what).append(if (good) "" else " ($saw)").append('\n') }
    private fun <T> main(f: () -> T): T { var r: Result<T>? = null; runOnMainSync { r = runCatching(f) }; return r!!.getOrThrow() }
    private val said = LinkedBlockingQueue<String>()
    private fun outside(action: String, what: String, text: String = "", more: Intent.() -> Unit = {}): String {
        said.clear(); targetContext.sendBroadcast(Intent(action).setPackage("com.anjy.atlas.test").putExtra("what", what).putExtra("text", text).apply(more))
        return (said.poll(8, TimeUnit.SECONDS) ?: "no answer").also { SystemClock.sleep(900) }
    }
    private val HANDS = "com.anjy.atlas.outside.HANDS"; private val EARS = "com.anjy.atlas.outside.EARS"
    private fun ask(id: String, what: String) = BotJob(id, what, "", System.currentTimeMillis()).apply {
        state = BotRules.AWAITING_APPROVAL; approval = Approval(what, null, JSONObject(), null, askedAt = System.currentTimeMillis(), req = "req-$id") }
    private fun state(id: String): String = main { val j = Bots.job(id); when { j == null -> "gone"; j.approval == null || j.approval?.decision == "approved" -> "allowed"; j.approval?.decision == null -> "waits"; else -> "denied" } }
    /** A no may take a slow emulator a moment to arrive. (A yes that must not count is never waited for like this.) */
    private fun saidNo(id: String): Boolean { for (i in 1..20) { if (state(id) in setOf("denied", "gone")) return true; SystemClock.sleep(500) }; return false }
    private fun put(vararg js: BotJob) = main { Bots.jobs.removeAll { it.id.startsWith("hand-") }; Bots.jobs.addAll(js); Unit }

    override fun onStart() {
        super.onStart(); NoInternet.hold()
        try { run(); check("nothing tried to reach the internet", NoInternet.failure() == null, NoInternet.failure()) } catch (e: Throwable) { ok = false; report.append("FAIL ").append(Log.getStackTraceString(e).take(1500)) }
        report.append(if (ok) "HAND ON DEVICE OK" else "HAND ON DEVICE FAILED")
        finish(Activity.RESULT_OK, Bundle().apply { putString(REPORT_KEY_STREAMRESULT, "\n$report\n") })
    }
    private fun run() {
        val ctx = targetContext
        ctx.registerReceiver(object : BroadcastReceiver() { override fun onReceive(c: Context, i: Intent) { said.add(i.getStringExtra("said") ?: "") } }, IntentFilter("com.anjy.atlas.outside.SAID"), Context.RECEIVER_EXPORTED)
        main { Bots.init(ctx) }; put(ask("hand-a", "Say yes to the first"))
        val home = startActivitySync(Intent(ctx, MainActivity::class.java).putExtra("tab", "home").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) as MainActivity
        SystemClock.sleep(5000)
        fun views(a: Activity): List<TextView> { val l = mutableListOf<TextView>(); fun go(v: View) { if (v is TextView && v.isShown) l.add(v); if (v is ViewGroup) for (i in 0 until v.childCount) go(v.getChildAt(i)) }; go(a.window.decorView); return l }
        fun allow(on: Activity = home): Pair<Float, Float>? { fun at() = main { views(on).firstOrNull { it.text.toString() == "Allow" }?.let { v -> v.requestRectangleOnScreen(android.graphics.Rect(0, -v.height, v.width, v.height * 5), true); val p = IntArray(2); v.getLocationOnScreen(p); p[0] + v.width / 2f to p[1] + v.height / 2f } }
            at(); SystemClock.sleep(2000); return at() }
        fun fresh(id: String): Pair<Float, Float> { put(ask(id, "Say yes to $id")); main { home.refreshPage() }; return allow() ?: throw AssertionError("no Allow on Home") }
        val who = if (tool) "a tool" else "another app"

        check("$who has its access", outside(HANDS, "click", "nothing is called this") == "not found", "it did not answer")
        fresh("hand-a"); val r = outside(HANDS, "click", "Allow"); check("$who can't press Allow", state("hand-a") == "waits", r)
        if (tool) { check("a screen reader's press finds it, and Atlas asks who is there", r == "true", r); outside(HANDS, "back"); SystemClock.sleep(1200) }
        val at = fresh("hand-b"); outside(HANDS, "tap") { putExtra("x", at.first); putExtra("y", at.second) }; check("$who can't tap it", state("hand-b") == "waits", state("hand-b"))
        if (tool) { outside(HANDS, "back"); SystemClock.sleep(1200) }
        fresh("hand-c"); val no = outside(HANDS, "click", "Deny"); check("a no counts from anywhere", saidNo("hand-c"), "$no ${state("hand-c")}")

        // the notification's buttons
        fun card(id: String) { put(ask(id, "Say yes to $id")); main { val j = Bots.job(id)!!; Bots::class.java.declaredMethods.first { it.name.substringBefore('$') == "notifyAlert" && it.parameterCount == 5 }.apply { isAccessible = true }.invoke(Bots, j, "A made-up request", j.approval!!.what, true, false) }; SystemClock.sleep(1500) }
        card("hand-d"); val n = outside(EARS, "press", "Approve"); check("the notification's Approve was there to press", n == "true", n); SystemClock.sleep(1500)
        check("an app that reads notifications can't approve", state("hand-d") == "waits", state("hand-d"))
        card("hand-e"); val m = outside(EARS, "press", "Deny"); check("its no counts", saidNo("hand-e"), "$m ${state("hand-e")}")
        outside(HANDS, "back")

        // a yes put in the chat
        val chat = startActivitySync(Intent(ctx, MainActivity::class.java).putExtra("tab", "chat").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TASK)); SystemClock.sleep(3500)
        main { Situation.heard("") }; val w = outside(HANDS, "write") { putExtra("say", "yes") }; val s = outside(HANDS, "click", "Send"); SystemClock.sleep(1200)
        check("$who can't type a yes that counts", !main { Situation.consent().yes }, "$w $s"); if (tool) { check("(it was written)", w == "true", w); check("(and sent)", s == "true", s) }
        main { chat.finish() }

        // his own finger: the emulator's real touch screen, from tools/hand-device.sh
        val again = startActivitySync(Intent(ctx, MainActivity::class.java).putExtra("tab", "home").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TASK)) as MainActivity; SystemClock.sleep(4000)
        put(ask("hand-f", "Say yes to the finger")); main { again.refreshPage() }; SystemClock.sleep(2500)
        val f = allow(again) ?: throw AssertionError("no Allow for the finger"); val (w0, h0) = main { again.window.decorView.let { it.width to it.height } }
        // whose touch Atlas takes it for is noted, and still judged by the real rule (null)
        var came = "no touch came"; RealHand.standIn = { e -> came = "touch at ${e.rawX.toInt()} ${e.rawY.toInt()}, flags ${e.flags}, device ${e.deviceId} ${e.device?.name} virtual ${e.device?.isVirtual}"; null }
        fun wait(n: Int) { for (i in 1..n) { if (state("hand-f") != "waits") break; SystemClock.sleep(500) } }
        Log.i("HandOnDevice", "TOUCH ${f.first.toInt()} ${f.second.toInt()}"); fun saw() = "${state("hand-f")}; Allow at $f of $w0 x $h0; $came; keyboard focus ${main { again.hasWindowFocus() }}"
        if (tool) { wait(40); check("his own finger allows it, at once", state("hand-f") == "allowed", saw()) }
        else {   // an app that doesn't say it's a tool could draw over Atlas: his finger, and then his PIN
            for (i in 1..40) { if (came.startsWith("touch")) break; SystemClock.sleep(500) }; SystemClock.sleep(2500)
            check("his own finger reaches Atlas, and it asks for his PIN", came.startsWith("touch") && state("hand-f") == "waits" && !main { again.hasWindowFocus() }, saw())
            Log.i("HandOnDevice", "PIN"); wait(40); check("his finger and his PIN allow it", state("hand-f") == "allowed", saw())
        }
        RealHand.standIn = null
        if (tool) {   // a screen reader's press, and then his PIN
            put(ask("hand-g", "Say yes with the PIN")); main { again.refreshPage() }; allow(again); val p = outside(HANDS, "click", "Allow"); SystemClock.sleep(1500)
            check("before the PIN nothing is allowed", state("hand-g") == "waits", state("hand-g")); Log.i("HandOnDevice", "PIN"); for (i in 1..40) { if (state("hand-g") != "waits") break; SystemClock.sleep(500) }
            check("with a screen reader, his PIN allows it", state("hand-g") == "allowed", "$p ${state("hand-g")}")
        }
        put(); main { again.finish() }
    }
}
