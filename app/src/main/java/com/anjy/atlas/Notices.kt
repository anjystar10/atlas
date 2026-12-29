package com.anjy.atlas

import android.app.Notification
import android.app.NotificationManager
import android.app.PendingIntent
import android.content.Context
import android.content.Intent

/**
 * Every number Atlas gives Android for a notification or for what a tap on one does, in one place, so no two can share one.
 *
 * Android knows a notification by its tag and number: showing another with the same pair replaces the first, and cancelling
 * takes away whichever is there. "Approve All" and "bots are working" were both 5099, and a bot's own number, counted from its
 * id, could land on the update's, the trade's or another bot's.
 *
 * What a tap does (a PendingIntent) is known by its number and the intent's action, screen and identifier, but NOT by its
 * extras: two buttons that differ only there are one button, and it carries what was put in last. That is how an Allow could
 * answer another request. So whatever is about one thing (a bot, a request, a reminder) names it: as the notification's tag, and
 * as the intent's identifier. No number is worked out from an id any more. NoticesTest fails when two share one, or when a
 * notification or a button is made anywhere else.
 */
object Notices {
    /** A notification there is only one of. */
    enum class One(val id: Int) {
        AVATAR(7), HOTWORD(8), ALARM(4242), FOCUS(4343), APPROVE_ALL(5098), BOTS_WORKING(5099), KEPT(HearKept.NOTE), UPDATE(7401), SCREEN(7460),
        TRADING_STOPPED(7800), ERASE(9901), LINK(77_002)
    }

    /** A notification for each bot, request or reminder. [old]: the number Atlas 0.12.5 gave it, so one left from before the update goes too. */
    enum class Each(val tag: String, val id: Int, internal val old: (String) -> Int? = { null }) {
        BOT("bot", 201, { 5100 + (it.hashCode() and 0xFFF) }), REMINDER("reminder", 202, { it.hashCode() }), LAPTOP("laptop", 203, { it.hashCode() }),
        CONTROL("control", 204, { it.hashCode() }), UNDO("undo", 205), OFFER("offer", 206), ORDER("order", 207), ORDER_UNSURE("order-unsure", 208),
        PERMISSION("permission", 209), ACCESS("access", 210), SCREEN_ASK("screen-ask", 211);
        fun tagOf(key: String) = "$tag:$key"
    }

    /** What a tap does when it's always the same. */
    enum class Tap(val code: Int) {
        AVATAR_OPEN(301), AVATAR_MIC(302), HOTWORD_OPEN(303), FOCUS_OPEN(304), KEPT_OPEN(305), LINK_OPEN(306), LINK_STOP(307), LAPTOP_OPEN(308), ALARM_LOG(309),
        SCREEN_STOP(310), TRADING_OPEN(311), TRADING_STOP(312), UPDATE_GO(313), UPDATE_OPEN(314)
    }
    /** What a tap does for one bot, request or reminder: always with the key that says which. */
    enum class TapEach(val code: Int) {
        BOT_OPEN(401), BOT_BROWSER(402), BOT_ANSWER(403), AUTONOMY(404), LAPTOP_ANSWER(405), CONTROL_ANSWER(406), SCREEN_ANSWER(407),
        REMINDER_ANSWER(408), REMINDER_NOW(409), REMINDER_OPEN(410), ALARM_OPEN(411), PERMISSION(412), ACCESS(413), YES(414)
    }
    /** The alarms' own numbers (Reminders, BotExtras, HearKept). They stay as they were: Android keeps an alarm through an update, and a new number would leave the old one ringing beside it. */
    val ALARMS = setOf(0, 77, HearKept.NOTE)

    private fun manager(ctx: Context) = ctx.getSystemService(NotificationManager::class.java)
    fun show(ctx: Context, one: One, n: Notification) = manager(ctx).notify(one.id, n)
    fun show(ctx: Context, each: Each, key: String, n: Notification) = manager(ctx).notify(each.tagOf(key), each.id, n)
    fun cancel(ctx: Context, one: One) = manager(ctx).cancel(one.id)
    fun cancel(ctx: Context, each: Each, key: String) {
        val nm = manager(ctx); nm.cancel(each.tagOf(key), each.id)
        oldNumber(each, key)?.let { nm.cancel(it) }
    }
    /** The number 0.12.5 used for it, unless that is now somebody else's. */
    internal fun oldNumber(each: Each, key: String): Int? = each.old(key)?.takeIf { o -> One.entries.none { it.id == o } }

    private const val FLAGS = PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE
    fun screen(ctx: Context, tap: Tap, i: Intent): PendingIntent = PendingIntent.getActivity(ctx, tap.code, i, FLAGS)
    fun screen(ctx: Context, tap: TapEach, key: String, i: Intent): PendingIntent = PendingIntent.getActivity(ctx, tap.code, Intent(i).setIdentifier(key), FLAGS)
    fun button(ctx: Context, tap: Tap, i: Intent): PendingIntent = PendingIntent.getBroadcast(ctx, tap.code, i, FLAGS)
    fun button(ctx: Context, tap: TapEach, key: String, i: Intent): PendingIntent = PendingIntent.getBroadcast(ctx, tap.code, Intent(i).setIdentifier(key), FLAGS)
    fun service(ctx: Context, tap: Tap, i: Intent): PendingIntent = PendingIntent.getForegroundService(ctx, tap.code, i, FLAGS)
}
