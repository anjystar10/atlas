package com.anjy.atlas

import android.animation.ValueAnimator
import android.content.Context
import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Path
import android.graphics.RadialGradient
import android.graphics.RectF
import android.graphics.Shader
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.view.Gravity
import android.view.HapticFeedbackConstants
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.animation.PathInterpolator
import android.widget.FrameLayout
import android.widget.LinearLayout
import android.widget.TextView
import kotlin.math.PI
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.sin

// ------------------------------------------------------------------ layout that fits the phone

/** Side margin for the page: tighter on narrow phones, roomier on big ones; tablets get a centred column. */
internal fun MainActivity.gutterDp(): Int {
    val w = resources.displayMetrics.widthPixels / resources.displayMetrics.density
    return when {
        w >= 600 -> ((w - 560) / 2).toInt()
        w >= 400 -> 20
        w >= 360 -> 16
        else -> 12
    }
}

// ------------------------------------------------------------------ the glass Light / Dark switch

/**
 * A pill with a lens of glass resting on it. Light: the lens sits left over a glowing sun on a pale track.
 * Dark: it sits right over a moon on a black track. Tapping slides the lens across, stretching it like a drop
 * of water as it travels, while the sun closes into the moon and the words swap.
 */
class ThemeSwitch(context: Context, startDark: Boolean, private val label: Typeface) : View(context) {
    /** Called when the lens has landed, with the new state. */
    var onChange: (Boolean) -> Unit = {}
    var dark = startDark; private set
    private var t = if (startDark) 1f else 0f
    private var busy = false
    private val d0 = resources.displayMetrics.density
    /** Size: 1 is full size; smaller for a tighter spot. */
    var k = 1f; set(v) { field = v; requestLayout() }
    private val d get() = d0 * k
    private val p = Paint(Paint.ANTI_ALIAS_FLAG)
    private val s = Paint(Paint.ANTI_ALIAS_FLAG).apply { style = Paint.Style.STROKE }
    private val txt = Paint(Paint.ANTI_ALIAS_FLAG).apply { typeface = label; textAlign = Paint.Align.CENTER }
    private val r = RectF()
    private val path = Path()

    init {
        isClickable = true; isFocusable = true
        contentDescription = if (startDark) "Dark look on. Double tap for the light look." else "Light look on. Double tap for the dark look."
    }

    override fun onMeasure(w: Int, h: Int) = setMeasuredDimension((128 * d).toInt(), (64 * d).toInt())

    private fun mix(a: Int, b: Int, f: Float) = tint(a, b, f)

    override fun onDraw(c: Canvas) {
        val u = d; val cy = height / 2f
        val tl = 4 * u; val tr = width - 4 * u; val th = 40 * u
        // the track
        r.set(tl, cy - th / 2, tr, cy + th / 2)
        p.shader = LinearGradient(0f, r.top, 0f, r.bottom, mix(0xFFD6D6DA.toInt(), 0xFF2A2A2E.toInt(), t), mix(0xFFA8A8AE.toInt(), 0xFF141416.toInt(), t), Shader.TileMode.CLAMP)
        c.drawRoundRect(r, th / 2, th / 2, p); p.shader = null
        s.strokeWidth = u; s.shader = LinearGradient(0f, r.top, 0f, r.bottom, Color.argb((60 * (1 - t) + 14 * t).toInt(), 255, 255, 255), Color.argb(0, 255, 255, 255), Shader.TileMode.CLAMP)
        r.inset(u / 2, u / 2); c.drawRoundRect(r, th / 2, th / 2, s); s.shader = null
        // the words
        txt.textSize = 15 * u
        txt.color = Color.argb((255 * (1 - t) * (1 - t)).toInt(), 255, 255, 255)
        c.drawText("Light", tl + (tr - tl) * 0.66f, cy + 5.2f * u, txt)
        txt.color = Color.argb((235 * t * t).toInt(), 140, 140, 146)
        c.drawText("Dark", tl + (tr - tl) * 0.33f, cy + 5.2f * u, txt)
        // where the lens is, and how much it stretches while moving
        val kx = 32 * u + (width - 64 * u) * t
        val stretch = sin(PI * t).toFloat()
        val kw = 56 * u * (1 + 0.28f * stretch); val kh = 60 * u * (1 - 0.07f * stretch)
        // a soft light under the lens by day
        if (t < 1f) {
            p.shader = RadialGradient(kx, cy + 6 * u, kw * 0.9f, Color.argb((150 * (1 - t)).toInt(), 255, 255, 255), Color.argb(0, 255, 255, 255), Shader.TileMode.CLAMP)
            c.drawCircle(kx, cy + 6 * u, kw * 0.9f, p); p.shader = null
        }
        // the disc under the icon
        p.color = mix(Color.argb(46, 255, 255, 255), 0xFF0E0E10.toInt(), t)
        c.drawCircle(kx, cy, 17 * u, p)
        drawIcon(c, kx, cy, u)
        // the glass
        r.set(kx - kw / 2, cy - kh / 2, kx + kw / 2, cy + kh / 2)
        val rad = kw.coerceAtMost(kh) / 2
        p.shader = RadialGradient(kx - kw * 0.15f, cy - kh * 0.2f, kw * 0.8f, Color.argb(40, 255, 255, 255), Color.argb(6, 255, 255, 255), Shader.TileMode.CLAMP)
        c.drawRoundRect(r, rad, rad, p); p.shader = null
        s.strokeWidth = 1.1f * u
        s.shader = LinearGradient(0f, r.top, 0f, r.bottom, intArrayOf(Color.argb(150, 255, 255, 255), Color.argb(40, 255, 255, 255), Color.argb(110, 255, 255, 255)), floatArrayOf(0f, 0.55f, 1f), Shader.TileMode.CLAMP)
        c.drawRoundRect(r, rad, rad, s); s.shader = null
        // a bright edge along the top left and a smaller one at the bottom: light caught in the glass
        s.strokeWidth = 1.6f * u; s.strokeCap = Paint.Cap.ROUND; s.color = Color.argb(130, 255, 255, 255)
        r.inset(3 * u, 3 * u)
        c.drawArc(r, 200f, 55f, false, s)
        s.color = Color.argb(70, 255, 255, 255)
        c.drawArc(r, 60f, 40f, false, s)
    }

    /** The sun closing into the moon as [t] goes 0 → 1. */
    private fun drawIcon(c: Canvas, x: Float, y: Float, u: Float) {
        val ink = Color.WHITE
        p.color = ink
        p.setShadowLayer(7 * u, 0f, 0f, Color.argb(200, 255, 255, 255))
        val core = (4.6f + 3.2f * t) * u
        path.reset(); path.addCircle(x, y, core, Path.Direction.CW)
        if (t > 0f) {
            val off = (16f - 11.5f * t) * u
            val cut = Path().apply { addCircle(x + off * 0.72f, y - off * 0.62f, core * 0.88f, Path.Direction.CW) }
            path.op(cut, Path.Op.DIFFERENCE)
        }
        c.drawPath(path, p)
        // the rays shrink away
        val ray = 1f - (t * 1.8f).coerceAtMost(1f)
        if (ray > 0f) {
            s.color = Color.argb((255 * ray).toInt(), 255, 255, 255); s.strokeWidth = 1.8f * u; s.strokeCap = Paint.Cap.ROUND; s.shader = null
            for (i in 0 until 8) {
                val a = i * PI / 4
                val r0 = core + 2.6f * u; val r1 = r0 + 3.4f * u * ray
                c.drawLine(x + r0 * cos(a).toFloat(), y + r0 * sin(a).toFloat(), x + r1 * cos(a).toFloat(), y + r1 * sin(a).toFloat(), s)
            }
        }
        p.clearShadowLayer()
    }

    override fun onTouchEvent(e: MotionEvent): Boolean {
        when (e.actionMasked) {
            MotionEvent.ACTION_DOWN -> { animate().scaleX(0.96f).scaleY(0.96f).setDuration(90).start(); return true }
            MotionEvent.ACTION_UP -> { animate().scaleX(1f).scaleY(1f).setDuration(160).start(); if (e.x in 0f..width.toFloat() && e.y in 0f..height.toFloat()) performClick(); return true }
            MotionEvent.ACTION_CANCEL -> { animate().scaleX(1f).scaleY(1f).setDuration(160).start(); return true }
        }
        return super.onTouchEvent(e)
    }

    override fun performClick(): Boolean { super.performClick(); flip(); return true }

    fun flip() {
        if (busy) return
        busy = true; dark = !dark
        performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY)
        val from = t; val to = if (dark) 1f else 0f
        ValueAnimator.ofFloat(from, to).apply {
            duration = 560; interpolator = PathInterpolator(0.6f, 0f, 0.3f, 1f)
            addUpdateListener { t = it.animatedValue as Float; invalidate() }
            addListener(object : android.animation.AnimatorListenerAdapter() {
                override fun onAnimationEnd(a: android.animation.Animator) {
                    performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK); busy = false; onChange(dark)
                }
            })
            start()
        }
    }

    /** Centre of the lens, in this view's coordinates. */
    fun lensX() = 32 * d + (width - 64 * d) * t
}

/**
 * The look changes by redrawing the app, so the old look is photographed first and, once the new one is up,
 * a circle opening from the switch wipes the photo away.
 */
object ThemeSwap {
    var shot: Bitmap? = null
    var cx = 0f; var cy = 0f
    var tab = -1; var scrollY = 0
}

class RevealView(context: Context, private val bmp: Bitmap, private val cx: Float, private val cy: Float) : View(context) {
    private var radius = 0f
    private val hole = Path()
    fun play(onEnd: () -> Unit) {
        val far = max(max(hypot(cx, cy), hypot(width - cx, cy)), max(hypot(cx, height - cy), hypot(width - cx, height - cy)))
        ValueAnimator.ofFloat(0f, far).apply {
            duration = 720; interpolator = PathInterpolator(0.55f, 0f, 0.2f, 1f)
            addUpdateListener { radius = it.animatedValue as Float; invalidate() }
            addListener(object : android.animation.AnimatorListenerAdapter() { override fun onAnimationEnd(a: android.animation.Animator) { onEnd() } })
            start()
        }
    }
    override fun onDraw(c: Canvas) {
        hole.reset(); hole.addCircle(cx, cy, radius, Path.Direction.CW)
        c.save(); c.clipOutPath(hole); c.drawBitmap(bmp, 0f, 0f, null); c.restore()
    }
}

/**
 * Light ↔ Dark from the switch: the screen as it is now is photographed, the new look is drawn underneath in
 * place (no restart, no blink), and a circle opening from the lens wipes the photo away.
 */
internal fun MainActivity.swapTheme(toDark: Boolean, from: ThemeSwitch) {
    val decor = window.decorView as ViewGroup
    val loc = IntArray(2); from.getLocationInWindow(loc)
    val shot = try { Bitmap.createBitmap(decor.width, decor.height, Bitmap.Config.ARGB_8888).also { decor.draw(Canvas(it)) } } catch (e: Throwable) { null }
    Store.putString(this, "theme2", if (toDark) "dark" else "light")
    relook()
    if (shot == null || Prefs.reduceMotion(this)) { shot?.recycle(); return }
    val v = RevealView(this, shot, loc[0] + from.lensX(), loc[1] + from.height / 2f)
    decor.addView(v, ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT))
    v.post { v.play { decor.removeView(v); shot.recycle() } }
}

/** Kept for a look change that did restart the screen (none now); harmless if nothing is waiting. */
internal fun MainActivity.finishThemeSwap() {
    val b = ThemeSwap.shot ?: return
    ThemeSwap.shot = null; b.recycle()
}

// ------------------------------------------------------------------ the navigation bar

