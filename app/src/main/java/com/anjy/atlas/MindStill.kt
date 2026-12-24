package com.anjy.atlas

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.PorterDuff
import android.graphics.PorterDuffXfermode
import android.graphics.RadialGradient
import android.graphics.RectF
import android.graphics.Shader
import android.util.Log
import android.view.View
import kotlin.math.max
import kotlin.math.min

/**
 * The Atlas Mind without a graphics chip: one picture, painted off the main thread, and again only when what it shows
 * changes (a new cluster, gold because something needs the user, the size). It costs nothing in between; a voice makes
 * it grow a little, which is only a stretch of the same picture.
 */
@SuppressLint("ViewConstructor")
internal class MindStill(context: Context, private val owner: MindView) : View(context) {
    var level = 0f
        set(v) { field = v; if (!owner.still) { val s = 1f + 0.06f * v; scaleX = s; scaleY = s } }
    private var picture: Bitmap? = null
    private var key = ""
    private val paint = Paint(Paint.FILTER_BITMAP_FLAG)
    private val all = RectF()

    fun changed() { if (width > 0 && height > 0) ask() }
    override fun onSizeChanged(w: Int, h: Int, ow: Int, oh: Int) { all.set(0f, 0f, w.toFloat(), h.toFloat()); changed() }
    override fun onDraw(c: Canvas) { if (!Diag.has("nostill")) picture?.let { c.drawBitmap(it, null, all, paint) } }

    private fun ask() {
        val state = owner.showing(); val want = "$width|$height|${owner.day}|$state|${MindData.shapeOf(Mind.parts)}"
        if (want == key) return
        key = want
        val w = width; val h = height; val d = resources.displayMetrics.density; val day = owner.day
        Mind.worker.post {
            val b = try { draw(owner.full, state, day, w, h, d) } catch (e: Throwable) { Log.w(MindView.TAG, "still picture", e); null }
            post { if (key == want && b != null) { picture = b; invalidate() } }
        }
    }

    companion object {
        /** Paints it, [w] by [h] pixels on a screen of [density], at most two points a dp. */
        fun draw(full: Boolean, state: MindState, day: Boolean, w: Int, h: Int, density: Float): Bitmap {
            val k = min(density, 2f); val bw = max(8, (w / density * k).toInt()); val bh = max(8, (h / density * k).toInt())
            val shape = Mind.shape(full); val m = MindMotion(full)
            m.step(state, 0f, 0.0, (w / density).toDouble(), (h / density).toDouble(), shape.places, hold = true)
            val out = Bitmap.createBitmap(bw, bh, Bitmap.Config.ARGB_8888); val c = Canvas(out); c.scale(k, k)
            val light = if (day) null else PorterDuffXfermode(PorterDuff.Mode.ADD)
            fun col(r: Float, g: Float, b: Float, a: Float, gold: Float): Int {
                // by day it is ink: a colour is darkened, and gold is a gold that reads on a pale page (darkened, it is brown)
                val k = if (day) 0.45f else 1f; fun to(x: Float, y: Float) = ((x * k + (y - x * k) * gold).coerceIn(0f, 1f) * 255).toInt()
                return Color.argb((a.coerceIn(0f, 1f) * 255).toInt(), to(r, if (day) 0.93f else 1f), to(g, if (day) 0.62f else 0.76f), to(b, if (day) 0.08f else 0.32f))
            }
            val lp = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE; strokeCap = Paint.Cap.ROUND; xfermode = light }
            val s = shape.seg
            for (i in s.indices step MindShape.SEG) {
                val a = m.toScreen(s[i].toDouble(), s[i + 1].toDouble(), s[i + 2].toDouble()); val b = m.toScreen(s[i + 3].toDouble(), s[i + 4].toDouble(), s[i + 5].toDouble()); val g = s[i + 12].toInt()
                lp.color = col(s[i + 6], s[i + 7], s[i + 8], if (g == 7) 0.22f else (0.2f + 0.22f * m.act[g]) * (if (g == 6) 1 - s[i + 10] * 0.5f else 1f), m.gold[g]); lp.strokeWidth = max(0.5f, (s[i + 13] * m.size * 0.013).toFloat())
                c.drawLine(a[0].toFloat(), a[1].toFloat(), b[0].toFloat(), b[1].toFloat(), lp)
            }
            val pp = Paint(Paint.ANTI_ALIAS_FLAG).apply { xfermode = light }; val p = shape.pts
            for (i in p.indices step MindShape.PT) {
                val q = m.toScreen(p[i].toDouble(), p[i + 1].toDouble(), p[i + 2].toDouble()); val kind = p[i + 9].toInt(); val g = p[i + 7].toInt()
                pp.color = col(p[i + 3], p[i + 4], p[i + 5], when (kind) { 3 -> 0.25f; 2 -> 0.9f; else -> 0.5f }, m.gold[g])
                c.drawCircle(q[0].toFloat(), q[1].toFloat(), max(0.45f, (p[i + 6] * m.size * 0.0052 * q[2]).toFloat()), pp)
            }
            // the glow: the picture so far, made small and laid back over itself
            if (!day) {
                val n = 7; val tiny = Bitmap.createScaledBitmap(Bitmap.createScaledBitmap(out, max(1, bw / 3), max(1, bh / 3), true), max(1, bw / (3 * n) * 3), max(1, bh / (3 * n) * 3), true)
                c.drawBitmap(tiny, null, RectF(0f, 0f, w / density, h / density), Paint(Paint.FILTER_BITMAP_FLAG).apply { xfermode = light; alpha = 200 })
            }
            // the star in the middle
            val o = m.toScreen(0.0, 0.0, 0.0); val x = o[0].toFloat(); val y = o[1].toFloat(); val r = (m.size * 1.15).toFloat(); val gold = state == MindState.NEEDS
            val stops = floatArrayOf(0f, 0.13f, 0.45f, 1f)
            val cols = if (day && gold) intArrayOf(Color.rgb(235, 155, 15), Color.argb(150, 246, 178, 50), Color.argb(50, 255, 200, 80), Color.argb(0, 255, 205, 90))
                else if (day) intArrayOf(Color.argb(225, 60, 44, 190), Color.argb(110, 80, 66, 210), Color.argb(26, 90, 80, 220), Color.argb(0, 90, 80, 220))
                else if (gold) intArrayOf(Color.WHITE, Color.argb(180, 255, 214, 140), Color.argb(40, 255, 190, 90), Color.argb(0, 255, 180, 90))
                else intArrayOf(Color.WHITE, Color.argb(180, 200, 210, 255), Color.argb(46, 120, 130, 255), Color.argb(0, 90, 100, 255))
            c.drawCircle(x, y, r, Paint(Paint.ANTI_ALIAS_FLAG).apply { shader = RadialGradient(x, y, r, cols, stops, Shader.TileMode.CLAMP); xfermode = light })
            // soft edges, as the graphics chip's last pass has them
            val fw = w / density; val fh = h / density; val on = Color.BLACK; val off = Color.TRANSPARENT
            c.drawRect(0f, 0f, fw, fh, Paint().apply {
                xfermode = PorterDuffXfermode(PorterDuff.Mode.DST_IN)
                shader = if (full) LinearGradient(0f, 0f, 0f, fh, intArrayOf(off, on, on, off), floatArrayOf(0f, 0.16f, 0.86f, 1f), Shader.TileMode.CLAMP)
                    else RadialGradient(fw / 2, fh / 2, min(fw, fh) / 2, intArrayOf(on, on, off), floatArrayOf(0f, 0.55f, 1f), Shader.TileMode.CLAMP)
            })
            return out
        }
    }
}
