package com.anjy.atlas

import android.app.Activity
import android.app.Instrumentation
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.Canvas
import android.os.Bundle
import android.os.SystemClock
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.widget.TextView
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/**
 * Erase Atlas on a real Android, on an emulator with made-up data only (tools/erase-device.sh runs it and looks at what is
 * left from outside). Each run does one step, because an erase ends the app this runs in:
 *  - fill: made-up data in every store, sealed ones too, an alarm and a job; then it is read back
 *  - press: the page, pressed with real touches up to Android's own PIN screen (the script types the PIN); with
 *    "cancel" it presses Cancel in the countdown and checks that nothing went, else it lets it run out
 *  - look: after an erase, whether a key, an alarm, a job or a reminder is left
 *  - cut: a confirmed erase that is cut off right after the step named in "at"
 */
class EraseOnDevice : Instrumentation() {
    private lateinit var args: Bundle
    override fun onCreate(arguments: Bundle) { super.onCreate(arguments); args = arguments; start() }
    private fun say(s: String) { android.util.Log.i("EraseOnDevice", s) }
    private fun <T> main(f: () -> T): T { var r: Result<T>? = null; runOnMainSync { r = runCatching(f) }; return r!!.getOrThrow() }

    override fun onStart() {
        val ctx = targetContext
        // the emulator's Atlas only: never one with someone's data in it
        check(android.os.Build.HARDWARE.contains("ranchu") || android.os.Build.FINGERPRINT.contains("generic") || android.os.Build.PRODUCT.contains("sdk")) { "only on an emulator" }
        val why = try { when (args.getString("step")) {
            "fill" -> fill(ctx)
            "press" -> press(ctx, args.getString("theme") ?: "dark", args.getString("cancel") == "1")
            "cut" -> { val at = EraseRules.Step.valueOf(args.getString("at")!!); EraseRules.mark(ctx.dataDir, false)
                // the same call the next start makes, stopped as a dead battery would
                EraseRules.finish(ctx.dataDir, emptyList(), { }, { if (it == at) { say("CUT $it"); android.os.Process.killProcess(android.os.Process.myPid()); SystemClock.sleep(5000) } }); "it was not cut" }
            "look" -> { val keys = java.security.KeyStore.getInstance("AndroidKeyStore").apply { load(null) }.aliases().toList()
                val alarms = Erase.alarms(ctx).filter { (c, i) -> android.app.PendingIntent.getBroadcast(ctx, c, i, android.app.PendingIntent.FLAG_NO_CREATE or android.app.PendingIntent.FLAG_IMMUTABLE) != null }
                val jobs = ctx.getSystemService(android.app.job.JobScheduler::class.java).allPendingJobs
                if (keys.isEmpty() && jobs.isEmpty() && Store.read(ctx) { it.tasks.size + it.memories.size } == 0 && ctx.getSystemService(android.app.AlarmManager::class.java).nextAlarmClock?.showIntent?.creatorPackage != ctx.packageName) null else "keys $keys, alarms ${alarms.size}, jobs ${jobs.size}" }
            else -> "no such step"
        } } catch (e: Throwable) { say(android.util.Log.getStackTraceString(e)); "$e" }
        say(if (why == null) "STEP OK" else "STEP FAILED $why"); finish(if (why == null) Activity.RESULT_OK else 1, Bundle().apply { putString("stream", if (why == null) "ERASE STEP OK\n" else "ERASE STEP FAILED: $why\n") })
    }

    private fun fill(ctx: android.content.Context): String? {
        val now = System.currentTimeMillis()
        Store.edit(ctx) { s -> for (i in 1..14) com.anjy.atlas.core.Engine.create(s, "MADE-UP reminder $i", now, now + 3_600_000L * (i + 5), 30); for (i in 1..23) s.memories.add(com.anjy.atlas.core.Memory("m$i", "MADE-UP memory $i", now)) }
        val d = ctx.filesDir
        File(d, "chat.json").writeText(JSONArray().apply { for (i in 1..187) put(JSONObject().put("id", "c$i").put("user", i % 2 == 1).put("text", "MADE-UP message $i").put("source", if (i % 2 == 1) "You" else "Gemini").put("at", now + i)) }.toString())
        Secrets.put(ctx, "keys_gemini", JSONArray().put(JSONObject().put("key", "AIzaSyMADE-UP-0001")).put(JSONObject().put("key", "AIzaSyMADE-UP-0002")).toString())
        Vault.save(ctx, Vault.Entry.from(JSONObject().put("id", "v1").put("name", "Shop").put("site", "shop.example").put("username", "ada").put("password", "MADE-UP-pass")))
        for (n in listOf("bot/job1/MADE-UP report.txt", "models/atlas-model.part", "attachments/MADE-UP.txt", "threads.json.tmp")) File(d, n).apply { parentFile!!.mkdirs(); writeText("MADE-UP".repeat(9000)) }
        File(ctx.cacheDir, "updates").mkdirs(); File(ctx.cacheDir, "updates/old.apk").writeText("MADE-UP"); File(ctx.dataDir, "app_webview").mkdirs(); File(ctx.dataDir, "app_webview/Cookies").writeText("MADE-UP")
        ctx.getExternalFilesDir(null)?.let { File(it, "MADE-UP.txt").writeText("MADE-UP") }
        Reminders.tickAndSchedule(ctx); SystemClock.sleep(2500)
        val keys = java.security.KeyStore.getInstance("AndroidKeyStore").apply { load(null) }.aliases().toList()
        return if (keys.size < 2) "the stores made no keys: $keys" else if (Vault.all(ctx).size != 1) "the vault is empty" else null
    }

    private fun press(ctx: android.content.Context, theme: String, cancel: Boolean): String? {
        Store.putString(ctx, "theme2", theme)
        fun texts(a: Activity): List<TextView> { val l = mutableListOf<TextView>(); fun go(v: View) { if (v is TextView && v.isShown) l.add(v); if (v is ViewGroup) for (i in 0 until v.childCount) go(v.getChildAt(i)) }; go(a.window.decorView); return l }
        fun tap(x: Float, y: Float) { val t = SystemClock.uptimeMillis(); for (k in listOf(MotionEvent.ACTION_DOWN, MotionEvent.ACTION_UP)) { val e = MotionEvent.obtain(t, SystemClock.uptimeMillis(), k, x, y, 0); sendPointerSync(e); e.recycle() } }
        fun press(a: Activity, label: String): Boolean {
            val v = main { texts(a).lastOrNull { it.text.toString() == label }?.also { it.requestRectangleOnScreen(android.graphics.Rect(0, -it.height, it.width, it.height * 2), true) } } ?: return false
            SystemClock.sleep(1300); val at = IntArray(2); main { v.getLocationOnScreen(at) }; tap(at[0] + v.width / 2f, at[1] + v.height / 2f); SystemClock.sleep(500); return true
        }
        fun until(a: Activity, ms: Long = 15_000, what: (List<String>) -> Boolean): Boolean { val end = SystemClock.uptimeMillis() + ms; while (SystemClock.uptimeMillis() < end) { if (main { what(texts(a).map { it.text.toString() }) }) return true; SystemClock.sleep(100) }; return false }
        fun picture(a: Activity, n: String) = main { val v = a.window.decorView; val b = Bitmap.createBitmap(v.width, v.height, Bitmap.Config.ARGB_8888); v.draw(Canvas(b)); File(ctx.getExternalFilesDir(null), "shot-$theme-$n.png").outputStream().use { b.compress(Bitmap.CompressFormat.PNG, 90, it) } }

        val waiting = addMonitor(EraseActivity::class.java.name, null, false)
        // not from the button: it closes at once
        ctx.startActivity(Intent(ctx, EraseActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)); val stray = waitForMonitorWithTimeout(waiting, 8000); SystemClock.sleep(1500)
        if (stray != null && !stray.isFinishing && !stray.isDestroyed) return "it opened without the button"
        removeMonitor(waiting); val page = addMonitor(EraseActivity::class.java.name, null, false)
        val home = startActivitySync(Intent(ctx, MainActivity::class.java).putExtra("tab", "me").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)); SystemClock.sleep(5000)
        if (!press(home, "Erase Atlas…")) return "no button in Me: ${main { texts(home).map { it.text.toString().take(20) } }}"
        val a = waitForMonitorWithTimeout(page, 10_000) ?: return "the button opened nothing"
        if (!until(a) { it.any { t -> t == "What stays" } }) return "no list: ${main { texts(a).map { it.text } }}"
        SystemClock.sleep(800); picture(a, "1-what-goes")
        main { (texts(a).first().parent.parent as View).scrollTo(0, 100_000) }; SystemClock.sleep(700); picture(a, "2-what-stays")
        if (main { texts(a).none { it.text.contains("187 messages") } }) return "the numbers aren't real: ${main { texts(a).map { it.text } }}"
        if (!press(a, "Continue")) return "it has to wait: ${main { texts(a).map { it.text } }}"
        if (!until(a) { it.any { t -> t == "Type ERASE ATLAS" } }) return "no second page"
        val word = main { texts(a).first { it is android.widget.EditText } }
        main { word.text = "ERASE ATLA" }; if (main { texts(a).last { it.text.toString() == "Erase Atlas" }.isEnabled }) return "it can be pressed too early"
        main { word.text = "ERASE ATLAS" }; SystemClock.sleep(300); picture(a, "3-the-word")
        if (!press(a, "Erase Atlas")) return "no red button"
        say("ASKED FOR THE PIN")   // the script types it on Android's own screen now
        if (!until(a, 60_000) { it.any { t -> t == "Erasing in" } }) return "no countdown: ${main { texts(a).map { it.text } }}"
        SystemClock.sleep(2500); picture(a, "4-countdown"); say("COUNTING")
        if (!cancel) { SystemClock.sleep(30_000); return "it is still here" }
        press(a, "Cancel"); SystemClock.sleep(12_000)
        return if (EraseRules.underWay(ctx.dataDir) || !File(ctx.filesDir, "chat.json").exists() || Vault.all(ctx).size != 1) "Cancel didn't stop it" else null
    }
}
