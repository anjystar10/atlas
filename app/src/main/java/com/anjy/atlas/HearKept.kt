package com.anjy.atlas

import android.app.AlarmManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.util.Log
import org.json.JSONObject
import java.io.File
import java.nio.ByteBuffer
import java.security.SecureRandom
import javax.crypto.Cipher
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.SecretKeySpec

/**
 * What was recorded: 16 kHz mono 16-bit sound, which 20 ms frames were voice, and how much voice there was. [done]:
 * the pieces already written down (by the frame they start at), so trying again doesn't send them a second time.
 */
class Recording(val pcm: ByteArray, val loud: BooleanArray, val speechMs: Int, val done: MutableMap<Int, Speech.Transcript> = mutableMapOf()) {
    /** The laptop doesn't know the language spoken here: it isn't sent this recording's other pieces ([LaptopHear.Unsupported]). */
    @Volatile var notForLaptop = false
    val seconds: Int get() = loud.size * Speech.FRAME_MS / 1000
    fun bytes(): ByteArray {
        val words = JSONObject().apply { done.forEach { (at, t) -> put("$at", JSONObject().put("text", t.text).put("language", t.language ?: JSONObject.NULL).put("unsure", t.unsure).put("trust", t.trust.name)) } }.toString().toByteArray()
        return ByteBuffer.allocate(12 + loud.size + words.size + pcm.size).putInt(speechMs).putInt(loud.size).putInt(words.size)
            .put(ByteArray(loud.size) { if (loud[it]) 1 else 0 }).put(words).put(pcm).array()
    }
    companion object {
        fun of(b: ByteArray): Recording {
            val r = ByteBuffer.wrap(b); val ms = r.getInt(); val n = r.getInt(); val w = r.getInt()
            require(n >= 0 && w >= 0 && n.toLong() + w <= r.remaining())
            val loud = ByteArray(n).also { r.get(it) }
            val words = JSONObject(String(ByteArray(w).also { r.get(it) }))
            val done = words.keys().asSequence().associateTo(mutableMapOf()) { k ->
                val t = words.getJSONObject(k)
                k.toInt() to Speech.Transcript(t.getString("text"), if (t.isNull("language")) null else t.getString("language"), t.getBoolean("unsure"), HearSure.Trust.valueOf(t.getString("trust")))
            }
            return Recording(ByteArray(r.remaining()).also { r.get(it) }, BooleanArray(n) { loud[it].toInt() == 1 }, ms, done)
        }
    }
}

/**
 * Recordings no speech service could write down, as encrypted files in a folder only Atlas can open (no Android here,
 * so the JVM tests run it). Each file has a random AES-256-GCM key of its own, and only that small key is sealed by
 * [box] (the Android Keystore), which would take many seconds over ten minutes of sound. The name holds the time and
 * the length (and "-a" when it was said aside, while Atlas worked), never a word.
 */
class KeptFiles(private val dir: File, private val box: () -> SecretStore.Box, private val now: () -> Long = System::currentTimeMillis) {
    class Item(val id: String, val at: Long, val seconds: Int, val aside: Boolean = false)
    private val name = Regex("""kept-(\d+)-(\d+)(-a)?\.bin""")

    /** [aside]: said while Atlas worked. When there are too many, those go first, so they never push out one that waits for him. */
    fun keep(r: Recording, aside: Boolean = false): Item {
        dir.mkdirs(); var at = now(); while (list().any { it.at == at }) at++
        val id = "kept-$at-${r.seconds}${if (aside) "-a" else ""}.bin"
        write(id, r)
        while (true) { val l = list(); if (l.size <= MOST) break; drop((l.firstOrNull { it.aside } ?: l.first()).id) }
        return Item(id, at, r.seconds, aside)
    }
    /** The same recording with more of its pieces written down. */
    fun keepAgain(id: String, r: Recording) { if (list().any { it.id == id }) write(id, r) }
    private fun write(id: String, r: Recording) {
        val key = ByteArray(32).also { SecureRandom().nextBytes(it) }
        val c = Cipher.getInstance("AES/GCM/NoPadding").apply { init(Cipher.ENCRYPT_MODE, SecretKeySpec(key, "AES")) }
        val sealedKey = box().seal(key)
        val f = File(dir, id); val tmp = File(dir, f.name + ".tmp")
        try {
            tmp.outputStream().use { o -> o.write(ByteBuffer.allocate(4).putInt(sealedKey.size).array()); o.write(sealedKey); o.write(c.iv); o.write(c.doFinal(r.bytes())) }
            check(tmp.renameTo(f)) { "couldn't be saved" }
        } finally { tmp.delete() }
    }
    /** What's kept, oldest first. Anything older than [KEEP_MS] is deleted here, unread. */
    fun list(): List<Item> = (dir.listFiles() ?: emptyArray()).mapNotNull { f ->
        val m = name.matchEntire(f.name); val at = m?.groupValues?.get(1)?.toLongOrNull()
        if (m == null || at == null || now() - at !in -60_000L until KEEP_MS) { f.delete(); null } else Item(f.name, at, m.groupValues[2].toInt(), m.groupValues[3].isNotEmpty())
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
 * when it has been written down, when he deletes it, or after 30 minutes (an alarm, which also counts while the phone
 * sleeps and starts Atlas if it isn't running). It's never logged, backed up or synced. A notification opens the choice: Try Again or Delete.
 * What it says counts as unsure ([HearSure]): a "yes" said earlier never approves anything later.
 */
object HearKept {
    private const val TAG = "AtlasHear"
    private const val CH = "hearing_kept"
    internal const val NOTE = 7322
    private const val PREFIX = "atlas_hearing_k"
    /** In MainActivity's intent: open the choice. */
    const val EXTRA = "kept"
    private val main by lazy { android.os.Handler(android.os.Looper.getMainLooper()) }

    private fun files(ctx: Context) = KeptFiles(File(ctx.noBackupFilesDir, "hearing"), { RingBox(StoreKeys.ring(AndroidKeys, PREFIX, null) { AndroidKeys.newAlias(PREFIX) }) })

    /** Keeps [r]; false when the phone wouldn't (then he's told to say it again). */
    @Synchronized fun keep(ctx: Context, r: Recording, aside: Boolean = false): Boolean {
        val app = ctx.applicationContext
        try { files(app).keep(r, aside) } catch (e: Throwable) { Log.w(TAG, "a recording couldn't be kept (${e.javaClass.simpleName})"); return false }
        later(app, KeptFiles.KEEP_MS + 1000)
        note(app)
        return true
    }
    /** The alarm that deletes what's too old. */
    private fun later(app: Context, ms: Long) = try {
        app.getSystemService(AlarmManager::class.java).setAndAllowWhileIdle(AlarmManager.ELAPSED_REALTIME_WAKEUP, android.os.SystemClock.elapsedRealtime() + ms,
            PendingIntent.getBroadcast(app, NOTE, Intent(app, HearKeptReceiver::class.java), PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE))
    } catch (e: Exception) { Log.w(TAG, "the alarm for a kept recording", e); Unit }
    /** The one to offer first: what he said to Atlas before what was said while it worked. */
    @Synchronized fun latest(ctx: Context): KeptFiles.Item? = files(ctx).list().let { l -> l.lastOrNull { !it.aside } ?: l.lastOrNull() }
    /** A retry failed again: what it did write down stays with the recording. */
    @Synchronized fun keepAgain(ctx: Context, id: String, r: Recording) { try { files(ctx).keepAgain(id, r) } catch (e: Exception) { Log.w(TAG, "a kept recording couldn't be updated (${e.javaClass.simpleName})") } }
    @Synchronized fun open(ctx: Context, id: String): Recording? = files(ctx).open(id)
    @Synchronized fun drop(ctx: Context, id: String) { files(ctx).drop(id); sweep(ctx) }
    /** Old ones go (also run when Atlas starts), and the notification with the last one. */
    @Synchronized fun sweep(ctx: Context) {
        val left = files(ctx).list()
        if (left.isNotEmpty()) later(ctx.applicationContext, (left.first().at + KeptFiles.KEEP_MS - System.currentTimeMillis()).coerceAtLeast(0) + 1000)
        else try { ctx.getSystemService(NotificationManager::class.java).cancel(NOTE) } catch (_: Exception) {}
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
            // it opens by itself: a tap meant for something else, or the AI's own touch, mustn't delete the only copy
            secondaryLabel = "Delete", secondaryLess = false, secondaryAsks = "kept:${k.id}", onSecondary = { drop(app, k.id) })
    }
}

/** 30 minutes are over. */
class HearKeptReceiver : BroadcastReceiver() {
    override fun onReceive(ctx: Context, intent: Intent) { HearKept.sweep(ctx) }
}
