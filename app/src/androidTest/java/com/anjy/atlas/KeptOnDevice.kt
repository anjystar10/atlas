package com.anjy.atlas

import android.app.Activity
import android.app.Instrumentation
import android.content.Context
import android.net.ConnectivityManager
import android.os.Bundle
import android.os.SystemClock
import android.webkit.CookieManager
import android.webkit.WebView
import com.anjy.atlas.core.Engine
import com.anjy.atlas.core.Memory
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.security.KeyStore

/**
 * LIVE-R6: his data outlives the change from a debug build to a release build. On an emulator only, with made-up data only, and
 * with no network (tools/ci/update-device.sh runs it). One step a run, because the app is replaced in between:
 *  - fill, inside the published Atlas: something in every store, each secret put through Atlas's own sealing. Every secret carries
 *    "mark", made fresh by the script, so an old answer can't pass for a new one
 *  - look, inside the Atlas installed over it: the same data, each secret opened again by Atlas's own code
 *  - web (tools/ci/user-device.sh): a web page is held open for a while, so that the script can look from outside whether a
 *    computer could reach into it
 * This code is in the test APK, never in Atlas. The test APK is signed with a throwaway key: an emulator whose adb is root lets it
 * in all the same, a phone never does.
 */
class KeptOnDevice : Instrumentation() {
    private lateinit var args: Bundle
    private val out = StringBuilder()
    private var ok = true
    private val mark get() = args.getString("mark")!!

    override fun onCreate(arguments: Bundle) { super.onCreate(arguments); args = arguments; start() }

    private fun check(what: String, good: Boolean, saw: Any? = "") {
        ok = ok && good
        out.append(if (good) "ok   " else "FAIL ").append(what).append("  (").append(saw.toString().replace(mark, "[mark]").take(300)).append(")\n")
    }
    /** One store's check; whatever it throws is that check's failure, and the next ones still run. */
    private fun each(what: String, f: () -> Pair<Boolean, Any?>) = try { val (good, saw) = f(); check(what, good, saw) } catch (e: Throwable) { check(what, false, e.stackTraceToString()) }

    override fun onStart() {
        check(android.os.Build.HARDWARE.let { it.contains("ranchu") || it.contains("goldfish") }) { "only on an emulator" }
        val ctx = targetContext
        try { when (args.getString("step")) { "fill" -> fill(ctx); "look" -> look(ctx); "web" -> web(ctx); else -> check("a step", false) } }
        catch (e: Throwable) { check("the step ran to its end", false, e.stackTraceToString()) }
        finish(if (ok) Activity.RESULT_OK else Activity.RESULT_CANCELED, Bundle().apply { putString("stream", "\n$out" + if (ok) "KEPT ON DEVICE OK\n" else "KEPT ON DEVICE FAILED\n") })
    }

    private fun keys() = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }.aliases().toList().sorted()
    private fun small(ctx: Context) = listOf(File(ctx.filesDir, "attachments/MADE-UP.txt"), File(ctx.filesDir, "bot/job1/MADE-UP report.txt"))
    /** A private method of one of Atlas's stores that opens what was sealed (a release build keeps its name: nothing is renamed). */
    private fun opened(store: Any, name: String, ctx: Context, of: String): Any? = store.javaClass.getDeclaredMethod(name, Context::class.java, String::class.java).apply { isAccessible = true }.invoke(store, ctx, of)

    private fun fill(ctx: Context) {
        // it is linked with a made-up code below: only when nothing can get out (the script's firewall rule holds as well)
        check(ctx.getSystemService(ConnectivityManager::class.java).activeNetwork == null) { "the emulator is online: nothing was filled in" }
        val now = System.currentTimeMillis()
        Store.edit(ctx) { s ->
            for (i in 1..14) Engine.create(s, "MADE-UP reminder $i", now, now + 3_600_000L * (i + 5), 30)
            for (i in 1..23) s.memories.add(Memory("m$i", "MADE-UP memory $i", now))
        }
        File(ctx.filesDir, "chat.json").writeText(JSONArray().apply { for (i in 1..100) put(JSONObject().put("id", "c$i").put("user", i % 2 == 1).put("text", "MADE-UP message $i").put("source", if (i % 2 == 1) "You" else "Gemini").put("at", now + i)) }.toString())
        for (f in small(ctx)) { f.parentFile!!.mkdirs(); f.writeText("MADE-UP".repeat(9000)) }
        Store.putString(ctx, "theme2", "light")
        // the sealed ones
        Secrets.put(ctx, "keys_gemini", JSONArray().put(JSONObject().put("key", "TEST-one-$mark")).put(JSONObject().put("key", "TEST-two-$mark")).toString())
        Secrets.put(ctx, "sync_code", args.getString("code")!!)
        Vault.save(ctx, Vault.Entry.from(JSONObject().put("id", "v1").put("name", "Shop").put("site", "shop.example").put("username", "ada").put("password", "pass-$mark")))
        File(ctx.filesDir, "email.json").writeText(JSONObject().put("email", "ada@shop.example").put("name", "Ada").put("user", "ada@shop.example").put("provider", "other").put("providerName", "Other")
            .put("pass", SealedText(AndroidKeys.box(StoreKeys.EMAIL)).seal("mail-$mark")).put("imap", JSONObject().put("host", "imap.shop.example").put("port", 993).put("secure", true)).put("smtp", JSONObject().put("host", "smtp.shop.example").put("port", 465).put("secure", true)).toString())
        Connections.saveServer(ctx, "madeup", "https://mcp.shop.example/mcp", mapOf("Authorization" to "Bearer token-$mark"))
        val id = Trading.saveAccount(ctx, JSONObject().put("name", "MADE-UP practice").put("broker", "bybit").put("mode", "paper"), JSONObject().put("key", "trade-$mark").put("secret", "trade2-$mark"))
        Trading.setLimits(ctx, id, JSONObject().put("maxOrderUsd", 41.0).put("maxOrdersPerDay", 7.0))
        // a sign-in of a bot's web page
        runOnMainSync { CookieManager.getInstance().apply { setAcceptCookie(true); setCookie("https://shop.example", "session=web-$mark; Max-Age=31536000; Path=/"); flush() } }
        Reminders.tickAndSchedule(ctx); SystemClock.sleep(4000)   // (Secrets seals on its own thread; the cookies go to disk on another)
        runOnMainSync { CookieManager.getInstance().flush() }; SystemClock.sleep(1500)
        look(ctx)
    }

    private fun look(ctx: Context) {
        val info = ctx.packageManager.getPackageInfo(ctx.packageName, 0)
        out.append("     in Atlas ${info.versionName} (${info.longVersionCode}), debuggable: ${ctx.applicationInfo.flags and android.content.pm.ApplicationInfo.FLAG_DEBUGGABLE != 0}\n")
        each("14 reminders and 23 memories") { Store.read(ctx) { s -> val t = s.tasks.count { it.title.startsWith("MADE-UP reminder ") }; val m = s.memories.count { it.text.startsWith("MADE-UP memory ") }; (t == 14 && m == 23) to "$t and $m" } }
        each("100 messages of the chat") { val a = JSONArray(File(ctx.filesDir, "chat.json").readText()); val n = (0 until a.length()).count { a.getJSONObject(it).optString("text").startsWith("MADE-UP message ") }; (n == 100) to n }
        each("an attachment and a bot's file") { small(ctx).all { it.readText() == "MADE-UP".repeat(9000) } to small(ctx).map { it.length() } }
        each("the look he chose") { val t = Store.getString(ctx, "theme2"); (t == "light") to t }
        each("both AI keys open") { val k = Secrets.get(ctx, "keys_gemini") ?: ""; (k.contains("TEST-one-$mark") && k.contains("TEST-two-$mark") && !Secrets.unreadable(ctx, "keys_gemini")) to "${k.length} characters, notice: ${Secrets.keysNotice(ctx)}" }
        each("the link code opens, and the phone is still linked") { (Secrets.get(ctx, "sync_code") == args.getString("code") && Sync.linked(ctx) && Secrets.codeNotice(ctx) == null) to "linked: ${Sync.linked(ctx)}" }
        each("the vault's password opens") { val v = Vault.all(ctx); (v.size == 1 && v[0].password == "pass-$mark") to "${v.size} in the vault" }
        each("the email password opens") { val a = Email.account(ctx); (SealedText(AndroidKeys.box(StoreKeys.EMAIL)).open(a!!.pass!!) == "mail-$mark" && Email.notice() == null) to a.email }
        each("the connection's token opens") { val h = opened(Connections, "headersOf", ctx, "madeup") as Map<*, *>; (Connections.servers(ctx).size == 1 && h["Authorization"] == "Bearer token-$mark") to Connections.servers(ctx).map { it.name } }
        each("the trading account, its limits and its keys") { val a = Trading.accounts(ctx).single(); val k = opened(Trading, "keysOf", ctx, a.getString("id")) as JSONObject
            (k.getString("key") == "trade-$mark" && k.getString("secret") == "trade2-$mark" && a.getJSONObject("limits").getDouble("maxOrderUsd") == 41.0 && a.optString("mode") == "paper" && Trading.notice() == null) to "${a.optString("name")}, ${a.optString("mode")}, notice: ${Trading.notice()}" }
        each("a web page's sign-in") { var c: String? = null; runOnMainSync { c = CookieManager.getInstance().getCookie("https://shop.example") }; (c ?: "").contains("session=web-$mark") to "${c?.length} characters" }
        each("the phone's own keys") { val k = keys(); (k.size >= 5) to k }
        out.append("KEYS ${keys().joinToString(" ")}\n")
    }

    private fun web(ctx: Context) {
        var w: WebView? = null
        runOnMainSync { w = WebView(ctx).apply { loadDataWithBaseURL("https://shop.example/", "<title>MADE-UP page</title>", "text/html", "utf-8", null) } }
        android.util.Log.i("KeptOnDevice", "WEB PAGE OPEN")
        SystemClock.sleep(25_000)
        each("a page was open") { var t: String? = null; runOnMainSync { t = w!!.title; w!!.destroy() }; (t == "MADE-UP page") to t }
    }
}
