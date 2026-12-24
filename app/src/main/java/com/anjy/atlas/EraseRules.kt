package com.anjy.atlas

import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.nio.file.Files
import java.security.MessageDigest

/**
 * Erase Atlas: Atlas on this phone forgets everything about him and keeps what it needs to work (King Anjy, 2026-12-24) (Me, the last button; asked for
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
    class Store(val at: String, val step: Step, /** Why the folder stays: Atlas needs it to work. null: it is his, and goes. */ val keep: String? = null) { val re = Regex(at.split("*").joinToString(".*") { Regex.escape(it) }) }

    /**
     * Everything Atlas keeps on this phone. EraseRulesTest reads the app's source for every file and settings file it names
     * and fails when one isn't here. What isn't here counts as his and is erased too, in REST. The few that stay are in [KEPT_STORES].
     */
    val STORES: List<Store> = listOf("shared_prefs/atlas_secrets.xml", "shared_prefs/atlas_ui.xml", "files/sync-state.json", "files/sync-state.reset", "files/sync-gone.json", "files/bot-mirror.json").map { Store(it, Step.UNLINK) } +
        listOf("files/vault.enc", "files/trading-keys.enc", "files/connections.enc", "files/email.json", "files/unopened").map { Store(it, Step.KEYS) } +
        listOf("files/atlas-state.json", "files/reminders-rung.txt", "files/state-notes.json", "files/atlas-state.unreadable-*", "files/atlas-state.store-*", "files/atlas.db", "files/atlas.db-wal", "files/atlas.db-shm", "files/atlas.db-journal", "shared_prefs/rust_counts.xml", "files/chat.json", "files/chats", "files/attachments", "files/bot", "files/bots.json", "files/botx.json", "files/threads.json",
            "files/crew-usage.json", "files/triggers-state.json", // the Rust bots runtime's: its switch, damaged files kept aside, and half-written ones
            "shared_prefs/rust_core.xml", "files/bots.unreadable-*", "files/crew-usage.unreadable-*", "files/triggers-state.unreadable-*", "files/bots.json.rs-tmp", "files/crew-usage.json.rs-tmp", "files/triggers-state.json.rs-tmp",
            "files/trading.json", "files/trading-stop.json", "files/connections.json", "files/wake-tail.pcm", "files/hotword-sensitivity.txt", "files/hotword-off.txt",
            "shared_prefs/autonomy.xml", "shared_prefs/avatar.xml", "shared_prefs/model.xml", "shared_prefs/device.xml", "shared_prefs/atlas_perms.xml", "shared_prefs/atlas_channels.xml", "shared_prefs/atlas_self.xml",
            "cache/updates", "cache/snap", "cache/speech-*", "cache/voice-*", "cache/vosk-model.zip", "app_webview", "no_backup/hearing").map { Store(it, Step.DATA) } +
        listOf(Store("files/models", Step.DATA, keep = "the offline model"), Store("files/vosk-*", Step.DATA, keep = "the wake word's model"), Store("no_backup/voices", Step.DATA, keep = "the voices he downloaded"))
    /** The folders that stay, so that nothing has to be downloaded again. Inside them only what [needed] knows stays; the rest is his, and goes. */
    val KEPT_STORES: List<Store> get() = STORES.filter { it.keep != null }
    private fun kept(path: String) = KEPT_STORES.any { it.re.matches(path) }   // (its own name only: "models.tmp" isn't "models")

    /** The downloaded voices that belong to Atlas's own list: name → size. (Erase.kt reads the list; the tests give their own.) */
    internal var voiceFiles: Map<String, Long> = emptyMap()
    private val VOSK = Regex("files/vosk-[^/]+/(\\.complete|README|(am|conf|graph|ivector)/([^/]+/)?[^/]+\\.(mdl|conf|int|fst|dubm|ie|mat|stats))")
    /** Is this file ([path] under the data folder) one Atlas needs to work: the offline model, the wake word's model as it was unpacked, or a whole voice of Atlas's list? */
    fun needed(path: String, size: Long): Boolean = path == "files/models/atlas-model.gguf" || VOSK.matches(path) || voiceFiles[path.removePrefix("no_backup/voices/")]?.let { it == size && path.startsWith("no_backup/voices/") } == true

    /** The line of [STORES] for [path] (under the data folder), or null. Half-written files and Android's own spare copies go with their file. */
    fun known(path: String): Store? { val p = path.removeSuffix(".tmp").removeSuffix(".bak").removeSuffix(".new"); return STORES.firstOrNull { it.re.matches(p) } }

    // ------------------------------------------------------------------ deleting

    /** What is in a folder; null when Android can't say. (The tests take its place.) */
    internal var list: (File) -> Array<File>? = { it.listFiles() }
    /** Is something there that can't be listed? Then it isn't empty as far as anyone knows, and nothing may count as erased (R23-R5). */
    private fun shut(dir: File) = there(dir) && !link(dir) && dir.isDirectory && list(dir) == null

    private fun link(f: File) = Files.isSymbolicLink(f.toPath())
    /** Is there something here (a link that leads nowhere too)? */
    private fun there(f: File) = f.exists() || link(f)

    /** Deletes [f] and all it holds. A link goes as a link: what it leads to is never touched. False when something stayed. */
    fun remove(f: File): Boolean {
        if (!there(f)) return true
        if (!link(f) && f.isDirectory) { var all = !shut(f); list(f)?.forEach { if (!remove(it)) all = false }; if (!all) return false }
        return try { Files.deleteIfExists(f.toPath()); true } catch (_: Exception) { !there(f) }
    }

    /** Takes out of a kept folder ([f], [path] under the data folder) whatever isn't [needed]: his recordings, a model that learned from him, half downloads. A folder left empty goes too. */
    private fun tidy(f: File, path: String): Boolean {
        if (link(f) || !f.isDirectory) return if (!link(f) && f.isFile && needed(path, f.length())) true else remove(f)
        var all = !shut(f); list(f)?.forEach { if (!tidy(it, path + "/" + it.name)) all = false }
        if (all && list(f)?.isEmpty() == true) all = remove(f)
        return all
    }

    /** Android makes these itself with its own rights: they are emptied, not deleted. */
    private val KEPT = setOf("files", "cache", "code_cache", "shared_prefs", "no_backup", "databases")
    /** Everything in [root] but [but]; true when nothing else is left. */
    private fun empty(root: File, but: String? = null): Boolean {
        var all = !shut(root)
        list(root)?.forEach { f ->
            if (f.name == but || f.name == "lib") return@forEach   // (lib: the installer's own link to the program)
            if (f.name in KEPT && f.isDirectory && !link(f)) { if (shut(f)) all = false; list(f)?.forEach { val path = f.name + "/" + it.name; if (!(if (kept(path)) tidy(it, path) else remove(it))) all = false } } else if (!remove(f)) all = false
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
    /** Takes the marker away again. True only when it's certainly gone: then nothing is erased at the next start. */
    fun unmark(data: File): Boolean { val f = File(data, MARKER); try { Files.deleteIfExists(f.toPath()) } catch (_: Exception) {}; return !there(f) }
    /** It could be neither gone back on nor gone on with: the next start erases (R23-R2). */
    class Certain : Exception()
    /** Only this may be shown as "nothing was erased": the marker is certainly not there. */
    class NotBegun : Exception()
    /**
     * From the end of the countdown to Atlas's last moment. [go] ends this Atlas and starts a new one, so coming back from it at all
     * is an error too. Throws [NotBegun] or [Certain], never anything else.
     */
    fun commit(mark: () -> Unit, unmark: () -> Boolean, go: () -> Unit) { try { mark(); go() } catch (_: Exception) {}; if (unmark()) throw NotBegun() else throw Certain() }
    /** Written but never confirmed: not an erase. */
    fun dropUnconfirmed(data: File) { File(data, "$MARKER.tmp").delete() }

    /**
     * Erases, from the first step, whatever an earlier try got to. [others]: Atlas's other folders (its part of the shared
     * storage). [android]: what isn't a file (the Keystore's keys in KEYS, what he ticked in OUTSIDE, alarms and jobs in
     * SYSTEM). Returns whether everything is gone; when it isn't, the marker stays for the next start. [onStep]: tests stop there.
     */
    fun finish(data: File, others: List<File>, android: (Step) -> Unit, onStep: (Step) -> Unit = {}): Boolean {
        check(underWay(data)) { "no erase was confirmed here" }
        val saved = try { JSONObject(File(data, MARKER).readText()).optBoolean("saved") } catch (_: Exception) { false }   // damaged: what he saved stays
        fun gone(step: Step): Boolean {
            var all = !shut(data)
            for (dir in list(data).orEmpty()) {
                if (known(dir.name)?.step == step && !remove(dir)) all = false
                // (a folder this step has nothing in may be shut to it, but then nobody knows whether it has)
                if (shut(dir)) all = false
                if (dir.isDirectory && !link(dir)) for (f in list(dir).orEmpty()) (dir.name + "/" + f.name).let { path -> if (known(path)?.step == step && !(if (kept(path)) tidy(f, path) else remove(f))) all = false }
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

    /** Up to three names of what is left, for him. */
    fun leftovers(data: File): List<String> = data.walkTopDown().onEnter { !link(it) }.filter { it != data && it.name != MARKER && (!it.isDirectory || shut(it)) && !needed(it.relativeTo(data).invariantSeparatorsPath, it.length()) }.take(3).map { it.relativeTo(data).path }.toList()

    // ------------------------------------------------------------------ the other device and the cloud: what this phone really knows

    /**
     * What this phone knows about the link from its last sync, by its own clock. [others]: each other device's platform and when it last
     * said it was there, no more: it may have been erased or unlinked since, and nobody would tell this phone. [after]: something was
     * saved here after the last sync.
     */
    class Link(val linked: Boolean, val codeLocked: Boolean, val others: List<Pair<String, Long>>, val lastAt: Long, val pending: Int, val after: Boolean, /** When this link began: a device last seen before that may be this very phone from before an erase, which comes back under a new name (R23-R8). */ val began: Long = 0, /** Things only here, because the cloud doesn't take them. */ val tooBig: Int = 0)
    /** For "What stays": the other device and the cloud copy, each a title and a note; and [warn], in gold. */
    class LinkWords(val device: Pair<String, String>, val cloud: Pair<String, String>, val warn: List<String>)
    private const val RECENT = 7 * 86_400_000L
    /** The same words as the PC's page (desktop/renderer/erase.js linkWords): never that another device still has everything. [time] says when. */
    fun linkWords(l: Link, now: Long, time: (Long) -> String): LinkWords {
        val cloud = "The encrypted copy in the sync cloud"
        if (l.codeLocked) return LinkWords("Your other devices" to "Atlas can't open the link code saved on this phone just now", cloud to "It stays, but only the link code opens it",
            listOf("Atlas can't open the link code saved here. Look for it in Atlas on your other device (Me → Your Devices) before you erase: without it nobody can open the cloud copy again."))
        if (!l.linked) return LinkWords("Your other devices" to "This phone isn't linked to any, so nothing changes there", cloud to "If this phone was ever linked, that copy stays, but only the link code from then opens it", emptyList())
        val seen = l.others.filter { it.second > 0 }.map { it.first to minOf(it.second, now) }.sortedByDescending { it.second }; val o = seen.firstOrNull { it.second > l.began }; val before = seen.firstOrNull { it.second <= l.began }
        fun name(p: String?) = when (p) { "windows" -> "Your PC"; "android" -> "Your other phone"; else -> "Your other device" }
        // one of each kind: a PC that has been away for weeks isn't hidden behind a device seen today
        val more = seen.filter { it.second > l.began && it.first != o?.first }.distinctBy { it.first }.joinToString("") { ". ${name(it.first)} last synced ${time(it.second)}" }
        val who = name(o?.first); val warn = mutableListOf<String>()
        if (o == null) warn.add("No other device has synced. Without your link code nobody can open the cloud copy again, you included. Save the code first, or link your PC and let it sync.")
        else if (now - o.second > RECENT) warn.add("$who hasn't synced since ${time(o.second).removePrefix("on ")}. Open Atlas there and let it sync first, or save your link code.")
        if (l.tooBig > 0) warn.add(if (l.tooBig == 1) "1 thing here is too big for the sync cloud, so it is only on this phone. Erasing loses it." else "${l.tooBig} things here are too big for the sync cloud, so they are only on this phone. Erasing loses them.")
        if (l.lastAt <= 0) warn.add("This phone has never finished a sync, so what is here is not in the cloud copy. Erasing it loses it.")
        else if (l.pending > 0 || l.after) warn.add((if (l.pending > 0) "${l.pending} ${if (l.pending == 1) "change hasn't" else "changes haven't"} gone up yet" else "Something was saved here after the last sync and may not have gone up") +
            " (last sync: ${time(l.lastAt)}). Erasing loses ${if (l.pending > 1) "them" else "it"}. Go online and press Check Again.")
        return LinkWords(if (o == null) "Your other devices" to (if (before == null) "None has synced with this phone, so nothing here is certain to be anywhere else" else "None has synced since this phone was linked. ${name(before.first)} last synced ${time(before.second)}, before that: it may be this phone from before an erase")
            else who to "It last synced ${time(o.second)}. If Atlas there is still linked, it keeps what it has: this phone unlinks first, so nothing counts as deleted there. If you erased or unlinked it since, it doesn't$more",
            cloud to "It stays, but only your link code opens it. Linking this phone again with that code brings back what was synced", warn)
    }

    // ------------------------------------------------------------------ what has to wait

    private val RESTING = setOf(BotRules.COMPLETED, BotRules.FAILED, BotRules.CANCELLED, BotRules.PAUSED)
    /** Why nothing may be erased while bots are in [states]; null when none is at work. */
    fun botsWait(states: List<String>): String? = states.count { it !in RESTING }.let { n ->
        if (n == 0) null else "${if (n == 1) "A bot is" else "$n bots are"} still at work or waiting for your answer. Finish or stop ${if (n == 1) "it" else "them"} on the Bots page first."
    }
    const val CANT_TRADE = "Atlas can't check your trading accounts just now, so it erases nothing. Try again, or remove the account in Me → Trading first."
    /** The same for one trading account, from what the trading code [said] about it (Trading.accountInfo). What can't be read counts as in the way. */
    fun tradeWait(name: String, said: String, bybit: Boolean = false): String? {
        val pos = Regex("^Positions: (.+)\\.$", RegexOption.MULTILINE).find(said)?.groupValues?.get(1); val ord = Regex("^Open orders: (.+)\\.$", RegexOption.MULTILINE).find(said)?.groupValues?.get(1)
        // Bybit here is spot only, without borrowing: what it calls positions are coins he owns, which stay his. A minus would be something owed
        val coins = bybit && said.contains("(Bybit spot)") && pos != null && !Regex("(^|; )\\S+ -").containsMatchIn(pos)
        return when { pos == null || ord == null -> CANT_TRADE; (pos != "none" && !coins) || ord != "none" -> "${name.ifBlank { "A trading account" }} has an open ${if (ord != "none") "order" else "trade"}, and nobody would be watching it. Close or cancel it first, or remove the account in Me → Trading: then only the broker looks after it."; else -> null }
    }

    // ------------------------------------------------------------------ the copy he can save first

    private val PRIVATE = Regex("key|token|secret|passw|code|inbox", RegexOption.IGNORE_CASE)
    private const val HIDDEN = "[taken out by Atlas]"
    /** Finds any of [secrets], whatever its letters' case is and wherever it has spaces or dashes. Short ones would match ordinary words, so 6 characters at least (the page says so). */
    private fun finder(secrets: List<String>): Regex? = secrets.map { it.replace(Regex("[\\s-]"), "") }.filter { it.length >= 6 }.distinct().sortedByDescending { it.length }
        .takeIf { it.isNotEmpty() }?.let { l -> Regex(l.joinToString("|") { s -> s.toList().joinToString("[\\s-]*") { Regex.escape(it.toString()) } }, RegexOption.IGNORE_CASE) }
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
        return JSONObject().put("what", "A copy of what was in Atlas on this phone. Atlas took out the keys, passwords and link code it knows; one shorter than 6 characters, or one Atlas was never given, can still be where he wrote it. Atlas cannot load it back in yet.")
            .put("format", "atlas-copy").put("v", 1).put("madeAt", madeAt).put("atlas", version).put("data", data).toString(1)
    }
    /** Is a picked place ([uri], decoded) in one of the two folders the box deletes? */
    fun savedPlace(uri: String) = Regex("(^|[/:])(Pictures|Download)/Atlas/", RegexOption.IGNORE_CASE).containsMatchIn(uri)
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
