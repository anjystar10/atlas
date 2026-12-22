package com.anjy.atlas

import org.json.JSONArray
import org.json.JSONObject
import java.util.Base64

/**
 * The encrypted stores on the phone besides Secrets: the vault (vault.enc), the connections' tokens (connections.enc),
 * the trading keys (trading-keys.enc) and the email password (inside email.json). No Android here, so the JVM tests
 * (SealedStoresTest) run these rules with a stand-in Keystore and stand-in files; Vault.kt, Connections.kt,
 * Trading.kt and Email.kt are the glue.
 *
 * Two rules, both from the 0.12.1 review (finding R1, which Secrets.kt fixed for the AI keys and the link code):
 *
 * 1. **A Keystore key is never made over one that exists** ([StoreKeys]). Each store used to look its key up with
 *    `getEntry` and make a new one under the same alias whenever that answered "none". On Android 12+ (keystore2)
 *    `getEntry` answers "none" during any passing Keystore error, and making a key under the alias replaces the old
 *    one, so every value sealed before was lost for good. Now each store's keys are a [KeyRing], as Secrets' are: the
 *    old key is looked up with `getKey` (which only says "none" when there truly is none, and throws on an error), a key
 *    is only ever made under a brand-new alias, and opening tries every key the store has.
 * 2. **What can't be opened is never written over** ([SealedFile]). A store that couldn't open its file used to read it
 *    as empty, and its next save replaced the file with just the new entry. Now an unreadable file is kept, byte for
 *    byte, and merged back once it opens.
 *
 * Nothing about the files changes: the same names, the same format (AES-256-GCM, iv (12 bytes) ‖ ciphertext ‖ tag
 * (16 bytes), no header), and the same key for everyone who has one. So data saved by any earlier Atlas opens, and an
 * earlier Atlas can open what this one saves while that key exists.
 */

/**
 * The Keystore keys of one store, as rules ([KeyRing] does the rest).
 *
 * - [legacy] is the one alias the store used before 0.12.2 ("atlas_vault_v1", …). It's always asked for by name, even
 *   when the Keystore's alias list leaves it out (keystore2's list comes back empty on an error), and it's never made:
 *   [make] refuses any alias outside [prefix].
 * - New keys get "<prefix><time>_<random>", with a prefix that sorts after the old alias ("atlas_vault_v2_k" after
 *   "atlas_vault_v1", "atlas_trading_v2_k" after "atlas_trading"), so [KeyRing] (newest first) seals with the newest
 *   key there is. While the old key is there and no newer one was ever needed, that is the old key: the file on disk
 *   is what it always was.
 */
object StoreKeys {
    /** One store's keys: the alias it always used ([legacy]), and the prefix of any newer key. */
    class Family(val prefix: String, val legacy: String)

    val EMAIL = Family("atlas_email_v2_k", "atlas_email_v1")
    val CONNECTIONS = Family("atlas_connections_v2_k", "atlas_connections_v1")
    val VAULT = Family("atlas_vault_v2_k", "atlas_vault_v1")
    val TRADING = Family("atlas_trading_v2_k", "atlas_trading")
    val ALL = listOf(EMAIL, CONNECTIONS, VAULT, TRADING)

    class Scoped<K>(private val keys: KeyRing.Keys<K>, val prefix: String, val legacy: String?) : KeyRing.Keys<K> {
        override fun aliases(): List<String> = keys.aliases().filter { it.startsWith(prefix) } + listOfNotNull(legacy)
        override fun find(alias: String): K? = keys.find(alias)
        override fun make(alias: String): K {
            require(alias.startsWith(prefix) && alias != legacy) { "a store's key is only made under a new alias" }
            return keys.make(alias)
        }
    }

    /** "<prefix>" + 13-digit milliseconds + "_" + 8 hex characters: never an alias that exists or once existed. */
    fun newAlias(prefix: String, nowMs: Long, random: ByteArray): String =
        prefix + "%013d".format(nowMs) + "_" + random.joinToString("") { "%02x".format(it) }

    fun <K> ring(keys: KeyRing.Keys<K>, prefix: String, legacy: String?, newAlias: () -> String): KeyRing<K> =
        KeyRing(Scoped(keys, prefix, legacy), newAlias)

    /** The cipher a store seals and opens with: AES-256-GCM ([RingBox]) over its family's [ring]. */
    fun box(keys: KeyRing.Keys<javax.crypto.SecretKey>, family: Family, newAlias: () -> String): SecretStore.Box =
        RingBox(ring(keys, family.prefix, family.legacy, newAlias))
}

/**
 * Email's password, sealed on its own inside email.json: base64(iv ‖ ciphertext ‖ tag), with no prefix, as it always
 * was. Errors carry exception class names only, never a message (which could quote data).
 */
class SealedText(private val box: SecretStore.Box) {
    class Locked(why: String) : Exception(why)

    fun seal(text: String): String = try {
        Base64.getEncoder().encodeToString(box.seal(text.toByteArray(Charsets.UTF_8)))
    } catch (e: Exception) { throw Locked("the Android Keystore refused (${SecretStore.why(e)})") }

    /** The text; throws [Locked] when it can't be opened now (it's left exactly as it is). */
    fun open(sealed: String): String {
        val raw = try { Base64.getDecoder().decode(sealed) } catch (_: IllegalArgumentException) {
            try { Base64.getMimeDecoder().decode(sealed) } catch (e: IllegalArgumentException) { throw Locked("it isn't a sealed value (${SecretStore.why(e)})") }
        }
        var why = ""
        repeat(2) {   // a second try first, in case the Keystore only hiccupped (as Secrets does)
            try { return String(box.open(raw), Charsets.UTF_8) } catch (e: Exception) { why = SecretStore.why(e) }
        }
        throw Locked("it couldn't be unlocked ($why)")
    }
}

/**
 * One encrypted file, and the rule that what can't be opened is never written over.
 *
 * - [read] opens the file (a second try first, in case the Keystore only hiccupped). If it won't open, the store shows
 *   what it can, says so ([View.problem]), and the file is left exactly as it is.
 * - [update] while the file won't open first copies it aside, byte for byte, to "unopened/<name>.<time>" (a "parked"
 *   copy), then writes the new file. So saving still works and nothing is lost. If even that copy can't be made, or the
 *   file couldn't be read at all, nothing is written.
 * - Every read also tries the parked copies; what opens is merged in by the store's own rule ([Merge]: the main file
 *   wins). A parked copy is deleted only after a write has put that merge on disk. That write merges and nothing else
 *   (the change comes in a second write), so a crash between them can't bring back something the change removed.
 * - Every write is sealed, opened again in memory and compared before anything on disk changes, so a key that seals
 *   but can't open never replaces a working file.
 *
 * Nothing here logs or throws a value: messages carry counts and exception class names.
 */
class SealedFile(
    private val disk: Disk,
    val name: String,
    private val box: SecretStore.Box,
    private val merge: Merge,
    private val log: (String) -> Unit,
    private val now: () -> Long = System::currentTimeMillis,
) {
    /** The app's files folder; paths are relative to it ("vault.enc", "unopened/vault.enc.1734…"). */
    interface Disk {
        /** The file's bytes, or null when there is no such file. Throws when it exists but can't be read. */
        fun read(path: String): ByteArray?
        /** Replaces the file in one step: a crash leaves the old bytes or the new ones. Throws on failure. */
        fun write(path: String, bytes: ByteArray)
        fun delete(path: String)
        /** The names of the files in [dir] (none when it doesn't exist). */
        fun list(dir: String): List<String>
    }

    /** How a store merges what opened: [main] (null when there's none) wins over [parked] (newest first). Idempotent. */
    fun interface Merge { fun merge(main: ByteArray?, parked: List<ByteArray>): ByteArray? }

    /** What a store shows: [plain] (the file with its parked copies merged in; null when there's nothing), and [problem] when something couldn't be opened. */
    class View(val plain: ByteArray?, val problem: String?)

    /** A write that didn't happen; nothing on disk was changed. The message is safe to show. */
    class Refused(msg: String) : Exception(msg)

    companion object {
        const val PARKED_DIR = "unopened"
    }

    private val parkedName = Regex(Regex.escape(name) + "\\.(\\d+)")

    private class Main(val raw: ByteArray?, val plain: ByteArray?, val why: String?)

    private fun main(): Main {
        val raw = try { disk.read(name) } catch (e: Exception) { return Main(null, null, "the file couldn't be read (${SecretStore.why(e)})") }
        if (raw == null || raw.isEmpty()) return Main(raw, null, null)   // nothing saved (an empty file holds nothing either)
        val (plain, why) = open(raw)
        return Main(raw, plain, why)
    }

    private fun open(raw: ByteArray): Pair<ByteArray?, String?> {
        var why = ""
        repeat(2) { try { return box.open(raw) to null } catch (e: Exception) { why = SecretStore.why(e) } }
        return null to "it couldn't be unlocked ($why)"
    }

    /** Parked copies, newest first. */
    private fun parked(): List<String> = disk.list(PARKED_DIR)
        .mapNotNull { n -> parkedName.matchEntire(n)?.groupValues?.get(1)?.toLongOrNull()?.let { n to it } }
        .sortedByDescending { it.second }.map { "$PARKED_DIR/${it.first}" }

    /** The parked copies that open now (path → plain), and how many don't. */
    private fun openParked(): Pair<LinkedHashMap<String, ByteArray>, Int> {
        val opened = LinkedHashMap<String, ByteArray>(); var locked = 0
        for (p in parked()) {
            val plain = try { disk.read(p)?.let { open(it).first } } catch (_: Exception) { null }
            if (plain != null) opened[p] = plain else locked++
        }
        return opened to locked
    }

    @Volatile private var lastProblem: String? = null

    @Synchronized fun read(): View {
        val m = main()
        val (opened, locked) = openParked()
        var problem = m.why ?: if (locked > 0) "$locked older cop${if (locked == 1) "y" else "ies"} couldn't be unlocked yet" else null
        val plain = if (opened.isEmpty()) m.plain else try { merge.merge(m.plain, opened.values.toList()) } catch (e: Exception) {
            problem = problem ?: "an older copy couldn't be merged (${SecretStore.why(e)})"; m.plain
        }
        if (problem != lastProblem) { lastProblem = problem; if (problem != null) log("$name: $problem; kept as it is") }
        return View(plain, problem)
    }

    /**
     * Saves [change] of what's there now (null when nothing is). Throws [Refused] with nothing changed on disk when the
     * Keystore refuses, the encrypted copy doesn't read back, or an unreadable file couldn't be kept first.
     */
    @Synchronized fun update(change: (ByteArray?) -> ByteArray) {
        val m = main()
        if (m.why != null) {
            if (m.raw == null) throw Refused("Atlas couldn't read the saved file just now, so nothing was changed. Try again in a moment.")
            park(m.raw)   // the file that won't open is kept, byte for byte, before anything replaces it
        }
        var base = m.plain
        val (opened, _) = openParked()
        if (opened.isNotEmpty()) {
            // first a write that only merges, then the parked copies go, then the change (see the class doc)
            val folded = try { merge.merge(base, opened.values.toList()) } catch (e: Exception) { throw Refused("an older copy couldn't be merged (${SecretStore.why(e)}), so nothing was changed") }
            if (folded != null) put(folded)
            for (p in opened.keys) try { disk.delete(p) } catch (_: Exception) {}
            log("$name: ${opened.size} parked cop${if (opened.size == 1) "y" else "ies"} merged back")
            base = folded
        }
        // a change that can't be made (a bug, or saved data in a shape this Atlas doesn't know) changes nothing; its
        // error is reduced to a class name, since a JSON error quotes the text it was reading
        put(try { change(base) } catch (e: Exception) { throw Refused("the saved data couldn't be changed (${SecretStore.why(e)})") })
    }

    private fun put(plain: ByteArray) {
        val sealed = try { box.seal(plain) } catch (e: Exception) { throw Refused("the Android Keystore refused (${SecretStore.why(e)}), so nothing was changed") }
        val back = try { box.open(sealed) } catch (e: Exception) { null }
        if (back == null || !back.contentEquals(plain)) throw Refused("the encrypted copy didn't read back the same, so nothing was changed")
        try { disk.write(name, sealed) } catch (e: Exception) { throw Refused("it couldn't be saved (${SecretStore.why(e)})") }
    }

    private fun park(raw: ByteArray) {
        val existing = parked()
        if (existing.any { p -> try { disk.read(p)?.contentEquals(raw) == true } catch (_: Exception) { false } }) return   // already kept
        var t = now()
        while ("$PARKED_DIR/$name.$t" in existing) t++
        try { disk.write("$PARKED_DIR/$name.$t", raw) }
        catch (e: Exception) { throw Refused("Atlas couldn't keep a copy of what it couldn't unlock (${SecretStore.why(e)}), so nothing was changed") }
        log("$name: a file that couldn't be unlocked was kept aside")
    }
}

/**
 * How each store merges a parked copy back. Pure JSON; the main file always wins. Text that doesn't parse throws (so
 * nothing is merged or deleted) instead of being skipped: skipping the main file would merge it away.
 */
object StoreMerge {
    /** vault.enc: a JSON array of entries with an "id". The main file's entry wins, then the newest parked copy's. */
    fun byId(main: ByteArray?, parked: List<ByteArray>): ByteArray? {
        if (main == null && parked.isEmpty()) return null
        val out = LinkedHashMap<String, JSONObject>()
        for (src in listOfNotNull(main) + parked) {
            val a = JSONArray(String(src, Charsets.UTF_8))
            for (i in 0 until a.length()) { val o = a.optJSONObject(i) ?: continue; val id = o.optString("id"); if (id.isNotEmpty() && id !in out) out[id] = o }
        }
        return JSONArray().apply { out.values.forEach { put(it) } }.toString().toByteArray(Charsets.UTF_8)
    }

    /**
     * connections.enc (server or API name → headers) and trading-keys.enc (account id → keys): a JSON object. The main
     * file's names win; a parked name comes back only if [keep] says it still exists (a connection or account removed
     * meanwhile stays removed).
     */
    fun byName(main: ByteArray?, parked: List<ByteArray>, keep: (String) -> Boolean): ByteArray? {
        if (main == null && parked.isEmpty()) return null
        val out = main?.let { JSONObject(String(it, Charsets.UTF_8)) } ?: JSONObject()
        for (p in parked) {
            val o = JSONObject(String(p, Charsets.UTF_8))
            for (k in o.keys()) if (!out.has(k) && keep(k)) out.put(k, o.get(k))
        }
        return out.toString().toByteArray(Charsets.UTF_8)
    }
}

/** The vault's entries (JSON objects with an "id") in a [SealedFile] built with [StoreMerge.byId]. */
class VaultBook(private val file: SealedFile) {
    /** Why some entries couldn't be shown just now (null when all opened), as of the last read. */
    @Volatile var problem: String? = null; private set

    fun all(): List<JSONObject> {
        val v = file.read()
        return try { parse(v.plain).also { problem = v.problem } } catch (e: Exception) { problem = "what was saved couldn't be read (${SecretStore.why(e)})"; emptyList() }
    }

    fun save(entry: JSONObject) = file.update { cur ->
        val list = parse(cur).toMutableList()
        val i = list.indexOfFirst { it.optString("id") == entry.optString("id") }
        if (i >= 0) list[i] = entry else list.add(entry)
        bytes(list)
    }

    fun delete(id: String) = file.update { cur -> bytes(parse(cur).filter { it.optString("id") != id }) }

    private fun parse(b: ByteArray?): List<JSONObject> {
        val a = b?.let { JSONArray(String(it, Charsets.UTF_8)) } ?: return emptyList()
        return List(a.length()) { a.getJSONObject(it) }
    }
    private fun bytes(list: List<JSONObject>) = JSONArray().apply { list.forEach { put(it) } }.toString().toByteArray(Charsets.UTF_8)
}

/**
 * A JSON object of name → JSON object in a [SealedFile] built with [StoreMerge.byName]: connections.enc (name →
 * headers) and trading-keys.enc (account id → keys). Kept in memory once it reads cleanly; while something can't be
 * opened, every [all] tries again.
 */
class NamedBook(private val file: SealedFile) {
    @Volatile private var cache: Map<String, JSONObject>? = null
    /** Bumped around every write: a read that overlapped a write is used but not kept, so a stale read never sticks. */
    private val writes = java.util.concurrent.atomic.AtomicLong()
    /** Why some values couldn't be shown just now (null when all opened), as of the last read. */
    @Volatile var problem: String? = null; private set

    fun all(): Map<String, JSONObject> {
        cache?.let { return it }
        val w = writes.get()
        val v = file.read()
        val m = try { parse(v.plain) } catch (e: Exception) { problem = "what was saved couldn't be read (${SecretStore.why(e)})"; return emptyMap() }
        problem = v.problem
        if (v.problem == null && writes.get() == w) cache = m
        return m
    }

    fun get(name: String): JSONObject? = all()[name]

    fun put(name: String, value: JSONObject) = write { cur -> parseObject(cur).put(name, value) }

    fun remove(name: String) = write { cur -> parseObject(cur).apply { remove(name) } }

    private fun write(change: (ByteArray?) -> JSONObject) {
        writes.incrementAndGet(); cache = null
        try { file.update { cur -> change(cur).toString().toByteArray(Charsets.UTF_8) } } finally { writes.incrementAndGet(); cache = null }
    }

    private fun parseObject(b: ByteArray?): JSONObject = b?.let { JSONObject(String(it, Charsets.UTF_8)) } ?: JSONObject()
    private fun parse(b: ByteArray?): Map<String, JSONObject> {
        val o = parseObject(b)
        return o.keys().asSequence().mapNotNull { k -> o.optJSONObject(k)?.let { k to it } }.toMap()
    }
}
