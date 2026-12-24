package com.anjy.atlas

import kotlinx.coroutines.runBlocking
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.*
import org.junit.Test
import java.io.File
import java.nio.file.Files

/**
 * Erase Atlas on the phone (EraseRules.kt), on made-up folders: nothing is left behind, a link is never followed, a stop
 * after any step is finished at the next start, every guardrail stops it alone, and only the page leads to it. On a real
 * Android: EraseOnDevice.kt. That the other device loses nothing: desktop/test/erase.test.mjs (the same order, the same sync).
 */
class EraseRulesTest {
    private val app = "com.anjy.atlas"
    private fun tmp(): File = Files.createTempDirectory("atlas-erase").toFile().also { it.deleteOnExit() }
    private fun put(f: File, t: String = "x") { f.parentFile!!.mkdirs(); f.writeText(t) }
    private fun link(at: File, to: File): Boolean = try { at.parentFile!!.mkdirs(); Files.createSymbolicLink(at.toPath(), to.toPath()); true } catch (_: Exception) { false }   // (Windows needs a right for it; CI is Linux)
    private fun left(d: File) = d.walkTopDown().filter { it != d && !(it.parentFile == d && it.isDirectory && it.list()!!.isEmpty()) }.map { it.relativeTo(d).path }.toList()

    /** A data folder with something in every store, the bots' browser, folders nobody told the list about, and links out of it. */
    private fun full(outside: File? = null): File {
        val d = File(tmp(), app).apply { mkdirs() }
        for (s in EraseRules.STORES) { val n = s.at.replace("*", "123"); if (n.substringAfterLast('/').contains('.') && !n.startsWith("files/vosk")) put(File(d, n), "{}") else put(File(d, "$n/deep/er/file.bin")) }
        put(File(d, "files/chat.json.bak")); put(File(d, "files/something-older.json")); put(File(d, "app_newthing/x")); put(File(d, "databases/a.db")); put(File(d, "no_backup/y")); put(File(d, "shared_prefs/WebViewChromiumPrefs.xml")); put(File(d, "code_cache/z"))
        if (outside != null) { link(File(d, "files/bot/job/out"), outside); link(File(d, "files/linked"), outside); link(File(d, "app_link"), outside) }
        return d
    }

    // ---- the list

    private val src = File("src/main/java").walk().filter { it.extension == "kt" }.associate { it.name to it.readText() }
    /** Every file, folder and settings file [text] names in Atlas's own folders. Names in constants are looked up in the same file. */
    private fun names(text: String): Set<String> {
        val consts = Regex("const val (\\w+) = \"([^\"]+)\"").findAll(text).associate { it.groupValues[1] to it.groupValues[2] }
        fun name(raw: String): String? = if (raw.startsWith("\"")) raw.trim('"').replace(Regex("\\$\\{.*|\\$\\w+"), "123") else consts[raw]
        val arg = "(\"[^\"]*(?:\\{[^}]*}[^\"]*)*\"|[A-Z_]+)"; val out = mutableSetOf<String>()
        for (m in Regex("\\b(filesDir|cacheDir|noBackupFilesDir)\\s*,\\s*$arg").findAll(text)) name(m.groupValues[2])?.let { out.add(mapOf("filesDir" to "files/", "cacheDir" to "cache/", "noBackupFilesDir" to "no_backup/").getValue(m.groupValues[1]) + it) }
        for (m in Regex("getSharedPreferences\\($arg").findAll(text)) name(m.groupValues[1])?.let { out.add("shared_prefs/$it.xml") }
        for (m in Regex("[A-Z]\\w*File\\(FilesDisk\\([^)]*\\), $arg").findAll(text)) name(m.groupValues[1])?.let { out.add("files/$it") }
        return out
    }
    @Test fun theListKnowsEveryFileAtlasKeeps() {
        val seen = src.filterKeys { it !in setOf("Erase.kt", "EraseRules.kt") }.flatMap { (f, t) -> names(t).map { it to f } }
        val missing = seen.filter { (n, _) -> generateSequence(n) { it.substringBeforeLast('/', "").ifEmpty { null } }.none { EraseRules.known(it) != null } }
        assertEquals("add these to EraseRules.STORES", emptyList<Pair<String, String>>(), missing)
        assertTrue("the scan sees the ways the app saves things: ${seen.size}", seen.size > 25)
        for (line in listOf("File(ctx.filesDir, \"new-store.json\")", "ctx.getSharedPreferences(\"new-store\", 0)", "SealedFile(FilesDisk(ctx.applicationContext.filesDir), \"new-store.json\", box)", "File(ctx.noBackupFilesDir, \"new-store\")", "const val F = \"new-store.json\"; File(app.filesDir, F)")) assertEquals(line, 1, names(line).count { EraseRules.known(it) == null })
    }
    @Test fun andWhatIsntAFile() {
        // a fifth alarm, a new job, a database or another folder has to be told to Erase.kt
        assertEquals(setOf("Reminders.kt", "BotExtras.kt", "HearKept.kt"), src.filterValues { Regex("\\.(setAlarmClock|setExact\\w*|setAndAllowWhileIdle|setRepeating|setInexactRepeating|setWindow)\\(").containsMatchIn(it) }.keys)
        for (bad in listOf("openOrCreateDatabase", "SQLiteOpenHelper", "openFileOutput", "getDir(", "obbDir", "WorkManager.")) assertEquals(bad, emptySet<String>(), src.filterKeys { it != "EraseRules.kt" }.filterValues { bad in it }.keys)
        assertEquals(setOf("BotBrowser.kt", "ImageGen.kt", "Erase.kt"), src.filterValues { Regex("MediaStore\\.(Downloads|Images\\.Media)\\.(DISPLAY_NAME|EXTERNAL_CONTENT_URI)").containsMatchIn(it) }.keys)
        val rem = src.getValue("Reminders.kt"); assertTrue(Regex("PendingIntent\\.getBroadcast\\(ctx, 0,\\s+Intent\\(ctx, AlarmReceiver::class\\.java\\)\\.setAction\\(action\\)").containsMatchIn(rem))
        val acts = Regex("= pending\\((ACTION_\\w+)").findAll(rem).map { it.groupValues[1] }.toSet(); assertEquals(setOf("ACTION_TICK", "ACTION_LOOK"), acts); for (x in acts) assertTrue(x, src.getValue("Erase.kt").contains("setAction(Reminders.$x)"))
        assertTrue(src.getValue("BotExtras.kt").contains("PendingIntent.getBroadcast(app, 77, Intent(app, RoutineReceiver::class.java)"))
        assertTrue(src.getValue("HearKept.kt").contains("PendingIntent.getBroadcast(app, NOTE, Intent(app, HearKeptReceiver::class.java)")); assertTrue(src.getValue("Erase.kt").contains("HearKept.NOTE to Intent(ctx, HearKeptReceiver::class.java)"))
    }

    // ---- erasing

    @Test fun nothingIsLeftAndALinkIsNeverFollowed() {
        val his = tmp(); put(File(his, "holiday.jpg"), "pixels"); val d = full(his); val sd = tmp(); put(File(sd, "files/a")); put(File(sd, "cache/b"))
        EraseRules.mark(d, false); val asked = mutableListOf<EraseRules.Step>()
        assertTrue(EraseRules.finish(d, listOf(sd), { asked.add(it) }))
        assertEquals(emptyList<String>(), left(d)); assertEquals(emptyList<String>(), left(sd)); assertFalse(EraseRules.underWay(d)); assertEquals("pixels", File(his, "holiday.jpg").readText())
        assertEquals("what he saved stays unless he ticked it", listOf(EraseRules.Step.KEYS, EraseRules.Step.SYSTEM), asked)
        val e = full(); EraseRules.mark(e, true); asked.clear(); assertTrue(EraseRules.finish(e, emptyList(), { asked.add(it) })); assertTrue(EraseRules.Step.OUTSIDE in asked)
        val broken = full(); put(File(broken, EraseRules.MARKER), ""); asked.clear(); assertTrue("a damaged marker still means it was confirmed", EraseRules.underWay(broken)); assertTrue(EraseRules.finish(broken, emptyList(), { asked.add(it) })); assertFalse(EraseRules.Step.OUTSIDE in asked)
    }
    @Test fun stoppedAfterAnyStepTheNextStartFinishes() {
        for (at in EraseRules.Step.entries) for (inAndroid in listOf(false, true)) {
            val d = full(); EraseRules.mark(d, true)
            try { EraseRules.finish(d, emptyList(), { if (inAndroid && it == at) throw IllegalStateException("off") }, { if (!inAndroid && it == at) throw IllegalStateException("off") }) } catch (_: IllegalStateException) {
                assertTrue("$at", EraseRules.underWay(d))
                for (f in listOf("shared_prefs/atlas_secrets.xml", "shared_prefs/atlas_ui.xml", "files/sync-state.json", "files/sync-gone.json")) assertFalse("$f after $at", File(d, f).exists())
            }
            if (EraseRules.underWay(d)) assertTrue(EraseRules.finish(d, emptyList(), {})); assertEquals("$at", emptyList<String>(), left(d))
        }
        val d = full(); EraseRules.mark(d, false); File(d, "${EraseRules.MARKER}.tmp").writeText("half"); File(d, EraseRules.MARKER).delete(); assertFalse("never confirmed", EraseRules.underWay(d)); EraseRules.dropUnconfirmed(d); assertTrue(File(d, "files/chat.json").exists() && !File(d, "${EraseRules.MARKER}.tmp").exists())
    }
    @Test fun onlyAtlassOwnFolder() {
        val d = full(); assertTrue(EraseRules.own(d, app)); assertFalse(EraseRules.own(d.parentFile!!, app)); assertFalse(EraseRules.own(File(d, "no"), app)); assertFalse(EraseRules.own(d, "com.other"))
        val at = File(tmp(), app); if (link(at, d)) assertFalse("a link to it isn't it", EraseRules.own(at, app))
    }

    // ---- the guardrails, each alone

    private var now = 0L
    private class Say(var waits: List<String> = emptyList(), var copy: String? = null, var here: Boolean = true, var him: String? = null)
    private fun flow(s: Say) = EraseRules.Flow({ now }, { s.waits }, { s.copy }, { s.here })
    /** Counts for [ms]; true when it says: now. */
    private suspend fun run(f: EraseRules.Flow, ms: Long): Boolean { val end = now + ms; while (now < end) { now += 100; if (f.tick() is EraseRules.Tick.Now) return true }; return false }
    @Test fun everyGuardrailStopsItAlone() = runBlocking {
        val ok = Say(); val a = flow(ok); assertNull(a.go("ERASE ATLAS") { ok.him }); assertFalse("not before ten seconds", run(a, 9_900)); assertTrue(run(a, 200)); assertFalse("only once", run(a, 20_000))
        suspend fun refused(what: String, s: Say, word: String = "ERASE ATLAS") { val f = flow(s); assertNotNull(what, f.go(word) { s.him }); assertFalse(what, run(f, 20_000)) }
        refused("the wrong word", Say(), "erase atlas"); refused("no word", Say(), ""); refused("with a space", Say(), "ERASE ATLAS ")
        refused("something at work", Say(waits = listOf("A bot is at work."))); refused("the copy is gone", Say(copy = "gone")); refused("not him", Say(him = "You didn't confirm it's you."))
        suspend fun stops(what: String, during: (Say, EraseRules.Flow) -> Unit) { val s = Say(); val f = flow(s); assertNull(f.go("ERASE ATLAS") { null }); assertFalse(run(f, 3_000)); during(s, f); assertFalse(what, run(f, 30_000)); assertTrue(what, f.tick() is EraseRules.Tick.Stopped) }
        stops("Cancel") { _, f -> f.cancel() }; stops("put away") { s, _ -> s.here = false }; stops("a trade opens, a bot starts or the laptop takes over") { s, _ -> s.waits = listOf("wait") }; stops("the copy goes") { s, _ -> s.copy = "gone" }; stops("frozen, or asleep") { _, _ -> now += 60_000 }
        val s = Say(); val f = flow(s); assertNotNull("cancelled while the phone asks", f.go("ERASE ATLAS") { f.cancel(); null }); assertFalse(run(f, 20_000))
        val again = Say(him = "no"); val g = flow(again); assertNotNull(g.go("ERASE ATLAS") { again.him }); again.him = null; assertNull("he can try again", g.go("ERASE ATLAS") { again.him })
    }
    @Test fun botsAndTradesHaveToWait() {
        assertNull(EraseRules.botsWait(listOf(BotRules.COMPLETED, BotRules.PAUSED, BotRules.CANCELLED, BotRules.FAILED))); assertNull(EraseRules.botsWait(emptyList()))
        for (st in listOf(BotRules.RUNNING, BotRules.QUEUED, BotRules.WAITING_RETRY, BotRules.AWAITING_APPROVAL, BotRules.NEEDS_REVIEW, "a state from the future")) assertNotNull(st, EraseRules.botsWait(listOf(BotRules.COMPLETED, st)))
        val fine = "PAPER · Demo (Bybit spot)\nEquity: \$100.00.\nPositions: none.\nOpen orders: none.\nNo confirmed plan."
        assertNull(EraseRules.tradeWait("Demo", fine)); assertTrue(EraseRules.tradeWait("Demo", fine.replace("Positions: none", "Positions: BTCUSDT 1"))!!.startsWith("Demo has an open trade")); assertNotNull(EraseRules.tradeWait("Demo", fine.replace("orders: none", "orders: #1 buy 1 X limit")))
        for (t in listOf("", "Error: offline", "Error: something went wrong (null)", "Positions: none.")) assertEquals(t, EraseRules.CANT_TRADE, EraseRules.tradeWait("Demo", t))
        val t = src.getValue("Trading.kt"); assertTrue("the words it reads are the ones the trading code says", t.contains("\"Positions: \${if (pos.length() == 0) \"none\"") && t.contains("\"Open orders: \${if (ord.length() == 0) \"none\""))
    }

    // ---- the copy

    @Test fun theCopyHasWhatHeWroteAndNoSecret() {
        val key = "AIzaSyFAKEFAKE1234"; val code = "ATLS-AAAA-BBBB-CCCC-DDDD-EEEE"; val hidden = listOf(key, code, "hunter2-hunter2", "abc")
        val parts = mapOf("chat" to JSONArray().put(JSONObject().put("text", "my key is ${key.lowercase()}, ${code.replace("-", "")}, hunter2-hunter2; \"quoted\" and fine")).toString(), "atlas-state" to JSONObject().put("tasks", JSONArray().put(JSONObject().put("title", "Call mum"))).toString())
        val t = EraseRules.copyText(parts, mapOf("theme2" to "dark", "some_key" to "zzz", "link_allow_control" to "[]", "noHaptics" to true), hidden, "1", "now"); val b = t.toByteArray(); val o = JSONObject(t).getJSONObject("data")
        for (s in listOf(key, code, code.replace("-", ""), "hunter2-hunter2")) assertFalse(s, t.contains(s, ignoreCase = true)); assertTrue(o.getJSONArray("chat").getJSONObject(0).getString("text").endsWith("\"quoted\" and fine")); assertEquals("Call mum", o.getJSONObject("atlas-state").getJSONArray("tasks").getJSONObject(0).getString("title"))
        assertEquals(setOf("theme2", "noHaptics"), o.getJSONObject("settings").keys().asSequence().toSet()); assertTrue(t.contains("cannot load it back"))
        val sha = EraseRules.sha(b); assertTrue(EraseRules.copyGood(b, sha, hidden)); assertFalse(EraseRules.copyGood(b + 32, sha, hidden)); assertFalse(EraseRules.copyGood(b.copyOf(b.size - 4), sha, hidden)); assertFalse(EraseRules.copyGood(ByteArray(0), sha, hidden))
        val bad = JSONObject().put("format", "atlas-copy").put("data", JSONObject().put("x", key)).toString().toByteArray(); assertFalse("a secret is in it", EraseRules.copyGood(bad, EraseRules.sha(bad), hidden))
        assertThrows(Exception::class.java) { EraseRules.copyText(mapOf("chat" to "[{\"half"), emptyMap(), hidden, "1", "now") }
    }

    // ---- nothing else leads to it

    @Test fun onlyTheButtonInMeOpensIt() {
        val uses = src.filterKeys { it !in setOf("Erase.kt", "EraseRules.kt", "EraseActivity.kt") }
        for ((f, t) in uses) { assertFalse(f, t.contains("EraseActivity") && f != "MainActivity.kt" || t.contains("Erase.begin") || t.contains("EraseRules.mark")); assertFalse("$f has a tool for it", Regex("fn\\(\"[a-z_]*erase", RegexOption.IGNORE_CASE).containsMatchIn(t)) }
        assertEquals(1, Regex("\\beraseCard\\(\\)").findAll(src.getValue("MainActivity.kt")).count())
        val page = src.getValue("EraseActivity.kt"); val m = File("src/main/AndroidManifest.xml").readText().substringAfter("\".EraseActivity\"").substringBefore("/>")
        assertTrue(m.contains("android:exported=\"false\"")); assertFalse(m.contains("intent-filter")); assertTrue(page.contains("if (!opened()) { finish(); return }")); assertTrue(page.contains("FLAG_SECURE") && page.contains("filterTouchesWhenObscured = true") && page.contains("ACCESSIBILITY_DATA_SENSITIVE_YES"))
        assertEquals("Continue and the red button follow the 700 ms rule", 2, Regex("AllowTap\\.guard\\(").findAll(page).count()); assertEquals("one way to begin", 1, src.values.sumOf { Regex("Erase\\.begin\\(").findAll(it).count() }); assertTrue(page.contains("OwnScreen.always(pill(label"))
        val a = src.getValue("AtlasApp.kt"); assertTrue("before anything of Atlas's is opened", a.contains("super.attachBaseContext(base); Erase.atStart(base)"))
        assertTrue("a phone without a lock erases nothing", page.contains("!= BiometricManager.BIOMETRIC_SUCCESS) \"This phone has no screen lock") && page.contains("noLock()?.let { return it }"))
    }
}
