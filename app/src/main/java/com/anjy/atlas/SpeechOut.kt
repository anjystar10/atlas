package com.anjy.atlas

import android.media.AudioAttributes
import android.media.AudioFormat
import android.media.AudioTrack
import android.util.Log

/**
 * The loudspeaker for a spoken reply: one open line that the pieces of the reply are written into one after another, so
 * there is no player to start between two of them. The speed keeps the pitch, as the player did.
 */
internal class SpeechOut(private val attrs: AudioAttributes) : Speaker.Out {
    private val lock = Object()
    private var track: AudioTrack? = null
    private var rate = 0; private var speed = 1f; private var written = 0L
    private var stopped = false; private var writing = false

    private fun open(r: Int, s: Float) {
        val min = AudioTrack.getMinBufferSize(r, AudioFormat.CHANNEL_OUT_MONO, AudioFormat.ENCODING_PCM_16BIT)
        val t = AudioTrack.Builder().setAudioAttributes(attrs)
            .setAudioFormat(AudioFormat.Builder().setSampleRate(r).setChannelMask(AudioFormat.CHANNEL_OUT_MONO).setEncoding(AudioFormat.ENCODING_PCM_16BIT).build())
            .setBufferSizeInBytes(maxOf(min, r))   // half a second
            .setTransferMode(AudioTrack.MODE_STREAM).build()
        try {
            t.setStartThresholdInFrames(minOf(t.bufferSizeInFrames, maxOf(1, r / 10)))   // it starts with the first tenth of a second, not when the half is full
            if (s != 1f) try { t.playbackParams = t.playbackParams.setSpeed(s) } catch (e: Exception) { Log.w("AtlasVoice", "speed", e) }
            t.play()
        } catch (e: Exception) { t.release(); throw e }
        track = t; rate = r; speed = s; written = 0
    }

    override fun play(rate: Int, speed: Float, pcm: ByteArray) {
        if (synchronized(lock) { track != null && (rate != this.rate || speed != this.speed) }) drain()
        var at = 0; var again = false
        while (at < pcm.size) {
            val t = synchronized(lock) { if (stopped) return; if (track == null) open(rate, speed); writing = true; track!! }
            val n = try { t.write(pcm, at, pcm.size - at, AudioTrack.WRITE_BLOCKING) } finally { synchronized(lock) { writing = false; if (stopped) close() } }
            synchronized(lock) {
                if (stopped) return
                if (n > 0) { at += n; written += n / 2; again = false }
                else { close(); if (again) throw IllegalStateException("the sound stopped ($n)"); again = true }   // the way out changed (headphones): opened afresh once
            }
        }
    }
    private fun close() { track?.let { try { it.release() } catch (_: Exception) {} }; track = null; written = 0 }

    override fun leftMs(): Long = synchronized(lock) {
        val t = track ?: return 0
        ((written - (t.playbackHeadPosition.toLong() and 0xffffffffL)).coerceAtLeast(0) * 1000 / rate / speed).toLong()
    }
    override fun drain() = synchronized(lock) {
        val t = track ?: return
        val end = System.nanoTime() / 1_000_000 + leftMs() + TAIL_MS
        try { t.stop() } catch (_: Exception) {}   // what it holds is still played
        while (!stopped) { val left = end - System.nanoTime() / 1_000_000; if (left <= 0) break; lock.wait(left) }
        close()
    }
    override fun stop() = synchronized(lock) {
        stopped = true; lock.notifyAll()
        track?.let { try { it.pause(); it.flush() } catch (_: Exception) {} }
        if (!writing) close()
    }
    private companion object { const val TAIL_MS = 60L }
}
