package com.anjy.atlas

import android.annotation.SuppressLint
import android.content.Context
import android.graphics.SurfaceTexture
import android.opengl.EGL14
import android.opengl.EGLConfig
import android.opengl.EGLContext
import android.opengl.EGLDisplay
import android.opengl.EGLExt
import android.opengl.EGLSurface
import android.opengl.GLES30
import android.os.Handler
import android.os.Looper
import android.util.Log
import android.view.TextureView
import android.view.View
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.cos
import kotlin.math.min
import kotlin.math.sin
import kotlin.math.sqrt

/** A picture drawn into, then read by the next step. */
private class Target(val tex: Int, val fbo: Int, val w: Int, val h: Int)

/**
 * The Atlas Mind on the graphics chip: OpenGL ES 3 on its own thread, drawing into a see-through [TextureView].
 * [MindView] owns it and switches to [MindStill] when the chip can't draw.
 *
 * Nothing is drawn while it can't be seen or the screen is off. How often it draws is [MindMotion.gapMs]; how sharp is
 * [Renderer.judge]: fewer pixels when frames are slow, and handing over when even those are.
 */
@SuppressLint("ViewConstructor")
internal class MindGl(context: Context, private val owner: MindView, private val onFailed: (String) -> Unit) : TextureView(context), TextureView.SurfaceTextureListener {
    private var thread: Renderer? = null
    private var shown = false
    /** Whether its first good frame has been shown. */
    val hasShown get() = shown

    init {
        isOpaque = false
        surfaceTextureListener = this
        // (no fading in from invisible: a fully transparent TextureView may never be given its surface)
    }

    /** Something changed that a Mind holding still, or one between two slow frames, has to show. */
    fun changed() { thread?.changed() }

    override fun onSurfaceTextureAvailable(st: SurfaceTexture, w: Int, h: Int) { thread = Renderer(st, w, h).also { it.start() }; updatePaused() }
    override fun onSurfaceTextureSizeChanged(st: SurfaceTexture, w: Int, h: Int) { thread?.resize(w, h) }
    override fun onSurfaceTextureDestroyed(st: SurfaceTexture): Boolean { thread?.finish(); thread = null; return true }
    override fun onSurfaceTextureUpdated(st: SurfaceTexture) {}

    override fun onVisibilityChanged(changedView: View, visibility: Int) { super.onVisibilityChanged(changedView, visibility); updatePaused() }
    override fun onWindowVisibilityChanged(visibility: Int) { super.onWindowVisibilityChanged(visibility); updatePaused() }
    // with the screen off nothing it draws is seen: it stops (the always-on Mind over other apps would otherwise keep
    // the chip working until its frames backed up)
    override fun onScreenStateChanged(screenState: Int) { super.onScreenStateChanged(screenState); updatePaused(screenState == SCREEN_STATE_ON) }
    fun updatePaused(screenOn: Boolean = MindView.screenOn(this)) { thread?.paused = !(isShown && windowVisibility == View.VISIBLE && screenOn && !owner.scrolledAway) }

    private inner class Renderer(private val st: SurfaceTexture, @Volatile private var w: Int, @Volatile private var h: Int) : Thread("atlas-mind-gl") {
        private val lock = Object()
        @Volatile private var running = true
        @Volatile var paused = false
            set(v) { field = v; wake() }
        @Volatile private var resized = false
        @Volatile private var drewStill = false
        private var display: EGLDisplay = EGL14.EGL_NO_DISPLAY
        private var ctx: EGLContext = EGL14.EGL_NO_CONTEXT
        private var surface: EGLSurface = EGL14.EGL_NO_SURFACE
        private var config: EGLConfig? = null
        private val main = Handler(Looper.getMainLooper())
        private var checked = false
        private var last = 0L
        /** Share of [sharp] it draws at; lowered if the chip is slow (the screen scales it up smoothly). */
        private var scale = 1f
        private var scaleApplied = 1f
        private var bw = 0; private var bh = 0
        private var frames = 0
        private var since = 0
        private val spent = LongArray(3); private var counted = 0
        private val recent = FloatArray(8)
        /** The last swap found the context lost; [rebuilds] counts how often it has been set up again. */
        private var lost = false
        private var rebuilds = 0
        private var swapWarned = false
        private var soft = false

        private inner class Prog(vs: String, fs: String) {
            val id = GLES30.glCreateProgram()
            private val at = HashMap<String, Int>()
            init {
                val a = compile(GLES30.GL_VERTEX_SHADER, vs); val b = compile(GLES30.GL_FRAGMENT_SHADER, fs)
                GLES30.glAttachShader(id, a); GLES30.glAttachShader(id, b); GLES30.glLinkProgram(id)
                val ok = IntArray(1); GLES30.glGetProgramiv(id, GLES30.GL_LINK_STATUS, ok, 0)
                check(ok[0] != 0) { "link: " + GLES30.glGetProgramInfoLog(id) }
                GLES30.glDeleteShader(a); GLES30.glDeleteShader(b)
            }
            operator fun get(n: String) = at.getOrPut(n) { GLES30.glGetUniformLocation(id, n) }
        }
        private var line: Prog? = null; private var point: Prog? = null; private var blur: Prog? = null; private var finish: Prog? = null
        private val vao = IntArray(3); private val buf = IntArray(3)
        private var targets: List<Target> = emptyList()
        private var format = GLES30.GL_RGBA8
        private var drawn: MindShape? = null

        fun wake() = synchronized(lock) { lock.notifyAll() }
        fun changed() { drewStill = false; wake() }
        fun resize(nw: Int, nh: Int) { w = nw; h = nh; resized = true; changed() }
        fun finish() { running = false; wake(); try { join(1500) } catch (_: InterruptedException) {} }

        override fun run() {
            try {
                setup()
                while (running) {
                    var waited = false
                    synchronized(lock) { while (running && (paused || (owner.still && drewStill))) { lock.wait(); waited = true } }
                    if (!running) break
                    // back on screen after a pause: the first frames may be slow while the chip wakes up, as at the start
                    if (waited) { frames = 0; recent.fill(0f); owner.wake() }
                    val still = owner.still
                    val wait = last + owner.gapMs() * 1_000_000L - System.nanoTime()
                    if (wait > 1_000_000L && !still) { synchronized(lock) { if (running && !paused) lock.wait(wait / 1_000_000L) }; continue }   // (a touch or a change needn't wait for it)
                    val now = System.nanoTime(); val dt = if (last == 0L) 0.0 else ((now - last) / 1e9).coerceAtMost(0.2); last = now
                    if (still) drewStill = true   // (set first: a change while it draws asks for one more)
                    // the first frame starts at how it looks, not from the dark
                    val before = if (soft) android.os.Debug.threadCpuTimeNanos() else 0L
                    owner.step(if (checked) dt else 0.0, still || !checked)
                    if (soft) spent[0] += android.os.Debug.threadCpuTimeNanos() - before
                    if (!draw()) {
                        // the chip lost its state (EGL_CONTEXT_LOST, after a power event): everything is set up again
                        if (lost && running && rebuilds++ < 3) {
                            lost = false; release(); fresh()
                            try { setup() } catch (t: Throwable) { Log.e(MindView.TAG, "setting up again", t); main.post { onFailed("lost graphics context (${t.message})") }; break }
                            continue
                        }
                        break
                    }
                }
            } catch (t: Throwable) {
                Log.e(MindView.TAG, "drawing", t)
                if (!checked) main.post { onFailed(t.message ?: t.javaClass.simpleName) }
            } finally { release() }
        }

        private fun setup() {
            display = EGL14.eglGetDisplay(EGL14.EGL_DEFAULT_DISPLAY)
            val ver = IntArray(2)
            check(EGL14.eglInitialize(display, ver, 0, ver, 1)) { "eglInitialize" }
            val attrs = intArrayOf(
                EGL14.EGL_RED_SIZE, 8, EGL14.EGL_GREEN_SIZE, 8, EGL14.EGL_BLUE_SIZE, 8, EGL14.EGL_ALPHA_SIZE, 8,
                EGL14.EGL_RENDERABLE_TYPE, EGLExt.EGL_OPENGL_ES3_BIT_KHR, EGL14.EGL_SURFACE_TYPE, EGL14.EGL_WINDOW_BIT, EGL14.EGL_NONE)
            val configs = arrayOfNulls<EGLConfig>(1); val n = IntArray(1)
            check(EGL14.eglChooseConfig(display, attrs, 0, configs, 0, 1, n, 0) && n[0] > 0) { "no 8-bit RGBA ES3 config" }
            ctx = EGL14.eglCreateContext(display, configs[0], EGL14.EGL_NO_CONTEXT, intArrayOf(EGL14.EGL_CONTEXT_CLIENT_VERSION, 3, EGL14.EGL_NONE), 0)
            check(ctx != EGL14.EGL_NO_CONTEXT) { "eglCreateContext ${EGL14.eglGetError()}" }
            config = configs[0]
            surface = EGL14.eglCreateWindowSurface(display, configs[0], st, intArrayOf(EGL14.EGL_NONE), 0)
            check(surface != EGL14.EGL_NO_SURFACE) { "eglCreateWindowSurface ${EGL14.eglGetError()}" }
            check(EGL14.eglMakeCurrent(display, surface, surface, ctx)) { "eglMakeCurrent" }
            EGL14.eglSwapInterval(display, 1)
            // a chip simulated in software (emulators, some broken drivers) would take seconds per frame and stall
            // the whole screen: never draw on one, show the still picture straight away
            val renderer = (GLES30.glGetString(GLES30.GL_RENDERER) ?: "") + " " + (GLES30.glGetString(GLES30.GL_VENDOR) ?: "")
            Log.i(MindView.TAG, "graphics chip: $renderer")
            DeviceProfiler.graphics = renderer.trim()
            soft = Store.getFlag(context, "soft_gpu_ok")   // only the test rig sets it (tools/deep/look.py), for its pictures
            if (!soft && MindView.isSoftware(renderer)) throw IllegalStateException("software graphics ($renderer)")
            // light adds up past full brightness before the last pass brings it back, so the pictures between need room for
            // it: 32 bits a pixel where the chip can draw that, else 64, else plain (the brightest parts then flatten a little)
            val ext = GLES30.glGetString(GLES30.GL_EXTENSIONS) ?: ""
            format = if ("GL_EXT_color_buffer_float" in ext) GLES30.GL_R11F_G11F_B10F else if ("GL_EXT_color_buffer_half_float" in ext) GLES30.GL_RGBA16F else GLES30.GL_RGBA8

            line = Prog(MindShaders.LINE_V, MindShaders.LINE_F); point = Prog(MindShaders.POINT_V, MindShaders.POINT_F)
            blur = Prog(MindShaders.WHOLE_V, MindShaders.BLUR_F); finish = Prog(MindShaders.WHOLE_V, MindShaders.FINISH)
            GLES30.glGenVertexArrays(3, vao, 0); GLES30.glGenBuffers(3, buf, 0)
            fun attr(loc: Int, n: Int, stride: Int, off: Int, each: Boolean) {
                GLES30.glEnableVertexAttribArray(loc); GLES30.glVertexAttribPointer(loc, n, GLES30.GL_FLOAT, false, stride * 4, off * 4)
                if (each) GLES30.glVertexAttribDivisor(loc, 1)
            }
            GLES30.glBindVertexArray(vao[0])
            GLES30.glBindBuffer(GLES30.GL_ARRAY_BUFFER, buf[0]); fill(floatArrayOf(0f, -1f, 0f, 1f, 1f, -1f, 1f, 1f)); attr(0, 2, 2, 0, false)
            GLES30.glBindBuffer(GLES30.GL_ARRAY_BUFFER, buf[1])
            attr(1, 3, MindShape.SEG, 0, true); attr(2, 3, MindShape.SEG, 3, true); attr(3, 3, MindShape.SEG, 6, true); attr(4, 4, MindShape.SEG, 9, true); attr(5, 2, MindShape.SEG, 13, true)
            GLES30.glBindVertexArray(vao[1]); GLES30.glBindBuffer(GLES30.GL_ARRAY_BUFFER, buf[2])
            attr(0, 3, MindShape.PT, 0, false); attr(1, 3, MindShape.PT, 3, false); attr(2, 4, MindShape.PT, 6, false)
            GLES30.glBindVertexArray(0)
        }

        private fun fill(a: FloatArray) {
            val b = ByteBuffer.allocateDirect(a.size * 4).order(ByteOrder.nativeOrder()).asFloatBuffer().put(a); b.position(0)
            GLES30.glBufferData(GLES30.GL_ARRAY_BUFFER, a.size * 4, b, GLES30.GL_STATIC_DRAW)
        }

        private fun compile(type: Int, src: String): Int {
            val s = GLES30.glCreateShader(type)
            GLES30.glShaderSource(s, src); GLES30.glCompileShader(s)
            val ok = IntArray(1); GLES30.glGetShaderiv(s, GLES30.GL_COMPILE_STATUS, ok, 0)
            check(ok[0] != 0) { "compile: " + GLES30.glGetShaderInfoLog(s) }
            return s
        }

        private fun target(w: Int, h: Int): Target {
            val t = IntArray(1); val f = IntArray(1)
            GLES30.glGenTextures(1, t, 0); GLES30.glGenFramebuffers(1, f, 0); GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, t[0])
            GLES30.glTexStorage2D(GLES30.GL_TEXTURE_2D, 1, format, w, h)
            for ((k, v) in listOf(GLES30.GL_TEXTURE_MIN_FILTER to GLES30.GL_LINEAR, GLES30.GL_TEXTURE_MAG_FILTER to GLES30.GL_LINEAR,
                GLES30.GL_TEXTURE_WRAP_S to GLES30.GL_CLAMP_TO_EDGE, GLES30.GL_TEXTURE_WRAP_T to GLES30.GL_CLAMP_TO_EDGE)) GLES30.glTexParameteri(GLES30.GL_TEXTURE_2D, k, v)
            GLES30.glBindFramebuffer(GLES30.GL_FRAMEBUFFER, f[0])
            GLES30.glFramebufferTexture2D(GLES30.GL_FRAMEBUFFER, GLES30.GL_COLOR_ATTACHMENT0, GLES30.GL_TEXTURE_2D, t[0], 0)
            check(GLES30.glCheckFramebufferStatus(GLES30.GL_FRAMEBUFFER) == GLES30.GL_FRAMEBUFFER_COMPLETE) { "framebuffer" }
            return Target(t[0], f[0], w, h)
        }
        private fun dropTargets() { targets.forEach { GLES30.glDeleteTextures(1, intArrayOf(it.tex), 0); GLES30.glDeleteFramebuffers(1, intArrayOf(it.fbo), 0) }; targets = emptyList() }

        /** Draws one frame; false if the surface is gone. */
        private fun draw(): Boolean {
            if (w <= 0 || h <= 0) return true
            if (resized || scale != scaleApplied || bw == 0) { resized = false; applySize() }
            val started = System.nanoTime()
            val sh = owner.shape
            if (sh !== drawn) {
                drawn = sh
                GLES30.glBindBuffer(GLES30.GL_ARRAY_BUFFER, buf[1]); fill(sh.seg); GLES30.glBindBuffer(GLES30.GL_ARRAY_BUFFER, buf[2]); fill(sh.pts)
            }
            val cpu = if (soft) android.os.Debug.threadCpuTimeNanos() else 0L
            synchronized(owner.motion) { paint(sh, owner.motion) }
            val drew = if (soft) android.os.Debug.threadCpuTimeNanos() else 0L
            if (!checked) {
                // look at the first frame before showing it: a broken driver gives black, nothing, or an error
                val problem = inspect()
                if (problem != null) { main.post { onFailed(problem) }; running = false; return false }
                checked = true
                main.post { shown = true }
            }
            // Timing a frame means waiting until the chip has finished it. That is only done for the first ones after a start
            // and one in ten from then on: the rest are handed over, and the processor sleeps.
            if (frames < 16 || ++since >= 10) { since = 0; GLES30.glFinish(); if (!judge((System.nanoTime() - started) / 1e6f)) return false }
            if (!EGL14.eglSwapBuffers(display, surface)) {
                val err = EGL14.eglGetError()
                if (err == EGL14.EGL_BAD_SURFACE || err == EGL14.EGL_BAD_NATIVE_WINDOW) return false
                // a lost context never comes back by itself: every later frame would fail too (and log, many times a second)
                if (err == EGL14.EGL_CONTEXT_LOST) { Log.w(MindView.TAG, "graphics context lost; setting up again"); lost = true; return false }
                if (!swapWarned) { swapWarned = true; Log.w(MindView.TAG, "swap failed: $err") }
            }
            if (soft) {
                // the test rig's: Atlas's own arithmetic, handing the drawing over, and waiting for the (pretended) chip
                spent[1] += drew - cpu; spent[2] += android.os.Debug.threadCpuTimeNanos() - drew
                if (++counted == 200) { Log.i(MindView.TAG, "cost of a frame, ms of processor: moving %.2f, drawing %.2f, waiting %.2f".format(spent[0] / 2e8, spent[1] / 2e8, spent[2] / 2e8)); spent.fill(0); counted = 0 }
            }
            owner.drawnFrame()
            return true
        }

        private fun paint(sh: MindShape, m: MindMotion) {
            val k = bw / (w / density())   // picture points in one dp
            val t = m.time; val (scene, a, b) = targets; val c = targets[3]; val d = targets[4]
            val sw = doubleArrayOf(cos(t * 0.9), sin(t * 0.55) * 0.6, sin(t * 0.9) * 0.5 + 0.45); val l = sqrt(sw[0] * sw[0] + sw[1] * sw[1] + sw[2] * sw[2])
            fun common(p: Prog) {
                GLES30.glUseProgram(p.id); GLES30.glUniform2f(p["uRes"], bw.toFloat(), bh.toFloat()); GLES30.glUniform2f(p["uC"], (m.cx * k).toFloat(), (m.cy * k).toFloat())
                GLES30.glUniform2f(p["uStretch"], m.sx.toFloat(), m.sy.toFloat()); GLES30.glUniform1f(p["uS"], (m.size * k).toFloat()); GLES30.glUniform1f(p["uT"], t.toFloat())
                GLES30.glUniform1f(p["uLevel"], m.level.toFloat()); GLES30.glUniform1f(p["uFlare"], m.flare.toFloat()); GLES30.glUniformMatrix3fv(p["uR"], 1, false, m.turn, 0)
                GLES30.glUniform3f(p["uF"], m.focus[0].toFloat(), m.focus[1].toFloat(), m.focus[2].toFloat())
                GLES30.glUniform3f(p["uSweep"], (sw[0] / l).toFloat(), (sw[1] / l).toFloat(), (sw[2] / l).toFloat())
                GLES30.glUniform1fv(p["uA"], 8, m.act, 0); GLES30.glUniform1fv(p["uG"], 8, m.gold, 0)
            }
            GLES30.glDisable(GLES30.GL_DEPTH_TEST); GLES30.glBindFramebuffer(GLES30.GL_FRAMEBUFFER, scene.fbo); GLES30.glViewport(0, 0, bw, bh)
            GLES30.glClearColor(0f, 0f, 0f, 1f); GLES30.glClear(GLES30.GL_COLOR_BUFFER_BIT); GLES30.glEnable(GLES30.GL_BLEND); GLES30.glBlendFunc(GLES30.GL_ONE, GLES30.GL_ONE)
            common(line!!); GLES30.glBindVertexArray(vao[0]); GLES30.glDrawArraysInstanced(GLES30.GL_TRIANGLE_STRIP, 0, 4, sh.lines)
            common(point!!); GLES30.glBindVertexArray(vao[1]); GLES30.glDrawArrays(GLES30.GL_POINTS, 0, sh.points)
            GLES30.glDisable(GLES30.GL_BLEND); GLES30.glBindVertexArray(vao[2])
            val bl = blur!!; GLES30.glUseProgram(bl.id); GLES30.glActiveTexture(GLES30.GL_TEXTURE0); GLES30.glUniform1i(bl["s"], 0)
            fun pass(from: Target, to: Target, x: Float, y: Float) {
                GLES30.glBindFramebuffer(GLES30.GL_FRAMEBUFFER, to.fbo); GLES30.glViewport(0, 0, to.w, to.h)
                // everything in it is drawn over: the chip needn't fetch what was there
                GLES30.glInvalidateFramebuffer(GLES30.GL_FRAMEBUFFER, 1, intArrayOf(GLES30.GL_COLOR_ATTACHMENT0), 0)
                GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, from.tex); GLES30.glUniform2f(bl["d"], x / to.w, y / to.h); GLES30.glDrawArrays(GLES30.GL_TRIANGLES, 0, 3)
            }
            pass(scene, a, 1.2f, 0f); pass(a, b, 0f, 1.2f); pass(b, c, 1.3f, 0f); pass(c, d, 0f, 1.3f); pass(d, c, 2.2f, 0f); pass(c, d, 0f, 2.2f)
            GLES30.glBindFramebuffer(GLES30.GL_FRAMEBUFFER, 0); GLES30.glViewport(0, 0, bw, bh)
            GLES30.glClearColor(0f, 0f, 0f, 0f); GLES30.glClear(GLES30.GL_COLOR_BUFFER_BIT)
            val f = finish!!; GLES30.glUseProgram(f.id)
            listOf("s" to scene, "b1" to b, "b2" to d).forEachIndexed { i, (n, x) -> GLES30.glActiveTexture(GLES30.GL_TEXTURE0 + i); GLES30.glBindTexture(GLES30.GL_TEXTURE_2D, x.tex); GLES30.glUniform1i(f[n], i) }
            GLES30.glActiveTexture(GLES30.GL_TEXTURE0)
            val o = m.toScreen(0.0, 0.0, 0.0)
            GLES30.glUniform2f(f["uRes"], bw.toFloat(), bh.toFloat()); GLES30.glUniform2f(f["uC"], (m.cx * k).toFloat(), (m.cy * k).toFloat())
            GLES30.glUniform2f(f["uOff"], ((o[0] - m.cx) * k).toFloat(), ((o[1] - m.cy) * k).toFloat()); GLES30.glUniform1f(f["uS"], (m.size * k).toFloat())
            GLES30.glUniform1f(f["uE"], m.glow.toFloat()); GLES30.glUniform1f(f["uTurn"], (sin(t * 0.13) * 0.12).toFloat())
            GLES30.glUniform3f(f["uLead"], m.lead[0].toFloat(), m.lead[1].toFloat(), m.lead[2].toFloat())
            GLES30.glUniform1f(f["uLight"], if (owner.day) 1f else 0f); GLES30.glUniform1f(f["uFade"], if (owner.full) 2f else 1f); GLES30.glUniform1f(f["uWarm"], (m.gold[6] / 0.9f).coerceIn(0f, 1f))
            GLES30.glDrawArrays(GLES30.GL_TRIANGLES, 0, 3)
        }

        private fun density() = resources.displayMetrics.density

        /** The picture's size: at most two points a dp (sharper costs more than it shows: it is all glow), times [scale]. */
        private fun applySize() {
            val s = min(1f, 2f / density()) * scale
            val nw = (w * s).toInt().coerceAtLeast(16); val nh = (h * s).toInt().coerceAtLeast(16)
            if (nw != bw || nh != bh) {
                bw = nw; bh = nh
                st.setDefaultBufferSize(bw, bh)
                EGL14.eglMakeCurrent(display, EGL14.EGL_NO_SURFACE, EGL14.EGL_NO_SURFACE, EGL14.EGL_NO_CONTEXT)
                if (surface != EGL14.EGL_NO_SURFACE) EGL14.eglDestroySurface(display, surface)
                surface = EGL14.eglCreateWindowSurface(display, config, st, intArrayOf(EGL14.EGL_NONE), 0)
                check(surface != EGL14.EGL_NO_SURFACE) { "eglCreateWindowSurface ${EGL14.eglGetError()}" }
                check(EGL14.eglMakeCurrent(display, surface, surface, ctx)) { "eglMakeCurrent" }
                dropTargets()
                val near = if (owner.full) 3 else 2; val far = near * 3
                fun part(n: Int) = target((bw / n).coerceAtLeast(1), (bh / n).coerceAtLeast(1))
                targets = listOf(target(bw, bh), part(near), part(near), part(far), part(far))
            }
            scaleApplied = scale
        }

        /**
         * Keeps the Mind from ever hogging the graphics chip (that would stall the whole screen). A phone's chip draws a
         * frame in a few milliseconds; if frames take far longer, it draws at lower sharpness, and if that is still
         * slow, hands over to the still picture. False when it has handed over.
         */
        private fun judge(ms: Float): Boolean {
            if (soft) return true
            val n = frames++
            recent[n % recent.size] = ms
            val avg = if (n + 1 >= recent.size) recent.average().toFloat() else 0f
            if (!MindView.tooSlow(n, ms, avg)) return true
            Log.w(MindView.TAG, "frame took ${"%.1f".format(ms)} ms (average ${"%.1f".format(avg)}) at ${(scale * 100).toInt()}% sharpness")
            frames = 0; recent.fill(0f)
            scale = MindView.lower(scale)
            if (scale == 0f) { running = false; main.post { onFailed("too slow to draw (${"%.0f".format(ms)} ms a frame)") }; return false }
            return true
        }

        /** The middle row of the frame must hold the bright core; a corner must be clear. */
        private fun inspect(): String? {
            GLES30.glFinish()
            val glErr = GLES30.glGetError()
            if (glErr != GLES30.GL_NO_ERROR) return "GL error $glErr"
            val row = ByteBuffer.allocateDirect(bw * 4).order(ByteOrder.nativeOrder())
            GLES30.glReadPixels(0, bh / 2, bw, 1, GLES30.GL_RGBA, GLES30.GL_UNSIGNED_BYTE, row)
            var maxA = 0; var maxB = 0
            for (x in 0 until bw) { maxB = maxOf(maxB, row.get(x * 4 + 2).toInt() and 0xFF); maxA = maxOf(maxA, row.get(x * 4 + 3).toInt() and 0xFF) }
            val corner = ByteBuffer.allocateDirect(4).order(ByteOrder.nativeOrder())
            GLES30.glReadPixels(0, 0, 1, 1, GLES30.GL_RGBA, GLES30.GL_UNSIGNED_BYTE, corner)
            val cornerA = corner.get(3).toInt() and 0xFF
            return when {
                maxA < 90 -> "nothing drawn (alpha $maxA)"
                maxB < 50 -> "drew a shape with no light (blue $maxB)"
                cornerA > 40 -> "drew a filled square (corner alpha $cornerA)"
                else -> null
            }
        }

        /** After [release]: nothing is held, so [setup] starts from scratch. */
        private fun fresh() {
            display = EGL14.EGL_NO_DISPLAY; ctx = EGL14.EGL_NO_CONTEXT; surface = EGL14.EGL_NO_SURFACE
            targets = emptyList(); drawn = null; bw = 0; bh = 0; frames = 0; recent.fill(0f); drewStill = false
        }

        /** (Ending the context also frees its programs, buffers and pictures.) */
        private fun release() {
            try {
                if (display != EGL14.EGL_NO_DISPLAY) {
                    EGL14.eglMakeCurrent(display, EGL14.EGL_NO_SURFACE, EGL14.EGL_NO_SURFACE, EGL14.EGL_NO_CONTEXT)
                    if (surface != EGL14.EGL_NO_SURFACE) EGL14.eglDestroySurface(display, surface)
                    if (ctx != EGL14.EGL_NO_CONTEXT) EGL14.eglDestroyContext(display, ctx)
                    EGL14.eglReleaseThread()
                }
            } catch (t: Throwable) { Log.w(MindView.TAG, "release", t) }
        }
    }
}
