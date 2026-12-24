package com.anjy.atlas

import android.app.Activity
import android.content.Context
import android.content.Intent
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.Paint
import android.graphics.Typeface
import android.hardware.biometrics.BiometricManager
import android.hardware.biometrics.BiometricPrompt
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.CancellationSignal
import android.os.SystemClock
import android.text.Editable
import android.text.InputType
import android.text.TextWatcher
import android.view.Gravity
import android.view.View
import android.view.WindowInsets
import android.view.WindowManager
import android.widget.CheckBox
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import android.window.OnBackInvokedDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.async
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.suspendCancellableCoroutine
import kotlinx.coroutines.withTimeoutOrNull
import kotlin.coroutines.resume
import kotlin.math.ceil
import kotlin.math.roundToInt

/** The last thing in Me. */
internal fun MainActivity.eraseCard() {
    body.add(secondary("Erase Atlas…") { EraseActivity.open(this) }.apply { setTextColor(MISS) }, 28)
    body.add(text("Atlas on this phone forgets everything about you, and keeps what it needs to work. It shows you everything first.", 13f, MUTED).apply { gravity = Gravity.CENTER }, 10)
}

/**
 * Erase Atlas, step by step: what goes and what stays, with a copy to save first; typing ERASE ATLAS and the red button;
 * the phone's own fingerprint, face or PIN; ten seconds with Cancel. The rules are in EraseRules.kt.
 *
 * Only a hand on this phone gets through: it opens only from the button in Me ([open]), never from a notification, a link,
 * a tool or another device; the touch filter of 0.12.3 drops Atlas's own taps (OwnScreen, set for every screen in
 * AtlasApp); the two buttons that lead on follow the 700 ms rule (AllowTap); while the laptop controls the phone nothing
 * goes on; and nothing can be read or pressed through a screen service, a screenshot or something lying over it.
 */
class EraseActivity : Activity() {
    companion object {
        private const val COPY = 41
        private var asked = 0L
        fun open(from: Context) { asked = SystemClock.uptimeMillis(); from.startActivity(Intent(from, EraseActivity::class.java)) }
        /** Was the button in Me pressed just now? Each press opens it once. */
        private fun opened(): Boolean { val ok = asked != 0L && SystemClock.uptimeMillis() - asked < 5_000; asked = 0L; return ok }
        internal const val RED = 0xFFB3243A.toInt()
    }

    private val scope = CoroutineScope(SupervisorJob() + Dispatchers.Main)
    private var dark = true
    private val p get() = if (dark) Palette.DARK else Palette.LIGHT
    private val warm get() = if (dark) Palette.NEEDS else p.warm
    private lateinit var col: LinearLayout
    private var flow: EraseRules.Flow? = null
    private var inFront = false
    private var picking = false
    /** The copy saved in this visit: where, and its fingerprint. */
    private var copy: Pair<Uri, String>? = null
    private var copyNote: Pair<String, Boolean>? = null
    private var saved = false
    private var found: Erase.Found? = null

    private fun dp(v: Int) = (v * resources.displayMetrics.density).roundToInt()

    override fun onCreate(b: Bundle?) {
        super.onCreate(b)
        if (!opened()) { finish(); return }
        window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)   // no screenshot, and black to the laptop's view of this phone
        Themes.load(this)
        val mode = Store.getString(this, "theme2") ?: Store.read(this) { it.settings.theme }
        dark = mode != "light" && (mode != "system" || resources.configuration.uiMode and android.content.res.Configuration.UI_MODE_NIGHT_MASK == android.content.res.Configuration.UI_MODE_NIGHT_YES)
        onBackInvokedDispatcher.registerOnBackInvokedCallback(OnBackInvokedDispatcher.PRIORITY_DEFAULT) { finish() }
        col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(20), dp(18), dp(20), dp(28)) }
        val root = FrameLayout(this).apply {
            addView(ScrollView(this@EraseActivity).apply { isVerticalScrollBarEnabled = false; isFillViewport = true; addView(col) }, FrameLayout.LayoutParams(-1, -1))
            background = Backdrop.drawable(p.bg, dark, p.pool); filterTouchesWhenObscured = true
            // Atlas's own screen service, and any other that isn't there for someone who needs it, sees nothing here (Android 14)
            if (Build.VERSION.SDK_INT >= 34) setAccessibilityDataSensitive(View.ACCESSIBILITY_DATA_SENSITIVE_YES)
        }
        setContentView(root)
        window.setBackgroundDrawable(android.graphics.drawable.ColorDrawable(p.bg)); window.statusBarColor = Color.TRANSPARENT; window.navigationBarColor = Color.TRANSPARENT
        window.setDecorFitsSystemWindows(false)
        if (!dark) window.insetsController?.setSystemBarsAppearance(android.view.WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS or android.view.WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS, android.view.WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS or android.view.WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS)
        root.setOnApplyWindowInsetsListener { v, i -> val s = i.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.ime()); v.setPadding(s.left, s.top, s.right, s.bottom); WindowInsets.CONSUMED }
        first()
    }
    override fun onResume() { super.onResume(); inFront = true }
    override fun onPause() { super.onPause(); inFront = false }
    /** Put away: whatever was under way stops. (Android's own PIN screen and file picker lie over this one, so they don't count.) */
    override fun onStop() { super.onStop(); if (flow?.proving != true && !picking && ::col.isInitialized) finish() }
    override fun onDestroy() { flow?.cancel(); scope.cancel(); super.onDestroy() }

    // ------------------------------------------------------------------ pieces

    private fun text(s: String, size: Float, color: Int = p.fg, face: Typeface = Type.body(this)) = TextView(this).apply { text = s; textSize = size; setTextColor(color); typeface = face; setLineSpacing(0f, 1.1f) }
    private fun LinearLayout.put(v: View, top: Int = 0) = addView(v, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(top) })
    private fun card() = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(18), dp(14), dp(18), dp(16)); background = Finish(p.surface, dp(22).toFloat(), dark, resources.displayMetrics.density, glass = true) }
    private fun pill(label: String, fill: Int?, ink: Int) = TextView(this).apply {
        text = label; textSize = 16f; typeface = Type.medium(this@EraseActivity); gravity = Gravity.CENTER; minHeight = dp(54); setPadding(dp(20), dp(14), dp(20), dp(14)); setTextColor(ink); isClickable = true; isFocusable = true
        background = Finish(fill ?: p.surface, -1f, dark, resources.displayMetrics.density, glass = fill == null)
        // where the keyboard is: a line around the pill, not Android's square
        defaultFocusHighlightEnabled = false
        foreground = android.graphics.drawable.StateListDrawable().apply { addState(intArrayOf(android.R.attr.state_focused), android.graphics.drawable.GradientDrawable().apply { cornerRadius = 999f; setStroke(dp(2), p.accentInk) }) }
    }
    private fun away(label: String = "Cancel", main: Boolean = false) = OwnScreen.always(pill(label, if (main) p.main else null, if (main) p.mainInk else p.fg)).apply { setOnClickListener { finish() } }
    private fun page(title: String, note: String) { col.removeAllViews(); col.put(text(title, Type.TITLE, p.fg, Type.semi(this))); col.put(text(note, Type.BODY, p.muted), 8) }
    private fun many(n: Int, one: String, more: String = one + "s") = "%,d %s".format(java.util.Locale.US, n, if (n == 1) one else more)
    private fun size(b: Long) = when { b < 1_000_000 -> "${maxOf(1, b / 1000)} KB"; b < 1_000_000_000 -> "${b / 1_000_000} MB"; else -> "%.1f GB".format(java.util.Locale.US, b / 1e9) }

    private fun whenSaid(ms: Long): String { val d = java.time.Instant.ofEpochMilli(ms).atZone(java.time.ZoneId.systemDefault()); val t = "%02d:%02d".format(java.util.Locale.US, d.hour, d.minute)
        return if (d.toLocalDate() == java.time.LocalDate.now()) "today at $t" else "on ${d.dayOfMonth} ${d.month.getDisplayName(java.time.format.TextStyle.FULL, java.util.Locale.UK)}${if (d.toLocalDate() < java.time.LocalDate.now().minusDays(300)) " ${d.year}" else ""} at $t" }

    // ------------------------------------------------------------------ 1. what goes, what stays

    private fun first() {
        flow?.cancel(); flow = null
        page("Erase Atlas", "Looking at what is here…"); col.put(away(), 24)
        scope.launch {
            // first a sync, so that the page can say what has gone up and who was there; it doesn't wait long for it
            if (Sync.linked(this@EraseActivity)) { val s = async(Dispatchers.IO) { try { Sync.runOnce(applicationContext) } catch (_: Exception) {} }; withTimeoutOrNull(8_000) { s.await() } }
            val f = try { Erase.look(applicationContext) } catch (_: Exception) { page("Erase Atlas", "Atlas couldn't read what is here just now, so nothing can be erased. Try again."); col.put(away("Close"), 24); return@launch }
            found = f; first(f, try { Erase.waits(applicationContext) } catch (_: Exception) { listOf("Atlas couldn't check that nothing is at work, so it erases nothing. Try again.") })
        }
    }
    private fun first(f: Erase.Found, waits: List<String>) {
        page("Erase Atlas", "Atlas on this phone forgets everything about you. What it needs to work stays, so there is nothing to download again. This can't be undone.")
        fun rows(title: String, ink: Int, l: List<Pair<String, String>>) = card().also { c -> c.put(text(title, Type.LABEL, ink, Type.semi(this))); l.forEach { (a, b) -> c.put(text(a, Type.BODY, p.fg, Type.medium(this)), 10); c.put(text(b, Type.LABEL, p.muted), 1) } }
        val link = EraseRules.linkWords(f.link, System.currentTimeMillis(), ::whenSaid)
        col.put(rows("What goes", p.fg, listOf(
            "Your chats" to many(f.messages, "message"),
            "Reminders, memories and the Log" to "${many(f.reminders, "reminder")}, ${many(f.memories, "memory", "memories")}, ${many(f.log, "Log entry", "Log entries")}",
            "Your bots" to "${many(f.bots, "bot")}, ${many(f.jobs, "job")}, and the websites they are signed in to",
            "The files your bots made" to if (f.botFiles.first == 0) "none" else "${many(f.botFiles.first, "file")}, ${size(f.botFiles.second)}. On a phone they are kept inside Atlas, so they go too: first save the ones you want from Bots → Library",
            "Keys and sign-ins" to many(f.keys, "AI key") + ", " + many(f.signIns, "saved sign-in") + (if (f.email) ", your email account" else "") + (if (f.connections > 0) ", " + many(f.connections, "connection") else ""),
            "Trading" to if (f.trading == 0) "no account set up" else "${many(f.trading, "account")} with their keys, plans and limits, and the history of your trades. Nothing changes at the broker",
            "What Atlas learned from you" to "The words you taught it, how you talk, and kept recordings",
            "Settings" to "How Atlas looks and sounds, and which voice you picked",
        )), 18)
        col.put(rows("What stays", p.accentInk, listOf(
            link.device, link.cloud,
            "What Atlas needs to work" to (if (f.voices == 0L) "Atlas itself" else "${size(f.voices)}: the voices you downloaded, the wake word and the offline model. Nothing has to be downloaded again") + ". The permissions you gave it in Android stay until you change them there",
            *(if (f.coins) arrayOf("Your coins on Bybit" to "They are yours and stay on Bybit. Atlas only forgets the account") else emptyArray()),
            "Voices Atlas made in your AI accounts" to "Delete them at that service",
        )), 12)
        link.warn.forEach { col.put(text(it, Type.BODY, warm), 14) }
        Sync.code(this)?.let { code -> col.put(card().also { c ->
            c.put(text("Your link code", Type.BODY, p.fg, Type.medium(this)))
            val note = text("Linking again needs it, and erasing takes it off this phone. Keep it somewhere safe, away from other people.", Type.LABEL, p.muted); c.put(note, 3)
            var shown = false
            c.put(pill("Show the Code", null, p.fg).apply { setOnClickListener {
                if (!shown) { shown = true; note.text = code; note.typeface = Type.mono(context); note.setTextColor(p.fg); note.setTextIsSelectable(true); text = "Copy It" }
                else { getSystemService(android.content.ClipboardManager::class.java).setPrimaryClip(android.content.ClipData.newPlainText("Atlas link code", code).apply { description.extras = android.os.PersistableBundle().apply { putBoolean(android.content.ClipDescription.EXTRA_IS_SENSITIVE, true) } }); text = "Copied" }
            } }, 12)
        }, 12) }
        col.put(card().also { c ->
            c.put(text("Save a copy first", Type.BODY, p.fg, Type.medium(this)))
            val n = copyNote; c.put(text(n?.first ?: "A file you can open and read: chats, reminders, memories, the Log, bots and settings. Atlas takes out the keys, passwords and link code it knows, so keep those yourself. One shorter than 6 characters can stay, so look it over before you share it. Atlas can't load it back in yet.", Type.LABEL, if (n == null) p.muted else if (n.second) p.done else warm), 3)
            c.put(pill("Save a Copy…", null, p.fg).apply { setOnClickListener {
                picking = true; startActivityForResult(Intent(Intent.ACTION_CREATE_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("application/json").putExtra(Intent.EXTRA_TITLE, "Atlas copy ${java.time.LocalDate.now()}.json"), COPY)
            } }, 12)
        }, 12)
        if (f.saved.first > 0) col.put(card().also { c -> c.put(CheckBox(this).apply {
            text = "Also delete the pictures and downloads Atlas saved on this phone (${many(f.saved.first, "file")}, ${size(f.saved.second)}, in Pictures/Atlas and Download/Atlas). Left alone unless you tick this."
            textSize = Type.LABEL; setTextColor(p.fg); typeface = Type.body(context); buttonTintList = android.content.res.ColorStateList.valueOf(p.accentInk); setPadding(dp(8), 0, 0, 0); isChecked = saved; setOnCheckedChangeListener { _, on -> saved = on } }) }, 12)
        val stops = waits + listOfNotNull(noLock()); stops.forEach { col.put(text(it, Type.BODY, warm), 14) }
        val no = away()
        if (stops.isEmpty()) { val token = "erase:on:" + SystemClock.uptimeMillis(); col.put(AllowTap.guard(pill("Continue", p.main, p.mainInk), { token }) { second(null) }, 18) }
        else col.put(pill("Check Again", null, p.fg).apply { setOnClickListener { first() } }, 18)
        col.put(no, 10)
    }

    override fun onActivityResult(code: Int, result: Int, data: Intent?) {
        super.onActivityResult(code, result, data); picking = false
        val to = data?.data; if (code != COPY || result != RESULT_OK || to == null) return
        copyNote = "Saving…" to true; again()
        scope.launch {
            try {
                val (sha, shut) = Erase.saveCopy(applicationContext, to, found?.savedAt.orEmpty()); copy = to to sha
                copyNote = "Saved and read back. Keep it somewhere safe; Atlas can't load it back in yet." + (if (shut.isEmpty()) "" else " Atlas couldn't open your ${shut.joinToString(" and ")} just now, so one of those that you wrote in a chat can still be in the copy.") to true
            } catch (_: Erase.BadPlace) { copy = null; copyNote = "That folder can be deleted with Atlas, so the copy wouldn't last there. Pick another place." to false }
            catch (_: Exception) { copy = null; copyNote = "The copy couldn't be saved and checked, so don't rely on it. Try another place." to false }
            again()
        }
    }
    private fun again() { val f = found ?: return; if (flow == null) { val y = (col.parent as ScrollView).scrollY; scope.launch { first(f, try { Erase.waits(applicationContext) } catch (_: Exception) { listOf("Atlas couldn't check that nothing is at work, so it erases nothing. Try again.") }); (col.parent as ScrollView).scrollTo(0, y) } } }

    // ------------------------------------------------------------------ 2. the word, and the red button

    private fun second(problem: String?) {
        val f = EraseRules.Flow({ SystemClock.elapsedRealtime() }, { Erase.waits(applicationContext) },
            { copy?.let { (at, sha) -> if (Erase.copyThere(applicationContext, at, sha)) null else { copy = null; copyNote = null; "The copy you saved isn't there any more, so nothing was erased. Save it again, or go on without it." } } }, { inFront && !isFinishing })
        flow?.cancel(); flow = f
        page("Type ${EraseRules.WORD}", "Then the phone checks that it's you, and you get ten seconds to change your mind." + if (saved) " The pictures and downloads Atlas saved go too." else "")
        val go = pill("Erase Atlas", RED, Color.WHITE).apply { alpha = .4f; isEnabled = false }
        val word = object : EditText(this) { override fun onTextContextMenuItem(id: Int) = if (id == android.R.id.paste || id == android.R.id.pasteAsPlainText) false else super.onTextContextMenuItem(id) }.apply {   // typed by him, not put there
            hint = EraseRules.WORD; textSize = 21f; typeface = Type.semi(context); gravity = Gravity.CENTER; setTextColor(p.fg); setHintTextColor(p.faint); setSingleLine(); setPadding(dp(14), dp(14), dp(14), dp(14)); letterSpacing = .05f
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_CHARACTERS or InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS; background = Finish(p.surface2, dp(16).toFloat(), dark, resources.displayMetrics.density, glass = true)
            addTextChangedListener(object : TextWatcher { override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {} override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
                override fun afterTextChanged(s: Editable?) { val ok = s.toString() == EraseRules.WORD; go.isEnabled = ok; go.alpha = if (ok) 1f else .4f } })
        }
        col.put(word, 20); problem?.let { col.put(text(it, Type.BODY, warm), 14) }
        val token = "erase:go:" + SystemClock.uptimeMillis()
        col.put(AllowTap.guard(go, { token }) {
            if (flow !== f) return@guard
            val typed = word.text.toString(); go.isEnabled = false; word.isEnabled = false; go.text = "Checking…"
            scope.launch { val no = f.go(typed) { itsHim() }; if (flow === f && !isFinishing) { if (no == null) count(f) else second(no) } }
        }, 20)
        col.put(away(), 10); word.requestFocus()
    }

    // ------------------------------------------------------------------ 3. it's him: the phone's own fingerprint, face or PIN

    private val auth = BiometricManager.Authenticators.BIOMETRIC_STRONG or BiometricManager.Authenticators.DEVICE_CREDENTIAL
    private fun noLock(): String? = if (getSystemService(BiometricManager::class.java).canAuthenticate(auth) != BiometricManager.BIOMETRIC_SUCCESS) "This phone has no screen lock, so Atlas can't check that it's you, and it erases nothing. Set a PIN in Android's settings, then try again." else null
    /** null: yes. Anything else is why not; a phone without a screen lock can't tell, so it erases nothing. */
    private suspend fun itsHim(): String? {
        noLock()?.let { return it }
        val said = suspendCancellableCoroutine<String?> { c ->
            val stop = CancellationSignal(); c.invokeOnCancellation { stop.cancel() }
            BiometricPrompt.Builder(this).setTitle("Erase Atlas on this phone").setSubtitle("Confirm that it's you").setConfirmationRequired(true).setAllowedAuthenticators(auth).build()
                .authenticate(stop, mainExecutor, object : BiometricPrompt.AuthenticationCallback() {
                    override fun onAuthenticationSucceeded(r: BiometricPrompt.AuthenticationResult?) { if (c.isActive) c.resume(null) }
                    override fun onAuthenticationError(code: Int, s: CharSequence?) { if (c.isActive) c.resume("You didn't confirm it's you, so nothing was erased.") }
                })
        }
        // back from Android's PIN screen: a moment for this one to be in front again
        if (said == null) for (i in 1..30) { if (inFront) break; delay(100) }
        return said
    }

    // ------------------------------------------------------------------ 4. ten seconds, starting on Cancel

    private fun count(f: EraseRules.Flow) {
        currentFocus?.let { getSystemService(android.view.inputmethod.InputMethodManager::class.java).hideSoftInputFromWindow(it.windowToken, 0) }
        page("Erasing in", "Nothing has been erased yet.")
        val ring = Ring(this); col.addView(ring, LinearLayout.LayoutParams(dp(190), dp(190)).apply { gravity = Gravity.CENTER_HORIZONTAL; topMargin = dp(36); bottomMargin = dp(36) })
        val no = away(main = true); col.put(no); no.requestFocus()
        scope.launch {
            while (true) {
                when (val t = f.tick()) {
                    is EraseRules.Tick.Left -> { ring.show(t.ms); delay(150) }
                    is EraseRules.Tick.Stopped -> { if (!isFinishing) { page("It stopped", t.why); col.put(away("Close"), 24) }; return@launch }
                    EraseRules.Tick.Now -> {
                        page("Erasing…", "Atlas closes now and opens again as new. If the phone goes off, it finishes the next time Atlas starts.")
                        window.decorView.post { try { Erase.begin(this@EraseActivity, saved) }
                            catch (_: EraseRules.NotBegun) { page("Nothing was erased", "Atlas couldn't start erasing, and took it back."); col.put(away("Close"), 24) }
                            // too late to go back: he is told, and Atlas closes before it writes anything more
                            catch (_: EraseRules.Certain) { page("Atlas will be erased", "Something went wrong while closing Atlas, but the erase has begun and can't be stopped any more. Atlas closes now. It erases itself the next time it starts."); window.decorView.postDelayed({ finishAndRemoveTask(); Erase.leave() }, 6_000) } }
                        return@launch
                    }
                }
            }
        }
    }
    /** The seconds, in a ring that runs out. */
    private inner class Ring(c: Context) : View(c) {
        private var ms = EraseRules.COUNT_MS
        private val line = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; strokeWidth = dp(8).toFloat(); strokeCap = Paint.Cap.ROUND }
        private val num = Paint(Paint.ANTI_ALIAS_FLAG).apply { textAlign = Paint.Align.CENTER; typeface = Type.semi(c); textSize = 64 * resources.displayMetrics.scaledDensity; color = p.fg }
        private val glow = Paint(Paint.ANTI_ALIAS_FLAG)
        fun show(left: Long) { ms = left; contentDescription = "${ceil(left / 1000.0).toInt()}"; invalidate() }
        override fun onDraw(c: Canvas) {
            val r = width / 2f; val e = dp(14).toFloat()
            glow.shader = android.graphics.RadialGradient(r, r, r, withAlpha(p.pool, 70), withAlpha(p.pool, 0), android.graphics.Shader.TileMode.CLAMP); c.drawCircle(r, r, r, glow)
            line.color = p.line; c.drawCircle(r, r, r - e, line)
            line.color = p.accentInk; c.drawArc(e, e, width - e, height - e, -90f, 360f * ms / EraseRules.COUNT_MS, false, line)
            c.drawText("${ceil(ms / 1000.0).toInt()}", r, r - (num.ascent() + num.descent()) / 2, num)
        }
    }
}
