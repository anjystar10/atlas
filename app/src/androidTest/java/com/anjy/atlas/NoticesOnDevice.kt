package com.anjy.atlas

import android.app.Instrumentation
import android.app.Notification
import android.app.NotificationManager
import android.content.Intent
import android.os.SystemClock

/** Notices.kt against Android itself: which cards replace each other, and which buttons are one and the same. "Aa" and "BB" have the same hashCode. */
object NoticesOnDevice {
    fun run(ins: Instrumentation, check: (String, Boolean, Any?) -> Unit) {
        val ctx = ins.targetContext; val nm = ctx.getSystemService(NotificationManager::class.java)
        ins.uiAutomation.grantRuntimePermission(ctx.packageName, "android.permission.POST_NOTIFICATIONS")
        Bots.channels(ctx)
        fun card(title: String) = Notification.Builder(ctx, Bots.CH_BOT).setSmallIcon(R.drawable.ic_stat).setContentTitle(title).build()
        fun up(): Set<String> { SystemClock.sleep(700); return nm.activeNotifications.map { it.notification.extras.getCharSequence(Notification.EXTRA_TITLE).toString() }.filter { it.startsWith("n-") }.toSet() }
        try {
            Notices.show(ctx, Notices.One.BOTS_WORKING, card("n-working")); Notices.show(ctx, Notices.One.APPROVE_ALL, card("n-all"))
            Notices.show(ctx, Notices.Each.BOT, "Aa", card("n-Aa")); Notices.show(ctx, Notices.Each.BOT, "BB", card("n-BB")); Notices.show(ctx, Notices.Each.REMINDER, "Aa", card("n-reminder"))
            up().let { check("Approve All, the working bots and two bots with look-alike ids are all up", it == setOf("n-working", "n-all", "n-Aa", "n-BB", "n-reminder"), it) }
            Notices.cancel(ctx, Notices.One.APPROVE_ALL); Notices.cancel(ctx, Notices.Each.BOT, "Aa")
            up().let { check("taking two away leaves the others", it == setOf("n-working", "n-BB", "n-reminder"), it) }
        } finally { nm.cancelAll() }
        fun allow(key: String, action: String = LinkReceiver.ALLOW) = Notices.button(ctx, Notices.TapEach.LAPTOP_ANSWER, key, Intent(ctx, LinkReceiver::class.java).setAction(action).putExtra("tid", key))
        val a = allow("Aa"); val b = allow("BB")
        check("two requests' Allow buttons are two buttons to Android", a != b && a != allow("Aa", LinkReceiver.DENY) && a == allow("Aa"), "$a $b")
        for (p in listOf(a, b, allow("Aa", LinkReceiver.DENY))) p.cancel()
    }
}
