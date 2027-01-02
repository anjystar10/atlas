package com.anjy.atlas

import android.content.Intent
import android.graphics.Color
import android.graphics.drawable.GradientDrawable
import android.text.TextUtils
import android.view.Gravity
import android.view.HapticFeedbackConstants
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.TextView
import com.anjy.atlas.core.Engine
import java.time.Instant

/**
 * Home and Bots: a big line that says how things stand, the Atlas Mind under it, then a plain list. The Mind stays on
 * the page while the list under it is drawn again (a bot moved on, a sync came in), so it never blinks or restarts.
 * What Home lists, and in what order, is HomeList.kt; the approved design is docs/design/ui-pitch.
 */
internal class MindPage(val tab: Int, private val look: String, val title: TextView, val mind: MindView, val list: LinearLayout) {
    fun fits(tab: Int, look: String) = tab == this.tab && look == this.look && list.isAttachedToWindow
    val drawn = HomeList.Drawn()
}

/** Builds the page's frame into the empty body: the title, the Mind [height] dp tall and as wide as the screen, the list. */
internal fun MainActivity.mindPage(tab: Int, look: String, height: Int): MindPage {
    val title = text("", Type.DISPLAY, FG, HEAD, keepEmoji = true).apply { setLineSpacing(0f, 0.88f); letterSpacing = -0.025f; breakStrategy = android.graphics.text.LineBreaker.BREAK_STRATEGY_BALANCED }
    val mind = MindView(this, full = true, day = !dark).apply {
        contentDescription = "Talk to Atlas"
        onCore = { talk() }
        onOpen = { clusterSheet(it) }
    }
    val list = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
    body.clipToPadding = false; body.clipChildren = false
    body.addView(title, LinearLayout.LayoutParams(MATCH, WRAP).apply { leftMargin = dp(6); rightMargin = dp(6) })
    val side = body.paddingLeft
    body.addView(mind, LinearLayout.LayoutParams(MATCH, dp(height)).apply { leftMargin = -side; rightMargin = -side; topMargin = -dp(4) })
    body.addView(list, LinearLayout.LayoutParams(MATCH, WRAP).apply { leftMargin = dp(6); rightMargin = dp(6) })
    return MindPage(tab, look, title, mind, list)
}

/** One line of a list: words over quieter words, a thin line above. */
private fun MainActivity.plainRow(title: String, note: String, titleColor: Int = FG, noteColor: Int = MUTED, onTap: (() -> Unit)? = null): LinearLayout = LinearLayout(this).apply {
    orientation = LinearLayout.VERTICAL; setPadding(0, dp(13), 0, dp(14))
    background = object : android.graphics.drawable.Drawable() {
        private val p = android.graphics.Paint().apply { color = withAlpha(FG, 32) }
        override fun draw(c: android.graphics.Canvas) { c.drawRect(bounds.left.toFloat(), bounds.top.toFloat(), bounds.right.toFloat(), bounds.top + maxOf(1f, resources.displayMetrics.density), p) }
        override fun setAlpha(a: Int) {}
        override fun setColorFilter(f: android.graphics.ColorFilter?) {}
        @Deprecated("Deprecated in Java") override fun getOpacity() = android.graphics.PixelFormat.TRANSLUCENT
    }
    addView(text(title, 16.5f, titleColor, SEMI, keepEmoji = true).apply { setLineSpacing(0f, 1.03f) })
    if (note.isNotEmpty()) addView(text(note, 14f, noteColor, keepEmoji = true).apply { setLineSpacing(0f, 1.04f) }, LinearLayout.LayoutParams(MATCH, WRAP).apply { topMargin = dp(1) })
    if (onTap != null) {
        isClickable = true; isFocusable = true; pressFx()
        setOnClickListener { performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY); onTap() }
    }
}

/** A small pill for a row: glass, or gold when a tap says yes to Atlas. */
internal fun MainActivity.pill(label: String, gold: Boolean = false, onTap: () -> Unit) = text(label, 15f, if (gold) Palette.NEEDS_INK else quietInk(), SEMI).apply {
    gravity = Gravity.CENTER; minHeight = dp(44); minWidth = dp(76); setPadding(dp(20), dp(9), dp(20), dp(10))
    background = if (gold) finished(Palette.NEEDS) else quietBg()
    isClickable = true; pressFx()
    setOnClickListener { performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY); onTap() }
}

/** Deny and Allow for the request a row shows, and a way to read all of it. The yes is for exactly [token]. */
internal fun MainActivity.approvalKeys(job: String, token: String?): ViewGroup = FlowLayout(this, dp(8), dp(8)).apply {   // (large text: onto a second line, never squashed)
    addView(OwnScreen.always(pill("Deny") { Bots.approve(job, false) }))
    addView(AllowTap.guard(pill("Allow", gold = true) {}, { token }) { allowShown(job, token) })
    addView(text("See it all", 15f, MUTED, MED).apply {
        gravity = Gravity.CENTER; minHeight = dp(44); setPadding(dp(10), 0, dp(10), 0); maxLines = 1; isClickable = true; setOnClickListener { openJob(job) }
    })
}

/**
 * Allow, on Home and on the talking screen. If another request waits by now, nothing is allowed; one the row couldn't
 * show whole is shown whole first (R16, R17; the PC's copy is desktop/renderer/allow.js).
 */
internal fun MainActivity.allowShown(job: String, token: String?) {
    fun allow() { if (!Bots.approve(job, true, shown = token)) showBanner(ApprovalId.CHANGED) }
    val a = Bots.job(job)?.takeIf { it.state == BotRules.AWAITING_APPROVAL }?.approval
    when (HomeList.yes(a, token)) {
        HomeList.Yes.CHANGED -> { showBanner(ApprovalId.CHANGED); refreshPage() }
        HomeList.Yes.ALLOW -> allow()
        HomeList.Yes.SHOW_WHOLE -> sheet(null, "Allow This?", null, content = text(a!!.what + if (a.detail.isEmpty()) "" else "\n\n" + a.detail, 15.5f, FG, keepEmoji = true),
            primaryLabel = "Allow", primaryColor = Palette.NEEDS, onPrimary = { allow() }, secondaryLabel = "Not Now", asks = token)
    }
}

private fun MainActivity.openJob(id: String) = startActivity(Intent(this, BotActivity::class.java).putExtra(BotActivity.EXTRA_ID, id))
private fun nameOfBot(j: BotJob) = BotExtras.specialistById(Bots.botIdOf(j))?.optString("name")?.ifBlank { null } ?: "Atlas Bot"

/** Home: what needs the user, what is due, what got finished; then what the PC is doing for them, and the Log. */
internal fun MainActivity.fillHome(p: MindPage) {
    val now = System.currentTimeMillis()
    val (name, due) = Store.read(this) { s -> s.settings.name.trim().split(" ").first() to s.tasks.map { HomeList.Due(it.id, Plain.memory(it.title), it.startAt, it.status) } }
    val pcWaits = LinkTasks.waiting(this, now)
    val items = HomeList.items(Bots.jobs, due, Engine.OPEN, now, ::nameOfBot, { "${Brain.dayLabel(it).replaceFirstChar { c -> c.uppercase() }} ${Reminders.fmt(it)}" },
        pc = pcWaits.map { (tid, t) -> val (what, note) = LinkTasks.said(t); HomeList.Pc(tid, what, t.optLong("askedAt", t.optLong("at")), note) })
    // jobs the user gave the PC from here
    val out = LinkTasks.outbox()
    val pc = out.keys().asSequence().mapNotNull { tid -> out.optJSONObject(tid)?.let { tid to it } }.filter { (tid, t) -> tid !in pcWaits && (t.optString("state") in setOf("running", "sent") || t.optString("state") in BotRules.WAITING_ON_USER) }.take(2)
        .map { (tid, t) -> Triple(tid, t.optString("title").ifEmpty { t.optString("text") }.take(100), if (t.optString("state") in BotRules.WAITING_ON_USER) "Your PC asked you something, but it isn't online now" else "On your PC: ${t.optString("line").ifEmpty { "working" }}") }.toList()
    val noBrain = !Conversation.online(this) && !ModelManager.ready && ModelManager.modelName(this) == null
    p.title.text = HomeList.greeting(Instant.ofEpochMilli(now).atZone(Engine.zone).hour) + (if (name.isEmpty()) "" else ", $name") + ".\n" + HomeList.countLine(items.size)
    val unread = Store.notice(this); val damage = if (unread == null) Store.damage(this) else null
    // files that were damaged or can't be read now: what it says, and how to put it away (null: it goes by itself once the file reads)
    val files = listOf(Triple("Your conversation with Atlas", Conversation.notice(this), { Conversation.dismissNotice(this) }.takeIf { !Conversation.isClosed() }),
        Triple("Conversations with your bots", Threads.notice(), { Threads.dismissNotice() }.takeIf { !Threads.isClosed() }), Triple("Your bots' jobs", Bots.notice(), { Bots.dismissNotice() }.takeIf { !Bots.isClosed() }))
    if (!p.drawn.isNew(listOf(items, pc, noBrain, unread, damage, files.map { it.second }))) return
    p.list.removeAllViews()
    fun add(v: View) = p.list.addView(v, LinearLayout.LayoutParams(MATCH, WRAP))
    if (unread != null) add(plainRow("Reminders and memories", unread, noteColor = WARM))
    if (damage != null) add(plainRow("Reminders and memories", "$damage Tap to put this message away.", noteColor = WARM) { Store.dismissDamage(this); fillHome(p) })
    for ((title, note, away) in files) if (note != null) { if (away == null) add(plainRow(title, note, noteColor = WARM)) else add(plainRow(title, "$note Tap to put this message away.", noteColor = WARM) { away(); fillHome(p) }) }
    for (it in items) add(when (it.kind) {
        HomeList.Kind.APPROVAL -> plainRow(it.title, it.note).apply { addView(approvalKeys(it.id, it.token), LinearLayout.LayoutParams(MATCH, WRAP).apply { topMargin = dp(10) }) }
        HomeList.Kind.PC -> plainRow(it.title, it.note, noteColor = WARM) { pcPage(it.id) }
        HomeList.Kind.LATE -> plainRow(it.title, "${it.note}, waiting for you", noteColor = WARM) { openLog() }
        HomeList.Kind.DUE -> plainRow(it.title, it.note) { openLog() }
        HomeList.Kind.QUESTION, HomeList.Kind.CHECK -> plainRow(it.title, it.note, noteColor = WARM) { openJob(it.id) }
        HomeList.Kind.DONE -> plainRow(it.title, it.note) { openJob(it.id) }
    })
    pc.forEach { (tid, title, note) -> add(plainRow(title, note, noteColor = MUTED) { pcPage(tid) }) }
    if (items.isEmpty()) add(text("Tap the star and talk, or write in Chat.", 15f, MUTED).apply { setPadding(0, 0, 0, dp(16)) })
    if (noBrain) add(plainRow("Atlas needs something to think with", "An AI key (Gemini's is free) or a model on this phone. Open Me.") { switchTab(2, 1) })
    add(plainRow("Reminders and memories", "Everything Atlas is keeping for you") { openLog() })
}

/** Bots: how many are at work, the Mind, then each bot with what it is doing and how far it is. */
internal fun MainActivity.fillBots(p: MindPage) {
    val bots = (listOf<String>(ThreadRules.ATLAS) + BotExtras.specialists.toList().sortedByDescending { b -> maxOf(Threads.directOf(b.optString("id"))?.updatedAt ?: 0L, b.optLong("updatedAt")) }.map { it.optString("id") })
        .map { id -> id to Threads.missionsOf(id).filter { !it.final } }
    val working = bots.count { (_, js) -> js.any { it.state !in BotRules.WAITING_ON_USER && it.state != BotRules.PAUSED } }; val asking = bots.count { (_, js) -> js.any { it.state in BotRules.WAITING_ON_USER } }
    p.title.text = BotLines.title(working, asking)
    val rows = bots.map { (id, js) -> botSays(id, js) }
    if (!p.drawn.isNew(listOf(rows.map { listOf(it.id, it.name, it.line.what, it.line.note, it.line.done, it.asks, it.unread) }, moreBotsSay()))) return
    p.list.removeAllViews()
    // whoever needs the user first, then whoever is at work; the rest as they were, latest first
    rows.sortedBy { if (it.asks) 0 else if (it.job) 1 else 2 }.forEach { p.list.addView(botRow(it), LinearLayout.LayoutParams(MATCH, WRAP)) }
    val more = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
    fillMoreBots(more); p.list.addView(more, LinearLayout.LayoutParams(MATCH, WRAP))
}

private class BotSays(val id: String, val name: String, val line: BotLines.Line, val job: Boolean, val asks: Boolean, val unread: Int)
private fun botSays(id: String, live: List<BotJob>): BotSays {
    val b = BotExtras.specialistById(id); val atlas = id == ThreadRules.ATLAS
    val j = live.firstOrNull { it.state in BotRules.WAITING_ON_USER } ?: live.firstOrNull { it.state == BotRules.RUNNING } ?: live.firstOrNull()
    val t = Threads.directOf(id); val last = ThreadRules.preview(t)
    val role = if (atlas) "Your chief of staff" else b?.optString("role")?.ifBlank { null } ?: "A bot of yours"
    return BotSays(id, if (atlas) "Atlas" else b?.optString("name")?.ifBlank { null } ?: "Bot", BotLines.of(j, role, last?.let { (if (it.from == ThreadRules.USER) "You: " else "") + it.text.replace(Regex("\\s+"), " ").take(120) }),
        j != null, j != null && j.state in BotRules.WAITING_ON_USER, t?.let { Threads.unread(it.id) } ?: 0)
}

private fun MainActivity.botRow(b: BotSays): View {
    val row = plainRow(b.name, "", titleColor = if (b.asks) WARM else FG) { startActivity(CrewActivity.bot(this, b.id)) }
    if (b.unread > 0) { val name = row.getChildAt(0); row.removeView(name); row.addView(LinearLayout(this).apply {
        gravity = Gravity.CENTER_VERTICAL; addView(name, LinearLayout.LayoutParams(0, WRAP, 1f)); addView(text(if (b.unread > 99) "99+ new" else "${b.unread} new", 13f, ACCENT_INK, SEMI))
    }, 0, LinearLayout.LayoutParams(MATCH, WRAP)) }
    fun say(s: String, c: Int) = row.addView(text(s, if (c == FG) 15.5f else 14f, c, keepEmoji = true).apply { maxLines = 2; ellipsize = TextUtils.TruncateAt.END; setLineSpacing(0f, 1.03f) }, LinearLayout.LayoutParams(MATCH, WRAP).apply { topMargin = dp(1) })
    say(b.line.what, if (b.job) FG else MUTED); if (b.line.note.isNotEmpty()) say(b.line.note, MUTED)
    b.line.done?.let { row.addView(bar(it, if (b.asks) Palette.NEEDS else GOLD), LinearLayout.LayoutParams(MATCH, dp(5)).apply { topMargin = dp(9) }) }
    row.contentDescription = listOf(b.name, b.line.what, b.line.note).filter { it.isNotBlank() }.joinToString(". ") + if (b.unread > 0) ". ${b.unread} unread" else ""
    return row
}

/** How far along: a thin bar, [part] of it lit. */
internal fun MainActivity.bar(part: Float, color: Int): View = View(this).apply {
    fun round(c: Int) = GradientDrawable().apply { setColor(c); cornerRadius = dp(3).toFloat() }
    background = android.graphics.drawable.LayerDrawable(arrayOf(round(withAlpha(FG, 34)), android.graphics.drawable.ClipDrawable(round(color), Gravity.START, android.graphics.drawable.ClipDrawable.HORIZONTAL).apply { level = (part.coerceIn(0f, 1f) * 10_000).toInt() }))
}

/** What a bot's row says; no screen in it, so it is tested. */
object BotLines {
    class Line(val what: String, val note: String, val done: Float?)
    private val WORDS = listOf("No", "One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine")
    /** The line at the top of the Bots page. */
    fun title(working: Int, asking: Int): String {
        fun n(k: Int) = "${WORDS.getOrNull(k) ?: k.toString()} bot${if (k == 1) "" else "s"}"
        return if (asking > 0) "${n(asking)} need${if (asking == 1) "s" else ""} you" else if (working > 0) "${n(working)} at work" else "Your team is ready"
    }
    /** [role] and [last] (its latest message) are for a bot with nothing to do. */
    fun of(j: BotJob?, role: String, last: String?): Line {
        if (j == null) return Line(last ?: role, if (last == null) "" else role, null)
        val total = j.plan.size; val did = j.plan.count { it.done }; val far = if (total > 0) did.toFloat() / total else null; val steps = if (total > 0) "$did of $total done" else ""
        return when (j.state) {
            BotRules.AWAITING_APPROVAL -> Line("Needs your OK", j.approval?.what ?: j.goal, 1f)
            BotRules.AWAITING_ANSWER -> Line("Has a question", j.question ?: j.goal, 1f)
            BotRules.NEEDS_REVIEW -> Line("Needs you to check this", j.goal, 1f)
            BotRules.PAUSED -> Line(j.goal, if (steps.isEmpty()) "Paused" else "Paused, $steps", far)
            else -> Line(j.goal, steps.ifEmpty { BotRules.label(j.state) }, far)
        }
    }
}

/** What is in a cluster of the Mind, and a way to its page. */
internal fun MainActivity.clusterSheet(p: MindData.Part) {
    val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
    // (who is online is looked at now: the Mind's own list may be from a while ago)
    val items = if (p.id == "devices") MindData.partsFrom(MindData.Src(devices = Mind.devices())).first { it.id == p.id }.items else p.items
    items.take(6).forEach { col.addView(plainRow(it.title, it.note, noteColor = if (it.note == "Needs you") WARM else MUTED), LinearLayout.LayoutParams(MATCH, WRAP)) }
    if (p.count > 6) col.addView(text("and ${p.count - 6} more", 14f, MUTED).apply { setPadding(0, dp(4), 0, 0) })
    sheet(null, p.name, if (p.count == 0) p.none else p.about, content = if (p.count == 0) null else col, primaryLabel = "Open ${p.name}", onPrimary = {
        when (p.tab) { "log" -> openLog(); "bots" -> switchTab(3, 0); else -> switchTab(2, 0) }
    }, secondaryLabel = "Close")
}

/** One job the PC is doing for the user: what it is at, with its screen one tap away. */
internal fun MainActivity.pcPage(tid: String) {
    val t = LinkTasks.outbox().optJSONObject(tid) ?: return showBanner("That one is finished.")
    fullPage("On your PC") { col, close ->
        col.gravity = Gravity.CENTER_HORIZONTAL
        val asks = t.optString("state") == "awaiting_approval"; val there = !asks && t.optString("state") in BotRules.WAITING_ON_USER   // (a question is answered on the PC)
        col.addView(MindView(this, day = !dark).apply { state = if (asks || there) MindState.NEEDS else MindState.WORKING }, LinearLayout.LayoutParams(dp(210), dp(210)))
        col.addView(text(if (asks) "Your PC needs your OK" else if (there) "Your PC needs you" else t.optString("line").ifEmpty { "Working on it" }, 26f, FG, HEAD).apply { gravity = Gravity.CENTER }, LinearLayout.LayoutParams(MATCH, WRAP).apply { bottomMargin = dp(20) })
        val c = card(); c.addView(text(t.optString("title").ifEmpty { t.optString("text") }.take(300), 16.5f, FG, SEMI, keepEmoji = true))
        if (asks) c.add(text("Read all of it and answer in Me, under Your Devices.", 14f, MUTED), 4)
        if (there) c.add(text("Its question can only be answered on the PC. You can get to it from here with “See the screen”.", 14f, MUTED), 4)
        val keys = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        keys.addView(pill("See the screen") { startActivity(Intent(this, LaptopActivity::class.java)) }, LinearLayout.LayoutParams(0, WRAP, 1f))
        if (asks) keys.addView(pill("Answer", gold = true) { close(); switchTab(2, 0) }, LinearLayout.LayoutParams(0, WRAP, 1f).apply { leftMargin = dp(8) })
        c.add(keys, 14); col.addView(c, LinearLayout.LayoutParams(MATCH, WRAP))
    }
}

/**
 * The bar at the bottom: Home, Chat, Bots, Me, in words, with a pane of glass that slides to the one you're on. A gold
 * point by Home says something there needs you while you're on another page.
 */
internal class NavBar(private val a: MainActivity) {
    private val row = LinearLayout(a).apply { orientation = LinearLayout.HORIZONTAL }
    private val pane = View(a)
    private val names = listOf(MainActivity.HOME to "Home", 0 to "Chat", 3 to "Bots", 2 to "Me")
    private val words = names.map { (id, n) -> TextView(a).apply {
        text = n; textSize = 15f; gravity = Gravity.CENTER; setSingleLine(true); isClickable = true
        setOnClickListener { performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY); a.switchTab(id, 0) }
    } }
    private val point = View(a)
    private var look = ""

    fun attach(nav: LinearLayout) {
        nav.removeAllViews(); nav.setPadding(0, 0, 0, 0); nav.background = null; nav.clipChildren = false
        val box = FrameLayout(a)
        val m = a.dp(6)
        box.addView(pane, FrameLayout.LayoutParams(0, a.dp(46), Gravity.CENTER_VERTICAL).apply { leftMargin = m })
        words.forEach { row.addView(it, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.MATCH_PARENT, 1f)) }
        box.addView(row, FrameLayout.LayoutParams(a.MATCH, a.MATCH).apply { leftMargin = m; rightMargin = m })
        box.addView(point, FrameLayout.LayoutParams(a.dp(7), a.dp(7)))
        nav.addView(box, LinearLayout.LayoutParams(a.MATCH, a.dp(58)))
        box.addOnLayoutChangeListener { _, l, _, r, _, ol, _, or, _ -> if (r - l != or - ol) box.post { place(false) } }
        point.visibility = View.GONE
    }

    private fun cell() = row.width / names.size
    private fun place(slide: Boolean) {
        if (row.width == 0) return
        val i = names.indexOfFirst { it.first == a.tab }; pane.visibility = if (i < 0) View.INVISIBLE else View.VISIBLE
        if (pane.layoutParams.width != cell()) { pane.layoutParams.width = cell(); pane.requestLayout() }
        val x = (i.coerceAtLeast(0) * cell()).toFloat(); pane.animate().cancel()
        if (slide && !Prefs.reduceMotion(a)) pane.animate().translationX(x).setDuration(260).setInterpolator(android.view.animation.DecelerateInterpolator(2f)).start() else pane.translationX = x
        val home = words[0]; val w = home.paint.measureText(home.text.toString()); point.translationX = a.dp(6) + cell() / 2f + w / 2 + a.dp(4); point.translationY = a.dp(17).toFloat()
    }

    fun show() {
        val now = "${Themes.current.id}|${a.dark}"
        if (now != look) {
            look = now; val r = a.dp(29).toFloat()
            (row.parent as View).background = android.graphics.drawable.LayerDrawable(arrayOf(
                GradientDrawable().apply { cornerRadius = r; setColor(if (a.dark) blend(a.BG, a.SURFACE, 0.7f) else blend(a.BG, Color.WHITE, 0.72f)) }, Finish(a.SURFACE, r, a.dark, a.resources.displayMetrics.density, glass = true)))
            pane.background = GradientDrawable().apply { cornerRadius = a.dp(23).toFloat(); setColor(withAlpha(a.FG, if (a.dark) 30 else 22)) }
            point.background = GradientDrawable().apply { cornerRadius = a.dp(4).toFloat(); setColor(Palette.NEEDS) }
        }
        names.forEachIndexed { i, (id, n) -> val on = id == a.tab; words[i].apply { setTextColor(if (on) a.FG else a.MUTED); typeface = if (on) a.SEMI else a.MED; contentDescription = n + if (on) ", current page" else "" } }
        val needs = a.tab != MainActivity.HOME && (Bots.jobs.any { it.parent == null && it.state in BotRules.WAITING_ON_USER } || LinkTasks.waiting(a).isNotEmpty())
        point.visibility = if (needs) View.VISIBLE else View.GONE; if (needs) words[0].contentDescription = "Home, something needs you"
        place(true)
    }
}
