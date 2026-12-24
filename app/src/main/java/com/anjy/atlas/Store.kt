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
 */
object Store {
    private const val TAG = "AtlasStore"
    private const val SCHEMA = 1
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

    /** atlas-state.json can't be read now: nothing may be written. */
    @Volatile private var closed = false
    /** A stand-in for this phone's id while it can't be read, the same all through this run. */
    private val noId = java.util.UUID.randomUUID().toString()

    /** What's saved couldn't be read, so nothing is changed. The message is for the user. */
    class Unread : IllegalStateException(UNREAD)
    private const val UNREAD = "Atlas couldn't read your reminders, memories and settings just now. They're kept as they are and tried again; until then changes to them aren't saved."

    /** Why reminders, memories and settings look empty, for Home, Me and the AI; null when all is well. Looks again first. */
    fun notice(ctx: Context): String? {
        if (closed) synchronized(lock) { load(ctx) }
        return if (closed) UNREAD else damagedCopy(ctx)?.let { "Your reminders, memories and settings file was damaged. It's kept aside ($it), and Atlas started a new one. If your PC is linked, syncing brings them back; a backup does too (Me → Restore)." }
    }
    /** The copy of a damaged file, for a week after it was made: also after a restart, since it may have happened while Atlas was closed. */
    private fun damagedCopy(ctx: Context): String? {
        val week = System.currentTimeMillis() - 7 * 86_400_000L
        return FilesDisk(ctx.filesDir).list(SealedFile.PARKED_DIR).filter { it.startsWith("atlas-state.json.") }
            .maxByOrNull { it.substringAfterLast('.').toLongOrNull() ?: 0 }?.takeIf { (it.substringAfterLast('.').toLongOrNull() ?: 0) > week }
    }
    /** Why [e] stopped a change, in words for the user. */
    fun words(e: Exception): String = if (e is java.io.IOException) "Atlas couldn't save that. Your phone's storage may be full." else e.message ?: "Atlas couldn't save that."

    private fun file(ctx: Context) = SettingsFile(FilesDisk(ctx.filesDir), "atlas-state.json", { fromJson(it) })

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
    private fun open(ctx: Context): AtlasState = load(ctx).also { if (closed) throw Unread() }

    private fun load(ctx: Context): AtlasState {
        cached?.let { return it }
        RustStore.loadState(ctx)?.let { o ->
            try { return fromJson(o).also { cached = it; closed = false } } catch (e: Exception) { RustStore.useKotlinThisProcess("the store's state didn't read") }
        }
        val f = file(ctx); val r = f.read()
        var unread = r.problem == SettingsFile.Problem.UNREAD
        if (r.problem == SettingsFile.Problem.DAMAGED) try { f.keepAside(); Sync.forgetProgress(ctx) } catch (e: Exception) { unread = true }   // no copy, no write
        if (r.problem != null && !(unread && closed)) Log.w(TAG, "atlas-state.json: ${r.problem} (${r.why}); kept as it is")
        closed = unread
        if (unread) { RustStore.tryAgain(); return AtlasState(lastId(ctx)) }   // not kept: the next use asks the store and the file again
        return (r.value?.let { fromJson(it) } ?: AtlasState()).also { cached = it }
    }

    /** This phone's id as the last sync noted it, so the other device doesn't see a new phone while the file can't be read. */
    private fun lastId(ctx: Context): String = try {
        FilesDisk(ctx.filesDir).read("sync-state.json")?.let { JSONObject(String(it, Charsets.UTF_8)).optString("device") }?.ifEmpty { null } ?: noId
    } catch (_: Exception) { noId }

    private fun save(ctx: Context, s: AtlasState) {
        val json = toJson(s)
        if (RustStore.saveState(ctx, json)) return   // only the changed records are written; the file follows
        // a change that couldn't be saved doesn't stay in memory either: the next use reads what is really there
        try { file(ctx).write(json) } catch (e: Exception) { cached = null; RustStore.tryAgain(); throw e }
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
    }

    fun importJson(ctx: Context, text: String): Int = synchronized(lock) {
        val s = fromJson(JSONObject(text))
        open(ctx)   // a restore replaces what's saved, but never a file that only can't be read now
        save(ctx, s)
        cached = s
        s.tasks.size
    }

    // ---- JSON mapping ----
    private fun JSONObject.optLongOrNull(k: String): Long? = if (has(k) && !isNull(k)) getLong(k) else null
    private fun JSONObject.optStringOrNull(k: String): String? = if (has(k) && !isNull(k)) getString(k) else null

    internal fun toJson(s: AtlasState): JSONObject {
        val o = JSONObject()
        o.put("schema", SCHEMA)
        o.put("deviceId", s.deviceId)
        val st = s.settings
        o.put("settings", JSONObject().apply {
            put("name", st.name); put("tone", st.tone); put("quietStart", st.quietStart); put("quietEnd", st.quietEnd)
            put("graceMin", st.graceMin); put("followUps", st.followUps); put("sound", st.sound)
            put("avatarOn", st.avatarOn); put("speakReplies", st.speakReplies); put("theme", st.theme)
            put("wakeWord", st.wakeWord)
        })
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
        o.optJSONObject("settings")?.let { j ->
            s.settings = Settings(
                name = j.optString("name", ""), tone = j.optString("tone", "firm"),
                quietStart = j.optString("quietStart", "22:30"), quietEnd = j.optString("quietEnd", "06:30"),
                graceMin = j.optInt("graceMin", 15), followUps = j.optInt("followUps", 1),
                sound = j.optBoolean("sound", true), avatarOn = j.optBoolean("avatarOn", true),
                speakReplies = j.optBoolean("speakReplies", false),
                theme = j.optString("theme", "dark"),
                wakeWord = j.optBoolean("wakeWord", false)
            )
        }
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
