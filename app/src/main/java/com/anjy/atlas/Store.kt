package com.anjy.atlas

import android.content.Context
import android.util.Log
import com.anjy.atlas.core.AtlasState
import com.anjy.atlas.core.LogEntry
import com.anjy.atlas.core.Memory
import com.anjy.atlas.core.Settings
import com.anjy.atlas.core.Task
import org.json.JSONArray
import org.json.JSONObject

/**
 * On-device storage. One JSON document written atomically, so a crash mid-write never corrupts data.
 *
 * Since rewrite phase 2 the document lives in the Rust core's store when it's on ([RustStore]: SQLite, one row per
 * record, full-text search), which keeps `atlas-state.json` current behind it; this object's own file path stays as the
 * fallback, used for a whole process when the core can't load the state (counted, and shown in Health).
 *
 * What couldn't be read is never written over (R13's rule, SettingsFile.kt): no file means nothing saved yet; a file that
 * is there but can't be read closes the store: it looks empty, every change is refused ([Unread]), the user is told
 * ([notice]), and it's read again at each use until it works. A damaged file is first kept aside, byte for byte.
 * What a new or closed store needs all the same (this phone's id, the last settings) is noted beside it ([Notes]).
 */
object Store {
    private const val TAG = "AtlasStore"
    private const val SCHEMA = 1
    private const val NAME = "atlas-state.json"
    private val lock = Any()
    @Volatile private var cached: AtlasState? = null

    /**
     * Everything Atlas holds in memory is on the disk when this returns: in the store, and in atlas-state.json, which the
     * old code would start from. Sync calls it before each time it notes which records this phone has: a record that is in
     * that note but not on the disk after a power cut would be taken for deleted by the user, and deleted on the PC too
     * (R19-R1). Throws when it can't be done (a full disk, or [Unread]): then nothing may be noted.
     */
    fun settle(ctx: Context) {
        synchronized(lock) {
            val s = open(ctx)
            if (!RustStore.mirror(ctx)) {
                save(ctx, s)   // the store took in a file someone else wrote: what's in memory is what Atlas shows and syncs
                check(RustStore.mirror(ctx)) { "atlas-state.json couldn't be brought up to date" }
            }
        }
    }

    /** The mark these records carry ([SyncPlan.sameRecords]); 0: none yet. Throws [Unread]. */
    internal fun mark(ctx: Context): Long = synchronized(lock) { open(ctx).mark }
    /** Something was saved, or read anew, since the records got their mark: the next place needs a higher one. */
    private var unmarked = true
    /**
     * [settle] before sync's place is saved over one with the mark [place]: the records get a higher mark first, on the disk with
     * them, when they changed. The mark for the new place; null when these records are older than the place, which then may not stay.
     */
    internal fun settle(ctx: Context, place: Long): Long? = synchronized(lock) {
        val s = open(ctx)
        if (s.mark < place) return null
        if (unmarked || s.mark <= 0) { s.mark = SyncPlan.nextMark(place, s.mark, System.currentTimeMillis()); save(ctx, s) }
        settle(ctx)
        unmarked = false
        s.mark
    }

    /** atlas-state.json can't be read now: nothing may be written. */
    @Volatile private var closed = false
    /** Why it's closed, for the user. */
    @Volatile private var closedWhy = UNREAD
    /** A stand-in for this phone's id while it can't be read, the same all through this run. */
    private val noId = java.util.UUID.randomUUID().toString()

    /** What's saved couldn't be read, so nothing is changed. The message is for the user. */
    class Unread(why: String = UNREAD) : IllegalStateException(why)
    private const val UNREAD = "Atlas couldn't read your reminders, memories and settings just now. They're kept as they are and tried again; until then changes to them aren't saved."
    private const val NO_COPY = "Your reminders, memories and settings file is damaged, and Atlas couldn't keep a copy of it, so it's left as it is. Your phone's storage may be full: free some space and Atlas goes on by itself. Until then changes aren't saved."

    /** What Atlas does once a store that was closed can be read again: rings what's due, and brings the orb and Hey Atlas in line. */
    @Volatile internal var whenBack: (Context) -> Unit = { c ->
        val app = c.applicationContext
        if (app is AtlasApp) Thread {   // (a unit test's context isn't)
            Reminders.tickAndSchedule(app)
            try { AvatarService.refresh(app) } catch (e: Exception) { Log.w(TAG, "refresh", e) }
        }.start()
    }

    /** Why reminders, memories and settings aren't known right now; null when they are. Looks again first. */
    fun notice(ctx: Context): String? {
        if (closed) synchronized(lock) { load(ctx) }
        return if (closed) closedWhy else null
    }
    /**
     * That the file was damaged and a new one started: until he has read it ([dismissDamage]) or the records came back (a
     * restore, or a sync that took some in). However old the copy's name says it is: a phone that starts after a power cut may
     * have a clock that is months behind, and once it's right again the copy would look old, and nobody would have told him.
     * What's here now is known; something older may be missing.
     */
    fun damage(ctx: Context): String? = listOfNotNull(
        newsOfFile(ctx)?.let { "Your reminders, memories and settings file was damaged. It's kept aside ($it), and Atlas " +
            (if (it.startsWith(UNREADABLE)) "went on with what its database had, so what you added or changed last may be missing" else "started a new one") +
            ". If your PC is linked, syncing brings them back; a backup does too (Me → Restore)." },
        newsOfStore(ctx).takeIf { it.isNotEmpty() }?.let { "Atlas went on with a newer file of your reminders and memories that didn't have everything. What was in its database before is kept (${it.joinToString(", ")}): Me → Put Back What Was Kept." }
    ).joinToString(" ").ifEmpty { null }
    /** He read it: everything the message names. */
    fun dismissDamage(ctx: Context) { fileIsBack(ctx); storeCopy(ctx)?.let { c -> Notes.edit(ctx) { it.put("toldStore", c) } } }
    /** What the damaged file held came back (a restore, a sync). Says nothing about what a database copy holds: that stays named (KEPT-R2). */
    private fun fileIsBack(ctx: Context) { fileCopy(ctx)?.let { c -> if (timeOf(c) > timeOf(Notes.told(ctx))) Notes.edit(ctx) { it.put("told", c) } } }
    private fun newsOfFile(ctx: Context): String? = fileCopy(ctx)?.takeIf { timeOf(it) > timeOf(Notes.told(ctx)) }
    /** The database copies he hasn't been told about. What a restore kept isn't among them: that was said on the sheet. */
    private fun newsOfStore(ctx: Context): List<String> {
        val copies = storeCopies(ctx); if (copies.isEmpty()) return copies
        val n = Notes.read(ctx); val told = timeOf(n.optString("toldStore")); val own = RustCore.strings(n.optJSONArray("own"))
        return copies.filter { timeOf(it) > told && it !in own }
    }
    private fun timeOf(copy: String) = copy.removeSuffix(".json").substringAfterLast('.').substringAfterLast('-').toLongOrNull() ?: 0
    /**
     * The time for a new copy's name: the clock's, but always later than every copy's that is there, also when the clock was
     * set back. So the newest copy is the newest by name, and never one he knows about. Rust decides (kept.rs; the store asks
     * there too); the line here stands in while Rust can't answer, or losing it would stop Atlas from keeping anything.
     */
    private fun keptTime(ctx: Context): Long {
        val disk = FilesDisk(ctx.filesDir); val now = System.currentTimeMillis()
        val names = (disk.list("") + disk.list(SealedFile.PARKED_DIR) + Notes.read(ctx).let { listOf(it.optString("told"), it.optString("toldStore")) }).filter { it.startsWith("atlas-state.") && timeOf(it) > 0 }
        return RustCore.rule("kept.time", RustCore.args("names" to RustCore.jsonList(names), "now" to now), { (RustCore.value(it) as Number).toLong() }) { maxOf(now, (names.maxOfOrNull(::timeOf) ?: 0) + 1) }
    }
    /** Copies of a damaged file, kept by the code here. */
    private fun damagedCopies(ctx: Context) = FilesDisk(ctx.filesDir).list(SealedFile.PARKED_DIR).filter { it.startsWith("$NAME.") && timeOf(it) > 0 }
    /** The newest copy of a damaged file that had something in it nothing else has: also after a restart, since it may have happened while Atlas was closed. */
    private fun fileCopy(ctx: Context): String? = (damagedCopies(ctx) + Notes.read(ctx).optString("lost")).filter { timeOf(it) > 0 }.maxByOrNull(::timeOf)
    /** A damaged file the core kept, when the database could go on without it. */
    private const val UNREADABLE = "atlas-state.unreadable-"
    /**
     * The database is in use again. If the code here had gone on with the file meanwhile ([Notes]: "ahead") and the core didn't take that
     * file in, because it was damaged, what was added there is missing now: he is told. (A damaged file that was the core's own mirror
     * lacks nothing, and is no news.)
     */
    private fun backOnDatabase(ctx: Context) {
        if (!Notes.read(ctx).optBoolean("ahead")) return
        val lost = if (RustStore.attached in setOf("reimported", "imported", "fresh")) null else FilesDisk(ctx.filesDir).list("").filter { it.startsWith(UNREADABLE) && timeOf(it) > 0 }.maxByOrNull(::timeOf)
        Notes.edit(ctx) { it.remove("ahead"); if (lost != null) it.put("lost", lost) }
    }

    /** What the database held when a newer file replaced it (the core writes these), or what was here before a restore. */
    private const val STORE_COPY = "atlas-state.store-"
    private val storeCopyName = Regex("atlas-state\\.store-\\d+\\.json")
    private fun storeCopies(ctx: Context) = FilesDisk(ctx.filesDir).list("").filter { storeCopyName.matches(it) }.sortedByDescending(::timeOf)
    private fun storeCopy(ctx: Context): String? = storeCopies(ctx).firstOrNull()

    /** Whether there's a copy that [putBack] can add from. */
    fun canPutBack(ctx: Context): Boolean = storeCopy(ctx) != null

    /** What the newest copy has that isn't here, or is older here. */
    private fun missing(ctx: Context): List<Triple<String, String, JSONObject?>> {
        val name = storeCopy(ctx) ?: return emptyList()
        val o = toJson(open(ctx)); val old = toJson(fromJson(JSONObject(String(FilesDisk(ctx.filesDir).read(name) ?: return emptyList(), Charsets.UTF_8))))
        fun rows(d: JSONObject, k: String) = d.getJSONArray(k).let { a -> (0 until a.length()).map { a.getJSONObject(it) } }
        return listOf("tasks" to "task", "memories" to "memory", "log" to "log").flatMap { (k, kind) ->
            val here = rows(o, k).associateBy { it.optString("id") }
            rows(old, k).filter { r -> here[r.optString("id")]?.let { it.optLong("updatedAt") < r.optLong("updatedAt") } ?: true }.map { Triple(kind, it.optString("id"), it) }
        }
    }

    /** The question before [putBack]. */
    fun askPutBack(ctx: Context): RestoreAsk = synchronized(lock) {
        val m = missing(ctx); fun n(kind: String, one: String, many: String) = m.count { it.first == kind }.let { "$it ${if (it == 1) one else many}" }
        RestoreAsk("Put Back What Was Kept?", "The copy has ${n("task", "reminder", "reminders")} and ${n("memory", "memory", "memories")} that aren't here now, or are newer than here. They're added, and nothing here is removed.\n\n" +
            "If you deleted some of them on purpose since then, those come back too.", "Put Back", false)
    }

    /** Adds what the newest copy has and this phone doesn't, and puts the copy away in unopened/. How many things came back. */
    fun putBack(ctx: Context): Int = synchronized(lock) {
        val name = storeCopy(ctx) ?: return 0; val m = missing(ctx)
        if (m.isNotEmpty()) { merge(ctx, m); try { Sync.syncSoon(ctx) } catch (_: Exception) {} }
        val dir = java.io.File(ctx.filesDir, SealedFile.PARKED_DIR).apply { mkdirs() }
        if (!java.io.File(ctx.filesDir, name).renameTo(java.io.File(dir, name))) { Log.w(TAG, "$name stays where it is"); Notes.own(ctx, name) }
        // what was put back is in Atlas again: only the newest of those copies stay (KEPT-R4)
        (dir.list() ?: emptyArray()).filter { storeCopyName.matches(it) }.sortedByDescending(::timeOf).drop(PUT_BACK_KEPT).forEach { java.io.File(dir, it).delete() }
        m.size
    }

    /** What a restore is about to replace, kept first (R27-R11). Without room for the copy there's no restore. */
    private fun keepBeforeRestore(ctx: Context, s: AtlasState) {
        if (s.tasks.isEmpty() && s.memories.isEmpty() && s.log.isEmpty()) return
        val disk = FilesDisk(ctx.filesDir); val now = toJson(s).toString()
        fun records(text: String) = Sync.canonical(JSONObject(text).apply { remove("deviceId"); remove("mark") })
        val same = try { storeCopy(ctx)?.let { disk.read(it) }?.let { records(String(it, Charsets.UTF_8)) == records(now) } } catch (_: Exception) { null }
        if (same == true) return   // the newest copy holds just this (KEPT-R4)
        var t = keptTime(ctx); while (java.io.File(ctx.filesDir, "atlas-state.store-$t.json").exists()) t++
        disk.write("atlas-state.store-$t.json", now.toByteArray(Charsets.UTF_8))
        Notes.own(ctx, "atlas-state.store-$t.json")   // he's told on the sheet
    }
    private const val PUT_BACK_KEPT = 5

    /**
     * state-notes.json: this phone's id, the last settings, and the damage he was told about. Only a help for when
     * atlas-state.json itself can't be used, so failing to read or write it is never an error.
     */
    private object Notes {
        private const val FILE = "state-notes.json"
        @Volatile private var last = ""   // what was noted last, and where: most saves change neither
        fun read(ctx: Context): JSONObject = try { FilesDisk(ctx.filesDir).read(FILE)?.let { JSONObject(String(it, Charsets.UTF_8)) } } catch (_: Exception) { null } ?: JSONObject()
        private fun write(ctx: Context, o: JSONObject) { FilesDisk(ctx.filesDir).write(FILE, o.toString().toByteArray(Charsets.UTF_8)) }
        fun edit(ctx: Context, change: (JSONObject) -> Unit) { try { write(ctx, read(ctx).also(change)) } catch (e: Exception) { Log.w(TAG, "$FILE: ${e.javaClass.simpleName}") } }
        /** The newest damaged file he was told about. */
        fun told(ctx: Context): String {
            val n = read(ctx); if (n.optInt("v") >= 2) return n.optString("told")
            // 0.12.7 and before let the message go after a week without a note: what is that old was over then, and isn't said again (KEPT-R3)
            val now = System.currentTimeMillis(); val told = n.optString("told")
            val over = if (now < MADE) told else damagedCopies(ctx).filter { timeOf(it) < now - 7 * 86_400_000L }.plus(told).maxByOrNull { timeOf(it) }!!
            edit(ctx) { it.put("v", 2).put("told", over) }
            return over
        }
        /** A database copy that is no news: he was told when it was made. */
        fun own(ctx: Context, copy: String) { val there = storeCopies(ctx); edit(ctx) { n -> n.put("own", RustCore.jsonList((RustCore.strings(n.optJSONArray("own")).filter { it in there } + copy).distinct())) } }
        /** When this was written (2 January 2027): a clock that says earlier is wrong. */
        private const val MADE = 1_798_848_000_000L
        /** The folder where no damage waits for its first good save, so most saves needn't look. */
        @Volatile private var good = ""
        /** The file is damaged, and its copy is [copy]. Until something is saved again it's the same damage, however often it's found (KEPT-R5). */
        fun damaged(ctx: Context, copy: String) { good = ""; edit(ctx) { it.put("damaged", copy) } }
        fun sameDamage(ctx: Context) = read(ctx).has("damaged")
        /** The code here is about to write the file itself: from now on it's ahead of the database. */
        fun ahead(ctx: Context) { if (!read(ctx).optBoolean("ahead")) edit(ctx) { it.put("ahead", true) } }
        fun keep(ctx: Context, s: AtlasState) {
            val dir = ctx.filesDir.path
            if (good != dir) { if (read(ctx).has("damaged")) edit(ctx) { it.remove("damaged") }; good = dir }
            val st = settingsJson(s.settings); val now = "${ctx.filesDir.path} ${s.deviceId} $st"
            if (now == last) return
            try { write(ctx, read(ctx).put("device", s.deviceId).put("settings", st)); last = now } catch (e: Exception) { Log.w(TAG, "$FILE: ${e.javaClass.simpleName}") }
        }
    }

    /** Why [e] stopped a change, in words for the user. */
    fun words(e: Exception): String = if (e is java.io.IOException) "Atlas couldn't save that. Your phone's storage may be full." else e.message ?: "Atlas couldn't save that."

    private fun file(ctx: Context) = SettingsFile(FilesDisk(ctx.filesDir), NAME, ::ours) { keptTime(ctx) }

    /** Atlas always writes all four parts, so one that's missing or of another kind is damage. (A backup may be older, or the web build's.) */
    private fun ours(o: JSONObject) {
        require(o.opt("settings") is JSONObject) { "settings" }
        for (k in listOf("tasks", "log", "memories")) require(o.opt(k) is JSONArray) { k }
        fromJson(o)
    }

    /** Run [block] with exclusive access to the state, then save it. Throws [Unread] while what's saved can't be read. */
    fun <T> edit(ctx: Context, block: (AtlasState) -> T): T = synchronized(lock) {
        val s = open(ctx)
        val r = block(s)
        save(ctx, s)
        try { Sync.syncSoon(ctx) } catch (_: Exception) {}   // the other device hears about it shortly
        r
    }

    fun <T> read(ctx: Context, block: (AtlasState) -> T): T = synchronized(lock) { block(load(ctx)) }

    /** The state, to change or send: never the empty stand-in. */
    private fun open(ctx: Context): AtlasState = load(ctx).also { if (closed) throw Unread(closedWhy) }

    private fun load(ctx: Context): AtlasState {
        cached?.let { return it }
        RustStore.loadState(ctx)?.let { o ->
            try { return fromJson(o).also { cached = it; unmarked = true; val back = closed; closed = false; backOnDatabase(ctx); Notes.keep(ctx, it); if (back) whenBack(ctx) } } catch (e: Exception) { RustStore.useKotlinThisProcess("the store's state didn't read") }
        }
        val f = file(ctx); val r = f.read()
        var why = if (r.problem == SettingsFile.Problem.UNREAD) UNREAD else null
        var id: String? = null
        // no old file, but a database that didn't open: what he saved is in there, so this isn't "nothing saved yet" (R19-S1)
        val lone = r.problem == null && r.value == null && RustStore.databaseThere(ctx)
        if (lone) why = UNREAD
        if (r.problem == SettingsFile.Problem.DAMAGED) try { Notes.damaged(ctx, f.keepAside(Notes.sameDamage(ctx))); if (!maybeLinked(ctx)) id = knownId(ctx); Sync.forgetProgress(ctx) } catch (e: Exception) { why = NO_COPY }   // no copy, no write
        if (r.problem != null && !(why != null && closed)) Log.w(TAG, "$NAME: ${r.problem} (${r.why}); kept as it is")
        if (lone && !closed) Log.w(TAG, "$NAME is missing and the database didn't open; both kept as they are")
        val back = closed && why == null
        closed = why != null
        if (why != null) { closedWhy = why; RustStore.tryAgain(); return standIn(ctx) }   // not kept: the next use asks the store and the file again
        // After damage a linked phone starts as a new device, on purpose (R27-R7): with the old id, a sync that takes this phone's
        // own records for ones it has would read what was lost as deleted, and delete it on the PC too. One that isn't linked has
        // nobody to tell, and keeps its id: its routines run only on the device that made them (R27-R10).
        val s = r.value?.let { fromJson(it) } ?: AtlasState(id ?: java.util.UUID.randomUUID().toString()).apply { if (r.problem != null) lastSettings(ctx)?.let { settings = it } }
        cached = s; unmarked = true
        if (r.value != null) Notes.keep(ctx, s)
        if (back) whenBack(ctx)
        return s
    }

    /** What's shown while the file can't be read: nothing, with the last settings known. Without any, nothing appears or listens by itself. */
    private fun standIn(ctx: Context) = AtlasState(knownId(ctx) ?: noId).apply { settings = lastSettings(ctx) ?: Settings(avatarOn = false) }
    private fun lastSettings(ctx: Context): Settings? = try { Notes.read(ctx).optJSONObject("settings")?.let { settingsOf(it) } } catch (_: Exception) { null }

    /** This phone's id as last noted here or by sync, so the other device doesn't see a new phone while the file can't be read. */
    private fun knownId(ctx: Context): String? = Notes.read(ctx).optString("device").ifEmpty { null } ?: try {
        FilesDisk(ctx.filesDir).read("sync-state.json")?.let { JSONObject(String(it, Charsets.UTF_8)).optString("device") }?.ifEmpty { null }
    } catch (_: Exception) { null }

    private fun save(ctx: Context, s: AtlasState) {
        unmarked = true
        val json = toJson(s)
        if (RustStore.saveState(ctx, json)) { Notes.keep(ctx, s); return }   // only the changed records are written; the file follows
        // a change that couldn't be saved doesn't stay in memory either: the next use reads what is really there
        if (RustStore.databaseThere(ctx)) Notes.ahead(ctx)
        try { file(ctx).write(json) } catch (e: Exception) { cached = null; RustStore.tryAgain(); throw e }
        Notes.keep(ctx, s)
    }

    // ---- small settings, the way Stoa's UI code reads and writes them ----
    // Secrets (AI keys, the sync code: Secrets.isSecret) never go into this file: those names are read and written
    // through Secrets, encrypted with the Android Keystore, whoever asks.
    private fun prefs(ctx: Context) = ctx.getSharedPreferences(Secrets.PLAIN_FILE, Context.MODE_PRIVATE)
    fun getString(ctx: Context, key: String): String? = if (Secrets.isSecret(key)) Secrets.get(ctx, key) else prefs(ctx).getString(key, null)
    fun putString(ctx: Context, key: String, value: String) {
        if (Secrets.isSecret(key)) Secrets.put(ctx, key, value) else prefs(ctx).edit().putString(key, value).apply()
    }
    /** The remembered voices (Voice.retagCaches): "atlas_voice_…" and "eleven_voice" settings, as they are. */
    fun voiceSettings(ctx: Context): Map<String, String> = prefs(ctx).all.mapNotNull { (k, v) ->
        if ((k.startsWith("atlas_voice_") || k == "eleven_voice") && v is String) k to v else null
    }.toMap()
    /** Several settings at once (null deletes one). Never for secrets: those go through Secrets. */
    fun editSettings(ctx: Context, edits: Map<String, String?>) {
        val e = prefs(ctx).edit()
        edits.forEach { (k, v) -> require(!Secrets.isSecret(k)) { "not for secrets" }; if (v == null) e.remove(k) else e.putString(k, v) }
        e.apply()
    }
    fun getFlag(ctx: Context, key: String, default: Boolean = false): Boolean = prefs(ctx).getBoolean(key, default)
    fun setFlag(ctx: Context, key: String, value: Boolean = true) { prefs(ctx).edit().putBoolean(key, value).apply() }

    /** Everything as JSON, for a backup and for sync. Throws [Unread] rather than give out an empty state: sync would read it as "all deleted". */
    fun exportJson(ctx: Context): String = synchronized(lock) { toJson(open(ctx)).toString(2) }

    /**
     * Takes in records from Atlas on another device (see [Sync]): each is (kind, id, record), or a null record to
     * delete it. Kinds: task, memory, log, profile.
     */
    fun merge(ctx: Context, changes: List<Triple<String, String, JSONObject?>>) = synchronized(lock) {
        val o = toJson(open(ctx))
        fun upsert(arrayName: String, id: String, rec: JSONObject?) {
            val a = o.optJSONArray(arrayName) ?: JSONArray().also { o.put(arrayName, it) }
            val out = JSONArray(); var found = false
            for (i in 0 until a.length()) {
                val j = a.getJSONObject(i)
                if (j.optString("id") == id) { found = true; if (rec != null) out.put(rec) } else out.put(j)
            }
            if (!found && rec != null) out.put(rec)
            o.put(arrayName, out)
        }
        changes.forEach { (kind, id, rec) ->
            when (kind) {
                "task" -> upsert("tasks", id, rec)
                "memory" -> upsert("memories", id, rec)
                "log" -> upsert("log", id, rec)
                // a device that has no name set doesn't wipe the one this device has
                // your name and how reminders behave (an older Atlas sends only the name; a blank name never wipes this one)
                "profile" -> if (rec != null) o.optJSONObject("settings")?.let { st -> SyncPlan.profileFields(rec).forEach { (f, v) -> st.put(f, v) } }
            }
        }
        // the log stays in time order
        o.optJSONArray("log")?.let { a ->
            val sorted = (0 until a.length()).map { a.getJSONObject(it) }.sortedBy { it.optLong("at") }
            o.put("log", JSONArray(sorted))
        }
        val s = fromJson(o)
        save(ctx, s)
        cached = s
        if (changes.any { (kind, _, rec) -> rec != null && kind != "profile" }) fileIsBack(ctx)   // they're coming back (what only this phone's database had isn't: that copy stays named)
    }

    /**
     * A restore: replaces what's saved. While that can't be read it's refused ([Unread]), unless the user has said to go on
     * all the same ([setAside]): the file and the database then go to unopened/ by their names only, which needs neither
     * reading nor space. The file goes first, then the backup is saved, then the database goes: stopped anywhere in between,
     * the next start finds the old data, or the restored file with the old database, which the store takes in keeping a copy.
     *
     * What the backup lacks wasn't deleted, it is only not in there. So a linked phone goes on as a new device whose sync
     * starts over: it takes back what is newer, instead of telling the PC to delete it (R27-R7). A phone that isn't linked
     * keeps the backup's id, or its routines would count as another device's and never run.
     */
    fun importJson(ctx: Context, text: String, setAside: Boolean = false): Int = synchronized(lock) {
        val s = fromJson(JSONObject(text).also { if (maybeLinked(ctx)) it.put("deviceId", java.util.UUID.randomUUID().toString()) })
        val now = load(ctx)
        val back = closed; val t = System.currentTimeMillis()
        if (closed && !setAside) throw Unread(closedWhy)
        // he agreed to something else: that what can't be read is moved aside (R27-R11)
        check(closed || !setAside) { "Your reminders and memories can be read again, so nothing was changed. If you still want this backup, tap Restore again." }
        if (!closed) keepBeforeRestore(ctx, now)
        val moved = if (closed) moveAside(ctx) else null
        try { save(ctx, s) } catch (e: Exception) { moved?.renameTo(java.io.File(ctx.filesDir, NAME)); throw e }
        cached = s; closed = false
        // if it can't be moved, it stays, and what it has is kept when the store next opens it
        if (back) try { RustStore.setAside(ctx, t) } catch (e: Exception) { Log.w(TAG, "the database stays where it is: ${e.message}") }
        // after the save: if Atlas stops in between, the new id makes sync start over by itself (Sync.freshStart)
        try { Sync.forgetProgress(ctx) } catch (e: Exception) { Log.w(TAG, "sync's place", e) }
        try { Sync.syncSoon(ctx) } catch (_: Exception) {}
        fileIsBack(ctx)
        if (back) whenBack(ctx)
        s.tasks.size
    }

    /** What he is asked before a restore. [setAside]: what's saved can't be used, so it is moved aside first ([importJson]). */
    class RestoreAsk(val title: String, val words: String, val button: String, val setAside: Boolean)

    private const val COPY = "A copy of what's here now is kept first: Me → Put Back What Was Kept."

    /** The question before restoring [text]; throws when it isn't a backup. A restore changes what he has, so it always asks first (R27-R9). */
    fun askRestore(ctx: Context, text: String): RestoreAsk = synchronized(lock) {
        val b = fromJson(JSONObject(text)); val s = load(ctx); val why = if (closed) closedWhy else null
        fun n(k: Int, one: String, many: String) = "$k ${if (k == 1) one else many}"
        val holds = "This backup holds ${n(b.tasks.size, "reminder", "reminders")} and ${n(b.memories.size, "memory", "memories")}, with its Log and settings."
        // what the Log here still says he deleted, that is in the backup and not here: at least that many
        val deleted = s.log.filter { it.type == "deleted" }.mapNotNull { it.taskId }.toSet(); val forgot = s.log.filter { it.type == "forgot" }
        val gone = b.tasks.count { t -> t.id in deleted && s.tasks.none { it.id == t.id } } +
            b.memories.count { m -> s.memories.none { it.id == m.id } && forgot.any { it.detail == m.text && it.at >= m.createdAt } }
        val aside = if (why != null) "$why\n\nIf it stays like this, you can restore this backup. What Atlas can't use is moved aside and kept.\n\n" else ""
        val words = if (maybeLinked(ctx)) "$holds It is put together with what your linked devices share, and the newest edit of each thing wins.\n\n" +
                "Anything newer than the backup comes back at the next sync, if it had reached your other devices." + (if (why == null) " $COPY" else "") + "\n\n" +
                "Anything you deleted since this backup stays deleted, on this phone and your PC. If the backup holds it, you may see it for a moment, and then it disappears again. Only a deletion that hasn't reached your other devices yet is undone." +
                (if (gone > 0) " That is at least ${n(gone, "thing", "things")} in this backup." else "")
            else "$holds It replaces everything of that kind on this phone.\n\n" +
                (if (why != null) "Anything newer than the backup is only in what is moved aside." else "Anything you added or changed since this backup will be gone from Atlas. $COPY") +
                "\n\nAnything you deleted since then comes back, if the backup holds it." + (if (gone > 0) " That is at least ${n(gone, "thing", "things")}." else "")
        if (why != null) RestoreAsk("Restore Anyway?", aside + words, "Move It Aside and Restore", true) else RestoreAsk("Restore This Backup?", words, "Restore", false)
    }

    /** Also when that can't be told just now. */
    private fun maybeLinked(ctx: Context) = try { Sync.linked(ctx) || Secrets.codeUnreadable(ctx) } catch (_: Exception) { true }

    /** Null: there is no file, only the database. */
    private fun moveAside(ctx: Context): java.io.File? {
        if (!java.io.File(ctx.filesDir, NAME).exists() && RustStore.databaseThere(ctx)) return null
        val dir = java.io.File(ctx.filesDir, SealedFile.PARKED_DIR).apply { mkdirs() }
        var t = keptTime(ctx); while (java.io.File(dir, "$NAME.$t").exists()) t++
        val to = java.io.File(dir, "$NAME.$t")
        check(java.io.File(ctx.filesDir, NAME).renameTo(to)) { "Atlas couldn't move the old file aside, so nothing was changed." }
        return to
    }

    // ---- JSON mapping ----
    private fun JSONObject.optLongOrNull(k: String): Long? = if (has(k) && !isNull(k)) getLong(k) else null
    private fun JSONObject.optStringOrNull(k: String): String? = if (has(k) && !isNull(k)) getString(k) else null

    private fun settingsJson(st: Settings) = JSONObject().apply {
        put("name", st.name); put("tone", st.tone); put("quietStart", st.quietStart); put("quietEnd", st.quietEnd)
        put("graceMin", st.graceMin); put("followUps", st.followUps); put("sound", st.sound)
        put("avatarOn", st.avatarOn); put("speakReplies", st.speakReplies); put("theme", st.theme)
        put("wakeWord", st.wakeWord)
    }
    private fun settingsOf(j: JSONObject) = Settings(
        name = j.optString("name", ""), tone = j.optString("tone", "firm"),
        quietStart = j.optString("quietStart", "22:30"), quietEnd = j.optString("quietEnd", "06:30"),
        graceMin = j.optInt("graceMin", 15), followUps = j.optInt("followUps", 1),
        sound = j.optBoolean("sound", true), avatarOn = j.optBoolean("avatarOn", true),
        speakReplies = j.optBoolean("speakReplies", false),
        theme = j.optString("theme", "dark"),
        wakeWord = j.optBoolean("wakeWord", false)
    )

    internal fun toJson(s: AtlasState): JSONObject {
        val o = JSONObject()
        o.put("schema", SCHEMA)
        o.put("deviceId", s.deviceId)
        if (s.mark > 0) o.put("mark", s.mark)
        o.put("settings", settingsJson(s.settings))
        o.put("tasks", JSONArray().apply {
            s.tasks.forEach { t ->
                put(JSONObject().apply {
                    put("id", t.id); put("title", t.title); put("notes", t.notes); put("priority", t.priority)
                    put("startAt", t.startAt ?: JSONObject.NULL); put("durationMin", t.durationMin)
                    put("recurrence", t.recurrence); put("status", t.status); put("createdAt", t.createdAt)
                    put("updatedAt", t.updatedAt); put("version", t.version); put("deviceId", t.deviceId)
                    put("completedAt", t.completedAt ?: JSONObject.NULL); put("blockedReason", t.blockedReason)
                    put("skipReason", t.skipReason); put("seriesId", t.seriesId ?: JSONObject.NULL); put("seriesAt", t.seriesAt ?: JSONObject.NULL)
                    put("remindedAt", t.remindedAt ?: JSONObject.NULL); put("nextCheckAt", t.nextCheckAt ?: JSONObject.NULL)
                    put("promptedAt", t.promptedAt ?: JSONObject.NULL); put("followUpsSent", t.followUpsSent)
                })
            }
        })
        o.put("log", JSONArray().apply {
            s.log.forEach { l ->
                put(JSONObject().apply {
                    put("id", l.id); put("at", l.at); put("type", l.type); put("taskId", l.taskId ?: JSONObject.NULL)
                    put("title", l.title); put("detail", l.detail)
                })
            }
        })
        o.put("memories", JSONArray().apply {
            s.memories.forEach { m -> put(JSONObject().apply { put("id", m.id); put("text", m.text); put("createdAt", m.createdAt) }) }
        })
        return o
    }

    internal fun fromJson(o: JSONObject): AtlasState {
        if (!o.has("tasks")) throw IllegalArgumentException("This is not an Atlas backup.")
        val s = AtlasState(o.optString("deviceId").ifEmpty { java.util.UUID.randomUUID().toString() })
        o.optJSONObject("settings")?.let { s.settings = settingsOf(it) }
        s.mark = o.optLong("mark")
        val ts = o.getJSONArray("tasks")
        for (i in 0 until ts.length()) {
            val j = ts.getJSONObject(i)
            val title = j.optString("title").trim()
            if (title.isEmpty() || !j.has("id")) continue
            // Accept both this app's format and the web build's backup format (nested "rem" object).
            val rem = j.optJSONObject("rem")
            s.tasks.add(Task(
                id = j.getString("id"), title = title, notes = j.optString("notes", ""),
                priority = j.optString("priority", "normal"), startAt = j.optLongOrNull("startAt"),
                durationMin = j.optInt("durationMin", 30), recurrence = j.optString("recurrence", "none"),
                status = j.optString("status", "planned"), createdAt = j.optLong("createdAt", 0),
                updatedAt = j.optLong("updatedAt", 0), version = j.optInt("version", 1), deviceId = j.optString("deviceId", ""),
                completedAt = j.optLongOrNull("completedAt"), blockedReason = j.optString("blockedReason", ""),
                skipReason = j.optString("skipReason", ""), seriesId = j.optStringOrNull("seriesId"), seriesAt = j.optLongOrNull("seriesAt"),
                remindedAt = j.optLongOrNull("remindedAt") ?: rem?.optLongOrNull("remindedAt"),
                nextCheckAt = j.optLongOrNull("nextCheckAt") ?: rem?.optLongOrNull("nextCheckAt"),
                promptedAt = j.optLongOrNull("promptedAt") ?: rem?.optLongOrNull("promptedAt"),
                followUpsSent = if (j.has("followUpsSent")) j.optInt("followUpsSent") else rem?.optInt("followUps", 0) ?: 0
            ))
        }
        o.optJSONArray("log")?.let { a ->
            for (i in 0 until a.length()) {
                val j = a.getJSONObject(i)
                s.log.add(LogEntry(j.optString("id"), j.optLong("at"), j.optString("type"), j.optStringOrNull("taskId"), j.optString("title"), j.optString("detail")))
            }
        }
        o.optJSONArray("memories")?.let { a ->
            for (i in 0 until a.length()) {
                val j = a.getJSONObject(i)
                val text = j.optString("text").trim()
                if (text.isNotEmpty()) s.memories.add(Memory(j.optString("id").ifEmpty { java.util.UUID.randomUUID().toString() }, text, j.optLong("createdAt")))
            }
        }
        return s
    }
}
