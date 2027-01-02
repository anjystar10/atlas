package com.anjy.atlas

import org.json.JSONArray
import org.json.JSONObject

/**
 * The rules of syncing, kept apart from files and the network so they can be tested (the PC's sync.js follows the
 * very same rules: desktop/test/logic.test.mjs runs the same cases).
 *
 * Words: "sent" is what the cloud is known to hold of ours ("kind:id" → fingerprint). "dirty" is what changed here
 * and hasn't been sent yet ("kind:id" → {at: when it was changed, fp, del}). The time of the EDIT travels with a
 * record, so the newest edit wins even if it was made offline and sent hours later.
 */
object SyncPlan {
    /** Tasks and memories that are no longer here were deleted. (Chat and Log entries only when Atlas says so: see [Sync.noteDeleted].) */
    val IMPLICIT_DELETES = setOf("task", "memory")
    /** Only the newest part of these is kept in sync; older entries just fall out of view. */
    val WINDOWED = setOf("chat", "log")

    /** Does this device's unsent edit beat the one from the cloud? Newer wins; a dead heat goes to the higher device id (the cloud uses the same rule). */
    fun mineWins(myAt: Long, me: String, theirAt: Long, theirDevice: String): Boolean = RustCore.rule("sync.mineWins",
        RustCore.args("myAt" to myAt, "me" to me, "theirAt" to theirAt, "theirDevice" to theirDevice), { RustCore.bool(it) }) { mineWinsKt(myAt, me, theirAt, theirDevice) }
    internal fun mineWinsKt(myAt: Long, me: String, theirAt: Long, theirDevice: String) = myAt > theirAt || (myAt == theirAt && me > theirDevice)

    /** When a record was last edited, by its own account (0 if it doesn't say). */
    fun ownTime(json: JSONObject) = maxOf(json.optLong("updatedAt"), json.optLong("at"), json.optLong("createdAt"))

    class Local(val fp: String, val ownTime: Long)

    /**
     * Notes what changed here since the last sync, before talking to the cloud.
     * [local]: every record in the synced window. [skip]: kinds that couldn't be read just now (left exactly as they are).
     * [gone]: deletions Atlas recorded itself ("kind:id" → when). [extraImplicit]: more kinds whose absence means deleted.
     * [first]: nothing has been synced yet (a new link): records keep their own times, so an old copy here can't beat a newer one there.
     */
    fun stamp(sent: JSONObject, dirty: JSONObject, local: Map<String, Local>, gone: Map<String, Long>, now: Long, first: Boolean,
              skip: Set<String> = emptySet(), extraImplicit: Set<String> = emptySet()) {
        val out = RustCore.call("sync.stamp", RustCore.args("sent" to sent, "dirty" to dirty, "now" to now, "first" to first,
            "local" to JSONObject().also { o -> local.forEach { (k, l) -> o.put(k, JSONObject().put("fp", l.fp).put("ownTime", l.ownTime)) } },
            "gone" to JSONObject().also { o -> gone.forEach { (k, at) -> o.put(k, at) } },
            "skip" to RustCore.jsonList(skip.toList()), "extraImplicit" to RustCore.jsonList(extraImplicit.toList())))
        val o = try { out?.let { JSONObject(it) } } catch (t: Throwable) { RustCore.fellBack("sync.stamp", t); null }
        if (o == null) return stampKt(sent, dirty, local, gone, now, first, skip, extraImplicit)
        // the same objects the caller holds, now with the core's answer
        for (target in listOf(sent to o.getJSONObject("sent"), dirty to o.getJSONObject("dirty"))) {
            target.first.keys().asSequence().toList().forEach { target.first.remove(it) }
            target.second.keys().forEach { k -> target.first.put(k, target.second.get(k)) }
        }
    }
    /** The Kotlin copy (the fallback, and RustCoreTest's comparison), until phase 8 of the rewrite. */
    internal fun stampKt(sent: JSONObject, dirty: JSONObject, local: Map<String, Local>, gone: Map<String, Long>, now: Long, first: Boolean,
              skip: Set<String> = emptySet(), extraImplicit: Set<String> = emptySet()) {
        fun kind(k: String) = k.substringBefore(':')
        local.forEach { (k, l) ->
            if (sent.optString(k) == l.fp) { dirty.remove(k); return@forEach }
            val d = dirty.optJSONObject(k)
            if (d == null || d.optBoolean("del") || d.optString("fp") != l.fp)
                dirty.put(k, JSONObject().put("at", if (first) maxOf(1L, l.ownTime) else now).put("fp", l.fp))
        }
        gone.forEach { (k, at) ->
            if (k in local || kind(k) in skip) return@forEach
            if (sent.has(k) || (dirty.has(k) && !dirty.getJSONObject(k).optBoolean("del"))) dirty.put(k, JSONObject().put("at", at).put("del", true))
        }
        val implicit = IMPLICIT_DELETES + extraImplicit
        for (k in sent.keys().asSequence().toList()) {
            if (k in local || kind(k) in skip) continue
            val d = dirty.optJSONObject(k)
            if (d != null && d.optBoolean("del")) continue
            if (kind(k) in implicit) dirty.put(k, JSONObject().put("at", now).put("del", true))
            else sent.remove(k)                       // scrolled out of the synced window: forgotten here, not deleted there
        }
        // an edit noted earlier for a record that has since gone from here (and wasn't deleted on purpose): nothing to send
        for (k in dirty.keys().asSequence().toList()) {
            if (k in local || kind(k) in skip) continue
            if (!dirty.getJSONObject(k).optBoolean("del")) dirty.remove(k)
        }
    }

    // ------------------------------------------------------------------ the pull position

    /**
     * Two devices sending at the same moment can have their records numbered out of order: a record numbered 100 may
     * become visible just after one numbered 101 was already pulled. So the position kept is the newest one that is at
     * least this old; each pull looks back over the last few seconds again (records already taken in are skipped).
     */
    const val OVERLAP_MS = 30_000L

    /**
     * Where to pull from next time. [recent]: pulls made lately as (when, highest number seen). Positions older than
     * [OVERLAP_MS] become the kept [cursor]; a position "from the future" (the clock was moved back) is kept as well.
     */
    fun advance(cursor: Long, recent: List<Pair<Long, Long>>, now: Long): Pair<Long, List<Pair<Long, Long>>> = RustCore.rule("sync.advance",
        RustCore.args("cursor" to cursor, "recent" to JSONArray().also { a -> recent.forEach { (t, r) -> a.put(JSONArray().put(t).put(r)) } }, "now" to now), {
            JSONObject(it).let { o -> o.getLong("cursor") to o.getJSONArray("recent").let { a -> List(a.length()) { i -> a.getJSONArray(i).let { p -> p.getLong(0) to p.getLong(1) } } } }
        }) { advanceKt(cursor, recent, now) }
    internal fun advanceKt(cursor: Long, recent: List<Pair<Long, Long>>, now: Long): Pair<Long, List<Pair<Long, Long>>> {
        var c = cursor
        val keep = mutableListOf<Pair<Long, Long>>()
        for ((t, rev) in recent) {
            if (t <= now - OVERLAP_MS || t > now + 60_000) c = maxOf(c, rev) else keep.add(t to rev)
        }
        return c to keep.takeLast(20)
    }

    /** A record already taken in at this number or later (the overlap pulls it again): skip it. */
    fun alreadyTaken(seenRev: Long, rev: Long): Boolean =
        RustCore.rule("sync.alreadyTaken", RustCore.args("seen" to seenRev, "rev" to rev), { RustCore.bool(it) }) { alreadyTakenKt(seenRev, rev) }
    internal fun alreadyTakenKt(seenRev: Long, rev: Long) = rev > 0 && seenRev >= rev

    // ------------------------------------------------------------------ sending

    /** The cloud refuses a single record longer than 1,500,000 characters; a little room is kept. */
    const val MAX_RECORD = 1_400_000
    const val MAX_BATCH = 400
    const val MAX_BATCH_CHARS = 1_800_000

    /** Splits records of these sizes (encrypted length) into sends: at most [MAX_BATCH] records and about [MAX_BATCH_CHARS] characters each. */
    fun batches(sizes: List<Int>): List<List<Int>> = RustCore.rule("sync.batches", RustCore.args("sizes" to JSONArray(sizes)), {
        JSONArray(it).let { a -> List(a.length()) { i -> a.getJSONArray(i).let { b -> List(b.length()) { j -> b.getInt(j) } } } }
    }) { batchesKt(sizes) }
    internal fun batchesKt(sizes: List<Int>): List<List<Int>> {
        val out = mutableListOf<List<Int>>()
        var cur = mutableListOf<Int>(); var chars = 0L
        sizes.forEachIndexed { i, n ->
            if (cur.isNotEmpty() && (cur.size >= MAX_BATCH || chars + n > MAX_BATCH_CHARS)) { out.add(cur); cur = mutableListOf(); chars = 0 }
            cur.add(i); chars += n
        }
        if (cur.isNotEmpty()) out.add(cur)
        return out
    }

    // ------------------------------------------------------------------ problems, in plain words

    class Problem(val kind: String, val text: String, val fix: String?)

    /** What went wrong, from the cloud's answer (status 0: no answer at all). */
    fun problem(status: Int, body: String): Problem =
        RustCore.rule("sync.problem", RustCore.args("status" to status, "body" to body), {
            JSONObject(it).let { o -> Problem(o.getString("kind"), o.getString("text"), if (o.isNull("fix")) null else o.getString("fix")) }
        }) { problemKt(status, body) }
    /** The Kotlin copy (the fallback, and RustCoreTest's comparison), until phase 8 of the rewrite. */
    internal fun problemKt(status: Int, body: String): Problem {
        val b = body.lowercase()
        return when {
            status == 0 -> Problem("offline", "Offline. Changes wait here and go up as soon as you're back online.", null)
            status == 540 || "paused" in b || ("restore" in b && "project" in b) -> Problem("paused",
                "The sync cloud is asleep: Supabase pauses free projects after a week without use.",
                "Open supabase.com, sign in, open the project “Atlas” and choose Restore project. Then tap Sync Now.")
            status == 401 || status == 403 -> Problem("refused", "The sync cloud turned Atlas away.", "Update Atlas on both devices.")
            status == 404 || "could not find the function" in b -> Problem("outdated",
                "The sync cloud doesn't have something this version of Atlas needs.", "Update Atlas on both devices.")
            status in 500..599 -> Problem("cloud", "The sync cloud is having trouble right now. Atlas keeps trying by itself.", null)
            else -> Problem("other", "Couldn't sync (the cloud answered $status).", null)
        }
    }

    // ------------------------------------------------------------------ settings that are the same on both devices

    /**
     * What is the same on both devices: your name and how reminders behave. The look, speaking aloud, the floating
     * Mind and Hey Atlas stay each device's own. A name that isn't set is left out, so it can never blank the other's.
     */
    fun profileOf(settings: JSONObject): JSONObject =
        RustCore.rule("sync.profile", RustCore.args("s" to settings), { JSONObject(it).getJSONObject("of") }) { profileOfKt(settings) }
    /** The Kotlin copy (the fallback, and RustCoreTest's comparison), until phase 8 of the rewrite. */
    internal fun profileOfKt(settings: JSONObject): JSONObject {
        val o = JSONObject()
        settings.optString("name").trim().takeIf { it.isNotEmpty() }?.let { o.put("name", it) }
        o.put("tone", settings.optString("tone", "firm")); o.put("quietStart", settings.optString("quietStart", "22:30"))
        o.put("quietEnd", settings.optString("quietEnd", "06:30")); o.put("graceMin", settings.optInt("graceMin", 15))
        o.put("followUps", settings.optInt("followUps", 1))
        return o
    }

    /**
     * A profile nobody has touched here (no name, every setting at its default): a fresh install's. It isn't sent, so
     * linking a new device can never reset the name and reminder settings the other device already has.
     */
    fun untouchedProfile(p: JSONObject): Boolean =
        RustCore.rule("sync.untouched", RustCore.args("p" to p), { RustCore.bool(it) }) { untouchedProfileKt(p) }
    /** The Kotlin copy (the fallback, and RustCoreTest's comparison), until phase 8 of the rewrite. */
    internal fun untouchedProfileKt(p: JSONObject) = !p.has("name") && p.optString("tone") == "firm" && p.optString("quietStart") == "22:30" &&
        p.optString("quietEnd") == "06:30" && p.optInt("graceMin", -1) == 15 && p.optInt("followUps", -1) == 1

    /** The fields of a profile from the other device that may be taken in (an older Atlas sends only the name). */
    fun profileFields(rec: JSONObject): Map<String, Any> {
        val out = LinkedHashMap<String, Any>()
        fun str(k: String) = rec.opt(k) as? String
        fun int(k: String) = when (val v = rec.opt(k)) { is Int -> v; is Long -> v.takeIf { it in Int.MIN_VALUE..Int.MAX_VALUE }?.toInt(); else -> null }
        str("name")?.trim()?.takeIf { it.isNotEmpty() && it.length <= 60 }?.let { out["name"] = it }
        str("tone")?.takeIf { it.isNotBlank() && it.length <= 20 }?.let { out["tone"] = it }
        val hm = Regex("^\\d{1,2}:\\d{2}$")
        str("quietStart")?.takeIf { hm.matches(it) }?.let { out["quietStart"] = it }
        str("quietEnd")?.takeIf { hm.matches(it) }?.let { out["quietEnd"] = it }
        int("graceMin")?.takeIf { it in 0..240 }?.let { out["graceMin"] = it }
        int("followUps")?.takeIf { it in 0..10 }?.let { out["followUps"] = it }
        return out
    }

    // ------------------------------------------------------------------ where the records come from

    /** May sync's place, with the mark [place], be used with records that carry the mark [records]? If not they are older than it, or from somewhere else, and nothing missing may read as deleted (sync.rs, KEPT-R1). */
    fun sameRecords(place: Long, records: Long): Boolean =
        RustCore.rule("sync.sameRecords", RustCore.args("place" to place, "records" to records), { RustCore.bool(it) }) { sameRecordsKt(place, records) }
    internal fun sameRecordsKt(place: Long, records: Long) = records >= place && (place > 0 || records <= 0)
    /** The mark the records get before the place that describes them is saved with the same one. */
    fun nextMark(place: Long, records: Long, now: Long): Long =
        RustCore.rule("sync.nextMark", RustCore.args("place" to place, "records" to records, "now" to now), { (RustCore.value(it) as Number).toLong() }) { nextMarkKt(place, records, now) }
    internal fun nextMarkKt(place: Long, records: Long, now: Long) = maxOf(now, place + 1, records + 1)

    // ------------------------------------------------------------------ the devices

    /** The sync rules this version follows; a device on a lower number is told to update. */
    const val PROTOCOL = 3
    /** How often a device says it's still here (not on every sync: that would send a record every time). */
    const val PRESENCE_EVERY_MS = 10 * 60_000L
    fun presenceDue(lastSaid: Long, now: Long): Boolean =
        RustCore.rule("sync.presenceDue", RustCore.args("last" to lastSaid, "now" to now), { RustCore.bool(it) }) { presenceDueKt(lastSaid, now) }
    internal fun presenceDueKt(lastSaid: Long, now: Long) = lastSaid <= 0 || now - lastSaid >= PRESENCE_EVERY_MS || now < lastSaid
}

