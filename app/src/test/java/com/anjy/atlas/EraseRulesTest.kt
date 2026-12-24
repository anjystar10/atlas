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
        for (m in Regex("FilesDisk\\([^)]*\\)\\.(?:read|write)\\($arg").findAll(text)) name(m.groupValues[1])?.let { out.add("files/$it") }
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
    @Test fun withoutAConfirmedEraseNothingGoes() {
        val d = full(); val n = d.walkTopDown().count(); assertThrows(IllegalStateException::class.java) { EraseRules.finish(d, emptyList(), {}) }; assertEquals(n, d.walkTopDown().count())
    }
    /** R23-R5: Android answers "null" for a folder it can't read. That is not an empty one. */
    @Test fun aFolderThatCantBeListedIsNotEmpty() {
        try {
            for (shut in listOf("", "files", "files/bot", "no_backup", "shared_prefs", "app_newthing")) {
                val d = full(); EraseRules.mark(d, false); val at = if (shut.isEmpty()) d else File(d, shut); EraseRules.list = { f -> if (f == at) null else f.listFiles() }
                assertFalse("$shut can't be read", EraseRules.finish(d, emptyList(), {})); assertTrue("so the next start tries again: $shut", EraseRules.underWay(d)); assertTrue(at.exists())
                EraseRules.list = { it.listFiles() }; assertTrue(EraseRules.finish(d, emptyList(), {})); assertEquals(emptyList<String>(), left(d))
            }
            val d = full(); val other = tmp(); put(File(other, "cache/b")); EraseRules.mark(d, false); EraseRules.list = { f -> if (f == other) null else f.listFiles() }; assertFalse(EraseRules.finish(d, listOf(other), {})); assertTrue(EraseRules.underWay(d))
            assertTrue("one that isn't there is empty", EraseRules.finish(d, listOf(File(other, "never")), {}))
        } finally { EraseRules.list = { it.listFiles() } }
    }
    /** R23-R2: "nothing was erased" is said only when the marker is certainly gone. */
    @Test fun onceTheMarkerIsWrittenItIsNeverCalledNothing() {
        val d = full(); val n = d.walkTopDown().count()
        assertThrows(EraseRules.NotBegun::class.java) { EraseRules.commit({ EraseRules.mark(d, false) }, { EraseRules.unmark(d) }) { throw IllegalStateException("Android refused") } }; assertFalse(EraseRules.underWay(d)); assertEquals(n, d.walkTopDown().count())
        assertThrows("the marker can't be taken away", EraseRules.Certain::class.java) { EraseRules.commit({ EraseRules.mark(d, false) }, { false }) { throw IllegalStateException("x") } }; assertTrue(EraseRules.underWay(d))
        assertThrows("coming back from the end is an error too", EraseRules.Certain::class.java) { EraseRules.commit({}, { !EraseRules.underWay(d) }) {} }; assertTrue(EraseRules.unmark(d)); assertTrue(EraseRules.unmark(d))
        assertThrows(EraseRules.NotBegun::class.java) { EraseRules.commit({ throw java.io.IOException("full") }, { EraseRules.unmark(d) }) { fail("never") } }
        val page = src.getValue("EraseActivity.kt"); assertTrue(Regex("catch \\(_: EraseRules\\.NotBegun\\) \\{ page\\(\"Nothing was erased\"").containsMatchIn(page)); assertTrue(Regex("catch \\(_: EraseRules\\.Certain\\) \\{ page\\(\"Atlas will be erased\", \"[^\"]*next time it starts").containsMatchIn(page))
        assertEquals("only one place says it", 1, Regex("page\\(\"Nothing was erased").findAll(page).count()); assertTrue(src.getValue("Erase.kt").contains("EraseRules.commit({ check("))
    }

    // ---- what the page says about the other device (R23-R1)

    @Test fun thePageTellsOnlyWhatThisPhoneKnows() {
        val now = 100L * 86_400_000; val h = 3_600_000L; val time = { ms: Long -> "on day ${ms / 86_400_000}" }
        fun link(others: List<Pair<String, Long>> = listOf("windows" to now - h), linked: Boolean = true, locked: Boolean = false, lastAt: Long = now - 60_000, pending: Int = 0, after: Boolean = false, began: Long = 0, tooBig: Int = 0) = EraseRules.linkWords(EraseRules.Link(linked, locked, others, lastAt, pending, after, began, tooBig), now, time)
        fun all(w: EraseRules.LinkWords) = listOf(w.device.first, w.device.second, w.cloud.first, w.cloud.second).plus(w.warn).joinToString(" | ")
        val alone = link(emptyList()); val fresh = link(); val stale = link(listOf("windows" to now - 20 * 24 * h)); val never = link(lastAt = 0); val off = link(linked = false); val locked = link(locked = true)
        for (w in listOf(alone, fresh, stale, never, off, locked)) { assertFalse(all(w), all(w).contains("keeps everything")); assertFalse(all(w).contains("brings the synced things back")) }
        assertTrue(alone.warn.single().contains("No other device has synced. Without your link code nobody can open the cloud copy again, you included")); assertTrue(all(link(listOf("windows" to 0L))).contains("No other device has synced"))
        assertEquals("Your PC", fresh.device.first); assertTrue(fresh.device.second.contains("If Atlas there is still linked") && fresh.device.second.contains("If you erased or unlinked it since, it doesn't")); assertTrue(fresh.warn.isEmpty())
        assertTrue(stale.warn.single().startsWith("Your PC hasn't synced since day 80")); assertTrue(never.warn.single().contains("never finished a sync")); assertTrue(off.warn.isEmpty()); assertTrue(locked.warn.single().contains("can't open the link code"))
        assertTrue(link(pending = 2).warn.single().startsWith("2 changes haven't gone up yet")); assertTrue(link(pending = 1).warn.single().startsWith("1 change hasn't gone up yet")); assertTrue(link(after = true).warn.single().startsWith("Something was saved here after the last sync"))
        // this phone from before an erase stays in the cloud as a device and never speaks again (R23-R8)
        val old = link(listOf("android" to now - 2 * h), began = now - h); assertTrue(old.warn.single().contains("No other device has synced")); assertTrue(old.device.second.contains("it may be this phone from before an erase")); assertFalse(all(old).contains("still linked"))
        val both = link(listOf("windows" to now - 1000, "android" to now - 2 * h), began = now - h); assertTrue(both.warn.isEmpty()); assertEquals("Your PC", both.device.first); assertTrue(src.getValue("Sync.kt").substringAfter("fun link(").substringBefore("fun unlink").contains("Store.putString(ctx, \"link_began\""))
        assertTrue("a PC away for weeks isn't hidden", link(listOf("android" to now - h, "windows" to now - 20 * 24 * h)).device.second.endsWith("Your PC last synced on day 80")); assertTrue(link(tooBig = 2).warn.single().contains("too big for the sync cloud, so they are only on this phone"))
        for (w in listOf(alone, fresh, stale, never)) assertTrue(w.cloud.second.contains("only your link code opens it"))
        val page = src.getValue("EraseActivity.kt"); assertTrue(page.contains("Show the Code")); assertTrue("it syncs first", page.indexOf("Sync.runOnce(applicationContext)") in 0 until page.indexOf("Erase.look(applicationContext)")); assertTrue(page.contains("link.warn.forEach"))
        // both devices say the same
        val pc = File("../desktop/renderer/erase.js").readText()
        for (x in listOf("No other device has synced. Without your link code nobody can open the cloud copy again, you included. Save the code first, or link your", "If Atlas there is still linked, it keeps what it has:", "If you erased or unlinked it since, it doesn't", "It stays, but only your link code opens it. Linking", "Something was saved here after the last sync and may not have gone up", "so what is here is not in the cloud copy. Erasing it loses it.")) { assertTrue("PC: $x", pc.contains(x)); assertTrue("phone: $x", src.getValue("EraseRules.kt").contains(x)) }
    }
    @Test fun whatItSaysAfterwardsIsTrue() {
        assertFalse(Erase.freshWords(false, 0).contains("Everything")); assertTrue(Erase.freshWords(false, 3).contains("are still in Pictures/Atlas and Download/Atlas")); assertTrue(Erase.freshWords(true, 2).contains("2 of the pictures")); assertFalse(Erase.freshWords(true, 0).contains("Pictures"))
        val d = full(); EraseRules.mark(d, false); val l = EraseRules.leftovers(d); assertEquals(3, l.size); assertTrue(l.none { it.contains(EraseRules.MARKER) })
        for (u in listOf("content://com.android.externalstorage.documents/document/primary:Download/Atlas/copy.json", "content://com.android.providers.downloads.documents/document/raw:/storage/emulated/0/Download/Atlas/x.json", "content://x/document/primary:pictures/atlas/a.json")) assertTrue(u, EraseRules.savedPlace(u))
        for (u in listOf("content://com.android.externalstorage.documents/document/primary:Download/Atlas copy.json", "content://x/document/primary:Documents/copy.json", "file:///data/copy.json")) assertFalse(u, EraseRules.savedPlace(u))
    }

    // ---- each guard's own line, on the Android side, where only an emulator could run it (R23-R3)

    @Test fun noGuardCanGoUnnoticed() {
        val e = src.getValue("Erase.kt"); val p = src.getValue("EraseActivity.kt")
        for (x in listOf("EraseRules.botsWait(live)?.let { out.add(it) }", "if (file == null) out.add(", "if (Conversation.busy) out.add(", "if (Remote.controlled()) out.add(", "if (OwnScreen.shut()) out.add(", "?.distinct() ?: listOf(EraseRules.CANT_TRADE)", "if (Application.getProcessName() != base.packageName) return leave()",
            "check(EraseRules.own(data, base.packageName))", "check(EraseRules.own(app.dataDir, app.packageName))", "stopHelpers(app); leave()", "saved(ctx).any { it.first !in before }", "if (v.problem != null) shut.add(what)")) assertEquals(x, 1, e.split(x).size - 1)
        for (x in listOf("if (!opened()) { finish(); return }", "SystemClock.uptimeMillis() - asked < 5_000; asked = 0L", "window.addFlags(WindowManager.LayoutParams.FLAG_SECURE)", "filterTouchesWhenObscured = true", "setAccessibilityDataSensitive(View.ACCESSIBILITY_DATA_SENSITIVE_YES)", "id == android.R.id.paste || id == android.R.id.pasteAsPlainText) false", "if (flow?.proving != true && !picking && ::col.isInitialized) finish()",
            "override fun onDestroy() { flow?.cancel()", "{ inFront && !isFinishing }", "if (stops.isEmpty())", "noLock()?.let { return it }", "if (c.isActive) c.resume(null) }", "Erase.copyThere(applicationContext, at, sha)", "setConfirmationRequired(true)")) assertEquals(x, 1, p.split(x).size - 1)
        assertEquals("only a success of the phone's own lock is a yes", 1, Regex("onAuthenticationSucceeded\\([^)]*\\) \\{ if \\(c\\.isActive\\) c\\.resume\\(null\\)").findAll(p).count())
    }
    @Test fun onlyAtlassOwnFolder() {
        val d = full(); assertTrue(EraseRules.own(d, app)); assertFalse(EraseRules.own(d.parentFile!!, app)); assertFalse(EraseRules.own(File(d, "no"), app)); assertFalse(EraseRules.own(d, "com.other"))
        val at = File(tmp(), app); if (link(at, d)) assertFalse("a link to it isn't it", EraseRules.own(at, app))
    }

    // ---- what Atlas needs stays, and nothing of his in it (King Anjy, 2026-12-24)

    private val stays = listOf("files/models/atlas-model.gguf", "files/vosk-small-en-us-0.15/.complete", "files/vosk-small-en-us-0.15/README", "files/vosk-small-en-us-0.15/am/final.mdl", "files/vosk-small-en-us-0.15/conf/model.conf", "files/vosk-small-en-us-0.15/graph/Gr.fst", "files/vosk-small-en-us-0.15/graph/phones/word_boundary.int", "files/vosk-small-en-us-0.15/ivector/final.ie", "no_backup/voices/aaaaaaaaaaaa-model.onnx", "no_backup/voices/bbbbbbbbbbbb-bm_george.bin").sorted()
    private val planted = listOf("files/models/incoming.tmp", "files/models/anjy-adapter.gguf", "files/models/notes/words.txt", "files/vosk-small-en-us-0.15/taught.txt", "files/vosk-small-en-us-0.15/am/his.wav", "files/vosk-small-en-us-0.15/recordings/one.pcm", "no_backup/voices/bbbbbbbbbbbb-bm_george.bin.part", "no_backup/voices/cccccccccccc-anjy.bin", "no_backup/voices/picked.json", "no_backup/voices/his/clone.wav", "no_backup/hearing/kept.enc")
    private fun tree(d: File) = d.walkTopDown().filter { it.isFile }.map { it.relativeTo(d).invariantSeparatorsPath }.sorted().toList()
    private fun engines(): File { val d = full(); listOf("files/models", "files/vosk-123", "no_backup/voices").forEach { File(d, it).deleteRecursively() }; stays.forEach { put(File(d, it), "plain") }; planted.forEach { put(File(d, it), "PLANTED-ANJY PLANTED-KEY") }; return d }
    private fun <T> withVoices(f: () -> T): T { EraseRules.voiceFiles = mapOf("aaaaaaaaaaaa-model.onnx" to 5L, "bbbbbbbbbbbb-bm_george.bin" to 5L, "dddddddddddd-lewis.bin" to 9L); try { return f() } finally { EraseRules.voiceFiles = emptyMap() } }
    @Test fun whatAtlasNeedsStaysAndNothingOfHis() = withVoices {
        val his = tmp(); put(File(his, "holiday.jpg")); val d = engines(); link(File(d, "files/models/out"), his); EraseRules.mark(d, false); assertTrue(EraseRules.finish(d, emptyList(), {}))
        assertEquals("exactly what is needed", stays, tree(d)); assertTrue(d.walkTopDown().none { it.isFile && "PLANTED" in it.readText() }); assertTrue(File(his, "holiday.jpg").exists()); assertFalse(File(d, "files/models/out").exists())
        assertEquals("nothing is left to tell him", emptyList<String>(), EraseRules.leftovers(d))
        // a file of the right name that isn't whole is not a voice
        val e = engines(); put(File(e, "no_backup/voices/dddddddddddd-lewis.bin"), "half"); EraseRules.mark(e, false); assertTrue(EraseRules.finish(e, emptyList(), {})); assertEquals(stays, tree(e))
        // cut off after any step, the next start ends with the same
        for (at in EraseRules.Step.entries) { val c = engines(); EraseRules.mark(c, false); try { EraseRules.finish(c, emptyList(), {}) { if (it == at) throw IllegalStateException("off") } } catch (_: IllegalStateException) {}; if (EraseRules.underWay(c)) assertTrue(EraseRules.finish(c, emptyList(), {})); assertEquals("$at", stays, tree(c)) }
    }
    @Test fun withoutTheListOfVoicesNoneCanBeTold() { val d = engines(); EraseRules.mark(d, false); assertTrue(EraseRules.finish(d, emptyList(), {})); assertEquals(stays.filter { !it.startsWith("no_backup/") }, tree(d)) }
    @Test fun everyStoreSaysWhichItIs() {
        assertEquals("only what he agreed to on 2026-12-24 stays; a store without a reason to stay is his", listOf("files/models", "files/vosk-*", "no_backup/voices"), EraseRules.KEPT_STORES.map { it.at }); assertTrue(EraseRules.KEPT_STORES.all { it.keep!!.length > 5 })
        for (p in listOf("files/models/new.bin", "files/models", "no_backup/voices/x", "files/vosk-small/new/x.mdl", "files/new-model/atlas-model.gguf", "no_backup/new/x")) assertFalse(p, EraseRules.needed(p, 5)); assertNull("a name nobody told the list", EraseRules.known("no_backup/new"))
        val e = src.getValue("Erase.kt"); assertTrue("the list the app itself uses", e.contains("VoiceList.of(ctx.assets.open(\"voices.json\")")); assertTrue("and the offline model's record is written again without its file's name", e.contains(".edit().clear().putString(\"name\", \"Offline model\").commit()"))
        assertTrue(src.getValue("Brain.kt").contains("File(File(ctx.filesDir, \"models\").apply { mkdirs() }, \"atlas-model.gguf\")")); assertTrue(src.getValue("HotwordFiles.kt").contains("File(target, \".complete\")"))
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
        // coins he owns on Bybit are nobody's to watch; an order there, something owed, or any position elsewhere is
        val coins = fine.replace("Positions: none", "Positions: BTCUSDT 0.5 (\$30,000.00); ETHUSDT 2 (\$7,000.00)"); assertNull(EraseRules.tradeWait("Spot", coins, bybit = true)); assertNotNull("a prop firm's position", EraseRules.tradeWait("Firm", coins.replace("Bybit spot", "ProjectX futures"))); assertNotNull(EraseRules.tradeWait("Firm", coins.replace("Bybit spot", "ProjectX futures"), bybit = true))
        assertTrue(EraseRules.tradeWait("Spot", coins.replace("orders: none", "orders: #1 sell 1 BTCUSDT limit"), bybit = true)!!.startsWith("Spot has an open order")); assertNotNull("owed", EraseRules.tradeWait("Spot", coins.replace("ETHUSDT 2", "ETHUSDT -2"), bybit = true)); assertEquals(EraseRules.CANT_TRADE, EraseRules.tradeWait("Spot", "Error: offline", bybit = true))
        for (t in listOf("", "Error: offline", "Error: something went wrong (null)", "Positions: none.")) assertEquals(t, EraseRules.CANT_TRADE, EraseRules.tradeWait("Demo", t))
        val t = src.getValue("Trading.kt"); assertTrue("the words it reads are the ones the trading code says", t.contains("\"Positions: \${if (pos.length() == 0) \"none\"") && t.contains("\"Open orders: \${if (ord.length() == 0) \"none\""))
    }

    // ---- the copy

    @Test fun theCopyHasWhatHeWroteAndNoSecret() {
        val key = "AIzaSyFAKEFAKE1234"; val code = "ATLS-AAAA-BBBB-CCCC-DDDD-EEEE"; val hidden = listOf(key, code, "hunter2-hunter2", "abc")
        val parts = mapOf("chat" to JSONArray().put(JSONObject().put("text", "my key is ${key.lowercase()}, ${code.replace("-", "")}, hunter2-hunter2; \"quoted\" and fine")).toString(), "atlas-state" to JSONObject().put("tasks", JSONArray().put(JSONObject().put("title", "Call mum"))).toString())
        val t = EraseRules.copyText(parts, mapOf("theme2" to "dark", "some_key" to "zzz", "link_allow_control" to "[]", "noHaptics" to true), hidden, "1", "now"); val b = t.toByteArray(); val o = JSONObject(t).getJSONObject("data")
        for (s in listOf(key, code, code.replace("-", ""), "hunter2-hunter2")) assertFalse(s, t.contains(s, ignoreCase = true)); assertTrue(o.getJSONArray("chat").getJSONObject(0).getString("text").endsWith("\"quoted\" and fine")); assertEquals("Call mum", o.getJSONObject("atlas-state").getJSONArray("tasks").getJSONObject(0).getString("title"))
        assertEquals(setOf("theme2", "noHaptics"), o.getJSONObject("settings").keys().asSequence().toSet()); assertTrue(t.contains("cannot load it back")); assertTrue(t.contains("shorter than 6 characters")); assertFalse(t.contains("No keys"))
        for (x in listOf("ABCD EFGH IJKL", "abcd-efgh-ijkl", "abcdefghijkl")) assertFalse(x, EraseRules.copyText(mapOf("chat" to JSONArray().put("app: $x").toString()), emptyMap(), listOf("abcdefgh ijkl"), "1", "now").contains("ijkl", ignoreCase = true))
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
        val a = src.getValue("AtlasApp.kt"); assertTrue("before anything of Atlas's is opened", a.contains("super.attachBaseContext(base); Erase.atStart(base) }"))
        assertTrue("a phone without a lock erases nothing", page.contains("!= BiometricManager.BIOMETRIC_SUCCESS) \"This phone has no screen lock") && page.contains("noLock()?.let { return it }"))
    }
}
