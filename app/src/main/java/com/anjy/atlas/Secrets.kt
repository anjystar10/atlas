package com.anjy.atlas

import android.content.Context
import android.os.Looper
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Log
import java.security.KeyStore
import java.security.SecureRandom
import java.util.concurrent.Executor
import java.util.concurrent.Executors
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey

/**
 * Secrets at rest on the phone (roadmap M1, Atlas 0.12.1): the AI key pools ("keys_gemini", …, ElevenLabs' too), the
 * sync code ("sync_code", which every synced record's encryption key comes from), and Share My AI Keys' own bookkeeping
 * ("keyshare_meta", "keyshare_inbox", which hold keys as well). Until 0.12.1 they sat in plain text in the small settings
 * file (shared_prefs/atlas_ui.xml); now each one is sealed with AES-256-GCM under a key that lives in the Android
 * Keystore. That key is made inside the Keystore and can't be exported: even Atlas only ever asks the Keystore to
 * seal or open with it. A key is only ever made under a brand-new alias ([KeyRing]), never over one that exists, so a
 * passing Keystore error can't replace the key the envelopes depend on.
 *
 * How it fits in:
 * - Callers (Providers, Sync, KeyShare) ask for the same names they always used, through [get] and [put].
 *   [Store.getString] and [Store.putString] send these names here too, so a forgotten call can never write a secret
 *   back into plain text.
 * - Each value is its own envelope in another settings file, shared_prefs/atlas_secrets.xml:
 *   "enc1:" + base64(iv ‖ ciphertext ‖ tag), with a fresh random 12-byte IV for every value. "enc1" is the envelope's
 *   version: a later format would be "enc2", and both could be read side by side. (A value the Keystore refused to
 *   seal is kept there as "raw1:" + the value, replacing its envelope in one write: see SecretStore.)
 * - The first time anything asks in a process (AtlasApp starts that on a background thread at launch), every envelope
 *   is opened once, into memory: the "unlock". After that, reads come from memory and writes are sealed on Secrets' own
 *   thread, so the UI thread doesn't wait on the Keystore in steady state.
 * - Moving a secret out of plain text is crash-safe and runs in this order: encrypt; write the envelope; read it back
 *   and decrypt; compare with the original; only then delete the plain copy. A crash between any two steps leaves a
 *   working copy. If both copies are found, the envelope wins when it opens (GCM's authentication tag proves it is
 *   exactly what was sealed) and the plain copy is deleted; if it doesn't open, the plain copy is the working value
 *   and is moved afresh.
 * - The Keystore refuses, or the check fails: that value stays in plain text (where it was, or as "raw1:" in
 *   atlas_secrets.xml for a later write), Atlas works as before, sealing is tried again at the next start, and
 *   [keysNotice] tells Me → Brain why.
 * - An envelope that won't open later (the Keystore key gone, the value damaged): that secret reads as missing,
 *   [unreadable] says so, and the envelope is kept until that value is written again (the user adds the key, or it's
 *   shared from the other device), so a passing Keystore error can't destroy a key. A plain copy 0.12.0 left beside an
 *   envelope that won't open is neither used nor deleted that run: it may be older than the envelope.
 * - The move skips what isn't worth keeping: an empty key pool ("[]", which 0.12.0 saved for every service it looked
 *   at), and a pre-pool key (key_<id>, gemini_key) whose pool exists, since 0.12.0 already folded it in. Fewer
 *   envelopes, fewer Keystore calls at every start.
 *
 * The rules live in [SecretStore], which knows nothing about Android, so the JVM unit tests (SecretsTest) run them with a
 * stand-in cipher and stand-in files. The Rust core never sees the Keystore key: this is Android platform glue and stays
 * Kotlin. Nothing here logs a value: log lines carry counts, milliseconds and exception class names only.
 */
object Secrets {
    private const val TAG = "AtlasSecrets"
    /** Every key Secrets makes lives under an alias starting with this, followed by when it was made and a random tail. */
    private const val ALIAS_PREFIX = "atlas_secrets_k"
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

    /** 0.12.0's plain values the move deletes instead of sealing: an empty pool, and a pre-pool key whose pool exists (folded in already). */
    internal fun obsolete(name: String, value: String, exists: (String) -> Boolean): Boolean = when {
        name.startsWith("keys_") -> value.trim() == "[]"
        name.startsWith("key_") -> exists("keys_" + name.removePrefix("key_"))
        name == "gemini_key" -> exists("keys_gemini")
        else -> false
    }

    private val writer: Executor = Executors.newSingleThreadExecutor { r -> Thread(r, "atlas-secrets").apply { isDaemon = true } }
    @Volatile private var store: SecretStore? = null
    private fun store(ctx: Context): SecretStore = store ?: synchronized(this) {
        store ?: ctx.applicationContext.let { app ->
            SecretStore(PrefsKv(app, PLAIN_FILE), PrefsKv(app, FILE), RingBox(ring), ::isSecret, ::obsolete, { Log.i(TAG, it) }, writer)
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
        override fun putRemoving(name: String, value: String, gone: String): Boolean = p.edit().putString(name, value).remove(gone).commit()
        override fun putAll(values: Map<String, String>): Boolean = p.edit().apply { values.forEach { (k, v) -> putString(k, v) } }.commit()
        override fun removeAll(names: Collection<String>): Boolean = p.edit().apply { names.forEach { remove(it) } }.commit()
    }

    /** The Keystore keys, each under its own alias; only [KeyRing] decides when to make one. */
    private val ring = KeyRing(KeystoreKeys) {
        ALIAS_PREFIX + "%013d".format(System.currentTimeMillis()) + "_" + ByteArray(4).also { SecureRandom().nextBytes(it) }.joinToString("") { "%02x".format(it) }
    }

    /** The Android Keystore, as [KeyRing] needs it. */
    private object KeystoreKeys : KeyRing.Keys<SecretKey> {
        private fun ks() = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        override fun aliases(): List<String> = ks().aliases().toList().filter { it.startsWith(ALIAS_PREFIX) }
        // getKey answers null only when the Keystore has no such key, and throws on any other error. (getEntry and
        // containsAlias answer "absent" on any keystore2 error, which is why they aren't used: review R1.)
        override fun find(alias: String): SecretKey? = ks().getKey(alias, null) as? SecretKey
        override fun make(alias: String): SecretKey {
            val g = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
            g.init(KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256).setRandomizedEncryptionRequired(true).build())
            return g.generateKey()
        }
    }
}
