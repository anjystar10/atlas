package com.anjy.atlas

import org.junit.After
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Before
import org.junit.Test
import java.io.File
import java.nio.file.Files
import kotlin.math.PI
import kotlin.math.sin

/** The free voices on the phone: downloading and keeping them, and turning writing into sounds. (The voices themselves: VoicesOnDevice.) */
class VoicesTest {
    private lateinit var root: File; private lateinit var store: VoiceStore; private lateinit var net: StandInServer
    private val small = ByteArray(30_000) { (it * 7).toByte() }; private val big = ByteArray(400_000) { (it * 31 + it / 251).toByte() }
    private val own = StandInServer.part("a.bin", small); private val shared = StandInServer.part("model.onnx", big)
    private val anna = StandInServer.voice("anna", own, shared)

    @Before fun start() { root = Files.createTempDirectory("voices").toFile(); store = VoiceStore(File(root, "voices")); net = StandInServer().apply { files["a.bin"] = small; files["model.onnx"] = big }; VoiceFetch.PAUSE_MS = 1 }
    @After fun end() { net.close(); root.deleteRecursively() }
    private fun names() = File(root, "voices").list()?.toSet() ?: emptySet()
    private fun failure(f: VoiceFetch, v: VoiceList.Item = anna): String { try { f.run(v, { false }) {} } catch (e: VoiceFetch.Failed) { return e.message!! }; fail("it went through"); return "" }

    // ---------------------------------------------------------------- the list

    private val tools = File("../tools").takeIf { File(it, "voices.json").exists() } ?: File("tools")
    private val list = VoiceList.of(File(tools, "voices.json").readText())

    @Test fun theListIsWhole() {
        val george = list.voices.first { it.id == list.default }
        assertEquals("George", george.name); assertTrue(george.british && george.man); assertEquals("bm_george.bin", george.files[0].path)
        assertTrue("no part for Windows is fetched", list.voices.flatMap { it.files }.none { it.path.endsWith(".dll") || it.path.endsWith(".node") })
        for (v in list.voices) for (end in listOf(".onnx", "_gold.json", "_silver.json", ".safetensors")) assertNotNull("${v.id} $end", v.files.firstOrNull { it.path.endsWith(end) })
        for (p in list.voices.flatMap { it.files }) { assertFalse(p.url, "/main/" in p.url || "/master/" in p.url || "latest" in p.url); assertTrue(p.sha.length == 64) }
        assertTrue("R21-R6: only the voices King Anjy agreed to", list.voices.all { it.engine == "kokoro" })
        assertTrue("who made it, with a licence and its address", list.voices.all { v -> v.credits.size == 3 && v.credits.all { "Licence: " in it && "https://" in it } && v.credits.any { "Koniwa" in it && "SIWIS" in it } })
        for (f in listOf("Apache-2.0.txt", "onnxruntime-MIT.txt")) assertTrue(f, listOf("src/main/assets/licenses", "app/src/main/assets/licenses").any { File(it, f).length() > 1000 })
        assertTrue("every licence allows it", list.voices.all { it.licence in setOf("Apache-2.0", "MIT", "CC0-1.0", "CC-BY-4.0", "CC-BY-SA-4.0") })
    }
    @Test fun everyVoiceHasASampleInTheApp() {
        val said = org.json.JSONObject(File(tools, "voices.json").readText()).getJSONArray("voices").let { a -> (0 until a.length()).map { a.getJSONObject(it).getJSONObject("sample") } }.associate { "voice-samples/" + it.getString("path") to it.getString("sha256") }
        for (v in list.voices) assertEquals(v.id, said[v.sample], VoiceStore.sha(File(tools, v.sample!!)))
        assertTrue(File("build.gradle.kts").takeIf { it.exists() }?.readText()?.contains("tools/voice-samples") != false)
    }
    /**
     * King Anjy, 2026-12-24: the voice is settled. An update must not switch it: whatever voices he has keys for, whichever he picked, the
     * answer is the one 0.12.5 gave (LaptopVoice.choose, its whole rule), until he presses Use on a voice here.
     */
    @Test fun hisVoiceIsUnchangedAfterTheUpdate() {
        val before = listOf("laptop", "elevenlabs", "gemini", "openai"); var n = 0
        assertEquals("the old voices, in the old order, after the new one", before, VoiceRules.ENGINES - LocalVoice.ID)
        for (mask in 0..15) for (chosen in listOf(null, "") + before) for (off in listOf(false, true)) {
            val have = before.filterIndexed { i, _ -> mask shr i and 1 == 1 }; n++
            assertEquals("$have, picked $chosen", LaptopVoice.choose(have, chosen, off), VoiceRules.pick(have, chosen, off))
            assertEquals("after Use", LocalVoice.ID, VoiceRules.pick(listOf(LocalVoice.ID) + have, chosen, off))
        }
        assertEquals(192, n)
        // and only his press on Use names a voice here: one place writes the setting, and VoicesUi.kt alone calls it with a voice (theAiCannotReachThem)
        val src = listOf("src/main/java/com/anjy/atlas", "app/src/main/java/com/anjy/atlas").map(::File).first { it.isDirectory }
        val writes = src.walkTopDown().filter { it.name.endsWith(".kt") }.flatMap { f -> Regex("(putString|setFlag)\\([^\\n]*\"voice_local\"").findAll(f.readText()).map { f.name } }.toList()
        assertEquals(listOf("LocalVoice.kt"), writes)
        assertFalse("no voice is put forward over his", File(src, "VoicesUi.kt").readText().let { ".default" in it || "George" in it || "primary(" in it })
        for (name in listOf("Heart", "Bella", "Nicole")) assertTrue("$name stays on the list", list.voices.any { it.name == name })
    }
    @Test fun aPartForAnotherPlatformIsLeftOut() {
        fun json(platforms: String, path: String = "x.bin", url: String = "https://a.test/x.bin") = """{"format":1,"default":"v","parts":{"p":{"licence":{"id":"MIT","url":"https://a.test/l"},"credit":"","platforms":[$platforms],"files":[{"path":"q.dll","url":"https://a.test/q","size":5,"sha256":"${"a".repeat(64)}"}]}},
            "voices":[{"id":"v","name":"V","accent":"British","gender":"man","language":"en-GB","engine":"kokoro","about":"","needs":["p"],"files":[{"path":"$path","url":"$url","size":5,"sha256":"${"b".repeat(64)}"}],"licence":{"id":"MIT","url":"https://a.test/l"},"credit":""}]}"""
        assertEquals(1, VoiceList.of(json("\"windows\"")).voices[0].files.size)
        assertEquals(2, VoiceList.of(json("\"windows\",\"android\"")).voices[0].files.size)
        for (bad in listOf(json("", path = "../x"), json("", path = ".x"), json("", url = "http://a.test/x"))) assertTrue(runCatching { VoiceList.of(bad) }.isFailure)
    }

    // ---------------------------------------------------------------- downloading

    @Test fun aDownloadArrivesWholeAndSaysHowFarItIs() {
        val seen = mutableListOf<Long>()
        net.fetch(store).run(anna, { false }) { seen.add(it) }
        assertTrue(store.ready(anna)); assertArrayEquals(big, store.file(shared).readBytes())
        assertEquals(anna.size, seen.last()); assertEquals("it only goes up", seen.sorted(), seen)
        assertEquals("nothing half done is left", setOf(own.file, shared.file), names())
    }
    @Test fun aCutLineGoesOnWhereItStopped() {
        net.files.remove("a.bin"); net.files["a.bin"] = small; net.cutAt = 100_000
        net.fetch(store).run(anna, { false }) {}
        assertTrue(store.ready(anna)); assertTrue(net.asked.toString(), "model.onnx 100000" in net.asked)
    }
    @Test fun aStoppedDownloadIsNoVoiceAndGoesOnLater() {
        net.slow = 5; var here = 0L
        try { net.fetch(store).run(anna, { here > 150_000 }) { here = it }; fail() } catch (_: VoiceFetch.Stopped) {}
        assertFalse(store.ready(anna)); assertFalse(store.has(shared)); assertTrue(store.begun(anna) in 100_000 until shared.size)
        net.slow = 0; net.asked.clear(); val at = store.part(shared).length()
        net.fetch(store).run(anna, { false }) {}
        assertTrue(store.ready(anna)); assertEquals(listOf("model.onnx $at"), net.asked.toList())
    }
    @Test fun aServerThatStartsOverIsFollowed() {
        net.cutAt = 100_000; net.ignoreRange = true
        net.fetch(store).run(anna, { false }) {}
        assertArrayEquals(big, store.file(shared).readBytes())
    }
    @Test fun damagedFilesAreThrownAway() {
        net.files["model.onnx"] = big.copyOf().also { it[200_000] = (it[200_000] + 1).toByte() }
        assertTrue(failure(net.fetch(store)).contains("damaged"))
        assertFalse(store.ready(anna)); assertEquals("only the good file is left", setOf(own.file), names())
        net.files["model.onnx"] = big; net.fetch(store).run(anna, { false }) {}; assertTrue(store.ready(anna))
    }
    @Test fun moreThanWasPromisedIsThrownAway() {
        net.files["model.onnx"] = big + 1; failure(net.fetch(store)); assertEquals(0L, store.part(shared).length()); assertFalse(store.has(shared))
    }
    @Test fun anInternetThatStaysAwayIsSaidAndWhatCameIsKept() {
        net.status = 503; assertTrue(failure(net.fetch(store)).contains("busy")); assertEquals(4, net.asked.size)
        net.status = 404; net.asked.clear(); assertTrue(failure(net.fetch(store)).contains("404")); assertEquals("a file that isn't there isn't asked for again", 1, net.asked.size)
        net.status = 0; net.cutAt = 0; net.cutAlways = true; assertTrue(failure(net.fetch(store)).contains("Continue"))
    }
    @Test fun aFullPhoneIsNotFilled() {
        assertTrue(failure(net.fetch(store, space = 100_000_000)).contains("isn't enough room")); assertTrue(net.asked.isEmpty()); assertTrue(names().isEmpty())
    }
    @Test fun onlyHttpsIsFetched() {
        val bad = StandInServer.voice("bad", VoiceList.Part("a.bin", "http://127.0.0.1/a.bin", 10, "a".repeat(64)))
        assertTrue(failure(VoiceFetch(store, { Long.MAX_VALUE / 2 }), bad).contains("unsafe"))
    }

    // ---------------------------------------------------------------- keeping and deleting

    @Test fun deletingLeavesWhatAnotherVoiceNeeds() {
        val ben = StandInServer.voice("ben", StandInServer.part("b.bin", big), shared); net.files["b.bin"] = big; val both = VoiceList("anna", listOf(anna, ben))
        for (v in both.voices) net.fetch(store).run(v, { false }) {}
        assertEquals("the shared part came once", 1, net.asked.count { it.startsWith("model.onnx") })
        assertTrue(store.delete(anna, both)); assertTrue(store.ready(ben)); assertFalse(store.ready(anna))
        assertTrue(store.delete(ben, both)); assertTrue(names().toString(), names().isEmpty())
    }
    /** R21-R1: a part that can't be removed leaves the voice's own file, so its Delete button stays. */
    @Test fun aDeleteThatFailsCanBePressedAgain() {
        net.fetch(store).run(anna, { false }) {}; val all = VoiceList("anna", listOf(anna))
        val stuck = store.file(shared).also { it.delete(); it.mkdirs(); File(it, "held").writeText("x") }   // (a folder with something in it can't be deleted)
        assertFalse(store.delete(anna, all)); assertTrue("Delete stays", store.started(anna))
        stuck.deleteRecursively(); assertTrue(store.delete(anna, all)); assertFalse(store.started(anna)); assertTrue(names().isEmpty())
    }
    /** And what a damaged voice leaves behind can be freed. */
    @Test fun whatNoVoiceNeedsCanBeFreed() {
        val ben = StandInServer.voice("ben", StandInServer.part("b.bin", big), shared); val both = VoiceList("anna", listOf(anna, ben))
        net.fetch(store).run(anna, { false }) {}; assertEquals(0L, store.leftover(both))
        store.file(own).delete(); assertEquals(shared.size, store.leftover(both)); store.freeLeftover(both); assertEquals(0L, store.leftover(both)); assertTrue(names().isEmpty())
    }
    /** R21-R2: what one voice has fetched of a shared part doesn't make the others look begun. */
    @Test fun aSharedPartHalfHereBelongsToTheOneHePressed() {
        val ben = StandInServer.voice("ben", StandInServer.part("b.bin", big), shared); net.slow = 5; var here = 0L
        try { net.fetch(store).run(anna, { here > 150_000 }) { here = it } } catch (_: VoiceFetch.Stopped) {}
        assertTrue(store.started(anna)); assertFalse(store.started(ben))
        store.delete(ben, VoiceList("anna", listOf(anna, ben))); assertTrue("his part is still there", store.begun(anna) > 0)
    }
    @Test fun filesOfVoicesNoLongerListedGo() {
        net.fetch(store).run(anna, { false }) {}; val stray = File(root, "voices/0123-old.onnx").apply { writeText("x") }
        store.tidy(VoiceList("anna", listOf(anna))); assertFalse(stray.exists()); assertTrue(store.ready(anna))
    }
    @Test fun aLinkInTheFolderIsNeverFollowed() {
        val chats = File(root, "chats.json").apply { writeText("mine") }; File(root, "voices").mkdirs()
        try { Files.createSymbolicLink(File(root, "voices/${own.file}.part").toPath(), chats.toPath()) } catch (_: Exception) { return }   // (a computer that allows no links)
        assertTrue(runCatching { net.fetch(store).run(anna, { false }) {} }.isFailure); assertEquals("mine", chats.readText())
    }
    /** The AI's tools write only in a job's folder, and nothing but the user's own screen starts or deletes a download. */
    @Test fun theAiCannotReachThem() {
        assertTrue(runCatching { OwnFiles.place(root, File(root, "voices/x")) }.exceptionOrNull() is OwnFiles.Refused)
        assertTrue(runCatching { OwnFiles.place(root, File(root, "bot/job/../../voices/x")) }.exceptionOrNull() is OwnFiles.Refused)
        val src = listOf("src/main/java/com/anjy/atlas", "app/src/main/java/com/anjy/atlas").map(::File).first { it.isDirectory }
        val who = src.walkTopDown().filter { it.name.endsWith(".kt") && Regex("LocalVoice\\.(download|delete|use|cancel)\\(").containsMatchIn(it.readText()) }.map { it.name }.toSet()
        assertEquals("Voice.kt only ever switches it off", setOf("VoicesUi.kt", "Voice.kt"), who)
        assertEquals(listOf("LocalVoice.use(ctx, null)"), Regex("LocalVoice\\.(download|delete|use|cancel)\\([^)]*\\)").findAll(File(src, "Voice.kt").readText()).map { it.value }.distinct().toList())
    }

    // ---------------------------------------------------------------- the rules

    @Test fun theFirstPieceIsTheFirstWholeSentence() {
        val p = VoiceRules.pieces("Good evening, Anjy. I've cleared your inbox and moved the meeting to Thursday. Shall I start the bot, or would you rather look at the plan first?")
        assertEquals("Good evening, Anjy.", p[0]); assertTrue(p.size >= 2)
        // whole sentences, so the voice gets the tune right (King Anjy, 30 December 2026)
        for (s in listOf("The laptop you asked about last week is back in stock and it costs less than before, by a good margin.", "Would you like me to call Tunde now, or shall I wait until he is back from Abeokuta?",
            "If you leave before nine you will miss the worst of it, because the road is closed after that.", "For the weekend you still need rice, tomatoes, onions, pepper, and the big pot from the kitchen.")) assertEquals(listOf(s), VoiceRules.pieces(s))
        assertEquals("Sure. I moved it to four.", VoiceRules.pieces("Sure. I moved it to four. Then we can talk about the rest.")[0])
        val very = "The meeting with the design team has moved to ten because two of them are flying in from Abuja in the morning; the room is still the one on the third floor next to the kitchen, and they have asked for the big screen and some water."
        assertEquals(very.substring(0, very.indexOf(';') + 1), VoiceRules.pieces(very)[0]); assertEquals(very, VoiceRules.pieces(very).joinToString(" "))
        assertEquals(listOf("It costs £1,250."), VoiceRules.pieces("It costs £1,250."))
        val long = "Rain is likely in the morning, and it should clear by noon. ".repeat(12).trim()
        assertEquals("not a word is lost", long, VoiceRules.pieces(long).joinToString(" ")); assertTrue(VoiceRules.pieces(long).all { it.length <= 230 })
        assertTrue(VoiceRules.pieces("  ").isEmpty())
        assertFalse("never cut after a title", VoiceRules.pieces("Your meeting with Dr. Bello is at nine tomorrow morning, so I set an alarm for you.")[0].endsWith("Dr."))
        assertFalse("nor inside a date", VoiceNumbers.safeCut("on 24 December 2026", 6)); assertTrue(VoiceNumbers.safeCut("Good evening, Anjy. All is well.", 20))
    }
    @Test fun aPhoneThatIsTooSmallIsToldWhy() {
        assertNull(VoiceRules.unfit(7_500, "arm64-v8a")); assertTrue(VoiceRules.unfit(2_800, "arm64-v8a")!!.contains("2.7 GB")); assertNotNull(VoiceRules.unfit(8_000, "armeabi-v7a"))
        assertNull(VoiceRules.notNow(2_000, 200, 0)); assertNotNull(VoiceRules.notNow(700, 200, 0)); assertNotNull(VoiceRules.notNow(5_000, 200, 3))
        assertTrue("a hung engine is given up on within 20 s", (0..2000).all { VoiceRules.waitMs(false, it) in 8_000L..20_000L } && VoiceRules.waitMs(true, 90) == 8_000L && VoiceRules.LOAD_WAIT_MS == 20_000L)
        assertTrue((0..16).all { VoiceRules.threads(it) in 2..4 })
    }
    @Test fun aVoiceThatCannotKeepUpIsLetGo() {
        VoiceRules.Pace().let { assertFalse(it.tooSlow(500, 1000)); assertFalse(it.tooSlow(1500, 1300)); assertTrue(it.tooSlow(2100, 2000)) }
        VoiceRules.Pace().let { assertFalse(it.tooSlow(2100, 2000)); assertFalse(it.tooSlow(900, 2000)); assertFalse(it.tooSlow(2100, 2000)) }
        assertTrue(VoiceRules.Pace().tooSlow(5000, 2000)); assertFalse("a word or two says nothing", VoiceRules.Pace().tooSlow(1500, 600))
    }
    /** R21-R18: put away before it answered, or a question that couldn't be sent: nothing stays open, or it would never be put away again. */
    @Test fun aQuestionNeverOutlivesTheVoicesProcess() {
        val a = VoiceRules.Asked<String>(); val f = a.ask(1) {}; assertFalse(a.none)
        a.drop(InterruptedException("stopped")); assertTrue("put away early", a.none)
        assertTrue(runCatching { f.get() }.exceptionOrNull()?.cause is InterruptedException)
        assertTrue(runCatching { a.ask(2) { throw java.io.IOException("dead") } }.isFailure); assertTrue("a question that wasn't sent", a.none)
        val g = a.ask(3) {}; a.answer(3, "yes"); assertEquals("yes", g.get()); assertTrue(a.none); a.answer(9, "late")
        // and putting away is what drops them, before anything else can return
        val src = listOf("src/main/java/com/anjy/atlas", "app/src/main/java/com/anjy/atlas").map(::File).first { it.isDirectory }
        assertTrue(File(src, "LocalVoice.kt").readText().substringAfter("fun release() {").substringBefore("app ?: return").contains("asked.drop("))
    }
    /** Put away (or ended by force, on the thread that speaks) in the very moment the last answer comes: no error, or the rest of putting it away wouldn't happen. */
    @Test fun anAnswerInTheMomentItIsPutAwayIsNoError() {
        val a = VoiceRules.Asked<String>(); val on = java.util.concurrent.atomic.AtomicBoolean(true); val asked = java.util.concurrent.atomic.AtomicInteger()
        val other = Thread { while (on.get()) { val n = asked.incrementAndGet(); a.ask(n) {}; a.answer(n, "yes") } }.apply { isDaemon = true; start() }
        try { val end = System.nanoTime() + 3_000_000_000L; while (System.nanoTime() < end) a.drop(InterruptedException("stopped")) } finally { on.set(false); other.join(5_000) }
        assertTrue("it ran beside it", asked.get() > 1_000); assertTrue(a.none)
    }
    @Test fun theSoundIsTrimmedAndNeverClips() {
        val rate = 24000; val tone = FloatArray(rate * 2) { if (it in rate / 2 until rate * 3 / 2) (1.6 * sin(2 * PI * 220 * it / rate)).toFloat() else 0f }
        val pcm = VoiceRules.pcm(tone, rate, 200); val x = ShortArray(pcm.size / 2) { ((pcm[2 * it].toInt() and 255) or (pcm[2 * it + 1].toInt() shl 8)).toShort() }
        assertEquals("a second, a breath at each end, and the pause", 1.24, x.size / rate.toDouble(), 0.01)
        assertTrue("it reaches ${x.max()}", x.max() in 31_000..32_000); assertTrue("no flat tops", (1 until x.size).count { x[it] == x[it - 1] && x[it] > 31_000 } < 400)
        assertEquals(0, x.first().toInt()); assertEquals(0, VoiceRules.pcm(FloatArray(5000), rate, 200).size)
    }
    @Test fun anotherLanguageIsLeftToOtherVoices() {
        assertTrue(VoiceRules.english("Good morning.", null)); assertTrue(VoiceRules.english("Good morning.", "en-GB")); assertFalse(VoiceRules.english("Bonjour.", "fr")); assertFalse(VoiceRules.english("Доброе утро", null)); assertTrue(VoiceRules.english("21:30 — 5 µs, café", null))
        assertFalse("one word of another alphabet is enough", VoiceRules.english("They say Привет in the morning there, and it means hello.", null)); assertFalse(VoiceRules.english("こんにちは。", "en"))
    }

    // ---------------------------------------------------------------- numbers into words

    /** The PC's own cases (desktop/voices/say.js is held to the same file), so both devices say the same. */
    @Test fun numbersAreSaidAsOnThePc() {
        val rows = org.json.JSONArray(File(tools, "voice-say.json").readText()); val wrong = StringBuilder()
        for (i in 0 until rows.length()) { val (written, said) = rows.getJSONArray(i).let { it.getString(0) to it.getString(1) }; val got = VoiceNumbers.words(written); if (got != said) wrong.append("\n$written\n  should be: $said\n  is:        $got") }
        assertTrue("${rows.length()} cases", rows.length() >= 188); assertEquals("", wrong.toString())
val left = VoiceNumbers.words("3x 7.5km 12:61 99999999999999999999 007 v2 A4 1st 5/7 #9 <5 $1.2.3 €,5 $$5 5%% ₦ 1:2:3:4")
        assertFalse("no digit or sign is ever left for the voice: $left", left.any { it.isDigit() || it in "<>=≤≥≈±$£€₦%" })
    }
    /** The PC's grid (voices.test.mjs): both dashes, with and without spaces, every place for k, million and the sign. The words come from this table alone. */
    @Test fun everyShapeOfARangeOfSums() {
        val money = listOf("$" to "dollars", "£" to "pounds", "€" to "euros", "₦" to "naira", "¥" to "yen", "₹" to "rupees", "USD" to "dollars", "GBP" to "pounds", "EUR" to "euros", "NGN" to "naira")
        val scales = listOf("k" to "thousand", " thousand" to "thousand", " million" to "million", "bn" to "billion", "M" to "million")
        val numbers = listOf(listOf("60", "sixty", "62", "sixty-two"), listOf("1.5", "one point five", "2", "two"), listOf("1,200", "one thousand two hundred", "1,500", "one thousand five hundred"))
        val half = mapOf("dollars" to "one dollar and fifty cents", "pounds" to "one pound and fifty pence", "euros" to "one euro and fifty cents", "naira" to "one naira and fifty kobo", "rupees" to "one rupee and fifty paise")
        var n = 0; val wrong = mutableListOf<String>()
        for ((sign, word) in money) for ((sc, scale) in scales) for ((a, aw, b, bw) in numbers) for (dash in listOf("-", "–", " - ", " – ")) for (first in listOf(false, true)) for (second in listOf(false, true))
            for (place in listOf("both", "first", "second", "after both", "after first", "after second")) {
                if (!first && !second && sc != "k") continue   // (the scale isn't in it)
                val spaced = ' ' in dash; val code = sign.length > 1; val after = place.startsWith("after"); val both = place.endsWith("both")
                if (!both && first && !second && spaced) continue   // "$60k – 62" is no range
                fun side(x: String, s: String, has: Boolean) = if (!has) x + s else if (after) x + s + (if (code) " " else "") + sign else sign + (if (code) " " else "") + x + s
                val written = side(a, if (first) sc else "", both || place.endsWith("first")) + dash + side(b, if (second) sc else "", both || place.endsWith("second"))
                val s1 = if (first || second) " $scale" else ""; val s2 = if (second) " $scale" else ""
                val want = if (both) (if (a == "1.5" && s1.isEmpty() && sign != "¥") half.getValue(word) else "$aw$s1 $word") + (if (first && !second && dash == " - ") " minus " else " to ") + "$bw$s2 $word" else "$aw${if (second) "" else s1} to $bw$s2 $word"
                n++; val said = VoiceNumbers.words(written); val ear = VoiceNumbers.words(Plain.spokenKt(VoiceNumbers.keepSigns(written))).removeSuffix(".")
                if (said != want || ear != want) wrong.add("$written -> $want, not $said; as a reply $ear")
            }
        assertTrue("$n", n > 5000); assertEquals("${wrong.size} wrong", "", wrong.take(12).joinToString("\n"))
    }
    @Test fun tidyingForTheEarKeepsWhatASignMeans() {
        fun said(t: String) = VoiceNumbers.words(Plain.spokenKt(VoiceNumbers.keepSigns(t)))
        assertEquals("BTC sixty thousand dollars to sixty-two thousand dollars.", said("BTC $60,000–$62,000.")); assertEquals("In five to ten minutes, about two dollars.", said("In 5–10 minutes, ~$2."))
        for ((t, w) in listOf(">= 70: sell" to "at least seventy: sell.", "> $64,000: sell\n- > 70: wait" to "more than sixty-four thousand dollars: sell. more than seventy: wait.", "$20*3" to "twenty dollars times three.", "support $64,000 – $62,000" to "support sixty-four thousand dollars to sixty-two thousand dollars.",
            "Sold 1 BTC at $64,000 – 3 left" to "Sold one BTC at sixty-four thousand dollars — three left.", "Sold 5 – 3 left" to "Sold five — three left.", "+5%/-3%" to "plus five percent, minus three percent.", "1.085-1.090 €" to "one point zero eight five to one point zero nine zero euros.", "$100-5%" to "one hundred dollars minus five percent.")) assertEquals(t, w, said(t))
        assertEquals("Buy below, not above. Sell if more than sixty-four thousand dollars.", said("Buy below – not above. Sell if > $64,000."))
    }
    // ---------------------------------------------------------------- words into sounds

    private fun dict(s: String) = VoicePhonemes.Dict(s.toByteArray())
    private val gold = """{
  "Atlas": "ˈatləs", "clear": "klˈɪə", "good": "ɡˈʊd", "morning": "mˈɔːnɪŋ", "box": "bˈɒks", "use": {
    "DEFAULT": "jˈuːz",
    "NOUN": "jˈuːs"
  }, "record": { "DEFAULT": "ɹˈɛkɔːd", "VERB": "ɹɪkˈɔːd" }, "read": { "ADJ": "ɹˈɛd", "DEFAULT": "ɹˈiːd", "VBN": "ɹˈɛd" }, "have": { "DEFAULT": "hav", "None": "hˈav" },
  "stop": "stˈɒp", "wait": "wˈAt", "owl": "ˈWl", "P": "pˈiː", "D": "dˈiː", "F": "ˈɛf", "it": "ɪt", "AM": { "DEFAULT": "am", "NOUN": null }, "well": "wˈɛl", "known": "nˈQn", "city": "sˈɪti"
}"""
    private val say = VoicePhonemes(dict(gold), dict("""{ "aardvarks": "ˈɑːdvɑːks", "glow": "ɡlˈQ" }"""), true) { "<ˈ$it>" }

    @Test fun aSentenceBecomesSounds() {
        assertEquals("ɡˈʊd mˈɔːnɪŋ, ˈanʤi.", say.say("Good morning, Anjy."))
        assertEquals("ðə bˈɒks. ði ˈWl. tə stˈɒp. tʊ ɪt.", say.say("The box. The owl. To stop. To it."))
        assertEquals("tə ɹɪkˈɔːd. ɐ ɹˈɛkɔːd. ˌɪt ɹˈiːd.", say.say("To record. A record. It read."))
        assertEquals("ˌI hav ɹˈɛd ɪt. ˌI hˈav.", say.say("I have read it. I have."))
    }
    @Test fun endingsAreWorkedOut() {
        assertEquals("bˈɒksɪz, stˈɒps, ˈWlz, klˈɪəz", say.say("boxes, stops, owls, clears")); assertEquals("stˈɒpt, wˈAtɪd, klˈɪəd", say.say("stopped, waited, cleared"))
        assertEquals("stˈɒpɪŋ, klˈɪəɹɪŋ, ɡlˈQɪŋ", say.say("stopping, clearing, glowing")); assertEquals("ˈatləsɪz", say.say("Atlas's")); assertEquals("ˈanʤiz", say.say("Anjy's"))
    }
    @Test fun lettersNamesAndUnknownWords() {
        assertEquals("pˌiːdˌiːˈɛf", say.say("PDF")); assertEquals("pˌiːdˌiːˈɛfs", say.say("PDFs")); assertEquals("ʧɪdˈiːnmə", say.say("Chidinma")); assertEquals("<ˈZorblax>", say.say("Zorblax"))
        assertEquals("wˈɛl nˈQn", say.say("well-known")); assertEquals("", say.say("🙂")); assertFalse("no sound for another alphabet, so the voice refuses it", say.say("Привет.").any { it.isLetter() }); assertEquals("jˌuːkˈA", say.say("U.K.")); assertEquals("sˈɪti ˌA ˈɛm, pˌiː ˈɛm.", say.say("city a m, p m."))
    }
    @Test fun theUsersOwnNamesComeFirst() {
        val own = VoiceRules.names("Anjy = AHN-jee\n\nnonsense\n Siobhan = shi-VAWN \nGlo = glow\nx =")
        assertEquals(mapOf("Anjy" to "AHN-jee", "Siobhan" to "shi-VAWN", "Glo" to "glow"), own)
        assertEquals("ˈɑːnʤi, ʃɪvˈɔːn, ɡlˈQz", say.say("Anjy, Siobhan, Glo's", own)); assertEquals("only for that sentence", "ˈanʤi", say.say("Anjy"))
        assertEquals("ˈanʤi", VoicePhonemes.respelt("AN-jee", true)); assertEquals("ˈænʤi", VoicePhonemes.respelt("AN-jee", false))
    }
    @Test fun american() {
        val us = VoicePhonemes(dict("""{ "wait": "wˈAt", "box": "bˈɑks" }"""), dict("""{ "x": "x" }"""), false)
        assertEquals("wˈATᵻd, wˈATɪŋ, bˈɑksᵻz", us.say("waited, waiting, boxes")); assertEquals("bˈIbɪt", us.say("Bybit")); assertEquals("kˈOkəɹO", us.say("Kokoro"))
    }
    /** Every sound this can make is one the voice knows: an unknown one is silently skipped, and a word comes out broken. */
    @Test fun everySoundHasANumber() {
        for ((w, p) in VoicePhonemes.NAMES) { assertEquals("$w $p", p.length, VoicePhonemes.ids(p).size); assertEquals(w, w.lowercase()) }
        assertArrayEquals(longArrayOf(92, 156, 135, 46, 4), VoicePhonemes.ids("ɡˈʊd."))
        assertTrue(runCatching { dict("<html>not found</html>") }.isFailure)
    }
}
