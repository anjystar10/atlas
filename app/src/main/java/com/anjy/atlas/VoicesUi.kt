package com.anjy.atlas

import android.graphics.drawable.GradientDrawable
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.LinearLayout

/**
 * Me → Voices: free voices that run on this phone (LocalVoice.kt). Hear one, download it, use it, delete it. Every one of those is the
 * user's own press: this screen takes no touches from Atlas's AI (OwnScreen covers every screen of Atlas's), and nothing else in the app
 * calls the downloads. All voices are made up or freely licensed by their speakers; there is no way to add one from a recording.
 */
private var showAll = false
private var playing: String? = null

/** Before "See the Voices" or "More Voices" this lists only what the user has. */
internal fun MainActivity.voicesCard(): View {
    val c = card(); val list = try { LocalVoice.list(this) } catch (e: Exception) { c.addView(text("The list of voices couldn't be read (${e.message}).", 14f, MISS)); return c }
    val store = LocalVoice.store(this); val used = LocalVoice.used(this)
    c.addView(text(used?.let { "Atlas Speaks with ${it.name}" } ?: "Voices on This Phone", 18f, FG, HEAD))
    c.add(text(if (used != null) "On this phone, with no key and no internet. English only: other languages go to your other voices."
        else "They need no key, no internet once downloaded, and speak English only. Atlas keeps the voice it has until you press Use.", 14f, MUTED), 4)
    // the one he chose can't speak because files of it are missing: he sees that, and can let it go (or get it again below)
    val lost = if (used == null) LocalVoice.chosen(this) else null
    if (lost != null) {
        c.add(text("${lost.name} is the voice you chose, but files of it are missing, so another voice speaks.", 14f, MISS), 8)
        c.add(secondary("Stop Using ${lost.name}") { LocalVoice.use(this, null); render(keepScroll = true) }, 8)
    }
    LocalVoice.problem?.takeIf { used != null }?.let { c.add(text("${used!!.name} couldn't speak last time: $it. Your other voices speak for a while, then Atlas tries again.", 14f, MISS), 8) }
        ?: LocalVoice.speed?.takeIf { used != null }?.let { c.add(text("Last time, $it.", 13f, MUTED), 6) }
    if (used != null) {
        val names = LocalVoice.names(this)
        c.add(secondary(if (names.isEmpty()) "Teach It Names" else "Names It Knows (${names.size})") { teachNames() }, 12)
    }
    val unfit = LocalVoice.unfit(this)
    c.add(text(if (LocalVoice.backup(this) != null) "Daniel is Atlas's backup: when your other voices can't speak, he does."
        else "Atlas has no backup voice. With Daniel downloaded, he speaks when your other voices can't; without him, those replies are on the screen only.", 14f, MUTED), 8)
    // his own first, then by name: none is put forward over the voice Atlas already has (King Anjy, 2026-12-24)
    val mine = list.voices.filter { it.id == lost?.id || store.started(it) || LocalVoice.job?.id == it.id || LocalVoice.said.containsKey(it.id) || it.id == LocalVoice.DANIEL }.sortedBy { it.name }
    (if (showAll) mine + (list.voices - mine.toSet()).sortedBy { it.name } else mine).forEachIndexed { i, v ->
        c.add(View(this).apply { setBackgroundColor(LINE) }, if (i == 0) 14 else 12, MATCH, dp(1))
        c.add(voiceRow(v, list, store, used, unfit), 12)
    }
    val more = list.voices.size - mine.size
    if (more > 0) c.add(secondary(if (showAll) "Fewer Voices" else if (mine.isEmpty()) "See the Voices ($more)" else "More Voices ($more)") { showAll = !showAll; render(keepScroll = true) }, 14)
    val left = LocalVoice.leftover(this)
    if (left > 0) c.add(secondary("Free ${VoiceFetch.mb(left)} Left by Voices You Deleted") { LocalVoice.freeLeftover(this); render(keepScroll = true) }, 10)
    c.add(secondary("Who Made These Voices") {
        sheet(null, "Who Made These Voices", list.voices.flatMap { it.credits }.distinct().joinToString("\n\n") + "\n\nONNX Runtime by Microsoft runs them. Licence: MIT.\n\nTurning words into sounds follows Misaki by hexgrad. Licence: Apache-2.0.\n\nThe licences are in the app in full.", primaryLabel = "Close")
    }, 10)
    return c
}

private fun MainActivity.voiceRow(v: VoiceList.Item, list: VoiceList, store: VoiceStore, used: VoiceList.Item?, tooSmall: String?): View {
    val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
    val ready = store.ready(v); val inUse = used?.id == v.id; val job = LocalVoice.job; val mineJob = job?.id == v.id
    val top = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
    val words = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
    words.addView(text(v.name, 16f, FG, if (inUse) SEMI else MED))
    words.addView(text("${v.accent} ${if (v.man) "man" else "woman"}. ${v.about}.", 13f, MUTED))
    top.addView(words, LinearLayout.LayoutParams(0, WRAP, 1f))
    if (inUse || (ready && v.id == LocalVoice.DANIEL)) top.addView(text(if (inUse) "In Use" else "Backup", 13f, ACCENT, SEMI))
    col.addView(top)

    val unfit = if (ready) null else tooSmall
    val missing = store.missing(v); val begun = store.begun(v)
    if (mineJob) {
        val line = text("", 13f, MUTED); val bar = Progress(this)
        col.add(line, 8); col.add(bar, 6, MATCH, dp(6))
        val tick = object : Runnable { override fun run() {
            val j = LocalVoice.job; if (j == null || j.id != v.id) return
            line.text = "Downloading: ${VoiceFetch.mb(j.here)} of ${VoiceFetch.mb(v.size)}"; bar.part = j.here.toFloat() / v.size
            bar.postDelayed(this, 500)
        } }
        bar.addOnAttachStateChangeListener(object : View.OnAttachStateChangeListener {
            override fun onViewAttachedToWindow(x: View) { tick.run() }
            override fun onViewDetachedFromWindow(x: View) { x.removeCallbacks(tick) }
        })
    } else if (unfit != null) col.add(text(unfit, 13f, MUTED), 6)
    else if (!ready) col.add(text(when {
        begun > 0 && store.started(v) -> "${VoiceFetch.mb(begun)} of ${VoiceFetch.mb(missing)} is here. It goes on from there."
        else -> VoiceFetch.mb(missing) + (if (missing < v.size) ", since it shares the rest with a voice you have" else "") + if (LocalVoice.metered(this)) ". You're on mobile data; Wi-Fi is better." else "."
    }, 13f, MUTED), 6)
    LocalVoice.said[v.id]?.let { col.add(text(it, 13f, MISS), 6) }

    val row = mutableListOf<View>()
    row.add(secondary(if (playing == v.id) "Stop" else "Hear") { hear(v) }.apply { contentDescription = "Hear ${v.name}" })
    when {
        mineJob -> row.add(secondary("Cancel") { LocalVoice.cancel() })
        inUse -> row.add(secondary("Stop Using") { LocalVoice.use(this, null); showBanner("Atlas's other voices speak again."); render(keepScroll = true) })
        ready -> row.add(secondary("Use") { useVoice(v) }.apply { contentDescription = "Use ${v.name}" })
        unfit == null && job == null -> (if (begun > 0 && store.started(v)) "Continue" else "Download").let { word ->
            row.add(secondary(word) { fetchVoice(v, missing - begun) }.apply { contentDescription = "$word ${v.name}" })
        }
    }
    val keys = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
    row.forEachIndexed { i, b -> keys.addView(b, LinearLayout.LayoutParams(0, ViewGroup.LayoutParams.MATCH_PARENT, 1f).apply { if (i > 0) leftMargin = dp(8) }) }
    col.add(keys, 10)
    // who made it, and Delete beside it, smaller and apart from the keys above
    val foot = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
    val delete = job == null && store.started(v)   // (a download may share its files)
    if (delete) foot.addView(text(v.credit, 12f, MUTED), LinearLayout.LayoutParams(0, WRAP, 1f))
    if (delete) foot.addView(secondary("Delete") { deleteVoice(v, inUse) }.apply { contentDescription = "Delete ${v.name}" }, LinearLayout.LayoutParams(WRAP, WRAP).apply { leftMargin = dp(12) })
    if (foot.childCount > 0) col.add(foot, 10)
    return col
}

private fun MainActivity.again() { if (!isFinishing && !isDestroyed && tab == 2) render(keepScroll = true) }

/** A few seconds of the voice, from the app itself: it's the same before and after downloading. */
private fun MainActivity.hear(v: VoiceList.Item) {
    if (playing == v.id) { playing = null; Voice.hush(); again(); return }
    playing = v.id
    Voice.sample(this, v.sample) { ok -> if (playing == v.id) playing = null; if (!ok) showBanner("${v.name}'s sample couldn't be played.", MUTED); again() }
    again()
}

private fun MainActivity.teachNames() {
    var v = LocalVoice.namesText(this)
    sheet(null, "How Names Are Said", "One per line: the name, =, and how it sounds. Put the loud part in capitals (Anjy = AN-jee), or write a word that sounds the same (Siobhan = Shivawn).",
        content = field("Anjy = AN-jee", v, multi = true) { v = it }, primaryLabel = "Save", onPrimary = { LocalVoice.setNames(this, v); render(keepScroll = true) }, secondaryLabel = "Cancel")
}

private fun MainActivity.useVoice(v: VoiceList.Item) {
    LocalVoice.use(this, v.id); playing = null
    Voice.speak(this, "Good day. I'm Atlas, and this is how I sound now.") { again() }
    render(keepScroll = true)
}

private fun MainActivity.fetchVoice(v: VoiceList.Item, bytes: Long) {
    fun go(agreed: Boolean) { LocalVoice.download(this, v, agreed) {
        val why = LocalVoice.said[v.id]
        if (why != null) showBanner(why, MISS) else if (LocalVoice.store(this).ready(v)) showBanner(if (v.id == LocalVoice.DANIEL) "Daniel is here. He speaks when your other voices can't; press Use to hear him always." else "${v.name} is here. Press Use to have Atlas speak with it.", DONE)
        again()
    }; render(keepScroll = true) }
    if (LocalVoice.metered(this)) sheet(null, "Download on Mobile Data?", "${v.name} is ${VoiceFetch.mb(bytes)}, and you're not on Wi-Fi.", primaryLabel = "Download", onPrimary = { go(true) }, secondaryLabel = "Not Now")
    else go(false)
}

/** The offer of Daniel, once, the first time he was needed. His own press downloads him, like any voice. */
internal fun MainActivity.offerDaniel() {
    if (!LocalVoice.offerDue(this)) return
    val v = LocalVoice.item(this, LocalVoice.DANIEL) ?: return; val store = LocalVoice.store(this); val bytes = store.missing(v) - store.begun(v)
    LocalVoice.offered(this)
    sheet(null, VoiceRules.DANIEL_OFFER, "${VoiceRules.DANIEL_ABOUT} ${VoiceFetch.mb(bytes)}.",
        primaryLabel = "Download", onPrimary = { fetchVoice(v, bytes) }, secondaryLabel = "Not Now")
}

private fun MainActivity.deleteVoice(v: VoiceList.Item, inUse: Boolean) = sheet(null, "Delete ${v.name}?",
    (if (v.id == LocalVoice.DANIEL) VoiceRules.DANIEL_DELETE + " " else "") + (if (inUse) "Atlas goes back to the voice it had before. " else "") + "You can download it again whenever you like.", primaryLabel = "Delete", primaryColor = MISS, onPrimary = {
        LocalVoice.delete(applicationContext, v); render(keepScroll = true)
    }, secondaryLabel = "Keep")

/** How much is here: a thin line that fills in the theme's own colour. */
private class Progress(private val a: MainActivity) : View(a) {
    var part = 0f; set(v) { field = v.coerceIn(0f, 1f); contentDescription = "${(field * 100).toInt()} percent"; invalidate() }
    private val back = GradientDrawable().apply { setColor(a.LINE) }
    private val fill = GradientDrawable().apply { setColor(a.ACCENT) }
    override fun onDraw(c: android.graphics.Canvas) {
        val r = height / 2f
        back.cornerRadius = r; back.setBounds(0, 0, width, height); back.draw(c)
        if (part > 0f) { fill.cornerRadius = r; fill.setBounds(0, 0, maxOf(height, (width * part).toInt()), height); fill.draw(c) }
    }
}
