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
import java.io.File
import java.net.URL

/**
 * Rust's HTTPS on Android, inside the real app's process and with the APK's own library (P2-R15). Run by
 * tools/https_on_device.sh; the test code is in a separate APK, never in the one the user gets. It never talks to the
 * live Supabase project: "good" is a harmless public page (example.com), "bad" a server the script starts with a
 * certificate nobody signed.
 *
 * It goes through the same calls the phone uses (the sync engine and the Device Link client), so it proves the whole
 * way: the phone's own certificate store read by Rust, name lookup, TLS, HTTP.
 */
class HttpsOnDevice : Instrumentation() {
    private lateinit var args: Bundle
    override fun onCreate(arguments: Bundle) { super.onCreate(arguments); args = arguments; start() }

    private object NoRecords : SyncHost {
        override fun records() = SyncSnapshot(emptyList(), emptyList())
        override fun apply(changes: List<SyncChange>) = SyncApplied(emptyList(), emptyList())
        override fun gone() = emptyList<SyncGone>()
        override fun dropGone(keys: List<String>) {}
    }
    private val code = "ATLS-ABCD-EFGH-JKMN-PQRS-TV23"           // the tests' made-up code

    private fun sync(base: String) = File(targetContext.cacheDir, "https-test.json").let { f ->
        f.delete()
        syncRunOnce(NoRecords, code, SyncConfig(base, "test", "test", f.path, "android", "test", "test", emptyList(), emptyList(), 0L)).also { f.delete() }
    }

    override fun onStart() {
        if (args.getString("touch") != null) { TouchOnDevice.run(this); return }
        val out = StringBuilder(); var ok = true
        fun check(what: String, good: Boolean, saw: String) { ok = ok && good; out.append(if (good) "ok   " else "FAIL ").append(what).append("  (").append(saw).append(")\n") }
        try {
            val good = args.getString("good")!!; val bad = args.getString("bad")!!
            // the public server has no such page: any HTTP answer at all proves the connection and its certificate
            sync(good).let { check("Rust reaches a public HTTPS server", !it.couldNotConnect && it.problem?.kind != "offline", "${it.problem?.kind}: ${it.text}") }
            sync(bad).let { check("Rust refuses a certificate nobody signed, before sending", it.couldNotConnect, "${it.problem?.kind}: ${it.text}") }
            val link = try { LinkRelay(bad, "test", code, "test").beat("""{"name":"test"}"""); "it connected" } catch (e: StoreException) { e.javaClass.simpleName }
            check("so does Device Link", link == "CantConnect", link)
            val kt = try { URL(bad).openConnection().getInputStream().close(); "it connected" } catch (e: Exception) { e.javaClass.simpleName }
            check("the Kotlin fallback refuses it too", kt.contains("SSL"), kt)
        } catch (t: Throwable) { ok = false; out.append("FAIL ").append(t).append('\n') }
        finish(if (ok) Activity.RESULT_OK else Activity.RESULT_CANCELED, Bundle().apply { putString("stream", "\n$out" + if (ok) "HTTPS ON DEVICE OK" else "HTTPS ON DEVICE FAILED") })
    }
}
