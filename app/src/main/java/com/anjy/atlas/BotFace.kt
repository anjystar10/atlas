package com.anjy.atlas

import android.graphics.Canvas
import android.graphics.Color
import android.graphics.ColorFilter
import android.graphics.LinearGradient
import android.graphics.Paint
import android.graphics.Path
import android.graphics.PixelFormat
import android.graphics.RectF
import android.graphics.Shader
import android.graphics.drawable.Drawable

/**
 * Who is talking, in a group chat or at the top of a bot's page: a small tile of glass, never a ball. Atlas's has the
 * star from the middle of the Atlas Mind; a bot's is [tint]ed and its icon or first letter goes on top (a TextView's text).
 */
class BotFace(private val atlas: Boolean, private val tint: Int) : Drawable() {
    private val p = Paint(Paint.ANTI_ALIAS_FLAG)
    private val r = RectF()
    private val star = Path()
    override fun draw(c: Canvas) {
        r.set(bounds); val s = minOf(r.width(), r.height()); val round = s * 0.3f
        p.style = Paint.Style.FILL; p.shader = LinearGradient(r.left, r.top, r.right, r.bottom, withAlpha(tint, 84), withAlpha(tint, 26), Shader.TileMode.CLAMP)
        c.drawRoundRect(r, round, round, p); p.shader = null
        p.style = Paint.Style.STROKE; p.strokeWidth = s * 0.024f; p.color = withAlpha(Color.WHITE, 46)
        r.inset(p.strokeWidth / 2, p.strokeWidth / 2); c.drawRoundRect(r, round, round, p)
        if (!atlas) return
        val x = r.centerX(); val y = r.centerY(); val far = s * 0.34f; val near = s * 0.05f
        star.reset(); star.moveTo(x, y - far)
        star.quadTo(x + near, y - near, x + far, y); star.quadTo(x + near, y + near, x, y + far); star.quadTo(x - near, y + near, x - far, y); star.quadTo(x - near, y - near, x, y - far); star.close()
        p.style = Paint.Style.FILL; p.color = Color.WHITE; c.drawPath(star, p)
    }
    override fun setAlpha(a: Int) {}
    override fun setColorFilter(cf: ColorFilter?) {}
    @Deprecated("Deprecated in Java") override fun getOpacity() = PixelFormat.TRANSLUCENT
}
