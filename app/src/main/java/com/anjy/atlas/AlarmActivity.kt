package com.anjy.atlas

import android.app.Activity
import android.app.NotificationManager
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.media.AudioAttributes
import android.media.MediaPlayer
import android.media.RingtoneManager
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.os.VibrationEffect
import android.os.Vibrator
import android.view.Gravity
import android.view.View
import android.view.WindowInsets
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.TextView
import com.anjy.atlas.core.Engine
import kotlin.math.roundToInt

/**
 * The alarm: rings, and asks whether you'll do it. Opens over the lock screen.
 * Doing it now (opens a focus session), I'll do it, Snooze 10 min, or Not doing it; the answer goes in the Log.
 * It rings for two minutes at most. Opened from a lighter reminder's notification it's quiet ([EXTRA_QUIET]).
 */
class AlarmActivity : Activity() {
    companion object {
        const val EXTRA_IDS = "ids"
        const val EXTRA_QUIET = "quiet"
        /** The reminders' own words, sent when they couldn't be saved: they may not be found in what's saved. */
        const val EXTRA_TITLES = "titles"
        const val NOTIF_ID = 4242
        private const val RING_MS = 2 * 60 * 1000L
    }

    private var player: MediaPlayer? = null
    private var vibrator: Vibrator? = null
    private val handler = Handler(Looper.getMainLooper())
    private val queue = ArrayDeque<String>()
    private val titles = HashMap<String, String>()
    /** An answer is being saved. */
    private var busy = false
    private lateinit var mind: MindView
    private lateinit var titleView: TextView
    private lateinit var whenView: TextView
    private lateinit var moreView: TextView

    private fun dp(v: Int) = (v * resources.displayMetrics.density).roundToInt()
    private fun font(id: Int, fb: Typeface) = try { resources.getFont(id) } catch (_: Throwable) { fb }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setShowWhenLocked(true); setTurnScreenOn(true)
        queue.addAll(intent?.getStringArrayExtra(EXTRA_IDS)?.toList() ?: emptyList()); noteTitles(intent)

        val body = font(R.font.onest_regular, Typeface.DEFAULT)
        val med = font(R.font.onest_medium, Typeface.DEFAULT)
        val semi = font(R.font.onest_semibold, Typeface.DEFAULT_BOLD)
        val d = resources.displayMetrics.density
        val col = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL; gravity = Gravity.CENTER_HORIZONTAL; setPadding(dp(22), dp(32), dp(22), dp(26)) }
        col.addView(View(this), LinearLayout.LayoutParams(1, 0, 1f))
        mind = MindView(this)
        col.addView(mind, (resources.configuration.screenHeightDp * 0.3f).toInt().coerceIn(120, 240).let { LinearLayout.LayoutParams(dp(it), dp(it)) })

        // the question, on a pane of glass
        val pane = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL; gravity = Gravity.CENTER_HORIZONTAL
            setPadding(dp(22), dp(20), dp(22), dp(22))
            background = Finish(Palette.NIGHT.surface2, dp(28).toFloat(), true, d, glass = true)
        }
        whenView = TextView(this).apply { setTextColor(Palette.NIGHT.muted); textSize = 15f; typeface = med; gravity = Gravity.CENTER }
        pane.addView(whenView, LinearLayout.LayoutParams(-1, -2))
        titleView = TextView(this).apply { setTextColor(Palette.NIGHT.fg); textSize = 28f; typeface = semi; gravity = Gravity.CENTER; setLineSpacing(0f, 0.88f) }
        pane.addView(titleView, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) })
        pane.addView(TextView(this).apply { text = "Will you do it?"; setTextColor(Palette.NIGHT.muted); textSize = Type.READ; typeface = body; gravity = Gravity.CENTER },
            LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })
        moreView = TextView(this).apply { setTextColor(Palette.NIGHT.faint); textSize = 13f; typeface = body; gravity = Gravity.CENTER }
        pane.addView(moreView, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(4) })
        col.addView(pane, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(18) })
        col.addView(View(this), LinearLayout.LayoutParams(1, 0, 1f))

        fun button(label: String, primary: Boolean, onTap: () -> Unit) = TextView(this).apply {
            text = label; textSize = if (primary) 17f else 15f; typeface = if (primary) semi else med; gravity = Gravity.CENTER
            setTextColor(if (primary) Palette.NIGHT.mainInk else Palette.NIGHT.fg)
            setPadding(dp(14), dp(if (primary) 17 else 14), dp(14), dp(if (primary) 18 else 15))
            background = if (primary) Finish(Palette.NIGHT.main, -1f, true, d) else Finish(Palette.NIGHT.surface2, -1f, true, d, glass = true)
            if (primary) { elevation = dp(10).toFloat(); outlineSpotShadowColor = Palette.NIGHT.accent; outlineAmbientShadowColor = Palette.NIGHT.accent }
            isClickable = true; setOnClickListener { onTap() }; pressFx()
        }
        col.addView(button("Doing It Now", true) { answer("now") }, LinearLayout.LayoutParams(-1, -2))
        val row = LinearLayout(this).apply { orientation = LinearLayout.HORIZONTAL }
        row.addView(button("I'll Do It", false) { answer("done") }, LinearLayout.LayoutParams(0, -2, 1f))
        row.addView(button("Snooze 10m", false) { answer("snooze") }, LinearLayout.LayoutParams(0, -2, 1f).apply { leftMargin = dp(8) })
        row.addView(button("Not Doing It", false) { answer("skip") }, LinearLayout.LayoutParams(0, -2, 1f).apply { leftMargin = dp(8) })
        col.addView(row, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(10) })

        col.clipToPadding = false   // (the big button's glow was cut off square)
        val root = FrameLayout(this)
        root.addView(col, FrameLayout.LayoutParams(-1, -1))
        Backdrop.night(this, root)
        setContentView(root)
        window.setDecorFitsSystemWindows(false)
        root.setOnApplyWindowInsetsListener { v, ins ->
            val b = ins.getInsets(WindowInsets.Type.systemBars()); v.setPadding(b.left, b.top, b.right, b.bottom); WindowInsets.CONSUMED
        }
        quiet = intent?.getBooleanExtra(EXTRA_QUIET, false) == true
        if (!showNext()) { finish(); return }
        if (!quiet) startRinging()
    }

    private var quiet = false

    override fun onNewIntent(intent: android.content.Intent) {
        super.onNewIntent(intent)
        noteTitles(intent)
        intent.getStringArrayExtra(EXTRA_IDS)?.forEach { if (it !in queue) queue.addLast(it) }
        if (titleView.text.isNullOrEmpty()) showNext()
        if (!intent.getBooleanExtra(EXTRA_QUIET, false)) startRinging()
    }

    private fun noteTitles(intent: android.content.Intent?) {
        val ids = intent?.getStringArrayExtra(EXTRA_IDS) ?: return
        intent.getStringArrayExtra(EXTRA_TITLES)?.forEachIndexed { i, t -> ids.getOrNull(i)?.let { titles[it] = t } }
    }

    /** Shows the next reminder still waiting; false when there's none. */
    private fun showNext(): Boolean {
        while (queue.isNotEmpty()) {
            val id = queue.first()
            val t = Store.read(this) { s -> s.tasks.firstOrNull { it.id == id }?.let { Triple(it.title, it.startAt, it.status) } } ?: titles[id]?.let { Triple(it, null, "planned") }
            if (t == null || t.third != "planned") { queue.removeFirst(); continue }
            titleView.text = Plain.memory(t.first)
            whenView.text = t.second?.let { "${Brain.dayLabel(it).replaceFirstChar { c -> c.uppercase() }} · ${Reminders.fmt(it)}" } ?: ""
            moreView.text = if (queue.size > 1) "${queue.size - 1} more after this" else ""
            moreView.visibility = if (queue.size > 1) View.VISIBLE else View.GONE
            return true
        }
        return false
    }

    private fun answer(kind: String) {
        if (busy) return
        val id = queue.firstOrNull() ?: return finish()
        if (kind == "now") {
            // a focus session for it; it's marked done when the session ends
            stopRinging()
            queue.removeFirst()
            Focus.start(this, titleView.text.toString(), null, id)
            if (!showNext()) finish()
            return
        }
        busy = true
        val action = when (kind) { "done" -> Reminders.ACTION_DONE; "snooze" -> Reminders.ACTION_SNOOZE; else -> Reminders.ACTION_SKIP }
        Thread {
            val why = Reminders.answer(applicationContext, id, action, System.currentTimeMillis(), "Said not doing it")
            Reminders.tickAndSchedule(applicationContext)
            runOnUiThread {
                busy = false
                // not saved: he's told, and the question stays so he can answer again (Back closes it)
                if (why != null) { stopRinging(); android.widget.Toast.makeText(applicationContext, "That wasn't saved. $why", android.widget.Toast.LENGTH_LONG).show(); return@runOnUiThread }
                queue.remove(id)
                if (kind == "done") AvatarService.celebrate(this)
                if (!isDestroyed && !showNext()) { stopRinging(); finish() }
            }
        }.start()
    }

    private fun startRinging() {
        if (player != null) return
        try {
            val uri = RingtoneManager.getDefaultUri(RingtoneManager.TYPE_ALARM) ?: RingtoneManager.getDefaultUri(RingtoneManager.TYPE_RINGTONE)
            player = MediaPlayer().apply {
                setAudioAttributes(AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_ALARM).setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION).build())
                setDataSource(this@AlarmActivity, uri); isLooping = true; prepare(); start()
            }
        } catch (e: Exception) { android.util.Log.w("AtlasAlarms", "no alarm sound", e) }
        try {
            mind.state = MindState.SPEAKING   // it calls while it rings, then rests
            vibrator = getSystemService(Vibrator::class.java)
            vibrator?.vibrate(VibrationEffect.createWaveform(longArrayOf(0, 700, 500), 0),
                AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_ALARM).build())
        } catch (_: Exception) {}
        handler.postDelayed({ stopRinging() }, RING_MS)
        getSystemService(NotificationManager::class.java).cancel(NOTIF_ID)
        if (!Store.read(this) { it.settings.sound }) try { player?.setVolume(0f, 0f) } catch (_: Exception) {}
    }

    private fun stopRinging() {
        handler.removeCallbacksAndMessages(null)
        try { player?.stop() } catch (_: Exception) {}
        try { player?.release() } catch (_: Exception) {}
        player = null
        if (::mind.isInitialized) mind.state = MindState.IDLE
        try { vibrator?.cancel() } catch (_: Exception) {}
    }

    override fun onDestroy() { stopRinging(); super.onDestroy() }
}
