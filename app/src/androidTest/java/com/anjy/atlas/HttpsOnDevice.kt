package com.anjy.atlas

import android.app.Activity
import android.app.Instrumentation
import android.os.Bundle
import com.anjy.atlas.rust.LinkRelay
import com.anjy.atlas.rust.StoreException
import com.anjy.atlas.rust.SyncApplied
import com.anjy.atlas.rust.SyncChange
import com.anjy.atlas.rust.SyncConfig
import com.anjy.atlas.rust.SyncGone
import com.anjy.atlas.rust.SyncHost
import com.anjy.atlas.rust.SyncSnapshot
import com.anjy.atlas.rust.syncRunOnce
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.net.URL

/**
 * Rust's HTTPS on Android, inside the real app's process and with the APK's own library (P2-R15). Run by
 * tools/https_on_device.sh; the test code is in a separate APK, never in the one the user gets. It never talks to the
 * live Supabase project: "good" is a harmless public page (example.com), "bad" a server the script starts with a
 * certificate nobody signed.
 *
 * It goes through the same calls the phone uses (the sync engine and the Device Link client), so it proves the whole
 * way: the phone's own certificate store read by Rust, name lookup, TLS, HTTP. [FilesOnDevice] is the APK's runner and
 * starts it with "-e set https".
 */
object HttpsOnDevice {
    private object NoRecords : SyncHost {
        override fun settle() {}
        override fun records() = SyncSnapshot(emptyList(), emptyList())
        override fun apply(changes: List<SyncChange>) = SyncApplied(emptyList(), emptyList())
        override fun gone() = emptyList<SyncGone>()
        override fun dropGone(keys: List<String>) {}
    }
    private val code = "ATLS-ABCD-EFGH-JKMN-PQRS-TV23"           // the tests' made-up code

    private fun sync(on: Instrumentation, base: String) = File(on.targetContext.cacheDir, "https-test.json").let { f ->
        f.delete()
        syncRunOnce(NoRecords, code, SyncConfig(base, "test", "test", f.path, "android", "test", "test", emptyList(), emptyList(), 0L)).also { f.delete() }
    }

    /**
     * The brain's own way out (P3-R19), through the same call the chat makes and with a made-up key. The public page has no
     * AI behind it, so any refusal with an HTTP number proves the connection. Where Rust refuses the certificate, Kotlin is
     * asked once, at once, and it counts only when Kotlin gets through.
     */
    private fun brain(good: String, bad: String, check: (String, Boolean, String) -> Unit) {
        var kotlin = 0; val key = "made-up-key-q7Zt4mXvB2nRk9LsWd3F"
        fun call(base: String, old: () -> Gemini.Turn): String = try {
            RustBrain.callTurn("openai", "https-test", "The test", key, "m", base, "s", listOf(JSONObject().put("role", "user").put("content", "hi")), JSONArray(), idleTimeoutMs = 20_000) { kotlin++; old() }.text
        } catch (f: Gemini.Failure) { "HTTP ${f.code}${if (f.offline) " offline" else ""}: ${f.message}" }
        val was = RustBrain.allowed; RustBrain.allowed = true; RustBrain.resetCounters()
        try {
            val g = call(good) { throw AssertionError("not for Kotlin") }
            check("the brain reaches a public HTTPS server", Regex("^HTTP [45]\\d\\d: ").containsMatchIn(g) && kotlin == 0 && RustBrain.rustEntries.get() == 1, g.take(120))
            val b = call(bad) { Providers.post("$bad/chat/completions", mapOf("Authorization" to "Bearer $key"), JSONObject(), "The test", useKotlin = true); throw AssertionError("it connected") }
            check("with a bad certificate Kotlin is asked once, and refuses too: nothing to count", kotlin == 1 && "offline" in b && RustBrain.fallbacks.get() == 0, "$kotlin: ${b.take(120)}")
            val k = call(bad) { Gemini.Turn(JSONObject(), "from Kotlin", emptyList(), "stop") }
            check("when Kotlin gets through, that is the answer and it's counted", k == "from Kotlin" && kotlin == 2 && RustBrain.fallbacks.get() == 1, "$kotlin, ${RustBrain.fallbacks.get()} counted")
        } finally { RustBrain.allowed = was; RustBrain.resetCounters() }
    }

    fun run(on: Instrumentation, args: Bundle) {
        val out = StringBuilder(); var ok = true
        fun check(what: String, good: Boolean, saw: String) { ok = ok && good; out.append(if (good) "ok   " else "FAIL ").append(what).append("  (").append(saw).append(")\n") }
        try {
            val good = args.getString("good")!!; val bad = args.getString("bad")!!
            // the public server has no such page: any HTTP answer at all proves the connection and its certificate
            sync(on, good).let { check("Rust reaches a public HTTPS server", !it.couldNotConnect && it.problem?.kind != "offline", "${it.problem?.kind}: ${it.text}") }
            sync(on, bad).let { check("Rust refuses a certificate nobody signed, before sending", it.couldNotConnect, "${it.problem?.kind}: ${it.text}") }
            val link = try { LinkRelay(bad, "test", code, "test").beat("""{"name":"test"}"""); "it connected" } catch (e: StoreException) { e.javaClass.simpleName }
            check("so does Device Link", link == "CantConnect", link)
            val kt = try { URL(bad).openConnection().getInputStream().close(); "it connected" } catch (e: Exception) { e.javaClass.simpleName }
            check("the Kotlin fallback refuses it too", kt.contains("SSL"), kt)
            brain(good, bad, ::check)
        } catch (t: Throwable) { ok = false; out.append("FAIL ").append(t).append('\n') }
        on.finish(if (ok) Activity.RESULT_OK else Activity.RESULT_CANCELED, Bundle().apply { putString("stream", "\n$out" + if (ok) "HTTPS ON DEVICE OK" else "HTTPS ON DEVICE FAILED") })
    }
}
