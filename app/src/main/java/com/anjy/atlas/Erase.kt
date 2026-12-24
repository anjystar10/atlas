package com.anjy.atlas

import android.app.ActivityManager
import android.app.AlarmManager
import android.app.Application
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.job.JobScheduler
import android.content.ContentUris
import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Process
import android.provider.MediaStore
import android.util.AtomicFile
import android.util.Log
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.security.KeyStore

/**
 * Erase Atlas on the phone: the Android side of [EraseRules] (which explains how it works). Only [EraseActivity] calls
 * [begin], after every guardrail; [atStart] runs before anything else of Atlas's in every process.
 */
object Erase {
    private const val TAG = "AtlasErase"
    @Volatile private var fresh = false
    /** He ticked the box for his saved pictures and downloads, and what is still there of them. */
    @Volatile private var ticked = false
    @Volatile private var savedLeft = 0

    /** Atlas's folders besides its data folder: the part Android opens before the first unlock, and its part of the shared storage. */
    private fun others(ctx: Context): List<File> = listOf(ctx.createDeviceProtectedStorageContext().dataDir) +
        (try { (ctx.getExternalFilesDirs(null) + ctx.externalCacheDirs).filterNotNull() } catch (_: Exception) { emptyList() })

    /** AtlasApp's very first line. When an erase is under way it is finished here, before any store, screen or service exists. */
    fun atStart(base: Context) {
        val data = base.dataDir
        if (!EraseRules.underWay(data)) { if (Application.getProcessName() == base.packageName) EraseRules.dropUnconfirmed(data); return }
        // Atlas's two helper processes (Hey Atlas, the local brain) wait: the main one erases, and Android starts them again if they're needed
        if (Application.getProcessName() != base.packageName) return leave()
        val done = try {
            stopHelpers(base)
            check(EraseRules.own(data, base.packageName)) { "not Atlas's folder" }
            EraseRules.voiceFiles = voiceFiles(base)
            EraseRules.finish(data, others(base), { android(base, it) })
        } catch (e: Exception) { Log.w(TAG, "stopped: ${e.javaClass.simpleName}"); false }
        Log.i(TAG, if (done) "done" else "not finished")
        if (done) { fresh = true; savedLeft = try { saved(base).size } catch (_: Exception) { 0 }; return }
        try {
            val nm = base.getSystemService(NotificationManager::class.java)
            nm.createNotificationChannel(android.app.NotificationChannel("atlas_erase", "Erase Atlas", NotificationManager.IMPORTANCE_HIGH))
            nm.notify(Notices.One.ERASE.id, android.app.Notification.Builder(base, "atlas_erase").setSmallIcon(android.R.drawable.ic_delete).setContentTitle("Atlas is still being erased")
                .setStyle(android.app.Notification.BigTextStyle().bigText(stuckWords(data, base.packageName))).setContentText(stuckWords(data, base.packageName)).build())
        } catch (_: Exception) {}
        leave()
    }
    /** What is in the way, by name, and what helps with that (R23-R7). */
    private fun stuckWords(data: File, app: String): String = if (!EraseRules.own(data, app)) "Atlas's folder isn't what it should be (${data.path}), so Atlas deletes nothing more. It won't open half-erased. Uninstalling Atlas removes everything that is left."
        else EraseRules.leftovers(data).let { l -> (if (l.isEmpty()) "Something went wrong while erasing." else "These couldn't be deleted yet: ${l.joinToString()}.") + " Restart the phone, then open Atlas: it finishes by itself. It won't open half-erased." }
    /** Atlas's own list of voices, as the files they are kept in. Without it none can be told from something else, and they go. */
    internal fun voiceFiles(ctx: Context): Map<String, Long> = try { VoiceList.of(ctx.assets.open("voices.json").use { String(it.readBytes()) }).voices.flatMap { it.files }.associate { it.file to it.size } } catch (e: Exception) { Log.w(TAG, "no list of voices: ${e.javaClass.simpleName}"); emptyMap() }
    /** Ends this process on the spot: nothing it still holds in memory is written any more. */
    internal fun leave() { Process.killProcess(Process.myPid()); Runtime.getRuntime().halt(0) }

    private fun stopHelpers(ctx: Context) = ctx.getSystemService(ActivityManager::class.java).runningAppProcesses.orEmpty().filter { it.uid == Process.myUid() && it.pid != Process.myPid() }.forEach { Process.killProcess(it.pid) }

    /** What isn't a file in Atlas's folders. None of it can keep Atlas shut: without its keys nothing opens, and a stray alarm finds nothing. */
    private fun android(ctx: Context, step: EraseRules.Step) {
        fun tryTo(f: () -> Unit) { try { f() } catch (e: Exception) { Log.w(TAG, "$step: ${e.javaClass.simpleName}") } }
        when (step) {
            // every key in Atlas's part of the Keystore is Atlas's
            EraseRules.Step.KEYS -> tryTo { val ks = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }; ks.aliases().toList().forEach { a -> tryTo { ks.deleteEntry(a) } } }
            EraseRules.Step.OUTSIDE -> { ticked = true; tryTo { saved(ctx).forEach { (uri, _) -> ctx.contentResolver.delete(uri, null, null) } } }
            EraseRules.Step.SYSTEM -> {
                // the offline model stays, so its record does too (Brain.kt asks for it), without the name the file had when he picked it
                if (File(ctx.filesDir, "models/atlas-model.gguf").isFile) ctx.getSharedPreferences("model", Context.MODE_PRIVATE).edit().clear().putString("name", "Offline model").commit()
                val am = ctx.getSystemService(AlarmManager::class.java)
                if (Build.VERSION.SDK_INT >= 34) tryTo { am.cancelAll() }
                for ((code, i) in alarms(ctx)) tryTo { PendingIntent.getBroadcast(ctx, code, i, PendingIntent.FLAG_NO_CREATE or PendingIntent.FLAG_IMMUTABLE)?.let { am.cancel(it); it.cancel() } }
                tryTo { ctx.getSystemService(JobScheduler::class.java).cancelAll() }
                val nm = ctx.getSystemService(NotificationManager::class.java)
                tryTo { nm.cancelAll() }; tryTo { nm.notificationChannels.forEach { c -> tryTo { nm.deleteNotificationChannel(c.id) } } }
            }
            else -> {}
        }
    }
    /** The four alarms Atlas sets: the next reminder and a second look at one that could not be saved (Reminders.kt pending), the next routine (BotExtras.schedule) and the end of a kept recording (HearKept.later). EraseRulesTest knows when a fifth is added. */
    internal fun alarms(ctx: Context) = listOf(0 to Intent(ctx, AlarmReceiver::class.java).setAction(Reminders.ACTION_TICK), 0 to Intent(ctx, AlarmReceiver::class.java).setAction(Reminders.ACTION_LOOK), 77 to Intent(ctx, RoutineReceiver::class.java), HearKept.NOTE to Intent(ctx, HearKeptReceiver::class.java))

    /** The pictures and downloads Atlas put in the phone's own folders for him (Pictures/Atlas, Download/Atlas), with their sizes. Only what this Atlas made. */
    fun saved(ctx: Context): List<Pair<Uri, Long>> = listOf(MediaStore.Images.Media.EXTERNAL_CONTENT_URI to "Pictures/Atlas/", MediaStore.Downloads.EXTERNAL_CONTENT_URI to "Download/Atlas/").flatMap { (where, dir) ->
        val out = mutableListOf<Pair<Uri, Long>>()
        ctx.contentResolver.query(where, arrayOf(MediaStore.MediaColumns._ID, MediaStore.MediaColumns.SIZE), "${MediaStore.MediaColumns.RELATIVE_PATH} = ? AND ${MediaStore.MediaColumns.OWNER_PACKAGE_NAME} = ?", arrayOf(dir, ctx.packageName), null)
            ?.use { c -> while (c.moveToNext()) out.add(ContentUris.withAppendedId(where, c.getLong(0)) to c.getLong(1)) }
        out
    }

    /** The marker, then this Atlas ends and a new one starts. Never returns: throws [EraseRules.NotBegun] when nothing will be erased, [EraseRules.Certain] when the next start erases. */
    fun begin(ctx: Context, saved: Boolean) {
        val app = ctx.applicationContext
        EraseRules.commit({ check(EraseRules.own(app.dataDir, app.packageName)) { "not Atlas's folder" }; EraseRules.mark(app.dataDir, saved) }, { EraseRules.unmark(app.dataDir) }) {
            app.startActivity(Intent.makeRestartActivityTask(android.content.ComponentName(app, MainActivity::class.java)))   // first: it is the step that can fail
            stopHelpers(app); leave()
        }
    }

    /** What the first screen says: what is erased, and what is still there of what it had saved for him. */
    internal fun freshWords(ticked: Boolean, left: Int): String = "Atlas is new again. What it knew about you is erased from its own storage on this phone, and what it needs to work is still here." + when {
        left == 0 -> ""; ticked -> " $left of the pictures and downloads it had saved couldn't be deleted: look in Pictures/Atlas and Download/Atlas."; else -> " The pictures and downloads it had saved are still in Pictures/Atlas and Download/Atlas." }
    /** Right after an erase, once: the first screen says so. */
    fun afterErase(app: Application) {
        if (!fresh) return
        app.registerActivityLifecycleCallbacks(object : Application.ActivityLifecycleCallbacks {
            override fun onActivityResumed(a: android.app.Activity) {
                app.unregisterActivityLifecycleCallbacks(this)
                android.widget.Toast.makeText(a, freshWords(ticked, savedLeft), android.widget.Toast.LENGTH_LONG).show()
            }
            override fun onActivityCreated(a: android.app.Activity, b: android.os.Bundle?) {}
            override fun onActivityStarted(a: android.app.Activity) {}
            override fun onActivityPaused(a: android.app.Activity) {}
            override fun onActivityStopped(a: android.app.Activity) {}
            override fun onActivitySaveInstanceState(a: android.app.Activity, b: android.os.Bundle) {}
            override fun onActivityDestroyed(a: android.app.Activity) {}
        })
    }

    // ------------------------------------------------------------------ what is there, what is in the way, the copy

    class Found(val messages: Int, val reminders: Int, val memories: Int, val log: Int, val bots: Int, val jobs: Int, val botFiles: Pair<Int, Long>, val keys: Int, val signIns: Int, val email: Boolean,
                val connections: Int, val trading: Int, val coins: Boolean, val voices: Long, val link: EraseRules.Link, val saved: Pair<Int, Long>, /** Which they were, so that a copy put among them is noticed. */ val savedAt: Set<Uri>)

    private fun size(f: File): Pair<Int, Long> { var n = 0; var b = 0L; f.walkTopDown().onEnter { !java.nio.file.Files.isSymbolicLink(it.toPath()) }.forEach { if (it.isFile) { n++; b += it.length() } }; return n to b }
    private fun text(ctx: Context, name: String): String? { val f = AtomicFile(File(ctx.filesDir, name)); return if (f.baseFile.exists() || File(f.baseFile.path + ".bak").exists()) String(f.readFully(), Charsets.UTF_8) else null }
    private fun count(o: JSONObject?, k: String) = o?.optJSONArray(k)?.length() ?: 0
    private fun chats(ctx: Context) = File(ctx.filesDir, "chats").listFiles().orEmpty().filter { it.name.endsWith(".json") && it.name != "index.json" }.associate { "chats/" + it.name.removeSuffix(".json") to String(AtomicFile(it).readFully(), Charsets.UTF_8) }

    /** The page's numbers, from what is really there. */
    suspend fun look(ctx: Context): Found = withContext(Dispatchers.IO) {
        fun obj(n: String) = try { text(ctx, n)?.let { JSONObject(it) } } catch (_: Exception) { null }
        fun arr(t: String?) = try { t?.let { JSONArray(it).length() } ?: 0 } catch (_: Exception) { 0 }
        val mine = try { saved(ctx) } catch (_: Exception) { emptyList() }; val state = obj("atlas-state.json"); val conn = obj("connections.json")
        Found(arr(text(ctx, "chat.json")) + chats(ctx).values.sumOf { arr(it) }, count(state, "tasks"), count(state, "memories"), count(state, "log"), count(obj("botx.json"), "specialists"), arr(text(ctx, "bots.json")), size(File(ctx.filesDir, "bot")),
            secretsIn(ctx, Secrets.FILE).filter { Secrets.isPoolName(it.first) }.sumOf { (_, v) -> if (v.trimStart().startsWith("[")) arr(v) else 1 }, try { Vault.all(ctx).size } catch (_: Exception) { 0 }, obj("email.json")?.optString("email").isNullOrEmpty().not(),
            count(conn, "servers") + count(conn, "apis"), count(obj("trading.json"), "accounts"), obj("trading.json")?.optJSONArray("accounts")?.let { a -> (0 until a.length()).any { a.optJSONObject(it)?.optString("broker") == "bybit" } } == true, size(File(ctx.filesDir, "models")).second + size(File(ctx.noBackupFilesDir, "voices")).second + ctx.filesDir.listFiles().orEmpty().filter { it.name.startsWith("vosk-") }.sumOf { size(it).second },
            link(ctx), mine.size to mine.sumOf { it.second }, mine.map { it.first }.toSet())
    }

    /** What this phone knows about the link, by its own clock (the devices say when in the cloud's time). */
    private fun link(ctx: Context): EraseRules.Link {
        val s = Sync.status(ctx); val now = System.currentTimeMillis(); val lastAt = minOf(s.lastAt, now)
        val after = listOf("atlas-state.json", "chat.json", "bots.json", "botx.json", "threads.json").any { File(ctx.filesDir, it).lastModified() > lastAt + 5_000 }
        return EraseRules.Link(s.linked, Secrets.codeUnreadable(ctx), s.others.map { it.platform to (it.seenMs - Sync.cloudSkew).coerceIn(0, now) }, lastAt, s.pending, after, Store.getString(ctx, "link_began")?.toLongOrNull() ?: 0L, s.tooBig)
    }

    /** What has to wait, in plain words. What can't be checked is in the way. */
    suspend fun waits(ctx: Context): List<String> {
        val out = mutableListOf<String>()
        // the bots of this moment, and what was last written down about them
        val live = withContext(Dispatchers.Main) { Bots.init(ctx); Bots.jobs.map { it.state } }
        val file = withContext(Dispatchers.IO) { try { text(ctx, "bots.json")?.let { t -> JSONArray(t).let { a -> List(a.length()) { i -> a.getJSONObject(i).getString("state") } } } ?: emptyList() } catch (_: Exception) { null } }
        if (file == null) out.add("Atlas can't check whether a bot is working.")
        EraseRules.botsWait(live)?.let { out.add(it) }
        if (Conversation.busy) out.add("Atlas is answering you. Wait until it is done, or press Stop.")
        out.addAll(withContext(Dispatchers.IO) {
            val accounts = try { text(ctx, "trading.json")?.let { JSONObject(it) }.let { d -> if (d == null || !d.has("accounts")) emptyList() else d.getJSONArray("accounts").let { a -> List(a.length()) { a.getJSONObject(it) } } } } catch (_: Exception) { null }
            accounts?.mapNotNull { a -> EraseRules.tradeWait(a.optString("name"), Trading.run(ctx, "trade_account", JSONObject().put("account", a.optString("id"))).out.orEmpty(), a.optString("broker") == "bybit") }?.distinct() ?: listOf(EraseRules.CANT_TRADE)
        })
        if (Remote.controlled()) out.add("Your laptop is controlling this phone. Only you, with the phone in your hand, can erase Atlas here.")
        if (OwnScreen.shut()) out.add("Atlas is using the screen. Wait until it is done.")
        return out
    }

    /** The saved keys and codes, by name, of one of Atlas's settings files. */
    private fun secretsIn(ctx: Context, file: String): List<Pair<String, String>> = ctx.getSharedPreferences(file, Context.MODE_PRIVATE).all.keys.map { it.removeSuffix(SecretStore.NEXT) }.distinct().filter { Secrets.isSecret(it) }.mapNotNull { n -> Secrets.get(ctx, n)?.takeIf { it.isNotEmpty() }?.let { n to it } }

    /** Every key, password and code Atlas can open here, to keep them out of the copy even where he wrote one in a chat; and what couldn't be opened, in plain words, so that he is told (R23-R6). */
    fun privateTexts(ctx: Context): Pair<List<String>, List<String>> {
        val out = mutableListOf<String>(); val shut = linkedSetOf<String>()
        fun walk(v: Any?, all: Boolean) { when (v) {
            is JSONObject -> v.keys().forEach { k -> val x = v.get(k); if (x is String) { if (all || Regex("^(key|password|secret|token|pass)$", RegexOption.IGNORE_CASE).matches(k)) out.add(x) } else walk(x, all) }
            is JSONArray -> for (i in 0 until v.length()) { val x = v.get(i); if (x is String) out.add(x) else walk(x, all) }
        } }
        fun json(t: String): Any? = try { if (t.trimStart().startsWith("[")) JSONArray(t) else JSONObject(t) } catch (_: Exception) { null }
        for ((_, v) in secretsIn(ctx, Secrets.FILE) + secretsIn(ctx, Secrets.PLAIN_FILE)) { val o = json(v); if (o == null) out.add(v) else walk(o, false) }
        if (ctx.getSharedPreferences(Secrets.FILE, Context.MODE_PRIVATE).all.keys.any { Secrets.unreadable(ctx, it) }) shut.add("AI keys or link code")
        fun book(name: String, family: StoreKeys.Family, merge: SealedFile.Merge, all: Boolean, what: String) { try { SealedFile(FilesDisk(ctx.filesDir), name, AndroidKeys.box(family), merge, {}).read().let { v -> if (v.problem != null) shut.add(what); v.plain?.let { walk(json(String(it, Charsets.UTF_8)), all) } } } catch (_: Exception) { shut.add(what) } }
        book("vault.enc", StoreKeys.VAULT, StoreMerge::byId, false, "saved sign-ins")
        for ((n, f, w) in listOf(Triple("trading-keys.enc", StoreKeys.TRADING, "trading keys"), Triple("connections.enc", StoreKeys.CONNECTIONS, "connection tokens"))) book(n, f, { m, p -> StoreMerge.byName(m, p) { true } }, true, w)
        try { text(ctx, "email.json")?.let { JSONObject(it).optString("pass") }?.takeIf { it.isNotEmpty() && it != "null" }?.let { out.add(SealedText(AndroidKeys.box(StoreKeys.EMAIL)).open(it)) } } catch (_: Exception) { shut.add("email password") }
        return out to shut.toList()
    }

    /** The copy would be among the files he can tick to delete with Atlas. */
    class BadPlace : Exception()
    /**
     * Writes the copy where he picked, reads it back and checks it. Returns its fingerprint, and what couldn't be opened to take it out;
     * throws when it can't be relied on. [before]: the pictures and downloads Atlas had saved when the page was drawn. A copy that
     * is one of them now, or is in one of their two folders, would go with them, so that place is refused (R23-R7).
     */
    suspend fun saveCopy(ctx: Context, to: Uri, before: Set<Uri>): Pair<String, List<String>> = withContext(Dispatchers.IO) {
        if (EraseRules.savedPlace(Uri.decode(to.toString())) || saved(ctx).any { it.first !in before }) { try { android.provider.DocumentsContract.deleteDocument(ctx.contentResolver, to) } catch (_: Exception) {}; throw BadPlace() }
        val parts = LinkedHashMap<String, String>()
        for (n in listOf("atlas-state", "chat", "threads", "bots", "botx", "triggers-state")) text(ctx, "$n.json")?.let { parts[n] = it }
        parts.putAll(chats(ctx))
        val (hidden, shut) = privateTexts(ctx); val settings = ctx.getSharedPreferences(Secrets.PLAIN_FILE, Context.MODE_PRIVATE).all.filterKeys { !Secrets.isSecret(it) }
        val bytes = EraseRules.copyText(parts, settings, hidden, ctx.packageManager.getPackageInfo(ctx.packageName, 0).versionName ?: "", java.time.Instant.now().toString()).toByteArray(Charsets.UTF_8); val sha = EraseRules.sha(bytes)
        ctx.contentResolver.openOutputStream(to, "wt")!!.use { it.write(bytes) }
        check(EraseRules.copyGood(readCopy(ctx, to), sha, hidden)) { "not the same" }
        sha to shut
    }
    private fun readCopy(ctx: Context, from: Uri): ByteArray = ctx.contentResolver.openInputStream(from)!!.use { it.readBytes() }
    /** Is the copy saved earlier still there, unchanged? */
    suspend fun copyThere(ctx: Context, at: Uri, sha: String): Boolean = withContext(Dispatchers.IO) { try { EraseRules.copyGood(readCopy(ctx, at), sha, emptyList()) } catch (_: Exception) { false } }
}
