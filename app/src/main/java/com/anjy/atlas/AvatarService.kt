package com.anjy.atlas

import android.Manifest
import android.animation.ValueAnimator
import android.app.Notification
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.content.pm.ServiceInfo
import android.content.res.Configuration
import android.graphics.Color
import android.widget.LinearLayout
import android.graphics.PixelFormat
import android.graphics.drawable.GradientDrawable
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.provider.Settings
import android.util.Log
import android.view.Gravity
import android.view.MotionEvent
import android.view.View
import android.view.ViewConfiguration
import android.view.WindowManager
import android.view.animation.DecelerateInterpolator
import android.widget.FrameLayout
import android.widget.TextView
import kotlin.math.abs
import kotlin.math.roundToInt

/**
 * Atlas on screen, over your other apps: the Atlas Mind, small. Say "Hey Atlas" (or tap it) and it grows, listens, answers out loud
 * and keeps listening for a follow-up; when the conversation goes quiet it shrinks back. While Atlas works in another
 * app, a pill says what it's doing (tap it to stop). Switched on and off in Atlas → Me.
 */
class AvatarService : Service() {
    private var wm: WindowManager? = null
    private var mindFrame: FrameLayout? = null
    private var mind: MindView? = null
    private var mindParams: WindowManager.LayoutParams? = null
    private var caption: LinearLayout? = null
    private var pill: TextView? = null
    private var micGranted = false
    private val handler = Handler(Looper.getMainLooper())
    private val onChat: () -> Unit = { updatePill(); conversationMoved() }
    /** What a message asks is in front of him, in the panel or whole in the caption beside the Mind (which cuts a long one off). */
    private val shows: (Conversation.Msg) -> Boolean = { m -> panel?.holds(m.text, m.asksFrom) ?: (caption?.isShown == true && captionBody?.let { Plain.saysAll(m.text) && it.text.toString() == Plain.spoken(m.text) && OnScreen.uncut(it) } == true) }

    // the spoken conversation in place
    private var talking = false
    private var voice: Hearing? = null
    private var turns = 0
    private var grow: ValueAnimator? = null
    /** Where the small Mind sat before growing, so it returns to the same spot. */
    private var restAt: Pair<Int, Int>? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onCreate() {
        super.onCreate()
        instance = this
        Reminders.channels(this)
        if (!goForeground()) {
            // Restarted by Android after it stopped Atlas (START_STICKY), with nothing of Atlas on screen. From the
            // background, Android 15 lets an app with "Display over other apps" become a foreground service only while
            // one of its overlay windows is visible: the Mind comes back first, then Atlas goes foreground.
            if (!(settingsOn().first && Settings.canDrawOverlays(this))) { instance = null; stopSelf(); return }
            pendingForeground = true
        }
        running = true
        wm = getSystemService(WindowManager::class.java)
        Conversation.load(applicationContext)
        Conversation.listen(onChat); Conversation.showsOn(shows)
        apply(fromUser = false)
        if (pendingForeground) handler.postDelayed(foregroundRetry, 500)
        handler.postDelayed(syncTick, 60_000)
    }

    /** Not a foreground service yet: waiting for the Mind to be on screen (see [onCreate]). */
    private var pendingForeground = false
    private var foregroundTries = 0

    private fun goForeground(): Boolean = try {
        startForeground(Notices.One.AVATAR.id, notification(), ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE); true
    } catch (e: Exception) { Log.w(TAG, "Could not start foreground", e); false }

    /** Tries again once a second while the Mind comes on screen (the screen may be off for a while); gives up after a minute. */
    private val foregroundRetry: Runnable = object : Runnable {
        override fun run() {
            if (!pendingForeground) return
            if (goForeground()) { pendingForeground = false; apply(fromUser = false); return }
            if (++foregroundTries < 60) handler.postDelayed(this, 1000)
            else { Log.w(TAG, "Android didn't let Atlas on screen come back; it shows again when Atlas is opened"); stopSelf() }
        }
    }

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        if (pendingForeground && goForeground()) pendingForeground = false
        when (intent?.action) {
            ACTION_CELEBRATE -> celebrate()
            ACTION_MIC -> apply(fromUser = true)
            ACTION_STOP_TASK -> Conversation.stop()
            ACTION_WAKE -> { fromWakeWord = intent?.getBooleanExtra(EXTRA_FROM_WAKE_WORD, false) == true; wake() }
            else -> apply(fromUser = false)
        }
        return START_STICKY
    }

    private fun settingsOn(): Pair<Boolean, Boolean> = try {
        Store.read(applicationContext) { Pair(it.settings.avatarOn, it.settings.wakeWord) }
    } catch (e: Exception) { Pair(true, false) }

    /**
     * Bring everything in line with the settings. [fromUser]: Atlas is on screen or a notification was tapped, the only
     * moments Android lets an app begin using the microphone in the background.
     */
    private fun apply(fromUser: Boolean) {
        var (avatarOn, wakeOn) = settingsOn()
        HotwordService.offReason(this)?.let { why ->
            // the listener crashed twice and switched itself off: record it in the settings and say so in Me
            Log.e(TAG, "Hey Atlas switched itself off: $why")
            try { Store.edit(applicationContext) { it.settings.wakeWord = false } } catch (_: Exception) {}
            Store.putString(this, "hotwordCrash", why)
            HotwordService.clearOff(this)
            wakeOn = false
        }
        if (!avatarOn && !wakeOn && panel == null) { HotwordService.stop(this); stopSelf(); return }
        if (avatarOn && Settings.canDrawOverlays(this)) addMind() else if (panel == null) removeMind()
        mindFrame?.visibility = if ((hidden && !talking) || panel != null) View.GONE else View.VISIBLE
        val micOk = checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED
        if (wakeOn && micOk && HotwordFiles.ready(this)) {
            // talking back after "Hey Atlas" uses the microphone from here too
            if (!micGranted && (fromUser || appInFront)) {
                try {
                    startForeground(Notices.One.AVATAR.id, notification(), ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE or ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE)
                    micGranted = true; pendingForeground = false
                } catch (e: Exception) { Log.w(TAG, "microphone not allowed yet", e) }
            }
            if (fromUser || appInFront) HotwordService.start(this)
        } else {
            HotwordService.stop(this)
            if (micGranted) {
                micGranted = false
                try { startForeground(Notices.One.AVATAR.id, notification(), ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE) } catch (_: Exception) {}
            }
        }
        refreshNotification()
        updatePill()
    }

    // ---------------------------------------------------------------- notification

    private fun notification(): Notification {
        val open = Notices.screen(this, Notices.Tap.AVATAR_OPEN, Intent(this, MainActivity::class.java))
        val (_, wakeOn) = settingsOn()
        val canWake = wakeOn && checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED && HotwordFiles.ready(this)
        val b = Notification.Builder(this, Reminders.CH_AVATAR)
            .setSmallIcon(R.drawable.ic_stat)
            .setContentTitle("Atlas is with you")
            .setContentText(if (canWake) "Say “Hey Atlas”, or tap Atlas on screen." else "Tap Atlas on screen to ask something.")
            .setContentIntent(open)
            .setOngoing(true)
        if (canWake) {
            // after a restart Android won't let Atlas start the microphone by itself: one tap here does it
            val mic = Notices.service(this, Notices.Tap.AVATAR_MIC, Intent(this, AvatarService::class.java).setAction(ACTION_MIC))
            b.addAction(Notification.Action.Builder(null as android.graphics.drawable.Icon?, "Start listening", mic).build())
        }
        return b.build()
    }

    private fun refreshNotification() {
        try { Notices.show(this, Notices.One.AVATAR, notification()) } catch (_: Exception) {}
    }

    // ---------------------------------------------------------------- the Mind

    private fun dp(v: Int) = (v * resources.displayMetrics.density).roundToInt()
    private val small get() = dp(84)
    private val big get() = dp(140)

    /**
     * Keeps the Mind where it can be seen and reached: at least half of it on screen across (it may tuck into a side),
     * all of it up and down. A drag past the edge, a spot saved with the phone turned the other way, or turning the
     * phone (a portrait spot is below the bottom of a landscape screen) could otherwise leave it off screen for good.
     */
    private fun keepOnScreen(p: WindowManager.LayoutParams) {
        val dm = resources.displayMetrics
        val half = p.width / 2
        p.x = p.x.coerceIn(-half, (dm.widthPixels - half).coerceAtLeast(-half))
        p.y = p.y.coerceIn(0, (dm.heightPixels - p.height).coerceAtLeast(0))
    }

    override fun onConfigurationChanged(newConfig: Configuration) {
        super.onConfigurationChanged(newConfig)
        val f = mindFrame ?: return; val p = mindParams ?: return
        restAt = null   // (a spot from before the turn may be off the new screen; it shrinks back where it is)
        keepOnScreen(p)
        try { wm?.updateViewLayout(f, p) } catch (_: Exception) {}
        placeCaption()
    }

    private fun addMind() {
        if (mindFrame != null) return
        val prefs = getSharedPreferences("avatar", MODE_PRIVATE)
        val size = small
        val params = WindowManager.LayoutParams(
            size, size, WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or WindowManager.LayoutParams.FLAG_LAYOUT_NO_LIMITS,
            PixelFormat.TRANSLUCENT
        ).apply {
            gravity = Gravity.TOP or Gravity.START
            x = prefs.getInt("x", resources.displayMetrics.widthPixels - size - dp(6))
            y = prefs.getInt("y", (resources.displayMetrics.heightPixels * 0.55f).toInt())
        }
        keepOnScreen(params)
        val frame = FrameLayout(this)
        val o = MindView(this).apply { contentDescription = "Atlas" }
        frame.addView(o, FrameLayout.LayoutParams(FrameLayout.LayoutParams.MATCH_PARENT, FrameLayout.LayoutParams.MATCH_PARENT))
        val slop = ViewConfiguration.get(this).scaledTouchSlop
        var downX = 0f; var downY = 0f; var startX = 0; var startY = 0; var dragging = false
        frame.setOnTouchListener { _, ev ->
            if (OwnScreen.shut() || OwnScreen.wasShut(ev.downTime)) return@setOnTouchListener true   // Atlas's own AI, not the user's finger
            when (ev.action) {
                MotionEvent.ACTION_DOWN -> { downX = ev.rawX; downY = ev.rawY; startX = params.x; startY = params.y; dragging = false; true }
                MotionEvent.ACTION_MOVE -> {
                    val dx = ev.rawX - downX; val dy = ev.rawY - downY
                    if (!dragging && (abs(dx) > slop || abs(dy) > slop)) dragging = true
                    if (dragging) {
                        params.x = (startX + dx).toInt(); params.y = (startY + dy).toInt(); restAt = null
                        try { wm?.updateViewLayout(frame, params) } catch (_: Exception) {}
                        placeCaption()
                    }
                    true
                }
                MotionEvent.ACTION_UP -> {
                    if (dragging) {
                        keepOnScreen(params)
                        try { wm?.updateViewLayout(frame, params) } catch (_: Exception) {}
                        placeCaption()
                        // remember where the small Mind sits
                        val off = (params.width - small) / 2
                        prefs.edit().putInt("x", params.x + off).putInt("y", params.y + off).apply()
                    } else if (talking) {
                        when {
                            Voice.busy -> { Conversation.hush(); listen() }          // cut in: Atlas stops (even before its voice has started) and listens
                            voice != null -> voice?.finish()                         // done talking: send it now
                            else -> endTalk()
                        }
                    } else wake()
                    true
                }
                else -> false
            }
        }
        try {
            wm?.addView(frame, params)
            mindFrame = frame; mindParams = params
            if (panel == null) mind = o else { floatingMind = o; frame.visibility = View.GONE }   // the panel's mind stands in while it's open
        } catch (e: Exception) { Log.e(TAG, "Could not show Atlas on screen", e) }
    }

    private fun removeMind() {
        endTalk()
        mindFrame?.let { try { wm?.removeView(it) } catch (_: Exception) {} }
        mindFrame = null; mind = null; mindParams = null
    }

    /** Grows to the listening size around its own centre (or back down). */
    private fun setGrown(on: Boolean) {
        val frame = mindFrame ?: return; val p = mindParams ?: return; val o = mind ?: return
        grow?.cancel()
        if (on) {
            if (p.width != big) restAt = p.x to p.y
            val d = (big - p.width) / 2
            p.width = big; p.height = big; p.x -= d; p.y -= d
            // grown, it stays fully on screen (it may sit at an edge when small)
            val dm = resources.displayMetrics
            p.x = p.x.coerceIn(0, (dm.widthPixels - big).coerceAtLeast(0))
            p.y = p.y.coerceIn(0, (dm.heightPixels - big).coerceAtLeast(0))
            try { wm?.updateViewLayout(frame, p) } catch (_: Exception) {}
            o.scaleX = small.toFloat() / big; o.scaleY = o.scaleX
            grow = ValueAnimator.ofFloat(o.scaleX, 1f).apply {
                duration = 380; interpolator = DecelerateInterpolator()
                addUpdateListener { a -> val v = a.animatedValue as Float; o.scaleX = v; o.scaleY = v }
                start()
            }
        } else {
            grow = ValueAnimator.ofFloat(o.scaleX, small.toFloat() / p.width).apply {
                duration = 320; interpolator = DecelerateInterpolator()
                addUpdateListener { a -> val v = a.animatedValue as Float; o.scaleX = v; o.scaleY = v }
                addListener(object : android.animation.AnimatorListenerAdapter() {
                    override fun onAnimationEnd(animation: android.animation.Animator) {
                        val pp = mindParams ?: return
                        if (talking || pp.width == small) return
                        val d = (pp.width - small) / 2
                        pp.width = small; pp.height = small
                        val back = restAt; restAt = null
                        if (back != null) { pp.x = back.first; pp.y = back.second } else { pp.x += d; pp.y += d }
                        keepOnScreen(pp)
                        o.scaleX = 1f; o.scaleY = 1f
                        try { wm?.updateViewLayout(mindFrame, pp) } catch (_: Exception) {}
                        mindFrame?.visibility = if (hidden) View.GONE else View.VISIBLE
                    }
                })
                start()
            }
        }
    }

    private fun celebrate() {
        val o = mind ?: return
        o.animate().scaleX(o.scaleX * 1.15f).scaleY(o.scaleY * 1.15f).setDuration(160).withEndAction {
            o.animate().scaleX(if (talking) 1f else 1f).scaleY(1f).setDuration(260).setInterpolator(android.view.animation.BounceInterpolator()).start()
        }.start()
    }

    // ---------------------------------------------------------------- talking in place

    // ---------------------------------------------------------------- the mini panel

    private var panel: MiniPanel? = null
    /** A note shown in the panel's status line until something new happens ("Still listening…", "I didn't catch that."). */
    private var panelNote: String? = null
    private var ticks = 0
    /** The floating Mind while the panel's own Mind stands in for it. */
    private var floatingMind: MindView? = null

    /**
     * Opens the mini panel over the app in front (or brings it back): the conversation shows there instead of the
     * caption by the Mind. False when Android doesn't let Atlas draw over other apps.
     */
    private fun openPanel(): Boolean {
        panel?.let { if (it.shown) return true }
        if (!Settings.canDrawOverlays(this)) return false
        val wmm = wm ?: return false
        val p = MiniPanel(this, wmm,
            onMic = { panelMic() },
            onSend = { t, his -> panelSend(t, his) },
            onAnswer = { yes -> panelAnswer(yes) },
            onOpenApp = { closePanel(); try { startActivity(Intent(this, MainActivity::class.java).putExtra("tab", "chat").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) } catch (e: Exception) { Log.w(TAG, "open Atlas", e) } },
            onDismiss = { closePanel() },
            onTouched = { armPanelIdle() })
        p.show()
        if (!p.shown) return false
        panel = p
        hideCaption()
        floatingMind = mindFrame?.let { mind }
        mind = p.mind
        mindFrame?.visibility = View.GONE
        p.status(HearLong.OPENING)
        panelRefresh()
        return true
    }

    /** Puts the panel away: listening stops; anything Atlas is doing carries on (the pill shows it when it's on screen). */
    private fun closePanel() {
        val p = panel ?: return
        panel = null
        handler.removeCallbacks(panelIdle)
        p.close()
        mind = floatingMind; floatingMind = null
        endTalk()
        mindFrame?.visibility = if (hidden || mindParams == null) View.GONE else View.VISIBLE
        updatePill()
    }

    /**
     * After a quiet spell with nothing going on (and you not typing), the panel goes by itself. A touch on it counts as
     * something going on: it used to close 30 s after the last word of a reply even while you were scrolling through it.
     */
    private val panelIdle = Runnable { val p = panel ?: return@Runnable; if (!talking && !Conversation.busy && !Voice.busy && !p.typing) closePanel() else armPanelIdle() }
    private fun armPanelIdle() { handler.removeCallbacks(panelIdle); if (panel != null) handler.postDelayed(panelIdle, 30_000) }

    /** The mic: done talking (send it now), cut in while Atlas speaks, or start talking again. */
    private fun panelMic() {
        when {
            voice != null && !alongside -> voice?.finish()
            Voice.busy -> { Conversation.hush(); if (!talking) startTalk() else listen() }
            else -> if (!talking) startTalk() else { voice?.cancel(); voice = null; listen() }
        }
    }

    /** Typed in the panel: sent as a written request (a reply that's shown; spoken only if Speak Replies is on). */
    private fun panelSend(t: String, his: Boolean) {
        voice?.cancel(); voice = null; alongside = false
        panel?.heard(t)
        if (Conversation.busy) Conversation.interject(this, t, onSpoken = {}, typed = true, byHand = his) else Conversation.send(this, t, spoken = false, byHand = his)
        armPanelIdle()
    }

    private var panelShows: String? = null   // the request the panel shows now (ApprovalId.token)
    /** Allow / Deny in the panel: a bot's request is answered directly; the chat's own is answered in words, as you'd say it. */
    private fun panelAnswer(yes: Boolean) {
        val bot = try { Bots.visible().firstOrNull { it.state == BotRules.AWAITING_APPROVAL } } catch (_: Exception) { null }
        // Allow is for what the panel showed, and only when it showed all of it (the job's page does otherwise)
        val now = bot?.approval?.let { ApprovalId.token(it) } ?: ChatAsk.list().lastOrNull()?.token
        if (yes && now != panelShows) { panelRefresh(); return }
        if (yes && bot == null && ChatAsk.list().lastOrNull()?.detail?.isNotEmpty() == true) { startActivity(Intent(this, MainActivity::class.java).putExtra("tab", "chat").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)); return }   // the chat shows all of it
        if (yes && bot?.approval?.let { !ApprovalId.fits(it.what, it.detail) || it.detail.isNotEmpty() } == true) {
            try { Bots.openIntent(this, bot).send() } catch (_: Exception) {}
            return
        }
        if (bot != null) Bots.approve(bot.id, yes, shown = panelShows)
        // the ask was answered elsewhere (the app, the PC) or expired since the buttons were drawn: a "Yes, allow it."
        // sent now would answer nothing, and could read as a yes to whatever is proposed next
        else if (ChatAsk.list().isEmpty()) { panelRefresh(); return }
        else Conversation.send(this, if (yes) "Yes, allow it." else "No, don't do that.", spoken = talking, can = listOfNotNull(panelShows))   // it answers only what the panel showed
        panel?.waitingOn(null)
    }

    /** Brings the panel up to date with the conversation: status, the reply, anything waiting on you, stepping aside. */
    private fun panelRefresh() {
        val p = panel ?: return
        p.stepAside(Conversation.busy && Conversation.usingPhone)
        val bot = try { Bots.visible().firstOrNull { it.state == BotRules.AWAITING_APPROVAL } } catch (_: Exception) { null }
        panelShows = bot?.approval?.let { ApprovalId.token(it) } ?: ChatAsk.list().lastOrNull()?.token
        p.waitingOn(bot?.approval?.what ?: ChatAsk.list().lastOrNull()?.what, panelShows)
        p.status(panelNote ?: when {
            voice != null && !alongside -> "Listening…"
            Voice.speaking -> "Speaking"
            Conversation.busy -> "${Conversation.status ?: "Thinking"}…"
            voice != null -> "Working · still listening"
            else -> "Tap the mic to talk, or type"
        })
        p.listening(voice != null && !alongside)
    }

    /** Starts a spoken conversation (the panel's mic, the Mind, "Hey Atlas"). */
    private fun startTalk(afterWake: Boolean = false) {
        holdMic(this, true)
        Conversation.hush()
        talking = true; turns = 0; hearFails = 0; quietMs = 0
        handler.removeCallbacks(pulse); handler.post(pulse)
        Hear.prewarm(this)
        listen(afterWake = afterWake)
    }

    /**
     * "Hey Atlas", the assist gesture or a tap on the Mind: the mini panel opens over the app in front and listens.
     * Without "Display over other apps", the panel opens as a small sheet instead ([AssistActivity]); the full app
     * opens only when you ask for it.
     */
    private fun wake() {
        // "Display over other apps" was switched off while Atlas ran: Android hides its windows, so the Mind left behind
        // can't be seen. It goes, and the conversation opens in the sheet instead of talking from an invisible Mind.
        if (mindFrame != null && !Settings.canDrawOverlays(this)) removeMind()
        // Over the lock screen, or with the screen off, nothing drawn over other apps can be seen (Android keeps those
        // windows under the lock screen): the sheet opens there instead, as it's made to (it shows over the lock screen
        // and turns the screen on), rather than a panel nobody can see listening and answering.
        val unseen = (getSystemService(android.app.KeyguardManager::class.java)?.isKeyguardLocked == true) ||
            (getSystemService(android.os.PowerManager::class.java)?.isInteractive == false)
        if (!unseen && checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED && openPanel()) {
            startTalk(afterWake = fromWakeWord)
            fromWakeWord = false
            return
        }
        if (unseen || mindFrame == null || checkSelfPermission(Manifest.permission.RECORD_AUDIO) != PackageManager.PERMISSION_GRANTED) {
            if (unseen) closePanel()   // (one left open before the phone locked)
            try { startActivity(Intent(this, AssistActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_ACTIVITY_CLEAR_TOP).putExtra("listen", true).putExtra(EXTRA_FROM_WAKE_WORD, fromWakeWord)); fromWakeWord = false }
            catch (e: Exception) { Log.w(TAG, "couldn't open the panel", e); holdMic(this, false) }
            return
        }
        holdMic(this, true)
        Conversation.hush()
        talking = true; turns = 0; hearFails = 0; quietMs = 0
        mindFrame?.visibility = View.VISIBLE
        setGrown(true)
        handler.removeCallbacks(pulse); handler.post(pulse)
        Hear.prewarm(this)
        listen(afterWake = fromWakeWord)
        fromWakeWord = false
    }

    /** Set when "Hey Atlas" (not a tap) woke it: the wake listener hands over what was said right after the phrase. */
    private var fromWakeWord = false

    private var hearFails = 0
    /** Listening while Atlas works (it carries on; what's said is passed on to it), not waiting for an answer. */
    private var alongside = false
    private var cuedAlong = false
    /** Atlas's own voice paused the listening while it works: listen again once it has finished speaking. */
    private var resumeAfterVoice = false

    /**
     * While Atlas works on something you asked for by voice, the conversation goes on: it keeps listening (except
     * while it speaks, so it doesn't hear itself), "stop" stops the work, "that's all" ends the talk (the work goes
     * on), and anything else is passed on to it as it works.
     */
    private fun listenAlongside() {
        if (!talking || !Conversation.busy || Voice.busy || voice != null) return
        alongside = true
        voice = Hear.open(this, byItself = true, aside = true,
            onPartial = { t ->
                // (Atlas is working: that it also listens is said only in a long pause or a long talk)
                val plain = t == HearLong.LISTENING
                if (!Conversation.usingPhone && (!plain || cuedAlong)) say(t, who = "You")
                cuedAlong = !plain && HearLong.isCue(t)
            },
            onLevel = { l -> mind?.level = l },
            onDone = { t ->
                voice = null; alongside = false; mind?.level = 0f
                if (!talking) return@open
                if (t.isNullOrBlank()) { handler.postDelayed({ listenAlongside() }, 250); return@open }
                when (Speech.whileWorking(t)) {
                    Speech.WhileWorking.STOP -> { Conversation.stop(); Voice.speak(this, "Stopped."); handler.postDelayed({ listen() }, 900) }
                    Speech.WhileWorking.END_TALK -> { if (!Conversation.usingPhone) say(t, who = "You"); handler.postDelayed({ endTalk() }, 700) }
                    Speech.WhileWorking.PASS_ON -> {
                        turns++
                        if (!Conversation.usingPhone) say(t, who = "You")
                        Conversation.interject(this, t, onSpoken = { if (talking && Hear.handsFree(this)) handler.postDelayed({ listen() }, 400) })
                        handler.postDelayed({ listenAlongside() }, 300)
                    }
                }
            },
            onError = { _ ->
                voice = null; alongside = false; mind?.level = 0f
                // listening alongside is a bonus: a hiccup just means a short pause before trying again
                if (talking) handler.postDelayed({ listenAlongside() }, 2500)
            })
        voice?.start(); showState()
    }

    private fun listen(afterWake: Boolean = false) {
        if (!talking) return
        Conversation.hush()
        alongside = false; resumeAfterVoice = false
        say(HearLong.OPENING, who = "You", dim = true)
        voice?.cancel()
        voice = Hear.open(this, afterWake = afterWake, byItself = turns > 0,
            onPartial = { t -> say(t, who = "You") },
            onLevel = { l -> mind?.level = l },
            onDone = { t ->
                voice = null; mind?.level = 0f
                if (t.isNullOrBlank()) {
                    // silence: after a question it just means the conversation is over
                    if (turns == 0) { say("I didn't catch that.", dim = true); handler.postDelayed({ endTalk() }, 1400) } else endTalk()
                    return@open
                }
                // "that's all", "never mind", "goodbye": the conversation is over, nothing is sent
                if (turns > 0 && Speech.endsTalk(t)) { say(t, who = "You"); handler.postDelayed({ endTalk() }, 700); return@open }
                turns++; hearFails = 0
                say(t, who = "You")
                // listen again once Atlas has finished speaking (a short gap, so the tail of its own voice isn't heard)
                Conversation.send(this, t, spoken = true, onSpoken = { if (talking && Hear.handsFree(this)) handler.postDelayed({ listen() }, 400) })
                // the conversation goes on while it works
                handler.postDelayed({ listenAlongside() }, 700)
            },
            onError = { msg ->
                voice = null; mind?.level = 0f; say(msg, dim = true)
                // one hiccup doesn't end the conversation: listen once more, then give up
                if (++hearFails <= 1) handler.postDelayed({ listen() }, 1800) else handler.postDelayed({ endTalk() }, 2200)
            })
        voice?.start(); showState()
    }

    /** While Atlas thinks and answers, the caption shows its reply as it comes. */
    private fun conversationMoved() {
        panel?.let { p ->
            val last = Conversation.messages.lastOrNull()
            if (last != null && !last.fromUser && last.shown.isNotBlank()) { panelNote = null; p.reply(last.shown, last.asked) }
            panelRefresh(); armPanelIdle()
            return
        }
        if (!talking) return
        if (Conversation.busy && Conversation.usingPhone) { hideCaption(); return }
        val last = Conversation.messages.lastOrNull() ?: return
        if (!last.fromUser) say(last.shown.ifBlank { "${Conversation.status ?: "Thinking"}…" }, who = "Atlas", dim = last.shown.isBlank())
    }

    private fun endTalk() {
        if (!talking) return
        talking = false
        handler.removeCallbacksAndMessages(null)
        handler.postDelayed(syncTick, 10 * 60_000L)   // (the line above also cleared the sync timer)
        if (pendingForeground) handler.postDelayed(foregroundRetry, 500)   // (and the wait to go foreground)
        voice?.cancel(); voice = null
        alongside = false; resumeAfterVoice = false
        mind?.level = 0f; showState()
        hideCaption()
        if (panel == null) setGrown(false)
        holdMic(this, false)
        panelRefresh(); armPanelIdle()
    }

    private var captionWho: TextView? = null
    private var captionBody: TextView? = null

    /**
     * The caption beside the Mind: a small pane of dark glass saying who's talking ("You" / "Atlas") and the words.
     * A change of speaker fades the words in, so the conversation reads smoothly.
     */
    private fun say(text: String, who: String = "Atlas", dim: Boolean = false) {
        panel?.let { p ->
            when {
                who == "You" && text == "Listening…" -> { panelNote = null; p.heard(null) }
                who == "You" && HearLong.isCue(text) -> { panelNote = text; p.heard(null) }
                who == "You" -> { panelNote = null; p.heard(text) }
                dim -> panelNote = text                      // "I didn't catch that.", a hiccup
                else -> { panelNote = null; p.reply(text) }
            }
            panelRefresh()
            return
        }
        // your words as heard; Atlas's without formatting symbols
        val shown = if (who == "You" || text.trimEnd().endsWith("…")) text.trim() else Plain.spoken(text)
        val card = caption ?: run {
            val d = resources.displayMetrics.density
            val box = LinearLayout(this).apply {
                orientation = LinearLayout.VERTICAL
                setPadding(dp(14), dp(9), dp(14), dp(11))
                background = Finish(Color.parseColor("#101230"), dp(18).toFloat(), true, d, glass = true).let { glass ->
                    android.graphics.drawable.LayerDrawable(arrayOf(GradientDrawable().apply { cornerRadius = dp(18).toFloat(); setColor(Color.parseColor("#D80B0C24")) }, glass))
                }
                elevation = dp(6).toFloat(); alpha = 0f
            }
            val w = TextView(this).apply { setTextColor(Palette.NIGHT.muted); textSize = 12f
                try { typeface = resources.getFont(R.font.onest_semibold) } catch (_: Throwable) {} }
            val body = TextView(this).apply { setTextColor(Color.WHITE); textSize = 15f; maxLines = 7; ellipsize = android.text.TextUtils.TruncateAt.END
                setLineSpacing(0f, 1.0f); maxWidth = dp(250)
                try { typeface = resources.getFont(R.font.onest_regular) } catch (_: Throwable) {} }
            box.addView(w); box.addView(body, LinearLayout.LayoutParams(LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT).apply { topMargin = dp(2) })
            val p = WindowManager.LayoutParams(WindowManager.LayoutParams.WRAP_CONTENT, WindowManager.LayoutParams.WRAP_CONTENT,
                WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY, WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or WindowManager.LayoutParams.FLAG_NOT_TOUCHABLE,
                PixelFormat.TRANSLUCENT).apply { gravity = Gravity.TOP or Gravity.START }
            try { wm?.addView(box, p); caption = box; captionWho = w; captionBody = body; box.animate().alpha(1f).setDuration(180).start() }
            catch (e: Exception) { Log.w(TAG, "caption", e) }
            box
        }
        val body = captionBody ?: return
        val whoView = captionWho
        val newSpeaker = whoView?.text?.toString()?.equals(who, true) == false
        whoView?.text = who
        body.text = shown
        body.alpha = if (dim) 0.75f else 1f
        if (newSpeaker) { body.alpha = 0f; body.animate().alpha(if (dim) 0.75f else 1f).setDuration(200).start() }
        card.visibility = View.VISIBLE
        placeCaption()
    }

    /** Beside the Mind, on whichever side has room, and kept on screen. */
    private fun placeCaption() {
        val c = caption ?: return; val p = mindParams ?: return
        val lp = c.layoutParams as? WindowManager.LayoutParams ?: return
        val sw = resources.displayMetrics.widthPixels
        c.measure(View.MeasureSpec.makeMeasureSpec(dp(260), View.MeasureSpec.AT_MOST), View.MeasureSpec.UNSPECIFIED)
        val w = c.measuredWidth; val h = c.measuredHeight
        val left = p.x + p.width / 2 > sw / 2
        lp.x = (if (left) p.x - w - dp(4) else p.x + p.width + dp(4)).coerceIn(dp(4), sw - w - dp(4))
        lp.y = (p.y + p.height / 2 - h / 2).coerceIn(dp(24), (resources.displayMetrics.heightPixels - h - dp(4)).coerceAtLeast(dp(24)))
        try { wm?.updateViewLayout(c, lp) } catch (_: Exception) {}
    }

    /** Fades the caption away, then removes it. */
    private fun hideCaption() {
        val c = caption ?: return
        caption = null; captionWho = null; captionBody = null
        c.animate().alpha(0f).setDuration(160).withEndAction { try { wm?.removeView(c) } catch (_: Exception) {} }.start()
    }

    /** While Atlas is on screen it keeps the phone and the PC in step every ten minutes. */
    private val syncTick: Runnable = object : Runnable {
        override fun run() { Sync.syncSoon(this@AvatarService, 0); handler.postDelayed(this, 10 * 60_000L) }
    }

    /**
     * How long a talk has had nothing listening, thinking or speaking. Starts at 0 with each talk: it was kept from the
     * last one (which ended at 6 s), so a talk whose first listen failed at once ended on the next tick, before its one
     * retry and before its message ("no speech recognition…") could be read.
     */
    private var quietMs = 0

    /** The Mind on screen (the floating one, or the panel's) shows what Atlas is doing. */
    private fun showState() { mind?.state = Mind.doing(listening = voice != null && !alongside) }

    /** Twenty times a second while talking: keeps the talk moving and the Mind in step with it. */
    private val pulse = object : Runnable {
        override fun run() {
            if (!talking) { mind?.level = 0f; showState(); return }
            // A talk can't move on by itself if its answer was stopped or cut off by other speech (the "listen again"
            // never comes): when nothing is listening, thinking or speaking for a while, the talk ends.
            // listening alongside the work: Atlas's own voice pauses it (so it doesn't hear itself), then it resumes
            if (alongside && voice != null && Voice.busy) { voice?.cancel(); voice = null; alongside = false; resumeAfterVoice = true }
            else if (resumeAfterVoice && !Voice.busy && voice == null) {
                resumeAfterVoice = false
                if (Conversation.busy) handler.postDelayed({ listenAlongside() }, 400)
            }
            if (voice == null && !Conversation.busy && !Voice.busy) {
                quietMs += 50
                if (quietMs >= 6000) { endTalk(); return }
            } else quietMs = 0
            if (panel != null && ++ticks % 10 == 0) panelRefresh()   // twice a second
            showState()
            if (voice == null) mind?.level = 0f
            handler.postDelayed(this, 50)
        }
    }

    // ---------------------------------------------------------------- the "working" pill

    private fun updatePill() {
        val show = Conversation.busy && Conversation.usingPhone && !appInFront && Settings.canDrawOverlays(this)
        showState()
        if (!show) { pill?.let { try { wm?.removeView(it) } catch (_: Exception) {} }; pill = null; return }
        val label = "Atlas · ${Conversation.status ?: "Working"}…   Stop"
        pill?.let { it.text = label; return }
        val tv = TextView(this).apply {
            text = label; setTextColor(Color.WHITE); textSize = 14f; typeface = Type.medium(this@AvatarService)
            setPadding(dp(16), dp(9), dp(16), dp(10))
            background = GradientDrawable(GradientDrawable.Orientation.LEFT_RIGHT, intArrayOf(0xF05B5CF5.toInt(), 0xF09560FF.toInt())).apply { cornerRadius = dp(999).toFloat() }
            elevation = dp(8).toFloat()
            contentDescription = "Atlas is working. Tap to stop."
            setOnClickListener { Conversation.stop() }
        }
        val params = WindowManager.LayoutParams(
            WindowManager.LayoutParams.WRAP_CONTENT, WindowManager.LayoutParams.WRAP_CONTENT,
            WindowManager.LayoutParams.TYPE_APPLICATION_OVERLAY,
            WindowManager.LayoutParams.FLAG_NOT_FOCUSABLE or WindowManager.LayoutParams.FLAG_NOT_TOUCH_MODAL,
            PixelFormat.TRANSLUCENT
        ).apply { gravity = Gravity.TOP or Gravity.CENTER_HORIZONTAL; y = dp(36) }
        try { wm?.addView(tv, params); pill = tv } catch (e: Exception) { Log.w(TAG, "pill", e) }
    }

    override fun onDestroy() {
        panel?.close(); panel = null
        Conversation.unlisten(onChat); Conversation.gone(shows)
        removeMind()   // (ending a talk here re-arms the sync timer: callbacks are cleared after it)
        handler.removeCallbacksAndMessages(null)
        hideCaption()
        pill?.let { try { wm?.removeView(it) } catch (_: Exception) {} }; pill = null
        running = false; instance = null
        super.onDestroy()
    }

    companion object {
        private const val TAG = "AtlasPresence"
        const val ACTION_REFRESH = "com.anjy.atlas.AVATAR_REFRESH"
        const val ACTION_CELEBRATE = "com.anjy.atlas.AVATAR_CELEBRATE"
        const val ACTION_MIC = "com.anjy.atlas.AVATAR_MIC"
        const val ACTION_STOP_TASK = "com.anjy.atlas.STOP_TASK"
        const val ACTION_WAKE = "com.anjy.atlas.WAKE"
        const val EXTRA_FROM_WAKE_WORD = "from_wake_word"
        @Volatile var running = false; private set
        @Volatile var appInFront = false; private set
        @Volatile private var instance: AvatarService? = null
        /** One of Atlas's own screens is up (a bot's page, an alarm, focus): the floating Mind would only be in its way. */
        @Volatile private var covered = false
        private val hidden get() = appInFront || covered
        private val main by lazy { Handler(Looper.getMainLooper()) }
        private val uncover = Runnable { covered = false; instance?.let { refresh(it) } }
        /** Told by AtlasApp as Atlas's screens come and go. From one to the next there is a moment with none: it isn't shown for that. */
        fun cover(ctx: Context, on: Boolean) {
            main.removeCallbacks(uncover)
            if (!on) main.postDelayed(uncover, 400) else if (!covered) { covered = true; if (running) refresh(ctx) }
        }

        /** What the wake word listener is doing, for the settings screen. */
        fun hotwordState(ctx: Context): String = if (HotwordService.running(ctx)) "listening" else "off"

        /** Called by Atlas's screens as they come and go. While Atlas is in front it may start the microphone. */
        fun setAppInFront(ctx: Context, inFront: Boolean) {
            appInFront = inFront
            if (running) refresh(ctx) else if (inFront) startIfEnabled(ctx)
        }

        fun canShow(ctx: Context) = Settings.canDrawOverlays(ctx)

        fun start(ctx: Context) {
            try { ctx.startForegroundService(Intent(ctx, AvatarService::class.java)) }
            catch (e: Exception) { Log.w(TAG, "Start refused", e) }
        }

        fun stop(ctx: Context) { HotwordService.stop(ctx); ctx.stopService(Intent(ctx, AvatarService::class.java)); running = false }

        fun startIfEnabled(ctx: Context) {
            val (a, w) = try { Store.read(ctx) { Pair(it.settings.avatarOn, it.settings.wakeWord) } } catch (e: Exception) { Pair(true, false) }
            if ((a && canShow(ctx)) || w) start(ctx)
        }

        /** Settings changed: start, update or stop. */
        fun refresh(ctx: Context) { if (running) send(ctx, ACTION_REFRESH) else startIfEnabled(ctx) }
        fun celebrate(ctx: Context) = send(ctx, ACTION_CELEBRATE)

        /**
         * Atlas is listening itself (or done): the wake word lets go of the microphone meanwhile. Only a running
         * listener is told: a hold sent with Hey Atlas off started its process just to stop it again.
         */
        fun holdMic(ctx: Context, hold: Boolean) { if (HotwordService.running(ctx)) HotwordService.hold(ctx, hold) }

        private fun send(ctx: Context, action: String) {
            if (!running) return
            try { ctx.startService(Intent(ctx, AvatarService::class.java).setAction(action)) } catch (_: Exception) {}
        }
    }
}
