package com.anjy.atlas

import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.nio.file.Files
import java.security.MessageDigest

/**
 * Erase Atlas: takes Atlas on this phone back to how it was when it was first installed (Me, the last button; asked for
 * by King Anjy, 2026-12-23). The rules, with no Android in them, so the unit tests run them on made-up folders. The
 * Android side is Erase.kt, the page EraseActivity.kt, the PC's twin desktop/erase.js and eraselist.js.
 *
 * Nothing is deleted while Atlas runs. When the countdown ends, one small file ([MARKER]) is written and Atlas restarts;
 * every start looks for it before anything of Atlas's is opened, erases to the end, and deletes it last. So a dead
 * battery, a crash or a killed app ends the same way: the next start finishes, and Atlas never opens half-erased.
 * The sync code goes first: from then on no deletion can ever be recorded or sent, and the other device keeps everything.
 */
object EraseRules {
    const val WORD = "ERASE ATLAS"
    const val COUNT_MS = 10_000L
    const val MARKER = ".erasing"

    /** The order things go in. OUTSIDE is only when he ticked it: pictures and downloads Atlas saved for him. */
    enum class Step { UNLINK, KEYS, DATA, REST, OUTSIDE, SYSTEM }

    /** One thing Atlas keeps in its data folder: where ([at]; "*" stands for the changing part of a name) and when it goes. */
    class Store(val at: String, val step: Step) { val re = Regex(at.split("*").joinToString(".*") { Regex.escape(it) }) }

    /**
     * Everything Atlas keeps on this phone. EraseRulesTest reads the app's source for every file and settings file it names
     * and fails when one isn't here. (What isn't here is erased too, in REST: the folder is Atlas's alone.)
     */
    val STORES: List<Store> = listOf("shared_prefs/atlas_secrets.xml", "shared_prefs/atlas_ui.xml", "files/sync-state.json", "files/sync-state.reset", "files/sync-gone.json", "files/bot-mirror.json").map { Store(it, Step.UNLINK) } +
        listOf("files/vault.enc", "files/trading-keys.enc", "files/connections.enc", "files/email.json", "files/unopened").map { Store(it, Step.KEYS) } +
        listOf("files/atlas-state.json", "files/atlas-state.unreadable-*", "files/chat.json", "files/chats", "files/attachments", "files/bot", "files/bots.json", "files/botx.json", "files/threads.json",
            "files/crew-usage.json", "files/triggers-state.json", "files/trading.json", "files/trading-stop.json", "files/connections.json", "files/models", "files/vosk-*", "files/wake-tail.pcm", "files/hotword-sensitivity.txt", "files/hotword-off.txt",
            "shared_prefs/autonomy.xml", "shared_prefs/avatar.xml", "shared_prefs/model.xml", "shared_prefs/device.xml", "shared_prefs/atlas_perms.xml", "shared_prefs/atlas_channels.xml", "shared_prefs/atlas_self.xml",
            "cache/updates", "cache/snap", "cache/speech-*", "cache/voice-*", "cache/vosk-model.zip", "app_webview", "no_backup/voices", "no_backup/hearing").map { Store(it, Step.DATA) }

    /** The line of [STORES] for [path] (under the data folder), or null. Half-written files and Android's own spare copies go with their file. */
    fun known(path: String): Store? { val p = path.removeSuffix(".tmp").removeSuffix(".bak").removeSuffix(".new"); return STORES.firstOrNull { it.re.matches(p) } }

    // ------------------------------------------------------------------ deleting

    private fun link(f: File) = Files.isSymbolicLink(f.toPath())
    /** Is there something here (a link that leads nowhere too)? */
    private fun there(f: File) = f.exists() || link(f)

    /** Deletes [f] and all it holds. A link goes as a link: what it leads to is never touched. False when something stayed. */
    fun remove(f: File): Boolean {
        if (!there(f)) return true
        if (!link(f) && f.isDirectory) { var all = true; f.listFiles()?.forEach { if (!remove(it)) all = false }; if (!all) return false }
        return try { Files.deleteIfExists(f.toPath()); true } catch (_: Exception) { !there(f) }
    }

    /** Android makes these itself with its own rights: they are emptied, not deleted. */
    private val KEPT = setOf("files", "cache", "code_cache", "shared_prefs", "no_backup", "databases")
    /** Everything in [root] but [but]; true when nothing else is left. */
    private fun empty(root: File, but: String? = null): Boolean {
        var all = true
        root.listFiles()?.forEach { f ->
            if (f.name == but || f.name == "lib") return@forEach   // (lib: the installer's own link to the program)
            if (f.name in KEPT && f.isDirectory && !link(f)) { f.listFiles()?.forEach { if (!remove(it)) all = false } } else if (!remove(f)) all = false
        }
        return all
    }

    /** Is [data] really the app's own folder? Its name is the app's, and it is a folder, not a link to one. */
    fun own(data: File, app: String) = data.name == app && data.isDirectory && !link(data) && File(data, "files").let { !link(it) }

    fun underWay(data: File) = there(File(data, MARKER))
    /** The confirmed erase, written so that a dead battery leaves all of it or none of it. */
    fun mark(data: File, saved: Boolean) {
        val tmp = File(data, "$MARKER.tmp"); val text = JSONObject().put("v", 1).put("saved", saved).toString()
        java.io.FileOutputStream(tmp).use { it.write(text.toByteArray()); it.fd.sync() }
        check(tmp.readText() == text) { "not written" }
        Files.move(tmp.toPath(), File(data, MARKER).toPath(), java.nio.file.StandardCopyOption.ATOMIC_MOVE, java.nio.file.StandardCopyOption.REPLACE_EXISTING)
    }
    /** Written but never confirmed: not an erase. */
    fun dropUnconfirmed(data: File) { File(data, "$MARKER.tmp").delete() }

    /**
     * Erases, from the first step, whatever an earlier try got to. [others]: Atlas's other folders (its part of the shared
     * storage). [android]: what isn't a file (the Keystore's keys in KEYS, what he ticked in OUTSIDE, alarms and jobs in
     * SYSTEM). Returns whether everything is gone; when it isn't, the marker stays for the next start. [onStep]: tests stop there.
     */
    fun finish(data: File, others: List<File>, android: (Step) -> Unit, onStep: (Step) -> Unit = {}): Boolean {
        val saved = try { JSONObject(File(data, MARKER).readText()).optBoolean("saved") } catch (_: Exception) { false }   // damaged: what he saved stays
        fun gone(step: Step): Boolean {
            var all = true
            for (dir in data.listFiles().orEmpty()) {
                if (known(dir.name)?.step == step && !remove(dir)) all = false
                if (dir.isDirectory && !link(dir)) for (f in dir.listFiles().orEmpty()) if (known(dir.name + "/" + f.name)?.step == step && !remove(f)) all = false
            }
            return all
        }
        var all = true
        for (step in Step.entries) {
            when (step) {
                Step.UNLINK -> if (!gone(step)) return false        // still linked: nothing else is touched
                Step.KEYS -> { if (!gone(step)) all = false; android(step) }
                Step.DATA -> if (!gone(step)) all = false
                Step.REST -> { if (!empty(data, MARKER)) all = false; others.forEach { if (!empty(it)) all = false } }
                Step.OUTSIDE -> if (saved) android(step)
                Step.SYSTEM -> android(step)
            }
            onStep(step)
        }
        return all && remove(File(data, MARKER))
    }

    // ------------------------------------------------------------------ what has to wait

    private val RESTING = setOf(BotRules.COMPLETED, BotRules.FAILED, BotRules.CANCELLED, BotRules.PAUSED)
    /** Why nothing may be erased while bots are in [states]; null when none is at work. */
    fun botsWait(states: List<String>): String? = states.count { it !in RESTING }.let { n ->
        if (n == 0) null else "${if (n == 1) "A bot is" else "$n bots are"} still at work or waiting for your answer. Finish or stop ${if (n == 1) "it" else "them"} on the Bots page first."
    }
    const val CANT_TRADE = "Atlas can't check your trading accounts just now, so it erases nothing. Try again, or remove the account in Me → Trading first."
    /** The same for one trading account, from what the trading code [said] about it (Trading.accountInfo). What can't be read counts as in the way. */
    fun tradeWait(name: String, said: String): String? {
        val pos = Regex("^Positions: (.+)\\.$", RegexOption.MULTILINE).find(said)?.groupValues?.get(1); val ord = Regex("^Open orders: (.+)\\.$", RegexOption.MULTILINE).find(said)?.groupValues?.get(1)
        return when { pos == null || ord == null -> CANT_TRADE; pos != "none" || ord != "none" -> "${name.ifBlank { "A trading account" }} has an open trade or order. Close it first, or, to keep it, remove the account in Me → Trading: then only the broker looks after it."; else -> null }
    }

    // ------------------------------------------------------------------ the copy he can save first

    private val PRIVATE = Regex("key|token|secret|passw|code|inbox", RegexOption.IGNORE_CASE)
    private const val HIDDEN = "[taken out by Atlas]"
    /** Finds any of [secrets] whatever its letters' case is. Short ones would match ordinary words, so 6 characters at least. */
    private fun finder(secrets: List<String>): Regex? = secrets.map { it.trim() }.filter { it.length >= 6 }.flatMap { listOf(it, it.replace("-", "")) }.distinct().sortedByDescending { it.length }
        .takeIf { it.isNotEmpty() }?.let { l -> Regex(l.joinToString("|") { Regex.escape(it) }, RegexOption.IGNORE_CASE) }
    private fun clean(v: Any?, re: Regex?): Any? = when (v) {
        is String -> if (re == null) v else re.replace(v) { HIDDEN }
        is JSONObject -> JSONObject().also { o -> v.keys().forEach { k -> o.put(clean(k, re) as String, clean(v.get(k), re)) } }
        is JSONArray -> JSONArray().also { a -> for (i in 0 until v.length()) a.put(clean(v.get(i), re)) }
        else -> v
    }
    /** The copy's text: [parts] (name → JSON text) and the settings, readable, with no key, password or code in it. One that can't be read stops it. */
    fun copyText(parts: Map<String, String>, settings: Map<String, Any?>, secrets: List<String>, version: String, madeAt: String): String {
        val re = finder(secrets); val data = JSONObject()
        for ((n, t) in parts) data.put(n, clean(if (t.trimStart().startsWith("[")) JSONArray(t) else JSONObject(t), re))
        data.put("settings", JSONObject().also { o -> settings.filterKeys { !PRIVATE.containsMatchIn(it) && !it.startsWith("link") }.forEach { (k, v) -> o.put(k, clean(v, re) ?: JSONObject.NULL) } })
        return JSONObject().put("what", "A copy of what was in Atlas on this phone. No keys, passwords or sync code are in it. Atlas cannot load it back in yet.")
            .put("format", "atlas-copy").put("v", 1).put("madeAt", madeAt).put("atlas", version).put("data", data).toString(1)
    }
    fun sha(b: ByteArray): String = MessageDigest.getInstance("SHA-256").digest(b).joinToString("") { "%02x".format(it) }
    /** Is what was read back exactly what was written, whole, and with none of [secrets] in it? */
    fun copyGood(read: ByteArray, want: String, secrets: List<String>): Boolean = try {
        val t = String(read, Charsets.UTF_8); sha(read) == want && JSONObject(t).let { it.optString("format") == "atlas-copy" && it.has("data") } && finder(secrets)?.containsMatchIn(t) != true
    } catch (_: Exception) { false }

    // ------------------------------------------------------------------ the steps he goes through

    /** What the countdown shows: how long is left, or that it stopped and why, or that it's time. */
    sealed interface Tick { class Left(val ms: Long) : Tick; class Stopped(val why: String) : Tick; data object Now : Tick }

    /**
     * One erase, from the word he types to the end of the countdown. [waits]: what is in the way now; [copyGone]: why the
     * saved copy can't be relied on any more, or null; [here]: is the page on screen, in front? Every check is made here
     * and again when the ten seconds are over. After [cancel] nothing goes on: a new one has to begin.
     */
    class Flow(private val clock: () -> Long, private val waits: suspend () -> List<String>, private val copyGone: suspend () -> String?, private val here: () -> Boolean) {
        private enum class At { READY, CHECKING, PROVING, COUNTING, OVER }
        private var at = At.READY; private var end = 0L; private var beat = 0L; private var why = "It was cancelled."
        val counting get() = at == At.COUNTING
        val proving get() = at == At.PROVING
        val over get() = at == At.OVER
        fun cancel(because: String? = null) { if (at != At.OVER) { at = At.OVER; if (because != null) why = because } }
        /** The red button, with what he typed. [prove] asks who's there and gives null for yes, or why not. Returns null once the countdown runs. */
        suspend fun go(word: String, prove: suspend () -> String?): String? {
            if (at != At.READY) return why
            if (word != WORD) return "Type $WORD exactly, in capitals."
            at = At.CHECKING
            fun back(s: String): String { if (at != At.OVER) at = At.READY; return s }
            waits().firstOrNull()?.let { return back(it) }
            copyGone()?.let { return back(it) }
            if (at == At.OVER) return why
            at = At.PROVING
            prove()?.let { return back(it) }
            if (at == At.OVER) return why
            at = At.COUNTING; beat = clock(); end = beat + COUNT_MS
            return null
        }
        /** Asked several times a second while it counts; a gap (the page was frozen, the phone slept) stops it. */
        suspend fun tick(): Tick {
            if (at != At.COUNTING) return Tick.Stopped(why)
            val now = clock()
            if (now - beat > 2_000 || !here()) { cancel("Atlas was put away, so nothing was erased."); return Tick.Stopped(why) }
            beat = now
            if (now < end) return Tick.Left(end - now)
            (waits().firstOrNull() ?: copyGone())?.let { cancel(it) }
            if (!here()) cancel("Atlas was put away, so nothing was erased.")
            if (at != At.COUNTING) return Tick.Stopped(why)
            at = At.OVER; return Tick.Now
        }
    }
}
