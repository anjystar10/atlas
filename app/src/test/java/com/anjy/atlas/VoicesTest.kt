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
        assertTrue("every licence allows it", list.voices.all { it.licence in setOf("Apache-2.0", "MIT", "CC0-1.0", "CC-BY-4.0", "CC-BY-SA-4.0") })
    }
    @Test fun everyVoiceHasASampleInTheApp() {
        val said = org.json.JSONObject(File(tools, "voices.json").readText()).getJSONArray("voices").let { a -> (0 until a.length()).map { a.getJSONObject(it).getJSONObject("sample") } }.associate { "voice-samples/" + it.getString("path") to it.getString("sha256") }
        for (v in list.voices) assertEquals(v.id, said[v.sample], VoiceStore.sha(File(tools, v.sample!!)))
        assertTrue(File("build.gradle.kts").takeIf { it.exists() }?.readText()?.contains("tools/voice-samples") != false)
    }
    @Test fun aPartForAnotherPlatformIsLeftOut() {
        fun json(platforms: String, path: String = "x.bin", url: String = "https://a.test/x.bin") = """{"format":1,"default":"v","parts":{"p":{"platforms":[$platforms],"files":[{"path":"q.dll","url":"https://a.test/q","size":5,"sha256":"${"a".repeat(64)}"}]}},
            "voices":[{"id":"v","name":"V","accent":"British","gender":"man","language":"en-GB","engine":"kokoro","about":"","needs":["p"],"files":[{"path":"$path","url":"$url","size":5,"sha256":"${"b".repeat(64)}"}],"licence":{"id":"MIT"},"credit":""}]}"""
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
        store.delete(anna, both); assertTrue(store.ready(ben)); assertFalse(store.ready(anna))
        store.delete(ben, both); assertTrue(names().toString(), names().isEmpty())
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
        assertEquals(listOf("LocalVoice.use(ctx, null)"), Regex("LocalVoice\\.(download|delete|use|cancel)\\([^)]*\\)").findAll(File(src, "Voice.kt").readText()).map { it.value }.toList())
    }

    // ---------------------------------------------------------------- the rules

    @Test fun theFirstPieceIsTheFirstClause() {
        val p = VoiceRules.pieces("Good evening, Anjy. I've cleared your inbox and moved the meeting to Thursday. Shall I start the bot, or would you rather look at the plan first?")
        assertEquals("Good evening, Anjy.", p[0]); assertTrue(p.size >= 2)
        assertEquals("The laptop you asked about last week is back in stock", VoiceRules.pieces("The laptop you asked about last week is back in stock and it costs less than before, by a good margin.")[0])
        assertEquals(listOf("It costs £1,250."), VoiceRules.pieces("It costs £1,250."))
        val long = "Rain is likely in the morning, and it should clear by noon. ".repeat(12).trim()
        assertEquals("not a word is lost", long, VoiceRules.pieces(long).joinToString(" ")); assertTrue(VoiceRules.pieces(long).all { it.length <= 230 })
        assertTrue(VoiceRules.pieces("  ").isEmpty())
    }
    @Test fun aPhoneThatIsTooSmallIsToldWhy() {
        assertNull(VoiceRules.unfit("kokoro", 7_500, "arm64-v8a")); assertTrue(VoiceRules.unfit("kokoro", 2_800, "arm64-v8a")!!.contains("2.7 GB")); assertNull(VoiceRules.unfit("piper", 2_800, "arm64-v8a"))
        assertNotNull(VoiceRules.unfit("piper", 8_000, "armeabi-v7a"))
        assertNull(VoiceRules.notNow("kokoro", 2_000, 200, 0)); assertNotNull(VoiceRules.notNow("kokoro", 700, 200, 0)); assertNotNull(VoiceRules.notNow("kokoro", 5_000, 200, 3))
        assertTrue((0..16).all { VoiceRules.threads(it) in 2..4 })
    }
    @Test fun aVoiceThatCannotKeepUpIsLetGo() {
        VoiceRules.Pace().let { assertFalse(it.tooSlow(500, 1000)); assertFalse(it.tooSlow(1500, 1300)); assertTrue(it.tooSlow(2100, 2000)) }
        VoiceRules.Pace().let { assertFalse(it.tooSlow(2100, 2000)); assertFalse(it.tooSlow(900, 2000)); assertFalse(it.tooSlow(2100, 2000)) }
        assertTrue(VoiceRules.Pace().tooSlow(5000, 2000)); assertFalse("a word or two says nothing", VoiceRules.Pace().tooSlow(1500, 600))
    }
    @Test fun theSoundIsTrimmedAndNeverClips() {
        val rate = 24000; val tone = FloatArray(rate * 2) { if (it in rate / 2 until rate * 3 / 2) (1.6 * sin(2 * PI * 220 * it / rate)).toFloat() else 0f }
        val pcm = VoiceRules.pcm(tone, rate, 200); val x = ShortArray(pcm.size / 2) { ((pcm[2 * it].toInt() and 255) or (pcm[2 * it + 1].toInt() shl 8)).toShort() }
        assertEquals("a second, a breath at each end, and the pause", 1.24, x.size / rate.toDouble(), 0.01)
        assertTrue("it reaches ${x.max()}", x.max() in 31_000..32_000); assertTrue("no flat tops", (1 until x.size).count { x[it] == x[it - 1] && x[it] > 31_000 } < 400)
        assertEquals(0, x.first().toInt()); assertEquals(0, VoiceRules.pcm(FloatArray(5000), rate, 200).size)
    }
    @Test fun anotherLanguageIsLeftToOtherVoices() {
        assertTrue(VoiceRules.english("Good morning.", null)); assertTrue(VoiceRules.english("Good morning.", "en-GB")); assertFalse(VoiceRules.english("Bonjour.", "fr")); assertFalse(VoiceRules.english("Доброе утро", null)); assertTrue(VoiceRules.english("21:30", null))
    }

    // ---------------------------------------------------------------- numbers into words

    @Test fun numbersAreSaidAsPeopleSayThem() {
        for ((written, said) in listOf(
            "It costs £1,250.50." to "It costs one thousand two hundred and fifty pounds fifty.", "$3.5 million" to "three point five million dollars", "£1" to "one pound", "₦20k" to "twenty thousand naira", "$0.75" to "seventy-five cents",
            "at 21:30" to "at twenty-one thirty", "at 9:05 pm." to "at nine oh five P.M..", "at 7:00" to "at seven o'clock", "by 6pm" to "by six P.M.", "2026-12-23" to "the twenty-third of December twenty twenty-six",
            "on 23 December" to "on the twenty-third of December", "December 1st" to "December the first", "in 1905 and 2005" to "in nineteen oh five and two thousand and five", "the 1990s" to "the nineteen nineties",
            "version 0.12.5" to "version zero point twelve point five", "3.14" to "three point one four", "1,000,001" to "one million and one", "5-10 minutes" to "five to ten minutes", "21st" to "twenty-first",
            "42%" to "forty-two percent", "8 GB" to "eight gigabytes", "1 km" to "one kilometre", "-4" to "minus four", "GPT4" to "GPT four", "Dr. Bello" to "Doctor Bello", "007" to "zero zero seven", "08012345678" to "zero eight zero one two three four five six seven eight",
            "e.g. tea" to "for example, tea", "R&D" to "R and D",
        )) assertEquals(written, said, VoiceNumbers.words(written))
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
        assertEquals("wˈɛl nˈQn", say.say("well-known")); assertEquals("", say.say("🙂")); assertEquals("ˌAˈɛm", say.say("A.M."))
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
    @Test fun piperVoicesGetTheirOwnSigns() {
        assertEquals("ɡləʊ, dʒˈɔɪ, æt, weə", VoicePhonemes.piper("ɡlQ, ʤˈY, at, wɛː", true)); assertEquals("ɡloʊ, mˈiːt, kˈɑː", VoicePhonemes.piper("ɡlO, mˈit, kˈɑ", false))
        val ids = mapOf("^" to 1L, "$" to 2L, "a" to 14L, "ɪ" to 74L, "aɪ" to 161L, "t" to 32L)
        assertArrayEquals("a double sound is one", longArrayOf(1, 0, 161, 0, 32, 0, 2), VoicePhonemes.piperIds("It", true, ids))
    }
}
