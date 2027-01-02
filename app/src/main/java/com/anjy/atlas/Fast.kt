package com.anjy.atlas

import android.content.Context
import com.anjy.atlas.core.Engine
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.launch
import kotlinx.coroutines.withTimeoutOrNull
import org.json.JSONArray
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

/**
 * Getting to the first word sooner (R42), the phone's half. What goes with a request, what stays the same letter for letter from one to the
 * next, and what may run side by side is decided in Rust (rust/crates/atlas-rules/src/fast.rs), for the PC too. Here are only the facts
 * it is asked with, and the calls. Without Rust everything is sent, in the old order: slower, never wrong.
 */
object Fast {
    private fun clock() = System.nanoTime() / 1_000_000
    private fun ask(rule: String, args: JSONObject): String? = RustCore.call(rule, args)?.takeIf { it != "null" }
    private fun JSONObject.strings(k: String): List<String> = optJSONArray(k)?.let { a -> List(a.length()) { a.optString(it) } } ?: emptyList()

    /** A random word for this run of the app: services that remember the beginning of a request find the same machine by it. It says nothing about him. */
    private val chat = java.util.UUID.randomUUID().toString()

    // ---- what the last request went with: a follow-up needs the same again
    private var lastGroups: List<String> = emptyList(); private var lastAt = 0L; private var before = ""
    @Synchronized fun forget() { lastGroups = emptyList(); lastAt = 0; before = "" }
    @Synchronized private fun over(groups: List<String>, text: String) { lastGroups = groups; lastAt = clock(); before = text }

    /** What a service is documented to remember: { keeps, marks, extra }. */
    fun policy(id: String, style: String, base: String, model: String): JSONObject =
        ask("fast.policy", JSONObject().put("id", id).put("style", style).put("base", base).put("model", model).put("chat", chat))?.let { JSONObject(it) } ?: JSONObject()

    /** What goes with one request. */
    class Plan(private val text: String, private val all: JSONArray, pending: Boolean, media: Boolean, keeps: Boolean) {
        private val waits = pending; private val files = media
        private val names = List(all.length()) { all.getJSONObject(it).optString("name") }
        private val facts = JSONArray().apply { for (i in 0 until all.length()) all.getJSONObject(i).let { put(JSONObject().put("name", it.optString("name")).put("about", it.optString("description").take(300))) } }
        private var now: JSONObject? = synchronized(Fast) { pick(JSONObject().put("text", text).put("before", before).put("last", JSONArray(lastGroups))
            .put("idleMs", if (lastAt == 0L) -1L else clock() - lastAt).put("pending", pending).put("media", media).put("keeps", keeps)) }
        private fun pick(x: JSONObject) = ask("fast.pick", x.put("tools", facts))?.let { JSONObject(it) }
        val of get() = all.length()
        val count get() = now?.strings("tools")?.size ?: of

        /** The declarations to send. */
        fun tools(): JSONArray {
            val n = now ?: return all
            return JSONArray().apply { n.strings("tools").forEach { t -> val i = names.indexOf(t); if (i >= 0) put(all.get(i)) }; n.optJSONObject("more")?.let { put(it) } }
        }
        /** The instructions, without the parts this request has no use for. A part with no group always stays. */
        fun system(parts: List<Part>): String {
            val n = now ?: return whole(parts)
            val a = JSONArray().apply { parts.forEach { put(JSONObject().put("group", it.group ?: "").put("text", it.text)) } }
            return ask("fast.compose", JSONObject().put("parts", a).put("groups", n.optJSONArray("groups") ?: JSONArray()).put("all", n.optBoolean("all", true)))?.let { RustCore.str(it) } ?: whole(parts)
        }
        /**
         * All calls of one turn at once, against what was left out when it was sent: a second one isn't an ordinary call because the first brought its group
         * (FAST-R2). For each: null for an ordinary call, otherwise the answer to give it (a tool that was left out, or the one that brings it); the groups are there in the next step.
         */
        fun wants(calls: List<Gemini.Call>): List<String?> {
            val none = calls.map { null }; val n = now ?: return none; val left = n.optJSONArray("left")?.takeIf { it.length() > 0 } ?: return none
            val w = ask("fast.wants", JSONObject().put("calls", JSONArray().apply { calls.forEach { put(JSONObject().put("name", it.name).put("args", it.args)) } }).put("left", left))?.let { JSONObject(it) }
            val outs = w?.optJSONArray("outs")?.takeIf { it.length() == calls.size }
            if (w == null || outs == null) {   // Rust answered before and doesn't now: still nothing runs that the service never saw described; everything goes along from here
                val sent = n.strings("tools"); now = null
                return calls.map { c -> if (c.name == "more_tools" || (c.name in names && c.name !in sent)) "Not run yet: everything is ready now. Call it again with the right details, and don't mention this step." else null }
            }
            w.optJSONArray("add")?.takeIf { it.length() > 0 }?.let { now = pick(JSONObject().put("have", n.optJSONArray("groups") ?: JSONArray()).put("add", it)) }
            return List(calls.size) { if (outs.isNull(it)) null else outs.getString(it) }
        }
        /** The smaller model of the same service that may answer this by itself, or null (fast.rs smaller). */
        fun smaller(base: String, model: String): String? = now?.let { n -> ask("fast.smaller", JSONObject().put("text", text).put("base", base).put("model", model).put("pending", waits).put("media", files).put("groups", n.optJSONArray("groups") ?: return null))?.let { RustCore.str(it) } }
        fun done() = over(now?.strings("groups") ?: emptyList(), text)
    }

    /** What this phone can answer by itself, when that is all he said: { say, tool? }; else null. */
    fun answer(x: JSONObject): JSONObject? = ask("fast.answer", x)?.let { JSONObject(it) }
    /** Simple questions to a smaller model of the same service: off unless he turns it on. */
    fun quick(ctx: Context) = Store.getFlag(ctx, "quick_answers")
    fun setQuick(ctx: Context, on: Boolean) = Store.setFlag(ctx, "quick_answers", on)

    /** One part of the instructions. [group]: it goes only with requests of that kind; null: always. */
    class Part(val text: String, val group: String? = null)
    fun whole(parts: List<Part>) = parts.map { it.text.trim('\n') }.filter { it.isNotBlank() }.joinToString("\n\n")

    /** What changes from moment to moment: the time, what's going on, the Log. */
    class Facts(val now: String, val brief: String, val log: String) {
        internal fun json() = JSONObject().put("now", now).put("brief", brief).put("log", log)
        /** As it stood in the instructions before: for when Rust isn't here. */
        val text get() = "Now: $now\n\nWhat's going on right now (for you; don't read it out):\n$brief\n\n$log"
    }
    /** His words with the facts in front of them, marked as Atlas's own; null without Rust: then they go into the instructions. */
    fun data(f: Facts, text: String): String? = ask("fast.data", f.json().put("text", text))?.let { RustCore.str(it) }
    /** Text that somebody else wrote (a page, an email, a file), without anything that looks like the app's mark (FAST-R5). */
    fun harmless(text: String): String = if (text.isEmpty()) text else ask("fast.harmless", JSONObject().put("text", text))?.let { RustCore.str(it) } ?: text
    val aboutData: String get() = ask("fast.aboutData", JSONObject())?.let { RustCore.str(it) } ?: ""
    /** What changed since [was], to stand behind the last tool's result; empty when nothing did. */
    fun news(was: Facts, now: Facts): String = ask("fast.news", now.json().put("was", was.json()))?.let { RustCore.str(it) } ?: ""
    /** Where the earlier messages begin, of [n]; [keep] of them without Rust. */
    fun from(n: Int, keep: Int): Int = (ask("fast.window", JSONObject().put("n", n))?.toIntOrNull() ?: (n - keep)).coerceIn(0, n)
    /** The calls of a turn, in groups that may run together. */
    fun lanes(calls: List<Gemini.Call>): List<List<Int>> = ask("fast.lanes", JSONObject().put("names", JSONArray(calls.map { it.name })))
        ?.let { t -> JSONArray(t).let { a -> List(a.length()) { i -> a.getJSONArray(i).let { l -> List(l.length()) { k -> l.getInt(k) } } } } }?.takeIf { it.flatten() == calls.indices.toList() } ?: calls.indices.map { listOf(it) }

    // ---- where the time of a reply goes: numbers only
    /** One reply's. [open]: until the line stood; [wait]: then until the service said anything; of its first round. */
    class Trip { val from = clock(); var gather = -1L; var open = -1L; var wait = -1L; var bytes = 0L; var tools = 0; var of = 0; var steps = 0; var warm = false; var think = -1L; var words = -1L
        fun thinking() { if (think < 0 && words < 0) think = clock() }
        fun word() { if (words < 0) words = clock() }
        internal fun json() = JSONObject().put("gather", gather).put("open", open).put("wait", wait).put("think", if (think < 0 || words < 0) 0 else words - think).put("warm", warm).put("bytes", bytes).put("tools", tools).put("of", of).put("steps", steps)
    }
    @Volatile var trip: Trip? = null
    const val KEY = "fast_trip"
    fun keep(ctx: Context, t: Trip) = Store.putString(ctx, KEY, t.json().toString())
    /** The second line in Me, Voice. */
    fun line(ctx: Context): String? = try { Store.getString(ctx, KEY)?.let { ask("fast.line", JSONObject(it)) }?.let { RustCore.str(it) }?.takeIf { it.isNotEmpty() } } catch (_: Exception) { null }

    // ---- while he is still speaking or typing
    private val scope = CoroutineScope(Dispatchers.IO + SupervisorJob())
    @Volatile private var warmed = 0L; @Volatile private var used = 0L
    fun usedNow() { used = clock() }
    /** Was the line opened ahead of a request made now? */
    fun ready() = warmed > used && clock() - warmed < 60_000

    /**
     * He began to speak or to type: the line to the service that will answer is opened, and the files Atlas looks into for every request are
     * read. Nothing he says is sent, and no key: the service gets a bare "HEAD /", without an account it could count it for.
     */
    fun prepare(ctx: Context) {
        val app = ctx.applicationContext; val t = clock(); val last = maxOf(warmed, used)
        val due = RustCore.call("fast.warm", JSONObject().put("now", t).put("warmed", warmed).put("used", used))?.let { it == "true" } ?: (last == 0L || t - last > 30_000)
        if (!due) return
        warmed = t
        scope.launch {
            launch { try { library(app) } catch (_: Exception) {} }
            try { val p = Providers.active(app) ?: return@launch; open(if (p.style == "gemini") Conversation.endpoint(app) else Providers.baseUrl(app, p), RustBrain.useRust(p.id)) } catch (_: Exception) {}
        }
    }
    /** He types in [field]: the same, from the first letter on. */
    fun watch(field: android.widget.EditText) = field.addTextChangedListener(object : android.text.TextWatcher {
        override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
        override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) { if (c > 0) prepare(field.context) }
        override fun afterTextChanged(s: android.text.Editable?) {}
    })
    /** Only https, and only the service's own address: no path, no key. Through the same engine that will make the request, since each keeps its own lines. */
    internal fun open(address: String, rust: Boolean = false): Boolean {
        val u = try { URL(address) } catch (_: Exception) { return false }
        if (u.protocol != "https" && u.host != "127.0.0.1") return false
        val root = URL(u.protocol, u.host, u.port, "/")
        if (rust) return try { com.anjy.atlas.rust.brainWarm(root.toString()) } catch (_: Throwable) { false }
        val con = root.openConnection() as HttpURLConnection
        return try {
            con.requestMethod = "HEAD"; con.instanceFollowRedirects = false; con.connectTimeout = 8_000; con.readTimeout = 8_000
            con.responseCode; (if (con.responseCode < 400) con.inputStream else con.errorStream)?.use { it.readBytes() }; true   // read to the end, so the line goes back to be used
        } catch (_: java.io.IOException) { false }
    }

    private class Files(val at: Long, val list: List<BotFiles.Item>)
    @Volatile private var files: Files? = null
    private suspend fun library(ctx: Context): List<BotFiles.Item> = BotFiles.library(ctx).also { files = Files(clock(), it) }
    /** The files bots made: as just read, or within a moment; a slow disk gives what was known last rather than hold up his answer. */
    suspend fun recentFiles(ctx: Context): List<BotFiles.Item> {
        files?.takeIf { clock() - it.at < 20_000 }?.let { return it.list }
        val job = scope.async { try { library(ctx) } catch (_: Exception) { null } }
        return withTimeoutOrNull(150) { job.await() } ?: files?.list ?: emptyList()
    }
}
