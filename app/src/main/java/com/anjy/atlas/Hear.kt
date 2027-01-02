package com.anjy.atlas

import android.annotation.SuppressLint
import android.content.Context
import android.media.AudioFormat
import android.media.AudioRecord
import android.media.MediaRecorder
import android.media.audiofx.AutomaticGainControl
import android.media.audiofx.NoiseSuppressor
import android.os.Handler
import android.os.Looper
import android.util.Base64
import android.util.Log
import org.json.JSONArray
import org.json.JSONObject
import java.io.ByteArrayOutputStream

/**
 * How Atlas hears. With a linked laptop that runs Atlas Hearing ([LaptopHear], asked first), or a Groq, OpenAI or
 * Gemini key, Atlas records what you say itself and has a speech model write it down (much more accurate with names,
 * accents and noise than the phone's own recognition, and it's told the names it should expect: yours, Atlas's, the
 * people and things in your Log). Without one, or offline, or if that fails, the phone's own speech recognition is used ([VoiceInput]), which also shows the words as you speak.
 */
object Hear {
    private const val TAG = "AtlasHear"
    const val RATE = 16_000

    /** A language to listen for ("en-GB", "fr"…), or null to let the recogniser decide. */
    fun language(ctx: Context): String? = Store.getString(ctx, "hear_lang")?.trim()?.takeIf { it.isNotEmpty() && !it.equals("auto", true) }
    fun setLanguage(ctx: Context, v: String) = Store.putString(ctx, "hear_lang", v.trim())

    /** The languages offered in Me (any other code can be set by asking Atlas). */
    val LANGUAGES = listOf("auto" to "Any", "en" to "English", "en-GB" to "English (UK)", "en-NG" to "English (Nigeria)", "fr" to "French", "es" to "Spanish",
        "pt" to "Portuguese", "ar" to "Arabic", "ha" to "Hausa", "yo" to "Yoruba", "ig" to "Igbo")

    /** Keep Listening: after a spoken answer, Atlas listens again without a tap. On unless switched off. */
    fun handsFree(ctx: Context) = !Store.getFlag(ctx, "no_hands_free")
    fun setHandsFree(ctx: Context, on: Boolean) = Store.setFlag(ctx, "no_hands_free", !on)

    /** How this person paces their speech, learned as they talk (see [Speech.Pace]). */
    fun pace(ctx: Context) = Speech.Pace.parse(Store.getString(ctx, "hear_pace"))
    private fun learnPace(ctx: Context, pauses: List<Int>) { if (pauses.isNotEmpty()) Store.putString(ctx, "hear_pace", pace(ctx).learn(pauses).save()) }
    /** "Give Me Time to Finish": a much longer pause is allowed before Atlas takes it that you've finished. */
    fun patient(ctx: Context) = Store.getFlag(ctx, "hear_patient")
    fun setPatient(ctx: Context, on: Boolean) = Store.setFlag(ctx, "hear_patient", on)
    /** How loud this person's voice usually is (mean rms of voiced frames), learned as they talk; null until it's known. */
    fun voiceLevel(ctx: Context): Float? = Store.getString(ctx, "hear_level")?.split(",")?.mapNotNull { it.toFloatOrNull() }?.takeIf { it.size == 2 && it[1] >= 3 }?.get(0)
    private fun learnLevel(ctx: Context, level: Float) {
        if (level <= 0f) return
        val (l, n) = Store.getString(ctx, "hear_level")?.split(",")?.mapNotNull { it.toFloatOrNull() }?.takeIf { it.size == 2 }?.let { it[0] to it[1] } ?: (0f to 0f)
        val w = 1f / (minOf(n, 20f) + 1f)
        Store.putString(ctx, "hear_level", "${l + (level - l) * w},${n + 1}")
    }
    /** The silence that ends what you say, for this person now (ms). */
    fun endSilenceMs(ctx: Context) = pace(ctx).endSilenceMs(patient(ctx))

    /** Words taught in "Teach Atlas Your Voice" (and added there by hand): always given to the speech model to expect. */
    fun taughtWords(ctx: Context): List<String> = (Store.getString(ctx, "hear_words") ?: "").split("\n").map { it.trim() }.filter { it.isNotEmpty() }
    fun setTaughtWords(ctx: Context, words: List<String>) = Store.putString(ctx, "hear_words", words.map { it.trim() }.filter { it.isNotEmpty() }.distinctBy { it.lowercase() }.take(60).joinToString("\n"))

    /**
     * What the last thing heard was like: its language (ISO 639-1, from the speech model) and whether the model was
     * unsure of it. Atlas's instructions take these in, so it answers in that language and checks rather than guesses.
     */
    @Volatile var lastLanguage: String? = null; private set
    @Volatile var lastUnsure = false; private set
    @Volatile private var lastAt = 0L
    @Volatile private var lastText: String? = null
    @Volatile private var lastTrust = HearSure.Trust.UNSURE
    /** Something was just heard: what, and how far to trust it. */
    internal fun note(text: String, language: String?, unsure: Boolean, trust: HearSure.Trust) {
        lastText = text.trim(); lastLanguage = language; lastUnsure = unsure || trust == HearSure.Trust.UNSURE; lastTrust = trust; lastAt = System.currentTimeMillis()
        VoiceTimes.written()
    }
    /** How far a spoken message can be trusted: only the words just heard have a trust of their own; anything else is unsure. */
    fun trustFor(text: String): HearSure.Trust = if (text.trim() == lastText && System.currentTimeMillis() - lastAt < 60_000) lastTrust else HearSure.Trust.UNSURE
    /** [lastUnsure] for a request made just now (within a minute), else false. */
    fun unsureNow() = lastUnsure && System.currentTimeMillis() - lastAt < 60_000

    /** "auto": a speech model when the laptop runs one or there's a key for one; "phone": always the phone's own recognition. */
    fun mode(ctx: Context) = if (Store.getString(ctx, "hearing") == "phone") "phone" else "auto"
    fun setMode(ctx: Context, v: String) = Store.putString(ctx, "hearing", if (v.contains("phone", true)) "phone" else "auto")

    /** After a speech model failed, the phone's recognition is used for a while. */
    @Volatile private var cloudDownUntil = 0L
    /** The same when the laptop was asked too (it may be back sooner), or was all there was. */
    @Volatile private var laptopDownUntil = 0L

    private val ORDER = listOf(LaptopHear.ID, "groq", "openai", "gemini")   // his laptop, then the cloud, fastest first
    /**
     * Pure: who is asked, in order, each with its key (the laptop needs none). [cloudInstead]: he also speaks a language
     * the laptop doesn't know and hasn't said which he's speaking, so the laptop is left out while the cloud can hear.
     */
    internal fun order(laptop: Boolean, cloudInstead: Boolean = false, key: (String) -> String?): List<Pair<String, String>> {
        val cloud = ORDER.filter { it != LaptopHear.ID }.mapNotNull { id -> key(id)?.let { id to it } }
        return if (laptop && !(cloudInstead && cloud.isNotEmpty())) listOf(LaptopHear.ID to "") + cloud else cloud
    }
    private fun engines(ctx: Context) = order(LaptopHear.available(ctx), LaptopHear.alsoSpeaks(ctx) && language(ctx) == null) { Providers.readyKey(ctx, it) }
    /** Pure: is a speech model used at [now]? After everything failed, each kind is left alone until its time. */
    internal fun modelUsable(engines: List<String>, now: Long, laptopDown: Long, cloudDown: Long) =
        (LaptopHear.ID in engines && now >= laptopDown) || (engines.any { it != LaptopHear.ID } && now >= cloudDown)

    private fun connected(ctx: Context): Boolean = try {
        val cm = ctx.getSystemService(android.net.ConnectivityManager::class.java)
        cm?.getNetworkCapabilities(cm.activeNetwork)?.hasCapability(android.net.NetworkCapabilities.NET_CAPABILITY_INTERNET) == true
    } catch (_: Exception) { true }

    /** What will do the hearing right now, for Me → Voice. */
    fun describe(ctx: Context): String {
        if (mode(ctx) == "phone") return "the phone's own speech recognition"
        return describe(engines(ctx).map { it.first })
    }
    /** Pure: the same, for these engines. */
    internal fun describe(engines: List<String>): String {
        val cloud = engines.firstOrNull { it != LaptopHear.ID }?.let { "a speech model (${Providers.byId(it)?.name ?: it})" }
        val who = when {
            LaptopHear.ID in engines -> "Qwen3-ASR on your laptop's graphics card, with " + (if (cloud != null) "$cloud as backup and the phone's own last" else "the phone's own as backup")
            cloud != null -> "$cloud, with the phone's own as backup"
            else -> return "the phone's own speech recognition (add a Groq, OpenAI or Gemini key for sharper hearing)"
        }
        return "$who. You can talk for up to 10 minutes at once"
    }

    fun usesModel(ctx: Context) = mode(ctx) == "auto" && VoiceInput.allowed(ctx) && connected(ctx) && modelUsable(engines(ctx).map { it.first }, System.currentTimeMillis(), laptopDownUntil, cloudDownUntil)

    /**
     * Something to listen with, chosen as above. Same callbacks either way; [onPartial] also gets the lines to show
     * ([HearLong.isCue]: "Listening…" only once sound really comes in) and "…" while a speech model writes it down.
     * [byItself]: Atlas opens the microphone, not he ([HearLong.easyPause]). [keep]: a recording that can't be written
     * down is kept to try again ([HearKept]); [aside]: it was said while Atlas worked, so it never pushes out one that
     * is waiting for him.
     */
    fun open(ctx: Context, afterWake: Boolean = false, keep: Boolean = true, byItself: Boolean = false, aside: Boolean = false, onPartial: (String) -> Unit, onLevel: (Float) -> Unit, onDone: (String?) -> Unit, onError: (String) -> Unit): Hearing {
        Situation.listening()   // what they say now answers what has been asked by now
        Fast.prepare(ctx)   // the line to the AI, and the files Atlas looks into, while they talk (R42)
        LocalVoice.getReady(ctx)   // the answer's voice, if it's one on this phone, loads while they talk
        val me = Any(); val done: (String?) -> Unit = { ended(me); onDone(it) }; val failed: (String) -> Unit = { ended(me); onError(it) }
        val h = if (usesModel(ctx)) Ears(ctx.applicationContext, afterWake, keep, byItself, aside, onPartial, onLevel, done, failed) else VoiceInput(ctx, onPartial, onLevel, done, failed)
        return object : Hearing by h { override fun start() { if (!aside) open = me; h.start() }; override fun cancel() { ended(me); h.cancel() } }
    }
    /** The microphone is open for him now (not beside Atlas's work). */
    val listening get() = open != null
    @Volatile private var open: Any? = null
    private fun ended(who: Any) { if (open === who) { open = null; Conversation.micClosed() } }

    /** Where the wake listener (its own process) leaves what was said right after "Hey Atlas". */
    fun tailFile(ctx: Context) = java.io.File(ctx.filesDir, "wake-tail.pcm")

    /**
     * The speech service's connection, opened ahead of time (on "Hey Atlas", while you're still talking), so the
     * words are written down sooner once you stop. Cheap: no audio, no charge. With the laptop first, it also finds
     * out whether the laptop is there, and the cloud's connection is still opened: it's the backup.
     */
    fun prewarm(ctx: Context) {
        val app = ctx.applicationContext
        if (mode(ctx) == "auto" && LaptopHear.wanted(ctx) && connected(ctx)) Thread { LaptopHear.lookUp(app) }.start()
        if (!usesModel(ctx)) return
        Thread {
            try {
                val (id, key) = engines(app).firstOrNull { it.first != LaptopHear.ID } ?: return@Thread
                val url = when (id) { "groq" -> "https://api.groq.com/openai/v1/models"; "openai" -> "https://api.openai.com/v1/models"; else -> "https://generativelanguage.googleapis.com/v1beta/models?pageSize=1" }
                val con = java.net.URL(url).openConnection() as java.net.HttpURLConnection
                con.requestMethod = "HEAD"; con.connectTimeout = 5_000; con.readTimeout = 5_000
                if (id == "gemini") con.setRequestProperty("x-goog-api-key", key) else con.setRequestProperty("Authorization", "Bearer $key")
                con.responseCode   // the connection is kept for the real request
            } catch (_: Exception) {}
        }.start()
    }

    /**
     * Names and words Atlas should expect to hear, so they're spelled right: "Atlas", your name, the words you taught
     * it, your favourite contacts' names, names from your Log. Whisper reads at most 224 tokens of it, so it's kept short.
     */
    fun hint(ctx: Context): String = try {
        val own = mutableListOf("Atlas")
        val log = mutableListOf<String>()
        Store.read(ctx) { st ->
            st.settings.name.trim().takeIf { it.isNotEmpty() }?.let { own.add(it) }
            (st.memories.takeLast(40).map { it.text } + st.tasks.takeLast(40).map { it.title }).forEach { log.addAll(names(it)) }
        }
        Speech.hintOf(listOf(own, taughtWords(ctx), contactNames(ctx), log), chars = 500)
    } catch (e: Exception) { "Atlas" }

    @Volatile private var contactsCache: Pair<Long, List<String>>? = null
    /** First names of the people starred in the phone's contacts (only with the contacts permission); kept for ten minutes. */
    private fun contactNames(ctx: Context): List<String> {
        contactsCache?.let { (at, l) -> if (System.currentTimeMillis() - at < 600_000L) return l }
        val out = LinkedHashSet<String>()
        try {
            if (ctx.checkSelfPermission(android.Manifest.permission.READ_CONTACTS) == android.content.pm.PackageManager.PERMISSION_GRANTED) {
                ctx.contentResolver.query(android.provider.ContactsContract.Contacts.CONTENT_URI, arrayOf(android.provider.ContactsContract.Contacts.DISPLAY_NAME_PRIMARY),
                    "${android.provider.ContactsContract.Contacts.STARRED} = 1", null, "${android.provider.ContactsContract.Contacts.DISPLAY_NAME_PRIMARY} ASC")?.use { c ->
                    while (c.moveToNext() && out.size < 15) c.getString(0)?.trim()?.split(" ")?.firstOrNull()?.takeIf { it.length >= 2 && it.first().isLetter() }?.let { out.add(it) }
                }
            }
        } catch (e: Exception) { Log.w(TAG, "contacts for hearing", e) }
        return out.toList().also { contactsCache = System.currentTimeMillis() to it }
    }

    /** Capitalised words that aren't just the start of a sentence: likely names. */
    internal fun names(text: String): List<String> {
        val out = mutableListOf<String>()
        val words = text.split(Regex("""\s+"""))
        for ((i, raw) in words.withIndex()) {
            val w = raw.trim { !it.isLetterOrDigit() }
            if (w.length < 3 || !w[0].isUpperCase() || w.drop(1).none { it.isLowerCase() }) continue
            val startsSentence = i == 0 || words[i - 1].lastOrNull()?.let { it == '.' || it == '!' || it == '?' || it == ':' } == true
            if (!startsSentence) out.add(w)
        }
        return out
    }

    /** [wav], a piece of [rec], written down by the laptop or the speech models there are keys for, in order ([HearWrite.piece]). Throws when none can. */
    private fun transcribe(ctx: Context, rec: Recording, wav: ByteArray, hint: String, go: () -> Boolean): Speech.Transcript {
        val all = engines(ctx).filter { it.first != LaptopHear.ID || !rec.notForLaptop }
        return HearWrite.piece(all.map { it.first }, go) { i ->
            val (id, key) = all[i]
            if (id == LaptopHear.ID) return@piece try { LaptopHear.transcribe(ctx, wav, hint, language(ctx), go) } catch (e: LaptopHear.Unsupported) { rec.notForLaptop = true; throw e }
            try {
                when (id) {
                    // the full large-v3 (Groq: 10.3% word error rate against 12% for turbo), with its scores and the language it heard
                    "groq" -> Speech.heardFrom(whisper("https://api.groq.com/openai/v1/audio/transcriptions", key, "whisper-large-v3", wav, hint, language(ctx), "Groq", verbose = true))
                    "openai" -> Speech.heardFrom(openAi(key, wav, hint, language(ctx), go))
                    else -> gemini(ctx, key, wav, hint)
                }.also { Providers.worked(ctx, id, key) }
            } catch (e: Gemini.Failure) {
                Log.w(TAG, "$id couldn't transcribe: ${e.message}")
                if (Providers.keyExhausted(e)) Providers.rest(ctx, id, key, e.code, e.message ?: "")
                throw e
            }
        }
    }

    /** A recording's words ([HearWrite.down]). */
    private fun writeDown(ctx: Context, rec: Recording, afterWake: Boolean = false, go: () -> Boolean = { true }): Speech.Transcript {
        val hint = hint(ctx)
        return HearWrite.down(rec, hint, afterWake, go) { transcribe(ctx, rec, Voice.wav(it, RATE), hint, go) }
    }
    /** A service that couldn't be reached or was busy is asked again after these waits, before the recording is kept. */
    private val RETRY_MS = longArrayOf(2000, 5000)

    /** A kept recording written down now ("" when it held no words); only the pieces still missing are sent. Its words count as unsure ([HearSure.late]). */
    fun retryKept(ctx: Context, id: String): String {
        val rec = HearKept.open(ctx, id) ?: throw IllegalStateException("that recording is gone")
        LaptopHear.rested(); LaptopHear.lookUp(ctx)   // he asked for it: the laptop is looked for again
        val got = try { HearSure.late(writeDown(ctx, rec)) } catch (e: Exception) { HearKept.keepAgain(ctx, id, rec); throw e }
        HearKept.drop(ctx, id); cloudDownUntil = 0L; laptopDownUntil = 0L
        if (got.text.isNotBlank()) note(got.text, got.language ?: iso(language(ctx)), got.unsure, got.trust)
        return got.text
    }

    /**
     * OpenAI's newest speech model (gpt-transcribe: takes the names as keywords and the language as a list), then the
     * older ones its account may still have. A model OpenAI turns down is skipped from then on, until Atlas restarts.
     */
    private val OPENAI_MODELS = listOf("gpt-transcribe", "gpt-4o-mini-transcribe", "whisper-1")
    @Volatile private var openAiSkip = 0
    @Volatile private var openAiScores = true
    private fun openAi(key: String, wav: ByteArray, hint: String, lang: String?, go: () -> Boolean): String {
        var i = openAiSkip.coerceAtMost(OPENAI_MODELS.lastIndex)
        while (true) {
            val model = OPENAI_MODELS[i]
            if (!go()) throw HearWrite.Stopped()
            fun ask(scores: Boolean) = whisper("https://api.openai.com/v1/audio/transcriptions", key, model, wav, hint, lang, "OpenAI", newer = model == "gpt-transcribe", verbose = model.startsWith("whisper"), scores = scores)
            try {
                val scores = openAiScores && !model.startsWith("whisper")   // (Whisper's own scores come with verbose_json)
                return try { ask(scores) } catch (e: Gemini.Failure) {
                    // an account that can't have the scores still gets the words
                    if (!scores || e.code != 400) throw e
                    if (!go()) throw HearWrite.Stopped()
                    ask(false).also { openAiScores = false }
                }
            } catch (e: Gemini.Failure) {
                if ((e.code == 404 || e.code == 400) && i < OPENAI_MODELS.lastIndex) { i++; openAiSkip = i; continue }
                throw e
            }
        }
    }

    /** The two-letter language code to tell a speech model, or null. */
    internal fun iso(lang: String?): String? = lang?.take(2)?.lowercase()?.takeIf { it.length == 2 && it.all { c -> c.isLetter() } }

    /**
     * The OpenAI-style transcription endpoint (OpenAI, Groq): a multipart form with the sound file. [newer]: OpenAI's
     * gpt-transcribe, which takes the expected names as `keywords` and the language as `languages` (a list).
     */
    internal fun whisper(url: String, key: String, model: String, wav: ByteArray, hint: String, lang: String?, service: String, newer: Boolean = false, verbose: Boolean = false, scores: Boolean = false): String {
        val boundary = "atlas" + System.nanoTime()
        val out = ByteArrayOutputStream()
        fun field(name: String, value: String) = out.write("--$boundary\r\nContent-Disposition: form-data; name=\"$name\"\r\n\r\n$value\r\n".toByteArray())
        field("model", model); field("response_format", if (verbose) "verbose_json" else "json")
        if (scores) field("include[]", "logprobs")   // how sure it was of each word
        if (!newer) field("temperature", "0")
        if (hint.isNotBlank()) field("prompt", hint)
        if (newer) {
            hint.split(", ").map { it.trim() }.filter { it.isNotEmpty() }.take(30).forEach { field("keywords[]", it) }
            iso(lang)?.let { field("languages[]", it) }
        } else iso(lang)?.let { field("language", it) }
        out.write("--$boundary\r\nContent-Disposition: form-data; name=\"file\"; filename=\"speech.wav\"\r\nContent-Type: audio/wav\r\n\r\n".toByteArray())
        out.write(wav); out.write("\r\n--$boundary--\r\n".toByteArray())
        val con = try { java.net.URL(url).openConnection() as java.net.HttpURLConnection } catch (e: Exception) { throw Gemini.Failure("Couldn't reach $service.", offline = true) }
        try {
            con.requestMethod = "POST"; con.doOutput = true; con.connectTimeout = 10_000; con.readTimeout = 30_000
            KeyEcho.header(con, "Authorization", "Bearer $key") { Gemini.Failure("That $service key isn't valid: it $it", code = 400) }; con.setRequestProperty("Content-Type", "multipart/form-data; boundary=$boundary")
            con.setFixedLengthStreamingMode(out.size())
            val code = try { con.outputStream.use { out.writeTo(it) }; con.responseCode } catch (e: java.io.IOException) { throw Gemini.Failure("Couldn't reach $service.", offline = true) }
            if (code !in 200..299) throw Gemini.Failure(Providers.explain("$service hearing", code, con.errorStream?.use { String(it.readBytes()) } ?: "", listOf(key)), code = code)
            return con.inputStream.use { String(it.readBytes()) }   // the whole answer: [Speech.heardFrom] reads it
        } finally { con.disconnect() }
    }

    /** Gemini listens to the sound itself and writes down what was said. */
    private fun gemini(ctx: Context, key: String, wav: ByteArray, hint: String): Speech.Transcript {
        val model = Providers.byId("gemini")?.let { Providers.model(ctx, it) } ?: Gemini.DEFAULT_MODEL
        val ask = "Write down exactly what is said in this recording, in the language spoken. Output only the words: no quotes, no notes, no timestamps. " +
            "If nobody speaks, output nothing at all." + (if (hint.isNotBlank()) " Names that may come up: $hint." else "")
        val body = JSONObject()
            .put("contents", JSONArray().put(JSONObject().put("role", "user").put("parts", JSONArray()
                .put(JSONObject().put("text", ask))
                .put(JSONObject().put("inline_data", JSONObject().put("mime_type", "audio/wav").put("data", Base64.encodeToString(wav, Base64.NO_WRAP)))))))
            .put("generationConfig", JSONObject().put("temperature", 0).apply { if (model.startsWith("gemini-3")) put("thinkingConfig", JSONObject().put("thinkingLevel", "low")) })
        val r = Providers.post(Gemini.ENDPOINT + model + ":generateContent", mapOf("x-goog-api-key" to key), body, "Gemini hearing")
        val said = r.optJSONArray("candidates")?.optJSONObject(0); val trust = HearSure.geminiTrust(said)
        val parts = said?.optJSONObject("content")?.optJSONArray("parts") ?: return Speech.Transcript("")
        val text = (0 until parts.length()).mapNotNull { parts.optJSONObject(it) }.filter { !it.optBoolean("thought") }.joinToString("") { it.optString("text") }.trim()
        return Speech.Transcript(text, null, trust == HearSure.Trust.UNSURE, trust)
    }

    /**
     * Records what's said (until you stop talking, see [Speech.Endpointer]) and has a speech model write it down.
     * If that fails, the recording is kept, and the phone's own recognition is used for the next ten minutes
     * (two, once the laptop is there again).
     */
    private class Ears(
        private val ctx: Context,
        private val afterWake: Boolean,
        private val keep: Boolean,
        private val byItself: Boolean,
        private val aside: Boolean,
        private val onPartial: (String) -> Unit,
        private val onLevel: (Float) -> Unit,
        private val onDone: (String?) -> Unit,
        private val onError: (String) -> Unit
    ) : Hearing {
        private val main = Handler(Looper.getMainLooper())
        @Volatile private var stop = false          // finish(): use what there is
        @Volatile private var cancelled = false
        private var thread: Thread? = null

        @SuppressLint("MissingPermission")
        override fun start() {
            if (!VoiceInput.allowed(ctx)) { onError("Atlas needs the microphone. Allow it and try again."); return }
            thread = Thread({
                // while he talks, the link listens: whether the laptop is there is known by the time he stops
                val along = LaptopHear.wanted(ctx)
                if (along) { Link.init(ctx); Link.setActive(true) }
                try { run() } finally { if (along) Link.setActive(false) }
            }, "atlas-ears").also { it.start() }
        }

        override fun finish() { stop = true }
        override fun cancel() { cancelled = true; stop = true }

        private fun toMain(f: () -> Unit) = main.post { if (!cancelled) f() }

        @SuppressLint("MissingPermission")
        private fun run() {
            val frame = RATE * Speech.FRAME_MS / 1000
            var rec: AudioRecord? = null
            var ns: NoiseSuppressor? = null; var agc: AutomaticGainControl? = null
            val pcm = ByteArrayOutputStream()
            val loud = ByteArrayOutputStream()   // per frame: 1 for voice
            val ep = Speech.Endpointer(endSilenceMs = endSilenceMs(ctx), minVoice = Speech.minVoiceFor(voiceLevel(ctx)), byItself = byItself)
            var cued: String? = null
            var verdict = Speech.Heard.GOING
            var usedTail = false
            // after "Hey Atlas": the wake listener kept what was said after the phrase until it let go of the
            // microphone; it goes first, so nothing said in that moment is lost
            if (afterWake) {
                val f = tailFile(ctx)
                val until = System.currentTimeMillis() + 1500
                while (!cancelled && System.currentTimeMillis() < until && !(f.exists() && Speech.tailFresh(f.lastModified(), System.currentTimeMillis()))) Thread.sleep(40)
                try {
                    if (f.exists() && Speech.tailFresh(f.lastModified(), System.currentTimeMillis())) {
                        val tail = f.readBytes()
                        val step = frame * 2
                        val sh = ShortArray(frame)
                        var i = 0
                        while (i + step <= tail.size && verdict == Speech.Heard.GOING) {
                            java.nio.ByteBuffer.wrap(tail, i, step).order(java.nio.ByteOrder.LITTLE_ENDIAN).asShortBuffer().get(sh)
                            pcm.write(tail, i, step)
                            verdict = ep.feed(Speech.rms(sh)); loud.write(if (ep.loud) 1 else 0)
                            i += step
                        }
                        Log.i(TAG, "kept ${tail.size / 2 * 1000 / RATE} ms said right after the wake word")
                        usedTail = tail.isNotEmpty()
                    }
                } catch (e: Exception) { Log.w(TAG, "wake tail", e) } finally { f.delete() }
            }
            try {
                val min = AudioRecord.getMinBufferSize(RATE, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT)
                // the wake word may be letting go of the microphone at this very moment: give it a few tries
                for (attempt in 0 until 4) {
                    val r = AudioRecord(MediaRecorder.AudioSource.VOICE_RECOGNITION, RATE, AudioFormat.CHANNEL_IN_MONO, AudioFormat.ENCODING_PCM_16BIT, maxOf(min, frame * 2 * 10))
                    // startRecording throws while another app holds the microphone: let this one go before trying again,
                    // or it keeps the microphone open until it's garbage-collected
                    val ok = try { r.state == AudioRecord.STATE_INITIALIZED && run { r.startRecording(); r.recordingState == AudioRecord.RECORDSTATE_RECORDING } }
                        catch (e: Exception) { Log.w(TAG, "microphone busy", e); false }
                    if (ok) { rec = r; break }
                    try { r.release() } catch (_: Exception) {}
                    if (cancelled) return
                    Thread.sleep(250)
                }
                val r = rec ?: run { toMain { onError("The microphone is busy. Try again in a moment.") }; return }
                try { if (NoiseSuppressor.isAvailable()) ns = NoiseSuppressor.create(r.audioSessionId)?.also { it.enabled = true } } catch (_: Exception) {}
                try { if (AutomaticGainControl.isAvailable()) agc = AutomaticGainControl.create(r.audioSessionId)?.also { it.enabled = true } } catch (_: Exception) {}
                val buf = ShortArray(frame)
                val bytes = ByteArray(frame * 2)
                var shown = 0f
                // (everything was already said in the moment after the wake word: nothing more to record)
                while (!stop && verdict == Speech.Heard.GOING) {
                    var got = 0
                    while (got < frame && !stop) { val n = r.read(buf, got, frame - got); if (n <= 0) { stop = true; break }; got += n }
                    if (got < frame) break
                    java.nio.ByteBuffer.wrap(bytes).order(java.nio.ByteOrder.LITTLE_ENDIAN).asShortBuffer().put(buf)
                    pcm.write(bytes)
                    val level = Speech.rms(buf)
                    verdict = ep.feed(level); loud.write(if (ep.loud) 1 else 0)
                    // "Listening…" with the first sound that arrives, never before; "Still listening…" in a long pause or a long talk
                    val c = HearLong.cue(ep.ms, ep.pausing, byItself)
                    if (verdict == Speech.Heard.GOING && c != cued) { cued = c; toMain { onPartial(c) } }
                    val l = (level * 9f).coerceIn(0f, 1f); shown += (l - shown) * 0.5f
                    val s = shown; toMain { onLevel(s) }
                }
            } catch (e: Exception) {
                Log.w(TAG, "recording", e)
                if (pcm.size() == 0) { toMain { onError("The microphone isn't working right now.") }; return }
            } finally {
                try { ns?.release() } catch (_: Exception) {}
                try { agc?.release() } catch (_: Exception) {}
                try { rec?.stop() } catch (_: Exception) {}
                try { rec?.release() } catch (_: Exception) {}
            }
            toMain { onLevel(0f) }
            if (cancelled) return
            if (verdict == Speech.Heard.NOTHING || ep.speechMs < 150) { toMain { onDone(null) }; return }
            // only the part with the voice in it (and a little either side) is sent
            val all = pcm.toByteArray()
            val first = (ep.startFrame - 15).coerceIn(0, loud.size())
            val voice = loud.toByteArray()
            val said = Recording(all.copyOfRange((first * frame * 2).coerceAtMost(all.size), all.size), BooleanArray(voice.size - first) { voice[first + it].toInt() == 1 }, ep.speechMs)
            VoiceTimes.ended((voice.size - 1 - voice.indexOfLast { it.toInt() == 1 }) * Speech.FRAME_MS.toLong())
            toMain { onPartial(if (ep.full) HearLong.FULL else HearLong.WRITING) }
            var tries = 0
            while (true) {
                try {
                    val heard = writeDown(ctx, said, usedTail) { !cancelled }
                    if (cancelled) return
                    if (heard.text.isNotBlank()) {
                        learnPace(ctx, ep.pauses.toList()); learnLevel(ctx, ep.voiceLevel)
                        note(heard.text, heard.language ?: iso(language(ctx)), heard.unsure, heard.trust)
                    }
                    toMain { onDone(heard.text.ifBlank { null }) }
                    return
                } catch (e: Exception) {
                    if (cancelled) return
                    // not reached, busy, or the service's own fault: it may work in a moment
                    val f = e as? Gemini.Failure
                    if (tries < RETRY_MS.size && f != null && (f.offline || f.code == 408 || f.code == 429 || f.code >= 500)) {
                        toMain { onPartial(HearLong.AGAIN) }
                        Thread.sleep(RETRY_MS[tries++])
                        if (cancelled) return
                        continue
                    }
                    cloudDownUntil = System.currentTimeMillis() + 10 * 60_000L; laptopDownUntil = System.currentTimeMillis() + 2 * 60_000L
                    val kept = keep && HearKept.keep(ctx, said, aside)
                    val why = if (f?.offline == true) "I couldn't reach the internet to make that out." else "I couldn't make that out just now."
                    toMain { onError(if (kept) "$why I kept the recording: try again from its notification or in Me, Voice." else "$why Say it again and I'll use the phone's own hearing.") }
                    return
                }
            }
        }
    }
}
