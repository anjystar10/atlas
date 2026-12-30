package com.anjy.atlas

import android.app.Activity
import android.app.PendingIntent
import android.content.Context
import android.content.Intent
import android.os.Bundle
import android.view.Gravity
import android.view.ViewGroup
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import android.widget.Toast

/**
 * The question behind a notification's yes (R32). An app that may read notifications can press the buttons on them, unseen
 * and at any time, and Android gives Atlas no way to tell that from his finger. So a notification's Approve, Allow, Always
 * Allow or Go Ahead only opens this small page over whatever he is doing. It says what is asked now, and its own Allow
 * takes his finger only (AllowTap, RealHand). Deny, Stop and Undo still work on the notification itself.
 */
class AnswerActivity : Activity() {
    companion object {
        /** The actions that say yes. Their receivers don't take them any more, not even from a card an older Atlas left. */
        val YES = setOf(BotReceiver.ACTION_APPROVE, BotReceiver.ACTION_APPROVE_PLAN, BotReceiver.ACTION_APPROVE_TODAY, Autonomy.ACTION_ALWAYS, Autonomy.ACTION_APPROVE_ALL,
            LinkReceiver.ALLOW, LinkReceiver.CTRL_ALLOW, ScreenGate.ACTION_OK)

        /** What a notification's button does: [i]'s yes opens the question; anything else is done at once by its receiver ([now]). */
        fun orNow(ctx: Context, key: String, i: Intent, now: () -> PendingIntent): PendingIntent =
            if (i.action !in YES) now()
            else Notices.screen(ctx, Notices.TapEach.YES, key, Intent(i).setClass(ctx, AnswerActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP))
        /** For the receivers: a yes that came straight to them is no yes. */
        fun refused(i: Intent) = i.action in YES
    }

    /** What is asked, and what a yes does; null when it was answered or changed since the card was shown. */
    private class Ask(val title: String, val what: String, val token: String, val label: String = "Allow", val yes: () -> Boolean)
    private fun ask(i: Intent): Ask? {
        val shown = i.getStringExtra(BotReceiver.EXTRA_SHOWN)
        fun bot(label: String, scope: String?): Ask? {
            val id = i.getStringExtra(BotActivity.EXTRA_ID) ?: return null; val a = Bots.job(id)?.approval ?: return null
            if (a.decision != null || shown == null || ApprovalId.token(a) != shown) return null
            return Ask("A bot needs your OK", listOf(a.what, a.detail).filter { it.isNotEmpty() }.joinToString("\n\n"), shown, label) { Bots.approve(id, true, scope = scope, shown = shown) }
        }
        return when (i.action) {
            BotReceiver.ACTION_APPROVE -> bot("Allow", null)
            BotReceiver.ACTION_APPROVE_PLAN -> bot("Allow the Whole Plan", "plan")
            BotReceiver.ACTION_APPROVE_TODAY -> bot("Allow Today", "today")
            Autonomy.ACTION_APPROVE_ALL -> {
                val of = i.getStringArrayExtra(Autonomy.EXTRA_REFS)?.toSet().orEmpty()
                val now = Bots.jobs.mapNotNull { it.approval }.filter { it.decision == null && ApprovalId.token(it) in of }
                if (now.isEmpty()) null else Ask("Allow all ${now.size}?", now.joinToString("\n") { "• " + it.what }, now.joinToString { ApprovalId.token(it) }, "Allow All ${now.size}") {
                    Notices.cancel(this, Notices.One.APPROVE_ALL); Bots.approveAll(now.map { ApprovalId.token(it) }.toSet()); true }
            }
            Autonomy.ACTION_ALWAYS -> i.getStringExtra(Autonomy.EXTRA_KIND)?.let { kind ->
                Ask("Stop asking about this?", "“${AutonomyRules.kindLabel(kind)}” will just happen from now on, with 10 seconds to Undo. You can change this in Me → Permissions.", kind, "Always Allow") {
                    Autonomy.grant(this, kind, "always"); Notices.cancel(this, Notices.Each.OFFER, i.getStringExtra(Autonomy.EXTRA_KEY) ?: ""); true } }
            LinkReceiver.ALLOW -> { Link.init(this); val tid = i.getStringExtra("tid") ?: return null
                LinkTasks.asks(tid, shown)?.let { Ask("Your laptop needs your OK", it, shown!!) { Thread { LinkTasks.answer(tid, true, shown) }.start(); true } } }
            LinkReceiver.CTRL_ALLOW -> { Link.init(this); val sid = i.getStringExtra("sid") ?: return null; val from = i.getStringExtra("from")
                Remote.asks(sid, from)?.let { who -> Ask("$who wants to control this phone", "It will see your screen and can tap and type. A notification shows while it does, with Stop.", "$sid $from") { Thread { Remote.consent(sid, true, from) }.start(); true } } }
            ScreenGate.ACTION_OK -> { val q = i.getStringExtra(ScreenGate.EXTRA_ASK); ScreenGate.asks(q)?.let { Ask("Atlas needs your screen", it, q!!, "Go Ahead") { ScreenGate.answered(q, true); true } } }
            else -> null
        }
    }

    override fun onCreate(savedInstanceState: Bundle?) { super.onCreate(savedInstanceState); draw() }
    override fun onNewIntent(i: Intent) { super.onNewIntent(i); setIntent(i); draw() }
    private fun draw() {
        Bots.init(this)
        val a = ask(intent) ?: run { Toast.makeText(this, ApprovalId.CHANGED, Toast.LENGTH_LONG).show(); return finish() }
        val p = Palette.NIGHT; val d = resources.displayMetrics.density; fun dp(v: Int) = (v * d).toInt()
        fun key(t: String, ink: Int) = TextView(this).apply { text = t; textSize = 16f; setTextColor(ink); typeface = Type.semi(this@AnswerActivity); minHeight = dp(48); gravity = Gravity.CENTER; setPadding(dp(14), dp(8), dp(14), dp(8)) }
        val box = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(24), dp(24), dp(24), dp(16)); setBackgroundColor(p.surface) }
        box.addView(TextView(this).apply { text = a.title; textSize = 21f; setTextColor(p.fg); typeface = Type.semi(this@AnswerActivity) })
        box.addView(ScrollView(this).apply { addView(TextView(context).apply { text = a.what; textSize = 16f; setTextColor(p.muted); typeface = Type.body(context) }) },
            LinearLayout.LayoutParams(-1, 0, 1f).apply { topMargin = dp(10); bottomMargin = dp(14) })
        val row = LinearLayout(this).apply { gravity = Gravity.END }
        row.addView(OwnScreen.always(key("Not Now", p.muted).apply { setOnClickListener { finish() } }))
        row.addView(AllowTap.guard(key(a.label, p.accentInk), { a.token }) {
            // what is asked can have changed while the page was open
            if (ask(intent)?.token != a.token || !a.yes()) Toast.makeText(this, ApprovalId.CHANGED, Toast.LENGTH_LONG).show(); finish() })
        box.addView(row); setContentView(box)
        window.setLayout((resources.displayMetrics.widthPixels * 0.92).toInt(), minOf((resources.displayMetrics.heightPixels * 0.7).toInt(), dp(420)).coerceAtLeast(ViewGroup.LayoutParams.WRAP_CONTENT))
    }
}
