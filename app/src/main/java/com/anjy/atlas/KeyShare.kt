package com.anjy.atlas

import android.content.Context
import org.json.JSONObject
import java.security.MessageDigest

/**
 * "Share My AI Keys": your keys go to your other device inside the same encrypted sync (scrambled with your private
 * link code before they leave; the cloud can't read them). Off unless you turn it on, on each device.
 *
 * One record per service: {added: {key: when}, removed: {fingerprint of key: when}}. The two devices merge rather
 * than overwrite each other, so neither can lose a key: a key stays while its newest "added" is later than its newest
 * "removed". Atlas notices adds and removes by comparing the pool with what it saw last time, so the key pool itself
 * needs no changes. Keys are never written to the log.
 *
 * The bookkeeping below holds keys too ("added" and "seen" name them), so since 0.12.1 it is kept encrypted with the
 * Android Keystore like the pools themselves (Secrets.kt). Keys this phone couldn't unlock are never observed: an
 * empty pool that only *looks* empty must not be read as "every key removed", which would remove them from the other
 * device as well. If the bookkeeping itself can't be unlocked, it starts afresh (that can only add keys, never remove).
 */
object KeyShare {
    const val KIND = "keys"
    private const val PREF_ON = "share_keys"
    private const val PREF_META = "keyshare_meta"     // {service: {added, removed, seen: [keys last seen in the pool]}}
    private const val PREF_INBOX = "keyshare_inbox"   // records from the other device while sharing is off here

    fun on(ctx: Context) = Store.getString(ctx, PREF_ON) == "1"

    /** Turns sharing on or off here. On: keys that came from the other device meanwhile are taken in, and ours go up. */
    fun set(ctx: Context, enabled: Boolean) {
        Store.putString(ctx, PREF_ON, if (enabled) "1" else "0")
        if (enabled) {
            val inbox = json(ctx, PREF_INBOX)
            inbox.keys().asSequence().toList().forEach { id -> inbox.optJSONObject(id)?.let { take(ctx, id, it) } }
            Secrets.put(ctx, PREF_INBOX, "{}")
        }
        Sync.syncSoon(ctx, 500)
    }

    fun register() {
        try {
            Sync.register(KIND, Sync.Kind(list = { ctx -> if (on(ctx)) list(ctx) else emptyMap() },
                apply = { ctx, id, rec -> if (rec != null) { if (on(ctx)) take(ctx, id, rec) else stash(ctx, id, rec) } }, absentMeansDeleted = false))
        } catch (_: Exception) {}
    }

    // ------------------------------------------------------------------ the rules (as keyshare.js on the PC)

    /** A key's fingerprint, for the "removed" list (the key itself isn't kept once it's removed). */
    fun fingerprint(key: String): String = RustCore.rule("keyshare.fingerprint", RustCore.args("key" to key), { RustCore.str(it)!! }) { fingerprintKt(key) }
    internal fun fingerprintKt(key: String) = MessageDigest.getInstance("SHA-256").digest("atlas-keyshare:$key".toByteArray(Charsets.UTF_8))
        .joinToString("") { "%02x".format(it) }.take(32)

    /** Both sides' adds and removes together: the newest time of each. */
    fun merge(a: JSONObject, b: JSONObject): JSONObject = RustCore.rule("keyshare.merge", RustCore.args("a" to a, "b" to b), { JSONObject(it) }) { mergeKt(a, b) }
    internal fun mergeKt(a: JSONObject, b: JSONObject): JSONObject {
        fun newest(x: JSONObject?, y: JSONObject?): JSONObject {
            val o = JSONObject()
            listOfNotNull(x, y).forEach { m -> m.keys().forEach { k -> val t = m.optLong(k); if (t > o.optLong(k, Long.MIN_VALUE)) o.put(k, t) } }
            return o
        }
        return JSONObject().put("added", newest(a.optJSONObject("added"), b.optJSONObject("added")))
            .put("removed", newest(a.optJSONObject("removed"), b.optJSONObject("removed")))
    }

    /** The keys that are in: added later than they were (last) removed. */
    fun present(rec: JSONObject): List<String> = RustCore.rule("keyshare.present", RustCore.args("rec" to rec), { RustCore.strings(org.json.JSONArray(it)) }) { presentKt(rec) }
    internal fun presentKt(rec: JSONObject): List<String> {
        val added = rec.optJSONObject("added") ?: JSONObject(); val removed = rec.optJSONObject("removed") ?: JSONObject()
        return added.keys().asSequence().filter { k -> added.optLong(k) > removed.optLong(fingerprintKt(k), Long.MIN_VALUE) }.sorted().toList()
    }

    /**
     * Notes adds and removes since last time, by comparing the pool ([now]: its keys) with what was seen last ([seen]).
     * Returns the updated record (and the keys to remember as seen).
     */
    fun observe(rec: JSONObject, seen: List<String>, now: List<String>, at: Long): JSONObject = RustCore.rule("keyshare.observe",
        RustCore.args("rec" to rec, "seen" to RustCore.jsonList(seen), "now" to RustCore.jsonList(now), "at" to at), { JSONObject(it) }) { observeKt(rec, seen, now, at) }
    internal fun observeKt(rec: JSONObject, seen: List<String>, now: List<String>, at: Long): JSONObject {
        val added = rec.optJSONObject("added") ?: JSONObject(); val removed = rec.optJSONObject("removed") ?: JSONObject()
        val before = seen.toSet()
        // new here (added, or added again after a removal): stamped now
        now.forEach { k -> if (k !in before || !added.has(k)) added.put(k, at) }
        // gone from here since last time: removed now (only its fingerprint is kept, not the key)
        seen.forEach { k -> if (k !in now) { removed.put(fingerprintKt(k), at); added.remove(k) } }
        return JSONObject().put("added", added).put("removed", removed)
    }

    /**
     * This device's side of a merge: what changed here since [seen] ([now]: the pool's keys). When this device's keys
     * couldn't be unlocked ([lost]) nothing is observed at all, so keys that only look gone aren't marked removed.
     */
    internal fun mine(m: JSONObject, seen: List<String>, now: List<String>, at: Long, lost: Boolean): JSONObject =
        if (lost) observe(m, emptyList(), emptyList(), at) else observe(m, seen, now, at)

    // ------------------------------------------------------------------ the pool

    private fun json(ctx: Context, pref: String) = try { JSONObject(Secrets.get(ctx, pref) ?: "{}") } catch (_: Exception) { JSONObject() }
    /** The AI services, and the voice-only ones whose keys live in the same pool (ElevenLabs). */
    private fun services() = Providers.all.map { it.id } + ElevenLabs.ID
    private fun pool(ctx: Context, id: String) = Providers.keys(ctx, id).map { it.key }

    /** Our records: one per service that has (or had) keys. */
    @Synchronized private fun list(ctx: Context): Map<String, JSONObject> {
        val meta = json(ctx, PREF_META)
        val at = System.currentTimeMillis() + Sync.cloudSkew
        val out = LinkedHashMap<String, JSONObject>()
        for (id in services()) {
            // keys this phone couldn't unlock this run: left exactly as they are (not read as removed, not sent)
            if (Providers.keysUnreadable(ctx, id)) continue
            val m = meta.optJSONObject(id) ?: JSONObject()
            val seen = m.optJSONArray("seen")?.let { a -> (0 until a.length()).map { a.getString(it) } } ?: emptyList()
            val now = pool(ctx, id)
            if (now.isEmpty() && seen.isEmpty() && !m.has("added")) continue
            val rec = observe(m, seen, now, at)
            meta.put(id, JSONObject().put("added", rec.getJSONObject("added")).put("removed", rec.getJSONObject("removed")).put("seen", org.json.JSONArray(now)))
            out[id] = rec
        }
        Secrets.put(ctx, PREF_META, meta.toString())
        return out
    }

    /** Takes in the other device's record for a service: merged with ours, and the pool made to match. */
    @Synchronized private fun take(ctx: Context, id: String, rec: JSONObject) {
        if (Providers.byId(id) == null && id != ElevenLabs.ID) return
        val meta = json(ctx, PREF_META)
        val m = meta.optJSONObject(id) ?: JSONObject()
        val seen = m.optJSONArray("seen")?.let { a -> (0 until a.length()).map { a.getString(it) } } ?: emptyList()
        val at = System.currentTimeMillis() + Sync.cloudSkew
        // what changed here since last time counts first, then the other device's record. Keys this phone couldn't
        // unlock aren't observed at all (their pool only looks empty): the other device's keys fill it instead, which is
        // the "share it from your other device" Me → Brain offers.
        val lost = Providers.keysUnreadable(ctx, id)
        val mine = mine(m, seen, if (lost) emptyList() else pool(ctx, id), at, lost)
        val merged = merge(mine, rec)
        val want = present(merged).toSet()
        if (lost && want.isEmpty()) return       // nothing to put in their place: they stay as they are
        val have = pool(ctx, id)
        have.filter { it !in want }.forEach { Providers.removeKey(ctx, id, it) }
        want.filter { it !in have }.forEach { Providers.addKey(ctx, id, it) }
        meta.put(id, JSONObject().put("added", merged.getJSONObject("added")).put("removed", merged.getJSONObject("removed"))
            .put("seen", org.json.JSONArray(pool(ctx, id))))
        Secrets.put(ctx, PREF_META, meta.toString())
    }

    /**
     * Forgets which keys this phone last saw in [id]'s pool. Providers calls it when keys are put in place of ones that
     * couldn't be unlocked, so the old ones aren't later read as removed here (and so removed on the other device).
     * Forgetting can only make keys be counted as added again, never removed.
     */
    @Synchronized fun forgetSeen(ctx: Context, id: String) {
        val meta = json(ctx, PREF_META)
        val m = meta.optJSONObject(id) ?: return
        if ((m.optJSONArray("seen")?.length() ?: 0) == 0) return
        meta.put(id, m.put("seen", org.json.JSONArray()))
        Secrets.put(ctx, PREF_META, meta.toString())
    }

    /** Sharing is off here: the other device's keys wait, unused, until it's turned on. */
    @Synchronized private fun stash(ctx: Context, id: String, rec: JSONObject) {
        val inbox = json(ctx, PREF_INBOX)
        inbox.put(id, inbox.optJSONObject(id)?.let { merge(it, rec) } ?: rec)
        Secrets.put(ctx, PREF_INBOX, inbox.toString())
    }
}
