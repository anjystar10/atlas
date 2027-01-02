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
 *  - press: the page, pressed with real touches up to Android's own PIN screen (the script types the PIN), then Cancel in the
 *    countdown: nothing may go. It tells the script where the buttons are; the erase itself is pressed from outside,
 *    because Android stops an app whose test ends, and Atlas has to be seen opening again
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
        // linked with a made-up code on purpose, so Atlas does ask the sync cloud: refused here, and the emulator has no network either (erase-device.sh)
        NoInternet.hold(java.net.URI(Sync.URL_BASE).host)
        val why = try { when (args.getString("step")) {
            "fill" -> fill(ctx)
            "press" -> press(ctx, args.getString("theme") ?: "dark")
            "cut" -> { val at = EraseRules.Step.valueOf(args.getString("at")!!); EraseRules.mark(ctx.dataDir, false)
                // the same call the next start makes, stopped as a dead battery would
                EraseRules.voiceFiles = Erase.voiceFiles(ctx); EraseRules.finish(ctx.dataDir, emptyList(), { }, { if (it == at) { say("CUT $it"); android.os.Process.killProcess(android.os.Process.myPid()); SystemClock.sleep(5000) } }); "it was not cut" }
            "look" -> { val pictures = Erase.saved(ctx).size; val keys = java.security.KeyStore.getInstance("AndroidKeyStore").apply { load(null) }.aliases().toList()
                val alarms = Erase.alarms(ctx).filter { (c, i) -> android.app.PendingIntent.getBroadcast(ctx, c, i, android.app.PendingIntent.FLAG_NO_CREATE or android.app.PendingIntent.FLAG_IMMUTABLE) != null }
                val jobs = ctx.getSystemService(android.app.job.JobScheduler::class.java).allPendingJobs
                val part = LocalVoice.list(ctx).voices.first { it.id == "kokoro-bm_george" }.files.first(); val kept = listOf(HotwordFiles.ready(ctx), ModelManager.modelName(ctx) == "Offline model", LocalVoice.store(ctx).has(part), File(ctx.filesDir, "models/atlas-model.gguf").readText() == "plain")
                if (kept.any { !it }) "what it needs is gone: wake word, model, voice, file: $kept" else if (keys.isEmpty() && !Sync.linked(ctx) && !File(ctx.filesDir, "sync-gone.json").exists() && !File(ctx.filesDir, "sync-state.json").exists() && pictures == args.getString("pictures")!!.toInt() && jobs.isEmpty() && Store.read(ctx) { it.tasks.size + it.memories.size } == 0 && ctx.getSystemService(android.app.AlarmManager::class.java).nextAlarmClock?.showIntent?.creatorPackage != ctx.packageName) null else "keys $keys, alarms ${alarms.size}, jobs ${jobs.size}, linked ${Sync.linked(ctx)}, saved pictures $pictures" }
            else -> "no such step"
        } ?: NoInternet.failure() } catch (e: Throwable) { say(android.util.Log.getStackTraceString(e)); "$e" }
        say(if (why == null) "STEP OK" else "STEP FAILED $why"); finish(if (why == null) Activity.RESULT_OK else 1, Bundle().apply { putString("stream", if (why == null) "ERASE STEP OK\n" else "ERASE STEP FAILED: $why\n") })
    }

    private fun fill(ctx: android.content.Context): String? {
        val now = System.currentTimeMillis()
        Store.edit(ctx) { s -> for (i in 1..14) com.anjy.atlas.core.Engine.create(s, "MADE-UP reminder $i", now, now + 3_600_000L * (i + 5), 30); for (i in 1..23) s.memories.add(com.anjy.atlas.core.Memory("m$i", "MADE-UP memory $i", now)) }
        val d = ctx.filesDir
        File(d, "chat.json").writeText(JSONArray().apply { for (i in 1..100) put(JSONObject().put("id", "c$i").put("user", i % 2 == 1).put("text", if (i == 1) "MADE-UP message 1, my key is AIzaSyMADE-UP-0001" else "MADE-UP message $i").put("source", if (i % 2 == 1) "You" else "Gemini").put("at", now + i)) }.toString())
        Secrets.put(ctx, "keys_gemini", JSONArray().put(JSONObject().put("key", "AIzaSyMADE-UP-0001")).put(JSONObject().put("key", "AIzaSyMADE-UP-0002")).toString())
        // linked, with a made-up code: only with no network at all, so nothing can reach the real sync cloud
        check(ctx.getSystemService(android.net.ConnectivityManager::class.java).activeNetwork == null) { "the emulator is online: not linking" }
        Secrets.put(ctx, "sync_code", Sync.newCode()); File(d, "sync-state.json").writeText("{\"sent\":{\"task:MADE-UP\":\"x\"}}"); File(d, "sync-gone.json").writeText("{\"task:MADE-UP\":1}")
        if (Erase.saved(ctx).isEmpty()) ctx.contentResolver.insert(android.provider.MediaStore.Images.Media.EXTERNAL_CONTENT_URI, android.content.ContentValues().apply { put(android.provider.MediaStore.MediaColumns.DISPLAY_NAME, "made-up.png"); put(android.provider.MediaStore.MediaColumns.MIME_TYPE, "image/png"); put(android.provider.MediaStore.MediaColumns.RELATIVE_PATH, "Pictures/Atlas") })!!
            .let { u -> ctx.contentResolver.openOutputStream(u)!!.use { o -> Bitmap.createBitmap(8, 8, Bitmap.Config.ARGB_8888).compress(Bitmap.CompressFormat.PNG, 90, o) } }
        Vault.save(ctx, Vault.Entry.from(JSONObject().put("id", "v1").put("name", "Shop").put("site", "shop.example").put("username", "ada").put("password", "MADE-UP-pass")))
        for (n in listOf("bot/job1/MADE-UP report.txt", "models/atlas-model.part", "attachments/MADE-UP.txt", "threads.json.tmp")) File(d, n).apply { parentFile!!.mkdirs(); writeText("MADE-UP".repeat(9000)) }
        // what he keeps: the offline model, the wake word's model and a voice of the real list, with something of his among them
        for (n in listOf("files/models/atlas-model.gguf", "files/vosk-${HotwordFiles.VERSION}/am/final.mdl", "files/vosk-${HotwordFiles.VERSION}/.complete")) File(ctx.dataDir, n).apply { parentFile!!.mkdirs(); writeText("plain") }
        val part = LocalVoice.list(ctx).voices.first { it.id == "kokoro-bm_george" }.files.first(); val at = File(ctx.noBackupFilesDir, "voices").apply { mkdirs() }; File(at, part.file).writeBytes(ByteArray(part.size.toInt()))
        for (f in listOf(File(at, "MADE-UP.bin"), File(at, part.file + ".part"), File(d, "vosk-${HotwordFiles.VERSION}/his.wav"), File(d, "models/tuned.gguf"))) f.writeText("MADE-UP")
        ctx.getSharedPreferences("model", 0).edit().putString("name", "MADE-UP-model.gguf").commit()
        File(ctx.cacheDir, "updates").mkdirs(); File(ctx.cacheDir, "updates/old.apk").writeText("MADE-UP"); File(ctx.dataDir, "app_webview").mkdirs(); File(ctx.dataDir, "app_webview/Cookies").writeText("MADE-UP")
        ctx.getExternalFilesDir(null)?.let { File(it, "MADE-UP.txt").writeText("MADE-UP") }
        Reminders.tickAndSchedule(ctx); SystemClock.sleep(2500)
        val keys = java.security.KeyStore.getInstance("AndroidKeyStore").apply { load(null) }.aliases().toList()
        return if (keys.size < 2) "the stores made no keys: $keys" else if (Vault.all(ctx).size != 1) "the vault is empty" else if (!Sync.linked(ctx)) "not linked" else if (Erase.saved(ctx).size != 1) "no saved picture" else null
    }

    /** The touches made in here stand for his finger; that only his finger counts is HandOnDevice's, and the script presses the real screen. */
    private fun press(ctx: android.content.Context, theme: String): String? { RealHand.standIn = { RealHand.By.HAND }; try { return pressed(ctx, theme) } finally { RealHand.standIn = null } }
    private fun pressed(ctx: android.content.Context, theme: String): String? {
        Store.putString(ctx, "theme2", theme)
        fun texts(a: Activity): List<TextView> { val l = mutableListOf<TextView>(); fun go(v: View) { if (v is TextView && v.isShown) l.add(v); if (v is ViewGroup) for (i in 0 until v.childCount) go(v.getChildAt(i)) }; go(a.window.decorView); return l }
        fun tap(x: Float, y: Float) { val t = SystemClock.uptimeMillis(); for (k in listOf(MotionEvent.ACTION_DOWN, MotionEvent.ACTION_UP)) { val e = MotionEvent.obtain(t, SystemClock.uptimeMillis(), k, x, y, 0); sendPointerSync(e); e.recycle() } }
        /** Scrolls the page to its end and says where [label] is then: the script presses there itself, with no test inside the app. */
        fun tell(a: Activity, name: String, label: (TextView) -> Boolean) { main { var v: View? = texts(a).last(label); while (v != null && v !is android.widget.ScrollView) v = v.parent as? View; (v as? android.widget.ScrollView)?.scrollTo(0, 1_000_000) }; SystemClock.sleep(600)
            val at = IntArray(2); val v = main { texts(a).last(label).also { it.getLocationOnScreen(at) } }; say("AT $name ${at[0] + minOf(v.width / 2, 300)} ${at[1] + v.height / 2}") }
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
        tell(home, "me") { it.text.toString() == "Erase Atlas…" }; picture(home, "0-me")
        // a bot that waits for him: no way on, and the page says why
        val job = BotJob("made-up", "Check my inbox", "", System.currentTimeMillis()).apply { state = BotRules.AWAITING_APPROVAL; approval = Approval("Send it", null, JSONObject(), null, askedAt = System.currentTimeMillis(), req = "r1") }
        main { Bots.jobs.add(job); Unit }
        if (!press(home, "Erase Atlas…")) return "no button in Me: ${main { texts(home).map { it.text.toString().take(20) } }}"
        val a = waitForMonitorWithTimeout(page, 10_000) ?: return "the button opened nothing"
        if (!until(a) { it.any { t -> t == "What stays" } }) return "no list: ${main { texts(a).map { it.text } }}"
        SystemClock.sleep(800)
        if (main { texts(a).any { it.text.toString() == "Continue" } || texts(a).none { it.text.startsWith("A bot is still at work") } }) return "a waiting bot doesn't stop it"
        main { (texts(a).first().parent.parent as View).scrollTo(0, 100_000) }; SystemClock.sleep(500); picture(a, "5-has-to-wait"); main { Bots.jobs.remove(job); Unit }
        if (!press(a, "Check Again") || !until(a) { it.any { t -> t == "Continue" } }) return "no way on once the bot is gone: ${main { texts(a).map { it.text } }}"
        // the copy, written and read back for real: his words are in it, no key or password is
        val copy = File(ctx.getExternalFilesDir(null), "copy.json"); kotlinx.coroutines.runBlocking { val (_, shut) = Erase.saveCopy(ctx, android.net.Uri.fromFile(copy), Erase.saved(ctx).map { it.first }.toSet()); check(shut.isEmpty()) { "couldn't open $shut" }
            // a place that is deleted with the box is refused: by its name, and by Atlas owning the file
            for ((u, before) in listOf(android.net.Uri.parse("content://com.android.externalstorage.documents/document/primary%3ADownload%2FAtlas%2Fx.json") to Erase.saved(ctx).map { it.first }.toSet(), android.net.Uri.fromFile(File(copy.path + "2")) to emptySet())) check(runCatching { Erase.saveCopy(ctx, u, before) }.exceptionOrNull() is Erase.BadPlace) { "a copy in $u" }
            // while Atlas's own hand is on the screen, it waits
            OwnScreen.hold { kotlinx.coroutines.runBlocking { check(Erase.waits(ctx).any { it.startsWith("Atlas is using the screen") }) { "its own touch doesn't stop it" } } } }
        // linked by a made-up code, and no other device ever synced: the page promises nothing, and shows the code
        if (main { texts(a).none { it.text.startsWith("No other device has synced") } || texts(a).none { it.text.startsWith("This phone has never finished a sync") } || texts(a).any { it.text.contains("keeps everything") } }) return "it promises too much: ${main { texts(a).map { it.text } }}"
        if (!press(a, "Show the Code") || main { texts(a).none { it.text.toString() == Sync.code(ctx) } }) return "no code"
        main { val v = a.findViewById<ViewGroup>(android.R.id.content); (texts(a).first { it.text.toString() == "Your link code" }).requestRectangleOnScreen(android.graphics.Rect(0, -200, 10, 300), true); v.invalidate() }; SystemClock.sleep(600); picture(a, "7-link-code")
        copy.readText().let { t -> if (!t.contains("MADE-UP message 100") || !t.contains("MADE-UP memory 23") || t.contains("AIzaSyMADE-UP-0001") || t.contains("MADE-UP-pass") || t.contains(Sync.code(ctx)!!)) return "the copy is wrong" }; copy.delete()
        main { (texts(a).first().parent.parent as View).scrollTo(0, 0) }; SystemClock.sleep(500); picture(a, "1-what-goes")
        main { (texts(a).first().parent.parent as View).scrollTo(0, 100_000) }; SystemClock.sleep(700); picture(a, "2-what-stays")
        // what is really saved now: his 100, and any note Atlas itself wrote at a first start
        val really = JSONArray(File(ctx.filesDir, "chat.json").readText()).length()
        if (really < 100 || main { texts(a).none { it.text.toString() == "$really messages" } }) return "the numbers aren't real: ${main { texts(a).map { it.text } }}"
        tell(a, "tick") { it is android.widget.CheckBox }; tell(a, "continue") { it.text.toString() == "Continue" }
        if (!press(a, "Continue")) return "it has to wait: ${main { texts(a).map { it.text } }}"
        if (!until(a) { it.any { t -> t == "Type ERASE ATLAS" } }) return "no second page"
        val word = main { texts(a).first { it is android.widget.EditText } }
        main { word.text = "ERASE ATLA" }; if (main { texts(a).last { it.text.toString() == "Erase Atlas" }.isEnabled }) return "it can be pressed too early"
        main { word.text = "ERASE ATLAS" }; SystemClock.sleep(300); picture(a, "3-the-word"); tell(a, "red") { it.text.toString() == "Erase Atlas" }
        if (!press(a, "Erase Atlas")) return "no red button"
        say("ASKED FOR THE PIN")   // the script types it on Android's own screen now
        if (!until(a, 60_000) { it.any { t -> t == "Erasing in" } }) return "no countdown: ${main { texts(a).map { it.text } }}"
        SystemClock.sleep(2500); picture(a, "4-countdown"); say("COUNTING")
        press(a, "Cancel"); SystemClock.sleep(12_000)
        return if (EraseRules.underWay(ctx.dataDir) || !File(ctx.filesDir, "chat.json").exists() || Vault.all(ctx).size != 1) "Cancel didn't stop it" else null
    }
}
