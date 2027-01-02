package com.anjy.atlas

import android.app.Activity
import android.app.Instrumentation
import android.os.Bundle
import android.system.Os
import kotlinx.coroutines.runBlocking
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.util.zip.ZipFile

/**
 * R18-R4: every file a bot makes on the phone goes through OwnFiles.write, whose own tests run on a PC's Java. This runs the real
 * bot file tools on real Android, in the app's process and folders. The test code is in a separate APK, never in the one
 * the user gets (.github/workflows/files-on-device.yml).
 */
class FilesOnDevice : Instrumentation() {
    private var args = Bundle()
    override fun onCreate(arguments: Bundle) { super.onCreate(arguments); args = arguments; start() }

    override fun onStart() {
        // the test APK has this one runner: the other on-device checks start here too (tools/https_on_device.sh)
        if (args.getString("set") != "https") NoInternet.hold()   // before anything of Atlas's asks for something ("https": its own servers, on the machine the emulator runs on)
        when (args.getString("set")) { "https" -> { HttpsOnDevice.run(this, args); return }; "touch" -> { TouchOnDevice.run(this); return } }
        val out = StringBuilder(); var ok = true
        fun check(what: String, good: Boolean, saw: Any?) { ok = ok && good; out.append(if (good) "ok   " else "FAIL ").append(what).append("  (").append(saw.toString().take(200)).append(")\n") }
        val ctx = targetContext; val job = "device-test"; val dir = OwnFiles.jobDir(ctx.filesDir, job)
        fun tool(name: String, args: JSONObject) = runBlocking { BotFiles.run(ctx, job, "a test", name, args) }
        try {
            dir.deleteRecursively()
            tool("workspace_write", JSONObject().put("name", "notes.txt").put("text", "one\n")).let { check("a bot writes a text file", File(dir, "notes.txt").readText() == "one\n", it.text) }
            tool("workspace_write", JSONObject().put("name", "notes.txt").put("text", "two\n").put("append", true)).let { check("and adds to it", File(dir, "notes.txt").readText() == "one\ntwo\n", it.text) }
            tool("workspace_write", JSONObject().put("name", "notes.txt").put("text", "3")).let { check("and replaces it with something shorter", File(dir, "notes.txt").readText() == "3", it.text) }
            tool("workspace_read", JSONObject().put("name", "notes.txt")).let { check("and reads it back", it.text == "3", it.text) }
            val rows = JSONArray().put(JSONArray().put("Rent").put(500)).put(JSONArray().put("Food").put(200))
            tool("make_spreadsheet", JSONObject().put("title", "Budget").put("columns", JSONArray().put("What").put("Cost")).put("rows", rows)).let {
                val x = File(dir, "Budget.xlsx"); check("a spreadsheet that opens", x.isFile && ZipFile(x).use { z -> z.getEntry("xl/workbook.xml") != null }, it.text); check("with its CSV", File(dir, "Budget.csv").readText().contains("Rent"), dir.list()?.toList()) }
            tool("make_document", JSONObject().put("title", "Report").put("markdown", "# Hello\n\nA *test* document.")).let { check("a PDF", File(dir, "Report.pdf").inputStream().use { s -> String(s.readNBytes(4)) } == "%PDF", it.text) }
            tool("make_page", JSONObject().put("title", "Page").put("intro", "Hello")).let { check("a page", File(dir, "Page.html").length() > 100, it.text) }
            // and what it must refuse, on Android's own file system
            val secret = File(ctx.filesDir, "device-test-secret.txt").apply { writeText("mine") }
            Os.symlink(secret.path, File(dir, "link.txt").path)
            tool("workspace_write", JSONObject().put("name", "link.txt").put("text", "changed")).let { check("a link out of the folder is refused", secret.readText() == "mine" && it.text.startsWith("Error"), it.text) }
            tool("workspace_write", JSONObject().put("name", "../../device-test-secret.txt").put("text", "changed")).let { check("a path out of the folder changes nothing there", secret.readText() == "mine", it.text) }
            secret.delete()
            // the look's typeface: three weights that are really three, on this Android (the oldest supported is 13)
            val faces = listOf(R.font.onest_regular, R.font.onest_medium, R.font.onest_semibold).map { ctx.resources.getFont(it) }
            val ink = faces.map { f -> val b = android.graphics.Bitmap.createBitmap(600, 120, android.graphics.Bitmap.Config.ARGB_8888)
                android.graphics.Canvas(b).drawText("Three things", 10f, 90f, android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG).apply { typeface = f; textSize = 80f })
                val px = IntArray(600 * 120); b.getPixels(px, 0, 600, 0, 0, 600, 120); px.sumOf { (it ushr 24).toLong() } }
            check("Onest's weights are drawn as three", ink[0] > 0 && ink[1] > ink[0] * 1.03 && ink[2] > ink[1] * 1.03, "Android ${android.os.Build.VERSION.SDK_INT}, ink $ink, weights ${faces.map { it.weight }}")
            // a PDF whose words can be copied and searched, in every weight: tools/deep/pdf_words.py reads it back outside the phone
            val said = listOf("Six laptops compared", "The short answer", "The battery lasts", "Due at 21:30", "Better bottles, little letters", "Office files -> offline", "Pay 1,250.00 at 9:05", "x != y, a <= b, 3x4 (2/3)")
            val pdfs = File(ctx.filesDir, "pdf-check").apply { deleteRecursively(); mkdirs() }
            File(pdfs, "said.txt").writeText(said.joinToString("\n"))
            File(pdfs, "check.pdf").outputStream().use { o -> DocPdf.write(ctx, said[0], said.joinToString("\n\n") { "## $it\n\n$it\n\n- $it" } + "\n\n| ${said[1]} | ${said[3]} |\n|---|---|\n| ${said[2]} | ${said[4]} |", "Today", o) }
            check("a PDF to read back", File(pdfs, "check.pdf").length() > 1000, pdfs.list()?.toList())
            SelfOnDevice.run(this, ::check)   // Atlas changes its own settings
            NoticesOnDevice.run(this, ::check)
            TapsOnDevice.run(this, ::check)
            SpeakOnDevice.run(this, ::check)   // R35: a reply spoken while it is written, through the real loudspeaker
            LineOnDevice.run(this, ::check)   // R42: the line to the AI's service, and what goes with a question
            ConversationOnDevice.run(this, ::check)   // R35-R3: the real conversation and its voice, with a pretend Gemini on this phone
            ConversationOnDevice.throughRust(this, ::check)   // R38: all of it again, as with "New Engine for Thinking" on in Me
            check("an address on the internet is refused", try { java.net.URL("https://sync.invalid/").openConnection().getInputStream(); false } catch (_: java.io.IOException) { true }, null)
            check("nothing tried to reach the internet", NoInternet.failure() == null, NoInternet.failure())
            VoicesOnDevice.run(this, File(pdfs, "voices"), ::check)
            HearingOnDevice.run(this, ::check)   // R22: a kept recording, its sheet and its Delete
            // the fade over the tab bar in two passes is the picture it was as one shader made of two (which crashed the emulator)
            for (dark in listOf(true, false)) for ((h, full) in listOf(330 to 2400, 330 to 900, 60 to 700)) {
                var worst = -1
                runOnMainSync {
                    val bg = if (dark) 0xFF07071A.toInt() else 0xFFE4E3F6.toInt(); val pool = { w: Float, t: Float -> Backdrop.pool(w, t, bg, dark, 0xFF5B4BDB.toInt()) }
                    val root = android.widget.FrameLayout(ctx); val fade = GroundFade(ctx, pool); root.addView(fade)
                    root.layout(0, 0, 1080, full); fade.layout(0, full - h, 1080, full)
                    fun picture(draw: (android.graphics.Canvas) -> Unit) = android.graphics.Bitmap.createBitmap(1080, h, android.graphics.Bitmap.Config.ARGB_8888).also { draw(android.graphics.Canvas(it)) }
                    val now = picture { fade.draw(it) }
                    val ground = pool(1080f, full.toFloat()).apply { val m = android.graphics.Matrix(); getLocalMatrix(m); m.postTranslate(0f, -(full - h).toFloat()); setLocalMatrix(m) }
                    val gone = (1f - 72 * ctx.resources.displayMetrics.density / h).coerceIn(0.1f, 1f)
                    val mask = android.graphics.LinearGradient(0f, 0f, 0f, h.toFloat(), intArrayOf(0, 205 shl 24, 255 shl 24, 255 shl 24), floatArrayOf(0f, gone * 0.7f, gone, 1f), android.graphics.Shader.TileMode.CLAMP)
                    val old = picture { it.drawRect(0f, 0f, 1080f, h.toFloat(), android.graphics.Paint().apply { shader = android.graphics.ComposeShader(ground, mask, android.graphics.PorterDuff.Mode.DST_IN) }) }
                    fun over(b: android.graphics.Bitmap) = picture { it.drawColor(android.graphics.Color.GRAY); it.drawBitmap(b, 0f, 0f, null) }
                    val a = IntArray(1080 * h); val b = IntArray(1080 * h); over(now).getPixels(a, 0, 1080, 0, 0, 1080, h); over(old).getPixels(b, 0, 1080, 0, 0, 1080, h)
                    for (i in a.indices) for (k in listOf(0, 8, 16)) worst = maxOf(worst, kotlin.math.abs((a[i] shr k and 255) - (b[i] shr k and 255)))
                }
                check("the fade looks as it did (${if (dark) "dark" else "light"}, $h of $full)", worst in 0..3, "the biggest difference in any colour is $worst of 255")
            }
            check("the guard holds, in Java and in Rust", NoInternet.holds(), NoInternet.tried)
            check("nothing tried to reach the internet", NoInternet.failure() == null, NoInternet.failure())   // last: whatever any check above tried
        } catch (t: Throwable) { ok = false; out.append("FAIL ").append(t).append('\n').append(t.stackTraceToString().take(1500)) }
        dir.deleteRecursively()
        finish(if (ok) Activity.RESULT_OK else Activity.RESULT_CANCELED, Bundle().apply { putString("stream", "\n$out" + if (ok) "FILES ON DEVICE OK" else "FILES ON DEVICE FAILED") })
    }
}
