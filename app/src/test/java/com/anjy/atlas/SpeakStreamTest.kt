package com.anjy.atlas

import org.junit.Assert.*
import org.junit.Test
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicInteger
import kotlin.concurrent.thread

/**
 * R35: a reply spoken while it's being written, with a pretend AI, a pretend voice and a pretend loudspeaker that take as
 * long as they're told to. Each letter is a stretch of sound of its own, so what was heard can be read back letter for letter.
 */
class SpeakStreamTest {
    private val rate = 1000
    private fun now() = System.nanoTime() / 1_000_000

    /** Plays in real time, holds half a second, and keeps what was heard. */
    private inner class Loud : Speaker.Out {
        private val lock = Object(); private var endsAt = 0.0; private val samples = java.io.ByteArrayOutputStream(); @Volatile var stopped = false
        @Volatile var firstAt = 0L; @Volatile var gap = 0L; @Volatile var lastAt = 0L
        override fun play(rate: Int, speed: Float, pcm: ByteArray) = synchronized(lock) {
            while (!stopped && leftMs() > 500) lock.wait(leftMs() - 500)
            if (stopped) return
            val t = now(); if (firstAt == 0L) firstAt = t else if (t > endsAt) gap = maxOf(gap, (t - endsAt).toLong())
            endsAt = maxOf(endsAt, t.toDouble()) + pcm.size / 2 * 1000.0 / rate / speed; samples.write(pcm); lastAt = t
        }
        override fun leftMs() = synchronized(lock) { (endsAt - now()).toLong().coerceAtLeast(0) }
        override fun drain() { synchronized(lock) { while (!stopped && leftMs() > 0) lock.wait(leftMs()) } }
        override fun stop() { synchronized(lock) { stopped = true; lock.notifyAll() } }
        /** How many letters he has heard by now. */
        fun sofar(letterMs: Int) = synchronized(lock) { ((samples.size() / 2 - leftMs()) / letterMs).toInt() }
        fun heard(letterMs: Int): String { val b = samples.toByteArray(); return (0 until b.size / 2 step letterMs).map { i -> ((b[2 * i].toInt() and 0xff) or (b[2 * i + 1].toInt() shl 8)).toChar() }.joinToString("") }
    }
    private fun pcm(text: String, letterMs: Int) = ByteArray(text.length * letterMs * 2).also { b -> for (i in 0 until b.size / 2) { val c = text[i / letterMs].code; b[2 * i] = c.toByte(); b[2 * i + 1] = (c shr 8).toByte() } }

    /** A pretend voice: [first] ms until its sound begins, then [times] as fast as it plays; [whole]: all of it at once at the end. */
    private inner class Voice1(val letterMs: Int, val first: Long, val times: Int, val whole: Boolean = false, val fails: (String, Int) -> Int = { _, _ -> -1 }) : Speaker.Make {
        val asked = CopyOnWriteArrayList<String>()
        fun make(text: String, to: (ByteArray) -> Unit) {
            asked.add(text); val cut = fails(text, asked.size); Thread.sleep(first)
            val all = pcm(text, letterMs); val step = letterMs * 2 * maxOf(1, 100 / letterMs); var at = 0
            while (at < all.size) {
                if (cut >= 0 && at >= cut * letterMs * 2) throw Speaker.Broke(text.substring(cut), "broke off")
                val n = minOf(step, all.size - at, if (cut >= 0) cut * letterMs * 2 - at else Int.MAX_VALUE); Thread.sleep((n / 2 / times).toLong()); if (!whole) to(all.copyOfRange(at, at + n)); at += n
            }
            if (whole) to(all)
        }
        override fun speak(text: String, before: String?, after: String?, sink: Speaker.Sink) = make(text) { if (!sink.gone) sink.sound(rate, 1f, it) }
    }
    private inner class Heard : Speaker.Tell {
        val over = CountDownLatch(1); val dones = AtomicInteger(); val quiets = AtomicInteger(); @Volatile var rest: String? = null
        @Volatile var words = 0L; @Volatile var asked = 0L; @Volatile var audio = 0L; @Volatile var sound = 0L; @Volatile var gap = 0L
        override fun firstWords() { words = now() }
        override fun asked() { if (asked == 0L) asked = now() }
        override fun firstAudio() { audio = now() }
        override fun sound() { if (sound == 0L) sound = now() }
        override fun quiet() { quiets.incrementAndGet() }
        override fun gap(ms: Long) { gap = maxOf(gap, ms) }
        override fun done() { dones.incrementAndGet(); over.countDown() }
        override fun cant(rest: String) { this.rest = rest; over.countDown() }
        fun finished(s: Long = 20) = assertTrue("it never ended", over.await(s, TimeUnit.SECONDS))
    }
    private fun bare(s: String) = s.filter { !it.isWhitespace() }
    private inner class Run(kind: SpeakKind = SpeakKind.CLOUD, val voice: Voice1 = Voice1(5, 20, 8)) {
        val out = Loud(); val tell = Heard(); val s = Speaker(kind, Plain::spoken, voice, out, tell)
        val heard get() = out.heard(voice.letterMs)
        fun over(expect: String) { tell.finished(); assertEquals(bare(expect), bare(heard)); Thread.sleep(80); assertEquals("done comes once", 1, tell.dones.get()); assertEquals(0L, out.leftMs()) }
    }

    @Test fun nothingTwiceNothingLost() {
        val answer = "Good evening. The meeting is at nine. Dr. Obi will join, and so will Ada. Bring the 3.5 kg box. Shall I remind you?"
        for (kind in listOf(SpeakKind.CLOUD, SpeakKind.GEMINI, SpeakKind.LAPTOP, SpeakKind.PHONE)) {
            val r = Run(kind); for (n in 1..answer.length step 3) { r.s.feed(answer.take(n)); Thread.sleep(2) }; r.s.end(answer); r.over(answer)
        }
        val r = Run(); r.s.end(answer); r.over(answer)                       // all at once, as before
        val e = Run(); e.s.end(""); e.over("")                               // nothing to say still ends
    }
    @Test fun nothingAfterStop() {
        val r = Run(voice = Voice1(20, 20, 8)); r.s.feed("One two three four five. Six seven eight nine ten. "); Thread.sleep(400)
        assertTrue(r.heard.isNotEmpty()); r.s.stop(); val at = r.heard.length; val asked = r.voice.asked.size
        r.s.feed("One two three four five. Six seven eight nine ten. Eleven. "); r.s.line("Hm."); r.s.end("One two three four five. Six seven eight nine ten. Eleven."); Thread.sleep(500)
        assertEquals(at, r.heard.length); assertEquals(asked, r.voice.asked.size); assertEquals(0, r.tell.dones.get())
    }
    @Test fun wordsBeforeAToolThenTheAnswer() {
        val r = Run(); r.s.feed("Let me check that. "); r.s.close("Let me check that."); Thread.sleep(500)
        assertEquals("Atlas is quiet while it works, so the microphone may listen", 1, r.tell.quiets.get()); assertEquals(0, r.tell.dones.get())
        r.s.line("Still looking."); r.s.feed("It is five. And"); r.s.end("It is five. And sunny."); r.over("Let me check that. Still looking. It is five. And sunny.")
        // even when no sentence was known to be over before the tool was called
        val t = Run(); t.s.feed("Checking"); t.s.close("Checking."); t.s.end("Done."); t.over("Checking. Done.")
    }
    @Test fun theAiDropsOut() {
        // the same again: it goes on where it was
        val a = Run(); a.s.feed("It is five. The"); Thread.sleep(600); a.s.again(); a.s.feed("It is"); a.s.end("It is five. The shop is open."); a.over("It is five. The shop is open.")
        // something else: said so, and all of it
        val b = Run(); b.s.feed("It is five. The"); Thread.sleep(600); b.s.again(); b.s.feed("Five sharp. The"); b.s.end("Five sharp. The shop is open."); b.over("It is five. Let me start again. Five sharp. The shop is open.")
        // before any of it was heard: he never knows
        val c = Run(voice = Voice1(5, 400, 8)); c.s.feed("It is five. The"); Thread.sleep(100); c.s.again(); c.s.end("Five sharp."); c.over("Five sharp.")
    }
    @Test fun theReplyIsNotWhatWasStreamed() {
        val r = Run(); r.s.feed("It is five. The next one is at six. And"); Thread.sleep(120); r.s.end("Something went wrong."); r.over("It is five. The next one is at six. Let me start again. Something went wrong.")
        // what isn't playing yet is dropped
        val d = Run(SpeakKind.LAPTOP, Voice1(10, 20, 8)); d.s.feed("This is the first sentence. "); Thread.sleep(60); d.s.feed("This is the first sentence. This is the second. "); Thread.sleep(20); d.s.end("It is six.")
        d.over("This is the first sentence. Let me start again. It is six.")
    }
    @Test fun noVoiceCanGoOn() {
        val r = Run(voice = Voice1(5, 10, 8) { t, _ -> if (t.contains("Three")) 0 else -1 })
        r.s.feed("One. "); Thread.sleep(600); r.s.end("One. Two. Three. Four."); r.tell.finished()
        assertEquals(0, r.tell.dones.get()); assertEquals("One.Two.Three.Four.", bare(r.heard + r.tell.rest))
        assertEquals(0, Speaker.resume("One two, and then five.", 14)); assertEquals("Two three.", "One. Two three.".substring(Speaker.resume("One. Two three.", 9)))
        assertEquals("it was five.", "The meeting was moved to ten because of the rain; it was five.".let { it.substring(Speaker.resume(it, 58)) })
    }
    @Test fun aShortOpenerTakesTheNextSentenceWithIt() {
        val r = Run(); r.s.feed("Sure. "); Thread.sleep(150); r.s.feed("Sure. The shop opens at four. Then"); Thread.sleep(100); r.s.end("Sure. The shop opens at four. Then we can talk."); r.over("Sure. The shop opens at four. Then we can talk.")
        assertEquals("Sure. The shop opens at four.", r.voice.asked[0])
        // but it doesn't wait long for it
        val t0 = now(); val s = Run(); s.s.feed("Sure. "); Thread.sleep(900); assertEquals("Sure.", s.voice.asked.single()); assertTrue(s.out.firstAt - t0 < 700); s.s.end("Sure."); s.over("Sure.")
    }
    @Test fun fewRequests() {
        // Gemini allows few: a short reply that is all there a moment after its first sentence is one request, as before
        val a = "It is five. The shop is open. See you there."
        val r = Run(SpeakKind.GEMINI, Voice1(5, 100, 8)); r.s.feed(a.take(14)); Thread.sleep(60); r.s.end(a); r.over(a); assertEquals(1, r.voice.asked.size)
    }

    @Test fun wordsOnScreenKeepStepWithTheVoice() {
        val answer = "Good evening. The meeting is at nine with the design team, on the second floor. After that you're free until two, when Ada wants to go over the budget. It should stay dry."
        for (kind in listOf(SpeakKind.GEMINI, SpeakKind.LAPTOP)) {
            val r = Run(kind, Voice1(40, 100, 6, whole = kind === SpeakKind.LAPTOP)); assertNull(r.s.written())
            thread { for (n in 1..answer.length step 5) { r.s.feed(answer.take(n)); Thread.sleep(8) }; r.s.end(answer) }
            var ahead = 0; var behind = 0; var looks = 0
            while (r.tell.over.count > 0) { Thread.sleep(40); val at = r.s.written() ?: continue; if (r.out.leftMs() < 30) continue; val heard = r.out.sofar(40); looks++; ahead = maxOf(ahead, at - heard); behind = maxOf(behind, heard - at) }
            SpeakStreamTest.note("SIMULATED words against voice, ${if (kind === SpeakKind.LAPTOP) "laptop" else "Gemini"}: at most ${ahead * 40} ms ahead, ${behind * 40} ms behind ($looks looks)")
            assertTrue("looks $looks", looks > 60); assertTrue("behind by $behind letters", behind <= 5); assertTrue("ahead by $ahead letters", ahead * 40 <= 1200)
        }
    }
    @Test fun whichWordsBelongToTheSound() {
        val s = InStep.Script(); s.feed("**One** two. Three"); val p = s.take(900)!!; assertEquals(null, s.written(0)); assertEquals("**One** two.".length, s.written(p.to))
        s.end("**One** two. Three [four](https://a.com) five."); val q = s.take(900)!!; assertEquals("**One** two. Three [four](https://a.com) five.".length, s.written(q.to))
        // after words before a tool, the answer's own words count from its own start
        val t = InStep.Script(); t.feed("Let me see. "); t.take(900); t.close("Let me see."); t.end("It is five."); val a = t.take(900)!!
        assertEquals(null, t.written(a.from)); assertEquals(11, t.written(a.to))
        assertEquals("**One**", InStep.closed("**One")); assertEquals("One", InStep.closed("One **")); assertEquals("**One** two", InStep.closed("**One** two"))
    }
    @Test fun timesOfAReply() {
        var t = 1000L; val r = VoiceTimes.Round(1300, 600, 1000) { t }; assertNull(r.numbers())
        t = 1900; r.words(); t = 2100; r.sentence(); r.asked(); t = 2800; r.audio(); t = 2900; r.sound(); t = 9000; r.sound(); r.asked(); r.gap(120)
        assertEquals("1300,600,900,200,700,100,120,2,0", r.numbers())
        assertTrue(VoiceTimes.line(r.numbers())!!.startsWith("Last spoken reply: Atlas began 3.8 s after you stopped talking (making sure you'd finished 1.3 s, writing it down 0.6 s,"))
        t = 1000; val th = VoiceTimes.Round(-1, -1, 1000) { t }; t = 1500; th.thinking(); t = 2000; th.thinking(); t = 5500; th.words(); th.sentence(); th.asked(); th.thinking(); t = 6000; th.audio(); th.sound()
        assertEquals("-1,-1,4500,0,500,0,0,1,4000", th.numbers()); assertTrue(VoiceTimes.line(th.numbers())!!.contains("the AI's first words 4.5 s (4.0 s of it thinking), its"))
        assertNull(VoiceTimes.line("")); assertNull(VoiceTimes.line("x,1"))
    }

    // ---------------------------------------------------------------- how long he waits, before and after (simulated)

    private class Times(val words: Long, val sentence: Long, val audio: Long, val sound: Long, val gap: Long, val requests: Int)
    /** The AI thinks for [THINK] ms, then writes [PER_S] letters a second. */
    private fun write(answer: String, to: (String) -> Unit) { Thread.sleep(THINK); for (n in 20..answer.length step 20) { to(answer.take(n)); Thread.sleep(20_000L / PER_S) } }

    /** 0.12.6: the whole answer, then pieces of 220 and 900 letters; each made whole, the next asked for when the one before has come. */
    private fun before(answer: String): Times {
        val t0 = now(); val v = Voice1(66, FIRST, FASTER, whole = true); val out = Loud(); var words = 0L
        write(answer) { if (words == 0L) words = now() }; val whole = now()
        val parts = Speech.chunks(Plain.spoken(answer), Speech.NATURAL_FIRST, Speech.NATURAL_REST); val got = java.util.concurrent.LinkedBlockingQueue<ByteArray>()
        thread { parts.forEach { p -> v.make(p) { got.add(it) } } }
        var audio = 0L; parts.forEach { _ -> val b = got.take(); if (audio == 0L) audio = now(); out.drain(); Thread.sleep(PLAYER); out.play(rate, 1f, b) }
        return Times(words - t0, whole - t0, audio - t0, out.firstAt - t0, out.gap, v.asked.size)
    }
    /** A voice on the phone (Fable, Daniel…), 0.12.6: the whole answer, then the same, but its first piece was short. [load]: ms to load it first. */
    private fun beforeOnPhone(answer: String, load: Long): Times {
        val t0 = now(); val v = Voice1(66, 20 + load, ON_PHONE, whole = true); val out = Loud(); var words = 0L
        write(answer) { if (words == 0L) words = now() }; val whole = now(); v.make(OLD_FIRST) { out.play(rate, 1f, it) }
        return Times(words - t0, whole - t0, out.firstAt - t0, out.firstAt - t0, 0, 1)
    }
    private fun after(answer: String, kind: SpeakKind, whole: Boolean = false, first: Long = FIRST, faster: Int = FASTER): Times {
        val t0 = now(); val r = Run(kind, Voice1(66, first, faster, whole)); var words = 0L
        write(answer) { if (words == 0L) words = now(); r.s.feed(it) }; r.s.end(answer); r.tell.finished(120)
        assertEquals(bare(answer), bare(r.heard)); assertEquals(1, r.tell.dones.get())
        return Times(words - t0, r.tell.words - t0, r.tell.audio - t0, r.out.firstAt - t0, maxOf(r.out.gap, r.tell.gap), r.voice.asked.size)
    }
    @Test fun theWaitBeforeHeHearsAtlas() {
        val short = "Your first meeting is at nine with the design team. After that you're free until two, when Ada wants to go over the budget. It should stay dry all day."
        val long = "It's five past six. " + (1..14).joinToString(" ") { "Here is one more thing that is worth knowing about today, number $it." }
        val list = java.util.concurrent.ConcurrentHashMap<String, Times>()
        listOf<Pair<String, () -> Times>>("short, 0.12.6" to { before(short) }, "short, Gemini now" to { after(short, SpeakKind.GEMINI) }, "short, laptop now" to { after(short, SpeakKind.LAPTOP, true) },
            "short, on this phone, warm, 0.12.6" to { beforeOnPhone(short, 0) }, "short, on this phone, warm now" to { after(short, SpeakKind.PHONE, true, 20, ON_PHONE) },
            "short, on this phone, cold, 0.12.6" to { beforeOnPhone(short, LOAD) }, "short, on this phone, loaded while the AI writes now" to { after(short, SpeakKind.PHONE, true, 20, ON_PHONE) },
            "long, 0.12.6" to { before(long) }, "long, Gemini now" to { after(long, SpeakKind.GEMINI) }, "long, laptop now" to { after(long, SpeakKind.LAPTOP, true) })
            .map { (n, f) -> thread { try { list[n] = f() } catch (e: Throwable) { e.printStackTrace() } } }.forEach { it.join() }
        list.toSortedMap().forEach { (n, t) -> SpeakStreamTest.note("SIMULATED $n: first AI words ${t.words} ms, can start speaking ${t.sentence} ms, first audio ${t.audio} ms, FIRST SOUND ${t.sound} ms, longest gap ${t.gap} ms, ${t.requests} speech requests") }
        val was = list["short, 0.12.6"]!!; val g = list["short, Gemini now"]!!; val l = list["short, laptop now"]!!
        assertTrue("first sound ${g.sound}", g.sound < THINK + 1300); assertTrue("was ${was.sound}", g.sound < was.sound / 2); assertTrue("laptop ${l.sound}", l.sound < was.sound * 0.7)
        assertTrue("requests ${g.requests}", g.requests <= was.requests + 1)
        val f = list["short, on this phone, warm now"]!!; assertTrue("on the phone ${f.sound}", f.sound < list["short, on this phone, warm, 0.12.6"]!!.sound); assertTrue("gap ${f.gap}", f.gap < 150)
        val longWas = list["long, 0.12.6"]!!; val longNow = list["long, Gemini now"]!!
        assertTrue("it had gaps: ${longWas.gap}", longWas.gap > 1000); assertTrue("gap ${longNow.gap}", longNow.gap < 150); assertTrue("laptop gap ${list["long, laptop now"]!!.gap}", list["long, laptop now"]!!.gap < 150)
        assertTrue("requests ${longNow.requests}", longNow.requests <= longWas.requests + 1)
    }
    /** Where 0.12.6 cut the first piece for a voice on the phone: at a comma or a joining word, 16 to 90 letters in. */
    private fun oldFirst(t: String): String {
        fun cut(r: String, min: Int, max: Int) = Regex(r).findAll(t).map { it.range.last + 1 }.firstOrNull { it in min..max }
        val at = if (t.length <= 45) null else cut("""[,;:.!?…]["'”’)]*\s""", 16, 60) ?: cut("""\s(?=(?:and|but|because|so|which|while|when|if|then)\s)""", 30, 90) ?: cut("""[,;:.!?…]["'”’)]*\s""", 60, 90)
        return if (at == null || t.length - at < 4) Speech.chunks(t, 160, 220).first() else t.substring(0, at).trim()
    }
    /** R34-R3: a voice on the phone, already loaded, by how long the first sentence is. Whole sentences cost time; this says how much. */
    @Test fun theFirstSoundByTheLengthOfTheFirstSentence() {
        val first = listOf("The shop closes at nine this evening.", "Your meeting with the design team is at nine tomorrow morning.", "Your meeting with the design team is at nine tomorrow, on the third floor today.",
            "Your meeting with the design team is at nine tomorrow, and it should be over well before your lunch with Ada at one.",
            "Your meeting with the design team is at nine tomorrow on the third floor of the old building, and it should be over well before your lunch with Ada at one today.",
            "Your meeting with the design team is at nine tomorrow on the third floor of the old building near the station where you parked last week and it should be over well before your lunch with Ada at one.")
        val rest = " After that you're free until four. It should stay dry all day, so you can walk."
        val rows = java.util.concurrent.ConcurrentHashMap<Int, Pair<Long, Long>>()
        first.flatMap { s -> listOf(true, false).map { old -> thread {
            val t0 = now(); val answer = s + rest
            val ms = if (old) { write(answer) {}; val v = Voice1(66, 20, ON_PHONE, whole = true); v.make(oldFirst(answer)) {}; now() - t0 }
                else { val r = Run(SpeakKind.PHONE, Voice1(66, 20, ON_PHONE, whole = true)); write(answer) { r.s.feed(it) }; r.s.end(answer); while (r.out.firstAt == 0L) Thread.sleep(5); r.s.stop(); r.out.firstAt - t0 }
            rows.compute(s.length) { _, p -> val (a, b) = p ?: (0L to 0L); if (old) ms to b else a to ms }
        } } }.forEach { it.join() }
        rows.toSortedMap().forEach { (n, p) -> note("SIMULATED first sentence of $n letters, a loaded voice on the phone: 0.12.6 ${p.first} ms, now ${p.second} ms") }
        assertTrue("a short sentence starts no later: $rows", rows.filterKeys { it < 70 }.values.all { it.second <= it.first + 60 })
    }
    companion object {
        /** A number to be read after the tests ran (check.yml prints them). */
        fun note(s: String) = synchronized(this) { java.io.File("build").mkdirs(); java.io.File("build/measured.txt").appendText(s + "\n") }
        /** Made-up but ordinary speeds: they're the same for both. */
        private const val THINK = 900L; private const val PER_S = 400L; private const val FIRST = 500L; private const val FASTER = 4; private const val PLAYER = 60L
        /** A voice on the phone, by R21's measurements on a phone-class processor: speech made 6 times faster than it plays, loaded in 0.6 s. */
        private const val ON_PHONE = 6; private const val LOAD = 600L; private const val OLD_FIRST = "Your first meeting is at nine with the design team."
    }
}
