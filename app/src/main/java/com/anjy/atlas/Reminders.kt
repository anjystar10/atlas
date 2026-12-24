package com.anjy.atlas

import android.app.AlarmManager
import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.media.AudioAttributes
import android.media.RingtoneManager
import android.util.Log
import com.anjy.atlas.core.Engine
import java.time.Instant
import java.time.format.DateTimeFormatter

/**
 * Timed entries in the Log, at their time: important ones ring an alarm with a pop-up asking whether you'll do it
 * (Doing it now / I'll do it / Snooze / Not doing it); lighter ones send a notification with a sound and the same
 * choices as buttons. Nothing else: no check-ins, no follow-ups.
 * Scheduled with the system's alarm clock, which phones (OPPO included) keep even under battery saving.
 */
object Reminders {
    private const val TAG = "AtlasAlarms"
    const val CH_ALARM = "atlas_alarm"
    const val CH_AVATAR = "atlas_avatar"
    const val CH_PING = "atlas_ping"
    const val ACTION_NOW = "com.anjy.atlas.PING_NOW"
    const val ACTION_SNOOZE = "com.anjy.atlas.PING_SNOOZE"
    const val ACTION_SKIP = "com.anjy.atlas.PING_SKIP"
    const val ACTION_DONE = "com.anjy.atlas.PING_DONE"
    const val ACTION_TICK = "com.anjy.atlas.TICK"
    /** Looking again after the reminders couldn't be read or saved. */
    const val ACTION_LOOK = "com.anjy.atlas.LOOK"
    const val EXTRA_LOOKED = "looked"
    const val EXTRA_RUNG = "rung"
    /** An alarm that comes this late (the phone was off) is logged as missed rather than rung. */
    private const val STALE_MS = 6 * 60 * 60 * 1000L
    private val hhmm = DateTimeFormatter.ofPattern("HH:mm")

    fun fmt(ms: Long): String = Instant.ofEpochMilli(ms).atZone(Engine.zone).format(hhmm)

    @Volatile private var channelsReady = false

    /**
     * The notification channels, set up once per run of the app. Every call here is a round trip to Android, and
     * services call this on the main thread as they start, so repeating it each time froze the screen on a busy phone.
     */
    fun channels(ctx: Context) {
        if (channelsReady) return
        synchronized(this) { if (channelsReady) return; makeChannels(ctx); channelsReady = true }
    }

    private fun makeChannels(ctx: Context) {
        val nm = ctx.getSystemService(NotificationManager::class.java)
        // the old reminder channels go (once: a delete is a slow call into Android, and they only need removing once)
        val prefs = ctx.getSharedPreferences("atlas_channels", Context.MODE_PRIVATE)
        if (!prefs.getBoolean("old_gone", false)) {
            listOf("atlas_reminders", "atlas_quiet").forEach { try { nm.deleteNotificationChannel(it) } catch (_: Exception) {} }
            prefs.edit().putBoolean("old_gone", true).apply()
        }
        nm.createNotificationChannel(NotificationChannel(CH_ALARM, "Alarms", NotificationManager.IMPORTANCE_HIGH).apply {
            description = "Rings at the time of things you asked Atlas to remind you about"
            setSound(RingtoneManager.getDefaultUri(RingtoneManager.TYPE_ALARM),
                AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_ALARM).setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION).build())
            enableVibration(true); vibrationPattern = longArrayOf(0, 600, 400, 600)
            setBypassDnd(true)
        })
        nm.createNotificationChannel(NotificationChannel(CH_PING, "Reminders", NotificationManager.IMPORTANCE_HIGH).apply {
            description = "A notification with a sound for lighter reminders"
            setSound(RingtoneManager.getDefaultUri(RingtoneManager.TYPE_NOTIFICATION),
                AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_NOTIFICATION_EVENT).setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION).build())
            enableVibration(true)
        })
        Focus.channel(ctx)
        nm.createNotificationChannel(NotificationChannel(CH_AVATAR, "Atlas on screen", NotificationManager.IMPORTANCE_MIN).apply {
            description = "Shown while Atlas floats on screen or listens for “Hey Atlas”"
        })
    }

    /** A reminder that rings now. It carries its own words: what's saved may not be readable at that moment. */
    internal class Due(val id: String, val title: String, val important: Boolean, val at: Long = 0, val maybeRung: Boolean = false)

    /** What a round does to the phone, apart from it so the JVM tests (RemindersTest) can watch every step. */
    internal interface Phone {
        /** Sets the alarm for the next reminder; null: there's none. [rung]: see [rung]. */
        fun alarm(at: Long?, rung: List<String>)
        /** Sets when to look again, as the [looked]th look in a row; null: no need. Never touches [alarm]'s. */
        fun lookAgain(at: Long?, looked: Int, rung: List<String>)
        /** [saved]: false when it couldn't be noted as rung, so the pop-up may not find it in what's saved. */
        fun ring(due: List<Due>, saved: Boolean)
        fun ping(due: Due)
    }

    /**
     * Minutes until the next look while the reminders can't be read, or can't be saved: often at first, since most such
     * troubles pass at once, then hourly, so a file that never comes back doesn't drain the phone.
     */
    internal val LOOKS = longArrayOf(1, 2, 5, 15, 60)

    /**
     * What rang but couldn't be noted as rung in what's saved: "its time:its id" to when it rang. The alarms carry it too
     * ("when it rang:its time:its id"), since Android may close Atlas between two looks, and so does [RungNote], since a
     * round can also start another way: he opens Atlas, the phone restarts, a sync.
     */
    private val rung = HashMap<String, Long>()
    /** The folder whose [RungNote] is in [rung]: it's read once each time Atlas starts. */
    private var noteRead: String? = null
    /** That note was there. Without it, something that rang before Atlas was closed may be due again unknown. */
    private var noteThere = false
    private val roundLock = Any()
    private fun key(t: com.anjy.atlas.core.Task) = "${t.startAt}:${t.id}"

    /**
     * Ring anything that's due now, then set the system alarm for the next one. Safe to call any time, off the main
     * thread; it never throws. [looked]: how many looks in a row have failed ([LOOKS]); any other call starts them again.
     */
    fun tickAndSchedule(ctx: Context, looked: Int = 0, rungBefore: List<String> = emptyList(), byAlarm: Boolean = false) =
        round(ctx, AndroidPhone(ctx), System.currentTimeMillis(), looked, rungBefore, byAlarm)

    /**
     * What rang but couldn't be saved, in a small file of a fixed size that is made while there is still space and then
     * written in place, so it works on a phone whose storage is full. Spaces fill the rest; the newest come first.
     */
    internal class RungNote(ctx: Context) {
        private val f = java.io.File(ctx.filesDir, "reminders-rung.txt")
        /** Null when there's no note, or it can't be read. */
        fun read(): List<String>? = try { if (f.length() == SIZE.toLong()) f.readText().split('\n').filter { it.count { c -> c == ':' } >= 2 } else null } catch (_: Exception) { null }
        fun write(rung: List<String>): Boolean = try {
            val text = StringBuilder()
            for (r in rung.sortedByDescending { it.substringBefore(':').toLongOrNull() ?: 0 }) { if ((text.toString() + r).toByteArray().size + 1 > SIZE) break; text.append(r).append('\n') }
            val bytes = text.toString().toByteArray()
            java.io.RandomAccessFile(f, "rw").use { it.write(bytes + ByteArray(SIZE - bytes.size) { ' '.code.toByte() }); it.fd.sync() }
            true
        } catch (e: Exception) { Log.w(TAG, "what rang couldn't be noted (${e.javaClass.simpleName})"); false }
        private companion object { const val SIZE = 4096 }
    }

    /**
     * One round. Whatever fails, the rest still happens: a reminder that can't be saved rings all the same (once), the
     * alarm for the next one is set, and Atlas looks again. When nothing could be read, the alarm already set stays.
     */
    internal fun round(ctx: Context, phone: Phone, now: Long, looked: Int = 0, rungBefore: List<String> = emptyList(), byAlarm: Boolean = false): Unit = synchronized(roundLock) {
        val note = RungNote(ctx); val dir = ctx.filesDir.path
        val noted = if (noteRead == dir) emptyList() else note.read().also { noteThere = it != null; noteRead = dir } ?: emptyList()
        (noted + rungBefore).forEach { r -> r.substringBefore(':').toLongOrNull()?.let { rung[r.substringAfter(':')] = it } }
        val due = mutableListOf<Due>(); val rings = mutableListOf<String>()
        var next: Long? = null; var known = false
        val saved = try {
            Store.edit(ctx) { s ->
                val done = HashSet<String>()
                while (true) {
                    val t = s.tasks.firstOrNull { it.status == "planned" && it.remindedAt == null && it.startAt != null && it.startAt!! <= now + 30_000 && it.id !in done } ?: break
                    done.add(t.id)
                    val before = rung[key(t)]
                    t.remindedAt = now
                    if (before == null) {
                        if (now - t.startAt!! <= STALE_MS) { due.add(Due(t.id, t.title, t.priority == "high", t.startAt!!)); rings.add(key(t)) }
                        else s.log.add(com.anjy.atlas.core.LogEntry(java.util.UUID.randomUUID().toString(), now, "note", t.id, t.title, "missed: the phone was off at its time"))
                    }
                    // a repeating one comes round again even if this one is never answered (before, only Done or Skip made the next);
                    // counted from when it rang, or a day of failed saves would skip that day's
                    Engine.continueSeries(s, t, before ?: now)
                }
                next = s.tasks.filter { it.status == "planned" && it.remindedAt == null && it.startAt != null && it.startAt!! > now }.minOfOrNull { it.startAt!! }
                known = true
            }
            // the note is made now, while there's space for it, and emptied once everything in it is saved
            if (rung.isNotEmpty() || !noteThere) noteThere = note.write(emptyList())
            rung.clear(); true
        } catch (e: Exception) {
            Log.w(TAG, "the reminders couldn't be ${if (known) "saved" else "read"} (${e.javaClass.simpleName}); looking again")
            rings.forEach { rung[it] = now }; false
        }
        val before = noteThere   // could something that rang earlier have been known?
        fun step(what: String, f: () -> Unit) = try { f() } catch (e: Exception) { Log.e(TAG, what, e); Unit }
        val carry = rung.map { (k, at) -> "$at:$k" }
        if (known) step("alarm") { phone.alarm(next, carry) }
        step("look again") { phone.lookAgain(if (saved) null else now + LOOKS[looked.coerceIn(0, LOOKS.size - 1)] * 60_000, looked + 1, carry) }
        if (!saved && rings.isNotEmpty()) step("note") { noteThere = note.write(carry) }
        // Not saved, no note, and not at its time: it may well have rung already, before Atlas was closed. So it's shown
        // like a lighter one; only an alarm rings in full then.
        val sure = saved || before || byAlarm
        val (unsure, certain) = due.partition { !sure && now - it.at >= 2 * 60_000 }
        val (important, light) = certain.partition { it.important }
        if (important.isNotEmpty()) step("ring") { phone.ring(important, saved) }
        (light + unsure.map { Due(it.id, it.title, it.important, it.at, maybeRung = true) }).forEach { step("ping") { phone.ping(it) } }
    }

    private class AndroidPhone(private val ctx: Context) : Phone {
        private val am get() = ctx.getSystemService(AlarmManager::class.java)
        private fun pending(action: String, looked: Int, rung: List<String>) = PendingIntent.getBroadcast(ctx, 0,
            Intent(ctx, AlarmReceiver::class.java).setAction(action).putExtra(EXTRA_LOOKED, looked).putExtra(EXTRA_RUNG, rung.toTypedArray()),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)

        override fun alarm(at: Long?, rung: List<String>) {
            val pi = pending(ACTION_TICK, 0, rung)
            if (at == null) { am.cancel(pi); return }
            try {
                val show = PendingIntent.getActivity(ctx, 1, Intent(ctx, MainActivity::class.java).putExtra("tab", "log"), PendingIntent.FLAG_IMMUTABLE)
                am.setAlarmClock(AlarmManager.AlarmClockInfo(at, show), pi)
            } catch (e: SecurityException) {
                Log.w(TAG, "exact alarms not allowed; using an inexact one", e)
                am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pi)
            }
        }

        // its own action, so its own alarm; not an alarm clock, which Android would show him as his next alarm
        override fun lookAgain(at: Long?, looked: Int, rung: List<String>) {
            val pi = pending(ACTION_LOOK, looked, rung)
            if (at == null) { am.cancel(pi); return }
            try { am.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pi) }
            catch (e: SecurityException) { am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pi) }
        }

        override fun ring(due: List<Due>, saved: Boolean) = Reminders.ring(ctx, due, saved)
        override fun ping(due: Due) = Reminders.ping(ctx, due)
    }

    /**
     * An answer to a reminder, from its notification or the pop-up: [ACTION_DONE], [ACTION_SNOOZE] or [ACTION_SKIP].
     * Null when it's saved; otherwise why not, for the user: an answer is never lost without a word.
     */
    internal fun answer(ctx: Context, id: String, action: String?, now: Long, skipped: String): String? = try {
        Store.edit(ctx) { s ->
            if (s.tasks.any { it.id == id && it.status in Engine.OPEN }) when (action) {
                ACTION_SNOOZE -> { Engine.respond(s, id, "delay", now, startAt = now + 10 * Engine.MIN); Unit }
                ACTION_SKIP -> { Engine.respond(s, id, "skipped", now, reason = skipped); Unit }
                ACTION_DONE -> { Engine.respond(s, id, "done", now); Unit }
                else -> {}
            }
        }
        null
    } catch (e: Exception) { Log.w(TAG, "an answer wasn't saved (${e.javaClass.simpleName})"); Store.words(e) }

    /** A lighter reminder: a notification with a sound, and the same choices as the alarm as buttons. */
    internal fun ping(ctx: Context, due: Due, note: String? = null) {
        val id = due.id
        val title = Plain.memory(due.title)
        val code = id.hashCode()
        fun act(action: String) = PendingIntent.getBroadcast(ctx, code + action.hashCode(), Intent(ctx, PingReceiver::class.java).setAction(action).putExtra("id", id).putExtra("title", due.title),
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
        // "Doing it now" opens the focus screen straight from the notification (Android doesn't let a receiver open screens)
        val now = PendingIntent.getActivity(ctx, code + 1, Intent(ctx, FocusActivity::class.java).setAction(ACTION_NOW).putExtra("id", id).putExtra("title", title)
            .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK), PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
        val open = PendingIntent.getActivity(ctx, code + 2, Intent(ctx, AlarmActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
            .putExtra(AlarmActivity.EXTRA_IDS, arrayOf(id)).putExtra(AlarmActivity.EXTRA_QUIET, true), PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
        val n = Notification.Builder(ctx, CH_PING)
            .setSmallIcon(R.drawable.ic_stat)
            .setContentTitle(title)
            .setContentText(note ?: "It's time. Will you do it?")
            .setStyle(note?.let { Notification.BigTextStyle().bigText(it) })
            .setCategory(Notification.CATEGORY_REMINDER)
            .setContentIntent(open).setAutoCancel(true).setOnlyAlertOnce(due.maybeRung)   // no second sound while the first is still showing
            .addAction(Notification.Action.Builder(null, "Doing it now", now).build())
            .addAction(Notification.Action.Builder(null, "Snooze 10 min", act(ACTION_SNOOZE)).build())
            .addAction(Notification.Action.Builder(null, "Skip", act(ACTION_SKIP)).build())
            .build()
        try { ctx.getSystemService(NotificationManager::class.java).notify(code, n) } catch (e: SecurityException) { Log.w(TAG, "notify", e) }
    }

    /** The alarm itself: the pop-up with sound, and a notification that opens it again if it's dismissed. */
    private fun ring(ctx: Context, due: List<Due>, saved: Boolean) {
        val ids = due.map { it.id }
        val open = Intent(ctx, AlarmActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP)
            .putExtra(AlarmActivity.EXTRA_IDS, ids.toTypedArray())
        if (!saved) open.putExtra(AlarmActivity.EXTRA_TITLES, due.map { it.title }.toTypedArray())
        val pi = PendingIntent.getActivity(ctx, ids.first().hashCode(), open, PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
        val title = Plain.memory(due.first().title)
        val n = Notification.Builder(ctx, CH_ALARM)
            .setSmallIcon(R.drawable.ic_stat)
            .setContentTitle(title)
            .setContentText(if (ids.size > 1) "and ${ids.size - 1} more. Will you do it?" else "It's time. Will you do it?")
            .setCategory(Notification.CATEGORY_ALARM)
            .setContentIntent(pi)
            .setFullScreenIntent(pi, true)
            .setAutoCancel(true)
            .build()
        try { ctx.getSystemService(NotificationManager::class.java).notify(AlarmActivity.NOTIF_ID, n) } catch (e: SecurityException) { Log.w(TAG, "notify", e) }
        // with "display over other apps" Atlas may open its pop-up straight away
        try { ctx.startActivity(open) } catch (e: Exception) { Log.w(TAG, "couldn't open the alarm directly; the notification will", e) }
    }
}

/** The buttons on a reminder notification. */
class PingReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val id = intent.getStringExtra("id") ?: return
        val pending = goAsync()
        Thread {
            try {
                val app = context.applicationContext
                val why = Reminders.answer(app, id, intent.action, System.currentTimeMillis(), "Skipped from the notification")
                // not saved: the notification stays, with the reason, so he can press again
                if (why != null) Reminders.ping(app, Reminders.Due(id, intent.getStringExtra("title") ?: "Reminder", false), "That wasn't saved. $why")
                else context.getSystemService(NotificationManager::class.java).cancel(id.hashCode())
                Reminders.tickAndSchedule(context.applicationContext)
            } catch (e: Exception) { Log.e("AtlasAlarms", "reminder button", e) }
            finally { pending.finish() }
        }.start()
    }
}

class AlarmReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val pending = goAsync()
        Thread {
            // an alarm for a reminder starts the looks again: that reminder may be due now
            val looked = if (intent.action == Reminders.ACTION_LOOK) intent.getIntExtra(Reminders.EXTRA_LOOKED, 0) else 0
            try { Reminders.tickAndSchedule(context.applicationContext, looked, intent.getStringArrayExtra(Reminders.EXTRA_RUNG)?.toList() ?: emptyList(), byAlarm = true) } catch (e: Exception) { Log.e("AtlasAlarms", "tick failed", e) }
            finally { pending.finish() }
        }.start()
    }
}

class BootReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val pending = goAsync()
        Thread {
            try {
                Engine.zone = java.time.ZoneId.systemDefault()
                Reminders.channels(context)
                Reminders.tickAndSchedule(context.applicationContext)
                BotExtras.tick(context.applicationContext)   // routines: set the next alarm, and run any missed while off
                AvatarService.startIfEnabled(context)
                if (Link.reachable(context)) LinkService.start(context)   // >>> device link: reachable from the laptop after a restart
                // Bots v2: jobs that were running when the phone switched off pick up again (a half-done step is marked
                // "needs a check", never repeated blindly). Jobs live on the main thread, so load them there.
                val app = context.applicationContext
                android.os.Handler(android.os.Looper.getMainLooper()).post {
                    try { Bots.init(app); BotService.sync(app) } catch (e: Exception) { Log.e("AtlasBots", "boot resume", e) }
                }
            } catch (e: Exception) { Log.e("AtlasAlarms", "boot", e) }
            finally { pending.finish() }
        }.start()
    }
}
