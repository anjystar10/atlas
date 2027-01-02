package com.anjy.atlas

import android.Manifest
import android.app.Activity
import android.content.ActivityNotFoundException
import android.content.ClipData
import android.content.ClipboardManager
import android.content.Intent
import android.content.pm.PackageManager
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.net.Uri
import android.os.Build
import android.os.Bundle
import android.os.PowerManager
import android.provider.Settings
import android.speech.RecognizerIntent
import android.text.Editable
import android.text.InputType
import android.text.TextWatcher
import android.view.Gravity
import android.view.HapticFeedbackConstants
import android.view.View
import android.view.ViewGroup
import android.view.inputmethod.EditorInfo
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import com.anjy.atlas.core.AtlasState
import com.anjy.atlas.core.Engine
import com.anjy.atlas.core.Task
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.cancel
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.time.Instant
import java.time.LocalDate
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale
import kotlin.math.roundToInt

/**
 * Atlas's main screen: Home (what needs you, HomeUi.kt), Chat, Bots and Me, with the Log a tap away from Home, and the
 * talking screen over them (TalkUi.kt). How it looks and moves is Stoa's own UI code (glass surfaces, page turns, pop-ups),
 * in Atlas's blues and violets.
 */
class MainActivity : Activity() {

    // Stoa's two looks share one layout in two materials, in Atlas's blue and violet. Night: blue-black, cool white ink,
    // colour only in glowing pieces. Day: frosted glass panels on a lavender-blue page, navy-black ink, dark glass buttons.
    // BLUE is the ink of actions (white pills at night, navy-black by day); ON is the text on it. ACCENT is Atlas's violet.
    internal var dark = true
    internal var BG = Color.parseColor("#05050F")
    internal var SURFACE = Color.parseColor("#0E0F22")
    internal var SURFACE2 = Color.parseColor("#17193A")
    internal var LINE = Color.parseColor("#262A52")
    internal var FG = Color.parseColor("#EEF0FF")
    internal var MUTED = Color.parseColor("#9BA1C9")
    /** Text on an ink or coloured fill. */
    internal var ON = Color.parseColor("#06061A")
    internal var DONE = Color.parseColor("#5BD6A6")
    internal var MISS = Color.parseColor("#FF6B81")
    internal var BLUE = Color.parseColor("#EEF0FF")      // ink: actions, links, selection
    internal var ACCENT = Color.parseColor("#8B6CFF")    // Atlas's violet: highlights, check-ins, warnings
    internal var GOLD = Color.parseColor("#6FA8FF")      // the second light: sky blue
    /** Gold, only for what needs you. As words by day it is a deep amber (gold itself can't be read on a light page). */
    internal var WARM = Color.parseColor("#F2B866")
    /** The accent for small text and links (a lighter tint at night, so it reads on dark glass). */
    internal var ACCENT_INK = Color.parseColor("#A594FF")
    /** Quieter than MUTED: the smallest notes. */
    internal var FAINT = Color.parseColor("#7C81AD")
    internal var STEEL = Color.parseColor("#17193A")     // neutral tag fill
    internal var NAVBG = Color.parseColor("#15162E")

    /** The main button and the chosen one of a few, and the words on them (Palette.main). */
    internal val MAIN get() = (if (dark) Palette.DARK else Palette.LIGHT).main
    internal val MAIN_INK get() = (if (dark) Palette.DARK else Palette.LIGHT).mainInk

    internal fun applyPalette() {
        val mode = Store.getString(this, "theme2") ?: Store.read(this) { it.settings.theme }.takeIf { it in setOf("dark", "light", "system") } ?: "dark"
        val systemDark = (resources.configuration.uiMode and android.content.res.Configuration.UI_MODE_NIGHT_MASK) ==
            android.content.res.Configuration.UI_MODE_NIGHT_YES
        dark = mode == "dark" || (mode == "system" && systemDark)
        // both looks are set in full every time: switching back from light to dark (without restarting the
        // screen) must put every dark colour back, not just the ones a fresh start happens to begin with
        // every colour comes from the one palette (Design.kt); both looks are set in full every time, so switching
        // back from light to dark (without restarting the screen) puts every colour back
        // >>> themes: the chosen colour theme (Me → Look) supplies both looks; see tools/themes.json
        Themes.load(this); shownTheme = Themes.current.id
        val p = if (dark) Palette.DARK else Palette.LIGHT
        BG = p.bg; SURFACE = p.surface; SURFACE2 = p.surface2; LINE = p.line; FG = p.fg; MUTED = p.muted; FAINT = p.faint
        DONE = p.done; MISS = p.danger; ACCENT = p.accent; ACCENT_INK = p.accentInk; GOLD = p.blue; WARM = if (dark) Palette.NEEDS else p.warm
        ON = p.bg; BLUE = p.fg   // ON is the ink on BLUE (= fg) pills, so the page colour reads on it at full contrast
        if (!dark) {
            // by day: frosted glass panels on the theme's page colour, dark ink, dark glass buttons
            STEEL = p.surface2; NAVBG = p.fg
        } else {
            STEEL = p.surface2; NAVBG = p.nav
        }
        LIGHT_GLASS = hex(Palette.LIGHT.surface); LIGHT_FIELD = hex(Palette.LIGHT.surface2)
        // <<< themes
    }

    private var shownTheme = ""
    private fun hex(c: Int) = String.format("#%06X", c and 0xFFFFFF)

    /** Light mode's panels: frosted glass (white at about 45%) seen over the lavender-blue page. */
    internal var LIGHT_GLASS = "#DDDFF5"
    /** Light mode's text fields: clearer glass, a shade brighter than the panels they sit on. */
    internal var LIGHT_FIELD = "#E9EAF9"

    /** A quieter button's background: a pane of glass, clear at night and frosted by day. [radius] < 0 means a pill. */
    internal fun quietBg(radius: Float = -1f): android.graphics.drawable.Drawable = finished(SURFACE, radius, glass = true)
    /** Words and icons on a quieter button. */
    internal fun quietInk() = FG
    internal fun quietMuted() = MUTED

    internal val MATCH = ViewGroup.LayoutParams.MATCH_PARENT
    internal val WRAP = ViewGroup.LayoutParams.WRAP_CONTENT

    // Type (see Design.kt): Onest everywhere, at three weights; Geist Mono for code.
    /** Titles, the greeting and big words. */
    internal val HEAD by lazy { Type.semi(this) }
    internal val SEMI get() = HEAD
    /** Buttons, labels, names in a list. */
    internal val MED by lazy { Type.medium(this) }
    /** Big numbers. */
    internal val NUM get() = MED
    internal val BODY by lazy { Type.body(this) }
    internal val MONO by lazy { Type.mono(this) }

    internal lateinit var scroll: ScrollView
    internal lateinit var morph: MorphView
    internal lateinit var body: LinearLayout
    internal lateinit var pageHost: FrameLayout
    internal lateinit var snap: android.widget.ImageView
    internal lateinit var glow: GlowRingView
    internal lateinit var nav: LinearLayout
    internal lateinit var confetti: ConfettiView
    internal lateinit var banner: TextView
    internal var tab = HOME

    // ---------------------------------------------------------------- helpers

    internal fun dp(v: Int) = (v * resources.displayMetrics.density).roundToInt()

    internal fun rounded(color: Int, radius: Int, stroke: Int? = null, strokeW: Int = 1) = GradientDrawable().apply {
        setColor(color); cornerRadius = dp(radius).toFloat()
        if (stroke != null) setStroke(dp(strokeW), stroke)
    }

    internal fun dialogTheme() = if (dark) android.R.style.Theme_DeviceDefault_Dialog_Alert else android.R.style.Theme_DeviceDefault_Light_Dialog_Alert

    /** Behind every page and behind the phone's own bars: one pool of light (Backdrop). */
    private fun ground() = Backdrop.drawable(BG, dark, (if (dark) Palette.DARK else Palette.LIGHT).pool)
    private fun ground0(w: Float, h: Float) = Backdrop.pool(w, h, BG, dark, (if (dark) Palette.DARK else Palette.LIGHT).pool)
    private fun clearBars() { window.statusBarColor = Color.TRANSPARENT; window.navigationBarColor = Color.TRANSPARENT; window.isNavigationBarContrastEnforced = false }

    /** A soft panel: rounded, no outline in dark mode, a whisper of light across the top. [c] is the corner radius. */
    internal fun cut(color: Int, c: Int = 20, stroke: Int? = LINE, colors: IntArray? = null, all: Boolean = false, topLine: Int? = null): GradientDrawable =
        (if (colors != null) GradientDrawable(GradientDrawable.Orientation.TL_BR, colors) else GradientDrawable().apply { setColor(color) }).apply {
            cornerRadius = dp(c).toFloat()
            if (stroke != null) setStroke(dp(1), stroke)
        }

    /** Button face lit from above, sitting on a darker edge: it reads as something you can press. */
    internal fun face(color: Int, radius: Int) = GradientDrawable(GradientDrawable.Orientation.TOP_BOTTOM,
        intArrayOf(blend(Color.WHITE, color, 0.12f), color)).apply { cornerRadius = dp(radius).toFloat() }

    internal fun metal(c: Int = 14, pressed: Boolean = false): android.graphics.drawable.Drawable =
        rounded(if (pressed) soft(BLUE, BG, 0.18f) else BLUE, 999)

    /** Neutral tag. */
    internal fun steel(c: Int = 8) = cut(STEEL, c, null)

    internal fun shade(c: Int, f: Float = 0.78f) = Color.rgb((Color.red(c) * f).toInt(), (Color.green(c) * f).toInt(), (Color.blue(c) * f).toInt())

    /** Raised surface: a darker edge peeking out underneath, like a physical key. */
    internal fun slab(color: Int, radius: Int, edge: Int, depth: Int, border: Int? = null): android.graphics.drawable.Drawable {
        val plain = color == SURFACE || color == SURFACE2 || color == BG
        return if (plain) StoneDrawable(color, dp(radius + 4).toFloat(), dark, resources.displayMetrics.density, border?.takeIf { dark }, page = BG)
        else rounded(color, radius + 4, border, 1)
    }

    /** Pressable raised surface: the top sinks onto its edge while pressed. */
    internal fun pressable(color: Int, radius: Int, edge: Int, border: Int? = null, depth: Int = 4) = android.graphics.drawable.StateListDrawable().apply {
        addState(intArrayOf(android.R.attr.state_pressed), rounded(blend(color, FG, 0.08f), radius + 4, border, 1))
        addState(intArrayOf(), slab(color, radius, edge, depth, border))
    }

    private val symbolWords = mapOf("✕" to "Close", "🗑" to "Delete", "›" to "Next", "‹" to "Back", "✏️" to "Edit", "💡" to "How to do it", "▶" to "Play",
        "+" to "Add", "＋" to "Add", "✓" to "Selected", "⇄" to "Swap", "🌙" to "Low Day", "📏" to "Measure", "🔒" to "Locked")

    internal fun text(s: String, size: Float = 15f, color: Int = FG, face: Typeface? = null, keepEmoji: Boolean = false) = LText(this).apply {
        val f = face ?: BODY
        // The app speaks in words: emoji ("🎯 Quests", "Lock In 🔥") are dropped, now and whenever the words change. What
        // people type themselves (a question, a chat message, a food's name) is shown as typed ([keepEmoji]).
        plain = !keepEmoji
        text = L.t(s)
        textSize = size; setTextColor(color); typeface = f
        if (f !== MONO) letterSpacing = if (size >= 26f) -0.02f else if (size >= 18f) -0.01f else 0f
        // a lone symbol means nothing to a screen reader: give it its word (a caller can still set its own)
        symbolWords[s.trim()]?.let { contentDescription = L.t(it) }
        setLineSpacing(0f, if (size <= 18f) 1.12f else 0.92f)
        // one-word titles and big numbers never break mid-word: they shrink to fit a narrow phone or large text
        if (s.isNotBlank() && !s.trim().contains(' ') && ((f === HEAD && size >= 22f) || (f === NUM && size >= 26f))) fitLine(minOf(16f, size))
    }

    internal fun eyebrow(s: String) = text(noEmoji(L.t(s)), 15f, MUTED, SEMI).apply { plain = true }

    /** A chart's name on the left and its latest value on the right. */
    internal fun chartHead(title: String, value: String): View = LinearLayout(this).apply {
        orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL
        addView(eyebrow(title), LinearLayout.LayoutParams(0, WRAP, 1f))
        addView(text(value, 15f, FG, NUM))
    }

    /** "🎯 Quests" → "Quests". Only strips a leading emoji followed by words; a lone emoji stays. */
    internal fun plainTitle(s: String): String {
        val e = firstEmoji(s) ?: return s
        val rest = s.trim().removePrefix(e).trimStart('\uFE0F', ' ')
        return if (rest.isNotEmpty() && rest.first().isLetterOrDigit()) rest else s
    }

    /** A glass panel: you see the light behind it, it catches light on top, and it leans under your finger. */
    /** A surface: a hairline panel on black at night, frosted glass by day. Calm: it doesn't lean or glow. */
    internal fun card(color: Int = SURFACE): LinearLayout = TiltLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        tiltOn = false
        // by day the panel is see-through glass: no drop shadow, which would show through it as a smudge; its bright
        // rim and the light across its top are what lift it off the page
        background = StoneDrawable(color, dp(26).toFloat(), dark, resources.displayMetrics.density, page = BG)
        setPadding(dp(20), dp(20), dp(20), dp(20))
    }

    /** A tile lit in its own colour (steps, food, league, heart): a glowing panel at night, a tint of it by day. */
    internal fun tile(kind: Glow): LinearLayout = LinearLayout(this).apply {
        orientation = LinearLayout.VERTICAL
        background = GlowDrawable(kind, dark, dp(28).toFloat(), resources.displayMetrics.density)
        if (!dark) { elevation = dp(5).toFloat(); outlineProvider = android.view.ViewOutlineProvider.BACKGROUND; if (Build.VERSION.SDK_INT >= 28) { outlineAmbientShadowColor = Color.argb(50, 0, 0, 0); outlineSpotShadowColor = Color.argb(80, Color.red(kind.orb), Color.green(kind.orb), Color.blue(kind.orb)) } }
        clipToOutline = true
        setPadding(dp(16), dp(15), dp(16), dp(15))
    }
    /** Text on a tile: white over its glow at night; by day a deep shade of the tile's own colour over its lighter tint. */
    internal fun tileInk(kind: Glow) = if (dark) Color.WHITE else GlowDrawable.dayInk(kind)
    internal fun tileSub(kind: Glow) = if (dark) Color.argb(215, 255, 255, 255) else (tileInk(kind) and 0x00FFFFFF) or (205 shl 24)
    /** The empty part of a bar or ruler on a tile. */
    internal fun tileTrack(kind: Glow) = if (dark) Color.argb(56, 255, 255, 255) else (tileInk(kind) and 0x00FFFFFF) or (44 shl 24)

    /** The streak card's stage: glass, rising embers and a travelling rim of light. */
    /** By day the stage sits a shade deeper than the page. */
    internal val STREAK_BROWN = Color.parseColor("#B9BCE4")
    internal fun stage(): StageLayout = StageLayout(this, if (dark) SURFACE else STREAK_BROWN, dark, BLUE, ACCENT).apply {
        orientation = LinearLayout.VERTICAL
        still = Prefs.reduceMotion(this@MainActivity); tiltOn = !still
        if (!dark) elevation = dp(8).toFloat()
        outlineProvider = object : android.view.ViewOutlineProvider() {
            override fun getOutline(v: View, o: android.graphics.Outline) { o.setRoundRect(0, 0, v.width, v.height, dp(26).toFloat()) }
        }
        setPadding(dp(20), dp(22), dp(20), dp(22))
    }

    /** One entrance per page: the first sections fade in and rise a little, one after another. */
    internal fun enterPage() {
        if (Prefs.reduceMotion(this)) return
        var i = 0
        for (k in 0 until body.childCount) {
            val v = body.getChildAt(k)
            if (i > 5) break
            v.alpha = 0f; v.translationY = dp(12).toFloat()
            v.animate().alpha(1f).translationY(0f).setStartDelay(i * 40L).setDuration(280)
                .setInterpolator(android.view.animation.DecelerateInterpolator(2f)).start()
            i++
        }
    }

    internal fun LinearLayout.add(v: View, top: Int = 0, width: Int = MATCH, height: Int = WRAP) {
        // Top-level sections get extra air so the page reads in clear blocks, not a wall.
        val gap = if (this === body && top >= 12) (top * 1.6f).roundToInt() else top
        addView(v, LinearLayout.LayoutParams(width, height).apply { topMargin = dp(gap) })
    }

    /** The main action: a raised blue key that presses down. */
    internal fun sunrise(radius: Int): android.graphics.drawable.Drawable = android.graphics.drawable.StateListDrawable().apply {
        addState(intArrayOf(android.R.attr.state_pressed), metal(radius, pressed = true)); addState(intArrayOf(), metal(radius))
    }

    /** The main action: a pill in the main button's colour (or a status colour), words that read on it. */
    internal fun primary(label: String, colorAsked: Int = BLUE, onClick: () -> Unit) = LText(this).apply {
        val gold = colorAsked == Palette.NEEDS
        // green buttons don't fit the look: a "done"-coloured button is drawn like every other main action
        val color = if (colorAsked == DONE || colorAsked == BLUE) MAIN else colorAsked
        plain = true
        text = L.t(label); textSize = 16f; typeface = MED; gravity = Gravity.CENTER
        val plain = color == SURFACE2 || color == SURFACE || color == STEEL
        setTextColor(when { gold -> Palette.NEEDS_INK; plain -> quietInk(); color == MAIN -> MAIN_INK; else -> inkOn(color) })
        background = if (plain) quietBg() else finished(color)
        minHeight = dp(56)
        setPadding(dp(20), dp(15), dp(20), dp(15))
        pressFx()
        setOnClickListener { it.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY); onClick() }
    }

    /** A quieter action: a glass pill. */
    internal fun secondary(label: String, onClick: () -> Unit) = LText(this).apply {
        plain = true
        text = L.t(label); textSize = 15f; typeface = MED; gravity = Gravity.CENTER
        setTextColor(quietInk())
        background = quietBg()
        minHeight = dp(50)
        setPadding(dp(18), dp(13), dp(18), dp(13))
        pressFx()
        setOnClickListener { it.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY); onClick() }
    }

    internal fun field(hint: String, value: String, numeric: Boolean = false, multi: Boolean = false, decimal: Boolean = false, onChange: (String) -> Unit) =
        EditText(this).apply {
            this.hint = L.t(hint); setText(value)
            setTextColor(FG); setHintTextColor(MUTED); textSize = 16f; typeface = BODY
            background = rounded(if (dark) SURFACE2 else Color.parseColor(LIGHT_FIELD), 16, LINE)
            setPadding(dp(16), dp(14), dp(16), dp(14))
            inputType = when {
                decimal -> InputType.TYPE_CLASS_NUMBER or InputType.TYPE_NUMBER_FLAG_DECIMAL
                numeric -> InputType.TYPE_CLASS_NUMBER
                multi -> InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES or InputType.TYPE_TEXT_FLAG_MULTI_LINE
                else -> InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES
            }
            if (multi) {
                // a writing box: starts at two lines, grows to six, then scrolls inside, the text kept within its edges
                minLines = 2; maxLines = 6; gravity = Gravity.TOP or Gravity.START
                isVerticalScrollBarEnabled = true; setHorizontallyScrolling(false)
            }
            addTextChangedListener(object : TextWatcher {
                override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
                override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
                override fun afterTextChanged(s: Editable?) { onChange(s?.toString() ?: "") }
            })
        }

    internal fun chip(label: String, selected: Boolean, color: Int = BLUE) = LText(this).apply {
        plain = true
        text = L.t(label); textSize = 14f; typeface = MED; gravity = Gravity.CENTER
        setTextColor(if (selected) (if (color == BLUE) MAIN_INK else Color.WHITE) else FG)
        background = if (selected) Finish(if (color == BLUE) MAIN else color, -1f, dark, resources.displayMetrics.density) else Finish(SURFACE, -1f, dark, resources.displayMetrics.density, glass = true)
        setPadding(dp(15), dp(10), dp(15), dp(10))
    }

    /** Chips that wrap onto new lines by their real width, so labels never squash into a column. */
    internal fun chipGroup(options: List<Pair<String, String>>, isOn: (String) -> Boolean, onTap: (String) -> Unit): FlowLayout {
        val box = FlowLayout(this, dp(8), dp(10))
        fun build() {
            box.removeAllViews()
            options.forEach { (key, label) ->
                val c = chip(label, isOn(key))
                c.setOnClickListener { it.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY); onTap(key); build() }
                box.addView(c)
            }
        }
        build()
        return box
    }

    // >>> themes
    /** The four colour themes side by side, each a small picture of itself in the current light/dark look. */
    private fun themeSwatches(): View = LinearLayout(this).apply {
        orientation = LinearLayout.HORIZONTAL
        Themes.ALL.forEachIndexed { i, t ->
            val p = if (dark) t.dark else t.light
            val on = t.id == Themes.current.id
            val tile = LinearLayout(this@MainActivity).apply {
                orientation = LinearLayout.VERTICAL; gravity = Gravity.CENTER_HORIZONTAL
                setPadding(dp(6), dp(8), dp(6), dp(8))
                background = rounded(p.bg, 16, if (on) p.accent else withAlpha(p.fg, 40), if (on) 2 else 1)
                // a page, a panel with a line of text, and the theme's accent and secondary
                val panel = LinearLayout(this@MainActivity).apply {
                    orientation = LinearLayout.VERTICAL; setPadding(dp(6), dp(6), dp(6), dp(6)); background = rounded(p.surface, 10)
                    addView(View(this@MainActivity).apply { background = rounded(p.fg, 99) }, LinearLayout.LayoutParams(MATCH, dp(4)))
                    addView(View(this@MainActivity).apply { background = rounded(p.muted, 99) }, LinearLayout.LayoutParams(dp(22), dp(4)).apply { topMargin = dp(4) })
                }
                addView(panel, LinearLayout.LayoutParams(MATCH, WRAP))
                val dots = LinearLayout(this@MainActivity).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER }
                dots.addView(View(this@MainActivity).apply { background = rounded(p.accent, 99) }, LinearLayout.LayoutParams(dp(14), dp(14)))
                dots.addView(View(this@MainActivity).apply { background = rounded(p.blue, 99) }, LinearLayout.LayoutParams(dp(14), dp(14)).apply { leftMargin = dp(4) })
                addView(dots, LinearLayout.LayoutParams(WRAP, WRAP).apply { topMargin = dp(8) })
                addView(text(t.name.substringBefore(" & ").removePrefix("Atlas "), 12f, p.fg, if (on) SEMI else MED).apply {
                    gravity = Gravity.CENTER; maxLines = 1; plain = true
                }, LinearLayout.LayoutParams(WRAP, WRAP).apply { topMargin = dp(6) })
                isClickable = true; pressFx()
                contentDescription = t.name + if (on) ", " + L.t("chosen") else ""
                setOnClickListener {
                    if (t.id == Themes.current.id) return@setOnClickListener
                    haptic(); Themes.set(this@MainActivity, t); relook()
                }
            }
            addView(tile, LinearLayout.LayoutParams(0, WRAP, 1f).apply { if (i > 0) leftMargin = dp(8) })
        }
    }
    // <<< themes

    internal fun haptic() {
        if (!Prefs.haptics(this)) return
        val v = window.decorView
        if (Build.VERSION.SDK_INT >= 30) v.performHapticFeedback(HapticFeedbackConstants.CONFIRM)
        else v.performHapticFeedback(HapticFeedbackConstants.LONG_PRESS)
    }

    /** A short note at the bottom with an Undo, gone after five seconds. */
    internal fun undoBanner(msg: String, undo: () -> Unit) {
        val root = confetti.parent as ViewGroup
        root.findViewWithTag<View>("undoBar")?.let { root.removeView(it) }
        val bar = LinearLayout(this).apply {
            tag = "undoBar"; orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL
            background = Finish(if (dark) blend(SURFACE2, FG, 0.08f) else FG, -1f, dark, resources.displayMetrics.density)
            setPadding(dp(20), dp(10), dp(8), dp(10)); alpha = 0f; translationY = dp(14).toFloat()
        }
        bar.addView(text(noEmoji(L.t(msg)), 14f, if (dark) FG else BG, MED).apply { maxLines = 1; ellipsize = android.text.TextUtils.TruncateAt.END }, LinearLayout.LayoutParams(0, WRAP, 1f))
        val gone = Runnable { bar.animate().alpha(0f).setDuration(200).withEndAction { root.removeView(bar) }.start() }
        bar.addView(OwnScreen.always(text("Undo", 14f, if (dark) ACCENT_INK else Palette.DARK.accentInk, SEMI)).apply {
            setPadding(dp(14), dp(6), dp(14), dp(6))
            setOnClickListener { bar.removeCallbacks(gone); root.removeView(bar); undo() }
        })
        root.addView(bar, FrameLayout.LayoutParams(MATCH, WRAP, Gravity.BOTTOM).apply { leftMargin = dp(16); rightMargin = dp(16); bottomMargin = dp(92) })
        bar.animate().alpha(1f).translationY(0f).setDuration(140).start()
        bar.postDelayed(gone, 5000)
    }

    internal fun showBanner(msg: String, asked: Int = BLUE) {
        // always above whatever is open (a pop-up, the workout), so a message is never hidden behind it
        banner.bringToFront(); banner.translationZ = dp(60).toFloat()
        // good news is said in ink, not green; the message itself is plain words, no picture in front
        val color = if (asked == DONE) BLUE else asked
        banner.text = noEmoji(L.t(msg))
        // the same glass finish as the buttons, so a message looks like part of the app
        banner.background = Finish(color, -1f, dark, resources.displayMetrics.density)
        banner.setTextColor(if (color == BLUE) ON else inkOn(color))
        banner.animate().cancel()
        // quick in, a moment to read, quick out
        banner.alpha = 0f; banner.translationY = -dp(12).toFloat()
        banner.animate().alpha(1f).translationY(0f).setStartDelay(0).setDuration(140).withEndAction {
            banner.animate().alpha(0f).setStartDelay(maxOf(2400L, msg.length * 45L)).setDuration(220).start()
        }.start()
    }

    /** A short message in the app's own pill (not the phone's grey toast). */
    internal fun toast(s: String) = showBanner(s, BLUE)
    /** Tabs in the order they appear (and swipe): Home, Chat, Bots, Me. (The Log, 1, is a page off Home.) */
    internal val order: List<Int> get() = listOf(HOME, 0, 3, 2)
    internal fun pos(id: Int) = order.indexOf(id)

    private val navBar by lazy { NavBar(this).also { it.attach(nav) } }
    internal fun renderNav() = navBar.show()

    /**
     * Page changes, tapped or swiped, turn the page over like a card: the page you're leaving turns away on its
     * upright middle line until it's edge-on, and the new page turns in from the other side (460 ms). A swipe turns
     * the page a little with your finger first; let go past a quarter of the way, or flick, and it turns over;
     * otherwise it settles back. With Reduce Motion on, the pages simply cross-fade.
     */
    internal var switching = false
    private var swipeFrom = -1
    private var slideAnim: (() -> Unit)? = null

    /**
     * Our own frame clock for page transitions. Android's animators obey the phone's "animation scale"
     * (battery saver and some phones turn it off, which made changes jump straight to the end);
     * this runs on real time, one step per screen frame. Returns a cancel function.
     */
    internal fun tween(from: Float, to: Float, dur: Long, interp: android.animation.TimeInterpolator, update: (Float) -> Unit, end: () -> Unit): () -> Unit {
        // the clock starts once the first frame has been drawn, not when asked: drawing a long page for the first
        // time can take a moment, and the change should still play in full rather than jump ahead
        var t0 = -1L
        var first = true
        var cancelled = false
        val step = object : Runnable {
            override fun run() {
                if (cancelled) return
                if (first) { first = false; update(from + (to - from) * interp.getInterpolation(0f)); pageHost.postOnAnimation(this); return }
                if (t0 < 0) t0 = android.os.SystemClock.uptimeMillis()
                val k = ((android.os.SystemClock.uptimeMillis() - t0).toFloat() / dur.coerceAtLeast(1)).coerceIn(0f, 1f)
                update(from + (to - from) * interp.getInterpolation(k))
                if (k < 1f) pageHost.postOnAnimation(this) else end()
            }
        }
        pageHost.postOnAnimation(step)
        return { cancelled = true }
    }

    /** The visible part of the page as a picture (the background behind it is shared, so it isn't included). */
    private fun pageBitmap(): android.graphics.Bitmap? {
        val w = pageHost.width; val h = pageHost.height
        if (w == 0 || h == 0) return null
        val bmp = try { android.graphics.Bitmap.createBitmap(w, h, android.graphics.Bitmap.Config.ARGB_8888) } catch (e: Throwable) { null } ?: return null
        val cv = android.graphics.Canvas(bmp)
        cv.translate(0f, -scroll.scrollY.toFloat())
        body.draw(cv)
        // the Mind is drawn by the graphics chip, so a picture of the page has a hole where it is
        page?.takeIf { it.list.isAttachedToWindow }?.mind?.let { m -> m.snapshot()?.let { b ->
            val at = android.graphics.Rect(0, 0, m.width, m.height); body.offsetDescendantRectToMyCoords(m, at); cv.drawBitmap(b, null, at, android.graphics.Paint(android.graphics.Paint.FILTER_BITMAP_FLAG)); b.recycle()
        } }
        return bmp
    }

    /** A far-off camera, so a page turning in 3D keeps a gentle perspective. */
    private fun cameraFor(v: View) { v.cameraDistance = 9000f * resources.displayMetrics.density }

    internal fun dragPage(dx: Float, y: Float = 0f) {
        if (switching || tab !in order) return
        val w = pageHost.width.toFloat()
        if (swipeFrom == -1) {
            if (!pageHost.isAttachedToWindow || w == 0f) return
            swipeFrom = tab
            cameraFor(scroll)
        }
        val dir = if (dx < 0) 1 else -1
        val edge = pos(swipeFrom) + dir !in order.indices
        // the page turns a little with the finger; at the first and last tab it only gives a bit, like a rubber band
        if (Prefs.reduceMotion(this)) { body.translationX = dx * (if (edge) 0.12f else 0.2f); return }
        scroll.rotationY = if (edge) (dx / w * 18f).coerceIn(-8f, 8f) else (dx / w * 70f).coerceIn(-40f, 40f)
    }

    internal fun releasePage(dx: Float, vx: Float, x: Float, y: Float) {
        if (switching || swipeFrom == -1) return
        val w = pageHost.width.toFloat().coerceAtLeast(1f)
        val dir = if (dx < 0) 1 else -1
        val target = pos(swipeFrom) + dir
        val flung = kotlin.math.abs(vx) > 700 * resources.displayMetrics.density && (vx < 0) == (dx < 0)
        swipeFrom = -1
        if (target in order.indices && (kotlin.math.abs(dx) > w * 0.25f || flung)) {
            val to = order[target]
            haptic()
            slideTo(to, dir)
        } else {
            settleBack()
        }
    }

    private fun settleBack() {
        val fromR = scroll.rotationY; val fromX = body.translationX
        if (fromR == 0f && fromX == 0f) return
        switching = true
        slideAnim = tween(0f, 1f, 240, android.view.animation.DecelerateInterpolator(1.6f), { p ->
            scroll.rotationY = fromR * (1 - p); body.translationX = fromX * (1 - p)
        }) { scroll.rotationY = 0f; body.translationX = 0f; switching = false; slideAnim = null }
    }

    /** Nav taps slide to the tapped tab. */
    internal fun switchTab(to: Int, dir: Int) {
        if (to !in order || to == tab || switching || swipeFrom != -1) return
        slideTo(to, if (dir == 0) (if (pos(to) > pos(tab)) 1 else -1) else dir)
    }

    /** The Log, a page of its own: Back returns to Home. */
    internal fun openLog() { if (tab != 1 && !switching && swipeFrom == -1) slideTo(1, 1) }

    internal fun morphTo(to: Int, dir: Int, @Suppress("UNUSED_PARAMETER") ox: Float, @Suppress("UNUSED_PARAMETER") oy: Float) = slideTo(to, dir)

    internal fun slideTo(to: Int, dir: Int) {
        slideAnim?.invoke(); slideAnim = null
        // forward (to the right in the nav) turns the page to the left: its right edge comes towards you
        val g = if (dir < 0) -1f else 1f
        val startR = scroll.rotationY
        val old = if (pageHost.isAttachedToWindow && pageHost.width > 0) pageBitmap() else null
        scroll.rotationY = 0f; scroll.scaleX = 1f; scroll.scaleY = 1f; scroll.alpha = 1f
        body.translationX = 0f; body.alpha = 1f
        switching = old != null
        tab = to; render(); scroll.scrollTo(0, 0)
        if (old == null) { switching = false; return }
        val reduce = Prefs.reduceMotion(this)
        snap.setImageBitmap(old); snap.visibility = View.VISIBLE
        snap.translationX = 0f; snap.alpha = 1f; snap.scaleX = 1f; snap.scaleY = 1f; snap.rotationY = startR
        snap.bringToFront()
        fun done() {
            snap.visibility = View.GONE; snap.setImageBitmap(null); snap.clearColorFilter(); snap.rotationY = 0f; snap.scaleX = 1f; snap.scaleY = 1f; snap.alpha = 1f
            old.recycle()
            scroll.rotationY = 0f; scroll.scaleX = 1f; scroll.scaleY = 1f; scroll.alpha = 1f
            scroll.setLayerType(View.LAYER_TYPE_NONE, null)
            switching = false; slideAnim = null
        }
        if (reduce) {
            scroll.alpha = 0f
            slideAnim = tween(0f, 1f, 160, android.view.animation.LinearInterpolator(), { p -> snap.alpha = 1f - p; scroll.alpha = p }) { done() }
            return
        }
        cameraFor(snap); cameraFor(scroll)
        // the page darkens a little as it turns edge-on, as a card does when it turns away from the light
        val shade = android.graphics.Paint()
        fun dim(deg: Float): Int = (kotlin.math.sin(Math.toRadians(kotlin.math.abs(deg).toDouble())) * 120).toInt().coerceIn(0, 255)
        scroll.alpha = 0f
        scroll.setLayerType(View.LAYER_TYPE_HARDWARE, shade)
        slideAnim = tween(0f, 1f, 380, android.view.animation.LinearInterpolator(), { p ->
            val depth = 1f - 0.07f * kotlin.math.sin(Math.PI * p).toFloat()
            if (p < 0.5f) {
                val k = p / 0.5f
                val r = startR + (-90f * g - startR) * k * k
                snap.rotationY = r; snap.scaleX = depth; snap.scaleY = depth
                snap.setColorFilter(android.graphics.Color.argb(dim(r), 0, 0, 0), android.graphics.PorterDuff.Mode.SRC_ATOP)
            } else {
                if (snap.visibility == View.VISIBLE) { snap.visibility = View.INVISIBLE; scroll.alpha = 1f }
                val k = (p - 0.5f) / 0.5f
                val r = 90f * g * (1f - k) * (1f - k) * (1f - k)
                scroll.rotationY = r; scroll.scaleX = depth; scroll.scaleY = depth
                val a = dim(r)
                shade.colorFilter = if (a == 0) null else android.graphics.PorterDuffColorFilter(android.graphics.Color.argb(a, 0, 0, 0), android.graphics.PorterDuff.Mode.SRC_ATOP)
                scroll.setLayerPaint(shade)
            }
        }) { done() }
    }

    // ---------------------------------------------------------------- sheets (replace stock dialogs)

    /** Where the last tap landed (screen coordinates): a pop-up opens out of the button that was tapped. */
    internal var lastTapX = -1f
    internal var lastTapY = -1f
    override fun dispatchTouchEvent(ev: android.view.MotionEvent): Boolean {
        if (ev.actionMasked == android.view.MotionEvent.ACTION_DOWN || ev.actionMasked == android.view.MotionEvent.ACTION_UP) { lastTapX = ev.rawX; lastTapY = ev.rawY }
        return super.dispatchTouchEvent(ev)
    }

    /**
     * A pop-up in the app's own style: a floating card over a dimmed page. It grows out of the button that opened it
     * and settles with a little spring; closing, it shrinks back and fades. Returns a function that closes it.
     */
    internal fun sheet(icon: String?, title: String, message: String?, content: View? = null,
                      primaryLabel: String? = "OK", primaryColor: Int = BLUE, onPrimary: () -> Unit = {},
                      secondaryLabel: String? = null, onSecondary: () -> Unit = {}, secondaryLess: Boolean = true, locked: Boolean = false,
                      /** Runs once when the sheet closes, however it closes (a button, ✕, a tap outside, Back). */
                      onClose: (() -> Unit)? = null,
                      /** The request the first button says yes to, if it does: a tap must then count as one on Allow (AllowTap). */
                      asks: String? = null,
                      /** What the second button would delete, if it does: its tap must count as one on Allow too. */
                      secondaryAsks: String? = null,
                      /** The first button lets Atlas, or another device, do more from now on: only his own hand presses it (RealHand). */
                      wider: Boolean = false): () -> Unit {
        val root = confetti.parent as ViewGroup
        val scrim = FrameLayout(this).apply { background = Shade(root, Color.argb(if (dark) 170 else 110, 0, 0, 0)); isClickable = true; alpha = 0f }
        val d = resources.displayMetrics.density
        val panel = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = SheetDrawable(SURFACE, dp(30).toFloat(), dark, d)
            elevation = dp(24).toFloat(); outlineProvider = android.view.ViewOutlineProvider.BACKGROUND
            setPadding(dp(22), dp(10), dp(22), dp(20)); isClickable = true
        }
        var closed = false
        var closeRef: () -> Unit = {}
        val close: () -> Unit = {
            if (!closed) {
                closed = true
                backStack.remove(closeRef)
                scrim.animate().alpha(0f).setDuration(150).withEndAction { root.removeView(scrim) }.start()
                panel.animate().scaleX(0.96f).scaleY(0.96f).alpha(0f).translationY(dp(12).toFloat()).setDuration(140)
                    .setInterpolator(android.view.animation.AccelerateInterpolator(1.4f)).start()
                onClose?.invoke()
            }
        }
        // a locked sheet can't be waved away: tapping outside does nothing and Back keeps it up
        var hold: () -> Unit = {}
        hold = { backStack.add(hold) }
        closeRef = if (locked) hold else close; backStack.add(closeRef)
        if (!locked) scrim.setOnClickListener { close() }
        panel.addView(View(this).apply { background = rounded(if (dark) Color.argb(60, 255, 255, 255) else Color.argb(40, 0, 0, 0), 999) },
            LinearLayout.LayoutParams(dp(38), dp(4)).apply { gravity = Gravity.CENTER_HORIZONTAL })
        val head = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        // a pop-up is laid out like a page: its title, its words and its buttons (the icon a caller passes isn't drawn)
        head.addView(text(title, 20f, FG, HEAD), LinearLayout.LayoutParams(0, WRAP, 1f))
        if (!locked) head.addView(FrameLayout(this).apply {
            background = quietBg(); contentDescription = L.t("Close"); isClickable = true
            addView(LineIcon(this@MainActivity, "close").apply { color = quietMuted() }, FrameLayout.LayoutParams(dp(14), dp(14), Gravity.CENTER))
            setOnClickListener { close() }
        }, LinearLayout.LayoutParams(dp(34), dp(34)).apply { leftMargin = dp(10) })
        panel.addView(head, LinearLayout.LayoutParams(MATCH, WRAP).apply { topMargin = dp(16) })
        if (message != null) panel.addView(text(noEmoji(L.t(message)), 15f, MUTED), LinearLayout.LayoutParams(MATCH, WRAP).apply { topMargin = dp(10) })
        if (content != null) panel.addView(content, LinearLayout.LayoutParams(MATCH, WRAP).apply { topMargin = dp(16) })
        // a second tap while the card is going away does nothing (a quick double tap on Add made two reminders)
        val yes = asks ?: title.takeIf { primaryColor == MISS }   // (deleting something, too)
        val go: () -> Unit = { if (!closed) { keepSheet = false; onPrimary(); if (!keepSheet) close() } }
        if (primaryLabel != null) panel.addView(primary(primaryLabel, primaryColor, go).also { if (yes != null) AllowTap.guard(it, { yes }, go) else if (wider) RealHand.guard(it, go) }, LinearLayout.LayoutParams(MATCH, WRAP).apply { topMargin = dp(20) })
        if (secondaryLabel != null) panel.addView(OwnScreen.always(text(secondaryLabel, 15f, MUTED, MED)) { secondaryLess }.apply {
            gravity = Gravity.CENTER; setPadding(0, dp(14), 0, dp(2)); setOnClickListener { if (!closed) { close(); onSecondary() } }
            if (secondaryAsks != null) AllowTap.guard(this, { secondaryAsks }) { if (!closed) { close(); onSecondary() } }
        })
        // a tall card (or one pushed up by the keyboard) scrolls instead of running off the top of the screen
        val holder = QuickScroll(this).apply { isVerticalScrollBarEnabled = false; overScrollMode = View.OVER_SCROLL_NEVER; clipChildren = false; clipToPadding = false }
        holder.addView(panel, FrameLayout.LayoutParams(MATCH, WRAP).apply { val g = dp(10); setMargins(g, dp(12), g, g) })
        scrim.addView(holder, FrameLayout.LayoutParams(MATCH, WRAP, Gravity.BOTTOM).apply { topMargin = dp(12) })
        root.addView(scrim, root.indexOfChild(confetti), FrameLayout.LayoutParams(MATCH, MATCH))
        scrim.animate().alpha(1f).setDuration(140).start()
        panel.alpha = 0f
        panel.post {
            // grow out of the tapped point (or the bottom middle when there wasn't one)
            val loc = IntArray(2); panel.getLocationOnScreen(loc)
            panel.pivotX = if (lastTapX >= 0) (lastTapX - loc[0]).coerceIn(0f, panel.width.toFloat()) else panel.width / 2f
            panel.pivotY = if (lastTapY >= 0) (lastTapY - loc[1]).coerceIn(0f, panel.height.toFloat()) else panel.height.toFloat()
            panel.scaleX = 0.9f; panel.scaleY = 0.9f; panel.translationY = dp(16).toFloat()
            if (Prefs.reduceMotion(this)) { panel.scaleX = 1f; panel.scaleY = 1f; panel.translationY = 0f; panel.alpha = 1f }
            else panel.animate().scaleX(1f).scaleY(1f).alpha(1f).translationY(0f).setDuration(240)
                .setInterpolator(android.view.animation.OvershootInterpolator(0.8f)).start()
        }
        return close
    }

    /** The first whole emoji in [s] (keeps multi-part emoji like ❤️‍🩹 or skin tones intact), or null if it's letters/digits. */
    internal fun firstEmoji(s: String): String? {
        val t = s.trim()
        if (t.isEmpty()) return null
        val it = java.text.BreakIterator.getCharacterInstance()
        it.setText(t)
        val end = it.next()
        val g = t.substring(0, if (end == java.text.BreakIterator.DONE) t.length else end)
        val cp = g.codePointAt(0)
        if (Character.isLetterOrDigit(cp) || Character.isWhitespace(cp)) return null
        val type = Character.getType(cp)
        val symbol = type == Character.OTHER_SYMBOL.toInt() || type == Character.MATH_SYMBOL.toInt() || cp >= 0x1F000 || cp in 0x2600..0x27BF || cp in 0x2190..0x21FF
        return if (symbol) g else null
    }

    internal fun doneEmoji() = "🔥"
    /**
     * A new look without restarting the screen: the colours are swapped, everything that holds a colour of its own
     * (background, bars, nav, banner, page-turn layer) is rebuilt, and the page is drawn again where it was.
     */
    internal fun relook() {
        latestChip?.let { (it.parent as? ViewGroup)?.removeView(it) }; latestChip = null   // re-made in the new colours
        applyPalette()
        clearBars()
        window.setBackgroundDrawable(android.graphics.drawable.ColorDrawable(BG))
        @Suppress("DEPRECATION")
        window.decorView.systemUiVisibility = if (dark) 0 else View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR or View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR
        if (Build.VERSION.SDK_INT >= 30) {
            val light = android.view.WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS or android.view.WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS
            window.insetsController?.setSystemBarsAppearance(if (dark) 0 else light, light)
        }
        val root = confetti.parent as ViewGroup
        root.background = ground()
        val mi = pageHost.indexOfChild(morph)
        pageHost.removeView(morph)
        morph = MorphView(this, BG).apply { visibility = View.GONE; ring = BLUE; warm = ACCENT }
        pageHost.addView(morph, mi.coerceAtLeast(0), FrameLayout.LayoutParams(MATCH, MATCH))
        banner.setTextColor(ON); banner.background = rounded(BLUE, 999)
        restyleComposer()
        render(keepScroll = true)
    }
    /** A colour washed onto a surface: in the light look it is laid on more strongly, so it doesn't fade to pastel. */
    internal fun soft(a: Int, b: Int, t: Float): Int = blend(a, b, if (dark) t else (t * 2.2f).coerceAtMost(1f))

    /** Coloured words on a [soft] wash of the same colour: a shade deeper by day, so they still stand out on it. */
    internal fun onWash(tone: Int): Int = if (dark) tone else shade(tone, 0.74f)

    internal fun blend(a: Int, b: Int, t: Float): Int = Color.rgb(
        (Color.red(a) * t + Color.red(b) * (1 - t)).toInt(),
        (Color.green(a) * t + Color.green(b) * (1 - t)).toInt(),
        (Color.blue(a) * t + Color.blue(b) * (1 - t)).toInt()
    )

    // ================================================================ Atlas
    // Pages by number: HOME, 0 Chat, 3 Bots, 2 Me, and 1 the Log.

    internal val backStack = mutableListOf<() -> Unit>()
    /** Set inside a sheet's primary action to keep the sheet open (e.g. input didn't validate). */
    internal var keepSheet = false
    internal val liveAnims = mutableListOf<android.animation.Animator>()
    internal val ticker = android.os.Handler(android.os.Looper.getMainLooper())
    /** Work tied to this screen: cancelled in onDestroy, so nothing redraws a closed screen (ConnectionsUi uses it too). */
    internal val scope = CoroutineScope(Dispatchers.Main + SupervisorJob())
    private var imeOpen = false
    private lateinit var composer: LinearLayout
    /** Chat's header: stays put above the messages (status, the Mind, Chats, New chat), so nothing lives only at the top of the scroll. */
    private lateinit var chatHead: LinearLayout
    private lateinit var composerField: EditText
    private var sendIcon: LineIcon? = null
    private lateinit var fade: GroundFade
    private var lastLogSig = ""
    private var returnedFromSystem = false
    private var modelProgressView: TextView? = null
    /** Atlas tab handles, updated in place as the conversation moves. */
    private var chatList: LinearLayout? = null
    private var statusLine: TextView? = null
    private var shownCount = -1
    private var voiceInput: Hearing? = null
    /** Which service the Brain card in Me is showing. */
    private var brainShown: String? = null

    companion object {
        const val HOME = 4
        /** The Notifications and Microphone rows in Me (apart from the asks at start and on first use). */
        private const val REQ_NOTIF_ROW = 114; private const val REQ_MIC_ROW = 116
        private const val REQ_MODEL = 11; private const val REQ_IMPORT = 13; private const val REQ_NOTIF = 14; private const val REQ_MIC = 15; private const val REQ_MIC_WAKE = 16; private const val REQ_MEDIA = 17; private const val REQ_SNAP = 18
        const val AI_STUDIO_KEYS = "https://aistudio.google.com/apikey"
    }

    private val density get() = resources.displayMetrics.density
    private fun tabFor(name: String?) = when (name) {
        "home", "today" -> HOME; "atlas", "chat" -> 0; "log", "memory" -> 1; "settings", "me" -> 2; "bots", "bot" -> 3; else -> null
    }

    /** Back closes the topmost overlay first, then returns to Home, then leaves the app. */
    internal fun handleBack() {
        when {
            backStack.isNotEmpty() -> backStack.removeAt(backStack.size - 1)()
            tab == 1 && logFull -> { logFull = false; render() }
            tab != HOME -> if (!switching) slideTo(HOME, -1)
            else -> finish()
        }
    }
    @Deprecated("Deprecated in Java")
    override fun onBackPressed() = handleBack()

    private val onChat: () -> Unit = { chatChanged() }
    /** What a message asks is in front of him, in the chat or on the talking screen. */
    private val shows: (Conversation.Msg) -> Boolean = { m ->
        if (!resumedNow) false else talkScreen?.holds(if (m.asked != null) m.text else Plain.reply(m.text), m.asksFrom)
            ?: (covers == 0 && tab == 0 && chatList?.let { l -> seen.add(m.id, (0 until l.childCount).map { l.getChildAt(it) }.lastOrNull { it.tag == bubbleSig(m, true) }, m.asksFrom, askBarTop()) } == true)
    }
    private val seen = OnScreen.Seen()
    private var checkedYes = false
    /** Where the "Ask Atlas" bar begins: what lies behind it isn't seen. */
    private fun askBarTop(): Int { val r = android.graphics.Rect(); return if (::composer.isInitialized && composer.isShown && composer.getGlobalVisibleRect(r)) r.top else Int.MAX_VALUE }
    /** A sync finished: the Log and Me show what came in. */
    private val onSync: () -> Unit = { if (tab != 0) render(keepScroll = true) }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        Engine.zone = ZoneId.systemDefault()
        Reminders.channels(this)
        Conversation.load(applicationContext)
        Bots.init(applicationContext)
        Threads.init(applicationContext)   // conversations with bots (the Bots tab)
        Updater.onLaunch(applicationContext)   // >>> self-awareness: "I've been updated…" once after an update; looks for a newer release
        Link.init(applicationContext); LinkTasks.watchJobs()   // >>> device link: report on jobs the laptop sent
        if (Link.reachable(this)) LinkService.start(this)
        if (Build.VERSION.SDK_INT >= 33) onBackInvokedDispatcher.registerOnBackInvokedCallback(android.window.OnBackInvokedDispatcher.PRIORITY_DEFAULT) { handleBack() }
        applyPalette()
        L.init(this)
        tab = savedInstanceState?.getInt("tab") ?: tabFor(intent?.getStringExtra("tab")) ?: HOME
        savedInstanceState?.getString("snap")?.let { snapFile = java.io.File(it) }   // a snap taken while Atlas was closed
        clearBars()
        window.setBackgroundDrawable(android.graphics.drawable.ColorDrawable(BG))

        // Anything laid over the page after the nav (sheets, banners) must sit above the nav. (Stoa)
        val root = object : FrameLayout(this) {
            override fun onViewAdded(child: View) {
                super.onViewAdded(child)
                if (::nav.isInitialized && child !== nav && indexOfChild(child) > indexOfChild(nav) && indexOfChild(nav) >= 0)
                    child.translationZ = maxOf(child.translationZ, nav.elevation + dp(2))
            }
        }.apply { background = ground() }
        val column = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        scroll = SwipeScrollView(this, object : SwipeScrollView.Listener {
            override fun onDrag(dx: Float, y: Float) = dragPage(dx, y)
            override fun onRelease(dx: Float, velocityX: Float, x: Float, y: Float) = releasePage(dx, velocityX, x, y)
        }).apply { isVerticalScrollBarEnabled = false; background = null }
        scroll.setOnScrollChangeListener { _, _, _, _, _ -> updateLatestChip(); if (android.os.SystemClock.uptimeMillis() > followUntil) Conversation.looked() }   // (rushing by on its way to the latest isn't seeing)
        scroll.addOnLayoutChangeListener { v, _, t, _, b, _, ot, _, ob -> if (b - t != ob - ot) v.post { Conversation.looked() } }   // the keyboard came or went
        scroll.setOnTouchListener { _, e -> if (e.actionMasked == android.view.MotionEvent.ACTION_DOWN) followUntil = 0L; false }
        body = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            val g = gutterDp()
            setPadding(dp(g), dp(24), dp(g), dp(112))
        }
        scroll.addView(body, ViewGroup.LayoutParams(MATCH, WRAP))
        nav = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(dp(9), dp(9), dp(9), dp(9))
            elevation = dp(14).toFloat()
        }
        pageHost = FrameLayout(this)
        snap = android.widget.ImageView(this).apply { visibility = View.GONE; scaleType = android.widget.ImageView.ScaleType.FIT_XY }
        glow = GlowRingView(this).apply { visibility = View.GONE; isClickable = false }
        pageHost.addView(snap, FrameLayout.LayoutParams(MATCH, MATCH))
        pageHost.addView(scroll, FrameLayout.LayoutParams(MATCH, MATCH))
        pageHost.addView(glow, FrameLayout.LayoutParams(MATCH, MATCH))
        morph = MorphView(this, BG).apply { visibility = View.GONE; ring = BLUE; warm = ACCENT }
        pageHost.addView(morph, FrameLayout.LayoutParams(MATCH, MATCH))
        chatHead = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; visibility = View.GONE; elevation = dp(2).toFloat() }
        column.addView(chatHead, LinearLayout.LayoutParams(MATCH, WRAP))
        column.addView(pageHost, LinearLayout.LayoutParams(MATCH, 0, 1f))
        root.addView(column, FrameLayout.LayoutParams(MATCH, MATCH))
        // the page fades out under the ask bar and the tab bar, so words never run into them
        fade = GroundFade(this, ::ground0).apply { isClickable = false }
        root.addView(fade, FrameLayout.LayoutParams(MATCH, dp(190), Gravity.BOTTOM))
        // Atlas: the ask bar floats over the page above the tab bar, on the Atlas tab
        composer = buildComposer()
        root.addView(composer, FrameLayout.LayoutParams(MATCH, WRAP, Gravity.BOTTOM).apply { val g = dp(gutterDp()); leftMargin = g; rightMargin = g; bottomMargin = dp(86) })
        savedInstanceState?.let { b -> restoreDraft(b) }
        root.addView(nav, FrameLayout.LayoutParams(MATCH, WRAP, Gravity.BOTTOM).apply { val g = dp((gutterDp() - 2).coerceAtLeast(12)); leftMargin = g; rightMargin = g; bottomMargin = dp(14) })

        confetti = ConfettiView(this).apply { isClickable = false }
        root.addView(confetti, FrameLayout.LayoutParams(MATCH, MATCH))
        banner = TextView(this).apply {
            setTextColor(ON); textSize = 15f; typeface = MED; gravity = Gravity.CENTER
            setPadding(dp(22), dp(13), dp(22), dp(13)); alpha = 0f
            background = rounded(BLUE, 999)
        }
        root.addView(banner, FrameLayout.LayoutParams(WRAP, WRAP, Gravity.CENTER_HORIZONTAL or Gravity.TOP).apply { topMargin = dp(60) })
        root.clipToPadding = false; root.clipChildren = false   // (the ask bar's soft shadow was cut off square)
        setContentView(root)
        if (Build.VERSION.SDK_INT >= 29) { root.isForceDarkAllowed = false; window.decorView.isForceDarkAllowed = false }
        // Edge-to-edge: draw behind the system bars, then pad the content by their size, and by the keyboard's when it's open.
        window.setDecorFitsSystemWindows(false)
        root.setOnApplyWindowInsetsListener { v, ins ->
            val bars = ins.getInsets(android.view.WindowInsets.Type.systemBars() or android.view.WindowInsets.Type.displayCutout())
            val ime = ins.getInsets(android.view.WindowInsets.Type.ime())
            v.setPadding(bars.left, bars.top, bars.right, maxOf(bars.bottom, ime.bottom))
            val open = ins.isVisible(android.view.WindowInsets.Type.ime())
            if (open != imeOpen) { imeOpen = open; placeComposer() }
            android.view.WindowInsets.CONSUMED
        }
        // the bar icons' colour can only be set once the window has its content
        val light = android.view.WindowInsetsController.APPEARANCE_LIGHT_STATUS_BARS or android.view.WindowInsetsController.APPEARANCE_LIGHT_NAVIGATION_BARS
        window.insetsController?.setSystemBarsAppearance(if (dark) 0 else light, light)

        if (checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), REQ_NOTIF)
        }
        scope.launch(Dispatchers.IO) { Reminders.tickAndSchedule(applicationContext) }
        AvatarService.startIfEnabled(this)
        autoLoadModel()
        render()
    }

    /** The draft and the attachments waiting to be sent, as [onSaveInstanceState] kept them (files that are gone are skipped). */
    private fun restoreDraft(b: Bundle) {
        b.getString("draft")?.takeIf { it.isNotEmpty() }?.let { composerField.setText(it); composerField.setSelection(it.length) }
        val a = try { org.json.JSONArray(b.getString("pending") ?: return) } catch (_: Exception) { return }
        for (i in 0 until a.length()) {
            val o = a.optJSONObject(i) ?: continue
            val item = Attach.Item(o.optString("path"), o.optString("mime"), o.optString("name"))
            if (item.path.isEmpty() || !item.file.exists() || pending.any { it.path == item.path } || pending.size >= Attach.MAX_ITEMS) continue
            pending.add(item); o.optString("note").takeIf { it.isNotEmpty() }?.let { notes[item.path] = it }
        }
        showTray(); updateSend()
    }

    override fun onSaveInstanceState(outState: Bundle) {
        outState.putInt("tab", tab)
        // the camera is in front during a snap, and Android often closes Atlas meanwhile: the photo's file is kept here
        snapFile?.let { outState.putString("snap", it.path) }
        // what you were writing and what's waiting to go with it: Android often closes Atlas while the camera or a picker
        // is in front, and a font-size change rebuilds the screen; both lost the words and the earlier pictures
        if (::composerField.isInitialized) outState.putString("draft", composerField.text.toString())
        if (pending.isNotEmpty()) outState.putString("pending", org.json.JSONArray().apply {
            pending.forEach { put(org.json.JSONObject().put("path", it.path).put("mime", it.mime).put("name", it.name).put("note", notes[it.path] ?: "")) }
        }.toString())
        super.onSaveInstanceState(outState)
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        tabFor(intent.getStringExtra("tab"))?.let { if (it != tab) { tab = it; render() } }
        if (intent.getBooleanExtra(HearKept.EXTRA, false)) setIntent(intent)   // (onResume opens it)
    }

    // >>> device link: Me follows the laptop coming online, tasks and control (not while something's being typed)
    private val onLink: () -> Unit = { if (tab == 2 && currentFocus !is android.widget.EditText) render(keepScroll = true) else refreshPage() }   // (Home says when the PC waits)

    override fun onResume() {
        super.onResume()
        AvatarService.setAppInFront(this, true)
        if (intent?.getBooleanExtra(HearKept.EXTRA, false) == true) { intent.removeExtra(HearKept.EXTRA); body.postDelayed({ if (!isDestroyed) keptSheet() }, 300) }
        PermissionCenter.atlasInFront = true   // >>> background first: permission asks show here as a sheet
        Voice.onSilent = { if (!isDestroyed) showBanner(it, MUTED) }; LocalVoice.onOffer = { if (resumedNow && !isDestroyed) offerDaniel() }; body.postDelayed({ if (resumedNow && !isDestroyed) offerDaniel() }, 600)
        // nothing but Rust checks a typed or spoken yes: when it didn't load he hears so from Atlas, once (ONE-S3)
        if (!checkedYes) { checkedYes = true; scope.launch { if (withContext(Dispatchers.IO) { YesRules.missing() }) showBanner(YesRules.OFF, MISS) } }
        Conversation.listen(onChat); Conversation.showsOn(shows)
        Bots.listen(onBots); Threads.listen(onBots); BotExtras.listen(onBots)
        Sync.listen(onSync); Sync.syncSoon(this, 500); Sync.setForeground(this, true)
        if (Sync.linked(this)) SyncJob.schedule(this)
        Link.listen(onLink); Link.setForeground(this, true)   // >>> device link: listening while Atlas is open
        resumedNow = true
        // back after a while (or the first time): open at the latest messages, not wherever the page was left
        if (tab == 0 && Conversation.messages.isNotEmpty() && (pausedAt == 0L || System.currentTimeMillis() - pausedAt > 20_000)) toLatest()
        Connections.asker = connectionsAsker(); refreshConnections()   // >>> connections: chat asks here; tools checked again
        Trading.asker = tradingAsker()   // >>> trading: a LIVE order from chat waits for a tap here
        talkScreen?.watch(true)
        if (!Prefs.reduceMotion(this)) Tilt.start(this)
        if (returnedFromSystem && tab != 0) render(keepScroll = true)
        else chatChanged()
        returnedFromSystem = false
        ticker.removeCallbacks(tick); ticker.post(tick)
    }

    override fun onPause() {
        ticker.removeCallbacks(tick); returnedFromSystem = true
        pausedAt = System.currentTimeMillis()
        resumedNow = false; LocalVoice.onOffer = null; Voice.onSilent = null
        PermissionCenter.atlasInFront = false   // >>> background first
        Connections.asker = null   // >>> connections: nothing on screen to ask with
        Trading.asker = null   // >>> trading
        talkScreen?.watch(false)
        Conversation.unlisten(onChat); Conversation.gone(shows); Bots.unlisten(onBots); Threads.unlisten(onBots); BotExtras.unlisten(onBots); Sync.unlisten(onSync); Sync.setForeground(this, false)
        Link.unlisten(onLink); Link.setForeground(this, false)   // >>> device link
        stopVoice()
        AvatarService.setAppInFront(this, false)
        Tilt.stop()
        super.onPause()
    }

    override fun onDestroy() { scope.cancel(); memoPlayer?.release(); memoPlayer = null; super.onDestroy() }

    /** Every 30 seconds: move the engine on, and redraw the Log if something on it changed. */
    private val tick = object : Runnable {
        override fun run() {
            scope.launch {
                withContext(Dispatchers.IO) { Reminders.tickAndSchedule(applicationContext) }
                val sig = logSignature()
                if (sig != lastLogSig && currentFocus !is EditText && !switching) {
                    lastLogSig = sig
                    if (tab == 1) render(keepScroll = true)
                }
                if (tab == HOME && !switching) refreshPage() else renderNav()   // something may have become due; and on every page the gold point by Home goes once nothing waits
            }
            ticker.postDelayed(this, 30_000)
        }
    }

    private fun logSignature(): String = Store.read(this) { s ->
        LocalDate.now(Engine.zone).toString() + s.tasks.joinToString("|") { "${it.id}:${it.status}:${it.version}" } + "#" + s.memories.size
    }

    override fun onRequestPermissionsResult(requestCode: Int, permissions: Array<out String>, grantResults: IntArray) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        val ok = grantResults.firstOrNull() == PackageManager.PERMISSION_GRANTED
        when (requestCode) {
            REQ_MIC -> if (ok) voice() else showBanner("Atlas needs the microphone to hear you.", MUTED)
            REQ_MIC_WAKE -> {
                if (ok) enableWake() else showBanner("“Hey Atlas” needs the microphone.", MUTED)
                if (tab == 2) render(keepScroll = true)
            }
            REQ_NOTIF_ROW, REQ_MIC_ROW -> {
                // after two "Don't allow"s Android stops asking: the answer comes straight back and the row seemed dead.
                // Then its settings page opens instead (a quick answer means no question was shown).
                if (!ok && android.os.SystemClock.elapsedRealtime() - askedAt < 600) try {
                    startActivity(if (requestCode == REQ_NOTIF_ROW) Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, packageName)
                        else Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:$packageName")))
                } catch (_: Exception) { showBanner("Android won't ask again: allow it in Settings → Apps → Atlas.", MUTED) }
                if (tab == 2) render(keepScroll = true)
            }
            else -> if (tab == 2) render(keepScroll = true)
        }
    }
    private var askedAt = 0L

    override fun onConfigurationChanged(newConfig: android.content.res.Configuration) {
        super.onConfigurationChanged(newConfig)
        // "System" follows the phone's dark mode: swap the look in place (Stoa)
        val wasDark = dark
        applyPalette()
        if (dark != wasDark) relook()
        else if (newConfig.screenWidthDp != shownW || newConfig.screenHeightDp != shownH) {
            // turned, unfolded or resized: the side margins and sizes were worked out for the old width (started in
            // landscape and turned upright, the page was squeezed into a strip down the middle). Not while typing in
            // the page, which a redraw would wipe: then only the margins follow.
            val f = currentFocus
            if (f is EditText && generateSequence(f.parent) { it.parent }.any { it === body }) { shownW = newConfig.screenWidthDp; shownH = newConfig.screenHeightDp; placeComposer() }
            else render(keepScroll = true)
        }
    }
    private var shownW = 0
    private var shownH = 0

    /** With a Gemini key, the offline model is loaded only when it's needed (it takes a lot of memory). */
    private fun autoLoadModel() {
        if (Conversation.online(this) || ModelManager.ready || ModelManager.modelName(this) == null) return
        scope.launch { ModelManager.load(applicationContext); if (tab == 2) render(keepScroll = true) }
    }

    // ---------------------------------------------------------------- the chat opens at your latest messages
    private var latestChip: TextView? = null
    private var followUntil = 0L
    private var pausedAt = 0L

    /**
     * Show the newest messages: now, and again while long replies and pictures finish laying out (about a second),
     * unless you start scrolling. A jump made too early used to land short of the bottom.
     */
    private fun toLatest(smooth: Boolean = false) {
        followUntil = android.os.SystemClock.uptimeMillis() + 1200
        scroll.post { if (smooth) scroll.smoothScrollTo(0, body.height) else scroll.fullScroll(View.FOCUS_DOWN) }
        val vto = body.viewTreeObserver
        if (!vto.isAlive) return
        vto.addOnGlobalLayoutListener(object : android.view.ViewTreeObserver.OnGlobalLayoutListener {
            override fun onGlobalLayout() {
                if (android.os.SystemClock.uptimeMillis() > followUntil || tab != 0) {
                    if (body.viewTreeObserver.isAlive) body.viewTreeObserver.removeOnGlobalLayoutListener(this); return
                }
                scroll.post { if (android.os.SystemClock.uptimeMillis() <= followUntil) scroll.fullScroll(View.FOCUS_DOWN) }
            }
        })
    }

    /** "Latest ↓": shows on the Atlas tab once you've scrolled up more than about a screen; one tap takes you back down. */
    private fun updateLatestChip() {
        val far = tab == 0 && Conversation.messages.isNotEmpty() && body.height - (scroll.scrollY + scroll.height) > scroll.height * 0.8f
        val chip = latestChip ?: run {
            if (!far) return
            // in the page's own frame (padded for the system bars and the keyboard): on the bare content view it sat under
            // the keyboard, and over the ask bar with three-button navigation
            val host = confetti.parent as? ViewGroup ?: return
            TextView(this).apply {
                text = "Latest  ↓"; textSize = 14f; typeface = SEMI; setTextColor(ON)
                setPadding(dp(18), dp(9), dp(18), dp(9))
                background = android.graphics.drawable.GradientDrawable().apply { cornerRadius = dp(20).toFloat(); setColor(BLUE) }
                elevation = dp(20).toFloat(); alpha = 0f; visibility = View.GONE
                contentDescription = "Jump to the latest messages"
                setOnClickListener { toLatest(smooth = true) }
                host.addView(this, FrameLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT, Gravity.BOTTOM or Gravity.CENTER_HORIZONTAL).apply { bottomMargin = dp(176) })
            }.also { latestChip = it }
        }
        if (far && chip.visibility != View.VISIBLE) { chip.visibility = View.VISIBLE; chip.animate().alpha(1f).setDuration(160).start() }
        else if (!far && chip.visibility == View.VISIBLE) chip.animate().alpha(0f).setDuration(120).withEndAction { if (chip.alpha == 0f) chip.visibility = View.GONE }.start()
    }

    /** Home or Bots, while it is on screen: its Mind stays put when the words are drawn again. */
    private var page: MindPage? = null
    private fun pageLook() = "${Themes.current.id}|$dark|${resources.configuration.screenWidthDp}x${resources.configuration.screenHeightDp}|${resources.configuration.fontScale}"
    private fun fillPage(p: MindPage) { if (p.tab == HOME) fillHome(p) else fillBots(p); if (!Prefs.haptics(this)) quietTouch(p.list) }
    /** The pages, the ask bar and the tab bar, away while the talking screen is up (and not drawn: Home's Mind stops). */
    /** How many full screens are over the pages (talking, a page of its own). */
    internal var covers = 0; private set
    internal fun pagesShown(on: Boolean) {
        covers = maxOf(0, covers + if (on) -1 else 1); if (on && covers > 0) return
        (pageHost.parent as View).visibility = if (on) View.VISIBLE else View.INVISIBLE
        if (on) placeComposer() else listOf(composer, fade, nav).forEach { it.visibility = View.INVISIBLE }
        if (!on) latestChip?.visibility = View.GONE
    }
    /** The words of Home or Bots again; nothing on another page. */
    internal fun refreshPage() { page?.takeIf { it.fits(tab, pageLook()) }?.let { fillPage(it) }; renderNav() }
    private fun quietTouch(v: View) { v.isHapticFeedbackEnabled = false; if (v is ViewGroup) for (i in 0 until v.childCount) quietTouch(v.getChildAt(i)) }

    internal fun render(keepScroll: Boolean = false) {
        if (keepScroll && page?.fits(tab, pageLook()) == true) { refreshPage(); return }
        liveAnims.forEach { it.cancel() }; liveAnims.clear()
        val y = scroll.scrollY
        renderNav()
        body.removeAllViews()
        body.clipToPadding = true
        body.clipChildren = true; page = null
        chatList = null; statusLine = null; shownCount = -1
        placeComposer()
        fillChatHead()
        shownW = resources.configuration.screenWidthDp; shownH = resources.configuration.screenHeightDp
        body.setPadding(dp(gutterDp()), dp(if (tab == 0) 6 else if (tab == HOME || tab == 3) 28 else 24), dp(gutterDp()), dp(if (tab == 0) 160 else 104))
        when (tab) {
            0 -> renderChat()
            1 -> renderLog()
            // (a short or sideways screen gives the Mind less, so what needs you is still in view)
            HOME, 3 -> page = mindPage(tab, pageLook(), (resources.configuration.screenHeightDp * if (tab == HOME) 0.32f else 0.28f).toInt().coerceIn(150, 260)).also { fillPage(it) }
            else -> renderMe()
        }
        lastLogSig = logSignature()
        if (!keepScroll && !switching) enterPage()
        if (!Prefs.haptics(this)) { quietTouch(body); quietTouch(nav) }
        if (tab == 0 && !keepScroll && Conversation.messages.isNotEmpty()) toLatest() else scroll.post { scroll.scrollTo(0, if (keepScroll) y else 0) }
        scroll.post { updateLatestChip() }
    }

    /** A tap on the Mind: talk to Atlas. */
    internal fun talk() = voice()

    // ---------------------------------------------------------------- shared pieces

    private fun pageTitle(title: String, extra: View? = null) {
        val top = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        top.addView(text(title, Type.DISPLAY, FG, HEAD).apply { letterSpacing = -0.025f }, LinearLayout.LayoutParams(0, WRAP, 1f))
        if (extra != null) top.addView(extra)
        body.add(top)
    }

    private fun hairline() = View(this).apply { setBackgroundColor(if (dark) Color.argb(22, 255, 255, 255) else Color.argb(30, 0, 0, 0)) }

    /** A row on a settings card: the label on the left and its value in ink on the right (Stoa's setting row). */
    private fun settingRow(label: String, value: String, onTap: () -> Unit): View = LinearLayout(this).apply {
        orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL
        background = pressable(SURFACE2, 12, LINE); setPadding(dp(14), dp(12), dp(14), dp(15))
        addView(text(label, 15f, FG, MED), LinearLayout.LayoutParams(0, WRAP, 1f))
        addView(text(value, 14f, BLUE, HEAD).apply { maxLines = 1; ellipsize = android.text.TextUtils.TruncateAt.END; maxWidth = (resources.displayMetrics.widthPixels * 0.42).toInt() })
        setOnClickListener { performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY); onTap() }
    }

    /** A small round icon button (Stoa's quiet glass). */
    private fun roundIcon(kind: String, desc: String, onTap: () -> Unit) = FrameLayout(this).apply {
        background = quietBg(); isClickable = true; contentDescription = desc
        addView(LineIcon(this@MainActivity, kind).apply { color = quietInk() }, FrameLayout.LayoutParams(dp(18), dp(18), Gravity.CENTER))
        setOnClickListener { onTap() }
        pressFx()
    }

    private fun dayLabel(ms: Long) = Brain.dayLabel(ms).replaceFirstChar { it.uppercase() }
    private fun whenLabel(ms: Long?) = ms?.let { "${dayLabel(it)} ${Reminders.fmt(it)}" } ?: "No time yet"

    /** Pick a day from the next week, then a time (Stoa's time sheet). */
    private fun dateTimeSheet(title: String, initial: Long, onPick: (Long) -> Unit) {
        val start = Instant.ofEpochMilli(initial).atZone(Engine.zone)
        val today = LocalDate.now(Engine.zone)
        var day = start.toLocalDate().takeIf { !it.isBefore(today) } ?: today
        val days = (0..13).map { today.plusDays(it.toLong()) }
        val opts = days.map { d ->
            d.toString() to when (d) { today -> "Today"; today.plusDays(1) -> "Tomorrow"; else -> d.format(DateTimeFormatter.ofPattern("EEE d", Locale.getDefault())) }
        }
        val chips = chipGroup(opts, { it == day.toString() }) { day = LocalDate.parse(it) }
        sheet(null, title, null, content = chips, primaryLabel = "Choose Time", onPrimary = {
            body.post {
                timeSheet(title, start.hour, start.minute) { h, m ->
                    onPick(day.atTime(h, m).atZone(Engine.zone).toInstant().toEpochMilli())
                }
            }
        }, secondaryLabel = "Cancel")
    }

    private fun choose(title: String, options: List<String>, onPick: (Int) -> Unit) {
        val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        var close: () -> Unit = {}
        var picked = false   // one pick: a double tap sent "Ask Again" twice, or opened the camera twice
        options.forEachIndexed { i, o -> col.add(secondary(o) { if (!picked) { picked = true; close(); onPick(i) } }, if (i == 0) 0 else 8) }
        close = sheet(null, title, null, content = col, primaryLabel = null, secondaryLabel = "Cancel")
    }

    private fun celebrate() {
        AvatarService.celebrate(this)
        haptic()
    }

    /** A copy of the lists to draw from, so a reminder firing meanwhile can't change them mid-draw. */
    private fun snapshot(): AtlasState = Store.read(this) { s ->
        AtlasState(s.deviceId).also { c -> c.tasks.addAll(s.tasks); c.log.addAll(s.log); c.memories.addAll(s.memories); c.settings = s.settings }
    }

    /** After a look change the ask bar is rebuilt in the new colours. */
    internal fun restyleComposer() {
        if (!::composer.isInitialized) return
        val root = composer.parent as? ViewGroup ?: return
        val i = root.indexOfChild(composer); val lp = composer.layoutParams
        val draft = composerField.text.toString()
        root.removeView(composer)
        composer = buildComposer(); composerField.setText(draft)
        root.addView(composer, i, lp)
        fade.renew()
        placeComposer()
    }

    // ================================================================ ATLAS (talk)

    private fun brainLine(): String {
        return when {
            Conversation.online(this) -> Conversation.provider(this)?.name + if (PhoneControl.on()) " · phone control on" else ""
            ModelManager.ready -> "Offline model · ${ModelManager.modelName(this) ?: ""}".trimEnd(' ', '·')
            else -> "No brain set up yet · add an API key in Me"
        }
    }

    private fun renderChat() {
        if (Conversation.messages.isEmpty()) {
            body.add(text("What can I help with?", 26f, FG, HEAD), 26)
            listOf("Remind me to call mum tomorrow at 6pm", "Compare three phones under $300", "What can you do?").forEachIndexed { i, idea ->
                body.addView(text(idea, 15.5f, FG, MED, keepEmoji = true).apply {
                    background = finished(SURFACE, -1f, glass = true); setPadding(dp(18), dp(11), dp(18), dp(12)); minHeight = dp(46); gravity = Gravity.CENTER_VERTICAL; pressFx()
                    isClickable = true; setOnClickListener { composerField.setText(idea); composerField.setSelection(idea.length); composerField.requestFocus() }
                }, LinearLayout.LayoutParams(WRAP, WRAP).apply { topMargin = dp(if (i == 0) 18 else 9) })
            }
            if (!Conversation.online(this) && !ModelManager.ready) body.add(text("To think properly Atlas needs an AI key (Gemini's is free): Me → Brain.", 14f, MUTED), 18)
            return
        }

        val list = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        chatList = list
        body.add(list, 4)
        fillChat(list)
    }

    // ---------------------------------------------------------------- Chat's header (always in view)

    private var chatMind: MindView? = null

    /**
     * The header above the messages: Chat and what Atlas thinks with, then Chats, New chat and the Mind (tap to talk,
     * hold to swap light and dark). A strip under it while bots are working. It never scrolls away.
     */
    private fun fillChatHead() {
        if (!::chatHead.isInitialized) return
        val kept = chatMind?.takeIf { it.day == !dark }
        (kept?.parent as? ViewGroup)?.removeView(kept)
        chatHead.removeAllViews(); botChip = null; chatMind = null
        if (tab != 0) { chatHead.visibility = View.GONE; return }
        chatHead.visibility = View.VISIBLE
        val g = dp(gutterDp())
        chatHead.setPadding(g + dp(6), dp(6), g - dp(8), dp(4)); chatHead.background = null
        val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        val mind = kept ?: MindView(this, day = !dark).apply {
            isClickable = true; contentDescription = "Talk to Atlas. Hold to switch between light and dark."
            setOnClickListener { voice() }
            setOnLongClickListener { haptic(); Store.putString(this@MainActivity, "theme2", if (dark) "light" else "dark"); relook(); true }
        }
        mind.state = Mind.doing(voiceInput != null); chatMind = mind
        val names = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(0, 0, dp(8), 0) }
        names.addView(text("Chat", 24f, FG, HEAD))
        val st = text(brainLine(), 13f, MUTED).apply { maxLines = 1; ellipsize = android.text.TextUtils.TruncateAt.END }
        statusLine = st
        names.addView(st, LinearLayout.LayoutParams(WRAP, WRAP))
        row.addView(names, LinearLayout.LayoutParams(0, WRAP, 1f))
        row.addView(roundIcon("chats", "Chats") { chatsSheet() }, LinearLayout.LayoutParams(dp(44), dp(44)).apply { rightMargin = dp(8) })
        row.addView(roundIcon("compose", "New chat") { newChat() }, LinearLayout.LayoutParams(dp(44), dp(44)))
        row.addView(mind, LinearLayout.LayoutParams(dp(84), dp(84)).apply { leftMargin = dp(2) })
        chatHead.addView(row, LinearLayout.LayoutParams(MATCH, WRAP))
        val line = botLine()
        if (line.isNotEmpty()) {
            val chip = text("Bots: $line  ›", 13f, FG, MED, keepEmoji = true).apply {
                background = finished(SURFACE, -1f, glass = true); setPadding(dp(14), dp(9), dp(14), dp(10)); maxLines = 1
                ellipsize = android.text.TextUtils.TruncateAt.END; isClickable = true; contentDescription = "Bots: $line"; maxWidth = resources.displayMetrics.widthPixels - 2 * dp(gutterDp() + 6)
                setOnClickListener { switchTab(3, 1) }
                pressFx()
            }
            botChip = chip
            chatHead.addView(chip, LinearLayout.LayoutParams(WRAP, WRAP).apply { topMargin = dp(8) })
        }
    }

    /** New chat: what you've said so far is kept under Chats, and a fresh conversation starts. */
    private fun newChat() {
        if (Conversation.messages.isEmpty()) { showBanner("This is already a new chat.", MUTED); return }
        haptic()
        val kept = Conversation.newChat(applicationContext)
        render()
        // nothing was kept (no words in it, or it couldn't be saved): don't claim it's under Chats or offer an Undo that does nothing
        if (kept == null) { showBanner("New chat.", MUTED); return }
        undoBanner("New chat. The last one is under Chats.") {
            // the chat just put away, by its id: the newest in the list is the one with the latest message, which isn't
            // it when it was an older chat opened again
            kept?.let { Conversation.openSaved(applicationContext, it); render() }
        }
    }

    /** Earlier chats: search, open one, or hold one to rename or delete it. */
    private fun chatsSheet() {
        haptic()
        val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        val listBox = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        var close: () -> Unit = {}
        var query = ""
        var gen = 0
        var opened = false
        // searching reads every saved chat (up to 200 files): off the main thread, or typing a search froze the screen
        fun fill() { val mine = ++gen; val q = query; scope.launch {
            val found = withContext(Dispatchers.IO) { ChatArchive.search(this@MainActivity, q) }
            if (mine != gen) return@launch   // a newer search (or a rename/delete) is on its way
            listBox.removeAllViews()
            val now = System.currentTimeMillis()
            if (found.isEmpty()) {
                listBox.addView(text(if (q.isBlank()) "No earlier chats yet. New chat keeps the one you're in here." else "No chat mentions “${q.trim()}”.", 14f, MUTED).apply { setPadding(dp(4), dp(14), dp(4), dp(6)) })
                return@launch
            }
            found.take(80).forEachIndexed { i, m ->
                val r = LinearLayout(this@MainActivity).apply {
                    orientation = LinearLayout.VERTICAL; isClickable = true; minimumHeight = dp(56)
                    background = finished(SURFACE, dp(16).toFloat(), glass = true); setPadding(dp(16), dp(11), dp(16), dp(12))
                    contentDescription = "${m.title}, ${UiShape.chatWhen(m.at, now, Engine.zone)}"
                    setOnClickListener {
                        if (opened) return@setOnClickListener   // a double tap opened it, then said it couldn't
                        opened = true
                        close()
                        // only a chat with something in it is kept (an empty new chat isn't): say so only when it was
                        val kept = Conversation.messages.any { it.text.isNotBlank() || it.media.isNotEmpty() }
                        if (Conversation.openSaved(applicationContext, m.id)) { render(); showBanner(if (kept) "Opened “${m.title}”. The chat you were in is under Chats." else "Opened “${m.title}”.") }
                        else showBanner("Couldn't open that chat.", MUTED)
                    }
                    setOnLongClickListener {
                        haptic()
                        choose(m.title, listOf("Rename", "Delete")) { k ->
                            if (k == 0) {
                                var name = m.title
                                sheet(null, "Rename Chat", null, content = field("Name", m.title) { name = it }, primaryLabel = "Save", onPrimary = {
                                    ChatArchive.rename(this@MainActivity, m.id, name); fill()
                                }, secondaryLabel = "Cancel")
                            } else sheet(null, "Delete This Chat?", m.title, primaryLabel = "Delete", primaryColor = MISS, onPrimary = {
                                ChatArchive.delete(this@MainActivity, m.id); fill()
                            }, secondaryLabel = "Keep")
                        }
                        true
                    }
                    pressFx()
                }
                r.addView(text(m.title, 15f, FG, MED, keepEmoji = true).apply { maxLines = 1; ellipsize = android.text.TextUtils.TruncateAt.END })
                r.addView(text("${UiShape.chatWhen(m.at, now, Engine.zone)}  ·  ${m.count} message${if (m.count == 1) "" else "s"}", 12f, MUTED), LinearLayout.LayoutParams(WRAP, WRAP).apply { topMargin = dp(2) })
                listBox.addView(r, LinearLayout.LayoutParams(MATCH, WRAP).apply { if (i > 0) topMargin = dp(8) })
            }
        } }
        // searching reads the saved chats, so it waits for a pause in typing
        val later = Runnable { fill() }
        val search = field("Search chats", "") { query = it; listBox.removeCallbacks(later); listBox.postDelayed(later, 220) }.apply { setSingleLine(true) }
        col.addView(search, LinearLayout.LayoutParams(MATCH, WRAP))
        col.add(text("Hold a chat to rename or delete it.", 12f, MUTED).apply { setPadding(dp(4), 0, 0, 0) }, 8)
        val sc = ScrollView(this).apply { isVerticalScrollBarEnabled = false; addView(listBox) }
        col.addView(sc, LinearLayout.LayoutParams(MATCH, (resources.displayMetrics.heightPixels * 0.46f).toInt()).apply { topMargin = dp(10) })
        fill()
        close = sheet(null, "Chats", null, content = col, primaryLabel = "New Chat", onPrimary = { newChat() }, secondaryLabel = "Close")
    }

    // ---------------------------------------------------------------- Atlas Bot

    private var botChip: TextView? = null
    private fun botLine(): String = BotRules.summary(Bots.jobs, System.currentTimeMillis())
        .let { val room = resources.configuration.run { screenWidthDp / fontScale }; it.split(" · ").take(if (room < 330) 2 else if (room < 400) 3 else 4).joinToString(" · ") }   // (whole words, never cut in the middle)

    /** A bot moved on: the header's strip follows (redrawn: it's small), and the Bots tab too. */
    private val onBots: () -> Unit = {
        if (tab == 0 && ::composer.isInitialized) {
            val line = botLine()
            val chip = botChip
            if ((chip == null) != line.isEmpty()) fillChatHead()
            else chip?.let { it.text = "Bots: $line  ›"; it.contentDescription = "Bots: $line" }
        }
        refreshPage()   // Home and Bots follow along, and the bar's gold point
        talkMoved()
    }

    /** Draws the conversation into [list]. */
    private fun fillChat(list: LinearLayout) {
        val msgs = Conversation.messages
        // only bubbles that changed are drawn again: the offline model sends its reply a word at a time, and redrawing the
        // whole conversation (every reply's formatting, every picture decoded again) on each word made long chats stall
        msgs.forEachIndexed { i, m ->
            val last = i == msgs.size - 1
            val sig = bubbleSig(m, last)
            val old = list.getChildAt(i)
            if (old != null && old.tag == sig) return@forEachIndexed
            if (old != null) list.removeViewAt(i)
            list.addView(bubble(m, last).also { it.tag = sig }, i, LinearLayout.LayoutParams(MATCH, WRAP).apply { topMargin = dp(if (i == 0) 0 else 10) })
        }
        while (list.childCount > msgs.size) list.removeViewAt(list.childCount - 1)
        shownCount = msgs.size
    }

    /** Everything a bubble is drawn from: the same signature means the bubble on screen is still right. */
    private fun bubbleSig(m: Conversation.Msg, last: Boolean): String {
        val working = !m.fromUser && last && Conversation.busy
        return "${m.id}|${m.fromUser}|${m.shown.length}:${m.shown.hashCode()}|${m.source}|${m.steps.size}:${m.steps.hashCode()}|" +
            m.media.joinToString(",") { it.path } + "|$working|" + (if (working) Conversation.status.orEmpty() else "") + "|" +
            (if (m.media.any { it.mime.startsWith("audio/") }) memoPlaying.orEmpty() else "")
    }

    /** The conversation moved on: update the Atlas tab in place (or draw it, if it just began). */
    private fun chatChanged() {
        if (!::composer.isInitialized) return
        // Atlas may have switched the theme itself (change_setting): follow it
        Store.getString(this, "theme2")?.let { want -> if ((want == "dark" && !dark) || (want == "light" && dark)) { relook(); return } }
        if ((Store.getString(this, Themes.KEY) ?: ThemeData.DEFAULT) != shownTheme) { relook(); return }   // >>> themes: or the colour theme
        if (Self.takeMoved() && tab == 2) render(keepScroll = true)   // it changed one of its own settings while Me is open
        updateSend(); talkMoved()
        if (tab == HOME) page?.mind?.state = Mind.doing(voiceInput != null)
        if (tab != 0) return
        statusLine?.text = brainLine()
        chatMind?.state = Mind.doing(voiceInput != null)
        val list = chatList
        if (list == null) { if (Conversation.messages.isNotEmpty() || shownCount > 0) render(keepScroll = true).also { toLatest() }; return }
        if (Conversation.messages.isEmpty()) { render(); return }
        val atBottom = scroll.scrollY + scroll.height >= body.height - dp(260)
        fillChat(list)
        if (atBottom || Conversation.busy) toLatest() else scroll.post { updateLatestChip() }
        if (!Conversation.busy && Conversation.messages.lastOrNull()?.steps?.any { it.startsWith("Marked") } == true) celebrate()
    }

    /** How replies are set: Onest, heavier for headings, the violet for list markers and links. */
    private fun mdStyle() = Markdown.Style(BODY, SEMI, SEMI, MONO, FG, MUTED, ACCENT_INK,
        if (dark) Color.argb(40, 255, 255, 255) else Color.argb(26, 10, 11, 31), density, Type.READ)

    /**
     * One message. Yours: a compact glass bubble on the right. Atlas's: neat full-width text (no box, so long
     * answers get the whole width), with headings, lists and code laid out properly.
     */
    private fun bubble(m: Conversation.Msg, last: Boolean): View {
        val wrap = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; gravity = if (m.fromUser) Gravity.END else Gravity.START }
        val working = !m.fromUser && last && Conversation.busy
        // >>> smooth: hold a message for Copy, Share, Remember, Ask Again
        val copy = { _: View -> messageMenu(m); true }
        if (m.fromUser) {
            if (m.media.isNotEmpty()) wrap.addView(mediaStrip(m.media, dp(84)), LinearLayout.LayoutParams(WRAP, WRAP).apply { bottomMargin = dp(6) })
            wrap.addView(text(m.text, Type.READ, FG, BODY, keepEmoji = true).apply {
                setLineSpacing(0f, 1.13f)
                background = Finish(SURFACE, dp(20).toFloat(), dark, density, glass = true)
                setPadding(dp(15), dp(10), dp(15), dp(11))
                maxWidth = (resources.displayMetrics.widthPixels * 0.78).toInt()
                setOnLongClickListener(copy)
            }, LinearLayout.LayoutParams(WRAP, WRAP))   // without these it filled the width, not "compact, on the right"
            return wrap
        }
        if (m.shown.isBlank()) {
            wrap.addView(text(if (working) "${Conversation.status ?: "Thinking"}…" else "…", 15f, MUTED, MED).apply { setPadding(dp(2), dp(4), 0, dp(4)) })
        } else {
            val st = mdStyle()
            // prose stays prose; a list of times or "Label: thing" lines becomes a tidy glass card of rows
            var n = 0
            val asked = m.asked
            fun block(block: Markdown.Block) {
                val v: View = when (block) {
                    is Markdown.Prose -> TextView(this).apply {
                        text = linkified(block.text); setTextColor(if (m.source == "error") MISS else FG); textSize = Type.READ; typeface = BODY
                        setLineSpacing(0f, Type.LEAD_READ); linksClickable = true; movementMethod = android.text.method.LinkMovementMethod.getInstance()
                        setOnLongClickListener(copy)
                    }
                    is Markdown.Code -> codeBox(block)
                }
                wrap.addView(v, LinearLayout.LayoutParams(MATCH, WRAP).apply { if (n > 0) topMargin = dp(10) }); n++
            }
            UiShape.split(if (asked != null) m.shown.take(asked.written!!) else m.shown).forEach { seg ->
                when (seg) {
                    is UiShape.Seg.Rows -> { wrap.addView(rowsCard(seg.rows, copy), LinearLayout.LayoutParams(MATCH, WRAP).apply { if (n > 0) topMargin = dp(10) }); n++ }
                    is UiShape.Seg.Text -> Markdown.parse(seg.text, st).forEach { block(it) }
                }
            }
            asked?.let { Markdown.reply("", YesRules.End("", it.told, 0, 0, it.shown), st).forEach { b -> block(b) } }   // what it asks, as written
        }
        // pictures Atlas made, full width, with Save and Share
        m.media.filter { it.image && it.file.exists() }.forEach { item -> wrap.addView(madePicture(item), LinearLayout.LayoutParams(MATCH, WRAP).apply { topMargin = dp(10) }) }
        // a voice memo from a bot: a play key with its length
        m.media.filter { it.mime.startsWith("audio/") && it.file.exists() }.forEach { item -> wrap.addView(voiceMemo(item), LinearLayout.LayoutParams(WRAP, WRAP).apply { topMargin = dp(10) }) }
        // what Atlas did, as small glass receipts with a check (tap for all of it)
        if (m.steps.isNotEmpty()) wrap.addView(receipts(m.steps), LinearLayout.LayoutParams(MATCH, WRAP).apply { topMargin = dp(10) })
        val tag = when {
            working && m.shown.isNotBlank() -> "${Conversation.status ?: "Working"}…"
            m.source == "error" || m.source == "Atlas" -> ""
            else -> m.source
        }
        if (tag.isNotEmpty()) wrap.addView(text(tag, 12f, MUTED, MED).apply { setPadding(0, dp(6), 0, 0); alpha = 0.8f })
        return wrap
    }

    /** A list Atlas wrote, as a glass card: the key (a time, or a short label in its colour) on the left, the rest beside it. */
    private fun rowsCard(rows: List<UiShape.Row>, onHold: (View) -> Boolean): View {
        val card = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL; background = Finish(SURFACE, dp(18).toFloat(), dark, density, glass = true)
            setPadding(dp(16), dp(4), dp(16), dp(4)); setOnLongClickListener(onHold)
        }
        val keyW = (resources.displayMetrics.widthPixels / density * 0.3f).coerceIn(96f, 132f)
        val rowStyle = Markdown.Style(BODY, SEMI, SEMI, MONO, FG, MUTED, ACCENT_INK,
            if (dark) Color.argb(40, 255, 255, 255) else Color.argb(26, 10, 11, 31), density, 15f)
        rows.forEachIndexed { i, r ->
            if (i > 0) card.addView(hairline(), LinearLayout.LayoutParams(MATCH, dp(1)))
            val line = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(0, dp(11), 0, dp(11)) }
            val keyColor = when (r.tone) {
                UiShape.Tone.TIME -> ACCENT_INK; UiShape.Tone.ALERT -> ACCENT_INK; UiShape.Tone.NOW -> BLUE
                UiShape.Tone.DONE -> DONE; UiShape.Tone.PLAIN -> MUTED
            }
            val key = if (r.tone == UiShape.Tone.TIME) text(r.key, 14f, keyColor, MONO)
                else text(r.key, 13f, keyColor, SEMI).apply { maxLines = 3; ellipsize = android.text.TextUtils.TruncateAt.END }
            if (r.tone == UiShape.Tone.ALERT) line.addView(View(this).apply { background = rounded(ACCENT, 99) }, LinearLayout.LayoutParams(dp(6), dp(6)).apply { rightMargin = dp(8) })
            line.addView(key, LinearLayout.LayoutParams(dp(keyW.toInt()) - if (r.tone == UiShape.Tone.ALERT) dp(14) else 0, WRAP))
            // the value's own bold, code and links are drawn (they showed as ** and [text](address), and nothing was tappable)
            val value = linkified(Markdown.inlineText(r.value, rowStyle))
            line.addView(text("", 15f, FG, keepEmoji = true).apply {
                text = value; setLineSpacing(0f, 1.04f); setTextIsSelectable(false)
                if (value is android.text.Spanned && value.getSpans(0, value.length, android.text.style.URLSpan::class.java).isNotEmpty()) {
                    movementMethod = android.text.method.LinkMovementMethod.getInstance(); setOnLongClickListener(onHold)
                }
            }, LinearLayout.LayoutParams(0, WRAP, 1f).apply { leftMargin = dp(8) })
            card.addView(line, LinearLayout.LayoutParams(MATCH, WRAP))
        }
        return card
    }

    /** What Atlas did: up to three small glass receipts, each with a check; more are one tap away. */
    private fun receipts(steps: List<String>): View {
        val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        val all = { sheet(null, "What Atlas Did", steps.joinToString("\n") { "· $it" }, primaryLabel = "Close"); Unit }
        steps.take(3).forEachIndexed { i, st ->
            val r = LinearLayout(this).apply {
                orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; isClickable = true
                background = Finish(SURFACE, dp(14).toFloat(), dark, density, glass = true); setPadding(dp(10), dp(8), dp(14), dp(9))
                setOnClickListener { all() }; contentDescription = "Done: $st"
            }
            val tick = FrameLayout(this).apply {
                background = GradientDrawable().apply { shape = GradientDrawable.OVAL; setColor(withAlpha(DONE, 40)) }
                addView(LineIcon(this@MainActivity, "check").apply { color = DONE }, FrameLayout.LayoutParams(dp(13), dp(13), Gravity.CENTER))
            }
            r.addView(tick, LinearLayout.LayoutParams(dp(24), dp(24)))
            r.addView(text(st, 14f, FG, keepEmoji = true).apply { maxLines = 2; ellipsize = android.text.TextUtils.TruncateAt.END }, LinearLayout.LayoutParams(0, WRAP, 1f).apply { leftMargin = dp(10) })
            col.addView(r, LinearLayout.LayoutParams(MATCH, WRAP).apply { if (i > 0) topMargin = dp(6) })
        }
        if (steps.size > 3) col.addView(text("and ${steps.size - 3} more  ›", 13f, ACCENT_INK, SEMI).apply {
            isClickable = true; setPadding(dp(4), dp(10), dp(12), dp(6)); minHeight = dp(36); setOnClickListener { all() }
        })
        return col
    }

    private var memoPlayer: android.media.MediaPlayer? = null
    private var memoPlaying: String? = null

    /** A voice memo: a glass pill with Play / Stop and its length; one plays at a time. */
    private fun voiceMemo(item: Attach.Item): View {
        val pill = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL
            background = Finish(SURFACE, dp(22).toFloat(), dark, density, glass = true); setPadding(dp(16), dp(10), dp(18), dp(10))
            isClickable = true; contentDescription = "Play the voice memo"
        }
        val label = text(if (memoPlaying == item.path) "■  Stop" else "▶  Play Voice Memo", 15f, ACCENT, SEMI)
        val len = text("", 13f, MUTED).apply { setPadding(dp(10), 0, 0, 0) }
        pill.addView(label); pill.addView(len)
        scope.launch {
            val ms = withContext(Dispatchers.IO) { try { android.media.MediaMetadataRetriever().run { setDataSource(item.path); val d = extractMetadata(android.media.MediaMetadataRetriever.METADATA_KEY_DURATION)?.toLongOrNull(); release(); d } } catch (_: Exception) { null } }
            if (ms != null) len.text = "%d:%02d".format(ms / 60000, ms / 1000 % 60)
        }
        pill.setOnClickListener {
            val was = memoPlaying
            memoPlayer?.let { p -> try { p.stop() } catch (_: Exception) {}; p.release() }
            memoPlayer = null; memoPlaying = null
            if (was != item.path) {
                Voice.hush()
                val mp = android.media.MediaPlayer()
                try {
                    mp.setDataSource(item.path)
                    mp.setOnCompletionListener { done -> done.release(); if (memoPlayer === done) { memoPlayer = null; memoPlaying = null; render(keepScroll = true) } }
                    mp.prepare(); mp.start()
                    memoPlayer = mp; memoPlaying = item.path
                } catch (e: Exception) { mp.release(); memoPlayer = null; showBanner("Couldn't play it") }   // a file that won't play: free its player
            }
            render(keepScroll = true)
        }
        return pill
    }

    /** A picture Atlas made: shown whole, rounded, with Save (to Pictures/Atlas) and Share under it. */
    private fun madePicture(item: Attach.Item): View {
        val box = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        val img = android.widget.ImageView(this).apply {
            adjustViewBounds = true; scaleType = android.widget.ImageView.ScaleType.FIT_CENTER; setBackgroundColor(SURFACE2)
            maxHeight = (resources.displayMetrics.heightPixels * 0.6).toInt(); minimumHeight = dp(160)
            clipToOutline = true; outlineProvider = object : android.view.ViewOutlineProvider() {
                override fun getOutline(v: View, o: android.graphics.Outline) { o.setRoundRect(0, 0, v.width, v.height, dp(16).toFloat()) } }
            contentDescription = "Picture Atlas made"
        }
        box.addView(img, LinearLayout.LayoutParams(MATCH, WRAP))
        scope.launch { val b = withContext(Dispatchers.IO) { Attach.thumb(item, 1280) }; if (b != null) { img.minimumHeight = 0; img.setImageBitmap(b) } }
        val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(0, dp(8), 0, 0) }
        row.addView(text("Save", 13f, ACCENT, SEMI).apply { isClickable = true; setPadding(0, dp(4), dp(18), dp(4))
            setOnClickListener { scope.launch { val ok = withContext(Dispatchers.IO) { ImageGen.saveToGallery(applicationContext, item.file, item.mime) != null }; showBanner(if (ok) "Saved to Pictures/Atlas" else "Couldn't save it") } } })
        row.addView(text("Share", 13f, ACCENT, SEMI).apply { isClickable = true; setPadding(0, dp(4), dp(18), dp(4))
            setOnClickListener { scope.launch { val ok = withContext(Dispatchers.IO) { ImageGen.saveToGallery(applicationContext, item.file, item.mime) }
                if (ok == null) showBanner("Couldn't share it") else startActivity(Intent.createChooser(Intent(Intent.ACTION_SEND).setType(item.mime).putExtra(Intent.EXTRA_STREAM, ok).addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION), "Share picture")) } } })
        box.addView(row)
        return box
    }

    /** A code block: its own box, monospaced, scrolling sideways, with a Copy key. */
    private fun codeBox(c: Markdown.Code): View {
        val box = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = rounded(if (dark) Color.argb(46, 255, 255, 255) else Color.argb(30, 10, 11, 31), 14, LINE)
            setPadding(dp(14), dp(10), dp(14), dp(12))
        }
        val head = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        head.addView(text(c.lang.ifBlank { "code" }, 12f, MUTED, MED), LinearLayout.LayoutParams(0, WRAP, 1f))
        head.addView(text("Copy", 12f, ACCENT, SEMI).apply { isClickable = true; setPadding(dp(8), dp(2), 0, dp(2))
            setOnClickListener { getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("code", c.text)); showBanner("Copied") } })
        box.addView(head)
        val hs = android.widget.HorizontalScrollView(this).apply { isHorizontalScrollBarEnabled = false }
        hs.addView(TextView(this).apply { text = c.text; typeface = MONO; textSize = 13.5f; setTextColor(FG); setLineSpacing(0f, 1.09f); setTextIsSelectable(true) })
        box.addView(hs, LinearLayout.LayoutParams(MATCH, WRAP).apply { topMargin = dp(6) })
        return box
    }

    /** Pictures, videos and files as small tiles ([onRemove] adds a remove key to each, for ones waiting to be sent). */
    private fun mediaStrip(items: List<Attach.Item>, size: Int, onRemove: ((Attach.Item) -> Unit)? = null): View {
        val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        items.forEachIndexed { i, it ->
            val cell = FrameLayout(this).apply { clipToOutline = true; outlineProvider = object : android.view.ViewOutlineProvider() {
                override fun getOutline(v: View, o: android.graphics.Outline) { o.setRoundRect(0, 0, v.width, v.height, dp(14).toFloat()) } } }
            if (it.isFile) {
                // a file: its type and name on a glass tile
                val f = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; gravity = Gravity.CENTER; setPadding(dp(6), dp(6), dp(6), dp(6))
                    background = Finish(SURFACE, dp(14).toFloat(), dark, density, glass = true) }
                f.addView(text(if (it.pdf) "PDF" else AttachRules.ext(it.name).uppercase().take(4).ifEmpty { "FILE" }, 12f, ACCENT_INK, SEMI).apply { gravity = Gravity.CENTER })
                f.addView(text(it.name, 11f, FG).apply { gravity = Gravity.CENTER; maxLines = 2; ellipsize = android.text.TextUtils.TruncateAt.MIDDLE })
                cell.addView(f, FrameLayout.LayoutParams(MATCH, MATCH))
            } else {
                val img = android.widget.ImageView(this).apply { scaleType = android.widget.ImageView.ScaleType.CENTER_CROP; setBackgroundColor(SURFACE2) }
                cell.addView(img, FrameLayout.LayoutParams(MATCH, MATCH))
                scope.launch { val b = withContext(Dispatchers.IO) { Attach.thumb(it, size) }; if (b != null) img.setImageBitmap(b) }
                if (it.video) cell.addView(text("▶", 18f, Color.WHITE).apply { setShadowLayer(8f, 0f, 0f, Color.BLACK) }, FrameLayout.LayoutParams(WRAP, WRAP, Gravity.CENTER))
            }
            if (onRemove != null) cell.addView(FrameLayout(this).apply {
                background = GradientDrawable().apply { shape = GradientDrawable.OVAL; setColor(Color.argb(170, 0, 0, 0)) }
                addView(LineIcon(this@MainActivity, "close").apply { color = Color.WHITE }, FrameLayout.LayoutParams(dp(12), dp(12), Gravity.CENTER))
                isClickable = true; contentDescription = "Remove"; setOnClickListener { _ -> onRemove(it) }
            }, FrameLayout.LayoutParams(dp(22), dp(22), Gravity.TOP or Gravity.END).apply { setMargins(0, dp(4), dp(4), 0) })
            row.addView(cell, LinearLayout.LayoutParams(size, size).apply { if (i > 0) leftMargin = dp(6) })
        }
        return row
    }

    // ---------------------------------------------------------------- the ask bar

    /** Pictures, a video or files waiting to be sent with the next message. */
    private val pending = mutableListOf<Attach.Item>()
    private var tray: LinearLayout? = null

    private fun buildComposer(): LinearLayout {
        val outer = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; elevation = dp(8).toFloat() }
        val t = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; visibility = View.GONE; setPadding(dp(4), 0, 0, dp(8)) }
        tray = t
        outer.addView(t, LinearLayout.LayoutParams(MATCH, WRAP))
        // one roomy glass capsule: + (snap, photos, files), the words, and the round key (talk, send or stop)
        val bar = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL; gravity = Gravity.BOTTOM
            // frosted: a nearly solid base under the glass, so the page never shows through the words
            background = android.graphics.drawable.LayerDrawable(arrayOf(
                GradientDrawable().apply { cornerRadius = dp(28).toFloat(); setColor(withAlpha(if (dark) blend(BG, SURFACE, 0.6f) else SURFACE, 238)) },
                Finish(SURFACE, dp(28).toFloat(), dark, density, glass = true)))
            elevation = dp(6).toFloat()
            setPadding(dp(4), dp(4), dp(4), dp(4)); minimumHeight = dp(56)
        }
        val attach = FrameLayout(this).apply {
            background = null; isClickable = true; contentDescription = "Add: take a photo, photos and videos, or files (hold to take a photo now)"
            addView(LineIcon(this@MainActivity, "plus").apply { color = FG }, FrameLayout.LayoutParams(dp(22), dp(22), Gravity.CENTER))
            setOnClickListener { choose("Add to Your Message", listOf("Take a Photo", "Record a Video", "Photos & Videos", "Files (any kind)")) { i ->
                when (i) { 0 -> snap(false); 1 -> snap(true); 2 -> pickMedia(); else -> pickFiles() } } }
            // >>> attachments: Snap is a hold away
            setOnLongClickListener { haptic(); snap(false); true }
            pressFx()
        }
        snapKey = null
        composerField = EditText(this).apply {
            hint = "Ask Atlas"; setTextColor(FG); setHintTextColor(MUTED); textSize = Type.READ; typeface = BODY
            background = null
            setPadding(dp(6), dp(12), dp(10), dp(12)); maxLines = 6; minHeight = dp(48)
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES or InputType.TYPE_TEXT_FLAG_MULTI_LINE
            imeOptions = EditorInfo.IME_ACTION_SEND
            setRawInputType(InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES)
            setOnEditorActionListener { _, id, _ -> if (id == EditorInfo.IME_ACTION_SEND) { submit(); true } else false }
            // pasted (or keyboard-inserted) pictures, videos and files are attached
            setOnReceiveContentListener(arrayOf("image/*", "video/*", "application/pdf", "text/*")) { _, payload ->
                // items that are files get attached; plain pasted text is left for the box to take as usual
                val clip = payload.clip
                var tookAll = true
                val uris = mutableListOf<Uri>()
                for (i in 0 until clip.itemCount) { val u = clip.getItemAt(i).uri; if (u != null) uris.add(u) else tookAll = false }
                if (uris.isNotEmpty()) addMedia(uris)
                // what wasn't attached (plain text) goes back to the box; the attached files aren't pasted as text too
                if (tookAll) null else if (uris.isEmpty()) payload else {
                    val rest = (0 until clip.itemCount).map { clip.getItemAt(it) }.filter { it.uri == null }
                    val left = ClipData(clip.description, rest[0]).apply { rest.drop(1).forEach { addItem(it) } }
                    android.view.ContentInfo.Builder(payload).setClip(left).build()
                }
            }
            addTextChangedListener(object : TextWatcher {
                override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
                override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
                override fun afterTextChanged(s: Editable?) { if (!s.isNullOrBlank()) Fast.prepare(this@MainActivity); updateSend(); snapKey?.visibility = if (s.isNullOrBlank()) View.VISIBLE else View.GONE }
            })
        }
        val icon = LineIcon(this@MainActivity, "mic").apply { color = Palette.DARK.onPrimary; tag = "mic" }
        sendIcon = icon
        val send = FrameLayout(this).apply {
            // Atlas's key, blue into violet. Nothing typed: talk. Something to send: send. Working: stop.
            background = GradientDrawable().apply {
                shape = GradientDrawable.OVAL; orientation = GradientDrawable.Orientation.TL_BR
                colors = intArrayOf(Palette.DARK.primaryTop, blend(Palette.DARK.primaryBottom, Palette.DARK.accent, 0.55f))
            }
            elevation = dp(8).toFloat(); outlineSpotShadowColor = Palette.DARK.accent; outlineAmbientShadowColor = Palette.DARK.accent
            isClickable = true; contentDescription = "Speak"
            addView(icon, FrameLayout.LayoutParams(dp(20), dp(20), Gravity.CENTER))
            setOnClickListener { when (sendIcon?.tag) { "stop" -> Conversation.stop(); "arrow" -> submit(it); else -> voice() } }
            pressFx()
        }
        bar.addView(attach, LinearLayout.LayoutParams(dp(48), dp(48)))
        bar.addView(composerField, LinearLayout.LayoutParams(0, WRAP, 1f))
        bar.addView(send, LinearLayout.LayoutParams(dp(48), dp(48)))
        outer.addView(bar, LinearLayout.LayoutParams(MATCH, WRAP))
        showTray()
        return outer
    }

    private fun roomLeft(): Boolean {
        if (pending.size >= Attach.MAX_ITEMS) { showBanner("That's the limit for one message: ${Attach.MAX_ITEMS} things.", MUTED); return false }
        return true
    }

    private fun pickMedia() {
        if (!roomLeft()) return
        try {
            startActivityForResult(Intent(android.provider.MediaStore.ACTION_PICK_IMAGES)
                .putExtra(android.provider.MediaStore.EXTRA_PICK_IMAGES_MAX, (Attach.MAX_ITEMS - pending.size).coerceIn(2, android.provider.MediaStore.getPickImagesMaxLimit())), REQ_MEDIA)
        } catch (e: Exception) {
            startActivityForResult(Intent(Intent.ACTION_GET_CONTENT).setType("*/*").putExtra(Intent.EXTRA_MIME_TYPES, arrayOf("image/*", "video/*"))
                .putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true), REQ_MEDIA)
        }
    }

    private fun pickFiles() {
        if (!roomLeft()) return
        // any kind of file (Atlas reads each the best way it can: see AttachRules)
        startActivityForResult(Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*")
            .putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true), REQ_MEDIA)
    }

    /**
     * Takes picked or pasted pictures, videos and files, within the limits. One at a time, in order: copying takes a
     * moment, and the limits are checked against what's already been taken (several at once would all pass the check).
     */
    private fun addMedia(uris: List<Uri>, afterEach: (Uri) -> Unit = {}) {
        // one batch after another: a second pick waits for the first to finish copying (Stop stops the one copying now)
        val before = copying
        copying = scope.launch(start = kotlinx.coroutines.CoroutineStart.LAZY) {
            before?.join()
            for (uri in uris) {
                try {
                    if (pending.size >= Attach.MAX_ITEMS) { showBanner("Up to ${Attach.MAX_ITEMS} per message.", MUTED); break }
                    copyLine = "Adding…"; showTray()
                    var last = 0L
                    val item = withContext(Dispatchers.IO) {
                        Attach.take(applicationContext, uri) { done, total ->
                            val now = System.currentTimeMillis()
                            if (now - last > 250) { last = now
                                val line = "Adding · " + (if (total > 0) "${done * 100 / total}% of ${AttachRules.size(total)}" else AttachRules.size(done)) + " · tap to stop"
                                runOnUiThread { copyLine = line; copyView?.text = line } }
                        }
                    }
                    // what Atlas will actually read of it, with the service chosen now, said plainly
                    val note = withContext(Dispatchers.IO) { attachNote(item) }
                    if (note.isNotEmpty()) notes[item.path] = note
                    pending.add(item); haptic()
                } catch (e: kotlinx.coroutines.CancellationException) { copyLine = null; showTray(); throw e
                } catch (e: Attach.TooBig) { showBanner(e.message ?: "Too big.", MUTED)
                } catch (e: Exception) { showBanner("Couldn't add that.", MUTED)
                } finally { afterEach(uri) }
            }
            copyLine = null; showTray(); updateSend()
        }.also { job -> copyJobs.add(job); job.invokeOnCompletion { runOnUiThread { copyJobs.remove(job) } }; job.start() }
    }
    /** Every batch still adding (a second pick waits for the first): Stop cancels them all. */
    private val copyJobs = mutableListOf<kotlinx.coroutines.Job>()

    // >>> smooth
    /** Hold a message: Copy, Share, Remember (saves it to Atlas's memory), Ask Again (sends the question once more). */
    private fun messageMenu(m: Conversation.Msg) {
        haptic()
        val ask = if (m.fromUser) m else Conversation.messages.let { all -> val i = all.indexOf(m); all.subList(0, maxOf(i, 0)).lastOrNull { it.fromUser } }
        val opts = mutableListOf("Copy", "Share", "Remember This")
        if (ask != null && !Conversation.busy) opts.add("Ask Again")
        choose(if (m.fromUser) "Your Message" else "Atlas's Reply", opts) { i ->
            when (opts[i]) {
                "Copy" -> { getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("Atlas", m.text)); showBanner("Copied") }
                "Share" -> try { startActivity(Intent.createChooser(Intent(Intent.ACTION_SEND).setType("text/plain").putExtra(Intent.EXTRA_TEXT, m.text), null)) } catch (_: Exception) { showBanner("Couldn't share that.", MUTED) }
                "Remember This" -> scope.launch {
                    val txt = withContext(Dispatchers.IO) { Plain.memory(m.text.take(600)) }
                    if (txt.isEmpty()) { showBanner("Nothing to remember there.", MUTED); return@launch }
                    val saved = withContext(Dispatchers.IO) {
                        val same = Store.read(this@MainActivity) { s -> s.memories.any { it.text.trim().equals(txt, ignoreCase = true) } }
                        if (!same) try { Store.edit(this@MainActivity) { Engine.remember(it, txt, System.currentTimeMillis()) }; ModelManager.markStale() } catch (e: Exception) { return@withContext Store.words(e) }
                        if (same) "Already remembered." else "Remembered."
                    }
                    showBanner(saved)
                }
                "Ask Again" -> ask?.let { u -> sendMessage(u.text, media = u.media.filter { it.file.exists() }) }
            }
        }
    }

    /** Web addresses, emails and phone numbers in Atlas's words become tappable (links already in the text stay as they are). */
    private fun linkified(t: CharSequence): CharSequence {
        val sb = android.text.SpannableStringBuilder(t)
        fun add(re: java.util.regex.Pattern, url: (String) -> String?) {
            val mt = re.matcher(sb)
            while (mt.find()) {
                if (sb.getSpans(mt.start(), mt.end(), android.text.style.URLSpan::class.java).isNotEmpty()) continue
                val u = url(mt.group()) ?: continue
                sb.setSpan(android.text.style.URLSpan(u), mt.start(), mt.end(), android.text.Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
            }
        }
        add(android.util.Patterns.EMAIL_ADDRESS) { "mailto:$it" }
        add(android.util.Patterns.WEB_URL) { LinkText.web(it) }
        add(LinkText.PHONE) { LinkText.phone(it) }
        return sb
    }
    // <<< smooth

    // >>> attachments
    private var copying: kotlinx.coroutines.Job? = null
    private var copyLine: String? = null
    private var copyView: TextView? = null
    private var snapKey: View? = null
    private var snapFile: java.io.File? = null
    private val notes = HashMap<String, String>()

    private fun attachNote(item: Attach.Item): String {
        val p = Providers.active(this) ?: return ""
        val route = AttachRules.route(item.kind, item.size, p.style, if (item.textFile) AttachSend.chars(item.textSource) else 0)
        return AttachRules.note(item.kind, route, p.name)
    }

    /** Snap: the camera app takes a photo (or a video) straight into Atlas (no camera permission needed for this). */
    private fun snap(video: Boolean) {
        if (!roomLeft()) return
        val f = SnapProvider.newFile(this, if (video) "mp4" else "jpg")
        val uri = SnapProvider.uriFor(f)
        snapFile = f
        val i = Intent(if (video) android.provider.MediaStore.ACTION_VIDEO_CAPTURE else android.provider.MediaStore.ACTION_IMAGE_CAPTURE)
            .putExtra(android.provider.MediaStore.EXTRA_OUTPUT, uri)
            .addFlags(Intent.FLAG_GRANT_WRITE_URI_PERMISSION or Intent.FLAG_GRANT_READ_URI_PERMISSION)
        i.clipData = android.content.ClipData.newRawUri("snap", uri)
        if (video) i.putExtra(android.provider.MediaStore.EXTRA_DURATION_LIMIT, 300)
        try { startActivityForResult(i, REQ_SNAP) } catch (e: android.content.ActivityNotFoundException) { snapFile = null; f.delete(); showBanner("There's no camera app on this phone.", MUTED) }
    }
    // <<< attachments

    private fun showTray() {
        val t = tray ?: return
        t.removeAllViews(); copyView = null
        if (pending.isEmpty() && copyLine == null) { t.visibility = View.GONE; return }
        t.visibility = View.VISIBLE
        if (pending.isNotEmpty()) t.addView(android.widget.HorizontalScrollView(this).apply {
            isHorizontalScrollBarEnabled = false; clipToPadding = false
            addView(mediaStrip(pending.toList(), dp(64)) { item -> pending.remove(item); notes.remove(item.path); if (!Attach.uploads(this@MainActivity).let { item.path.startsWith(it.path) }) item.file.delete(); showTray(); updateSend() })
        }, LinearLayout.LayoutParams(MATCH, WRAP))
        // honest about what Atlas will read of a big or unusual file
        pending.mapNotNull { notes[it.path]?.let { n -> "${it.name.ifEmpty { "Video" }}: $n" } }.distinct().take(3).forEach { n ->
            t.addView(text(n, 12f, MUTED).apply { setPadding(dp(6), dp(6), dp(6), 0) })
        }
        copyLine?.let { line ->
            t.addView(text(line, 12f, ACCENT_INK, SEMI).apply {
                setPadding(dp(6), dp(6), dp(6), 0); isClickable = true; contentDescription = "Stop adding"
                // the batch copying now may be an earlier one than the last picked: cancelling only the last left it going
                setOnClickListener { copyJobs.toList().forEach { it.cancel() }; copying?.cancel(); copyLine = null; showTray(); showBanner("Stopped.", MUTED) }
                copyView = this
            })
        }
    }

    /** The round key: stop while Atlas works, send when there's something to send, else talk. */
    private fun updateSend() {
        val old = sendIcon ?: return
        val parent = old.parent as? FrameLayout ?: return
        val typed = ::composerField.isInitialized && composerField.text.isNotBlank()
        OwnScreen.always(parent) { sendIcon?.tag == "stop" }   // Stop works at all times; Send and Speak don't
        val want = when { Conversation.busy -> "stop"; typed || pending.isNotEmpty() -> "arrow"; else -> "mic" }
        if (old.tag == want) return
        parent.removeView(old)
        val icon = LineIcon(this, want).apply { color = Palette.DARK.onPrimary; rotation = if (want == "arrow") -90f else 0f; tag = want }
        parent.addView(icon, FrameLayout.LayoutParams(dp(20), dp(20), Gravity.CENTER))
        parent.contentDescription = when (want) { "stop" -> "Stop"; "arrow" -> "Send"; else -> "Speak" }
        sendIcon = icon
    }

    /** The ask bar sits above the tab bar; with the keyboard open the tab bar steps aside and the bar rests on the keyboard. */
    private fun placeComposer() {
        if (!::composer.isInitialized || talkScreen != null || covers > 0) return
        composer.visibility = if (tab == 0) View.VISIBLE else View.GONE
        fade.visibility = if (imeOpen && tab != 0) View.GONE else View.VISIBLE
        fade.layoutParams = fade.layoutParams.apply { height = dp(if (tab == 0) 190 else 116) }
        // with the keyboard open the tab bar steps aside on every page: a field scrolled up to the keyboard's edge sat under it
        nav.visibility = if (imeOpen) View.GONE else View.VISIBLE
        (composer.layoutParams as? FrameLayout.LayoutParams)?.let {
            val g = dp(gutterDp())
            it.bottomMargin = dp(if (imeOpen) 10 else 86); it.leftMargin = g; it.rightMargin = g; composer.layoutParams = it
        }
        if (::body.isInitialized && body.paddingLeft != dp(gutterDp())) body.setPadding(dp(gutterDp()), body.paddingTop, dp(gutterDp()), body.paddingBottom)
    }

    private fun submit(sent: View? = null) {
        val q = composerField.text.toString().trim()
        if (q.isEmpty() && pending.isEmpty()) return
        val his = RealHand.typed(composerField, sent)   // typed and sent by his own hand? Without it the message goes, but no yes in it counts
        val media = pending.toList(); pending.clear(); showTray()
        composerField.setText("")
        sendMessage(q, media = media, byHand = his)
    }

    private fun sendMessage(q: String, spoken: Boolean = false, media: List<Attach.Item> = emptyList(), byHand: Boolean = false) {
        if (tab != 0 && talkScreen == null) { tab = 0; render() }
        // a spoken question keeps the conversation going: once Atlas has finished answering aloud, it listens again
        // (not if you cut the answer off, left the app, or switched Keep Listening off)
        val again: (() -> Unit)? = if (spoken && Hear.handsFree(this)) ({
            body.postDelayed({ if (resumedNow && talkScreen != null && voiceInput == null && !Conversation.busy && !Voice.busy && talkTurns < 30) voice(followUp = true) }, 450)
        }) else null
        Conversation.send(this, q, spoken, onSpoken = again, media = media, byHand = byHand)
        if (tab == 0) scroll.post { scroll.fullScroll(View.FOCUS_DOWN) }
    }

    // ---------------------------------------------------------------- listening (Atlas's own, no Google pop-up)

    private var talkTurns = 0
    private var resumedNow = false
    /** What is being heard now, and a word about how listening went ("I didn't catch that."). */
    private var heard: String? = null
    private var talkNote: String? = null
    /** Something was said since the talking screen opened, so closing it shows the conversation. */
    private var talked = false

    /** The talking screen, while it is up. */
    private var talkScreen: TalkScreen? = null
    private fun openTalk() {
        if (talkScreen != null) return
        talked = false
        talkScreen = TalkScreen(this,
            onKey = { when { voiceInput != null -> { voiceInput?.finish(); talkMoved() }; Voice.speaking -> voice(); Conversation.busy -> Conversation.stop(); else -> voice() } },
            onWrite = { talked = true; talkScreen?.close(); composerField.requestFocus(); getSystemService(android.view.inputmethod.InputMethodManager::class.java)?.showSoftInput(composerField, 0) },
            onClosed = { talkScreen = null; stopVoice(); if (talked && tab != 0) { tab = 0; render() } else refreshPage() }).also { it.show() }
    }

    /** The talking screen shows how things stand. */
    internal fun talkMoved() {
        val screen = talkScreen ?: return
        val listening = voiceInput != null; val doing = Mind.doing(listening); val last = Conversation.messages.lastOrNull()?.takeIf { talked && !it.fromUser }
        val (words, quiet) = when {
            listening -> heard.let { h -> if (h.isNullOrBlank()) HearLong.OPENING to true else if (h == HearLong.WRITING) "One moment…" to true else if (HearLong.isCue(h)) h to true else "“$h”" to false }
            last != null && last.shown.isNotBlank() -> last.plain to false
            Conversation.busy -> "${Conversation.status ?: "Thinking"}…" to false
            talkNote != null -> talkNote!! to false
            else -> "Tap the star and talk." to true
        }
        screen.update(doing, words, quiet, if (listening) "check" else if (Conversation.busy && !Voice.speaking) "stop" else "mic")
    }

    /** What couldn't be written down, if anything was kept: try again or delete it. */
    private fun keptSheet() = HearKept.offer(this) { words -> talkTurns = 0; sendMessage(words, spoken = true) }

    /** Listens. [followUp]: Atlas has just answered aloud and is listening for more; silence then simply ends the talk. */
    private fun voice(followUp: Boolean = false) {
        if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO), REQ_MIC); return
        }
        if (voiceInput != null) { voiceInput?.finish(); return }
        if (!followUp) talkTurns = 0
        openTalk()
        Conversation.hush()
        AvatarService.holdMic(this, true)
        heard = null; talkNote = null
        val vi = Hear.open(this, byItself = followUp,
            onPartial = { t -> heard = t; talkMoved() },
            onLevel = { l -> talkScreen?.level(l) },
            onDone = { t ->
                stopVoice()
                when {
                    t.isNullOrBlank() -> if (!followUp) talkNote = "I didn't catch that."   // quiet after an answer: the talk is over
                    followUp && Speech.endsTalk(t) -> Unit                                 // "that's all": nothing is sent
                    else -> { talkTurns++; talked = true; sendMessage(t, spoken = true) }
                }
                talkMoved()
            },
            onError = { msg -> stopVoice(); talkNote = msg; talkMoved(); if (HearKept.latest(this) != null) { talkScreen?.close(); keptSheet() } })
        voiceInput = vi
        vi.start()
        talkMoved()
    }

    /**
     * "Teach Atlas Your Voice": a few phrases read aloud, one at a time. Each reading teaches Atlas your pace and
     * how loud you speak (as every request does, see [Hear]); the names it didn't write down as said become words to
     * expect. Nothing leaves the phone except the readings themselves, written down by the same speech model as always.
     */
    private fun teachVoice(step: Int = 0, learned: MutableList<String> = mutableListOf()) {
        if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
            requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO), REQ_MIC); return
        }
        val phrases = Speech.teachPhrases(Store.read(this) { it.settings.name }, Hear.taughtWords(this))
        if (step >= phrases.size) {
            if (learned.isNotEmpty()) Hear.setTaughtWords(this, Hear.taughtWords(this) + learned)
            sheet(null, "Thank You", (if (learned.isEmpty()) "Atlas heard every name as you said it." else "Atlas will now expect: ${learned.joinToString(", ")}.") +
                " It waits ${"%.1f".format(Hear.endSilenceMs(this) / 1000f)} s of quiet before it takes it you've finished, and keeps learning as you talk.")
            if (tab == 2) render(keepScroll = true)
            return
        }
        Conversation.hush(); Voice.hush()
        AvatarService.holdMic(this, true)
        val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; gravity = Gravity.CENTER_HORIZONTAL }
        val mind = MindView(this, day = !dark).apply { state = MindState.LISTENING }
        col.addView(mind, LinearLayout.LayoutParams(dp(150), dp(150)))
        col.add(text("“${phrases[step]}”", 19f, FG, MED).apply { gravity = Gravity.CENTER }, 10)
        val heard = text(HearLong.OPENING, 14f, MUTED).apply { gravity = Gravity.CENTER; minLines = 2 }
        col.add(heard, 10)
        var over = false
        var close: () -> Unit = {}
        val vi = Hear.open(this, keep = false,
            onPartial = { t -> heard.text = t },
            onLevel = { l -> mind.level = l },
            onDone = { t ->
                if (over) return@open
                over = true; AvatarService.holdMic(this, false); close()
                if (t.isNullOrBlank()) { showBanner("I didn't hear that one. Let's try it again.", MUTED); body.postDelayed({ teachVoice(step, learned) }, 700); return@open }
                Speech.missedNames(phrases[step], t).forEach { w -> if (learned.none { it.equals(w, true) }) learned.add(w) }
                body.postDelayed({ teachVoice(step + 1, learned) }, 500)
            },
            onError = { msg -> if (!over) { over = true; AvatarService.holdMic(this, false); close(); showBanner(msg, MUTED) } })
        close = sheet(null, "Teach Atlas Your Voice · ${step + 1} of ${phrases.size}", "Read this aloud the way you'd normally say it. Take your time.", content = col,
            primaryLabel = "Done", onPrimary = { keepSheet = true; heard.text = "One moment…"; vi.finish() },
            secondaryLabel = "Stop", onSecondary = { if (!over) { over = true; vi.cancel(); AvatarService.holdMic(this, false) } },
            // ✕, a tap outside or Back stops the reading too (it went on listening and opened the next phrase)
            onClose = { if (!over) { over = true; vi.cancel(); AvatarService.holdMic(this, false) } })
        vi.start()
    }

    private fun stopVoice() {
        voiceInput?.cancel(); voiceInput = null
        AvatarService.holdMic(this, false)
        talkScreen?.level(0f)
    }

    // ================================================================ LOG
    // What Atlas keeps: reminders and things to remember. "Remember Something" on top, then the latest
    // [LOG_RECENT] entries; everything under Full History.
    private val LOG_RECENT = 4

    /** Showing every entry rather than the latest few. */
    private var logFull = false

    private class Entry(val at: Long, val task: Task?, val memory: com.anjy.atlas.core.Memory?)

    private fun entries(s: AtlasState): List<Entry> =
        (s.tasks.map { Entry(it.createdAt, it, null) } + s.memories.map { Entry(it.createdAt, null, it) }).sortedByDescending { it.at }

    /** "today 14:05" or "on Thu 12 Nov, 14:05", to follow a word like "Synced". */
    private fun whenSaid(ms: Long) = logged(ms).let { if (it.startsWith("Today ")) "today " + it.removePrefix("Today ") else "on $it" }

    private fun logged(ms: Long): String {
        val d = Instant.ofEpochMilli(ms).atZone(Engine.zone)
        return if (d.toLocalDate() == LocalDate.now(Engine.zone)) "Today ${Reminders.fmt(ms)}" else d.format(DateTimeFormatter.ofPattern("EEE d MMM, HH:mm", Locale.getDefault()))
    }

    private fun entryRow(e: Entry): View {
        val r = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; setPadding(0, dp(14), 0, dp(14)); gravity = Gravity.CENTER_VERTICAL; isClickable = true }
        val mid = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        val t = e.task; val m = e.memory
        if (t != null) {
            mid.addView(text(Plain.memory(t.title), 16f, if (t.status in setOf("done", "skipped", "cancelled")) MUTED else FG, MED, keepEmoji = true))
            val meta = mutableListOf<String>()
            t.startAt?.let { meta.add(whenLabel(it)) }
            if (t.recurrence != "none") meta.add(t.recurrence.replaceFirstChar { it.uppercase() })
            if (t.notes.isNotBlank()) meta.add(Plain.memory(t.notes))
            meta.add("Logged ${logged(t.createdAt)}")
            mid.addView(text(meta.joinToString(" · "), 13f, MUTED, keepEmoji = true))
        } else if (m != null) {
            mid.addView(text(Plain.memory(m.text), 16f, FG, keepEmoji = true))
            mid.addView(text("Remembered · ${logged(m.createdAt)}", 13f, MUTED))
        }
        r.addView(mid, LinearLayout.LayoutParams(0, WRAP, 1f))
        val (label, colr) = when {
            m != null -> "Memory" to GOLD
            t == null -> "" to MUTED
            t.status == "done" -> "Done" to DONE   // finished (as the PC's Log says), not "Doing it"
            t.status == "skipped" -> "Not doing" to MUTED
            t.status == "cancelled" -> "Cancelled" to MUTED
            t.status == "planned" && t.startAt != null && t.remindedAt == null -> "Upcoming" to ACCENT
            t.status == "planned" && t.startAt != null -> "Rang" to MUTED
            else -> "Note" to MUTED
        }
        if (label.isNotEmpty()) r.addView(text(label, 12f, colr, SEMI).apply {
            background = Finish(SURFACE, -1f, dark, density, glass = true); setPadding(dp(10), dp(4), dp(10), dp(5))
        })
        r.setOnClickListener { if (t != null) taskActions(t) else if (m != null) forgetSheet(m) }
        return r
    }

    private fun forgetSheet(m: com.anjy.atlas.core.Memory) {
        sheet(null, "Forget This?", m.text, primaryLabel = "Forget", primaryColor = MISS, onPrimary = {
            if (change { Engine.forget(it, m.id, System.currentTimeMillis()) }) Sync.noteDeleted(applicationContext, "memory", listOf(m.id)); ModelManager.markStale(); render(keepScroll = true)
        }, secondaryLabel = "Keep")
    }

    private fun taskActions(t: Task) {
        val acts = mutableListOf<Pair<String, () -> Unit>>()
        val now = System.currentTimeMillis()
        val reschedule = { scope.launch(Dispatchers.IO) { Reminders.tickAndSchedule(applicationContext) }; render(keepScroll = true) }
        acts.add("Edit" to { body.post { editTask(t) } })
        if (t.status == "planned") acts.add("Cancel It" to { change { Engine.cancel(it, t.id, now) }; reschedule() })
        acts.add("Delete" to {
            body.post {
                sheet(null, "Delete This?", t.title, primaryLabel = "Delete", primaryColor = MISS, onPrimary = {
                    if (change { Engine.delete(it, t.id, now) }) Sync.noteDeleted(applicationContext, "task", listOf(t.id)); reschedule()
                }, secondaryLabel = "Keep")
            }
        })
        choose(t.title, acts.map { it.first }) { i -> acts[i].second() }
    }

    private fun editTask(t: Task?) {
        var title = t?.title ?: ""
        var startAt: Long? = t?.startAt
        var recurrence = t?.recurrence ?: "none"
        var notes = t?.notes ?: ""
        val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        col.add(field("What", title) { title = it })
        col.add(eyebrow("Alarm"), 16)
        val whenRow = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        lateinit var whenBtn: TextView
        whenBtn = secondary(whenLabel(startAt)) {
            dateTimeSheet("When", startAt ?: (System.currentTimeMillis() + 60 * Engine.MIN)) { ms -> startAt = ms; whenBtn.text = whenLabel(ms) }
        }
        whenRow.addView(whenBtn, LinearLayout.LayoutParams(0, WRAP, 1f))
        whenRow.addView(secondary("No Alarm") { startAt = null; whenBtn.text = whenLabel(null) }, LinearLayout.LayoutParams(WRAP, WRAP).apply { leftMargin = dp(8) })
        col.add(whenRow, 8)
        col.add(eyebrow("Repeats"), 16)
        col.add(chipGroup(listOf("none" to "Never", "daily" to "Daily", "weekdays" to "Weekdays", "weekly" to "Weekly"), { it == recurrence }) { recurrence = it }, 8)
        col.add(eyebrow("Notes"), 16)
        col.add(field("Optional", notes, multi = true) { notes = it }, 8)
        sheet(null, if (t == null) "New Reminder" else "Edit Reminder", null, content = col, primaryLabel = if (t == null) "Add" else "Save", onPrimary = {
            if (recurrence != "none" && startAt == null) { keepSheet = true; showBanner("A repeating reminder needs a day and time.", MUTED); return@sheet }
            if (startAt != null && startAt!! < System.currentTimeMillis() - Engine.MIN && t == null) { keepSheet = true; showBanner("That time has passed.", MUTED); return@sheet }
            val now = System.currentTimeMillis()
            try {
                Store.edit(this) { s ->
                    if (t == null) Engine.create(s, title, now, startAt, 15, notes, "normal", recurrence)
                    else Engine.update(s, t.id, title, now, startAt, t.durationMin, notes, t.priority, recurrence).also { if (startAt != null && startAt!! > now) { it.status = "planned"; it.remindedAt = null } }
                }
                scope.launch(Dispatchers.IO) { Reminders.tickAndSchedule(applicationContext) }
                render(keepScroll = true)
            } catch (e: Exception) { keepSheet = true; showBanner(Store.words(e), MISS) }
        }, secondaryLabel = "Cancel")
    }

    private fun renderLog() {
        val s = snapshot()
        val all = entries(s)
        if (logFull) {
            pageTitle("Full History", roundIcon("close", "Back to the Log") { logFull = false; render() }.apply { layoutParams = LinearLayout.LayoutParams(dp(44), dp(44)) })
            body.add(text("Everything Atlas has logged, newest first (${all.size}).", 15f, MUTED), 6)
        } else {
            pageTitle("Log", roundIcon("plus", "New reminder") { editTask(null) }.apply { layoutParams = LinearLayout.LayoutParams(dp(44), dp(44)) })
            body.add(text("What Atlas is keeping for you. Reminders ring like an alarm at their time.", 15f, MUTED), 6)
        }
        if (!logFull) {
            // remembering something is one quiet line: type, then the check (or just tell Atlas in chat)
            body.add(rememberRow(), 18)
            if (all.isEmpty()) {
                body.add(card().apply {
                    addView(text("Nothing logged yet", 18f, FG, HEAD))
                    add(text("Tell Atlas “remind me to pick up my sister Thursday at 4” or “remember my locker code is on the fridge”, and it lands here.", 15f, MUTED), 6)
                }, 22)
                return
            }
            // what's coming up first, soonest first; then the latest of everything
            val now = System.currentTimeMillis()
            val soon = all.filter { e -> e.task?.let { it.status == "planned" && (it.startAt ?: 0L) > now } == true }.sortedBy { it.task!!.startAt }.take(3)
            if (soon.isNotEmpty()) {
                body.add(eyebrow("Coming Up"), 22)
                val cu = card().apply { setPadding(dp(18), dp(4), dp(18), dp(4)) }
                soon.forEachIndexed { i, e -> if (i > 0) cu.addView(hairline(), LinearLayout.LayoutParams(MATCH, dp(1))); cu.addView(entryRow(e)) }
                body.add(cu, 8)
            }
            val rest = all.filter { it !in soon }
            val shown = rest.take(LOG_RECENT)
            if (shown.isNotEmpty()) {
                body.add(eyebrow("Latest"), 22)
                val c = card().apply { setPadding(dp(18), dp(4), dp(18), dp(4)) }
                shown.forEachIndexed { i, e -> if (i > 0) c.addView(hairline(), LinearLayout.LayoutParams(MATCH, dp(1))); c.addView(entryRow(e)) }
                body.add(c, 8)
            }
            body.add(secondary(if (all.size > LOG_RECENT) "Full History (${all.size})" else "Full History") { logFull = true; render() }, 12)
            return
        } else if (all.isEmpty()) return
        val c = card().apply { setPadding(dp(18), dp(4), dp(18), dp(4)) }
        all.forEachIndexed { i, e ->
            if (i > 0) c.addView(hairline(), LinearLayout.LayoutParams(MATCH, dp(1)))
            c.addView(entryRow(e))
        }
        body.add(c, 16)
    }

    /** "Remember something…" as one glass line with a round check that lights up once there's something to keep. */
    private fun rememberRow(): View {
        val row = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL
            background = Finish(SURFACE, dp(26).toFloat(), dark, density, glass = true)
            setPadding(dp(6), dp(4), dp(4), dp(4)); minimumHeight = dp(52)
        }
        var v = ""
        lateinit var key: FrameLayout
        var paintKey: (Boolean) -> Unit = {}
        val f = EditText(this).apply {
            hint = "Remember something…"; setTextColor(FG); setHintTextColor(MUTED); textSize = 15f; typeface = MED
            background = null; setPadding(dp(12), dp(10), dp(8), dp(10)); maxLines = 4; minHeight = dp(44)
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_FLAG_CAP_SENTENCES or InputType.TYPE_TEXT_FLAG_MULTI_LINE
            contentDescription = "Something for Atlas to remember"
            addTextChangedListener(object : TextWatcher {
                override fun beforeTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
                override fun onTextChanged(s: CharSequence?, a: Int, b: Int, c: Int) {}
                override fun afterTextChanged(s: Editable?) { v = s?.toString() ?: ""; paintKey(v.isNotBlank()) }
            })
        }
        val tick = LineIcon(this@MainActivity, "check")
        key = FrameLayout(this).apply {
            addView(tick, FrameLayout.LayoutParams(dp(18), dp(18), Gravity.CENTER))
            isClickable = true; contentDescription = "Save to memory"
            setOnClickListener {
                val t = Plain.memory(v)
                if (t.isEmpty()) return@setOnClickListener
                if (!change { Engine.remember(it, t, System.currentTimeMillis()) }) return@setOnClickListener
                ModelManager.markStale()
                haptic(); showBanner("Remembered."); render(keepScroll = true)
            }
            pressFx()
        }
        paintKey = { on ->
            key.isEnabled = on
            key.background = if (on) GradientDrawable().apply { shape = GradientDrawable.OVAL; colors = intArrayOf(Palette.DARK.primaryTop, Palette.DARK.primaryBottom) } else quietBg()
            tick.color = if (on) Palette.DARK.onPrimary else quietMuted()
        }
        paintKey(false)
        row.addView(f, LinearLayout.LayoutParams(0, WRAP, 1f))
        row.addView(key, LinearLayout.LayoutParams(dp(44), dp(44)))
        return row
    }

    // ================================================================ THIS DEVICE

    /** What this phone has right now, and what Atlas will (and won't) run on it because of that. */
    private fun deviceCard() {
        val d = try { DeviceProfiler.read(this) } catch (e: Exception) { return }
        fun gb(mb: Long) = if (mb < 0) "?" else "%.1f GB".format(mb / 1024.0)
        body.add(eyebrow("This Device"), 16)
        val c = card()
        c.addView(text(d.model.ifBlank { "This phone" }, 18f, FG, HEAD, keepEmoji = true))
        val chip = listOfNotNull(d.chip.ifBlank { null }, if (d.cores > 0) "${d.cores} cores" + (if (d.bigCores in 1 until d.cores) " (${d.bigCores} fast)" else "") else null).joinToString(" · ")
        val lines = listOfNotNull(
            "Memory: ${gb(d.availRamMb)} free of ${gb(d.totalRamMb)}",
            if (chip.isNotEmpty()) "Chip: $chip" else null,
            if (d.graphics.isNotBlank()) "Graphics: ${d.graphics}" else null,
            "Heat: ${ModelDirector.thermalWord(d.thermal)}",
            "Battery: " + (if (d.batteryPct < 0) "unknown" else "${d.batteryPct}%") + (if (d.charging) ", charging" else "") + (if (d.powerSave) ", Battery Saver on" else ""),
            if (d.freeStorageMb >= 0) "Storage: ${gb(d.freeStorageMb)} free" else null)
        c.add(text(lines.joinToString("\n"), 14f, MUTED), 6)
        ModelDirector.holdingBack(d)?.let { c.add(text(it, 14f, FG, MED), 10) }

        val name = ModelManager.modelName(this)
        if (name == null) c.add(text("No offline model yet. When you add one, Atlas checks it fits this phone's free memory before every load.", 14f, MUTED), 10)
        else {
            val f = ModelManager.modelFile(this)
            val spec = DeviceGuard.cachedSpec(this, f, name)
            if (spec == null) {
                // first time for this file: read what it needs in the background, then show it
                c.add(text("Offline model: checking what $name needs…", 14f, MUTED, keepEmoji = true), 10)
                scope.launch(Dispatchers.IO) { DeviceGuard.spec(applicationContext, f, name); withContext(Dispatchers.Main) { if (tab == 2) render(keepScroll = true) } }
            } else {
                val rec = DeviceGuard.record(this, spec)
                val v = ModelDirector.decide(d, spec, rec, DeviceGuard.force(this))
                c.add(text("Offline model", 15f, FG, MED), 12)
                c.add(text((if (v.allowed) "Will run here. " else "Held back. ") + v.reason, 14f, if (v.allowed) MUTED else FG, keepEmoji = true), 4)
                c.add(text("Needs about ${gb(v.peakMb)} at its peak (the file, plus memory for an 8,192-token conversation, plus working space)." +
                    (if (!spec.known) " The file didn't state its layout, so this is an estimate." else ""), 13f, MUTED), 4)
                if (rec != null && rec.tokensPerSec > 0) c.add(text("Last ran here at about ${"%.0f".format(rec.tokensPerSec)} tokens a second" +
                    (if (rec.firstTokenMs > 0) ", first word after ${"%.1f".format(rec.firstTokenMs / 1000.0)} s" else "") +
                    (if (rec.loadMs > 0) ", loaded in ${"%.0f".format(rec.loadMs / 1000.0)} s" else "") + ".", 13f, MUTED), 4)
                if (rec != null && rec.died > 0) c.add(text("It has stopped ${rec.died} time${if (rec.died == 1) "" else "s"} on this phone.", 13f, MUTED), 4)
                c.add(switchRow(null, "Run It Anyway", DeviceGuard.force(this)) { on -> DeviceGuard.setForce(this, on); render(keepScroll = true) }, 12)
                c.add(text("On: Atlas loads the model even when memory is tight or Battery Saver is on. It still won't when the phone is hot or the model can't fit at all. The model runs apart from Atlas, so the worst case is the model stopping, not Atlas.", 13f, MUTED), 6)
            }
        }
        c.add(text("The offline model is put away after 10 minutes unused, or when Android says memory is short, and loads again when needed. These checks stay on this phone.", 13f, MUTED), 10)
        body.add(c, 8)
    }

    // ================================================================ BOTS

    /**
     * Under the team on the Bots page: a new bot, group chats, the Library, and the older routines and skills. The team
     * itself is a list of conversations like Grok Bot's (HomeUi.kt): a row opens that bot's own (CrewActivity).
     */
    /** Everything [fillMoreBots] is drawn from. */
    internal fun moreBotsSay(): Any = listOf(BotExtras.specialists.size, try { BotMirror.others(this).joinToString { it.toString() } } catch (_: Exception) { "" },
        Threads.groups().map { t -> listOf(t.id, t.title, t.participants, ThreadRules.preview(t)?.text, t.updatedAt / 60_000, Threads.unread(t.id), Threads.approvalsWaiting(t.id), t.participants.any { CrewActivity.statusOf(it).second == "live" }) })
    internal fun fillMoreBots(body: LinearLayout) {
        val newKeys = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        newKeys.addView(pill("New bot") { startActivity(CrewActivity.newBot(this)) })
        newKeys.addView(pill("New group") { startActivity(CrewActivity.newGroup(this)) }, LinearLayout.LayoutParams(WRAP, WRAP).apply { leftMargin = dp(8) })
        body.add(newKeys, 12, WRAP)
        if (BotExtras.specialists.isEmpty()) body.add(text("New bot makes one in a tap: a trader, an inbox checker, a reel poster, a researcher… or describe your own.", 14f, MUTED), 10)

        body.add(eyebrow("Group Chats"), 22)
        val gs = Threads.groups()
        if (gs.isEmpty()) body.add(card().apply { addView(text("You and several bots in one conversation: @mention one to give it the job, and they hand work to each other. New Group starts one.", 15f, MUTED)) }, 8)
        else { val gl = card().apply { setPadding(dp(6), dp(6), dp(6), dp(6)) }; gs.forEach { gl.addView(groupRow(it)) }; body.add(gl, 8) }

        // >>> library: everything bots made (LibraryActivity)
        body.add(card().apply {
            isClickable = true; pressFx(); contentDescription = "Library: documents, spreadsheets, pages and downloads your bots made"
            setOnClickListener { startActivity(LibraryActivity.intent(this@MainActivity)) }
            addView(text("Library  ›", 17f, FG, HEAD))
            add(text("Documents, spreadsheets, pages and downloads your bots made", 13f, MUTED, MED), 4)
        }, 12)
        // <<< library
        // the older routines and skills
        val ex = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        listOf("Routines" to "routines", "Skills" to "skills").forEachIndexed { i, (l, pg) ->
            ex.addView(secondary(l) { startActivity(BotExtrasActivity.intent(this, pg)) }, LinearLayout.LayoutParams(0, WRAP, 1f).apply { if (i > 0) leftMargin = dp(8) })
        }
        body.add(ex, 12)
        val elsewhere = try { BotMirror.others(this) } catch (_: Exception) { emptyList() }
        renderBotsElsewhere(elsewhere, body)
    }

    private fun crewAgo(ms: Long): String {
        if (ms <= 0) return ""
        val s = (System.currentTimeMillis() - ms) / 1000
        return when { s < 60 -> "now"; s < 3600 -> "${s / 60}m"; s < 86400 -> "${s / 3600}h"; else -> java.text.SimpleDateFormat("d MMM", java.util.Locale.getDefault()).format(java.util.Date(ms)) }
    }

    private fun crewBadge(threadId: String?, extraWaiting: Int): View? {
        val ap = (threadId?.let { Threads.approvalsWaiting(it) } ?: 0) + extraWaiting
        val un = threadId?.let { Threads.unread(it) } ?: 0
        if (ap == 0 && un == 0) return null
        return TextView(this).apply {
            text = if (ap > 0) "$ap" else if (un > 99) "99+" else "$un"
            textSize = 12f; typeface = SEMI; gravity = Gravity.CENTER; minWidth = dp(22); setPadding(dp(7), dp(2), dp(7), dp(3))
            setTextColor(if (ap > 0) Palette.NEEDS_INK else ON)
            background = android.graphics.drawable.GradientDrawable().apply { cornerRadius = dp(11).toFloat(); setColor(if (ap > 0) Palette.NEEDS else BLUE) }
            contentDescription = if (ap > 0) "$ap waiting for your OK" else "$un unread"
        }
    }

    private fun crewRowShell(title: String, line1: CharSequence, line2: String, at: Long, badge: View?, onTap: () -> Unit): View {
        val r = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(dp(10), dp(10), dp(10), dp(10)); minimumHeight = dp(64)
            isClickable = true; isFocusable = true; pressFx()
            setOnClickListener { performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY); onTap() }
        }
        val mid = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; setPadding(dp(12), 0, dp(8), 0) }
        val top = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        top.addView(text(title, 16f, FG, MED, keepEmoji = true).apply { maxLines = 1; ellipsize = android.text.TextUtils.TruncateAt.END }, LinearLayout.LayoutParams(0, WRAP, 1f))
        top.addView(text(crewAgo(at), 12f, FAINT))
        mid.addView(top)
        mid.addView(text("", 13f, MUTED).apply { text = line1; maxLines = 1; ellipsize = android.text.TextUtils.TruncateAt.END })
        mid.addView(text(line2, 13f, FAINT, keepEmoji = true).apply { maxLines = 1; ellipsize = android.text.TextUtils.TruncateAt.END })
        r.addView(mid, LinearLayout.LayoutParams(0, WRAP, 1f))
        if (badge != null) r.addView(badge, LinearLayout.LayoutParams(WRAP, WRAP))
        r.contentDescription = "$title. $line1. $line2"
        return r
    }

    private fun groupRow(t: ThreadRules.Thread): View {
        val who = t.participants.filter { it != ThreadRules.USER }
        val working = who.any { CrewActivity.statusOf(it).second == "live" }
        val p = ThreadRules.preview(t)
        val last = if (p == null) "No messages yet." else "${Threads.nameOf(p.from)}: ${p.text.replace(Regex("\\s+"), " ").take(140)}"
        return crewRowShell(t.title, (if (working) "Working: " else "") + who.joinToString(", ") { Threads.nameOf(it) } + " and Atlas", last, p?.at ?: t.updatedAt, crewBadge(t.id, 0)) {
            startActivity(CrewActivity.thread(this, t.id))
        }
    }

    /** Bots working on the other device (read-only here: each job runs where it was started). Tap one for its report. */
    private fun renderBotsElsewhere(list: List<org.json.JSONObject>, body: LinearLayout) {
        if (list.isEmpty()) return
        val where = if (list.any { it.optString("platform") == "windows" }) "On Your PC" else "On Your Other Device"
        body.add(eyebrow(where), 22)
        list.take(20).forEach { v ->
            val c = card()
            c.addView(text(v.optString("goal"), 17f, FG, HEAD).apply { maxLines = 3; ellipsize = android.text.TextUtils.TruncateAt.END })
            val total = v.optInt("total"); val cur = v.optString("current")
            val line = listOfNotNull(v.optString("label").ifBlank { null }, if (v.optString("state") == BotRules.RUNNING && cur.isNotBlank()) cur else null,
                if (total > 0) "plan ${v.optInt("done")}/$total" else null).joinToString(" · ")
            c.add(text(line, 13f, MUTED, MED).apply { maxLines = 1; ellipsize = android.text.TextUtils.TruncateAt.END }, 6)
            val report = v.optString("report")
            if (report.isNotBlank()) {
                c.isClickable = true; c.pressFx()
                c.setOnClickListener {
                    val tv = TextView(this).apply { text = Plain.reply(report); setTextColor(FG); textSize = 15f; setTextIsSelectable(true) }
                    // a long report scrolls inside the sheet
                    val sv = android.widget.ScrollView(this).apply {
                        addView(tv)
                        layoutParams = LinearLayout.LayoutParams(MATCH, (resources.displayMetrics.heightPixels * 0.55f).toInt())
                    }
                    sheet(null, v.optString("goal").take(80), "Its report, from your other device.", content = sv, primaryLabel = "Close", onPrimary = {})
                }
            }
            body.add(c, 10)
        }
    }

    // ================================================================ ME

    /** Every other service, each with its one-line note, plus adding one of your own. */
    private fun moreServices(shownAlready: Set<String>) {
        val rest = Providers.all.filter { it.id !in shownAlready }
        choose("More Services", rest.map { if (it.note.isNotBlank()) "${it.name} — ${it.note}" else it.name } + "Add Your Own Service…") { pick ->
            if (pick < rest.size) { brainShown = rest[pick].id; render(keepScroll = true) } else customServiceSheet(null)
        }
    }

    /** Add (or edit) a service of your own: any address that speaks the OpenAI chat format. */
    private fun customServiceSheet(editing: Providers.Provider?) {
        var name = editing?.name ?: ""; var base = editing?.let { Providers.baseUrl(this, it) } ?: ""; var model = editing?.let { Providers.model(this, it) } ?: ""
        val box = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        box.addView(field("Name (e.g. My Server)", name) { name = it })
        box.add(field("Address ending in /v1", base) { base = it }, 8)
        box.add(field("Model name", model) { model = it }, 8)
        sheet(null, if (editing == null) "Add a Service" else editing.name, "Any service that speaks the OpenAI chat format, with tool calling. Its keys work like the others: Atlas switches between them when one runs out.", wider = true,
            content = box, primaryLabel = "Save", onPrimary = {
                val b = base.trim()
                // Android lets Atlas use plain http:// only for 127.0.0.1 (network_security_config.xml): any other http://
                // address saved fine here and then failed on every request. The card stays open so nothing typed is lost.
                if (name.isBlank() || !(b.startsWith("https://", true) || Regex("^http://127\\.0\\.0\\.1(:\\d+)?(/.*)?$", RegexOption.IGNORE_CASE).matches(b))) {
                    keepSheet = true
                    showBanner(if (b.startsWith("http://", true)) "Android only allows https:// addresses (plain http:// works only for 127.0.0.1)." else "It needs a name and an address starting with https://", MUTED)
                    return@sheet
                }
                if (editing == null) { val p = Providers.addCustom(this, name, b, model); brainShown = p.id }
                else Providers.updateCustom(this, editing.id, name, b, model)
                render(keepScroll = true)
            }, secondaryLabel = "Cancel")
    }

    private fun renderMe() {
        val st = Store.read(this) { it.settings }
        pageTitle("Me")

        // Brain: any AI service, with the user's own key
        body.add(eyebrow("Brain"), 16)
        val brain = card()
        val active = Providers.active(this)
        val shown = Providers.byId(brainShown) ?: active ?: Providers.all.first()
        brainShown = shown.id
        brain.addView(text(active?.let { "${it.name} · ${Providers.model(this, it)}" } ?: "Not set up", 20f, FG, HEAD))
        brain.add(text(if (active != null) "Atlas thinks with ${active.name}. Add as many keys as you like: when one runs out, Atlas switches to the next and carries on${if (KeyRouter.dontSwitch(this)) "." else ", then to another service."}"
            else "Paste a key from any AI service below. Atlas needs one to think properly and to use your phone.", 14f, if (active != null) DONE else MUTED), 4)
        // a saved key that couldn't be unlocked, or keys kept in plain text because the Keystore refused (Secrets.kt)
        Secrets.keysNotice(this)?.let { brain.add(text(it, 13f, WARM), 6) }
        var keyDraft = ""
        val kf = field("Paste an API key (${shown.keyHint})", "") { keyDraft = it }.apply {
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD; typeface = BODY; setSingleLine(true)   // (a password box brings its own typewriter face)
        }
        brain.add(kf, 14)
        brain.add(eyebrow("Service"), 12)
        // the services you use (with keys) stay in view; the rest are one tap away under More Services
        val mine = Providers.all.filter { it.id == shown.id || it.id == active?.id || Providers.hasKeys(this, it.id) }
        brain.add(chipGroup(mine.map { it.id to it.name } + ("_more" to "More Services…"), { it == shown.id }) { id ->
            if (id == "_more") moreServices(mine.map { it.id }.toSet()) else { brainShown = id; render(keepScroll = true) }
        }, 8)
        if (shown.note.isNotBlank()) brain.add(text(shown.note, 13f, MUTED), 6)
        val kr = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        kr.addView(primary("Add Key") {
            val k = keyDraft.trim()
            if (k.length < 16) { showBanner("That doesn't look like a whole key.", MUTED); return@primary }
            // a recognisable key picks its own service; DeepSeek and custom keys look like OpenAI's, so the chip decides
            val id = Providers.keyTarget(k, shown.id)
            Providers.setKey(this, id, k); Providers.choose(this, id); brainShown = id
            showBanner("Key added to ${Providers.byId(id)?.name}. Testing it…"); testKey(k, id)
            render(keepScroll = true)
        }, LinearLayout.LayoutParams(0, WRAP, 1f))
        if (shown.keyUrl.isNotEmpty()) kr.addView(secondary("Get a Key") {
            try { startActivity(Intent(Intent.ACTION_VIEW, Uri.parse(shown.keyUrl))) } catch (_: Exception) { showBanner("Open ${shown.keyUrl} in your browser.", MUTED) }
        }, LinearLayout.LayoutParams(0, WRAP, 1f).apply { leftMargin = dp(8) })
        brain.add(kr, 10)
        if (shown.id == "custom") brain.add(settingRow("Address", Providers.baseUrl(this, shown).ifEmpty { "Not set" }) {
            var v = Providers.baseUrl(this, shown)
            sheet(null, "Service Address", "The OpenAI-compatible address, ending in /v1 (for example https://api.example.com/v1).", content = field("https://…/v1", v) { v = it }, wider = true, primaryLabel = "Save", onPrimary = {
                Store.putString(this, "base_custom", v.trim()); render(keepScroll = true)
            }, secondaryLabel = "Cancel")
        }, 10)
        if (shown.custom && shown.id != "custom") {
            brain.add(settingRow("Address", Providers.baseUrl(this, shown).ifEmpty { "Not set" }) { customServiceSheet(shown) }, 10)
            brain.add(secondary("Remove ${shown.name}") {
                sheet(null, "Remove ${shown.name}?", "Its keys go too.", primaryLabel = "Remove", primaryColor = MISS, onPrimary = {
                    Providers.removeCustom(this, shown.id); brainShown = null; render(keepScroll = true)
                }, secondaryLabel = "Keep")
            }, 10)
        }
        brain.add(settingRow("Model", Providers.model(this, shown).ifEmpty { "Not set" }) {
            var m = Providers.model(this, shown)
            sheet(null, "${shown.name} Model", if (shown.defaultModel.isNotEmpty()) "Leave it as ${shown.defaultModel} unless you want another of ${shown.name}'s models." else "The model's name, as your service writes it.",
                content = field("Model name", m) { m = it }, primaryLabel = "Save", onPrimary = {
                    Providers.setModel(this, shown.id, m.trim().ifEmpty { shown.defaultModel }); render(keepScroll = true)
                }, secondaryLabel = "Cancel")
        }, 10)
        // the service's keys: each with its state; tap one to wake it or remove it
        val pool = Providers.keys(this, shown.id)
        if (pool.isNotEmpty()) {
            brain.add(eyebrow("${shown.name} Keys (${pool.size})"), 14)
            val kc = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
            val now = System.currentTimeMillis()
            pool.forEachIndexed { i, e ->
                if (i > 0) kc.addView(hairline(), LinearLayout.LayoutParams(MATCH, dp(1)))
                val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(0, dp(10), 0, dp(10)); isClickable = true }
                val masked = if (e.key.length > 10) e.key.take(4) + "••••" + e.key.takeLast(4) else "••••"
                val words = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
                words.addView(text(masked, 15f, FG, MONO))
                val state = when {
                    e.bad -> "Turned down" + if (e.problem.isNotBlank()) ": ${e.problem.take(70)}" else ""
                    e.restUntil > now -> "Ran out · back at ${Reminders.fmt(e.restUntil)}"
                    i == pool.indexOfFirst { it.usable(now) } && active?.id == shown.id -> "In use"
                    else -> "Ready"
                }
                words.addView(text(state, 12f, when { e.bad -> MISS; e.restUntil > now -> MUTED; else -> DONE }))
                row.addView(words, LinearLayout.LayoutParams(0, WRAP, 1f))
                row.setOnClickListener {
                    choose(masked, listOf("Try It Again Now", "Remove This Key")) { pick ->
                        if (pick == 0) { Providers.wakeKey(this, shown.id, e.key); render(keepScroll = true) }
                        else { Providers.removeKey(this, shown.id, e.key); render(keepScroll = true) }
                    }
                }
                kc.addView(row)
            }
            brain.add(kc, 4)
            val tr = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
            if (active?.id != shown.id) tr.addView(secondary("Use ${shown.name}") { Providers.choose(this, shown.id); render(keepScroll = true) }, LinearLayout.LayoutParams(0, WRAP, 1f).apply { rightMargin = dp(8) })
            tr.addView(secondary("Test") { testKey(Providers.key(this, shown.id), shown.id) }, LinearLayout.LayoutParams(0, WRAP, 1f))
            brain.add(tr, 8)
        }
        brain.add(switchRow(null, "Quick Answers", Fast.quick(this)) { on -> Fast.setQuick(this, on); render(keepScroll = true) }, 14)
        brain.add(text("With NVIDIA's big Nemotron: a simple question of general knowledge goes to its smaller one, which starts sooner but knows a little less. Most questions about you, money, messages, health or today go to the big one, and so does anything that needs doing. It can miss one: for anything that matters, leave this off.", 13f, MUTED), 6)
        brain.add(switchRow(null, "Don't Switch Services", KeyRouter.dontSwitch(this)) { on -> KeyRouter.setDontSwitch(this, on); render(keepScroll = true) }, 14)
        brain.add(text(if (KeyRouter.dontSwitch(this)) "Atlas stays on ${active?.name ?: "the service you chose"}, even when it runs out or there's no internet. Your other ${active?.name ?: ""} keys can still take over.".replace("  ", " ")
            else "Off: when a service keeps failing (Atlas tries it 3 times first) or all its keys run out, Atlas moves to another service with a key and carries on.", 13f, MUTED), 6)
        brain.add(text((if (KeyShare.on(this) && Sync.linked(this)) "Share My AI Keys is on: your keys also go to your PC, inside the encrypted sync (never in backups)." else "Keys stay on this phone (not in backups; they go to your PC only if you turn on Share My AI Keys under Your Devices).") + " When Atlas thinks online, what you say goes to that service; free tiers may use it to improve their products.", 13f, MUTED), 12)
        body.add(brain, 8)

        // Offline model
        body.add(eyebrow("Offline Brain"), 16)
        val off = card()
        off.addView(text(ModelManager.modelName(this) ?: "No Offline Model", 18f, FG, HEAD, keepEmoji = true))
        off.add(text((if (active != null) "Used only when there's no internet. It runs separately, so it can't close Atlas. " else "Runs separately, so it can't close Atlas. ") + ModelManager.status, 14f, MUTED), 4)
        val progress = text("", 14f, ACCENT, MED, keepEmoji = true)
        off.add(progress, 4)
        modelProgressView = progress
        off.add(secondary("Choose Model File") {
            startActivityForResult(Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*"), REQ_MODEL)
        }, 12)
        if (ModelManager.modelName(this) != null) {
            val br = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
            br.addView(secondary(if (ModelManager.ready) "Reload" else "Load") {
                progress.text = "Loading…"; scope.launch { ModelManager.load(applicationContext); render(keepScroll = true) }
            }, LinearLayout.LayoutParams(0, WRAP, 1f))
            if (ModelManager.ready) br.addView(secondary("Unload") { ModelManager.unload(this); render(keepScroll = true) }, LinearLayout.LayoutParams(0, WRAP, 1f).apply { leftMargin = dp(8) })
            br.addView(secondary("Remove") {
                sheet(null, "Remove the Model?", ModelManager.modelName(this) ?: "Model file", primaryLabel = "Remove", primaryColor = MISS, onPrimary = {
                    scope.launch(Dispatchers.IO) { ModelManager.remove(applicationContext); withContext(Dispatchers.Main) { render(keepScroll = true) } }
                }, secondaryLabel = "Keep")
            }, LinearLayout.LayoutParams(0, WRAP, 1f).apply { leftMargin = dp(8) })
            off.add(br, 8)
        }
        body.add(off, 8)
        deviceCard()

        // Phone control
        body.add(eyebrow("Phone Control"), 16)
        val pc = card()
        val connected = PhoneControl.on()
        val switched = AtlasAccess.enabledInSettings(this)
        pc.addView(text(when { connected -> "On"; switched -> "Switched on, waiting for Android"; else -> "Off" }, 18f, if (connected) DONE else FG, HEAD))
        pc.add(text("Lets Atlas open apps, read the screen, tap, type and scroll for you, like a person would. It only acts when you ask it to.", 14f, MUTED), 4)
        if (!connected) {
            pc.add(primary("Turn On in Settings") {
                try { startActivity(Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS)) } catch (_: Exception) { startActivity(Intent(Settings.ACTION_SETTINGS)) }
            }, 14)
            pc.add(text("In Accessibility, find Atlas (sometimes under “Installed apps” or “Downloaded apps”) and switch it on. If Android says it's a restricted setting: open App Info below, tap ⋮ at the top right, choose “Allow restricted settings”, then try again.", 13f, MUTED), 10)
            pc.add(secondary("App Info") { startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:$packageName"))) }, 10)
        } else pc.add(secondary("Accessibility Settings") { startActivity(Intent(Settings.ACTION_ACCESSIBILITY_SETTINGS)) }, 12)
        body.add(pc, 8)

        // >>> voices that run on this phone: hear, download, use, delete (VoicesUi.kt)
        body.add(eyebrow("Voices"), 16)
        body.add(voicesCard(), 8)
        // <<< voices

        // Voice
        body.add(eyebrow("Voice"), 16)
        val vc = card()
        val micOk = checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED
        val downloading = HotwordFiles.downloadState
        vc.addView(switchRow(null, "“Hey Atlas” (beta)", st.wakeWord && micOk && HotwordFiles.ready(this), enabled = downloading == null) { on ->
            if (!on) { change { it.settings.wakeWord = false }; AvatarService.refresh(this); body.postDelayed({ if (tab == 2) render(keepScroll = true) }, 600); return@switchRow }
            if (checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
                requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO), REQ_MIC_WAKE); return@switchRow
            }
            enableWake()
        })
        val hwState = AvatarService.hotwordState(this)
        val crash = Store.getString(this, "hotwordCrash")?.takeIf { it.isNotBlank() }
        vc.add(text(when {
            downloading != null -> "Getting the Hey Atlas model (${HotwordFiles.MODEL_MB} MB, once): $downloading…"
            !st.wakeWord && crash != null -> "Hey Atlas switched itself off because its speech engine crashed twice on this phone (Atlas itself was fine). Details are under Diagnostics. You can switch it on to try again."
            st.wakeWord && hwState == "listening" -> "Listening for “Hey Atlas”. Say it clearly; it's in beta and can miss. Atlas on screen grows and listens; when you stop talking it shrinks back. Android shows its green microphone dot while it listens, and it uses some battery."
            st.wakeWord && !AvatarService.canShow(this) -> "Atlas also needs “Display over other apps” (Atlas On Screen below) to answer over other apps."
            st.wakeWord -> "Starting… If it stays like this, tap “Start listening” on Atlas's notification."
            else -> "Say “Hey Atlas” from anywhere to ask something without opening the app. It's heard on the phone only; nothing is recorded or sent. Switching it on downloads a ${HotwordFiles.MODEL_MB} MB speech model once."
        }, 13f, MUTED), 8)
        if (st.wakeWord) {
            // the listener reads this when it (re)starts: let go of the microphone and take it back
            vc.add(switchRow(null, "Wake More Easily", HotwordFiles.sensitive(this)) { on ->
                HotwordFiles.setSensitive(this, on)
                AvatarService.holdMic(this, true); body.postDelayed({ AvatarService.holdMic(this, false) }, 700)
            }, 8)
            vc.add(text("For a noisy room or when it misses you. Look-alike words (“at last”) may wake it now and then.", 13f, MUTED), 6)
        }
        vc.add(switchRow(null, "Speak Replies", st.speakReplies) { on -> if (!change { it.settings.speakReplies = on }) render(keepScroll = true) }, 8)
        vc.add(text("Spoken questions always get a spoken answer.", 13f, MUTED), 6)
        vc.add(switchRow(null, "Natural Voice", Voice.natural(this)) { on -> Voice.setNatural(this, on); render(keepScroll = true) }, 10)
        val eng = Voice.engine(this)
        vc.add(text(when {
            eng == LocalVoice.ID -> "${Voice.currentLabel(this)}, on this phone: no key, no internet (choose it under Voices above)."
            !Voice.natural(this) -> if (LocalVoice.backup(this) != null) "Daniel speaks, the voice on this phone. English only: replies in other languages are on the screen only." else "Off means Daniel speaks, and he isn't on this phone yet: replies are on the screen only until you download him under Voices above."
            eng == LaptopVoice.ID -> "Atlas Voice: Atlas's own designed voice, made on your laptop's graphics card and sent here while they're linked."
            eng == ElevenLabs.ID -> "Atlas's own voice, designed for it on ElevenLabs from a description (uses your ElevenLabs key; made once, then kept)."
            eng == "gemini" -> "A human-sounding voice from Gemini (uses your Gemini key)."
            eng == "openai" -> "A human-sounding voice from OpenAI (uses your OpenAI key)."
            else -> "Natural voices come from ElevenLabs, Gemini or OpenAI: add one of their keys. Until then " + if (LocalVoice.backup(this) != null) "Daniel speaks, the backup voice on this phone." else "replies are on the screen only, unless you download Daniel, the backup voice, under Voices above."
        } + (Voice.lastSpoke?.let { "\nLast reply was spoken by $it." } ?: "")
          + (VoiceTimes.line(Store.getString(this, VoiceTimes.KEY))?.let { "\n$it" } ?: "")
          + (Fast.line(this)?.let { "\n$it" } ?: "")
          + (Voice.lastProblem?.let { "\nThe natural voice failed last time ($it), so another voice stood in." } ?: ""), 13f, MUTED), 6)
        // >>> voice check: which voice really speaks, and exactly why another one can't (Voice.testAll)
        Voice.engineState.filterKeys { it in Voice.ENGINES }.takeIf { it.isNotEmpty() }?.let { st ->
            vc.add(text(st.entries.joinToString("\n") { "${Voice.engineName(it.key)}: ${it.value}" }, 13f, MUTED), 6)
        }
        vc.add(secondary("Test Each Voice") {
            showBanner("Testing each voice in turn…")
            Voice.testAll(this) { report ->
                if (isFinishing || isDestroyed) return@testAll   // the screen was rebuilt meanwhile (font size, language): its dialog would crash
                OwnScreen.show(android.app.AlertDialog.Builder(this).setTitle("Atlas's voices").setMessage(report).setPositiveButton("OK", null).create())
                if (tab == 2) render(keepScroll = true)
            }
        }, 10)
        // <<< voice check
        // >>> atlas voice: Atlas's designed voice from the linked laptop (LaptopVoice.kt)
        if (Sync.linked(this)) {
            vc.add(switchRow(null, "Atlas Voice from My Laptop", LaptopVoice.enabled(this)) { on -> LaptopVoice.setEnabled(this, on); render(keepScroll = true) }, 10)
            vc.add(text(if (LaptopVoice.available(this)) "Your laptop is running Atlas Voice, so replies here are spoken in it. When the laptop is off, your other voices speak."
                else "When your laptop runs Atlas Voice (set it up there in Me → Voice) and is on, replies here are spoken in it.", 13f, MUTED), 6)
        }
        // <<< atlas voice
        // which natural voice speaks, when there's more than one key for one
        val engs = Voice.engines(this)
        if (engs.size > 1) {
            vc.add(text("Voice Service", 16f, FG, MED), 12)
            vc.add(chipGroup(engs.map { it to Voice.engineName(it).replaceFirstChar { c -> c.uppercase() } }, { it == eng }) { Voice.setEngine(this, it); render(keepScroll = true) }, 8)
            vc.add(text("If it fails, the next one says the reply, so a reply is never lost.", 13f, MUTED), 6)
        }
        if (eng != null && eng != LocalVoice.ID) {
            // each voice in its own row: who it is, what it's like; tap to choose and hear it
            val list = when (eng) { LaptopVoice.ID -> Voice.laptopChoices; "gemini" -> Voice.geminiChoices; ElevenLabs.ID -> Voice.elevenChoices; else -> Voice.openAiChoices }
            val chosen = Voice.current(this, eng).id
            val rows = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
            list.forEachIndexed { i, c ->
                if (i > 0) rows.addView(hairline(), LinearLayout.LayoutParams(MATCH, dp(1)))
                val r = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL; setPadding(0, dp(11), 0, dp(11)); isClickable = true }
                val words = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
                words.addView(text(c.label, 16f, FG, if (c.id == chosen) SEMI else MED))
                words.addView(text(c.about, 13f, MUTED))
                r.addView(words, LinearLayout.LayoutParams(0, WRAP, 1f))
                r.addView(text(if (c.id == chosen) "Chosen · Hear It" else "Hear It", 12f, if (c.id == chosen) ACCENT else MUTED, SEMI).apply {
                    background = Finish(SURFACE, -1f, dark, density, glass = true); setPadding(dp(12), dp(5), dp(12), dp(6))
                })
                r.setOnClickListener { Voice.preview(this, eng, c.id) { if (tab == 2) render(keepScroll = true) }; render(keepScroll = true) }
                rows.addView(r)
            }
            vc.add(rows, 8)
        }
        // the "AI system" sound on every reply, and the ElevenLabs key for Atlas's designed voice
        vc.add(switchRow(null, "AI System Finish", Voice.finish(this)) { on -> Voice.setFinish(this, on) }, 12)
        vc.add(text("A light finish on every spoken reply: a little presence, a faint digital sheen and a small room, so Atlas sounds like a well-made assistant. Words stay clear first.", 13f, MUTED), 6)
        vc.add(switchRow(null, "Call Me “Sir”", Voice.sir(this)) { on -> Voice.setSir(this, on) }, 12)
        vc.add(text("Spoken replies now and then address you as “sir”, the way a butler would.", 13f, MUTED), 6)
        val elKeys = Providers.keys(this, ElevenLabs.ID)
        vc.add(text("ElevenLabs Key", 16f, FG, MED), 14)
        vc.add(text(if (elKeys.isEmpty()) "Optional. With an ElevenLabs key Atlas designs its own voice there (refined, calm, British) and speaks with it. Voice Design may need a paid ElevenLabs plan."
            else "${elKeys.size} key${if (elKeys.size == 1) "" else "s"} added." + (elKeys.firstOrNull { it.problem.isNotBlank() }?.let { " Last problem: ${it.problem}" } ?: ""), 13f, MUTED), 4)
        var elDraft = ""
        vc.add(field("Paste an ElevenLabs API key", "") { elDraft = it }.apply {
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD; setSingleLine(true)
        }, 8)
        val er = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        er.addView(primary("Add Key") {
            val k = elDraft.trim()
            if (k.length < 20) { showBanner("That doesn't look like a whole key.", MUTED); return@primary }
            Providers.addKey(this, ElevenLabs.ID, k); Voice.setEngine(this, ElevenLabs.ID)
            showBanner("ElevenLabs key added. Atlas designs its voice the first time it speaks.")
            render(keepScroll = true)
        }, LinearLayout.LayoutParams(0, WRAP, 1f))
        er.addView(secondary(if (elKeys.isEmpty()) "Get a Key" else "Remove Keys") {
            if (elKeys.isEmpty()) try { startActivity(Intent(Intent.ACTION_VIEW, Uri.parse("https://elevenlabs.io/app/settings/api-keys"))) } catch (_: Exception) { showBanner("Open elevenlabs.io in your browser.", MUTED) }
            else { elKeys.forEach { Providers.removeKey(this, ElevenLabs.ID, it.key) }; render(keepScroll = true) }
        }, LinearLayout.LayoutParams(0, WRAP, 1f).apply { leftMargin = dp(8) })
        vc.add(er, 8)
        // how fast Atlas talks, how it hears, and whether a spoken chat keeps going
        vc.add(hairline(), 10, MATCH, dp(1))
        vc.add(text("Speaking Speed", 16f, FG, MED), 12)
        vc.add(chipGroup(listOf("slow" to "Slow", "normal" to "Normal", "fast" to "Fast"), { it == Voice.speed(this) }) { Voice.setSpeed(this, it); render(keepScroll = true) }, 8)
        vc.add(switchRow(null, "Keep Listening", Hear.handsFree(this)) { on -> Hear.setHandsFree(this, on) }, 14)
        vc.add(text("After Atlas answers a spoken question it listens again, so you can just keep talking. Say “that's all”, stay quiet, or tap Cancel to stop.", 13f, MUTED), 6)
        vc.add(text("Hearing", 16f, FG, MED), 14)
        vc.add(chipGroup(listOf("auto" to "Sharpest", "phone" to "Phone Only"), { it == Hear.mode(this) }) { Hear.setMode(this, it); render(keepScroll = true) }, 8)
        vc.add(text("Now: ${Hear.describe(this)}.", 13f, MUTED), 6)
        // his laptop hears first (LaptopHear.kt)
        if (Sync.linked(this)) {
            vc.add(switchRow(null, "Hearing on My Laptop", LaptopHear.enabled(this)) { on -> LaptopHear.setEnabled(this, on); render(keepScroll = true) }, 10)
            vc.add(text(if (LaptopHear.available(this)) "Your laptop writes down what you say, on its own graphics card. The sound goes there encrypted. When the laptop isn't sure what it heard, or can't answer, a cloud service listens too."
                else "When your laptop's hearing is running, it writes down what you say before any cloud service is asked. When it isn't sure what it heard, a cloud service listens too.", 13f, MUTED), 6)
            vc.add(switchRow(null, "I Also Speak Yoruba, Hausa or Igbo", LaptopHear.alsoSpeaks(this)) { on -> LaptopHear.setAlsoSpeaks(this, on); render(keepScroll = true) }, 10)
            vc.add(text("The laptop doesn't know these languages. With this on and the language below on “Any”, a cloud service hears you instead, as long as you've added a key for one.", 13f, MUTED), 6)
        }
        if (HearKept.latest(this) != null) vc.add(text("Atlas kept something you said. Tap to try again or delete it.", 15f, BLUE, MED).apply { isClickable = true; setPadding(0, dp(8), 0, dp(8)); setOnClickListener { keptSheet() } }, 6)
        vc.add(text("Language You Speak", 16f, FG, MED), 14)
        vc.add(chipGroup(Hear.LANGUAGES, { it == (Hear.language(this) ?: "auto") }) { Hear.setLanguage(this, it); render(keepScroll = true) }, 8)
        vc.add(text("Telling Atlas the language makes it hear names and accents better. “Any” lets it work it out (Atlas then answers in the language you speak).", 13f, MUTED), 6)
        // hearing everyone well: time to finish, the words to expect, and a short reading to learn your voice
        vc.add(switchRow(null, "Give Me Time to Finish", Hear.patient(this)) { on -> Hear.setPatient(this, on) }, 14)
        vc.add(text("Atlas waits much longer through pauses before it takes it you've finished: for a stammer, a slow or careful way of speaking, or thinking mid-sentence. It also learns your usual pace by itself (now it waits ${"%.1f".format(Hear.endSilenceMs(this) / 1000f)} s).", 13f, MUTED), 6)
        val taught = Hear.taughtWords(this)
        vc.add(settingRow("Words Atlas Should Know", if (taught.isEmpty()) "Names, places, words you use" else taught.take(4).joinToString(", ") + if (taught.size > 4) " and ${taught.size - 4} more" else "") {
            var v = taught.joinToString("\n")
            sheet(null, "Words Atlas Should Know", "One per line: people's names, places, brands, words from your work. The speech model is told to expect them, so they're written down right.",
                content = field("e.g. Chidinma", v, multi = true) { v = it }, primaryLabel = "Save", onPrimary = {
                    Hear.setTaughtWords(this, v.split("\n")); render(keepScroll = true)
                }, secondaryLabel = "Cancel")
        }, 10)
        vc.add(secondary("Teach Atlas Your Voice") { teachVoice() }, 10)
        vc.add(text("Read ${Speech.teachPhrases(st.name, taught).size} short phrases aloud (about a minute). Atlas learns your pace and how loud you speak, and the names it mishears become words it expects. It all stays on this phone.", 13f, MUTED), 6)
        body.add(vc, 8)

        // >>> email (EmailUi.kt)
        body.add(eyebrow("Email"), 16)
        body.add(emailCard(), 8)
        // <<< email

        // >>> connections: MCP servers and web APIs (ConnectionsUi.kt)
        body.add(eyebrow("Connections"), 16)
        body.add(connectionsCard(), 8)
        // <<< connections

        // >>> trading: accounts, PAPER / LIVE, limits, the stop switch (TradingUi.kt)
        body.add(eyebrow("Trading"), 16)
        body.add(tradingCard(), 8)
        // <<< trading

        // sign-ins Atlas Bot may use (VaultUi.kt)
        body.add(eyebrow("Vault"), 16)
        body.add(vaultCard(), 8)

        // what bots may do without asking (BotExtrasActivity)
        body.add(eyebrow("Atlas Bot"), 16)
        val bp = card()
        bp.addView(settingRow("Bot Permissions", "Ask, always or never, per kind of action") { startActivity(BotExtrasActivity.intent(this, "permissions")) })
        // >>> background first: what lets Atlas work while you use your phone (PermissionCenter.kt)
        val permsOff = PermissionCenter.ALL.count { !PermissionCenter.granted(this, it.id) }
        bp.addView(settingRow("Permissions", if (permsOff == 0) "All on: Atlas can work in the background" else "$permsOff off · what lets Atlas work in the background") { startActivity(Intent(this, PermissionsActivity::class.java)) })
        // <<< background first
        body.add(bp, 8)

        // Phone and PC: one Atlas
        body.add(eyebrow("Your Devices"), 16)
        val dv = card()
        val code = Sync.code(this)
        if (code == null) {
            dv.addView(text("Not linked", 18f, FG, HEAD))
            dv.add(text("Link Atlas on your PC and they share everything: reminders, memories, the Log and your conversation. It's encrypted with a private code before it leaves either device.", 14f, MUTED), 6)
            // the saved link code is there but couldn't be unlocked (Secrets.kt): it's kept until a code is entered again
            if (Secrets.codeUnreadable(this)) dv.add(text("Atlas couldn't unlock the saved link code. Enter it again with I Have a Code (Atlas on your other device shows it under Me → Your Devices).", 13f, WARM), 6)
            dv.add(RealHand.guard(primary("Link a New Device") {}) {
                val c = Sync.newCode(); Sync.link(this, c)
                showBanner("Linked. Enter this code on your PC.", DONE); render(keepScroll = true)
            }, 14)
            dv.add(secondary("I Have a Code") {
                var typed = ""
                val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
                col.addView(field("ATLS-XXXX-XXXX-XXXX-XXXX-XXXX", "") { typed = it })
                sheet(null, "Enter Your Link Code", "From Atlas on your other device: Me → Your Devices.", content = col, wider = true, primaryLabel = "Link", onPrimary = {
                    if (Sync.link(this, typed)) { showBanner("Linked. Syncing…", DONE); render(keepScroll = true) }
                    else { keepSheet = true; showBanner("That code doesn't look right. Check it and try again.", MISS) }
                }, secondaryLabel = "Cancel")
            }, 8)
        } else {
            dv.addView(text("Linked", 18f, FG, HEAD))
            Secrets.codeNotice(this)?.let { dv.add(text(it, 13f, WARM), 4) }   // kept in plain text: the Keystore refused (Secrets.kt)
            // how syncing stands, in plain words: when it last worked, what's waiting, the other device, any problem and its fix
            val ss = Sync.status(this)
            val p = ss.problem
            val head = when {
                p != null && p.kind != "offline" -> p.text
                p != null -> p.text
                ss.running -> "Syncing…"
                ss.lastAt > 0 -> "Synced " + whenSaid(ss.lastAt) + if (ss.pending > 0) " · ${ss.pending} change${if (ss.pending == 1) "" else "s"} waiting to go up" else ""
                else -> Sync.lastResult ?: "Syncing…"
            }
            dv.add(text(head, 14f, if (p != null && p.kind != "offline") WARM else MUTED), 4)
            if (p?.fix != null) dv.add(text(p.fix, 13f, MUTED), 4)
            val cloudNow = System.currentTimeMillis() + Sync.cloudSkew
            if (ss.others.isEmpty()) dv.add(text("Your other device hasn't synced yet. Enter the code below in Atlas there.", 13f, MUTED), 6)
            ss.others.forEach { o ->
                val who = when (o.platform) { "windows" -> "Your PC"; "android" -> "Your phone"; else -> "Your other device" }
                val ago = cloudNow - o.seenMs
                val seen = when { o.seenMs <= 0 -> "not seen yet"; ago < 11 * 60_000 -> "active now"; else -> "last seen " + whenSaid(System.currentTimeMillis() - ago) }
                dv.add(text("$who · $seen" + (if (o.app.isNotBlank()) " · Atlas ${o.app}" else ""), 13f, MUTED), 6)
                if (o.outdated) dv.add(text("Update Atlas there so everything syncs both ways.", 13f, WARM), 2)
            }
            if (ss.tooBig > 0) dv.add(text("${ss.tooBig} item${if (ss.tooBig == 1) " is" else "s are"} too big to sync and stay${if (ss.tooBig == 1) "s" else ""} on this phone only.", 13f, MUTED), 4)
            if (ss.waitingKinds > 0) dv.add(text("${ss.waitingKinds} item${if (ss.waitingKinds == 1) "" else "s"} from your other device need${if (ss.waitingKinds == 1) "s" else ""} a newer Atlas here. Update Atlas to bring ${if (ss.waitingKinds == 1) "it" else "them"} in.", 13f, WARM), 4)
            dv.add(text("Your link code (keep it private; type it into Atlas on your PC):", 13f, MUTED), 12)
            dv.add(text(code, 17f, FG, MONO).apply {
                background = rounded(if (dark) SURFACE2 else Color.parseColor(LIGHT_FIELD), 14, LINE); setPadding(dp(14), dp(12), dp(14), dp(12)); gravity = Gravity.CENTER
                setTextIsSelectable(true)
            }, 6)
            dv.add(switchRow(null, "Share My AI Keys", KeyShare.on(this), wider = true) { on -> KeyShare.set(applicationContext, on) }, 12)
            dv.add(text("Your AI keys go to your PC too, inside the encrypted sync (scrambled with your link code; the cloud can't read them). Turn it on on both devices.", 13f, MUTED), 4)
            val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
            row.addView(secondary("Copy Code") { getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("Atlas link code", code)); showBanner("Copied") }, LinearLayout.LayoutParams(0, WRAP, 1f))
            row.addView(secondary("Sync Now") { scope.launch(Dispatchers.IO) { Sync.runOnce(applicationContext) } ; showBanner("Syncing…") }, LinearLayout.LayoutParams(0, WRAP, 1f).apply { leftMargin = dp(8) })
            dv.add(row, 12)
            dv.add(secondary("Unlink This Phone") {
                sheet(null, "Unlink This Phone?", "It stops syncing. Everything stays on this phone; the PC keeps its copy. Something you delete while unlinked comes back if you link again.", primaryLabel = "Unlink", primaryColor = MISS, onPrimary = {
                    Sync.unlink(this); render(keepScroll = true)
                }, secondaryLabel = "Cancel")
            }, 8)
        }
        body.add(dv, 8)
        if (code != null) body.add(linkCard(), 8)   // >>> device link (LinkUi.kt): control the laptop, be controlled

        // Atlas on screen
        body.add(eyebrow("Atlas On Screen"), 16)
        val av = card()
        if (!AvatarService.canShow(this)) {
            av.addView(text("Atlas can float over your other apps. Tap it, or say “Hey Atlas”, and it grows and listens. Android needs your permission first.", 15f, MUTED))
            av.add(primary("Allow Display Over Apps") {
                startActivity(Intent(Settings.ACTION_MANAGE_OVERLAY_PERMISSION, Uri.parse("package:$packageName")))
            }, 14)
        } else {
            av.addView(switchRow(null, "Atlas On Screen", st.avatarOn) { on ->
                if (!change { it.settings.avatarOn = on }) { render(keepScroll = true); return@switchRow }
                if (on || st.wakeWord) AvatarService.refresh(this) else AvatarService.stop(this)
            })
            av.add(text("Drag it anywhere. Tap it to talk; tap again to stop.", 13f, MUTED), 8)
        }
        body.add(av, 8)

        // You
        body.add(eyebrow("You"), 16)
        val you = card()
        you.add(settingRow("Name", st.name.ifBlank { "Not set" }) {
            var v = st.name
            sheet(null, "Your Name", "Atlas greets you by it.", content = field("Name", v) { v = it }, primaryLabel = "Save", onPrimary = {
                change { it.settings.name = v.trim().take(40) }; ModelManager.markStale(); render(keepScroll = true)
            }, secondaryLabel = "Cancel")
        })
        you.add(switchRow(null, "Reduce Motion", Prefs.reduceMotion(this)) { on ->
            Store.setFlag(this, "reduceMotion", on); Mind.hold(on); render(keepScroll = true)
        }, 8)
        body.add(you, 8)

        // >>> themes: Look — the colour theme, per device (Atlas can switch it too: "switch to the gold theme")
        body.add(eyebrow("Appearance"), 16)
        val look = card()
        // Light / Dark: the glass switch lives here now (and holding the Mind at the top of Chat swaps it too)
        val ld = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL; gravity = Gravity.CENTER_VERTICAL }
        val ldText = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
        ldText.addView(text(Themes.current.name, 20f, FG, HEAD))
        ldText.addView(text(L.t(if (dark) "Dark look" else "Light look"), 14f, MUTED), LinearLayout.LayoutParams(WRAP, WRAP).apply { topMargin = dp(2) })
        ld.addView(ldText, LinearLayout.LayoutParams(0, WRAP, 1f))
        ld.addView(ThemeSwitch(this, dark, MED).apply { onChange = { d -> swapTheme(d, this) }; k = 0.82f })
        look.addView(ld, LinearLayout.LayoutParams(MATCH, WRAP))
        look.add(text(L.t("Colours for this device. Tip: hold the Atlas Mind at the top of Chat to swap light and dark."), 14f, MUTED), 10)
        look.add(themeSwatches(), 14)
        body.add(look, 8)
        // <<< themes

        // Reliability
        body.add(eyebrow("Make Atlas Reliable"), 16)
        val rel = card()
        val pm = getSystemService(PowerManager::class.java)
        val am = getSystemService(android.app.AlarmManager::class.java)
        val notifOk = checkSelfPermission(Manifest.permission.POST_NOTIFICATIONS) == PackageManager.PERMISSION_GRANTED
        rel.add(settingRow("Notifications", if (notifOk) "Allowed" else "Blocked") { askedAt = android.os.SystemClock.elapsedRealtime(); requestPermissions(arrayOf(Manifest.permission.POST_NOTIFICATIONS), REQ_NOTIF_ROW) })
        rel.add(settingRow("Microphone", if (micOk) "Allowed" else "Not allowed") { askedAt = android.os.SystemClock.elapsedRealtime(); requestPermissions(arrayOf(Manifest.permission.RECORD_AUDIO), REQ_MIC_ROW) }, 8)
        rel.add(settingRow("Exact Alarms", if (am.canScheduleExactAlarms()) "Allowed" else "Not allowed") {
            startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:$packageName")))
        }, 8)
        rel.add(settingRow("Battery", if (pm.isIgnoringBatteryOptimizations(packageName)) "Unrestricted" else "Optimised") {
            try { startActivity(Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.parse("package:$packageName"))) }
            catch (e: Exception) { startActivity(Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS)) }
        }, 8)
        rel.add(settingRow("App Info", "Open") { startActivity(Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.parse("package:$packageName"))) }, 8)
        rel.add(text("On OPPO phones, also allow background activity and auto-launch in App Info → Battery, or Android may stop Atlas in the background.", 13f, MUTED), 10)
        rel.add(secondary("Test an Alarm in 1 Minute") {
            val now = System.currentTimeMillis()
            if (!change { Engine.create(it, "Atlas test alarm", now, now + 60_000, 5) }) return@secondary
            scope.launch(Dispatchers.IO) { Reminders.tickAndSchedule(applicationContext) }
            showBanner("Lock the phone. It should ring in a minute.")
        }, 14)
        body.add(rel, 8)

        // Diagnostics: how Atlas's parts last stopped, to report a crash exactly
        body.add(eyebrow("Diagnostics"), 16)
        val dg = card()
        val report = Diagnostics.report(this)
        val extra = listOfNotNull(Store.getString(this, "hotwordCrash")?.takeIf { it.isNotBlank() }?.let { "Hey Atlas switched off after: $it" }, ModelLink.died)
        dg.addView(text((extra + report).joinToString("\n"), 12f, MUTED, keepEmoji = true).apply { setTextIsSelectable(true) })
        dg.add(secondary("Copy Report") {
            getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("Atlas diagnostics",
                "Atlas ${packageManager.getPackageInfo(packageName, 0).versionName} · ${Build.MANUFACTURER} ${Build.MODEL} · Android ${Build.VERSION.RELEASE}\n" + (extra + report).joinToString("\n")))
            showBanner("Report copied. Paste it to whoever is fixing Atlas.")
        }, 10)
        body.add(dg, 8)

        // Backup
        body.add(eyebrow("Backup"), 16)
        val bk = card()
        // linked, the Log is on the PC too (Your Devices says they share it): don't say it lives only here
        bk.addView(text((if (Sync.linked(this)) "Your Log is on this phone and, through the encrypted sync, on your PC." else "Your Log lives only on this phone.") +
            " The backup doesn't include your keys.", 15f, MUTED))
        (Store.notice(this) ?: Store.damage(this))?.let { bk.add(text(it, 15f, WARM), 10) }
        val bkr = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        bkr.addView(secondary("Copy Backup") {
            val all = try { Store.exportJson(this) } catch (e: Exception) { showBanner(Store.words(e), MISS); return@secondary }
            getSystemService(ClipboardManager::class.java).setPrimaryClip(ClipData.newPlainText("Atlas backup", all))
            showBanner("Backup copied")
        }, LinearLayout.LayoutParams(0, WRAP, 1f))
        bkr.addView(secondary("Restore") {
            startActivityForResult(Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*"), REQ_IMPORT)
        }, LinearLayout.LayoutParams(0, WRAP, 1f).apply { leftMargin = dp(8) })
        bk.add(bkr, 14)
        // what the database held before a newer file or a restore replaced it (R19-S3): only while there is such a copy
        if (Store.canPutBack(this)) bk.add(secondary("Put Back What Was Kept") { scope.launch { try { askPutBack() } catch (e: Exception) { showBanner(Store.words(e).take(160), MISS) } } }, 8)
        body.add(bk, 8)

        // About: the parts that run in the Rust core, and the way back to the old code (RustParts)
        body.add(eyebrow("About"), 16)
        val ab = card()
        ab.addView(text(RustParts.lines(this).joinToString("\n"), 13f, MUTED))
        ab.add(switchRow(null, "Use the New Engine", RustParts.wanted(this)) { on -> engineNote = RustParts.setWanted(this, on); render(keepScroll = true) }, 14)
        ab.add(text(engineNote ?: if (RustParts.restartNeeded(this)) "This changes the next time Atlas starts: force stop it in App Info, then open it."
            else "If something about your data or syncing seems wrong, switch this off to go back to the old code. Your data stays the same.", 13f, MUTED), 6)
        if (RustParts.wanted(this)) {
            ab.add(switchRow(null, "New Engine for Thinking", RustParts.brainWanted(this)) { on -> RustParts.setBrainWanted(this, on); render(keepScroll = true) }, 14)
            ab.add(text("Still being tried. Atlas talks to your AI services through the new engine, and the old code steps in when it can't connect. Changes the next time Atlas starts.", 13f, MUTED), 6)
        }
        body.add(ab, 8)
        body.add(text("Atlas ${packageManager.getPackageInfo(packageName, 0).versionName}", 13f, MUTED).apply { gravity = Gravity.CENTER }, 16)
        eraseCard()   // >>> erase atlas: the very last thing in Me (EraseActivity.kt) <<<
    }

    /** Why "Use the New Engine" couldn't be switched off, shown under it (RustParts.setWanted). */
    private var engineNote: String? = null

    /** Switch "Hey Atlas" on: fetch its model first if this phone doesn't have it yet. */
    private fun enableWake() {
        Store.putString(this, "hotwordCrash", "")
        if (HotwordFiles.ready(this)) {
            change { it.settings.wakeWord = true }; AvatarService.refresh(this)
            body.postDelayed({ if (tab == 2) render(keepScroll = true) }, 1500)
            return
        }
        if (HotwordFiles.downloadState != null) return
        var shown = -1
        scope.launch {
            render(keepScroll = true)
            val err = withContext(Dispatchers.IO) {
                try {
                    HotwordFiles.download(applicationContext) { pct -> if (pct / 5 != shown / 5) { shown = pct; runOnUiThread { if (tab == 2) render(keepScroll = true) } } }
                    null
                } catch (e: Exception) { e.message ?: e.javaClass.simpleName }
            }
            if (err != null) showBanner("Couldn't get the Hey Atlas model: $err", MISS)
            else if (change { it.settings.wakeWord = true }) { AvatarService.refresh(this@MainActivity); showBanner("Hey Atlas is ready", DONE) }
            if (tab == 2) render(keepScroll = true)
            body.postDelayed({ if (tab == 2) render(keepScroll = true) }, 1500)
        }
    }

    /** One tiny request, to say whether the key and model work. */
    /** Tries a key ([key], or the service's current one) with a tiny question; a key that fails is marked so in the list. */
    private fun testKey(key: String? = null, serviceId: String? = null) {
        val p = Providers.byId(serviceId) ?: Providers.active(this) ?: return
        scope.launch {
            val msg = withContext(Dispatchers.IO) {
                val sess = try { Providers.session(applicationContext, p, emptyList(), "Are you there? Answer in three words.") } catch (e: Gemini.Failure) { return@withContext e.message ?: "${p.name} failed." }
                if (key != null) sess.key = key
                try {
                    val t = sess.call("You are Atlas, a friendly assistant. Reply briefly.")
                    Providers.worked(applicationContext, p.id, sess.key)
                    "${p.name} works: “${t.text.ifBlank { "(used a tool)" }.take(40)}”"
                } catch (e: Gemini.Failure) {
                    if (Providers.keyExhausted(e)) Providers.rest(applicationContext, p.id, sess.key, e.code, e.message ?: "")
                    e.message ?: "${p.name} failed."
                }
                catch (e: Exception) { "${p.name} failed: ${e.message}" }
            }
            showBanner(msg, if (msg.contains(" works: ")) DONE else MISS)
            if (tab == 2) render(keepScroll = true)
        }
    }

    /** Asks before a restore, always, and says what it will and won't bring back. Only his tap on the sheet restores. */
    private suspend fun askRestore(text: String) {
        val q = withContext(Dispatchers.IO) { Store.askRestore(applicationContext, text) }
        sheet(null, q.title, q.words, primaryLabel = q.button, primaryColor = MISS, secondaryLabel = "Not Now", onPrimary = { scope.launch {
            try {
                val n = withContext(Dispatchers.IO) { Store.importJson(applicationContext, text, q.setAside).also { Reminders.tickAndSchedule(applicationContext) } }
                showBanner("Restored $n reminders", DONE)
            } catch (e: Exception) { showBanner("Restore failed: ${Store.words(e).take(160)}", MISS) }
            render(keepScroll = true)
        } })
    }

    /** Adds what a copy has and this phone doesn't. It can bring back something he deleted, so it asks first. */
    private suspend fun askPutBack() {
        val q = withContext(Dispatchers.IO) { Store.askPutBack(applicationContext) }
        sheet(null, q.title, q.words, primaryLabel = q.button, secondaryLabel = "Not Now", onPrimary = { scope.launch {
            try {
                val n = withContext(Dispatchers.IO) { Store.putBack(applicationContext).also { Reminders.tickAndSchedule(applicationContext) } }
                showBanner(if (n == 0) "Nothing was missing" else "Put back $n", DONE)
            } catch (e: Exception) { showBanner(Store.words(e).take(160), MISS) }
            render(keepScroll = true)
        } })
    }

    /** Changes what Atlas keeps (reminders, memories, settings). False when it couldn't be saved, and the user is told why. */
    private fun change(block: (AtlasState) -> Unit): Boolean =
        try { Store.edit(this, block); true } catch (e: Exception) { showBanner(Store.words(e), MISS); false }

    private fun saveSetting(set: (com.anjy.atlas.core.Settings) -> Unit) {
        change { set(it.settings) }
        scope.launch(Dispatchers.IO) { Reminders.tickAndSchedule(applicationContext) }
        render(keepScroll = true)
    }

    @Deprecated("Deprecated in Java")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        super.onActivityResult(requestCode, resultCode, data)
        // >>> attachments: a snap comes back with no data (the photo is already in the file we gave the camera)
        if (requestCode == REQ_SNAP) {
            val f = snapFile; snapFile = null
            if (resultCode == RESULT_OK && f != null && f.length() > 0) addMedia(listOf(Uri.fromFile(f))) { f.delete() } else f?.delete()
            return
        }
        // <<< attachments
        if (resultCode != RESULT_OK || data == null) return
        when (requestCode) {
            REQ_MEDIA -> {
                val clip = data.clipData
                if (clip != null) addMedia((0 until clip.itemCount).mapNotNull { clip.getItemAt(it).uri })
                else data.data?.let { addMedia(listOf(it)) }
            }
            REQ_MODEL -> {
                val uri = data.data ?: return
                scope.launch {
                    try {
                        val name = ModelManager.import(applicationContext, uri) { done, total ->
                            val txt = if (total > 0) "Copying ${done * 100 / total}% of ${total / 1_000_000} MB" else "Copying ${done / 1_000_000} MB"
                            runOnUiThread { modelProgressView?.text = txt }
                        }
                        modelProgressView?.text = "Copied $name. Loading…"
                        ModelManager.load(applicationContext)
                    } catch (e: kotlinx.coroutines.CancellationException) { throw e
                    } catch (e: Throwable) {
                        // stays on screen: the message says what the file really is
                        modelProgressView?.text = e.message ?: "Couldn't use that file."
                        showBanner("That file can't be used", MISS)
                        return@launch
                    }
                    render(keepScroll = true)
                }
            }
            REQ_IMPORT -> {
                val uri = data.data ?: return
                scope.launch {
                    try {
                        // a backup is small; a wrong pick (a video, say) must not be read whole into memory
                        val txt = withContext(Dispatchers.IO) {
                            contentResolver.openInputStream(uri)?.use { String(Attach.readCapped(it, 50L * 1024 * 1024) { "That file is too big to be an Atlas backup." }, Charsets.UTF_8) } ?: throw IllegalStateException("Couldn't open that file.")
                        }
                        askRestore(txt)
                    } catch (e: org.json.JSONException) {
                        // the parser's message quotes the whole file (a wrong pick: a PDF, a photo's text) — never shown raw
                        showBanner("Restore failed: that file isn't an Atlas backup.", MISS)
                    } catch (e: Exception) { showBanner("Restore failed: ${(e.message ?: "couldn't read that file.").take(120)}", MISS) }
                    render(keepScroll = true)
                }
            }
        }
    }
}
