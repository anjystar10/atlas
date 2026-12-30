package com.anjy.atlas

import android.content.Context
import android.media.AudioAttributes
import android.media.MediaPlayer
import android.os.Handler
import android.os.Looper
import android.speech.tts.TextToSpeech
import android.speech.tts.UtteranceProgressListener
import android.util.Base64
import android.util.Log
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.util.Locale

/**
 * Atlas's voice. A voice downloaded to this phone, if the user chose one ([LocalVoice]). Else a natural,
 * human-sounding voice when there is a key for one, in this order: Atlas's own voice designed on ElevenLabs, then Gemini's speech model (Atlas's voice designed there), then OpenAI's, else the best voice
 * installed on the phone. Every one of them gets the same "AI system" finish ([AudioFinish]) unless it's switched off
 * in Me → Voice. Speaking is cut off when Atlas starts listening.
 */
object Voice {
    private const val TAG = "AtlasVoice"
    private val main = Handler(Looper.getMainLooper())
    @Volatile private var gen = 0
    private var player: MediaPlayer? = null
    private var tts: TextToSpeech? = null
    private var ttsReady = false
    private var pending: Triple<String, Int, (() -> Unit)?>? = null
    /** Why the natural voice last failed (shown in Me), or null. */
    @Volatile var lastProblem: String? = null; private set
    /** Who actually spoke last, for Me → Voice ("Atlas (Gemini)", "the phone's voice"). */
    @Volatile var lastSpoke: String? = null; private set
    /** True while Atlas's voice is actually playing (the Atlas Mind moves with it). */
    @Volatile var speaking = false; private set
    /** What each voice did last time it was asked ("worked 14:02" / "failed 14:02: …"), for Me → Voice. */
    val engineState = java.util.concurrent.ConcurrentHashMap<String, String>()
    private fun stamp() = java.text.SimpleDateFormat("HH:mm", Locale.getDefault()).format(java.util.Date())
    /** When the "the phone's voice spoke instead" note was last shown (once every few hours, not every reply). */
    @Volatile private var notedAt = 0L
    /**
     * Says once (every few hours) that the phone's voice is speaking instead of a natural one, and why: before, a natural
     * voice that failed every time was silently replaced by the phone's robotic one, so nothing ever seemed to change.
     */
    private fun noteFallback(app: Context) {
        if (noteLocal(app, "the phone's voice")) return
        if (!natural(app) || System.currentTimeMillis() - notedAt < 3 * 60 * 60_000L) return
        notedAt = System.currentTimeMillis()
        val msg = Speech.fallbackNote(lastProblem)
        Log.w(TAG, "fallback to the phone's voice: ${lastProblem ?: "no natural voice"}")
        main.post { try { android.widget.Toast.makeText(app, msg, android.widget.Toast.LENGTH_LONG).show() } catch (_: Exception) {} }
    }

    @Volatile private var localNotedAt = 0L
    /** The same for a voice on this phone (George) that failed or was too slow, whoever speaks instead. True when it's the one that failed. */
    private fun noteLocal(app: Context, who: String): Boolean {
        val why = LocalVoice.problem ?: return false; val name = LocalVoice.chosen(app)?.name ?: return false
        if (System.currentTimeMillis() - localNotedAt < 30 * 60_000L) return true
        localNotedAt = System.currentTimeMillis()
        main.post { try { android.widget.Toast.makeText(app, "$name couldn't speak ($why), so $who spoke.", android.widget.Toast.LENGTH_LONG).show() } catch (_: Exception) {} }
        return true
    }

    /** A voice to choose: who it is, which engine's voice it uses, and how it delivers lines. */
    class Choice(val id: String, val label: String, val about: String, val voice: String, val style: String)

    // An original voice with a butler's manner (not a copy of any actor or character's voice).
    private const val ATLAS_STYLE = "a composed, impeccably polite British assistant: Received Pronunciation, crisp consonants, low and even pitch, unhurried and precise, quietly warm with understated dry wit; never theatrical, never sing-song"
    /** How Atlas delivers a line with Gemini (Google asks for delivery only here: accent and timbre belong to the voice itself). */
    private const val ATLAS_DELIVERY = "composed and unhurried, crisp and precise, quietly warm with understated dry wit; never theatrical, never sing-song"
    /**
     * The voice itself, designed once from a description (Gemini's voice design) and kept: Atlas's own voice, made up
     * fresh rather than copied from anyone. Kept to traits; the description names no real person or character.
     */
    internal const val ATLAS_DESIGN = "A composed, impeccably polite British assistant in his forties with a crisp Received Pronunciation accent and a low, " +
        "smooth, even baritone; unhurried and precise, quietly warm, with an understated dry wit."
    val geminiChoices = listOf(
        Choice("atlas", "Atlas", "British, calm, refined", "Charon", ATLAS_DELIVERY),
        Choice("charon", "Charon", "deep, informative", "Charon", "clear and steady, informative, relaxed"),
        Choice("algenib", "Algenib", "gravelly, low", "Algenib", "low and gravelly, unhurried, quietly confident"),
        Choice("gacrux", "Gacrux", "mature, assured", "Gacrux", "mature and assured, measured pace"),
        Choice("puck", "Puck", "upbeat, playful", "Puck", "upbeat and playful, lively"),
        Choice("fenrir", "Fenrir", "energetic", "Fenrir", "energetic and excited, fast-paced"),
        Choice("sulafat", "Sulafat", "warm (female)", "Sulafat", "warm and friendly, relaxed"),
        Choice("kore", "Kore", "firm (female)", "Kore", "firm and confident, clear"),
        Choice("zephyr", "Zephyr", "bright (female)", "Zephyr", "bright and cheerful"),
    )
    /** ElevenLabs: one voice, Atlas's own, designed from [ElevenLabs.DESIGN] (traits only; no one's voice is copied). */
    val elevenChoices = listOf(Choice("atlas", "Atlas", "designed for Atlas: British, calm, refined", "", ""))
    val openAiChoices = listOf(
        Choice("atlas", "Atlas", "British, calm, refined", "fable", "Accent: British Received Pronunciation throughout. Manner: " + ATLAS_STYLE + ". Pacing: measured, with brief natural pauses at commas and full stops."),
        Choice("onyx", "Onyx", "deep", "onyx", "Deep, calm and confident."),
        Choice("ash", "Ash", "clear, direct", "ash", "Clear and direct, friendly."),
        Choice("echo", "Echo", "smooth", "echo", "Smooth and relaxed."),
        Choice("cedar", "Cedar", "natural", "cedar", "Natural and warm, like a friend."),
        Choice("marin", "Marin", "natural (female)", "marin", "Natural and warm, like a friend."),
        Choice("nova", "Nova", "bright (female)", "nova", "Bright and upbeat."),
    )

    fun natural(ctx: Context) = Store.getFlag(ctx, "voice_natural", true)
    /** His own hand on the switch. Off means the phone's own voice, so a downloaded one stops being used too. */
    fun setNatural(ctx: Context, on: Boolean) { Store.setFlag(ctx, "voice_natural", on); if (!on) LocalVoice.use(ctx, null) }
    /** The "AI system" finish on every spoken reply (on unless switched off in Me → Voice). */
    fun finish(ctx: Context) = Store.getFlag(ctx, "voice_finish", true)
    fun setFinish(ctx: Context, on: Boolean) = Store.setFlag(ctx, "voice_finish", on)

    /** Whether spoken replies may address the user as "sir" now and then (off unless chosen in Me → Voice). */
    fun sir(ctx: Context) = Store.getFlag(ctx, "voice_sir", false)
    fun setSir(ctx: Context, on: Boolean) = Store.setFlag(ctx, "voice_sir", on)

    /** Atlas Voice from the linked laptop: Atlas's own designed voice, made on the laptop's graphics card ([LaptopVoice]). */
    val laptopChoices = listOf(Choice("atlas", "Atlas", "Atlas's own designed voice, from your laptop", "", ""))

    /** The natural voices, best first (Atlas Voice from the laptop when it's linked and running it). */
    val ENGINES = VoiceRules.ENGINES
    fun engineName(eng: String?) = when (eng) { LocalVoice.ID -> "on this phone"; LaptopVoice.ID -> "Atlas Voice (laptop)"; ElevenLabs.ID -> "ElevenLabs"; "gemini" -> "Gemini"; "openai" -> "OpenAI"; else -> "the phone" }
    /**
     * The voices that can speak now, best first: the one on this phone if he uses one, and the services (none when Natural Voice is off). His own
     * settings are never changed by a voice on the phone, so when it can't speak, or he stops using it, everything is as he had it.
     */
    fun engines(ctx: Context): List<String> = (if (LocalVoice.available(ctx)) listOf(LocalVoice.ID) else emptyList()) +
        if (!natural(ctx)) emptyList() else (ENGINES - LocalVoice.ID).filter { if (it == LaptopVoice.ID) LaptopVoice.available(ctx) else Providers.key(ctx, it) != null }
    /**
     * Which natural voice speaks: the one on this phone if the user pressed Use on it; else Atlas Voice from the laptop whenever it can (unless another voice was picked while it
     * was there), else the one chosen in Me → Voice if it can speak, else the best that can; null: the phone's voice.
     */
    fun engine(ctx: Context): String? = VoiceRules.pick(engines(ctx), Store.getString(ctx, "voice_engine"), Store.getFlag(ctx, "voice_laptop_off", false))
    /** The same without the voice on this phone: who speaks for it when it can't. */
    private fun other(ctx: Context): String? = LaptopVoice.choose(engines(ctx) - LocalVoice.ID, Store.getString(ctx, "voice_engine"), Store.getFlag(ctx, "voice_laptop_off", false))
    fun setEngine(ctx: Context, eng: String) {
        if (eng == LocalVoice.ID) return
        LocalVoice.use(ctx, null)   // another voice was picked: the one on the phone stays downloaded, but doesn't speak
        Store.putString(ctx, "voice_engine", eng)
        if (LaptopVoice.available(ctx)) Store.setFlag(ctx, "voice_laptop_off", eng != LaptopVoice.ID)
    }
    private fun list(engine: String?) = when (engine) { LaptopVoice.ID -> laptopChoices; "openai" -> openAiChoices; ElevenLabs.ID -> elevenChoices; else -> geminiChoices }
    fun current(ctx: Context, engine: String? = engine(ctx)): Choice {
        if (engine == LocalVoice.ID) LocalVoice.used(ctx).let { return Choice(it?.id ?: "", it?.name ?: "a voice on this phone", it?.about ?: "", "", "") }
        val id = Store.getString(ctx, "voice_${engine ?: "gemini"}")?.lowercase()
        return list(engine).firstOrNull { it.id == id } ?: list(engine).first()
    }
    fun currentLabel(ctx: Context): String = engine(ctx)?.let { current(ctx, it).label } ?: "the phone's voice"
    fun choices(ctx: Context): List<String> = if (engine(ctx) == LocalVoice.ID) listOf(currentLabel(ctx)) else list(engine(ctx)).map { it.label }
    fun setChoice(ctx: Context, engine: String, id: String) = Store.putString(ctx, "voice_$engine", id)

    /** Picks a voice by name (for Atlas's own settings). */
    fun choose(ctx: Context, name: String): String {
        val eng = engine(ctx) ?: return "Natural voices need an ElevenLabs, Gemini or OpenAI key (Me); until then I use the phone's voice."
        if (eng == LocalVoice.ID) return "I speak with ${currentLabel(ctx)}, a voice on this phone. Only you can change that, in Me → Voices."
        val n = name.trim().lowercase()
        val c = list(eng).firstOrNull { it.id == n || it.label.lowercase() == n } ?: list(eng).firstOrNull { n.contains(it.id) }
            ?: list(eng).firstOrNull { it.about.lowercase().split(", ", " ").any { w -> w.length > 3 && n.contains(w) } }
            ?: return "Error: no voice called \"$name\". Choices: ${choices(ctx).joinToString(", ")}."
        setChoice(ctx, eng, c.id)
        return "Voice set to ${c.label} (${c.about})."
    }

    fun clean(s: String) = Plain.spoken(s)

    /** True from the moment Atlas is asked to speak until it has finished or been hushed (so also while the voice is being fetched). */
    @Volatile var busy = false; private set

    /** "slow", "normal" or "fast". */
    fun speed(ctx: Context) = Speech.speed(Store.getString(ctx, "voice_speed"))
    fun setSpeed(ctx: Context, v: String): String { val sp = Speech.speed(v); Store.putString(ctx, "voice_speed", sp); return sp }

    /**
     * Says [text]; [onDone] runs on the main thread once it has finished (or failed). A long reply is spoken in
     * pieces, the next made while one plays; if the natural voice fails part-way, another carries on, so a reply is
     * never silently dropped.
     */
    fun speak(ctx: Context, text: String, onDone: (() -> Unit)? = null) = Reply(ctx.applicationContext).end(text, onDone)

    /** The reply being spoken now, for [hush]. */
    @Volatile private var now: Reply? = null

    /**
     * A reply that is spoken while it's still being written: [feed] it the words so far, then [end] with the whole reply.
     * It takes the voice (and silences whatever was speaking) with its first words, not before. Once hushed or stopped it
     * says nothing more, and [end]'s onDone doesn't come. May be called from any thread.
     */
    class Reply internal constructor(private val app: Context, private val only: String? = null, private val times: VoiceTimes.Round? = null) {
        @Volatile private var speaker: Speaker? = null
        @Volatile private var mine = -1; @Volatile private var dead = false; @Volatile private var eng: String? = null
        private val link = java.util.concurrent.atomic.AtomicBoolean(); private var onDone: (() -> Unit)? = null
        private val failed = java.util.concurrent.ConcurrentHashMap.newKeySet<String>()

        /** Which voice says it. (One on the phone speaks only English: another language goes to the voices that know it.) */
        private fun voiceFor(words: String) = only ?: engine(app).let { if (it == LocalVoice.ID && !VoiceRules.english(words, Hear.lastLanguage)) other(app) else it }
        private fun start(e: String): Speaker {
            hush()
            synchronized(Voice) { mine = ++gen; now = this }
            begin(app); eng = e
            if (e == LaptopVoice.ID) { Link.init(app); link.set(true); Link.setActive(true) }   // the line stays open for the whole reply, not once for each piece
            val ear: (String) -> String = if (e == LocalVoice.ID) ({ t -> Voice.clean(VoiceNumbers.keepSigns(t)) }) else ({ t -> Voice.clean(t) })
            return Speaker(SpeakKind.of(e), ear, ::make, SpeechOut(speechAttrs), Told()).also { speaker = it; if (dead) it.stop() }
        }
        private fun letGo() { if (link.getAndSet(false)) Link.setActive(false) }

        /** The answer as far as it's written. */
        @Synchronized fun feed(raw: String) {
            if (dead) return
            times?.words(); written = raw
            (speaker ?: run {
                val m = InStep.settled(raw, clause = true).lastOrNull() ?: return
                start(voiceFor(m.text) ?: return)   // no natural voice: the phone's own says it once it's whole
            }).feed(raw)
        }
        @Synchronized fun close(raw: String) {
            if (dead) return
            (speaker ?: run { val t = clean(raw); if (t.isEmpty() || t.endsWith("?")) return; start(voiceFor(t) ?: return) }).close(raw)
        }
        /** The AI dropped out and begins again. */
        @Synchronized fun again() { if (!dead) speaker?.again() }
        @Synchronized fun line(text: String) {
            if (dead || clean(text).isEmpty()) return
            val e = eng ?: voiceFor(clean(text)) ?: run { speak(app, text); return }
            (speaker ?: start(e)).line(text)
        }
        @Synchronized fun end(text: String, done: (() -> Unit)?) {
            if (dead) return
            times?.words(); written = text; whole = true
            onDone = done; val say = clean(text)
            if (speaker == null) {
                if (say.isEmpty()) { hush(); done?.let { main.post(it) }; return }
                val e = voiceFor(say)
                if (e == null) { hush(); synchronized(Voice) { mine = ++gen }; begin(app); noteFallback(app); main.post { if (mine == gen) system(app, say, mine, ::over) }; return }
                start(e)
            }
            speaker!!.end(text)
        }
        /** Silence, now and for good. */
        fun stop() { val s = synchronized(this) { if (dead) return; dead = true; letGo(); speaker }; if (now === this) hush() else s?.stop() }
        /** From [hush]: it's this one's voice that was cut. (Its own lock isn't taken: the call may come while it speaks.) */
        internal fun cut() { dead = true; main.post { Conversation.voiceMoved() }; speaker?.stop(); letGo() }
        // ---- the words on screen, in step with the voice

        @Volatile private var written = ""; @Volatile private var whole = false; @Volatile private var done = false
        private var waitedFrom = 0L; private var before: Pair<Int, String>? = null
        /** [text], the reply on screen, as far as the voice has got. All of it once the voice is over, or silenced, or too long in coming. Main thread. */
        fun shown(text: String): String {
            if (dead || done || text.isEmpty()) return text
            val at = speaker?.written()
            if (at == null) {
                val now = System.nanoTime() / 1_000_000; if (waitedFrom == 0L) { waitedFrom = now; main.postDelayed({ Conversation.voiceMoved() }, HOLD_MS + 20) }
                return if (now - waitedFrom < HOLD_MS) "" else text
            }
            waitedFrom = 0L
            if (at == Speaker.ALL) return text
            before?.let { (n, t) -> if (n == at) return t }
            val raw = written; val n = wordEnd(raw, at)
            return (if (whole && n >= raw.length) text else InStep.closed(if (whole) text.take(n) else InStep.showable(raw.take(n)))).also { before = at to it }
        }
        private val tick = object : Runnable { override fun run() { if (!dead && !done && speaking && mine == gen) { Conversation.voiceMoved(); main.postDelayed(this, 100) } } }

        private fun over() { done = true; times?.let { VoiceTimes.keep(app, it) }; Conversation.voiceMoved(); letGo(); ended(app, mine); onDone?.also { onDone = null }?.invoke() }
        private fun later(f: () -> Unit) { main.post { if (mine == gen && !dead) f() } }

        private inner class Told : Speaker.Tell {
            override fun firstWords() { times?.sentence() }
            override fun asked() { times?.asked(); later { if (!busy) begin(app) } }
            override fun firstAudio() { times?.audio() }
            override fun gap(ms: Long) { times?.gap(ms) }
            override fun sound() { times?.sound(); later { speaking = true; main.removeCallbacks(tick); tick.run() } }
            override fun quiet() = later { ended(app, mine) }
            override fun done() = later { over() }
            override fun cant(rest: String) = later { noteFallback(app); system(app, rest, mine, ::over) }   // the phone's own voice says the rest
        }

        /** One piece spoken: the chosen voice first; if it fails, the next natural voice there's a key for. A voice that failed isn't asked again in this reply. */
        private fun make(text: String, before: String?, after: String?, sink: Speaker.Sink) {
            val chosen = eng!!; var rest = text; var why: String? = null
            for (e in (listOf(chosen) + if (only != null) emptyList() else listOfNotNull(other(app)) + engines(app)).distinct()) {
                if (sink.gone) return
                if (e in failed || (e == LocalVoice.ID && (chosen != e || !LocalVoice.available(app) || !VoiceRules.english(rest, null)))) continue   // it can't keep up, or it isn't its language
                var got = 0L
                try {
                    sound(app, e, rest, before, after) { rate, pcm ->
                        if (sink.gone) throw InterruptedException("stopped")
                        val sp = Speech.rate(speed(app)) * (if (e == LaptopVoice.ID) LaptopVoice.PACE else 1f)   // cloned replies come out brisker than the designed voice
                        got += pcm.size / 2 * 1000L / rate; sink.sound(rate, sp, pcm)
                    }
                    if (got < 5) throw IllegalStateException("${engineName(e)} sent no audio")
                    if (e == chosen) lastProblem = null else if (chosen == LocalVoice.ID) noteLocal(app, engineName(e))
                    lastSpoke = "${current(app, e).label} (${engineName(e)})"; engineState[e] = "worked ${stamp()}"
                    return
                } catch (ex: Exception) {
                    if (sink.gone) return   // hushed, not failed
                    Log.w(TAG, "natural voice failed ($e)", ex)
                    why = "${engineName(e)}: ${ex.message ?: ex.javaClass.simpleName}"; lastProblem = why
                    engineState[e] = "failed ${stamp()}: ${ex.message ?: ex.javaClass.simpleName}"; failed.add(e)
                    if (got > 300) rest = rest.substring(Speaker.resume(rest, (got / 66).toInt())).trim()   // it broke off part-way: the next one goes on from there
                    if (rest.isEmpty()) return
                }
            }
            throw Speaker.Broke(rest, why ?: "no voice")
        }
    }

    /** No sound this long after the words came: they're shown without it. */
    private const val HOLD_MS = 2_500L
    /** The end of the word [at] falls in. */
    internal fun wordEnd(t: String, at: Int): Int { var n = at.coerceIn(0, t.length); while (n < t.length && !t[n].isWhitespace()) n++; return n }

    /** The level each voice was brought to last time ([AudioFinish.Live]), so the next piece begins at it. */
    private val levels = java.util.concurrent.ConcurrentHashMap<String, Double>()
    /** One piece of speech from [e], finished, handed over as it's made: at once from the services that send it so, else whole. Blocking (network). */
    private fun sound(ctx: Context, e: String, text: String, before: String?, after: String?, to: (Int, ByteArray) -> Unit) {
        val nice = finish(ctx); var live: AudioFinish.Live? = null; var rate = 0; var odd: Byte? = null
        val each: (Int, ByteArray) -> Unit = { r, b ->
            val all = odd?.let { byteArrayOf(it) + b } ?: b; odd = if (all.size % 2 == 1) all.last() else null   // a sample may be split between two deliveries
            val pcm = if (all.size % 2 == 1) all.copyOf(all.size - 1) else all; rate = r
            if (!nice) to(r, pcm) else to(r, (live ?: AudioFinish.Live(r, level = levels[e] ?: AudioFinish.LEVEL).also { live = it }).feed(pcm))
        }
        when (e) {
            ElevenLabs.ID -> elevenSpeech(ctx, text, before, after) { each(ElevenLabs.RATE, it) }
            "gemini" -> geminiSpeech(ctx, text, each)?.let { (r, pcm) -> each(r, pcm) }
            else -> { val (r, pcm) = rawSpeech(ctx, e, text, before, after); if (pcm.size < 200) throw IllegalStateException("${engineName(e)} sent no audio"); to(r, if (nice) AudioFinish.apply(pcm, r) else pcm) }
        }
        live?.let { to(rate, it.end()); levels[e] = it.level }
    }

    /** How a reply is cut up for [eng]: a voice on this phone makes smaller pieces, since it makes them itself. */
    private fun pieces(eng: String, say: String) = if (eng == LocalVoice.ID) VoiceRules.pieces(say) else Speech.chunks(say, Speech.NATURAL_FIRST, Speech.NATURAL_REST)

    /**
     * A voice memo: [text] spoken in the chosen natural voice into one audio file in [dir] (WAV from Gemini, MP3 from
     * OpenAI), or null when no natural voice is available. Blocking (network): call off the main thread.
     */
    fun memoFile(ctx: Context, text: String, dir: File): File? {
        val app = ctx.applicationContext
        val say = clean(text)
        if (say.isEmpty()) return null
        dir.mkdirs()
        val eng = engine(app).let { if (it == LocalVoice.ID && !(LocalVoice.mayMakeFiles(app) && VoiceRules.english(say, Hear.lastLanguage))) other(app) else it } ?: return null
        // spoken in pieces (the voice services take a few hundred words at a time), joined into one WAV with the finish
        val pcm = java.io.ByteArrayOutputStream()
        var rate = 24000
        val parts = pieces(eng, say)
        parts.forEachIndexed { i, part ->
            val (r, data) = rawSpeech(app, eng, part, parts.getOrNull(i - 1), parts.getOrNull(i + 1))
            rate = r; pcm.write(data)
        }
        val all = pcm.toByteArray().let { if (finish(app)) AudioFinish.apply(it, rate) else it }
        return File(dir, "voice-memo-${System.currentTimeMillis()}.wav").apply { writeBytes(wav(all, rate)) }
    }

    /** Plays a line in the chosen voice right away: the "Hear It" key in Me. */
    fun preview(ctx: Context, engine: String, id: String, onDone: (() -> Unit)? = null) {
        val app = ctx.applicationContext
        setChoice(app, engine, id)   // tapping a voice to hear it also chooses it
        Reply(app, engine).end("Good day. I'm Atlas. This is how I sound. What can I do for you?", onDone)
    }

    /** Plays a voice's sample from the app itself ([asset], a sound file): "Hear" in Me → Voices. [onDone] gets whether it played; not called if something else speaks meanwhile. */
    fun sample(ctx: Context, asset: String?, onDone: (Boolean) -> Unit) {
        val app = ctx.applicationContext
        hush()
        val mine = ++gen
        begin(app)
        val end = { ok: Boolean -> ended(app, mine); onDone(ok) }
        val f = try { File(app.cacheDir, "speech-sample-${System.nanoTime()}.${asset!!.substringAfterLast('.')}").also { o -> app.assets.open(asset).use { i -> o.outputStream().use { i.copyTo(it) } } } }
            catch (e: Exception) { Log.w(TAG, "sample", e); end(false); return }
        play(app, f, mine, onEnd = { end(true) }, fallback = { end(false) })
    }

    /**
     * Me → Voice → Test Each Voice: each natural voice says a line in turn (or says exactly why it can't), then the
     * phone's own voice. [onDone] gets one line per voice. The way to see, in seconds, which voice really speaks.
     */
    fun testAll(ctx: Context, onDone: (String) -> Unit) {
        val app = ctx.applicationContext
        hush()
        val mine = ++gen
        begin(app)
        val list = ENGINES
        val lines = mutableListOf<String>()
        fun step(i: Int) {
            if (mine != gen) return
            if (i >= list.size) {
                lines.add("The phone's voice: always there (the fallback when the others fail)" + if (!natural(app)) ". Natural Voice is off, so it speaks every reply." else "")
                ended(app, mine)
                main.post { onDone(lines.joinToString("\n")) }
                return
            }
            val e = list[i]
            val missing = when {
                e == LocalVoice.ID -> if (LocalVoice.available(app)) null else LocalVoice.problem ?: "none in use (Me → Voices)"
                e == LaptopVoice.ID -> if (LaptopVoice.available(app)) null else "not running (set it up on the laptop: Me → Voice)"
                Providers.keys(app, e).none { !it.bad } -> "no key added"
                else -> null
            }
            if (missing != null) { lines.add("${engineName(e)}: $missing"); step(i + 1); return }
            Thread {
                val r = try { Result.success(speechFile(app, e, "This is ${engineName(e)}, speaking for Atlas.", null, null)) } catch (ex: Exception) { Result.failure(ex) }
                main.post {
                    if (mine != gen) { r.getOrNull()?.delete(); return@post }
                    r.fold({ f ->
                        engineState[e] = "worked ${stamp()}"; lines.add("${engineName(e)}: works ✓ (${current(app, e).label})")
                        play(app, f, mine, onEnd = { step(i + 1) }, fallback = { lines[lines.lastIndex] = "${engineName(e)}: made the audio but the phone couldn't play it"; step(i + 1) })
                    }, { ex ->
                        val m = ex.message ?: ex.javaClass.simpleName
                        engineState[e] = "failed ${stamp()}: $m"; lastProblem = "${engineName(e)}: $m"
                        lines.add("${engineName(e)}: failed — $m"); step(i + 1)
                    })
                }
            }.start()
        }
        step(0)
    }

    private fun begin(app: Context) { busy = true; focus(app, true) }
    private fun ended(app: Context, mine: Int) { if (mine == gen) { busy = false; speaking = false; focus(app, false) } }

    fun hush() {
        synchronized(this) { gen++; now.also { now = null } }?.cut()
        LocalVoice.hush()
        busy = false
        speaking = false
        try { player?.stop() } catch (_: Exception) {}
        try { player?.release() } catch (_: Exception) {}
        player = null
        try { tts?.stop() } catch (_: Exception) {}
        main.post { doneFor.keys.removeAll { !it.startsWith("atlas-$gen-") } }
        focusCtx?.let { focus(it, false) }
    }

    // other sound (music, a video) is turned down while Atlas speaks, and comes back after
    private var focusReq: android.media.AudioFocusRequest? = null
    private var focusCtx: Context? = null
    private val speechAttrs get() = AudioAttributes.Builder().setUsage(AudioAttributes.USAGE_ASSISTANT).setContentType(AudioAttributes.CONTENT_TYPE_SPEECH).build()
    @Synchronized private fun focus(app: Context, on: Boolean) {
        try {
            val am = app.getSystemService(android.media.AudioManager::class.java) ?: return
            if (on) {
                if (focusReq != null) return
                val r = android.media.AudioFocusRequest.Builder(android.media.AudioManager.AUDIOFOCUS_GAIN_TRANSIENT_MAY_DUCK).setAudioAttributes(speechAttrs).build()
                am.requestAudioFocus(r); focusReq = r; focusCtx = app
            } else focusReq?.let { am.abandonAudioFocusRequest(it); focusReq = null }
        } catch (e: Exception) { Log.w(TAG, "audio focus", e) }
    }

    private fun play(app: Context, file: File, mine: Int, onEnd: () -> Unit, fallback: () -> Unit) {
        var mp: MediaPlayer? = null
        try {
            mp = MediaPlayer()
            mp.setAudioAttributes(speechAttrs)
            mp.setDataSource(file.absolutePath)
            mp.setOnCompletionListener { it.release(); if (player === it) player = null; file.delete(); speaking = false; if (mine == gen) onEnd() }
            mp.setOnErrorListener { m, _, _ -> m.release(); if (player === m) player = null; file.delete(); speaking = false; if (mine == gen) fallback(); true }
            mp.prepare()
            val rate = Speech.rate(speed(app)) * (if (file.name.startsWith("speech-paced-")) LaptopVoice.PACE else 1f)
            if (rate != 1f) try { mp.playbackParams = mp.playbackParams.setSpeed(rate) } catch (e: Exception) { Log.w(TAG, "speed", e) }
            mp.start(); speaking = true
            player = mp
        } catch (e: Exception) { Log.w(TAG, "playback", e); try { mp?.release() } catch (_: Exception) {}; file.delete(); speaking = false; fallback() }
    }

    /** One piece of speech from [eng] as (sample rate, 16-bit mono PCM). Blocking (network). */
    private fun rawSpeech(ctx: Context, eng: String, text: String, before: String?, after: String?): Pair<Int, ByteArray> = when (eng) {
        LocalVoice.ID -> LocalVoice.speech(ctx, text, before == null)
        LaptopVoice.ID -> LaptopVoice.speech(ctx, text, Hear.lastLanguage)
        ElevenLabs.ID -> ElevenLabs.RATE to elevenSpeech(ctx, text, before, after)
        "openai" -> 24000 to openAiSpeech(ctx, text)
        else -> geminiSpeech(ctx, text)!!
    }

    /** One piece of speech from [eng], finished, as a WAV file in the cache. */
    private fun speechFile(ctx: Context, eng: String, text: String, before: String?, after: String?): File {
        val (rate, pcm) = rawSpeech(ctx, eng, text, before, after)
        if (pcm.size < 200) throw IllegalStateException("${engineName(eng)} sent no audio")
        val out = if (finish(ctx)) AudioFinish.apply(pcm, rate) else pcm
        // Atlas Voice clips are tagged: cloned replies come out brisker than the designed voice, so they play a touch slower
        return File(ctx.cacheDir, "speech-${if (eng == LaptopVoice.ID) "paced-" else ""}${System.nanoTime()}.wav").apply { writeBytes(wav(out, rate)) }
    }

    /** ElevenLabs, through the key pool: a key that's turned down or out of credit rests and the next key tries once. */
    private fun elevenSpeech(ctx: Context, text: String, before: String?, after: String?, each: ((ByteArray) -> Unit)? = null): ByteArray {
        var key = Providers.key(ctx, ElevenLabs.ID) ?: throw IllegalStateException("no ElevenLabs key")
        repeat(2) { attempt ->
            try { return ElevenLabs.speech(ctx, key, text, before, after, each).also { Providers.worked(ctx, ElevenLabs.ID, key) } }
            catch (e: ElevenLabs.Failure) {
                if (!ElevenLabs.keyProblem(e) || attempt == 1) throw e
                Providers.rest(ctx, ElevenLabs.ID, key, e.code, e.message ?: "")
                key = Providers.readyKey(ctx, ElevenLabs.ID, except = key) ?: throw e
            }
        }
        throw IllegalStateException("ElevenLabs")
    }

    // ---- Gemini's speech model (Interactions API), returns 24 kHz PCM ----
    private const val TTS_MODEL = "gemini-3.8-flash-tts"
    /** Keys resting from speech only (Gemini's speech model has its own, much smaller limit than chat): key tail → until. */
    private val ttsRest = java.util.concurrent.ConcurrentHashMap<String, Long>()
    /** The Gemini keys to try for speech: every key in the pool that isn't turned down, those not resting from speech first. */
    private fun ttsKeys(ctx: Context): List<String> {
        val now = System.currentTimeMillis()
        val all = Providers.keys(ctx, "gemini").filter { !it.bad }.map { it.key }.distinct()
        return all.filter { (ttsRest[it.takeLast(6)] ?: 0L) <= now } + all.filter { (ttsRest[it.takeLast(6)] ?: 0L) > now }
    }
    /** With [each], the sound is handed over as it comes and null comes back (or, from a key or voice that can't, the whole). */
    private fun geminiSpeech(ctx: Context, text: String, each: ((Int, ByteArray) -> Unit)? = null): Pair<Int, ByteArray>? {
        val keys = ttsKeys(ctx).ifEmpty { throw IllegalStateException("no Gemini key") }
        var last: Exception? = null
        for (key in keys) {
            var begun = false; val hear = each?.let { f -> { r: Int, b: ByteArray -> begun = true; f(r, b) } }
            try { return geminiSpeechWith(ctx, key, text, hear) }
            catch (e: Gemini.Failure) {
                last = e
                if (begun) throw e   // part of it was heard: another voice goes on from there
                // a used-up limit or a turned-down key: this key rests from speech and the next key in the pool tries
                if (!Speech.ttsKeyProblem(e.code)) throw e
                ttsRest[key.takeLast(6)] = System.currentTimeMillis() + Speech.ttsRestMs(e.code, e.message ?: "", e.retryAfterMs.takeIf { it > 0 })
                Log.w(TAG, "Gemini voice: a key (${Speech.VoiceCache.keyTag(key)}) got ${e.code}, trying the next key")
            }
        }
        throw last ?: IllegalStateException("Gemini voice")
    }
    private fun geminiSpeechWith(ctx: Context, key: String, text: String, each: ((Int, ByteArray) -> Unit)?): Pair<Int, ByteArray>? {
        var begun = false; val hear = each?.let { f -> { r: Int, b: ByteArray -> begun = true; f(r, b) } }
        val c = current(ctx, "gemini")
        // "Atlas": its own designed voice; else a calm British man's voice from Google's library; else Charon
        val designed = if (c.id == "atlas") designedVoice(ctx, key) else null
        val library = if (c.id == "atlas" && designed == null) britishVoice(ctx, key) else null
        val voice = designed ?: library ?: c.voice
        val style = c.style + Speech.pace(speed(ctx)).let { if (it.isEmpty()) "" else "; $it" }
        val r = try { geminiCall(key, text, voice, style, hear) } catch (e: Exception) {
            if (voice == c.voice || begun) throw e
            // Gemini turned that voice down: it's remembered as refused (for a few hours, not forever, and only for this
            // revision of Atlas's voice). A dropped connection, a busy server or a used-up limit says nothing about the voice.
            val refused = e is Gemini.Failure && !e.offline && e.code in 400..499 && e.code != 429 && e.code != 408
            if (e is Gemini.Failure && Speech.ttsKeyProblem(e.code)) throw e
            if (refused) Store.putString(ctx, cacheKey(if (voice == designed) "designed" else "library", key), Speech.VoiceCache.entry(rev(), Speech.VoiceCache.keyTag(key), null, System.currentTimeMillis()))
            geminiCall(key, text, c.voice, style, hear)
        } ?: return null
        val b64 = findAudio(r) ?: throw IllegalStateException("Gemini sent no audio")
        return Speech.wavData(Base64.decode(b64, Base64.DEFAULT))
    }

    /** [each]: the sound as it's made (Google's docs, 30 December 2026: "stream": true, "step.delta" events with base64 16-bit sound at 24 kHz), and null comes back. */
    private fun geminiCall(key: String, text: String, voice: String, style: String, each: ((Int, ByteArray) -> Unit)? = null): JSONObject? {
        val body = JSONObject()
            .put("model", TTS_MODEL)
            .put("input", JSONArray().put(JSONObject().put("type", "user_input").put("content", JSONArray().put(
                JSONObject().put("type", "text").put("text", text)
                    .put("annotations", JSONArray().put(JSONObject().put("type", "speech_metadata").put("style", style)))))))
            .put("response_format", JSONObject().put("type", "audio"))
            .put("generation_config", JSONObject().put("speech_config", JSONArray().put(JSONObject().put("voice", voice))))
        val url = "https://generativelanguage.googleapis.com/v1beta/interactions"; val head = mapOf("x-goog-api-key" to key)
        if (each == null || ttsWhole) return Providers.post(url, head, body, "Gemini voice")
        val heard = Speech.StreamedSound(each)
        val r = try {
            Providers.ask(url, head, JSONObject(body.toString()).put("stream", true), "Gemini voice", 20_000) { d ->
                heard.event(d)?.let { (code, e) -> throw Gemini.Failure(Providers.explain("Gemini voice", code, e, listOf(key)), code = code) }
            }
        } catch (e: Gemini.Failure) {
            if (e.code != 400 || heard.any) throw e
            // turned down: if the same request in one go is fine, it was the streaming, not his voice, that it can't do
            return Providers.post(url, head, body, "Gemini voice").also { ttsWhole = true }
        }
        if (r == null && !heard.any) throw IllegalStateException("Gemini sent no audio")
        return r
    }
    @Volatile private var ttsWhole = false

    /** The revision a remembered voice was made under: a new design (or [Speech.VoiceCache.REV]) makes it afresh. */
    private fun rev() = Speech.VoiceCache.rev(ATLAS_DESIGN, TTS_MODEL)
    /** One remembered voice per key (a designed voice belongs to the project of the key that made it). */
    private fun cacheKey(kind: String, key: String) = "atlas_voice_${kind}@${Speech.VoiceCache.keyTag(key)}"

    /**
     * Renames voices remembered before 0.12.1 (named by their key's last 6 characters, in plain text) by the key's
     * fingerprint instead (Speech.VoiceCache.retag), so no piece of a key stays in the settings file. Run at start, after
     * the keys are unlocked (AtlasApp); does nothing once done.
     */
    fun retagCaches(ctx: Context) {
        val saved = Store.voiceSettings(ctx)
        if (saved.isEmpty()) return
        // a pool that couldn't be unlocked this run only looks empty: its voices are left for a later start (review R9)
        fun pool(id: String) = if (Providers.keysUnreadable(ctx, id)) null else Providers.keys(ctx, id).map { it.key }
        val edits = Speech.VoiceCache.retag(saved, pool("gemini"), pool(ElevenLabs.ID))
        if (edits.isNotEmpty()) Store.editSettings(ctx, edits)
    }

    /**
     * Atlas's own voice, designed on this Gemini key from [ATLAS_DESIGN] and remembered (Google keeps a designed voice
     * for a year after it was last used). Null if it can't be made; a refusal is remembered for a few hours.
     */
    private fun designedVoice(ctx: Context, key: String): String? {
        val tag = Speech.VoiceCache.keyTag(key); val now = System.currentTimeMillis()
        when (val hit = Speech.VoiceCache.read(Store.getString(ctx, cacheKey("designed", key)), rev(), tag, now)) {
            is Speech.VoiceCache.Hit.Use -> return hit.id
            Speech.VoiceCache.Hit.Refused -> return null
            Speech.VoiceCache.Hit.Miss -> {}
        }
        val body = JSONObject().put("store", true).put("voice", JSONObject()
            .put("model", TTS_MODEL).put("type", "prompted").put("display_name", "Atlas")
            .put("gender", "male").put("language_code", "en-GB")
            .put("prompted", JSONObject().put("input", ATLAS_DESIGN)))
        return try {
            val r = Providers.post("https://generativelanguage.googleapis.com/v1beta/voices", mapOf("x-goog-api-key" to key), body, "Gemini voice design")
            val id = Speech.voiceId(r)
            Store.putString(ctx, cacheKey("designed", key), Speech.VoiceCache.entry(rev(), tag, id, now))
            engineState["gemini-design"] = if (id != null) "Atlas's voice designed on Gemini" else "Gemini designed no voice"
            id
        } catch (e: Gemini.Failure) {
            Log.w(TAG, "voice design", e)
            engineState["gemini-design"] = "Gemini voice design: ${e.message}"
            // turned down (no access, bad request): not again for a few hours; a dropped connection or a busy server tries again next time
            if (!e.offline && e.code in 400..499 && e.code != 429 && e.code != 408) Store.putString(ctx, cacheKey("designed", key), Speech.VoiceCache.entry(rev(), tag, null, now))
            null
        } catch (e: Exception) { Log.w(TAG, "voice design", e); null }
    }

    /** A calm British male voice from Google's voice library, looked up once per key (and voice revision) and remembered. */
    private fun britishVoice(ctx: Context, key: String): String? {
        val tag = Speech.VoiceCache.keyTag(key); val now = System.currentTimeMillis()
        when (val hit = Speech.VoiceCache.read(Store.getString(ctx, cacheKey("library", key)), rev(), tag, now)) {
            is Speech.VoiceCache.Hit.Use -> return hit.id
            Speech.VoiceCache.Hit.Refused -> return null
            Speech.VoiceCache.Hit.Miss -> {}
        }
        // "none" is remembered only once the library has actually answered; a dropped connection tries again next time
        var answered = false
        val found = try {
            val q = "language_code=en-GB&gender=male&type=prebuilt&page_size=50"
            val con = java.net.URL("https://generativelanguage.googleapis.com/v1beta/voices?$q").openConnection() as java.net.HttpURLConnection
            try {
                con.connectTimeout = 10_000; con.readTimeout = 15_000; KeyEcho.header(con, "x-goog-api-key", key)
                val code = con.responseCode
                answered = code in 200..499 && code != 429 && code != 408
                if (code !in 200..299) null else {
                    val voices = JSONObject(con.inputStream.bufferedReader().readText()).optJSONArray("voices") ?: JSONArray()
                    val all = (0 until voices.length()).mapNotNull { voices.optJSONObject(it) }
                    fun score(v: JSONObject): Int {
                        val d = (v.optString("description") + " " + v.optString("display_name") + " " + v.optString("persona")).lowercase()
                        var sc = 0
                        listOf("calm", "refined", "sophisticat", "composed", "butler", "measured", "smooth", "warm", "deep", "narrat").forEach { if (d.contains(it)) sc += 2 }
                        if (v.optString("pitch").equals("low", true) || v.optString("pitch").equals("medium", true)) sc += 1
                        listOf("child", "young", "excit", "energetic", "cheer").forEach { if (d.contains(it)) sc -= 3 }
                        return sc
                    }
                    all.filter { it.optString("id").isNotBlank() }.maxByOrNull { score(it) }?.optString("id")
                }
            } finally { con.disconnect() }
        } catch (e: Exception) { Log.w(TAG, "voice library", e); null }
        if (found != null || answered) Store.putString(ctx, cacheKey("library", key), Speech.VoiceCache.entry(rev(), tag, found, now))
        return found
    }

    /** The longest base64 "data" string in the response: the audio. */
    internal fun findAudio(o: Any?): String? {
        var best: String? = null
        fun walk(x: Any?) {
            when (x) {
                is JSONObject -> x.keys().forEach { k -> val v = x.opt(k); if (k == "data" && v is String && v.length > (best?.length ?: 200)) best = v else walk(v) }
                is JSONArray -> for (i in 0 until x.length()) walk(x.opt(i))
            }
        }
        walk(o)
        return best
    }

    /** Raw 16-bit mono PCM to a WAV file. */
    internal fun wav(pcm: ByteArray, rate: Int): ByteArray {
        val h = java.nio.ByteBuffer.allocate(44).order(java.nio.ByteOrder.LITTLE_ENDIAN)
        h.put("RIFF".toByteArray()); h.putInt(36 + pcm.size); h.put("WAVE".toByteArray()); h.put("fmt ".toByteArray())
        h.putInt(16); h.putShort(1); h.putShort(1); h.putInt(rate); h.putInt(rate * 2); h.putShort(2); h.putShort(16)
        h.put("data".toByteArray()); h.putInt(pcm.size)
        return h.array() + pcm
    }

    // ---- OpenAI's speech endpoint, returns raw 24 kHz 16-bit PCM ("pcm" format) ----
    // (OpenAI has marked gpt-4o-mini-tts for shutdown on 6 January 2027, pointing to its Realtime API instead; until then this
    // endpoint works. If it starts failing, the phone's voice takes over by itself and Me says why.)
    private fun openAiSpeech(ctx: Context, text: String): ByteArray {
        val key = Providers.key(ctx, "openai")!!
        val c = current(ctx, "openai")
        val body = JSONObject().put("model", "gpt-4o-mini-tts").put("input", text).put("voice", c.voice)
            .put("instructions", c.style + " Natural, never robotic.").put("response_format", "pcm")
        val con = java.net.URL("https://api.openai.com/v1/audio/speech").openConnection() as java.net.HttpURLConnection
        try {
            con.requestMethod = "POST"; con.doOutput = true; con.connectTimeout = 15_000; con.readTimeout = 60_000
            KeyEcho.header(con, "Authorization", "Bearer $key"); con.setRequestProperty("Content-Type", "application/json")
            con.outputStream.use { it.write(body.toString().toByteArray()) }
            if (con.responseCode !in 200..299) throw IllegalStateException(Providers.explain("OpenAI voice", con.responseCode, con.errorStream?.use { String(it.readBytes()) } ?: "", listOf(key)))
            return con.inputStream.use { it.readBytes() }
        } finally { con.disconnect() }
    }

    // ---- the phone's own voice: the best quality English voice installed ----
    private fun system(ctx: Context, text: String, mine: Int, onDone: (() -> Unit)?) {
        val t = tts
        if (t == null || !ttsReady) {
            pending = Triple(text, mine, onDone)
            if (t == null) tts = TextToSpeech(ctx) { st ->
                ttsReady = st == TextToSpeech.SUCCESS
                if (ttsReady) { pickVoice(ctx); listen() } else { lastProblem = "the phone has no working voice installed"; tts = null }
                main.post { pending?.let { (p, m, d) -> pending = null; if (m == gen) { if (ttsReady) say(ctx, p, m, d) else d?.invoke() } } }
            }
            return
        }
        say(ctx, text, mine, onDone)
    }

    private val doneFor = mutableMapOf<String, () -> Unit>()

    private fun listen() {
        tts?.setOnUtteranceProgressListener(object : UtteranceProgressListener() {
            // "synth-…": a piece being made into a file for the finish (it plays later, through [play])
            override fun onStart(id: String?) { if (id?.startsWith("synth-") != true) speaking = true }
            override fun onDone(id: String?) { main.post { doneFor.remove(id)?.let { if (id?.startsWith("synth-") != true) speaking = false; it() } } }
            @Deprecated("Deprecated in Java") override fun onError(id: String?) { onDone(id) }
            override fun onError(id: String?, errorCode: Int) { onDone(id) }
            override fun onStop(id: String?, interrupted: Boolean) { if (id?.startsWith("synth-") != true) speaking = false }
        })
    }

    private fun say(ctx: Context, text: String, mine: Int, onDone: (() -> Unit)?) =
        if (finish(ctx)) sayFinished(ctx, text, mine, onDone) else sayPlain(ctx, text, mine, onDone)

    /**
     * The phone's voice with the finish: each piece is made into a file first (a short first piece, so it starts
     * quickly; the next is made while one plays), finished, then played like the natural voices. If the phone's voice
     * can't make files, or makes a kind the finish can't read, it simply speaks the rest as it is.
     */
    private fun sayFinished(ctx: Context, text: String, mine: Int, onDone: (() -> Unit)?) {
        phoneLanguage(ctx)
        val t = tts ?: run { sayPlain(ctx, text, mine, onDone); return }
        val app = ctx.applicationContext
        val parts = Speech.chunks(text)
        val got = arrayOfNulls<Any>(parts.size)      // a File, or FAILED
        var next = 0
        var playing = false
        var fellBack = false
        lateinit var pump: () -> Unit
        val rest = {
            if (!fellBack) { fellBack = true; got.forEach { (it as? File)?.delete() }; sayPlain(app, parts.drop(next).joinToString(" "), mine, onDone) }
        }
        fun synth(i: Int) {
            if (mine != gen || i >= parts.size) return
            val raw = File(app.cacheDir, "speech-phone-${System.nanoTime()}.wav")
            val id = "synth-$mine-$i"
            doneFor[id] = {
                Thread {
                    val f = try {
                        val b = raw.readBytes()
                        val pcm = Speech.wavPcm16Mono(b)
                        when {
                            pcm == null && b.size > 200 -> File(app.cacheDir, "speech-${System.nanoTime()}.wav").apply { writeBytes(b) }   // as it is
                            pcm == null || pcm.second.size < 200 -> null
                            else -> File(app.cacheDir, "speech-${System.nanoTime()}.wav").apply { writeBytes(wav(AudioFinish.apply(pcm.second, pcm.first), pcm.first)) }
                        }
                    } catch (e: Exception) { Log.w(TAG, "phone voice finish", e); null } finally { raw.delete() }
                    main.post {
                        if (mine != gen || fellBack) { f?.delete(); return@post }
                        got[i] = f ?: FAILED
                        if (f != null) synth(i + 1)
                        pump()
                    }
                }.start()
            }
            try {
                t.setSpeechRate(1f)   // the player sets the speed, as for the natural voices
                if (t.synthesizeToFile(parts[i], android.os.Bundle(), raw, id) != TextToSpeech.SUCCESS) { doneFor.remove(id); got[i] = FAILED; pump() }
            } catch (e: Exception) { Log.w(TAG, "phone voice to file", e); doneFor.remove(id); got[i] = FAILED; pump() }
        }
        pump = pump@{
            if (playing || fellBack || mine != gen || next >= parts.size) return@pump
            val r = got[next] ?: return@pump
            if (r !is File) { rest(); return@pump }
            playing = true
            play(app, r, mine, onEnd = { playing = false; got[next] = null; next++; if (next >= parts.size) { speaking = false; if (mine == gen) onDone?.invoke() } else pump() },
                fallback = { playing = false; rest() })
        }
        if (lastSpoke?.startsWith("the phone's voice") != true) lastSpoke = "the phone's voice"
        Log.i(TAG, "speaking with the phone's voice (natural voice: ${lastProblem ?: if (engine(ctx) == null) "none available" else "failed"})")
        synth(0)
    }

    private val FAILED = Any()
    /** The language the phone's voice is set to (null: its best English voice, see [pickVoice]). */
    private var phoneLang: String? = null
    /** The phone's voice speaks the language the user last spoke in, when the phone has that language; else English. */
    private fun phoneLanguage(ctx: Context) {
        val t = tts ?: return
        val want = Hear.lastLanguage?.takeIf { it != "en" }
        if (want == phoneLang) return
        try {
            if (want != null && t.isLanguageAvailable(Locale(want)) >= TextToSpeech.LANG_AVAILABLE) { t.setLanguage(Locale(want)); phoneLang = want }
            else if (phoneLang != null) { phoneLang = null; pickVoice(ctx) }
        } catch (e: Exception) { Log.w(TAG, "phone voice language", e) }
    }

    /** The phone's voice takes a limited length at a time, so a long reply is queued in pieces; [onDone] follows the last. */
    private fun sayPlain(ctx: Context, text: String, mine: Int, onDone: (() -> Unit)?) {
        phoneLanguage(ctx)
        val t = tts
        val fail = { speaking = false; onDone?.let { main.post { if (mine == gen) it() } }; Unit }
        if (t == null) { fail(); return }
        try {
            t.setSpeechRate(Speech.rate(speed(ctx)))
            val max = (TextToSpeech.getMaxSpeechInputLength() - 200).coerceIn(400, 1500)
            val parts = Speech.chunks(text, first = max, rest = max)
            parts.forEachIndexed { i, p ->
                val id = "atlas-$mine-$i"
                if (i == parts.lastIndex && onDone != null) doneFor[id] = { if (mine == gen) onDone() }
                if (t.speak(p, if (i == 0) TextToSpeech.QUEUE_FLUSH else TextToSpeech.QUEUE_ADD, null, id) != TextToSpeech.SUCCESS) { doneFor.remove(id); fail(); return }
            }
            if (lastSpoke?.startsWith("the phone's voice") != true) lastSpoke = "the phone's voice"
        } catch (e: Exception) { Log.w(TAG, "phone voice", e); fail() }
    }

    private fun pickVoice(ctx: Context) {
        val t = tts ?: return
        try {
            // the phone's best English voice, preferring a British one for Atlas
            val voices = t.voices?.filter { it.locale.language == "en" && !it.features.contains(TextToSpeech.Engine.KEY_FEATURE_NOT_INSTALLED) } ?: return
            // British first (as long as it isn't a rough-quality voice), then a man's voice where the phone's voice
            // engine names them (Google's British male voices), then quality; needing the network counts against
            val best = voices.maxWithOrNull(compareBy({ it.locale.country == "GB" && it.quality >= android.speech.tts.Voice.QUALITY_NORMAL },
                { Speech.britishMale(it.name) }, { it.quality }, { if (it.isNetworkConnectionRequired) 0 else 1 }, { -it.latency }))
            if (best != null) { t.voice = best; lastSpoke = "the phone's voice (${best.locale.displayCountry})" }
            t.setPitch(0.94f)   // a touch lower and calmer
        } catch (e: Exception) { Log.w(TAG, "voice choice", e) }
    }
}
