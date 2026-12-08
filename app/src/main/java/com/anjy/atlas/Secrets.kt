package com.anjy.atlas

import android.content.Context
import android.os.Looper
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Log
import java.security.KeyStore
import java.util.Base64
import java.util.concurrent.Executor
import java.util.concurrent.Executors
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * Secrets at rest on the phone (roadmap M1, Atlas 0.12.1): the AI key pools ("keys_gemini", …, ElevenLabs' too), the
 * sync code ("sync_code", which every synced record's encryption key comes from), and Share My AI Keys' own bookkeeping
 * ("keyshare_meta", "keyshare_inbox", which hold keys as well). Until 0.12.1 they sat in plain text in the small settings
 * file (shared_prefs/atlas_ui.xml); now each one is sealed with AES-256-GCM under a key that lives in the Android
 * Keystore. That key is made inside the Keystore and can't be exported: even Atlas only ever asks the Keystore to
 * seal or open with it.
 *
 * How it fits in:
 * - Callers (Providers, Sync, KeyShare) ask for the same names they always used, through [get] and [put].
 *   [Store.getString] and [Store.putString] send these names here too, so a forgotten call can never write a secret
 *   back into plain text.
 * - Each value is its own envelope in another settings file, shared_prefs/atlas_secrets.xml:
 *   "enc1:" + base64(iv ‖ ciphertext ‖ tag), with a fresh random 12-byte IV for every value. "enc1" is the envelope's
 *   version: a later format would be "enc2", and both could be read side by side.
 * - The first time anything asks in a process (AtlasApp starts that on a background thread at launch), every envelope
 *   is opened once, into memory: the "unlock". After that, reads come from memory and writes are sealed on Secrets' own
 *   thread, so the UI thread doesn't wait on the Keystore in steady state.
 * - Moving a secret out of plain text is crash-safe and runs in this order: encrypt; write the envelope; read it back
 *   and decrypt; compare with the original; only then delete the plain copy. A crash between any two steps leaves a
 *   working copy. If both copies are found, the envelope wins when it opens (GCM's authentication tag proves it is
 *   exactly what was sealed) and the plain copy is deleted; if it doesn't open, the plain copy is the working value
 *   and is moved afresh.
 * - The Keystore refuses, or the check fails: that value stays in plain text where it was, Atlas works as before, the
 *   move is tried again at the next start, and [keysNotice] tells Me → Brain why.
 * - An envelope that won't open later (the Keystore key gone, the value damaged): that secret reads as missing,
 *   [unreadable] says so, and the envelope is kept until the user replaces that value, so a passing Keystore error
 *   can't destroy a key.
 *
 * The rules live in [SecretStore], which knows nothing about Android, so the JVM unit tests (SecretsTest) run them with a
 * stand-in cipher and stand-in files. The Rust core never sees the Keystore key: this is Android platform glue and stays
 * Kotlin. Nothing here logs a value: log lines carry counts, milliseconds and exception class names only.
 */
object Secrets {
    private const val TAG = "AtlasSecrets"
    private const val ALIAS = "atlas_secrets_v1"
    /** The settings file that holds the envelopes. */
    const val FILE = "atlas_secrets"
    /** Store's small settings file: where secrets were kept in plain text before 0.12.1. */
    const val PLAIN_FILE = "atlas_ui"

    /** The names in Atlas's small settings that hold a secret. "key_<id>" and "gemini_key" are the single keys saved before key pools. */
    fun isSecret(name: String): Boolean = name == "sync_code" || name.startsWith("keys_") || name.startsWith("key_") ||
        name == "gemini_key" || name == "keyshare_meta" || name == "keyshare_inbox"
    /** A name that holds AI keys (as opposed to the sync code). */
    fun isKeyName(name: String) = isSecret(name) && name != "sync_code"
    /** A key pool of this phone (or a single key from before pools), as opposed to Share My AI Keys' bookkeeping. */
    fun isPoolName(name: String) = name.startsWith("keys_") || name.startsWith("key_") || name == "gemini_key"

    private val writer: Executor = Executors.newSingleThreadExecutor { r -> Thread(r, "atlas-secrets").apply { isDaemon = true } }
    @Volatile private var store: SecretStore? = null
    private fun store(ctx: Context): SecretStore = store ?: synchronized(this) {
        store ?: ctx.applicationContext.let { app ->
            SecretStore(PrefsKv(app, PLAIN_FILE), PrefsKv(app, FILE), KeystoreBox, ::isSecret, { Log.i(TAG, it) }, writer)
        }.also { store = it }
    }

    /** Opens every envelope (and moves any plain-text secret into one). AtlasApp calls it at launch, off the UI thread. */
    fun warmUp(ctx: Context) { store(ctx).unlock() }

    fun get(ctx: Context, name: String): String? = waiting(ctx) { it.get(name) }
    fun put(ctx: Context, name: String, value: String) = waiting(ctx) { it.put(name, value) }
    fun remove(ctx: Context, name: String) = waiting(ctx) { it.remove(name) }
    /** True when [name] has an envelope that couldn't be opened this run (it reads as missing, and is kept). */
    fun unreadable(ctx: Context, name: String): Boolean = waiting(ctx) { it.unreadable(name) }

    /** Me → Brain: one plain line when something is wrong with the saved AI keys, else null. */
    fun keysNotice(ctx: Context): String? = waiting(ctx) { s ->
        when {
            s.unreadableNames().any { isPoolName(it) } -> "Atlas couldn't unlock a saved key; add it again or share it from your other device."
            s.problem != null && s.plainNames().any { isKeyName(it) } -> "Keys aren't encrypted on this device: ${s.problem}. Atlas tries again the next time it starts."
            else -> null
        }
    }
    /** Me → Your Devices: the saved link code is there but couldn't be opened (Atlas reads as not linked meanwhile). */
    fun codeUnreadable(ctx: Context): Boolean = unreadable(ctx, "sync_code")
    /** Me → Your Devices: the link code is kept in plain text, and why (null when it's encrypted or not set). */
    fun codeNotice(ctx: Context): String? = waiting(ctx) { s ->
        if (s.problem != null && "sync_code" in s.plainNames()) "Your link code isn't encrypted on this device: ${s.problem}. Atlas tries again the next time it starts." else null
    }

    /**
     * Runs [block] on the store, unlocking first if no one has. Only the very first call of a process can wait for the
     * Keystore; when that happens on the UI thread, the wait is logged (a count of milliseconds, nothing else).
     */
    private fun <T> waiting(ctx: Context, block: (SecretStore) -> T): T {
        val s = store(ctx)
        if (s.unlocked || Looper.myLooper() != Looper.getMainLooper()) return block(s)
        val t0 = System.nanoTime()
        s.unlock()
        Log.i(TAG, "the UI thread waited ${(System.nanoTime() - t0) / 1_000_000} ms for the first unlock")
        return block(s)
    }

    /** One SharedPreferences file. Writes use commit() (they run on Secrets' own thread or at the unlock, never the UI's). */
    private class PrefsKv(ctx: Context, file: String) : SecretStore.Kv {
        private val p = ctx.getSharedPreferences(file, Context.MODE_PRIVATE)
        override fun all(): Map<String, String> = p.all.mapNotNull { (k, v) -> (v as? String)?.let { k to it } }.toMap()
        override fun get(name: String): String? = p.getString(name, null)
        override fun put(name: String, value: String): Boolean = p.edit().putString(name, value).commit()
        override fun remove(name: String): Boolean = p.edit().remove(name).commit()
    }

    /** AES-256-GCM with a non-exportable Keystore key under its own alias. */
    private object KeystoreBox : SecretStore.Box {
        @Volatile private var key: SecretKey? = null

        /**
         * The Keystore key. Only sealing may make it, and only when there is none at all: never to open with (an
         * envelope opens only with the key that sealed it) and never over one that exists but couldn't be read just
         * now (a passing Keystore error must not replace the key every envelope depends on).
         */
        private fun key(create: Boolean): SecretKey {
            key?.let { return it }
            synchronized(this) {
                key?.let { return it }
                val ks = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
                (ks.getEntry(ALIAS, null) as? KeyStore.SecretKeyEntry)?.secretKey?.let { key = it; return it }
                check(create && !ks.containsAlias(ALIAS)) { "the Keystore key isn't available" }
                val g = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
                g.init(KeyGenParameterSpec.Builder(ALIAS, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                    .setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                    .setKeySize(256).setRandomizedEncryptionRequired(true).build())
                return g.generateKey().also { key = it }
            }
        }

        override fun seal(plain: ByteArray): ByteArray {
            // the Keystore picks a fresh random IV for every seal (randomized encryption is required for this key)
            val c = Cipher.getInstance("AES/GCM/NoPadding").apply { init(Cipher.ENCRYPT_MODE, key(create = true)) }
            val iv = c.iv
            check(iv != null && iv.size == SecretStore.IV_BYTES) { "unexpected IV size" }
            return iv + c.doFinal(plain)
        }

        override fun open(sealed: ByteArray): ByteArray {
            require(sealed.size >= SecretStore.IV_BYTES + 16) { "too short to be an envelope" }
            val c = Cipher.getInstance("AES/GCM/NoPadding")
            c.init(Cipher.DECRYPT_MODE, key(create = false), GCMParameterSpec(128, sealed, 0, SecretStore.IV_BYTES))
            return c.doFinal(sealed, SecretStore.IV_BYTES, sealed.size - SecretStore.IV_BYTES)
        }
    }
}

/**
 * The rules of [Secrets], with no Android in them (so the JVM unit tests run them): two small key-value files ([plain],
 * where secrets used to be; [sealed], the envelopes), a cipher ([box]), and a thread for writes ([writer]).
 *
 * States of one secret: in memory with its envelope (the normal case); in memory and still in plain text (the cipher
 * refused, [problem] says why, the move is retried at the next start); or unreadable (an envelope that wouldn't open:
 * missing to callers, kept on disk until the value is replaced). Nothing here throws to the caller, and nothing logs or
 * stores a value anywhere but the two files: reasons are exception class names.
 */
class SecretStore(
    private val plain: Kv,
    private val sealed: Kv,
    private val box: Box,
    private val isSecret: (String) -> Boolean,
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
    }

    /** The cipher. [seal] returns iv ‖ ciphertext ‖ tag; [open] takes the same and throws if it can't be opened. */
    interface Box {
        fun seal(plain: ByteArray): ByteArray
        fun open(sealed: ByteArray): ByteArray
    }

    companion object {
        const val PREFIX = "enc1:"
        const val IV_BYTES = 12
        fun envelope(sealed: ByteArray): String = PREFIX + Base64.getEncoder().encodeToString(sealed)
        fun bytes(envelope: String): ByteArray {
            require(envelope.startsWith(PREFIX)) { "not an enc1 envelope" }
            return Base64.getDecoder().decode(envelope.substring(PREFIX.length))
        }
        /** What went wrong, safe to show and log: the exception's class name, never its message (which could quote data). */
        fun why(e: Throwable): String = e.javaClass.simpleName.ifEmpty { "error" }
    }

    private val lock = Object()
    private val cache = HashMap<String, String>()
    private val unreadable = HashMap<String, String>()   // name → why its envelope didn't open
    private val inPlain = HashSet<String>()              // names still kept in plain text
    private val pending = HashSet<String>()              // names waiting for the writer
    @Volatile var unlocked = false; private set
    /** Why secrets are in plain text on this device (null when every secret is sealed). */
    @Volatile var problem: String? = null; private set
    /** How long the unlock took, and how many secrets it moved out of plain text. */
    @Volatile var unlockMs = -1L; private set
    @Volatile var moved = 0; private set

    fun unlock() { synchronized(lock) { if (!unlocked) unlockNow() } }

    fun get(name: String): String? = synchronized(lock) { ensure(); cache[name] }
    fun unreadable(name: String): Boolean = synchronized(lock) { ensure(); name in unreadable }
    fun unreadableNames(): Set<String> = synchronized(lock) { ensure(); unreadable.keys.toSet() }
    fun plainNames(): Set<String> = synchronized(lock) { ensure(); inPlain.toSet() }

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

    /** Deletes [name] everywhere (both copies). */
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

    private fun unlockNow() {
        val t0 = clockNs()
        var kept = 0
        // 1. secrets still in plain text (from before 0.12.1, or kept there because the cipher refused): each is moved
        for ((name, value) in plain.all()) if (isSecret(name)) { if (!moveOut(name, value)) kept++ }
        // 2. every other envelope, opened once into memory (a second try first, in case the Keystore only hiccupped)
        for ((name, env) in sealed.all()) {
            if (cache.containsKey(name)) continue
            val r = openOrWhy(env).let { if (it.first == null) openOrWhy(env) else it }
            if (r.first != null) cache[name] = r.first!! else unreadable[name] = r.second!!
        }
        unlocked = true
        unlockMs = (clockNs() - t0) / 1_000_000
        log("unlocked ${cache.size - inPlain.size} secrets in $unlockMs ms" +
            (if (moved > 0) "; moved $moved out of plain text" else "") +
            (if (kept > 0) "; $kept kept in plain text (${problem ?: "unknown"})" else "") +
            (if (unreadable.isNotEmpty()) "; ${unreadable.size} couldn't be opened (${unreadable.values.toSet().joinToString()})" else ""))
    }

    /** Moves one plain-text secret into its envelope. True when it's sealed now (or its envelope already won). */
    private fun moveOut(name: String, value: String): Boolean {
        val old = sealed.get(name)
        if (old != null) {
            val opened = openOrWhy(old).first
            if (opened != null) {
                // both copies: the envelope opened, so it is exactly what was sealed. It wins; the plain copy goes.
                cache[name] = opened
                if (!plain.remove(name)) log("a plain-text copy couldn't be deleted; tried again at the next start")
                return true
            }
            // the envelope doesn't open, but the plain copy is the working value (never older than the envelope): moved afresh
        }
        val failed = sealAndCheck(name, value, old)
        cache[name] = value
        if (failed != null) { inPlain.add(name); problem = failed; return false }
        if (!plain.remove(name)) {                                                             // 5. only then delete the plain copy
            log("a plain-text copy couldn't be deleted; tried again at the next start")
        }
        moved++
        return true
    }

    /**
     * Steps 1–4 of a move: encrypt, write the envelope, read it back and decrypt, compare. Null when the envelope is on
     * disk and checked; else why not (and the envelope that was there before, [previous], is put back).
     */
    private fun sealAndCheck(name: String, value: String, previous: String?): String? {
        val env = try { envelope(box.seal(value.toByteArray(Charsets.UTF_8))) }                    // 1. encrypt
        catch (e: Exception) { return "the Android Keystore refused (${why(e)})" }
        if (!sealed.put(name, env)) return "the encrypted copy couldn't be saved"                   // 2. write the encrypted copy
        val back = sealed.get(name)?.let { openOrWhy(it).first }                                     // 3. read it back and decrypt
        if (back == value) return null                                                                // 4. compare
        if (previous != null) sealed.put(name, previous) else sealed.remove(name)
        return "the encrypted copy didn't read back the same"
    }

    private fun openOrWhy(env: String): Pair<String?, String?> = try {
        String(box.open(bytes(env)), Charsets.UTF_8) to null
    } catch (e: Exception) { null to why(e) }

    /** The writer: puts the newest value of [name] on disk (sealed if it can be, else in plain text, as before 0.12.1). */
    private fun persist(name: String) {
        val value = synchronized(lock) { pending.remove(name); cache[name] }
        if (value == null) {
            sealed.remove(name); plain.remove(name)
            synchronized(lock) { inPlain.remove(name); if (inPlain.isEmpty()) problem = null }
            return
        }
        val failed = sealAndCheck(name, value, sealed.get(name))
        if (failed == null) {
            plain.remove(name)                                // a plain copy from an earlier refusal goes now
            synchronized(lock) { inPlain.remove(name); if (inPlain.isEmpty()) problem = null }
        } else {
            // keep working in plain text; the old envelope is older than this value, so it mustn't win at the next start
            plain.put(name, value); sealed.remove(name)
            synchronized(lock) { inPlain.add(name); problem = failed }
            log("a secret was kept in plain text: $failed")
        }
    }
}
