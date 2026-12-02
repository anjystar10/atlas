package com.anjy.atlas

import com.anjy.atlas.core.Engine
import org.json.JSONArray
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import java.io.File
import java.time.ZoneId

/**
 * The switched rules that live next to Android code (bot templates, key sharing, the brief, reminders): each public
 * function, which answers from the Rust core, against its Kotlin copy (`…Kt`). Like RustCoreRulesTest, no call may fall
 * back to Kotlin, and JSON is compared exactly.
 */
class RustCoreAppRulesTest {
    @Before fun countFallbacks() { RustCore.forceKotlin = false; RustCore.fallbacks.set(0) }
    @After fun noFallbacks() = assertEquals("Rust calls that fell back to Kotlin", 0, RustCore.fallbacks.get())

    private fun file(path: String): File {
        var dir: File? = File(System.getProperty("user.dir") ?: ".").absoluteFile
        while (dir != null && !File(dir, path).exists()) dir = dir.parentFile
        return File(dir!!, path)
    }
    private fun same(a: Any?, b: Any?): Boolean = when {
        a is JSONObject && b is JSONObject -> a.length() == b.length() && a.keys().asSequence().all { b.has(it) && same(a.opt(it), b.opt(it)) }
        a is JSONArray && b is JSONArray -> a.length() == b.length() && (0 until a.length()).all { same(a.opt(it), b.opt(it)) }
        a is Number && b is Number -> (a is Int || a is Long) == (b is Int || b is Long) && a.toDouble() == b.toDouble()
        else -> a == b
    }
    private val failed = mutableListOf<String>()
    private fun eq(rule: String, what: Any?, rust: Any?, kotlin: Any?) { if (!same(rust, kotlin)) failed += "$rule $what: Rust $rust, Kotlin $kotlin" }
    @After fun noDifferences() = assertTrue(failed.take(30).joinToString("\n"), failed.isEmpty())

    @Test
    fun templatesMatchTheirKotlinCopy() {
        val all = BotTemplates.parse(file("app/src/main/assets/bot-templates.json").readText())
        assertTrue(all.isNotEmpty())
        for (t in all) for (name in listOf(null, "", "  ", " My bot ")) for (now in listOf(1764633600000L, 1774746000000L)) {
            eq("instantiate", "${t.optString("id")} $name", BotTemplates.instantiate(JSONObject(t.toString()), name, now, "b1"),
                BotTemplates.instantiateKt(JSONObject(t.toString()), name, now, "b1"))
        }
    }

    @Test
    fun keySharingMatchesItsKotlinCopy() {
        for (k in listOf("", "sk-abc", "AIza" + "x".repeat(35), "ключ", "a b\nc")) eq("fingerprint", k, KeyShare.fingerprint(k), KeyShare.fingerprintKt(k))
        val fa = KeyShare.fingerprintKt("old")
        val recs = listOf(JSONObject(), JSONObject().put("added", JSONObject().put("k1", 5).put("k2", 9)),
            JSONObject().put("added", JSONObject().put("k1", 5).put("old", 3)).put("removed", JSONObject().put(fa, 4)),
            JSONObject().put("added", JSONObject().put("old", 7)).put("removed", JSONObject().put(fa, 7)),
            JSONObject().put("added", JSONObject().put("k3", 1)).put("removed", JSONObject().put(KeyShare.fingerprintKt("k3"), 2)))
        for (a in recs) for (b in recs) eq("merge", "$a $b", KeyShare.merge(JSONObject(a.toString()), JSONObject(b.toString())), KeyShare.mergeKt(JSONObject(a.toString()), JSONObject(b.toString())))
        for (r in recs) eq("present", r, KeyShare.present(JSONObject(r.toString())), KeyShare.presentKt(JSONObject(r.toString())))
        val pools = listOf(emptyList(), listOf("k1"), listOf("k1", "k2", "new"), listOf("old"))
        for (r in recs) for (seen in pools) for (now in pools) {
            eq("observe", "$r $seen $now", KeyShare.observe(JSONObject(r.toString()), seen, now, 100), KeyShare.observeKt(JSONObject(r.toString()), seen, now, 100))
        }
    }

    @Test
    fun theBriefAndRemindersMatchTheirKotlinCopy() {
        for (s in listOf("", "short", "line\n".repeat(600), "x".repeat(3000), ("a".repeat(100) + "\n").repeat(30))) for (max in listOf(10, 200, Situation.MAX_CHARS)) {
            eq("cap", "${s.length} $max", Situation.cap(s, max), Situation.capKt(s, max))
        }
        val p = listOf(Pending("bot:abcd1234", "x", "b"), Pending("chat:abcd9999", "y", "c"), Pending("link:zz", "z", "d"))
        for (all in listOf(emptyList(), p.take(1), p)) for (ref in listOf(null, "", "bot:abcd1234", "abcd", "bot:abcd", "x:abcd12", "link:zz", "nope")) {
            eq("pick", "${all.size} $ref", Situation.pick(all, ref)?.ref, Situation.pickKt(all, ref)?.ref)
        }
        val saved = Engine.zone
        try {
            for (z in listOf("Africa/Lagos", "America/New_York", "Europe/London", "Australia/Lord_Howe")) {
                Engine.zone = ZoneId.of(z)
                for (ms in listOf(1764633600000L, 1773540000000L, 1775278800000L, 1793318400000L)) for (rec in listOf("daily", "weekly", "weekdays", "none", "", "monthly")) {
                    eq("nextOcc", "$z $ms $rec", Engine.nextOcc(ms, rec), Engine.nextOccKt(ms, rec))
                }
            }
        } finally { Engine.zone = saved }
    }
}
