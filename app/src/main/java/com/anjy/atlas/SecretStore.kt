package com.anjy.atlas

import java.util.Base64
import java.util.concurrent.Executor
import javax.crypto.Cipher
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * The rules of Secrets.kt, with no Android in them, so the JVM unit tests (SecretsTest) run them with stand-ins for
 * the Keystore and the two settings files. Secrets.kt is the Android glue around them.
 *
 * Where a secret can be, by name ("keys_gemini", "sync_code", …):
 * - [sealed] (shared_prefs/atlas_secrets.xml) holds each one as "enc1:" + base64(iv ‖ ciphertext ‖ tag), or, if the
 *   Keystore refused when it was last saved, as "raw1:" + the value itself (in plain text, honestly unencoded, so the
 *   secret canary sees it). One name, one value: a write replaces the old one in a single file write, so a crash can
 *   never leave an older copy that wins later. While a "raw1:" value is being sealed, "<name>#next" briefly holds its
 *   new envelope.
 * - [plain] (shared_prefs/atlas_ui.xml) holds only what Atlas 0.12.0 left there, until it's moved. It's never written
 *   again, so anything in [sealed] is newer than it.
 *
 * States of one secret in memory: open (the normal case); kept in plain text ([plainNames], [problem] says why; sealed
 * at the next start if the Keystore works by then); or unreadable (an envelope that wouldn't open: missing to callers,
 * kept on disk until that value is written again). Nothing here throws to the caller, and nothing logs or stores a
 * value anywhere but the two files: reasons are exception class names.
 */
class SecretStore(
    private val plain: Kv,
    private val sealed: Kv,
    private val box: Box,
    private val isSecret: (String) -> Boolean,
    /** Plain values the move deletes instead of sealing (an empty key pool, a pre-pool key whose pool exists). */
    private val obsolete: (name: String, value: String, exists: (String) -> Boolean) -> Boolean,
    private val log: (String) -> Unit,
    private val writer: Executor,
    private val clockNs: () -> Long = System::nanoTime,
) {
    /** A small key-value file. Writes return false when they didn't reach the disk. */
    interface Kv {
        fun all(): Map<String, String>
        fun get(name: String): String?
        fun put(name: String, value: String): Boolean
        fun remove(name: String): Boolean
        /** [name] = [value] and [gone] removed, in one write (both or neither reach the disk). */
        fun putRemoving(name: String, value: String, gone: String): Boolean
        /** Several values put, in one write. */
        fun putAll(values: Map<String, String>): Boolean
        /** Several values removed, in one write. */
        fun removeAll(names: Collection<String>): Boolean
    }

    /** The cipher. [seal] returns iv ‖ ciphertext ‖ tag; [open] takes the same and throws if it can't be opened. */
    interface Box {
        fun seal(plain: ByteArray): ByteArray
        fun open(sealed: ByteArray): ByteArray
    }

    companion object {
        const val PREFIX = "enc1:"
        const val RAW = "raw1:"
        const val NEXT = "#next"
        const val IV_BYTES = 12
        fun envelope(sealed: ByteArray): String = PREFIX + Base64.getEncoder().encodeToString(sealed)
        fun bytes(envelope: String): ByteArray {
            require(envelope.startsWith(PREFIX)) { "not an enc1 envelope" }
            return Base64.getDecoder().decode(envelope.substring(PREFIX.length))
        }
        /** What went wrong, safe to show and log: the exception's class name, never its message (which could quote data). */
        fun why(e: Throwable): String = e.javaClass.simpleName.ifEmpty { "error" }
        private fun refused(e: Throwable) = "the Android Keystore refused (${why(e)})"
    }

    private val lock = Object()
    private val cache = HashMap<String, String>()
    private val unreadable = HashMap<String, String>()   // name → why its envelope didn't open
    private val inPlain = LinkedHashMap<String, String>() // name → why it's kept in plain text
    private val pending = HashSet<String>()              // names waiting for the writer
    @Volatile var unlocked = false; private set
    /** Why secrets are in plain text on this device (null when every secret is sealed). */
    @Volatile var problem: String? = null; private set
    /** How long the unlock took, how many envelopes it opened, and how many secrets it moved out of plain text. */
    @Volatile var unlockMs = -1L; private set
    @Volatile var opened = 0; private set
    @Volatile var moved = 0; private set

    fun unlock() { synchronized(lock) { if (!unlocked) unlockNow() } }

    fun get(name: String): String? = synchronized(lock) { ensure(); cache[name] }
    fun unreadable(name: String): Boolean = synchronized(lock) { ensure(); name in unreadable }
    fun unreadableNames(): Set<String> = synchronized(lock) { ensure(); unreadable.keys.toSet() }
    fun plainNames(): Set<String> = synchronized(lock) { ensure(); inPlain.keys.toSet() }

    /** Saves [value] under [name]: in memory at once, sealed and written by the writer thread. Replaces an unreadable envelope. */
    fun put(name: String, value: String) {
        val enqueue = synchronized(lock) {
            ensure()
            if (cache[name] == value && name !in unreadable) return
            cache[name] = value; unreadable.remove(name)
            pending.add(name)
        }
        if (enqueue) writer.execute { persist(name) }
    }

    /** Deletes [name] everywhere (every copy, readable or not). */
    fun remove(name: String) {
        val enqueue = synchronized(lock) {
            ensure()
            if (name !in cache && name !in unreadable) return
            cache.remove(name); unreadable.remove(name)
            pending.add(name)
        }
        if (enqueue) writer.execute { persist(name) }
    }

    private fun ensure() { if (!unlocked) unlockNow() }
    private fun setProblem() { problem = inPlain.values.firstOrNull() }

    private fun unlockNow() {
        try { unlockSteps() } catch (e: Exception) {
            // never expected (every step handles its own failures), but an unlock must never crash Atlas or lose a key:
            // whatever 0.12.0 left in plain text is used as it is, nothing more is deleted, and the next start tries again
            for ((name, value) in try { plain.all() } catch (_: Exception) { emptyMap() }) if (isSecret(name) && name !in cache) {
                cache[name] = value; unreadable.remove(name); inPlain[name] = "an unexpected error (${why(e)})"
            }
            setProblem()
            unlocked = true
            log("the unlock stopped early (${why(e)}); plain-text values used as they are")
        }
    }

    private fun unlockSteps() {
        val t0 = clockNs()
        // 0. a "#next" left by a sealing a crash interrupted: its value is still in "<name>" as raw1, so it's done again
        for (n in sealed.all().keys) if (n.endsWith(NEXT)) sealed.remove(n)
        // 1. atlas_secrets: every envelope opened once (a second try first, in case the Keystore only hiccupped), and
        //    every value kept in plain text taken as it is
        val raws = mutableListOf<String>()
        for ((name, v) in sealed.all()) {
            if (name.endsWith(NEXT)) continue
            if (v.startsWith(RAW)) { cache[name] = v.removePrefix(RAW); inPlain[name] = "the Android Keystore refused when it was saved"; raws.add(name); continue }
            val r = openOrWhy(v).let { if (it.first == null) openOrWhy(v) else it }
            if (r.first != null) { cache[name] = r.first!!; opened++ } else unreadable[name] = r.second!!
        }
        // 2. what Atlas 0.12.0 left in plain text in atlas_ui
        val old = plain.all().filterKeys(isSecret)
        val exists: (String) -> Boolean = { it in old || it in cache || it in unreadable }
        val gone = mutableListOf<String>(); val toMove = LinkedHashMap<String, String>()
        var dropped = 0
        for ((name, value) in old) when {
            name in cache -> gone.add(name)              // atlas_secrets holds it already (always newer than 0.12.0's copy): the plain copy goes
            name in unreadable -> {}                     // its envelope won't open this run: neither copy is used or touched; tried again next start
            obsolete(name, value, exists) -> { gone.add(name); dropped++ }   // nothing worth keeping
            else -> toMove[name] = value
        }
        gone.addAll(moveOut(toMove))
        // 5. only now, and in one write (so a crash can't delete a pool and leave the pre-pool key it made obsolete:
        //    review R8): every plain copy that is sealed, already in atlas_secrets, or not worth keeping
        if (gone.isNotEmpty() && !plain.removeAll(gone)) log("plain-text copies couldn't be deleted yet; they go at the next start")
        // 3. values kept in plain text when they were saved: sealed now, if the Keystore works again
        for (name in raws) upgrade(name)
        setProblem()
        unlocked = true
        unlockMs = (clockNs() - t0) / 1_000_000
        log("unlocked: $opened envelopes opened in $unlockMs ms" +
            (if (moved > 0) "; moved $moved out of plain text" else "") +
            (if (dropped > 0) "; $dropped empty or folded plain values deleted" else "") +
            (if (inPlain.isNotEmpty()) "; ${inPlain.size} kept in plain text (${problem ?: "unknown"})" else "") +
            (if (unreadable.isNotEmpty()) "; ${unreadable.size} couldn't be opened (${unreadable.values.toSet().joinToString()})" else ""))
    }

    /**
     * Moves 0.12.0's plain-text secrets into atlas_secrets, each in this order: encrypt; write the envelope; read it back
     * and decrypt; compare. Returns the names whose plain copy may now be deleted (step 5, done by the caller). A value
     * that fails a step stays where it is in plain text (and works); the move is tried again at the next start.
     */
    private fun moveOut(values: Map<String, String>): List<String> {
        val envs = LinkedHashMap<String, String>()
        for ((name, value) in values) {
            cache[name] = value
            try { envs[name] = envelope(box.seal(value.toByteArray(Charsets.UTF_8))) }        // 1. encrypt
            catch (e: Exception) { inPlain[name] = refused(e) }
        }
        if (envs.isEmpty()) return emptyList()
        if (!sealed.putAll(envs)) { envs.keys.forEach { inPlain[it] = "the encrypted copy couldn't be saved" }; return emptyList() }   // 2. write them
        val ok = envs.keys.filter { name -> sealed.get(name)?.let { openOrWhy(it).first } == values[name] }   // 3. read back, decrypt; 4. compare
        val bad = envs.keys - ok.toSet()
        if (bad.isNotEmpty()) { sealed.removeAll(bad); bad.forEach { inPlain[it] = "the encrypted copy didn't read back the same" } }
        moved += ok.size
        return ok
    }

    /** Seals a value that was kept in plain text (raw1), in the same order: the new envelope waits beside it until checked. */
    private fun upgrade(name: String) {
        val value = cache[name] ?: return
        val env = try { envelope(box.seal(value.toByteArray(Charsets.UTF_8))) } catch (e: Exception) { inPlain[name] = refused(e); return }
        if (!sealed.put(name + NEXT, env)) return
        val back = sealed.get(name + NEXT)?.let { openOrWhy(it).first }
        if (back != value) { sealed.remove(name + NEXT); inPlain[name] = "the encrypted copy didn't read back the same"; return }
        if (sealed.putRemoving(name, env, name + NEXT)) { inPlain.remove(name); moved++ }   // the plain value is replaced only now
    }

    private fun openOrWhy(env: String): Pair<String?, String?> = try {
        String(box.open(bytes(env)), Charsets.UTF_8) to null
    } catch (e: Exception) { null to why(e) }

    /**
     * The writer: puts the newest value of [name] on disk in one write of atlas_secrets: sealed and checked if the
     * Keystore allows, else kept in plain text there (raw1). Either way it replaces whatever that name held before, so
     * no older copy can outlive it; 0.12.0's plain copy, if one is left, goes after.
     */
    private fun persist(name: String) {
        val value = synchronized(lock) { pending.remove(name); cache[name] }
        if (value == null) {
            sealed.remove(name); plain.remove(name)
            synchronized(lock) { inPlain.remove(name); setProblem() }
            return
        }
        var failed: String? = null
        val env = try { envelope(box.seal(value.toByteArray(Charsets.UTF_8))) } catch (e: Exception) { failed = refused(e); null }
        if (env != null) {
            if (!sealed.put(name, env)) failed = "the encrypted copy couldn't be saved"
            else if (sealed.get(name)?.let { openOrWhy(it).first } != value) failed = "the encrypted copy didn't read back the same"
        }
        if (failed != null) sealed.put(name, RAW + value)     // kept in plain text, replacing the envelope in the same write
        plain.remove(name)
        synchronized(lock) { if (failed != null) inPlain[name] = failed else inPlain.remove(name); setProblem() }
        if (failed != null) log("a secret was kept in plain text: $failed")
    }
}

/**
 * The Keystore keys Secrets seals and opens with, as rules the JVM tests can run ([Keys] stands in for the Keystore).
 *
 * A key is only ever made under a brand-new alias ([newAlias]: "atlas_secrets_k<time>_<random>"), never under one that
 * exists or once existed. So even if the Keystore wrongly answers "there's no key" during a passing error, the worst a
 * seal can do is add a second key; it can never replace the key older envelopes were sealed with (review R1: on
 * keystore2, getEntry and containsAlias answer "absent" on any error). Opening tries every key, newest first, so after
 * such an error both old and new envelopes open again.
 */
class KeyRing<K>(private val keys: Keys<K>, private val newAlias: () -> String) {
    interface Keys<K> {
        /** Our aliases, as the Keystore lists them (on an error the list may be short: it's never used to pick a name to make). */
        fun aliases(): List<String>
        /** The key under [alias]: null only when the Keystore says it has none; any other error is thrown. */
        fun find(alias: String): K?
        /** A new key under [alias], a name never used before. */
        fun make(alias: String): K
    }

    @Volatile private var known: List<K>? = null   // newest first; kept for the run once read without an error

    /** Every key to open with, newest first. Throws when none could be read because of an error (not an absence). */
    fun all(): List<K> {
        known?.let { return it }
        synchronized(this) {
            known?.let { return it }
            var error: Exception? = null
            val found = keys.aliases().sortedDescending().mapNotNull { a -> try { keys.find(a) } catch (e: Exception) { error = e; null } }
            if (error == null) known = found
            else if (found.isEmpty()) throw error!!
            return found
        }
    }

    /** The key to seal with: the newest there is; when there's none at all (and no error), a new one under a new alias. */
    fun sealing(): K {
        all().firstOrNull()?.let { return it }
        synchronized(this) {
            known?.firstOrNull()?.let { return it }
            val k = keys.make(newAlias())
            known = listOf(k) + (known ?: emptyList())
            return k
        }
    }
}

/** AES-256-GCM over a [KeyRing]: a fresh random 12-byte IV per seal; opening tries the ring's keys, newest first. */
class RingBox(private val ring: KeyRing<SecretKey>) : SecretStore.Box {
    override fun seal(plain: ByteArray): ByteArray {
        // no IV is passed in: the cipher (the Keystore on the phone) picks a fresh random one for every seal
        val c = Cipher.getInstance("AES/GCM/NoPadding").apply { init(Cipher.ENCRYPT_MODE, ring.sealing()) }
        val iv = c.iv
        check(iv != null && iv.size == SecretStore.IV_BYTES) { "unexpected IV size" }
        return iv + c.doFinal(plain)
    }

    override fun open(sealed: ByteArray): ByteArray {
        require(sealed.size >= SecretStore.IV_BYTES + 16) { "too short to be an envelope" }
        var last: Exception? = null
        for (k in ring.all()) {
            try {
                val c = Cipher.getInstance("AES/GCM/NoPadding")
                c.init(Cipher.DECRYPT_MODE, k, GCMParameterSpec(128, sealed, 0, SecretStore.IV_BYTES))
                return c.doFinal(sealed, SecretStore.IV_BYTES, sealed.size - SecretStore.IV_BYTES)
            } catch (e: Exception) { last = e }
        }
        throw last ?: IllegalStateException("no key to open with")
    }
}
