package com.anjy.atlas

import ai.onnxruntime.OnnxTensor
import ai.onnxruntime.OrtEnvironment
import ai.onnxruntime.OrtSession
import android.app.Service
import android.content.Intent
import android.os.Bundle
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.Message
import android.os.Messenger
import android.os.Process
import android.util.Log
import org.json.JSONObject
import java.io.File
import java.nio.ByteBuffer
import java.nio.ByteOrder
import java.nio.FloatBuffer
import java.nio.LongBuffer
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicInteger

/**
 * A voice that runs on the phone runs here, in a process of its own (":voice"): if it fails or the phone runs out of memory only this
 * stops, and another voice carries on. Closing it gives all its memory back at once. It is only up while Atlas speaks or is about to
 * (LocalVoice decides). It has no network code and reads nothing but the voice's own files.
 */
class VoiceService : Service() {
    /** One voice, loaded: letters in, sound out. */
    private class Loaded(val id: String, val rate: Int, val words: VoicePhonemes, val session: OrtSession, val british: Boolean, val style: FloatArray?, val ids: Map<String, Long>, val scales: FloatArray)

    private val work = Executors.newSingleThreadExecutor { Thread(it, "atlas-voice") }
    private var voice: Loaded? = null
    private class Damaged(val file: File) : IllegalStateException("one of its files is damaged")
    private val checked = HashSet<File>()
    /** Everything up to this request is called off. */
    private val dropped = AtomicInteger(0)
    @Volatile private var running: OrtSession.RunOptions? = null
    private val lock = Any()

    private val messenger = Messenger(Handler(Looper.getMainLooper()) { m -> handle(Message.obtain(m)); true })
    override fun onBind(intent: Intent?): IBinder = messenger.binder
    override fun onDestroy() { super.onDestroy(); Process.killProcess(Process.myPid()) }   // (nothing here needs putting away, and this frees it all)

    private fun handle(m: Message) {
        val to = m.replyTo; val id = m.arg1; val d = m.data
        when (m.what) {
            CANCEL -> { dropped.set(maxOf(id, dropped.get())); synchronized(lock) { try { running?.setTerminate(true) } catch (_: Exception) {} } }
            LOAD, SPEAK -> work.execute {
                val r = Bundle()
                try {
                    if (m.what == SPEAK && id <= dropped.get()) throw IllegalStateException("stopped")   // (loading goes on: the next thing said needs it)
                    val t0 = System.nanoTime(); val v = load(d); r.putLong("loadMs", (System.nanoTime() - t0) / 1_000_000)
                    if (m.what == SPEAK) {
                        val t1 = System.nanoTime(); val text = d.getString("text") ?: ""
                        val pcm = VoiceRules.pcm(speak(v, text, names(d), id), v.rate, VoiceRules.pauseMs(text))
                        if (pcm.isEmpty()) throw IllegalStateException("it made no sound")
                        File(d.getString("out")!!).writeBytes(pcm)
                        r.putInt("rate", v.rate); r.putLong("ms", (System.nanoTime() - t1) / 1_000_000)
                    }
                } catch (t: Throwable) { Log.w(TAG, "voice", t); if (t is Damaged) r.putString("damaged", t.file.path); r.putString("error", if (m.what == SPEAK && id <= dropped.get()) "stopped" else t.message?.take(200) ?: t.javaClass.simpleName) }
                try { to?.send(Message.obtain(null, DONE, id, 0).apply { data = r }) } catch (_: Exception) {}
            }
        }
    }

    private fun load(d: Bundle): Loaded {
        val id = d.getString("voice")!!
        voice?.let { if (it.id == id) return it; it.session.close(); voice = null }
        val files = d.getStringArrayList("files")!!.map { File(it) }
        // each file once more against the list, before a byte of it is used: it may have been damaged since it came
        files.zip(d.getStringArrayList("shas")!!).forEach { (f, want) -> if (f !in checked) { if (VoiceStore.sha(f) != want) throw Damaged(f); checked.add(f) } }
        fun file(end: String) = files.firstOrNull { it.name.endsWith(end) } ?: throw IllegalStateException("$end is missing")
        val british = d.getBoolean("british"); val guess = VoiceGuess(file(".safetensors").readBytes(), british)
        val words = VoicePhonemes(VoicePhonemes.Dict.of(file("_gold.json")), VoicePhonemes.Dict.of(file("_silver.json")), british, guess::say)
        val o = OrtSession.SessionOptions().apply {
            setIntraOpNumThreads(d.getInt("threads", 2).coerceIn(1, VoiceRules.MAX_THREADS)); setInterOpNumThreads(1)
            addConfigEntry("session.intra_op.allow_spinning", "0")   // its threads sleep while they wait, for the battery
            setMemoryPatternOptimization(false); setCPUArenaAllocator(false)   // no two sentences are alike, so nothing is kept for next time
        }
        val session = OrtEnvironment.getEnvironment().createSession(file(".onnx").path, o)
        val v = if (d.getString("engine") == "piper") {
            val c = JSONObject(file(".onnx.json").readText()); val map = c.getJSONObject("phoneme_id_map"); val inf = c.getJSONObject("inference")
            Loaded(id, c.getJSONObject("audio").getInt("sample_rate"), words, session, british, null, map.keys().asSequence().associateWith { map.getJSONArray(it).getLong(0) },
                floatArrayOf(inf.getDouble("noise_scale").toFloat(), inf.getDouble("length_scale").toFloat(), inf.getDouble("noise_w").toFloat()))
        } else {
            val b = ByteBuffer.wrap(file(".bin").readBytes()).order(ByteOrder.LITTLE_ENDIAN).asFloatBuffer()
            Loaded(id, 24000, words, session, british, FloatArray(b.remaining()).also { b.get(it) }, emptyMap(), FloatArray(0))
        }
        voice = v
        return v
    }

    private fun names(d: Bundle): Map<String, String> = d.getBundle("names")?.let { b -> b.keySet().associateWith { b.getString(it) ?: "" } } ?: emptyMap()

    private fun speak(v: Loaded, text: String, names: Map<String, String>, id: Int): FloatArray {
        var left = v.words.say(text, names); if (left.isEmpty()) throw IllegalStateException("there was nothing to say")
        val out = mutableListOf<FloatArray>()
        while (left.isNotEmpty()) {   // (a piece is short enough nearly always; the voice takes so many sounds at once)
            val cut = if (left.length <= VoicePhonemes.MAX) left.length else left.lastIndexOf(' ', VoicePhonemes.MAX - 1).let { if (it < 100) VoicePhonemes.MAX else it }
            out.add(run(v, left.substring(0, cut), id)); left = left.substring(cut).trim()
        }
        val all = FloatArray(out.sumOf { it.size }); var at = 0
        for (x in out) { x.copyInto(all, at); at += x.size }
        return all
    }

    private fun run(v: Loaded, sounds: String, id: Int): FloatArray {
        val env = OrtEnvironment.getEnvironment(); val inputs = HashMap<String, OnnxTensor>()
        fun longs(name: String, x: LongArray, vararg shape: Long) { inputs[name] = OnnxTensor.createTensor(env, LongBuffer.wrap(x), shape) }
        fun floats(name: String, x: FloatArray, vararg shape: Long) { inputs[name] = OnnxTensor.createTensor(env, FloatBuffer.wrap(x), shape) }
        val opts = OrtSession.RunOptions()
        try {
            if (v.style != null) {
                val ids = VoicePhonemes.ids(sounds); if (ids.isEmpty()) throw IllegalStateException("there was nothing to say")
                val row = (ids.size - 1).coerceIn(0, v.style.size / 256 - 1)   // the voice has a row of numbers for each length
                longs("input_ids", longArrayOf(0) + ids + 0L, 1, ids.size + 2L)
                floats("style", v.style.copyOfRange(row * 256, row * 256 + 256), 1, 256); floats("speed", floatArrayOf(1f), 1)
            } else {
                val ids = VoicePhonemes.piperIds(sounds, v.british, v.ids)
                longs("input", ids, 1, ids.size.toLong()); longs("input_lengths", longArrayOf(ids.size.toLong()), 1); floats("scales", v.scales, 3)
            }
            synchronized(lock) { if (id <= dropped.get()) throw IllegalStateException("stopped"); running = opts }
            v.session.run(inputs, opts).use { r -> val b = (r[0] as OnnxTensor).floatBuffer; return FloatArray(b.remaining()).also { b.get(it) } }
        } finally { synchronized(lock) { running = null; opts.close() }; inputs.values.forEach { it.close() } }
    }

    companion object {
        private const val TAG = "AtlasVoiceProc"
        const val LOAD = 1; const val SPEAK = 2; const val CANCEL = 3; const val DONE = 10
    }
}
