package com.anjy.atlas

import android.app.Instrumentation
import android.media.AudioAttributes
import android.os.SystemClock
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import kotlin.math.PI
import kotlin.math.abs
import kotlin.math.sin

/** R35 on real Android: the pieces of a reply through one real AudioTrack, from a pretend voice that sends its sound a little at a time. */
object SpeakOnDevice {
    private const val RATE = 24_000
    private class Tone(val perLetter: Int, val first: Long) : Speaker.Make {
        override fun speak(text: String, before: String?, after: String?, sink: Speaker.Sink) {
            Thread.sleep(first); val all = RATE * perLetter / 1000 * text.length; var at = 0
            while (at < all && !sink.gone) { val n = minOf(2400, all - at); sink.sound(RATE, 0.86f, ByteArray(n * 2).also { b -> for (i in 0 until n) { val s = (sin(2 * PI * 220 * (at + i) / RATE) * 6000).toInt(); b[2 * i] = s.toByte(); b[2 * i + 1] = (s shr 8).toByte() } }); at += n; Thread.sleep(20) }
        }
    }
    private class Heard : Speaker.Tell {
        val over = CountDownLatch(1); val dones = AtomicInteger(); @Volatile var sound = 0L; @Volatile var gap = 0L; @Volatile var doneAt = 0L
        override fun sound() { if (sound == 0L) sound = SystemClock.uptimeMillis() }
        override fun gap(ms: Long) { gap = maxOf(gap, ms) }
        override fun done() { doneAt = SystemClock.uptimeMillis(); dones.incrementAndGet(); over.countDown() }
    }
    fun run(ins: Instrumentation, check: (String, Boolean, Any?) -> Unit) {
        val attrs = AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_ASSISTANT).setContentType(AudioAttributes.CONTENT_TYPE_SPEECH).build()
        // (longer than one piece may be, so there are always two, however slow this emulator is; its first sentence is no mere opener)
        val answer = "It is five past six in the evening here. The shop on the corner is open until nine, and the one by the station until ten. It should stay dry all the way there and back, so you can walk."
        val h = Heard(); val s = Speaker(SpeakKind.LAPTOP, { Plain.spoken(it) }, Tone(40, 80), SpeechOut(attrs), h); val t0 = SystemClock.uptimeMillis()
        for (n in 5..answer.length step 5) { s.feed(answer.take(n)); Thread.sleep(60) }; val wrote = SystemClock.uptimeMillis(); s.end(answer)
        val ended = h.over.await(30, TimeUnit.SECONDS); val plays = (Plain.spoken(answer).length - s.requests) * 40 / 0.86   // (the space between two pieces isn't sent)
        check("speech: the first sound while the reply is still being written", ended && h.sound in t0..wrote, "${h.sound - t0} ms, all written after ${wrote - t0}")
        check("speech: it lasts as long as it should, slowed, and ends once", h.dones.get() == 1 && abs(h.doneAt - h.sound - plays) < 600, "${h.doneAt - h.sound} ms for ${plays.toInt()}")
        check("speech: no gap between pieces", h.gap < 150 && s.requests >= 2, "${h.gap} ms, ${s.requests} pieces")
        val h2 = Heard(); val s2 = Speaker(SpeakKind.CLOUD, { it }, Tone(100, 20), SpeechOut(attrs), h2); s2.end("This one is stopped in the middle of what it says."); Thread.sleep(900)
        val t = SystemClock.uptimeMillis(); s2.stop(); val took = SystemClock.uptimeMillis() - t; Thread.sleep(600)
        check("speech: Stop is at once, and nothing follows it", h2.sound > 0 && took < 200 && h2.dones.get() == 0, "$took ms")
        // a phone with no key and no Daniel: the reply is on the screen only, and the talk goes on
        val ctx = ins.targetContext; val dones = AtomicInteger(); val over = CountDownLatch(1)
        if (Voice.engine(ctx) == null && LocalVoice.backup(ctx) == null) {
            Voice.speak(ctx, "Hello there.") { dones.incrementAndGet(); over.countDown() }; over.await(10, TimeUnit.SECONDS); Thread.sleep(500)
            check("no voice at all: it ends once, silent, never stuck", dones.get() == 1 && !Voice.busy && !Voice.speaking && Voice.lastSpoke == null, dones.get())
        } else check("no voice at all", false, "this phone has one: ${Voice.engine(ctx)}")
    }
}
