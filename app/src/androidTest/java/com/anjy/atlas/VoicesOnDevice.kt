package com.anjy.atlas

import android.app.ActivityManager
import android.app.Instrumentation
import android.content.Intent
import android.graphics.Bitmap
import android.os.SystemClock
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.widget.TextView
import java.io.File

/**
 * Voices on real Android: the section worked by real touches against a stand-in server, then George himself, downloaded as the user would
 * and made to speak. Sound files, times and pictures go to [out], which the workflow keeps. An emulator's speed says little about a phone's.
 */
object VoicesOnDevice {
    /** The far end of every download: the emulator has no network, so the CI machine fetched the very files of the list, and hands them over on this phone's own 127.0.0.1
     *  (tools/ci/voice-shelf.py). What comes is checked, resumed and put away by the app's own code; only the way over https to the real server isn't walked here. */
    private fun shelf(url: String, from: Long) = (java.net.URL("http://127.0.0.1:8766/?u=" + java.net.URLEncoder.encode(url, "UTF-8")).openConnection() as java.net.HttpURLConnection).apply {
        connectTimeout = 20_000; readTimeout = 30_000; setRequestProperty("Accept-Encoding", "identity"); if (from > 0) setRequestProperty("Range", "bytes=$from-") }
    private const val SAMPLE = "Good day. I'm Atlas. This is how I sound. What can I do for you?"

    fun run(ins: Instrumentation, out: File, check: (String, Boolean, Any?) -> Unit) {
        val ctx = ins.targetContext; out.mkdirs()
        fun <T> main(f: () -> T): T { var r: Result<T>? = null; ins.runOnMainSync { r = runCatching(f) }; return r!!.getOrThrow() }
        fun until(ms: Long, f: () -> Boolean): Boolean { val end = SystemClock.uptimeMillis() + ms; while (SystemClock.uptimeMillis() < end) { if (f()) return true; SystemClock.sleep(100) }; return f() }
        fun memory(): Int { val am = ctx.getSystemService(ActivityManager::class.java); val p = am.runningAppProcesses?.firstOrNull { it.processName.endsWith(":voice") } ?: return 0; return am.getProcessMemoryInfo(intArrayOf(p.pid))[0].totalPss / 1024 }
        val list = LocalVoice.list(ctx); val george = list.voices.first { it.id == list.default }; val store = LocalVoice.store(ctx); val server = StandInServer()
        val notes = StringBuilder(); fun note(s: String) { notes.append(s).append('\n'); File(out, "voices.txt").writeText(notes.toString()) }
        note("Android ${android.os.Build.VERSION.SDK_INT}, ${android.os.Build.SUPPORTED_ABIS[0]}, ${Runtime.getRuntime().availableProcessors()} cores, ${DeviceProfiler.read(ctx).totalRamMb} MB")

        val home = ins.startActivitySync(Intent(ctx, MainActivity::class.java).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) as MainActivity
        RealHand.standIn = { RealHand.By.HAND }   // these touches stand for his finger; that only his finger counts is HandOnDevice's
        try {
            main { home.tab = 2; home.render() }
            fun views(): List<TextView> { val l = mutableListOf<TextView>(); fun go(v: View) { if (v is TextView && v.isShown) l.add(v); if (v is ViewGroup) for (i in 0 until v.childCount) go(v.getChildAt(i)) }; go(home.window.decorView); return l }
            fun find(what: String) = views().lastOrNull { it.contentDescription?.toString() == what } ?: views().lastOrNull { it.text.toString() == what }
            fun shows(what: String) = main { views().any { it.text.toString().contains(what) } }
            /** A real touch on [what] ("Download George"), brought up first. False: it isn't there. */
            fun tap(what: String): Boolean {
                fun at() = main { find(what)?.let { v -> v.requestRectangleOnScreen(android.graphics.Rect(0, -v.height * 2, v.width, v.height * 4), true); val p = IntArray(2); v.getLocationOnScreen(p); p[0] + v.width / 2f to p[1] + v.height / 2f } }
                at() ?: return false; SystemClock.sleep(900); val (x, y) = at() ?: return false
                val t = SystemClock.uptimeMillis()
                for (a in listOf(MotionEvent.ACTION_DOWN, MotionEvent.ACTION_UP)) { val e = MotionEvent.obtain(t, SystemClock.uptimeMillis(), a, x, y, 0); ins.sendPointerSync(e); e.recycle() }
                SystemClock.sleep(500); return true
            }
            fun picture(name: String) { SystemClock.sleep(700); ins.uiAutomation.takeScreenshot()?.let { b -> File(out, "$name.png").outputStream().use { b.compress(Bitmap.CompressFormat.PNG, 90, it) } } }
            fun up() { main { find(george.name)?.let { it.requestRectangleOnScreen(android.graphics.Rect(0, -it.height * 8, it.width, it.height * 14), true) } } }
            fun fresh() = main { home.render(keepScroll = true) }

            check("no voice but the backup, Daniel, is put forward: a closed list", main { list.voices.none { it.id != LocalVoice.DANIEL && find(it.name) != null } && find("Daniel") != null } && LocalVoice.used(ctx) == null, main { views().map { it.text } }.takeLast(60)); picture("voices-closed")
            check("the list opens", tap("More Voices (${list.voices.size - 1})") && main { list.voices.all { find("Hear ${it.name}") != null } }, null)

            // ---- a phone with too little memory (this emulator is one) is told so, and can't download
            if (LocalVoice.unfit(ctx) != null) {
                check("too little memory: it says why and offers no download", shows("needs a phone with 4 GB") && main { find("Download George") } == null, LocalVoice.unfit(ctx)); up(); picture("voices-small-phone")
            }
            // the emulator's own network can look like mobile data, or not be up yet; then a download asks first, which is tried further down
            val counted = LocalVoice.metered(ctx); note("the emulator's network costs money: $counted"); LocalVoice.mobile = { false }
            LocalVoice.roomy = true; fresh()

            check("Hear plays his sample, with nothing downloaded", tap("Hear George") && until(5_000) { Voice.speaking } && until(20_000) { !Voice.speaking && !Voice.busy } && LocalVoice.used(ctx) == null && !store.ready(george), Voice.lastProblem)

            // ---- the section, against a server on this machine
            check("George is offered, and nothing has been fetched", main { find("Download George") } != null && LocalVoice.used(ctx) == null && Voice.engine(ctx) != LocalVoice.ID, main { views().map { it.text } }.takeLast(60))
            up(); picture("voices-before")
            LocalVoice.fetcher = { server.fetch(it) }
            tap("Download George"); until(20_000) { LocalVoice.job == null }
            check("a server without the file: nothing is there, and it says so", !store.ready(george) && LocalVoice.said[george.id]?.contains("404") == true && shows("404"), "${LocalVoice.said}, the network costs money: $counted")
            // his own small file is right, the big one is damaged
            server.files["bm_george.bin"] = ByteArray(george.files[0].size.toInt()); fresh()
            tap("Download George"); until(30_000) { LocalVoice.job == null }
            check("a damaged file is thrown away", !store.has(george.files[0]) && !store.part(george.files[0]).exists() && shows("damaged"), LocalVoice.said)
            // while the AI's own touch is on its way, the same press does nothing (OwnScreen)
            server.asked.clear(); val n = OwnScreen.enter(); try { tap("Download George") } finally { OwnScreen.leave(n) }
            check("the AI's touch starts no download", server.asked.isEmpty() && LocalVoice.job == null, server.asked); SystemClock.sleep(1000)
            LocalVoice.fetcher = { VoiceFetch(it, open = ::shelf) }; LocalVoice.said.clear(); fresh()

            // ---- George himself, stopped once on the way
            tap("Download George"); check("the download runs", until(30_000) { (LocalVoice.job?.here ?: 0) > 8_000_000 }, LocalVoice.said); up(); picture("voices-downloading")
            LocalVoice.download(ctx, list.voices[1]) {}; check("one download at a time", LocalVoice.job?.id == george.id && !store.started(list.voices[1]), LocalVoice.job?.id)
            check("no Delete while one runs, and pressing it anyway does nothing", main { find("Delete George") } == null && run { LocalVoice.delete(ctx, george); store.started(george) && LocalVoice.job != null }, null)
            tap("Cancel"); until(10_000) { LocalVoice.job == null }; val kept = store.begun(george)
            check("Cancel stops it; what came is kept but is no voice", kept > 0 && !store.ready(george) && LocalVoice.used(ctx) == null, kept); fresh(); up(); picture("voices-stopped")
            // R21-R19: begun on Wi-Fi, it doesn't go on over mobile data by itself; on mobile data, pressing asks first
            tap("Continue George"); val was = until(60_000) { (LocalVoice.job?.here ?: 0) > kept + 4_000_000 }; LocalVoice.mobile = { true }
            check("Wi-Fi goes: the download stops and says so, and what came is kept", was && until(10_000) { LocalVoice.job == null } && LocalVoice.said[george.id]?.contains("mobile data") == true && store.begun(george) > kept && !store.ready(george), LocalVoice.said)
            fresh(); check("on mobile data Continue asks first", tap("Continue George") && shows("Download on Mobile Data?") && LocalVoice.job == null, LocalVoice.job?.id); tap("Not Now"); SystemClock.sleep(800)
            check("Not Now downloads nothing", LocalVoice.job == null, null); LocalVoice.mobile = { false }; LocalVoice.said.clear(); fresh()
            check("Continue is offered", tap("Continue George"), main { views().map { it.text } }.takeLast(60))
            until(600_000) { LocalVoice.job == null }
            check("George is here", store.ready(george), LocalVoice.said[george.id]); if (!store.ready(george)) return
            check("he isn't used until Use is pressed", LocalVoice.used(ctx) == null && Voice.engine(ctx) != LocalVoice.ID, Voice.engine(ctx)); fresh(); up(); picture("voices-ready")

            // his voice stays his voice: with a key and a choice made as in 0.12.5, and George fully here, the same voice is the one that speaks
            // (the key is made up, and nothing is said while it's there)
            Providers.addKey(ctx, "gemini", "AIza-made-up-for-the-test-0000000000000"); Store.putString(ctx, "voice_engine", "gemini")
            check("after the update his voice is the one he had", Voice.engine(ctx) == "gemini" && Voice.current(ctx).id == "atlas" && Voice.currentLabel(ctx) == "Atlas", "${Voice.engine(ctx)} ${Voice.currentLabel(ctx)}")
            LocalVoice.use(ctx, george.id); val on = Voice.engine(ctx); LocalVoice.use(ctx, null)
            check("Use changes it, Stop Using gives it back", on == LocalVoice.ID && Voice.engine(ctx) == "gemini" && Voice.currentLabel(ctx) == "Atlas", "$on, then ${Voice.engine(ctx)}")
            // R21-R11: from every way in, the voice he had is the one that comes back, and the first to take over
            Providers.addKey(ctx, ElevenLabs.ID, "sk-made-up-for-the-test-00000000000000"); LocalVoice.use(ctx, george.id); Voice.setEngine(ctx, ElevenLabs.ID); LocalVoice.use(ctx, george.id); LocalVoice.use(ctx, george.id); LocalVoice.use(ctx, null)
            check("George, then ElevenLabs, then George twice, Stop Using: ElevenLabs", Voice.engine(ctx) == ElevenLabs.ID, Voice.engine(ctx))
            LocalVoice.use(ctx, george.id); LocalVoice.patience = 0.0; runCatching { LocalVoice.speech(ctx, "Hello.", true) }; LocalVoice.patience = 1.0
            check("he fails: the voice he had takes over, not the first on the list", LocalVoice.problem != null && Voice.engine(ctx) == ElevenLabs.ID && Voice.engines(ctx).none { it == LocalVoice.ID }, "${LocalVoice.problem} ${Voice.engine(ctx)}")
            Voice.setEngine(ctx, "gemini"); LocalVoice.use(ctx, george.id); LocalVoice.patience = 0.0; runCatching { LocalVoice.speech(ctx, "Hello.", true) }; LocalVoice.patience = 1.0
            check("and Gemini, when that was his, though ElevenLabs comes first on the list", Voice.engine(ctx) == "gemini", Voice.engine(ctx))
            Voice.setEngine(ctx, "gemini"); LocalVoice.use(ctx, list.voices[2].id)
            check("a chosen voice that isn't here: his own speaks, not George", Voice.engine(ctx) == "gemini" && store.ready(george), Voice.engine(ctx)); LocalVoice.use(ctx, null)
            Voice.setNatural(ctx, false); LocalVoice.use(ctx, george.id); val all = Voice.engines(ctx)
            check("with Natural Voice off, only George is there to speak", all == listOf(LocalVoice.ID), all)
            LocalVoice.use(ctx, null); check("and it comes back", !Voice.natural(ctx) && Voice.engine(ctx) == null, Voice.engine(ctx))
            Voice.setNatural(ctx, true); LocalVoice.use(ctx, george.id); Voice.setNatural(ctx, false); check("Natural Voice turned off: only the backup is left, at once, and it stays off", Voice.engine(ctx) == null && !Voice.natural(ctx) && LocalVoice.chosen(ctx) == null, Voice.engine(ctx))
            Voice.setNatural(ctx, true); check("turned on again, his own voice speaks, not George", Voice.engine(ctx) == "gemini", Voice.engine(ctx))
            Voice.setNatural(ctx, true); Providers.removeKey(ctx, ElevenLabs.ID, "sk-made-up-for-the-test-00000000000000")
            Providers.removeKey(ctx, "gemini", "AIza-made-up-for-the-test-0000000000000"); Store.putString(ctx, "voice_engine", "")

            // ---- speaking
            LocalVoice.patience = 20.0   // the emulator is no phone: slow is fine here, and measured
            Store.setFlag(ctx, "voice_natural", false); LocalVoice.use(ctx, george.id); check("Use works with Natural Voice off, and leaves that as it is", Voice.engine(ctx) == LocalVoice.ID && !Voice.natural(ctx), Voice.engine(ctx))
            LocalVoice.use(ctx, null); check("and going back leaves it as it was", !Voice.natural(ctx) && Voice.engine(ctx) == null, null); Store.setFlag(ctx, "voice_natural", true)
            LocalVoice.use(ctx, george.id)
            val lines = listOf("Good evening, Anjy.", "I've cleared your inbox and moved the meeting to Thursday at 21:30.", "The laptop costs £1,250.50, which Chidinma says is a fair price for sixteen gigabytes.")
            var best = Double.MAX_VALUE
            for ((i, line) in lines.withIndex()) {
                val t0 = SystemClock.elapsedRealtime(); val (rate, pcm) = LocalVoice.speech(ctx, line, i == 0); val ms = SystemClock.elapsedRealtime() - t0
                val x = ShortArray(pcm.size / 2) { ((pcm[2 * it].toInt() and 255) or (pcm[2 * it + 1].toInt() shl 8)).toShort() }
                val rms = Math.sqrt(x.sumOf { (it / 32768.0) * (it / 32768.0) } / x.size); val peak = x.maxOf { Math.abs(it.toInt()) }; val s = x.size / rate.toDouble()
                val flat = (2 until x.size).count { Math.abs(x[it].toInt()) > 31_000 && x[it] == x[it - 1] && x[it] == x[it - 2] }
                File(out, "george-${i + 1}.wav").writeBytes(Voice.wav(pcm, rate)); File(out, "george-${i + 1}-finish.wav").writeBytes(Voice.wav(AudioFinish.apply(pcm, rate), rate))
                note("\"$line\": ${"%.2f".format(s)} s of speech in $ms ms${if (i == 0) " (with loading)" else ""}, loudness ${"%.3f".format(rms)}, peak $peak; ${memory()} MB")
                check("George says line ${i + 1}: not silent, not clipped, a sensible length", rms in 0.02..0.4 && peak in 3_000..32_000 && flat == 0 && s in line.length * 0.035..line.length * 0.15, "rms $rms, peak $peak, flat $flat, $s s")
                if (i > 0) best = minOf(best, ms / 1000.0 / s)
            }
            note("the engine's most memory so far: ${memory()} MB")
            note("making speech takes ${"%.2f".format(best)} of its length here")

            // every other voice on the list: fetched, made to speak (these are the clips behind Hear), and deleted. On one Android only: one fetch each
            if (android.os.Build.VERSION.SDK_INT >= 34) for (v in list.voices) {
                val r = runCatching {
                    VoiceFetch(store, open = ::shelf).run(v, { false }) {}; LocalVoice.use(ctx, v.id)
                    val (rate, pcm) = LocalVoice.speech(ctx, SAMPLE, true); File(out, "sample-${v.id}.wav").writeBytes(Voice.wav(pcm, rate)); pcm.size / 2 / rate.toDouble()
                }
                check("${v.name} speaks", (r.getOrNull() ?: 0.0) in 1.5..8.0, r); note("${v.name}: ${LocalVoice.speed}, ${memory()} MB")
                if (v.id != george.id) LocalVoice.delete(ctx, v)
            }
            LocalVoice.use(ctx, george.id); check("George is still whole after the others went", store.ready(george), null)

            // through Voice, as a reply is: he speaks, and stops at once
            val speech = "Good evening, Anjy. Here is something longer, so that there is time to interrupt me while I am still talking. And here is one more sentence for good measure."
            main { Voice.speak(ctx, speech) }
            check("a reply is spoken by George", until(60_000) { Voice.speaking } && Voice.lastSpoke?.startsWith("George") == true, "${Voice.lastSpoke} ${Voice.lastProblem}")
            fresh(); up(); picture("voices-in-use")
            val t1 = SystemClock.elapsedRealtime(); main { Voice.hush() }; val quiet = SystemClock.elapsedRealtime() - t1
            check("he stops at once", !Voice.speaking && !Voice.busy && quiet < 300, "$quiet ms"); SystemClock.sleep(1500); check("and stays quiet", !Voice.speaking, null); note("stopping took $quiet ms")
            // the running piece is dropped in the engine: the next one doesn't wait for it. Judged against this machine's own pace, not a number
            // of seconds: waiting is what a piece took beyond the time the engine spent making it
            val long = "This sentence is on purpose as long as a sentence can be, with a good many words in it, so that making it takes the engine a while, and then a little while more, before it is done."
            class Took(val total: Long, val making: Long) { val waited: Long = total - making; override fun toString() = "$total ms, $making of them making it" }
            fun say(): Took { val t = SystemClock.elapsedRealtime(); LocalVoice.speech(ctx, "Yes, of course.", true); val total = SystemClock.elapsedRealtime() - t
                return Took(total, (Regex("took ([0-9.]+) s").find(LocalVoice.speed!!)!!.groupValues[1].toDouble() * 1000).toLong()) }
            /** The long sentence is begun and, if [off], called off; then the next one. How long the first took to end, and the next. */
            fun after(off: Boolean): Pair<Long, Took> {
                val thread = Thread { try { LocalVoice.speech(ctx, long, false) } catch (_: Exception) {} }; val t = SystemClock.elapsedRealtime(); thread.start(); SystemClock.sleep(300)
                if (off) { LocalVoice.hush(); thread.join(30_000) }; val ended = SystemClock.elapsedRealtime() - t
                return (ended to say()).also { thread.join(120_000) }
            }
            say(); val normal = List(3) { say() }; val piece = normal.map { it.total }.sorted()[1]; val usual = normal.map { it.making }.sorted()[1]
            val most = normal.maxOf { it.waited } + piece; note("a short piece normally takes $normal, so the next one may wait at most $most ms")
            val next = List(5) { after(true) }; next.forEach { (ended, t) -> note("a piece called off after 300 ms ended after $ended ms; the next took $t") }
            check("a piece called off is dropped in the engine, so the next one doesn't wait for it", next.all { (ended, t) -> ended < 2_000 && t.waited <= most }, "at most $most ms: $next")
            check("and the next one is made as fast as ever", next.map { it.second.making }.sorted()[2] <= 2 * usual, "normally $usual ms: $next")
            val held = after(false).second; note("behind a piece that isn't called off the next took $held")
            check("(behind a piece that isn't called off it does wait, so the check would see it)", held.waited > most, "over $most ms: $held")
            check("being stopped isn't a failure", LocalVoice.available(ctx), LocalVoice.problem)

            // R35: Daniel, the backup voice. He speaks though he isn't in use, because nobody else can; how long he takes, from nothing and at hand
            val daniel = LocalVoice.item(ctx, LocalVoice.DANIEL)!!; val got = runCatching { VoiceFetch(store, open = ::shelf).run(daniel, { false }) {} }; LocalVoice.use(ctx, null)
            check("Daniel is here, and isn't in use", got.isSuccess && LocalVoice.backup(ctx) != null && LocalVoice.used(ctx) == null && Voice.engine(ctx) == null, got)
            val times = mutableListOf<Long>(); val dones = java.util.concurrent.atomic.AtomicInteger()
            LocalVoice.release(); until(8_000) { memory() == 0 }
            for (round in 0..1) { val t = SystemClock.elapsedRealtime(); Voice.speak(ctx, "The meeting is at nine. Bring the red folder.") { dones.incrementAndGet() }; until(90_000) { Voice.speaking }; times.add(SystemClock.elapsedRealtime() - t); until(60_000) { !Voice.busy }; SystemClock.sleep(300) }
            check("Daniel says what nobody else can, each time to its end", dones.get() == 2 && Voice.lastSpoke?.startsWith("Daniel") == true, "${dones.get()} ${Voice.lastSpoke} ${Voice.lastProblem}")
            note("first sound of a voice on this phone (an emulator, slower than a phone): ${times[0]} ms with loading, ${times[1]} ms already loaded; ${memory()} MB")
            LocalVoice.delete(ctx, daniel); LocalVoice.use(ctx, george.id)

            // R21-R5: another alphabet is refused, so the next voice gets it; it isn't a failure of his
            check("he refuses what he has no sounds for", runCatching { LocalVoice.speech(ctx, "Привет.", true) }.exceptionOrNull() != null, null); LocalVoice.use(ctx, george.id)
            // R21-R3: the engine hangs (its process is frozen): it's given up on within its limit, ended, and the next voice says the same piece
            LocalVoice.patience = 1.0; LocalVoice.speech(ctx, "Good evening.", true)
            fun pid() = ctx.getSystemService(ActivityManager::class.java).runningAppProcesses?.firstOrNull { it.processName.endsWith(":voice") }?.pid
            val frozen = pid(); android.os.Process.sendSignal(frozen!!, 19); LocalVoice.use(ctx, george.id); val t3 = SystemClock.elapsedRealtime(); var over = false
            main { Voice.speak(ctx, "Good evening again, Anjy.") { over = true } }
            check("a hung voice is given up on, and its process ended", until(25_000) { !LocalVoice.available(ctx) } && until(3_000) { pid() != frozen }, "${LocalVoice.problem}, ${pid()}"); val gave = SystemClock.elapsedRealtime() - t3
            check("and Atlas doesn't stay silent for good", until(30_000) { over } && Voice.lastSpoke == null, "$over ${Voice.lastSpoke}")
            // nobody else is on this phone: Daniel is offered, once, and only a press would download him
            check("Daniel is offered when he was needed", until(5_000) { shows("Download a Backup Voice?") } && LocalVoice.job == null, null); picture("voices-offer")
            check("Not Now closes it, and it isn't made again", tap("Not Now") && until(3_000) { !shows("Download a Backup Voice?") } && !LocalVoice.offerDue(ctx), null); note("a frozen engine was given up on after $gave ms; then ${Voice.lastSpoke} spoke")
            LocalVoice.use(ctx, george.id); LocalVoice.patience = 20.0; check("and he speaks again afterwards", runCatching { LocalVoice.speech(ctx, "Good evening.", true) }.isSuccess, LocalVoice.problem)

            // too slow: another voice takes over, it's said, and he rests
            LocalVoice.patience = 0.0001
            check("a voice that takes too long is given up", runCatching { LocalVoice.speech(ctx, lines[1], true) }.isFailure && !LocalVoice.available(ctx) && Voice.engine(ctx) != LocalVoice.ID && LocalVoice.problem != null, LocalVoice.problem)
            fresh(); up(); picture("voices-problem"); LocalVoice.patience = 20.0
            // put away: by itself a minute after the last word, and at once when the screen goes off; the process ends and its memory is back
            // R21-R18: put away while it was still loading, before it answered; then it speaks, and is still put away when idle
            LocalVoice.release(); LocalVoice.use(ctx, george.id); until(8_000) { memory() == 0 }; LocalVoice.getReady(ctx); val end = SystemClock.uptimeMillis() + 20_000
            while (!LocalVoice.asking && SystemClock.uptimeMillis() < end) SystemClock.sleep(5); val early = LocalVoice.asking; LocalVoice.release()
            check("put away early, no question stays open", early && !LocalVoice.asking && LocalVoice.available(ctx), "$early ${LocalVoice.asking} ${LocalVoice.problem}"); until(8_000) { memory() == 0 }
            // put away and wanted again in the same breath (the screen goes off and on), while the old process is still ending: a new one answers, and he doesn't rest
            // (Android writes down when it starts a service again that died in its hands; in 8923645b, before the fix, it did so in every round, 1 to 30 s later)
            fun again() = ins.uiAutomation.executeShellCommand("logcat -d -s ActivityManager:W").let { android.os.ParcelFileDescriptor.AutoCloseInputStream(it).use { i -> String(i.readBytes()) } }.lines().count { "restart of crashed service" in it && "VoiceService" in it }
            LocalVoice.use(ctx, george.id); val before = again()
            for (round in 1..4) {
                if (round % 2 == 0) { LocalVoice.getReady(ctx); val by = SystemClock.uptimeMillis() + 20_000; while (!LocalVoice.asking && SystemClock.uptimeMillis() < by) SystemClock.sleep(1) }
                else runCatching { LocalVoice.speech(ctx, "Good evening.", true) }
                LocalVoice.release(); val t = SystemClock.elapsedRealtime(); val r = runCatching { LocalVoice.speech(ctx, "Good evening.", true) }; val took = SystemClock.elapsedRealtime() - t
                note("put away${if (round % 2 == 0) " early" else ""} and wanted again at once: $took ms, ${r.exceptionOrNull()?.message ?: "he spoke"}, ${LocalVoice.speed}")
                check("put away and wanted again at once, he answers (round $round)", r.isSuccess && LocalVoice.available(ctx), "$took ms, ${LocalVoice.problem}"); LocalVoice.use(ctx, george.id)
            }
            check("and never in the process that was ending", again() <= before, "${again() - before} times"); LocalVoice.speech(ctx, "Good evening.", true); val t4 = SystemClock.elapsedRealtime()
            check("a minute after the last word its process is gone", memory() > 0 && until(75_000) { memory() == 0 }, "${memory()} MB"); note("put away ${SystemClock.elapsedRealtime() - t4} ms after the last word")
            fun shell(c: String) { ins.uiAutomation.executeShellCommand(c).let { android.os.ParcelFileDescriptor.AutoCloseInputStream(it).use { i -> i.readBytes() } } }
            LocalVoice.getReady(ctx); val up = until(30_000) { memory() > 0 }; shell("input keyevent 223")
            check("listening gets him ready, and the screen going off puts him away", up && until(8_000) { memory() == 0 }, "$up, ${memory()} MB"); shell("input keyevent 224"); shell("wm dismiss-keyguard"); SystemClock.sleep(2000)

            // a file that went bad since the download is never used: it's removed, and Download is offered again
            LocalVoice.use(ctx, george.id); val his = store.file(george.files[0]); val good = his.readBytes(); his.writeBytes(good.copyOf().also { it[1000] = (it[1000] + 1).toByte() })
            check("a file that went bad is not used", runCatching { LocalVoice.speech(ctx, "Hello.", true) }.isFailure && !store.ready(george) && LocalVoice.used(ctx) == null, LocalVoice.problem)
            fresh(); check("and it says so", shows("damaged") && main { find("Download George") ?: find("Continue George") } != null, main { views().map { it.text } }.takeLast(60)); his.writeBytes(good); LocalVoice.said.clear(); LocalVoice.release()

            // ---- light, more voices, deleting
            val look = Store.getString(ctx, "theme2") ?: ""
            fun wear(mode: String) { main { Store.putString(ctx, "theme2", mode); home.relook(); home.render() }; SystemClock.sleep(1500) }
            LocalVoice.use(ctx, george.id)
            wear("light"); up(); picture("light-voices-in-use")
            tap("More Voices (${list.voices.size - 2})"); up(); picture("light-voices-more")
            check("every other voice can be heard and downloaded", main { list.voices.drop(1).all { find("Hear ${it.name}") != null && find("Download ${it.name}") != null } }, main { views().mapNotNull { it.contentDescription } })
            wear("dark"); up(); picture("voices-more"); tap("Fewer Voices")
            check("Delete asks first", tap("Delete George") && shows("Delete George?") && store.ready(george), null); picture("voices-delete")
            tap("Delete"); SystemClock.sleep(500)
            check("nothing is left over", LocalVoice.leftover(ctx) == 0L, null)
            // deleting the chosen voice with Natural Voice off forgets the choice: fetched again, it doesn't speak by itself
            VoiceFetch(store, open = ::shelf).run(list.voices[1], { false }) {}; Voice.setNatural(ctx, false); LocalVoice.use(ctx, list.voices[1].id); LocalVoice.delete(ctx, list.voices[1])
            val off = !Voice.natural(ctx); Voice.setNatural(ctx, true); VoiceFetch(store, open = ::shelf).run(list.voices[1], { false }) {}
            check("a deleted choice is forgotten, even with Natural Voice off", off && store.ready(list.voices[1]) && LocalVoice.used(ctx) == null && Voice.engine(ctx) != LocalVoice.ID, "$off ${Voice.engine(ctx)}"); LocalVoice.delete(ctx, list.voices[1])
            check("deleted: nothing of him is left, and the voices from before speak", !store.ready(george) && File(ctx.noBackupFilesDir, "voices").list().isNullOrEmpty() && LocalVoice.used(ctx) == null && Voice.engine(ctx) != LocalVoice.ID, File(ctx.noBackupFilesDir, "voices").list()?.toList())
            wear(look)
        } finally { RealHand.standIn = null; main { home.finish() }; server.close(); LocalVoice.fetcher = { VoiceFetch(it) }; LocalVoice.patience = 1.0; LocalVoice.roomy = false; LocalVoice.mobile = null; LocalVoice.release() }
    }
}
