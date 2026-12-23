package com.anjy.atlas

import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.floor
import kotlin.math.min
import kotlin.math.pow
import kotlin.math.sin
import kotlin.math.sqrt

/**
 * The Atlas Mind's points and lines, always built the same way from the same clusters: a star of light, the shell around
 * it that carries the voice, loose threads, and a glowing cluster for each part of Atlas. Plain arithmetic with its own
 * dice, so the phone's Mind has the same shape as the PC's (desktop/renderer/mind.js, build).
 */
class MindShape private constructor(
    /** xyz rgb size group seed kind, for each point. Kind: 0 the star, 1 the shell, 2 a thread's or cluster's, 3 dust. */
    val pts: FloatArray,
    /** a b rgb from to phase group width light, for each line. Groups: 0..5 the clusters, 6 the threads, 7 the shell. */
    val seg: FloatArray,
    /** Where each cluster's middle is. */
    val places: List<DoubleArray>,
) {
    val points get() = pts.size / PT
    val lines get() = seg.size / SEG

    private class Floats { var a = FloatArray(4096); var n = 0; fun add(v: Double) { if (n == a.size) a = a.copyOf(n * 2); a[n++] = v.toFloat() }; fun all() = a.copyOf(n) }

    private class Dice(seed: Int) {
        private var s = seed.toLong()
        fun r(): Double { s = (s * 16807) % 2147483647; return s / 2147483647.0 }
        fun g(): Double { var t = 0.0; repeat(4) { t += r() }; return (t - 2) * 0.9 }
    }

    companion object {
        const val PT = 10
        const val SEG = 15
        private val ICE = doubleArrayOf(0.62, 0.78, 1.0)
        private val WHITE = doubleArrayOf(0.95, 0.97, 1.0)
        private fun mix(a: DoubleArray, b: DoubleArray, t: Double) = DoubleArray(3) { a[it] + (b[it] - a[it]) * t }
        private fun norm(a: DoubleArray): DoubleArray { val l = sqrt(a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).let { if (it == 0.0) 1.0 else it }; return DoubleArray(3) { a[it] / l } }

        /** The [n] of [ps] nearest to number [i], the nearest first. */
        private fun nearest(ps: List<DoubleArray>, i: Int, n: Int): IntArray {
            val d = DoubleArray(n) { Double.MAX_VALUE }; val at = IntArray(n) { -1 }; val p = ps[i]
            for (j in ps.indices) {
                if (j == i) continue
                val q = ps[j]; val x = p[0] - q[0]; val y = p[1] - q[1]; val z = p[2] - q[2]; val v = x * x + y * y + z * z
                if (v >= d[n - 1]) continue
                var k = n - 1
                while (k > 0 && d[k - 1] > v) { d[k] = d[k - 1]; at[k] = at[k - 1]; k-- }
                d[k] = v; at[k] = j
            }
            return at.filter { it >= 0 }.toIntArray()
        }

        /** [small]: far fewer points and lines, for a Mind the size of a thumb. */
        fun build(list: List<MindData.Part>, small: Boolean): MindShape {
            val pts = Floats(); val seg = Floats(); val places = mutableListOf<DoubleArray>()
            var dice = Dice(7)
            fun r() = dice.r()
            fun g() = dice.g()
            fun point(p: DoubleArray, c: DoubleArray, s: Double, gr: Int, k: Int) { p.forEach(pts::add); c.forEach(pts::add); pts.add(s); pts.add(gr.toDouble()); pts.add(r()); pts.add(k.toDouble()) }
            fun line(a: DoubleArray, b: DoubleArray, c: DoubleArray, t0: Double, t1: Double, ph: Double, gr: Int, w: Double, l: Double) {
                a.forEach(seg::add); b.forEach(seg::add); c.forEach(seg::add); seg.add(t0); seg.add(t1); seg.add(ph); seg.add(gr.toDouble()); seg.add(w); seg.add(l)
            }
            fun path(f: (Double) -> DoubleArray, n: Int, c: DoubleArray, gr: Int, w: Double, l: Double) {
                val ph = r(); var a = f(0.0)
                for (i in 1..n) { val b = f(i.toDouble() / n); line(a, b, c, (i - 1.0) / n, i.toDouble() / n, ph, gr, w, l); a = b }
            }
            // the star: long points along the axes, shorter ones between
            val dirs = mutableListOf<Pair<DoubleArray, Double>>()
            for (s in listOf(1.0, -1.0)) {
                dirs += doubleArrayOf(s, 0.0, 0.0) to 0.92; dirs += doubleArrayOf(0.0, s, 0.0) to 0.92; dirs += doubleArrayOf(0.0, 0.0, s) to 0.8
                for (a in listOf(1.0, -1.0)) { dirs += norm(doubleArrayOf(s, a, 0.0)) to 0.62; dirs += norm(doubleArrayOf(s, 0.0, a)) to 0.5; dirs += norm(doubleArrayOf(0.0, s, a)) to 0.5 }
            }
            for (i in 0 until if (small) 1700 else 1700) {
                val (d, len) = dirs[i % dirs.size]; val t = r().pow(1.7); val w = 0.15 * (1 - t).pow(1.6) + 0.006
                point(DoubleArray(3) { k -> d[k] * t * len + g() * w }, mix(WHITE, doubleArrayOf(0.45, 0.5, 1.0), t * 0.9), 1.5 + r() * 1.8, 6, 0)
            }
            // the shell that carries the voice
            val n = if (small) 200 else 460
            val shell = List(n) { i -> val y = 1 - (2 * (i + 0.5)) / n; val q = sqrt(1 - y * y); val a = i * 2.39996; doubleArrayOf(cos(a) * q, y, sin(a) * q) }
            fun gap(p: DoubleArray) = 0.5 + 0.5 * sin(p[0] * 3.1 + 1) * sin(p[1] * 2.7 + p[2] * 1.9)
            for (i in 0 until n) {
                val p = shell[i]; val c = mix(ICE, doubleArrayOf(0.55, 0.4, 1.0), r()); point(p, c, (if (gap(p) < 0.42) 1.1 else 2.0) + r() * 1.6, 7, 1)
                if (gap(p) < 0.42) continue   // left open: a half-finished constellation, not a neat ball
                for (j in nearest(shell, i, 3)) if (j > i && gap(shell[j]) > 0.3) line(p, shell[j], doubleArrayOf(0.42, 0.55, 1.0), 0.0, 1.0, r(), 7, 0.8, 0.34)
            }
            // loose threads
            for (i in 0 until if (small) 46 else 120) {
                val d = norm(doubleArrayOf(g(), g(), g() * 0.55)); val q = norm(doubleArrayOf(g(), g(), g()))
                val len = 0.6 + r() * (if (small) 1.2 else 1.7); val bend = (r() - 0.5) * 0.9; val c = mix(ICE, doubleArrayOf(0.5, 0.42, 1.0), r())
                val f = { t: Double -> DoubleArray(3) { k -> d[k] * (1 + len * t) + q[k] * bend * t * t + q[(k + 1) % 3] * 0.09 * sin(t * 7 + i) } }
                path(f, if (small) 9 else 14, c, 6, 0.75 + r() * 0.5, 0.2); point(f(1.0), WHITE, 1.6 + r().pow(3) * 4, 6, 2)
                if (small) continue
                val many = floor(r() * 3.4).toInt()
                repeat(many) {
                    val at = 0.35 + r() * 0.5; val o = f(at); val way = norm(DoubleArray(3) { k -> d[k] * 0.9 + g() * 0.9 }); val far = 0.18 + r() * 0.5; val curl = (r() - 0.5) * 0.5
                    val w = { t: Double -> DoubleArray(3) { k -> o[k] + way[k] * far * t + q[k] * curl * t * t } }
                    path(w, 6, c, 6, 0.5 + r() * 0.3, 0.17); point(w(1.0), mix(ICE, WHITE, r()), 1 + r() * 1.6, 6, 2)
                }
            }
            // the clusters: each has its own dice, so remembering one more thing doesn't rearrange the others
            list.forEachIndexed { gr, part ->
                dice = Dice(1000 + gr * 77)
                val a = part.angle * PI / 180; val at = doubleArrayOf(cos(a) * 2.85, sin(a) * 2.35, part.depth * 2); val ns = mutableListOf(at)
                val shown = min(part.count, if (small) 24 else MindData.MAX_NODES); val wide = spread(part.count, small)
                repeat(shown) { ns += doubleArrayOf(at[0] + g() * 0.64 * wide, at[1] + g() * 0.52 * wide, at[2] + g() * 0.55 * wide) }
                places += at
                val lit = if (shown > 0) 1.0 else 1.0; val own = DoubleArray(3) { part.color[it].toDouble() }
                fun dim(c: DoubleArray) = DoubleArray(3) { c[it] * lit }
                ns.forEachIndexed { i, p ->
                    val c = dim(mix(own, WHITE, if (i <= 8) 0.35 else r() * 0.2)); point(p, c, if (i == 0) 8.0 else if (i <= 8) 5.2 else 2.4 + r() * 2, gr, 2)
                    for (j in nearest(ns, i, if (i <= 8) 5 else 3)) if (j > i) line(p, ns[j], own, 0.0, 1.0, r(), gr, 0.75, 0.32)
                }
                repeat(if (shown == 0) 5 else if (small) 9 else 17) {
                    val to = ns[floor(r() * min(ns.size, 24)).toInt()]; val s = norm(DoubleArray(3) { k -> at[k] + g() * 2.1 })
                    val m1 = DoubleArray(3) { k -> s[k] * 1.55 + g() * 0.8 }; val m2 = DoubleArray(3) { k -> s[k] + (to[k] - s[k]) * 0.72 + g() * 0.7 }
                    path({ t -> val u = 1 - t; DoubleArray(3) { k -> u * u * u * s[k] + 3 * u * u * t * m1[k] + 3 * u * t * t * m2[k] + t * t * t * to[k] } }, if (small) 11 else 18, dim(mix(own, ICE, 0.25)), gr, 0.85 + r() * 0.6, 0.24)
                }
            }
            if (!small) { dice = Dice(99); repeat(420) { val p = doubleArrayOf(g() * 6, g() * 4.4, g() * 4 - 1); val c = mix(ICE, doubleArrayOf(0.6, 0.4, 1.0), r()); point(p, c, 1 + r() * 1.3, 6, 3) } }
            return MindShape(pts.all(), seg.all(), places)
        }

        /** How wide a cluster of [count] things spreads, 0.45 to 1. */
        private fun spread(count: Int, small: Boolean) = 0.45 + 0.55 * min(1.0, min(count, if (small) 24 else MindData.MAX_NODES) / 26.0)
    }
}
