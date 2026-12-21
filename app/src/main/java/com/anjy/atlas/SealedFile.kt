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
 * TODAY'S BEHAVIOUR (the red proof commit only): the key handling and file handling Email.kt, Connections.kt, Vault.kt
 * and Trading.kt had before this fix, moved behind the same interfaces as the fix so the same tests run on both.
 * - Each store looked its key up under one fixed alias and made a new key under that same alias whenever the lookup
 *   answered "none" (getEntry; keystore2 answers "none" during any passing error, and making a key there replaces it).
 * - A file that couldn't be opened read as empty, and the next save replaced it with what was in memory.
 */
object StoreKeys {
    class Family(val prefix: String, val legacy: String)

    val EMAIL = Family("atlas_email_v2_k", "atlas_email_v1")
    val CONNECTIONS = Family("atlas_connections_v2_k", "atlas_connections_v1")
    val VAULT = Family("atlas_vault_v2_k", "atlas_vault_v1")
    val TRADING = Family("atlas_trading_v2_k", "atlas_trading")
    val ALL = listOf(EMAIL, CONNECTIONS, VAULT, TRADING)

    class Scoped<K>(private val keys: KeyRing.Keys<K>, val prefix: String, val legacy: String?) : KeyRing.Keys<K> {
        override fun aliases(): List<String> = keys.aliases().filter { it.startsWith(prefix) } + listOfNotNull(legacy)
        override fun find(alias: String): K? = keys.find(alias)
        override fun make(alias: String): K = keys.make(alias)
    }

    fun newAlias(prefix: String, nowMs: Long, random: ByteArray): String =
        prefix + "%013d".format(nowMs) + "_" + random.joinToString("") { "%02x".format(it) }

    fun <K> ring(keys: KeyRing.Keys<K>, prefix: String, legacy: String?, newAlias: () -> String): KeyRing<K> =
        KeyRing(Scoped(keys, prefix, legacy), newAlias)

    /** Today: the store's one alias; the key looked up there, and made there when the lookup says none. */
    fun box(keys: KeyRing.Keys<javax.crypto.SecretKey>, family: Family, newAlias: () -> String): SecretStore.Box = LegacyBox(keys, family.legacy)

    class LegacyBox(private val keys: KeyRing.Keys<javax.crypto.SecretKey>, private val alias: String) : SecretStore.Box {
        private fun key(): javax.crypto.SecretKey = keys.find(alias) ?: keys.make(alias)
        override fun seal(plain: ByteArray): ByteArray {
            val c = javax.crypto.Cipher.getInstance("AES/GCM/NoPadding").apply { init(javax.crypto.Cipher.ENCRYPT_MODE, key()) }
            return c.iv + c.doFinal(plain)
        }
        override fun open(sealed: ByteArray): ByteArray {
            val c = javax.crypto.Cipher.getInstance("AES/GCM/NoPadding").apply { init(javax.crypto.Cipher.DECRYPT_MODE, key(), javax.crypto.spec.GCMParameterSpec(128, sealed, 0, 12)) }
            return c.doFinal(sealed, 12, sealed.size - 12)
        }
    }
}

class SealedText(private val box: SecretStore.Box) {
    class Locked(why: String) : Exception(why)
    fun seal(text: String): String = try { Base64.getEncoder().encodeToString(box.seal(text.toByteArray(Charsets.UTF_8))) } catch (e: Exception) { throw Locked(SecretStore.why(e)) }
    fun open(sealed: String): String = try { String(box.open(Base64.getMimeDecoder().decode(sealed)), Charsets.UTF_8) } catch (e: Exception) { throw Locked(SecretStore.why(e)) }
}

class SealedFile(
    private val disk: Disk,
    val name: String,
    private val box: SecretStore.Box,
    private val merge: Merge,
    private val log: (String) -> Unit,
    private val now: () -> Long = System::currentTimeMillis,
) {
    interface Disk {
        fun read(path: String): ByteArray?
        fun write(path: String, bytes: ByteArray)
        fun delete(path: String)
        fun list(dir: String): List<String>
    }
    fun interface Merge { fun merge(main: ByteArray?, parked: List<ByteArray>): ByteArray? }
    class View(val plain: ByteArray?, val problem: String?)
    class Refused(msg: String) : Exception(msg)
    companion object { const val PARKED_DIR = "unopened" }

    /** Today: open once; anything that fails reads as nothing saved. */
    @Synchronized fun read(): View = try {
        val raw = disk.read(name)
        if (raw == null || raw.size < 13) View(null, null) else View(box.open(raw), null)
    } catch (e: Exception) { log("$name unreadable (${SecretStore.why(e)})"); View(null, SecretStore.why(e)) }

    /** Today: what's in memory (or nothing, if the file didn't open) is sealed and replaces the file. */
    @Synchronized fun update(change: (ByteArray?) -> ByteArray) {
        val next = change(read().plain)
        val sealed = try { box.seal(next) } catch (e: Exception) { throw Refused(SecretStore.why(e)) }
        disk.write(name, sealed)
    }
}

object StoreMerge {
    fun byId(main: ByteArray?, parked: List<ByteArray>): ByteArray? = main
    fun byName(main: ByteArray?, parked: List<ByteArray>, keep: (String) -> Boolean): ByteArray? = main
}

/** Today's Vault.all/save/delete: all() is empty when the file doesn't open, and save/delete write all() back. */
class VaultBook(private val file: SealedFile) {
    @Volatile var problem: String? = null; private set
    fun all(): List<JSONObject> { val v = file.read(); problem = v.problem; return try { parse(v.plain) } catch (_: Exception) { emptyList() } }
    fun save(entry: JSONObject) = file.update { cur ->
        val list = parse(cur).toMutableList()
        val i = list.indexOfFirst { it.optString("id") == entry.optString("id") }
        if (i >= 0) list[i] = entry else list.add(entry)
        bytes(list)
    }
    fun delete(id: String) = file.update { cur -> bytes(parse(cur).filter { it.optString("id") != id }) }
    private fun parse(b: ByteArray?): List<JSONObject> { val a = b?.let { JSONArray(String(it, Charsets.UTF_8)) } ?: return emptyList(); return List(a.length()) { a.getJSONObject(it) } }
    private fun bytes(list: List<JSONObject>) = JSONArray().apply { list.forEach { put(it) } }.toString().toByteArray(Charsets.UTF_8)
}

/** Today's Connections/Trading secrets: read once and kept in memory (empty if it didn't open); every write saves the whole map. */
class NamedBook(private val file: SealedFile) {
    private var cache: MutableMap<String, JSONObject>? = null
    @Volatile var problem: String? = null; private set
    fun all(): Map<String, JSONObject> = cache ?: run {
        val v = file.read(); problem = v.problem
        val o = try { v.plain?.let { JSONObject(String(it, Charsets.UTF_8)) } } catch (_: Exception) { null } ?: JSONObject()
        o.keys().asSequence().mapNotNull { k -> o.optJSONObject(k)?.let { k to it } }.toMap(LinkedHashMap()).also { cache = it }
    }
    fun get(name: String): JSONObject? = all()[name]
    fun put(name: String, value: JSONObject) { val m = LinkedHashMap(all()); m[name] = value; cache = m; write(m) }
    fun remove(name: String) { val m = LinkedHashMap(all()); m.remove(name); cache = m; write(m) }
    private fun write(m: Map<String, JSONObject>) = file.update { JSONObject().apply { m.forEach { (k, v) -> put(k, v) } }.toString().toByteArray(Charsets.UTF_8) }
}
