package com.anjy.atlas

import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.AtomicFile
import java.io.File
import java.security.KeyStore
import java.security.SecureRandom
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey

/**
 * The Android Keystore, as [KeyRing] needs it: the one place on the phone that looks up and makes Keystore keys.
 * Secrets.kt (AI keys, the link code) and the other secure stores (Vault, Connections, Trading, Email: SealedFile.kt)
 * all go through it, each in its own alias family ([StoreKeys.Scoped]).
 *
 * - [find] uses `getKey`, which answers null only when the Keystore has no such key and throws on any other error.
 *   `getEntry` and `containsAlias` answer "none" during any keystore2 error (Android 12+), so they're never used to
 *   decide anything (review R1 of 0.12.1).
 * - [make] is only ever called by [KeyRing], with a brand-new alias ([newAlias]), so it can't replace a key.
 * - [aliases] may come back short after an error (keystore2's list swallows it). KeyRing never picks a name to make
 *   from it, and each store asks for its old alias by name anyway.
 */
object AndroidKeys : KeyRing.Keys<SecretKey> {
    private fun ks() = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
    override fun aliases(): List<String> = ks().aliases().toList()
    override fun find(alias: String): SecretKey? = ks().getKey(alias, null) as? SecretKey
    override fun make(alias: String): SecretKey {
        val g = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        g.init(KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM).setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256).setRandomizedEncryptionRequired(true).build())
        return g.generateKey()
    }

    /** A new alias in [prefix]'s family: the time and a random tail, so it never existed before. */
    fun newAlias(prefix: String): String =
        StoreKeys.newAlias(prefix, System.currentTimeMillis(), ByteArray(4).also { SecureRandom().nextBytes(it) })

    /** The cipher of one store: its old alias (asked for by name, never made) and new keys under its prefix. */
    fun box(family: StoreKeys.Family): SecretStore.Box = StoreKeys.box(this, family) { newAlias(family.prefix) }
}

/** The app's files folder for [SealedFile]: each write is an AtomicFile write (a crash leaves the old bytes or the new). */
class FilesDisk(private val root: File) : SealedFile.Disk {
    private fun af(path: String) = AtomicFile(File(root, path))
    // there's a file when its base exists, or only AtomicFile's legacy backup "<name>.bak" (readFully puts that back)
    override fun read(path: String): ByteArray? = af(path).let { if (it.baseFile.exists() || File(it.baseFile.path + ".bak").exists() || listed(it.baseFile)) it.readFully() else null }
    /** exists() also says no on an I/O error: only the folder's own list can say a file isn't there. Throws when that can't be read (R13). */
    private fun listed(f: File): Boolean {
        val dir = f.parentFile ?: return false
        val names = dir.list() ?: if (dir == root || dir.exists()) throw java.io.IOException("the folder couldn't be listed") else return false
        return f.name in names
    }
    override fun write(path: String, bytes: ByteArray) {
        val f = af(path)
        f.baseFile.parentFile?.mkdirs()
        val out = f.startWrite()
        try { out.write(bytes); f.finishWrite(out) } catch (e: Exception) { f.failWrite(out); throw e }
    }
    override fun delete(path: String) = af(path).delete()
    override fun list(dir: String): List<String> = File(root, dir).list()?.toList() ?: emptyList()
}
