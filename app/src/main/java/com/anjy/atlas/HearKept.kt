package com.anjy.atlas

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.util.Log
import java.io.File
import java.nio.ByteBuffer
import java.security.SecureRandom
import javax.crypto.Cipher
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.SecretKeySpec

/** What was recorded: 16 kHz mono 16-bit sound, which 20 ms frames were voice, and how much voice there was. */
class Recording(val pcm: ByteArray, val loud: BooleanArray, val speechMs: Int) {
    val seconds: Int get() = loud.size * Speech.FRAME_MS / 1000
    fun bytes(): ByteArray = ByteBuffer.allocate(8 + loud.size + pcm.size).putInt(speechMs).putInt(loud.size)
        .put(ByteArray(loud.size) { if (loud[it]) 1 else 0 }).put(pcm).array()
    companion object {
        fun of(b: ByteArray): Recording {
            val r = ByteBuffer.wrap(b); val ms = r.getInt(); val n = r.getInt()
            require(n >= 0 && n <= r.remaining())
            val loud = ByteArray(n).also { r.get(it) }
            return Recording(ByteArray(r.remaining()).also { r.get(it) }, BooleanArray(n) { loud[it].toInt() == 1 }, ms)
        }
    }
}

/**
 * Recordings no speech service could write down, as encrypted files in a folder only Atlas can open (no Android here,
 * so the JVM tests run it). Each file has a random AES-256-GCM key of its own, and only that small key is sealed by
 * [box] (the Android Keystore), which would take many seconds over ten minutes of sound. The name holds the time and
 * the length, never a word.
 */
class KeptFiles(private val dir: File, private val box: () -> SecretStore.Box, private val now: () -> Long = System::currentTimeMillis) {
    class Item(val id: String, val at: Long, val seconds: Int)
    private val name = Regex("""kept-(\d+)-(\d+)\.bin""")

    fun keep(r: Recording): Item {
        dir.mkdirs(); var at = now(); while (list().any { it.at == at }) at++
        val key = ByteArray(32).also { SecureRandom().nextBytes(it) }
        val c = Cipher.getInstance("AES/GCM/NoPadding").apply { init(Cipher.ENCRYPT_MODE, SecretKeySpec(key, "AES")) }
        val sealedKey = box().seal(key)
        val f = File(dir, "kept-$at-${r.seconds}.bin"); val tmp = File(dir, f.name + ".tmp")
        try {
            tmp.outputStream().use { o -> o.write(ByteBuffer.allocate(4).putInt(sealedKey.size).array()); o.write(sealedKey); o.write(c.iv); o.write(c.doFinal(r.bytes())) }
            check(tmp.renameTo(f)) { "couldn't be saved" }
        } finally { tmp.delete() }
        list().dropLast(MOST).forEach { drop(it.id) }
        return Item(f.name, at, r.seconds)
    }
    /** What's kept, oldest first. Anything older than [KEEP_MS] is deleted here, unread. */
    fun list(): List<Item> = (dir.listFiles() ?: emptyArray()).mapNotNull { f ->
        val m = name.matchEntire(f.name); val at = m?.groupValues?.get(1)?.toLongOrNull()
        if (m == null || at == null || now() - at !in -60_000L until KEEP_MS) { f.delete(); null } else Item(f.name, at, m.groupValues[2].toInt())
    }.sortedBy { it.at }
    fun open(id: String): Recording? {
        if (list().none { it.id == id }) return null
        val r = ByteBuffer.wrap(File(dir, id).readBytes())
        val key = box().open(ByteArray(r.getInt()).also { r.get(it) }); val iv = ByteArray(12).also { r.get(it) }
        val c = Cipher.getInstance("AES/GCM/NoPadding").apply { init(Cipher.DECRYPT_MODE, SecretKeySpec(key, "AES"), GCMParameterSpec(128, iv)) }
        return Recording.of(c.doFinal(r.array(), r.position(), r.remaining()))
    }
    fun drop(id: String) { if (name.matches(id)) File(dir, id).delete() }

    companion object { const val KEEP_MS = 30 * 60_000L; const val MOST = 3 }
}

/**
 * Kept recordings on this phone (board item R22): so he needn't say it again. The PC's copy is hearkept.js. One goes
 * when it has been written down, when he deletes it, or after 30 minutes (if Atlas isn't running then, the moment it
 * next starts). It's never logged, backed up or synced. A notification opens the choice: Try Again or Delete.
 * What it says counts as unsure ([HearSure]): a "yes" said earlier never approves anything later.
 */
object HearKept {
    private const val TAG = "AtlasHear"
    private const val CH = "hearing_kept"
    private const val NOTE = 7322
    private const val PREFIX = "atlas_hearing_k"
    /** In MainActivity's intent: open the choice. */
    const val EXTRA = "kept"
    private val main by lazy { android.os.Handler(android.os.Looper.getMainLooper()) }

    private fun files(ctx: Context) = KeptFiles(File(ctx.noBackupFilesDir, "hearing"), { RingBox(StoreKeys.ring(AndroidKeys, PREFIX, null) { AndroidKeys.newAlias(PREFIX) }) })

    /** Keeps [r]; false when the phone wouldn't (then he's told to say it again). */
    @Synchronized fun keep(ctx: Context, r: Recording): Boolean {
        val app = ctx.applicationContext
        try { files(app).keep(r) } catch (e: Throwable) { Log.w(TAG, "a recording couldn't be kept (${e.javaClass.simpleName})"); return false }
        main.postDelayed({ sweep(app) }, KeptFiles.KEEP_MS + 1000)
        note(app)
        return true
    }
    @Synchronized fun latest(ctx: Context): KeptFiles.Item? = files(ctx).list().lastOrNull()
    @Synchronized fun open(ctx: Context, id: String): Recording? = files(ctx).open(id)
    @Synchronized fun drop(ctx: Context, id: String) { files(ctx).drop(id); sweep(ctx) }
    /** Old ones go (also run when Atlas starts), and the notification with the last one. */
    @Synchronized fun sweep(ctx: Context) {
        if (files(ctx).list().isEmpty()) try { ctx.getSystemService(NotificationManager::class.java).cancel(NOTE) } catch (_: Exception) {}
    }

    private fun note(app: Context) {
        val nm = app.getSystemService(NotificationManager::class.java)
        try {
            nm.createNotificationChannel(NotificationChannel(CH, "What You Said, Kept", NotificationManager.IMPORTANCE_LOW).apply { description = "When Atlas couldn't write down what you said and kept the recording for 30 minutes" })
            val open = PendingIntent.getActivity(app, NOTE, Intent(app, MainActivity::class.java).putExtra(EXTRA, true).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_SINGLE_TOP),
                PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
            nm.notify(NOTE, Notification.Builder(app, CH).setSmallIcon(R.drawable.ic_stat).setContentTitle("I kept what you said")
                .setContentText("Tap to try again or delete it. It goes by itself in 30 minutes.").setContentIntent(open).setAutoCancel(false).setTimeoutAfter(KeptFiles.KEEP_MS).build())
        } catch (e: Exception) { Log.w(TAG, "notify", e) }
    }

    private fun long(s: Int) = "${s / 60}:${"%02d".format(s % 60)}"
    /** The choice, in the app: Try Again writes it down and sends it, Delete removes it, closing the sheet leaves it for later. */
    internal fun offer(a: MainActivity, send: (String) -> Unit) {
        val k = latest(a) ?: return
        val app = a.applicationContext
        a.sheet(null, "I Kept What You Said", "I couldn't write down the last thing you said (${long(k.seconds)}). The recording is encrypted on this phone, and goes by itself after 30 minutes.",
            primaryLabel = "Try Again", onPrimary = {
                a.showBanner("Writing it down…")
                Thread({
                    val got = try { Result.success(Hear.retryKept(app, k.id)) } catch (e: Exception) { Result.failure(e) }
                    main.post {
                        val words = got.getOrNull()
                        when {
                            !words.isNullOrBlank() -> if (a.isDestroyed) Conversation.send(app, words, spoken = true) else send(words)
                            a.isDestroyed -> Unit
                            got.isFailure -> a.showBanner("That didn't work yet. The recording is still kept: try again in a moment.")
                            else -> a.showBanner("There were no words in that recording.")
                        }
                    }
                }, "atlas-ears-again").start()
            },
            secondaryLabel = "Delete", onSecondary = { drop(app, k.id) })
    }
}
