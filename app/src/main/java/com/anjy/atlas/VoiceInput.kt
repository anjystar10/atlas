package com.anjy.atlas

import android.Manifest
import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Bundle
import android.speech.RecognitionListener
import android.speech.RecognizerIntent
import android.speech.SpeechRecognizer

/** Something that listens for one thing said. */
interface Hearing {
    fun start()
    /** Stop listening and use what was heard so far. */
    fun finish()
    fun cancel()
}

/**
 * Listens for one thing said, using the phone's speech recognition, without Google's pop-up: Atlas shows its
 * own listening screen and gets the words as they come. It never leaves the screen stuck on "Listening": a
 * recogniser that doesn't start, hiccups, or never answers is tried again once and then reported.
 */
class VoiceInput(
    private val ctx: Context,
    private val onPartial: (String) -> Unit,
    private val onLevel: (Float) -> Unit,
    private val onDone: (String?) -> Unit,
    private val onError: (String) -> Unit
) : Hearing {
    private var sr: SpeechRecognizer? = null
    private var finished = false
    private val main = android.os.Handler(android.os.Looper.getMainLooper())
    private var lastPartial = ""
    private var tries = 0
    private var startedAt = 0L
    private var ready = false

    companion object {
        fun allowed(ctx: Context) = ctx.checkSelfPermission(Manifest.permission.RECORD_AUDIO) == PackageManager.PERMISSION_GRANTED
    }

    // the recogniser didn't start, or took the sound and never answered
    private val notReady = Runnable { if (!finished && !ready) again("The microphone didn't start. Try again.") }
    private val noAnswer = Runnable { if (!finished) deliver(lastPartial.ifBlank { null }) }
    /** Ten minutes, as with a speech model ([HearLong]); the phone's own recogniser may stop sooner, at a pause it picks. */
    private val tooLong = Runnable { if (!finished) finish() }

    private fun clearTimers() { main.removeCallbacks(notReady); main.removeCallbacks(noAnswer); main.removeCallbacks(tooLong) }
    private fun drop() {
        try { sr?.cancel() } catch (_: Exception) {}
        try { sr?.destroy() } catch (_: Exception) {}
        sr = null
    }
    /** [trust]: how sure the recogniser was; words it never finished with (a cut-off, an error) are unsure. */
    private fun deliver(text: String?, trust: HearSure.Trust = HearSure.Trust.UNSURE) {
        if (finished) return
        finished = true; clearTimers(); onLevel(0f)
        val t = Speech.fixHeard(text)
        if (t.isNotBlank()) Hear.note(t, Hear.lastLanguage, trust == HearSure.Trust.UNSURE, trust)
        onDone(t.ifBlank { null })
        main.post { drop() }
    }
    private fun fail(msg: String) {
        if (finished) return
        finished = true; clearTimers(); onLevel(0f)
        onError(msg)
        main.post { drop() }
    }
    /** One more go with a fresh recogniser (they sometimes fail the first time after another app used the microphone). */
    private fun again(msg: String) {
        if (finished) return
        if (tries >= 2 || lastPartial.isNotBlank()) { if (lastPartial.isNotBlank()) deliver(lastPartial) else fail(msg); return }
        clearTimers(); drop()
        main.postDelayed({ if (!finished) begin() }, 350)
    }

    override fun start() {
        if (!allowed(ctx)) { onError("Atlas needs the microphone. Allow it and try again."); return }
        if (!SpeechRecognizer.isRecognitionAvailable(ctx)) { onError("This phone has no speech recognition installed."); return }
        begin()
    }

    private fun begin() {
        tries++
        ready = false
        startedAt = android.os.SystemClock.elapsedRealtime()
        val r = try { SpeechRecognizer.createSpeechRecognizer(ctx) } catch (e: Exception) { fail("Speech recognition isn't available: ${e.message}"); return }
        sr = r
        r.setRecognitionListener(object : RecognitionListener {
            private fun mine() = sr === r && !finished
            override fun onReadyForSpeech(params: Bundle?) { if (mine()) { ready = true; main.removeCallbacks(notReady); onPartial(HearLong.LISTENING) } }
            override fun onBeginningOfSpeech() { if (mine()) { ready = true; main.removeCallbacks(notReady) } }
            override fun onRmsChanged(rmsdB: Float) { if (mine()) onLevel(((rmsdB + 2f) / 12f).coerceIn(0f, 1f)) }
            override fun onBufferReceived(buffer: ByteArray?) {}
            override fun onEndOfSpeech() { if (mine()) { onLevel(0f); main.removeCallbacks(noAnswer); main.postDelayed(noAnswer, 8000) } }
            override fun onError(error: Int) {
                if (!mine()) return
                val quick = android.os.SystemClock.elapsedRealtime() - startedAt < 1500
                when (error) {
                    SpeechRecognizer.ERROR_NO_MATCH, SpeechRecognizer.ERROR_SPEECH_TIMEOUT ->
                        // some phones answer "nothing heard" the instant listening starts: that's a hiccup, not silence
                        if (quick && lastPartial.isBlank() && tries < 2) again("I didn't catch that.") else deliver(lastPartial.ifBlank { null })
                    SpeechRecognizer.ERROR_INSUFFICIENT_PERMISSIONS -> fail("Atlas needs the microphone. Allow it in Me.")
                    SpeechRecognizer.ERROR_NETWORK, SpeechRecognizer.ERROR_NETWORK_TIMEOUT, SpeechRecognizer.ERROR_SERVER ->
                        if (lastPartial.isNotBlank()) deliver(lastPartial) else fail("Speech recognition needs the internet on this phone.")
                    SpeechRecognizer.ERROR_RECOGNIZER_BUSY -> again("The microphone is busy. Try again in a moment.")
                    SpeechRecognizer.ERROR_CLIENT, 11 /* server disconnected */ -> again("Speech recognition stopped. Try again.")
                    SpeechRecognizer.ERROR_AUDIO -> again("The microphone isn't working right now.")
                    12, 13 /* language not supported / unavailable */ -> fail("The phone's speech recognition doesn't have this language ready.")
                    else -> again("Speech recognition failed (error $error).")
                }
            }
            override fun onResults(results: Bundle?) {
                if (!mine()) return
                val best = results?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)?.firstOrNull()?.takeIf { it.isNotBlank() }
                if (best == null) deliver(lastPartial) else deliver(best, HearSure.phoneTrust(results.getFloatArray(SpeechRecognizer.CONFIDENCE_SCORES)?.firstOrNull()))
            }
            override fun onPartialResults(partial: Bundle?) {
                if (!mine()) return
                partial?.getStringArrayList(SpeechRecognizer.RESULTS_RECOGNITION)?.firstOrNull()?.takeIf { it.isNotBlank() }?.let { lastPartial = it; onPartial(it) }
            }
            override fun onEvent(eventType: Int, params: Bundle?) {}
        })
        val i = Intent(RecognizerIntent.ACTION_RECOGNIZE_SPEECH)
            .putExtra(RecognizerIntent.EXTRA_LANGUAGE_MODEL, RecognizerIntent.LANGUAGE_MODEL_FREE_FORM)
            .putExtra(RecognizerIntent.EXTRA_PARTIAL_RESULTS, true)
            .putExtra(RecognizerIntent.EXTRA_MAX_RESULTS, 1)
            .putExtra(RecognizerIntent.EXTRA_CALLING_PACKAGE, ctx.packageName)
            // a pause for breath shouldn't end the sentence (phones that honour these wait a little longer)
            // (as long as this person needs: their learned pace, or longer with "Give Me Time to Finish")
            .putExtra(RecognizerIntent.EXTRA_SPEECH_INPUT_COMPLETE_SILENCE_LENGTH_MILLIS, maxOf(1500L, Hear.endSilenceMs(ctx).toLong()))
            .putExtra(RecognizerIntent.EXTRA_SPEECH_INPUT_POSSIBLY_COMPLETE_SILENCE_LENGTH_MILLIS, maxOf(1500L, Hear.endSilenceMs(ctx).toLong()))
        Hear.language(ctx)?.let { i.putExtra(RecognizerIntent.EXTRA_LANGUAGE, it) }
        try {
            r.startListening(i)
            main.postDelayed(notReady, 5000)
            main.removeCallbacks(tooLong); main.postDelayed(tooLong, HearLong.LONGEST_MS.toLong())
        } catch (e: Exception) { fail("Couldn't start listening: ${e.message}") }
    }

    /** Stop listening and use what was heard so far. */
    override fun finish() {
        if (finished) return
        try { sr?.stopListening() } catch (_: Exception) {}
        main.removeCallbacks(noAnswer); main.postDelayed(noAnswer, 6000)
    }

    override fun cancel() {
        finished = true
        clearTimers()
        drop()
    }
}
