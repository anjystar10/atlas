package com.anjy.atlas

import org.json.JSONArray
import org.json.JSONObject
import org.json.JSONTokener

/**
 * A plain settings file in the app's files folder, and the rule that what couldn't be read is never written over (board
 * R13): trading.json, connections.json, botx.json and email.json. The PC's half is desktop/settingsfile.js;
 * the encrypted stores have had the same rule since 0.12.2 (SealedFile.kt).
 *
 * Why: a file that couldn't be read for a moment, or that was damaged, used to read as empty, and the next save wrote
 * that emptiness over it: accounts, limits, the stop switch or the connection list were gone.
 *
 * There are two ways to fail, and they need different answers:
 * - [Problem.UNREAD]: the file is there but can't be read now. There are no bytes to keep, so nothing may be written;
 *   it's tried again at every use and usually comes back by itself.
 * - [Problem.DAMAGED]: the bytes are there but aren't these settings. Trying again won't help, so the user must be able
 *   to go on: the bytes are first kept aside (unopened/<name>.<time>), and only then may a new file replace them. A
 *   damaged file is never used in part: half a list of limits is worse than none.
 *
 * Nothing here throws or returns what the file holds: a JSON error quotes the text it was reading, so [Read.why] is a
 * class name. No Android here, so the JVM tests (SettingsFilesTest) run it on real files.
 */
class SettingsFile(private val disk: SealedFile.Disk, val name: String, private val check: (JSONObject) -> Unit, private val now: () -> Long = System::currentTimeMillis) {
    enum class Problem { UNREAD, DAMAGED }
    /** [value] is null when there's no file yet, or with a [problem]. */
    class Read(val value: JSONObject?, val problem: Problem?, val why: String = "")

    fun read(): Read {
        var raw: ByteArray? = null; var err: Exception? = null
        for (i in 0 until 2) try { raw = disk.read(name); err = null; break } catch (e: Exception) { err = e }   // a second try, in case it only hiccupped
        err?.let { return Read(null, Problem.UNREAD, SecretStore.why(it)) }
        if (raw == null) return Read(null, null)
        return try { Read(parse(raw).also(check), null) } catch (e: Exception) { Read(null, Problem.DAMAGED, SecretStore.why(e)) }
    }

    /** Replaces the file in one step (a temporary file, renamed into place). Throws when it couldn't. */
    fun write(value: JSONObject) {
        val bytes = value.toString().toByteArray(Charsets.UTF_8)
        disk.write(name, bytes)
        // Android's AtomicFile only logs a rename that failed, so what's there now is checked (a read that fails here proves nothing)
        val same = try { disk.read(name)?.contentEquals(bytes) == true } catch (_: Exception) { true }
        if (!same) throw java.io.IOException("the new file isn't there")
    }

    /**
     * Copies the file as it is now, byte for byte, out of the way (once, however often it's asked). Returns the copy's name; throws
     * when it can't. [same] false: a good file was there since the last copy, so this damage is a new one, and so is its copy.
     */
    fun keepAside(same: Boolean = true): String {
        val raw = disk.read(name) ?: ByteArray(0)
        val kept = aside()
        if (same) kept.firstOrNull { n -> try { disk.read("${SealedFile.PARKED_DIR}/$n")?.contentEquals(raw) == true } catch (_: Exception) { false } }?.let { return it }
        var t = now(); while ("$name.$t" in kept) t++
        disk.write("${SealedFile.PARKED_DIR}/$name.$t", raw)
        return "$name.$t"
    }
    /** Whether any damaged copy is kept. */
    fun hasAside(): Boolean = aside().isNotEmpty()
    private fun aside() = disk.list(SealedFile.PARKED_DIR).filter { it.startsWith("$name.") && it.drop(name.length + 1).toLongOrNull() != null }

    private fun parse(raw: ByteArray): JSONObject {
        val t = JSONTokener(String(raw, Charsets.UTF_8))
        val v = t.nextValue() as? JSONObject ?: throw IllegalArgumentException("not an object")
        while (t.more()) require(t.next().isWhitespace()) { "text after the end" }   // JSONObject(text) would ignore it; the PC's JSON.parse doesn't
        return v
    }
}

/**
 * The same rule for the files that hold what he and the bots said and did (chat.json, threads.json, bots.json): read whole or not at all.
 * Damaged: kept aside byte for byte, and sync starts over before anything missing can read as deleted. Unread, or damaged with no room for
 * the copy: nothing may be written, and it's tried again ([Retry]).
 */
object KeptFile {
    /** [value] is null when there's no file, or with a [problem]. [aside]: the copy of a damaged file; null then means there was no room for it. */
    class Read<T : Any>(val value: T?, val problem: SettingsFile.Problem?, val aside: String?) {
        /** Nothing may be written over the file. */
        val closed get() = problem == SettingsFile.Problem.UNREAD || noRoom
        val noRoom get() = problem == SettingsFile.Problem.DAMAGED && aside == null
    }
    /** [kinds]: what sync sends of this file. Gone altogether, though sync has sent some: lost, not deleted, so sync starts over (V127-T5). */
    fun <T : Any> read(ctx: android.content.Context, name: String, kinds: List<String>, parse: (String) -> T): Read<T> {
        val disk = FilesDisk(ctx.filesDir)
        val raw = try { try { disk.read(name) } catch (_: Exception) { disk.read(name) } } catch (_: Exception) { return Read(null, SettingsFile.Problem.UNREAD, null) }   // a second try, in case it only hiccupped
        if (raw == null) { Sync.lostAltogether(ctx, kinds); return Read(null, null, null) }
        try { return Read(parse(String(raw, Charsets.UTF_8)), null, null) } catch (_: Exception) {}
        val copy = try { SettingsFile(disk, name, {}).keepAside() } catch (_: Exception) { null }
        if (copy != null) Sync.forgetProgress(ctx)
        return Read(null, SettingsFile.Problem.DAMAGED, copy)
    }
    /** What a file that's closed is about ([what]: "your conversation with Atlas"), in words for him. */
    fun closedWords(what: String, noRoom: Boolean): String =
        if (noRoom) "The file of $what is damaged, and Atlas couldn't keep a copy of it, so it's left as it is. Your phone's storage may be full: free some space and Atlas goes on by itself. Until then nothing new there is saved."
        else "Atlas couldn't read $what just now. The file is kept as it is and tried again; until then nothing new there is saved."
    fun asideWords(ctx: android.content.Context, what: String, copy: String, back: String): String = "The file of $what was damaged. It's kept aside ($copy), and Atlas started a new one. " +
        (if (try { Sync.linked(ctx) } catch (_: Exception) { false }) back else "This phone isn't linked to a PC, so nothing brings back what was in it.")
    /** How long a file that couldn't be read is left before the next look: each look reads all of it, also on the screen's own thread. */
    @Volatile internal var retryMs = 2_000L
    class Retry {
        private var at = 0L
        @Synchronized fun due(): Boolean { val now = System.nanoTime() / 1_000_000; if (at != 0L && now - at < retryMs) return false; at = now; return true }
    }
}

/** What each settings file must look like to be used at all. Anything else counts as damage. Same as desktop/settingsfile.js. */
object SettingsShape {
    private fun isNull(v: Any?) = v == null || v == JSONObject.NULL
    private fun number(v: Any?) = isNull(v) || (v is Number && v.toDouble().isFinite()) || (v is String && v.trim().toDoubleOrNull()?.isFinite() == true)
    private fun flag(v: Any?) = isNull(v) || v is Boolean
    private val clock = Regex("\\d{1,2}:\\d{2}")
    /** Hours that can't be read would mean "any time" (TradeRules.inHours), so they mean no order. Written like this by both devices. */
    private fun hours(v: Any?): Boolean {
        val h = v as? JSONObject ?: return false; val days = h.opt("days") as? JSONArray ?: return false
        return listOf("start", "end").all { k -> val t = h.opt(k); t is String && clock.matches(t) } && (0 until days.length()).all { i -> val d = days.opt(i); d is Int && d in 1..7 }
    }
    private fun need(ok: Boolean, what: String) = require(ok) { what }
    private fun objects(a: JSONArray, what: String) = (0 until a.length()).map { a.opt(it) as? JSONObject ?: throw IllegalArgumentException(what) }

    /** A limit that isn't a number would fall back to the default, or to no limit at all, so it means no order. */
    fun trading(d: JSONObject) {
        for (a in objects(d.opt("accounts") as? JSONArray ?: throw IllegalArgumentException("accounts"), "account")) {
            need((a.opt("id") as? String)?.isNotEmpty() == true, "account")
            val l = a.opt("limits"); if (isNull(l)) continue
            need(l is JSONObject, "limits"); l as JSONObject
            for (k in listOf("maxOrderUsd", "maxContracts", "maxDailyLossUsd", "maxOpenPositions", "maxOrdersPerDay")) need(number(l.opt(k)), "limit")
            need(isNull(l.opt("symbols")) || l.opt("symbols") is JSONArray, "symbols")
            need(isNull(l.opt("hours")) || hours(l.opt("hours")), "hours")
            need(flag(l.opt("allowDerivatives")), "allowDerivatives")
        }
        need(flag(d.opt("killed")), "killed")
        for (k in listOf("days", "plans", "standing")) {
            val v = d.opt(k); if (isNull(v)) continue
            need(v is JSONObject, k); v as JSONObject
            for (id in v.keys()) {
                val x = v.opt(id); if (isNull(x)) continue
                need(x is JSONObject, k); x as JSONObject
                val numbers = if (k == "days") listOf("ordersToday", "dayStartEquity") else listOf("maxOrders", "used", "maxOrderUsd", "maxContracts", "maxDailyLossUsd", "expiresAt")
                for (n in numbers) need(number(x.opt(n)), n)
            }
        }
    }

    /** botx.json: what bots may do without asking (policy), the bots with their budgets, skills and routines. */
    fun bots(d: JSONObject) {
        for (k in listOf("skills", "routines", "specialists")) need(isNull(d.opt(k)) || d.opt(k) is JSONArray, k)
        val p = d.opt("policy"); if (isNull(p)) return
        need(p is JSONObject, "policy"); p as JSONObject
        need(isNull(p.opt("level")) || p.opt("level") is String, "level")
        for (k in listOf("modes", "botLevels")) need(isNull(p.opt(k)) || p.opt(k) is JSONObject, k)
        for (k in listOf("rules", "grants", "recipients")) need(isNull(p.opt(k)) || p.opt(k) is JSONArray, k)
    }

    fun email(d: JSONObject) {
        need((d.opt("email") as? String)?.isNotEmpty() == true, "email")
        for (k in listOf("imap", "smtp")) need(isNull(d.opt(k)) || ((d.opt(k) as? JSONObject)?.opt("host") as? String)?.isNotEmpty() == true, k)
    }

    fun connections(d: JSONObject) {
        for (k in listOf("servers", "apis")) {
            if (k == "apis" && isNull(d.opt(k))) continue
            for (c in objects(d.opt(k) as? JSONArray ?: throw IllegalArgumentException(k), k)) {
                need((c.opt("name") as? String)?.isNotEmpty() == true, "name")
                for (s in listOf("url", "base", "trust", "description")) need(isNull(c.opt(s)) || c.opt(s) is String, s)
                for (b in listOf("chat", "bots")) need(flag(c.opt(b)), b)
                val t = c.opt("tools"); need(isNull(t) || t is JSONArray, "tools")
                if (t is JSONArray) objects(t, "tool")
            }
        }
    }
}
