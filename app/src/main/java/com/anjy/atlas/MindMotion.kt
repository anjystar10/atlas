package com.anjy.atlas

import kotlin.math.abs
import kotlin.math.cos
import kotlin.math.exp
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.pow
import kotlin.math.sin
import kotlin.math.sqrt

/** What Atlas is doing, as the Mind shows it. NEEDS is the only gold one: something waits for the user. */
enum class MindState { IDLE, LISTENING, THINKING, SPEAKING, WORKING, NEEDS }

/**
 * How the Atlas Mind moves, with no screen in it: how bright each part is in each state, how it turns, and where a point
 * lands on the screen. The PC's copy is `step` in desktop/renderer/mind.js.
 */
class MindMotion(private val full: Boolean) {
    /** One state's look. [act]: how lively each group is (0..5 the clusters, 6 the threads). [lead]: the colour of the core's glow. */
    private class Look(val level: Double, val flare: Double, val glow: Double, val act: DoubleArray, val lead: DoubleArray, val gold: Boolean = false)

    var level = 0.0; private set
    var flare = 0.0; private set
    var glow = 0.1; private set
    val act = FloatArray(8)
    val gold = FloatArray(8)
    val lead = doubleArrayOf(0.45, 0.5, 1.0)
    /** What it looks at (the middle of an opened cluster), in its own space. */
    val focus = DoubleArray(3)
    /** The turn, as the shader wants it: three columns. */
    val turn = FloatArray(9)
    /** Its middle on the screen, its size there, and how far a wide or tall box stretches it. */
    var cx = 0.0; private set
    var cy = 0.0; private set
    var size = 1.0; private set
    var sx = 1.0; private set
    var sy = 1.0; private set
    var time = 20.0; private set
    private var zoomed = 1.0
    private var zoom = 1.0
    // the user's finger
    var yaw = 0.0; private set
    var pitch = 0.0; private set
    private var vy = 0.0
    private var vp = 0.0
    var touching = false
    /** The cluster that is open, or -1. */
    var open = -1

    /** Seconds it has been at rest without a break. After [CALM_AFTER] it is [calm]: it drifts more slowly, and so needs fewer frames. */
    private var rested = 0.0
    private var pace = 1.0
    val calm get() = rested >= CALM_AFTER
    /** Seen again, touched or spoken to: lively from the start. */
    fun wake() { rested = 0.0 }

    /** The finger moved by [dx], [dy] (dp). */
    fun drag(dx: Float, dy: Float) { vy = dx * 0.006; vp = dy * 0.005; yaw += vy; pitch += vp }

    /** Two fingers moved apart ([k] > 1) or together. */
    fun pinch(k: Float) { zoom = (zoom * k).coerceIn(0.7, 2.6) }

    /**
     * Moves on by [dt] seconds in a box of [w] by [h] (dp). [hold]: Reduce Motion, everything goes straight to how the
     * state looks and stays there.
     */
    fun step(state: MindState, voice: Float, dt: Double, w: Double, h: Double, places: List<DoubleArray>, hold: Boolean = false) {
        val s = LOOKS.getValue(state)
        fun ease(rate: Double) = if (hold) 1.0 else 1 - exp(-dt * rate)
        rested = if (resting(state, voice, touching)) rested + dt else 0.0
        pace += ((if (calm) CALM_PACE else 1.0) - pace) * ease(if (calm) 0.8 else 5.0)
        if (!hold) { time += dt * pace; if (time > 20_000) time = 20.0 }   // (a number the shader can still count in small steps)
        val e = ease(4.5); val f = ease(3.0); val lv = max(s.level, voice.toDouble())
        level += (lv - level) * ease(16.0)
        val beat = if (hold) 0.55 else 0.55 + 0.45 * max(0.0, sin(time * (if (state == MindState.THINKING) 2.3 else 1.05))).pow(3)
        flare += (s.flare * beat - flare) * e; glow += (s.glow * (0.86 + 0.2 * beat) + lv * 0.35 - glow) * e
        for (i in 0 until 7) {
            var a = s.act[i]; if (open >= 0 && i < 6) a = if (i == open) 1.35 else min(a, 0.12)
            act[i] += ((a - act[i]) * e).toFloat()
            gold[i] += (((if (s.gold && (i == MindData.BOTS || i == 6)) 0.9 else 0.0) - gold[i]) * e).toFloat()
        }
        gold[7] = gold[6] * 0.7f
        for (i in 0..2) lead[i] += (s.lead[i] - lead[i]) * e
        if (!touching) { val k = 60 * dt; vy *= 0.94.pow(k); vp *= 0.94.pow(k); yaw = (yaw + vy * k) * (1 - min(1.0, dt * 0.12)); pitch = (pitch + vp * k) * (1 - min(1.0, dt * 0.35)) }
        pitch = pitch.coerceIn(-1.1, 1.1)
        val y = yaw + sin(time * 0.16) * 0.42; val p = pitch + sin(time * 0.11) * 0.16 + 0.06
        val c = cos(y); val n = sin(y); val d = cos(p); val q = sin(p)
        doubleArrayOf(c, q * n, -d * n, 0.0, d, q, n, -q * c, d * c).forEachIndexed { i, v -> turn[i] = v.toFloat() }
        zoomed += (zoom * (if (open >= 0) 1.35 else 1.0) - zoomed) * f
        val wide = w / h > 1.15; val base = if (full) min(w / (if (wide) 9.6 else 7.7), h / 7.9) else min(w, h) / 6.6
        size = base * zoomed; cx = w / 2; cy = h / 2
        sx = if (full && wide) (w / base / 7.6).coerceIn(1.0, 1.5) else 1.0
        sy = if (full && !wide) min(1.4, h / base / 8.4) else 1.0
        val at = places.getOrNull(open)?.let { view(it) }
        for (i in 0..2) focus[i] += ((at?.get(i) ?: 0.0) * 0.42 * (if (i == 2) 0.3 else 1.0) - focus[i]) * f
    }

    private fun view(p: DoubleArray): DoubleArray {
        val v = DoubleArray(3) { turn[it] * p[0] + turn[it + 3] * p[1] + turn[it + 6] * p[2] }
        val x = ((sqrt(v[0] * v[0] + v[1] * v[1] + v[2] * v[2]) - 1) / 1.6).coerceIn(0.0, 1.0); val k = x * x * (3 - 2 * x)
        v[0] *= 1 + (sx - 1) * k; v[1] *= 1 + (sy - 1) * k
        return v
    }
    /** Where a point of the Mind is on the screen (dp), and how near it is (1 is the middle). */
    fun toScreen(x: Double, y: Double, z: Double): DoubleArray {
        val v = view(doubleArrayOf(x, y, z)); val k = 7.5 / max(7.5 - (v[2] - focus[2]), 0.8)
        return doubleArrayOf(cx + (v[0] - focus[0]) * size * k, cy - (v[1] - focus[1]) * size * k, k)
    }

    /** The cluster under a tap at [x], [y] (dp), -1 for none, or [CORE]. */
    fun hit(x: Double, y: Double, places: List<DoubleArray>): Int {
        var best = -1; var near = Double.MAX_VALUE
        places.forEachIndexed { g, p -> val q = toScreen(p[0], p[1], p[2]); val d = hypot(q[0] - x, q[1] - y); if (d < max(32.0, size * 0.95) && d < near) { near = d; best = g } }
        val o = toScreen(0.0, 0.0, 0.0); val c = hypot(o[0] - x, o[1] - y)
        return if (c < size * 1.15 && c < near) CORE else best
    }

    companion object {
        const val CORE = 99
        /** After this many seconds with nobody near it, it is calm: it moves at [CALM_PACE], so each frame still moves it as little as a lively one does. */
        const val CALM_AFTER = 8.0
        const val CALM_PACE = 0.33
        private fun acts(vararg a: Double) = a
        private val LOOKS = mapOf(
            MindState.IDLE to Look(0.0, 0.25, 0.5, acts(0.1, 0.1, 0.1, 0.1, 0.1, 0.1, 0.25), acts(0.45, 0.5, 1.0)),
            MindState.LISTENING to Look(0.0, 0.35, 0.72, acts(0.1, 0.1, 0.1, 0.1, 0.1, 0.1, 0.5), acts(0.35, 0.8, 1.0)),
            MindState.THINKING to Look(0.12, 1.25, 0.95, acts(0.95, 0.5, 0.4, 0.25, 0.25, 0.6, 1.0), acts(0.62, 0.42, 1.0)),
            MindState.SPEAKING to Look(0.0, 0.6, 0.95, acts(0.2, 0.2, 0.15, 0.1, 0.1, 0.15, 0.7), acts(0.5, 0.65, 1.0)),
            MindState.WORKING to Look(0.08, 0.45, 0.65, acts(0.2, 0.08, 1.25, 0.08, 0.08, 0.7, 0.5), acts(0.25, 0.75, 1.0)),
            MindState.NEEDS to Look(0.05, 0.3, 0.62, acts(0.05, 0.05, 1.0, 0.05, 0.05, 0.05, 0.3), acts(1.0, 0.72, 0.3), gold = true),
        )

        /**
         * What it shows: Atlas's own state, but at rest a bot that needs the user turns it gold and a bot at work shows
         * as working. In the middle of talking neither interrupts.
         */
        fun showing(state: MindState, needs: Boolean, busy: Boolean): MindState = when (state) {
            MindState.IDLE -> if (needs) MindState.NEEDS else if (busy) MindState.WORKING else state
            MindState.WORKING -> if (needs) MindState.NEEDS else state
            else -> state
        }

        /** At rest: nobody is talking to it and no finger is on it. It may stay like this for hours. */
        fun resting(shown: MindState, voice: Float, touching: Boolean) = !touching && voice <= 0.02f && (shown == MindState.IDLE || shown == MindState.WORKING || shown == MindState.NEEDS)

        /**
         * The least time between two frames (ms). At rest at most 24 a second, and 15 for the small ones, then 6 once it is
         * [calm] (it may be on screen for hours, over other apps); 30 while it
         * thinks (that can take minutes); as smooth as the screen only while it follows a voice or a finger. [saver]:
         * Battery Saver is on, so 10 a second at rest.
         */
        fun gapMs(shown: MindState, voice: Float, touching: Boolean, small: Boolean, saver: Boolean = false, calm: Boolean = false): Long = when {
            resting(shown, voice, touching) -> if (calm) 160L else if (saver) 100L else if (small) 66L else 42L
            shown == MindState.THINKING && voice <= 0.02f && !touching -> 33L
            else -> 16L
        }

        /** Atlas's own voice at [t] seconds, 0.12 to 0.5. */
        fun beat(t: Double) = (0.12 + 0.38 * (0.5 + 0.5 * sin(t * 9.0)) * (0.6 + 0.4 * sin(t * 2.3 + 1))).toFloat()

        /** Names that would cover each other: of two that touch, the lower one moves down. Each is x, y, width, in dp; answers the new y of each. */
        fun apart(boxes: List<DoubleArray>, line: Double = 22.0): DoubleArray {
            val y = DoubleArray(boxes.size) { boxes[it][1] }; val order = boxes.indices.sortedBy { y[it] }
            order.forEachIndexed { n, i -> for (m in 0 until n) { val j = order[m]
                if (abs(y[i] - y[j]) < line && boxes[i][0] < boxes[j][0] + boxes[j][2] && boxes[j][0] < boxes[i][0] + boxes[i][2]) y[i] = y[j] + line } }
            return y
        }
    }
}
