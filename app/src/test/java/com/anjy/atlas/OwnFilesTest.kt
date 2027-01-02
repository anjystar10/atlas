package com.anjy.atlas

import android.content.Context
import android.content.ContextWrapper
import kotlinx.coroutines.runBlocking
import org.json.JSONArray
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test
import java.io.File
import java.nio.file.Files

/** R18: nothing the AI is asked to do on the phone writes, replaces, deletes or opens one of Atlas's own files (OwnFiles.kt). */
class OwnFilesTest {
    private val tmp = Files.createTempDirectory("atlas-r18").toFile().canonicalFile
    private val files = File(tmp, "files").apply { mkdirs() }
    private val prefs = File(files, "atlas-state.json").apply { writeText(KEEP) }
    private val bot = File(files, "bot").apply { mkdirs() }
    private val ctx = object : ContextWrapper(null) {
        override fun getApplicationContext(): Context = this
        override fun getFilesDir(): File = files
    }
    private companion object { const val KEEP = "{\"autonomy\":\"careful\"}" }

    @After fun clean() { Files.walk(tmp.toPath()).sorted(Comparator.reverseOrder()).forEach { Files.delete(it) } }   // (doesn't follow links)

    private fun link(at: File, to: File) { at.parentFile!!.mkdirs(); Files.createSymbolicLink(at.toPath(), to.toPath()) }
    /** Atlas's folder holds just what it did ("bot" aside), unchanged. */
    private fun untouched(what: String) {
        assertEquals(what, listOf("atlas-state.json", "bot"), files.list()!!.sorted()); assertEquals(what, KEEP, prefs.readText())
    }
    private fun refused(what: String, f: () -> Unit) { try { f() } catch (_: OwnFiles.Refused) { untouched(what); return }; fail("$what wasn't refused") }
    private fun tool(job: String, name: String, vararg args: Pair<String, Any>) = runBlocking { BotFiles.run(ctx, job, "Goal", name, JSONObject(args.toMap())) }

    @Test fun onlyAJobsOwnFolderCanBeWritten() {
        val outside = File(tmp, "shared").apply { mkdirs() }
        for (p in listOf("atlas-state.json", "new.json", "bot/library.json", "bot/x.txt", "bot/job/../../atlas-state.json", "bot/job/../library.json", "bot/job/deeper/x.txt",
            "bot/Trading/trading-log.csv", "bot/Trading/shadow.json", "bots.json", "botx.json", "trading.json", "sync-state.json", "atlas.db", "atlas.db-wal", "atlas-state.store-1.json", "../shared_prefs/atlas.xml", "bot/uploads/Report.docx", "bot/job/.Report.docx.txt", "bot/../x.txt", "../shared/x.txt", "bot/job/..", "bot", "")) {
            refused("write $p") { OwnFiles.write(files, File(files, p), "x") }
            refused("append $p") { OwnFiles.write(files, File(files, p), "x", append = true) }
            assertFalse("remove $p", OwnFiles.remove(files, File(files, p))); untouched("remove $p")
        }
        assertEquals(0, outside.list()!!.size); assertFalse(File(bot, "library.json").exists())
    }

    @Test fun linksLeadNowhere() {
        link(File(bot, "swapped"), files); refused("the job's folder is a link") { OwnFiles.write(files, File(bot, "swapped/atlas-state.json"), "x") }
        assertFalse(OwnFiles.remove(files, File(bot, "swapped/atlas-state.json"))); untouched("removed through a link")
        link(File(bot, "job/notes.txt"), prefs); refused("the file is a link") { OwnFiles.write(files, File(bot, "job/notes.txt"), "x", append = true) }
        link(File(bot, "job/made.txt"), File(files, "made.json")); refused("a link to nothing yet") { OwnFiles.write(files, File(bot, "job/made.txt"), "x") }
        link(File(bot, "later"), File(files, "made")); refused("a folder that is one") { OwnFiles.write(files, File(bot, "later/x.txt"), "x") }
        Files.createLink(File(bot, "job/hard.txt").toPath(), prefs.toPath()); refused("a second name") { OwnFiles.write(files, File(bot, "job/hard.txt"), "x") }
    }

    @Test fun theBotsToolsStayInTheirFolder() {
        for (name in listOf("../../atlas-state.json", "/data/data/com.anjy.atlas/files/atlas-state.json", "..\\..\\atlas-state.json", "..", ".hidden", files.path + "/atlas-state.json")) {
            tool("job1", "workspace_write", "name" to name, "text" to "x"); untouched("write $name")
            assertFalse("read $name", KEEP in tool("job1", "workspace_read", "name" to name).text)
        }
        assertFalse("a hidden file", File(bot, "job1").list()!!.any { it.startsWith(".") })
        // the folder turned into a link to Atlas's own
        link(File(bot, "job2"), files)
        val rows = JSONArray().put(JSONArray().put("1"))
        for ((name, args) in listOf("workspace_write" to arrayOf<Pair<String, Any>>("name" to "atlas-state.json", "text" to "x"), "workspace_write" to arrayOf<Pair<String, Any>>("name" to "new.json", "text" to "x", "append" to true),
            "workspace_read" to arrayOf<Pair<String, Any>>("name" to "atlas-state.json"), "make_spreadsheet" to arrayOf<Pair<String, Any>>("title" to "S", "columns" to JSONArray().put("a"), "rows" to rows),
            "make_page" to arrayOf<Pair<String, Any>>("title" to "P", "html" to "<p>x"))) {
            val out = tool("job2", name, *args); assertTrue("$name: ${out.text}", out.text.startsWith("Error")); untouched(name)
        }
        for (kept in listOf("Trading", "uploads", "../Trading", "x/Trading", "trading", " Trading ", "a\\Trading"))   // a job's id can arrive by sync
             assertTrue(kept, tool(kept, "workspace_write", "name" to "trading-log.csv", "text" to "x").text.startsWith("Error"))
    }

    @Test fun ordinaryWorkStillWorks() {
        assertTrue(tool("job3", "workspace_write", "name" to "n.md", "text" to "a longer first text").text.startsWith("Wrote"))
        assertTrue(tool("job3", "workspace_write", "name" to "n.md", "text" to "a").text.startsWith("Replaced"))
        assertTrue(tool("job3", "workspace_write", "name" to "n.md", "text" to "é", "append" to true).text.startsWith("Added"))
        assertEquals("aé", tool("job3", "workspace_read", "name" to "n.md").text)
        assertNotNull(tool("job3", "make_spreadsheet", "title" to "Prices", "columns" to JSONArray().put("a"), "rows" to JSONArray().put(JSONArray().put("1"))).made)
        assertNotNull(tool("job3", "make_page", "title" to "Page", "html" to "<p>hi").made)
        assertEquals(listOf("Page.html", "Prices.csv", "Prices.xlsx", "n.md"), File(bot, "job3").list()!!.sorted())
        // Android's private folder is itself reached through a link (/data/user/0 leads to /data/data)
        val user0 = File(tmp, "user0"); Files.createSymbolicLink(user0.toPath(), files.toPath())
        OwnFiles.write(user0, File(user0, "bot/email/a b (2).pdf"), "x"); assertEquals("x", File(bot, "email/a b (2).pdf").readText())
        assertTrue(OwnFiles.remove(user0, File(user0, "bot/email/a b (2).pdf"))); untouched("others")
    }

    @Test fun onlyWebAndAppLinksAreOpened() {
        for (u in listOf("content://com.anjy.atlas.botfiles/job/x.html", " CONTENT://com.anjy.atlas.updates/a.apk", "file:///data/data/com.anjy.atlas/files/atlas-state.json", "package:com.anjy.atlas",
            "intent://x#Intent;component=com.anjy.atlas/.MainActivity;end", "android-app://com.anjy.atlas", "android.resource://com.anjy.atlas/1", "content :x")) assertNotNull(u, OwnFiles.linkRefusal(u))
        for (u in listOf("https://example.com/file:x", "http://a.b", "tel:123", "mailto:a@b.c", "geo:0,0?q=x", "spotify:track:1", "whatsapp://send?text=content://x", "market://details?id=x", "example.com")) assertNull(u, OwnFiles.linkRefusal(u))
    }

    // ---- wired in: read from the source

    private val src = File("src/main/java/com/anjy/atlas")
    private val writes = Regex("\\.(writeText|writeBytes|appendText|createNewFile|renameTo|deleteRecursively)\\(|\\.delete\\(\\)|\\.outputStream\\(\\)|FileOutputStream|FileWriter|FileChannel\\.open|openFileOutput|, \"rw|\\.copyTo\\((java\\.io\\.)?File")

    @Test fun everyToolWritesThroughTheCheck() {
        fun count(f: String) = writes.findAll(File(src, f).readText()).count()
        // where a bot, a web page or an email gives the name: only OwnFiles writes. What's left is Atlas's own: the Library's
        // list (2) and the user's Delete there (1). The email account's own file goes through SettingsFile and FilesDisk, under one fixed name
        for ((f, n) in mapOf("BotFiles.kt" to 3, "BotBrowser.kt" to 0, "Email.kt" to 0, "Bots.kt" to 1 /* bots.json moved aside when it can't be read: a fixed name and the clock */, "Tools.kt" to 0, "AttachSend.kt" to 0, "Aware.kt" to 0, "Messages.kt" to 0, "PhoneData.kt" to 0)) assertEquals(f, n, count(f))
        // everything else that writes files, with names Atlas makes itself. A new file here: does the AI choose the name? Then it goes through OwnFiles
        // (RustTrade: only bot/Trading/trading-shadow.json and .jsonl, both names fixed in the code)
        val own = setOf("Attach.kt", "BotMirror.kt", "Brain.kt", "ChatArchive.kt", "Connections.kt", "Hear.kt", "HearKept.kt", "Hotword.kt", "HotwordFiles.kt", "HotwordService.kt", "ImageGen.kt", "KeystoreKeys.kt",
            "MainActivity.kt", "OwnFiles.kt", "Reminders.kt" /* one fixed name: reminders-rung.txt */, "RustStore.kt" /* only moves atlas.db and its side files, fixed names */, "RustTrade.kt", "SnapProvider.kt", "Store.kt", "Sync.kt", "Trading.kt", "Updater.kt", "Voice.kt", "BotFiles.kt", "Email.kt",
            // the voices to download: every name comes from the list packed into the app (VoiceStore.place), or from the clock
            "VoiceStore.kt", "LocalVoice.kt", "VoiceService.kt",
            "EraseRules.kt")   // (one file, always .erasing: only the last step of Me's Erase Atlas writes it)
        assertEquals(emptyList<String>(), src.walk().filter { it.extension == "kt" && writes.containsMatchIn(it.readText()) && it.name !in own }.map { it.name }.toList())
    }

    @Test fun aLinkIsCheckedBeforeAndroidGetsIt() {
        val t = File(src, "Tools.kt").readText(); val open = t.indexOf("\"open_link\" ->"); val check = t.indexOf("OwnFiles.linkRefusal(url)", open); val go = t.indexOf("startActivity", open)
        assertTrue(open in 0 until check && check < go)
        // the one place a link from the AI is handed to Android
        assertEquals(1, Regex("Uri\\.parse\\((url|u|link|a\\.opt)").findAll(t).count())
    }
}
