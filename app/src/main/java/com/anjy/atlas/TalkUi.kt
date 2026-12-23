package com.anjy.atlas

import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ScrollView

/**
 * Talking to Atlas: the Atlas Mind with the screen to itself, and the words under it. It listens, thinks, answers out loud
 * and listens again (MainActivity.voice runs the conversation; this only shows it). A bot's request shows here too, with
 * Deny and Allow. Closing it leaves the conversation in Chat.
 */
internal class TalkScreen(private val a: MainActivity, /** The round key: done talking, stop, or talk. */ private val onKey: () -> Unit, private val onWrite: () -> Unit, private val onClosed: () -> Unit) {
    private fun dp(v: Int) = a.dp(v)
    private val mind = MindView(a, full = true, day = !a.dark).apply { alone = true; contentDescription = "Atlas"; onCore = { onKey() }; onOpen = { a.clusterSheet(it) } }
    private val say = a.text("", 24f, a.FG, a.MED, keepEmoji = true).apply { gravity = Gravity.CENTER; setLineSpacing(0f, 1.1f); breakStrategy = android.graphics.text.LineBreaker.BREAK_STRATEGY_BALANCED }
    /** A long answer scrolls: it is never cut, because the next yes may answer something it asks. */
    private val words = object : ScrollView(a) {
        override fun onMeasure(w: Int, h: Int) = super.onMeasure(w, MeasureSpec.makeMeasureSpec((a.resources.displayMetrics.heightPixels * 0.34f).toInt(), MeasureSpec.AT_MOST))
    }.apply { isVerticalScrollBarEnabled = false; isVerticalFadingEdgeEnabled = true; setFadingEdgeLength(dp(24)); addView(say) }
    private val low = LinearLayout(a).apply { orientation = LinearLayout.VERTICAL }
    private val key = FrameLayout(a)
    private var keyKind = ""
    private var cardFor: String? = null
    private var card: View? = null
    private val page = FrameLayout(a)
    var open = false; private set

    init {
        page.isClickable = true
        page.background = GradientDrawable().apply {
            gradientType = GradientDrawable.RADIAL_GRADIENT; setGradientCenter(0.5f, 0.38f); gradientRadius = a.resources.displayMetrics.heightPixels * 0.62f
            colors = if (a.dark) intArrayOf(blend(a.BG, a.ACCENT, 0.2f), blend(a.BG, a.ACCENT, 0.07f), a.BG) else intArrayOf(blend(a.BG, Color.WHITE, 0.6f), a.BG, a.BG)
        }
        val col = LinearLayout(a).apply { orientation = LinearLayout.VERTICAL }
        val top = LinearLayout(a).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(24), dp(12), dp(14), 0) }
        top.addView(a.text("Atlas", 22f, a.FG, a.HEAD), LinearLayout.LayoutParams(0, a.WRAP, 1f))
        top.addView(FrameLayout(a).apply {
            background = a.quietBg(); contentDescription = "Close"; isClickable = true; setOnClickListener { close() }
            addView(LineIcon(a, "close").apply { color = a.quietMuted() }, FrameLayout.LayoutParams(dp(16), dp(16), Gravity.CENTER))
        }, LinearLayout.LayoutParams(dp(44), dp(44)))
        col.addView(top)
        col.addView(mind, LinearLayout.LayoutParams(a.MATCH, 0, 1f))
        low.addView(words, LinearLayout.LayoutParams(a.MATCH, a.WRAP).apply { leftMargin = dp(24); rightMargin = dp(24); bottomMargin = dp(26) })
        val bar = LinearLayout(a).apply {
            orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(24), 0, dp(6), 0); background = a.quietBg(); isClickable = true
            contentDescription = "Write to Atlas instead"; setOnClickListener { onWrite() }
        }
        bar.addView(a.text("Ask Atlas", 16.5f, a.quietMuted()), LinearLayout.LayoutParams(0, a.WRAP, 1f))
        key.apply { background = GradientDrawable(GradientDrawable.Orientation.TL_BR, intArrayOf(0xFF5B5CF5.toInt(), 0xFF9560FF.toInt())).apply { shape = GradientDrawable.OVAL }; isClickable = true; setOnClickListener { onKey() }; pressFx() }
        OwnScreen.always(key) { keyKind == "stop" }   // Stop works at all times; talking doesn't
        bar.addView(key, LinearLayout.LayoutParams(dp(46), dp(46)))
        low.addView(bar, LinearLayout.LayoutParams(a.MATCH, dp(58)).apply { leftMargin = dp(16); rightMargin = dp(16); bottomMargin = dp(18) })
        col.addView(low)
        page.addView(col, FrameLayout.LayoutParams(a.MATCH, a.MATCH))
    }

    private val back: () -> Unit = { close() }
    /** Atlas's voice starts and stops without telling anyone: looked at a few times a second, only while this is open. */
    private val look = object : Runnable { override fun run() { if (open) { a.talkMoved(); page.postDelayed(this, 150) } } }

    fun show() {
        if (open) return
        open = true
        val root = a.confetti.parent as ViewGroup
        root.addView(page, root.indexOfChild(a.confetti), FrameLayout.LayoutParams(a.MATCH, a.MATCH))
        a.backStack.add(back)
        page.alpha = 0f; page.animate().alpha(1f).setDuration(if (Prefs.reduceMotion(a)) 0 else 220).withEndAction { if (open) under(false) }.start()
        mind.name(7000); page.post(look)
    }
    /** What is behind it isn't seen, so it isn't drawn either (Home's own Mind stops). */
    private fun under(on: Boolean) { (a.pageHost.parent as View).visibility = if (on) View.VISIBLE else View.INVISIBLE }

    fun close() {
        if (!open) return
        open = false; a.backStack.remove(back); page.removeCallbacks(look); under(true); onClosed()
        page.animate().alpha(0f).setDuration(160).withEndAction { (page.parent as? ViewGroup)?.removeView(page) }.start()
    }

    fun level(l: Float) { mind.level = l }

    /** [text]: what is under the Mind. [quiet]: a state rather than somebody's words. [kind]: what the round key does: "mic", "check" (done talking) or "stop". */
    fun update(state: MindState, text: String, quiet: Boolean, kind: String) {
        mind.state = state
        if (say.text.toString() != text) {
            say.text = text; val size = if (text.length < 90) 24f else if (text.length < 200) 19f else 16.5f; say.textSize = size
            say.typeface = if (size > 17f) a.MED else a.BODY; say.gravity = if (text.length < 200) Gravity.CENTER else Gravity.START; words.scrollTo(0, 0)
        }
        say.setTextColor(if (quiet) a.MUTED else a.FG)
        if (kind != keyKind) {
            keyKind = kind; key.removeAllViews(); key.addView(LineIcon(a, kind).apply { color = Color.WHITE }, FrameLayout.LayoutParams(dp(20), dp(20), Gravity.CENTER))
            key.contentDescription = when (kind) { "stop" -> "Stop"; "check" -> "Done talking"; else -> "Talk" }
        }
        // a bot that needs the user, once nobody is in the middle of a sentence
        val j = if (state == MindState.IDLE) Bots.jobs.filter { it.parent == null && it.state == BotRules.AWAITING_APPROVAL && it.approval?.decision == null }.minByOrNull { it.updatedAt } else null
        val token = j?.approval?.let { ApprovalId.token(it) }
        if (token == cardFor) return
        cardFor = token; card?.let { low.removeView(it) }; card = null
        if (j == null) return
        val it = HomeList.items(listOf(j), emptyList(), emptySet(), System.currentTimeMillis(), { x -> BotExtras.specialistById(Bots.botIdOf(x))?.optString("name") }, { "" }).first()
        card = LinearLayout(a).apply {
            orientation = LinearLayout.VERTICAL; setPadding(dp(18), dp(14), dp(18), dp(16))
            background = GradientDrawable().apply { cornerRadius = dp(22).toFloat(); setColor(withAlpha(a.SURFACE, 240)); setStroke(dp(1), withAlpha(Palette.NEEDS, 150)) }
            addView(a.text("Atlas needs you", 15f, a.WARM, a.SEMI)); addView(a.text(it.title, 16.5f, a.FG, a.MED, keepEmoji = true)); addView(a.text(it.note, 14f, a.MUTED))
            addView(a.approvalKeys(it.id, it.token), LinearLayout.LayoutParams(a.MATCH, a.WRAP).apply { topMargin = dp(11) })
        }.also { c -> low.addView(c, 1, LinearLayout.LayoutParams(a.MATCH, a.WRAP).apply { leftMargin = dp(16); rightMargin = dp(16); bottomMargin = dp(14) }) }
    }
}
