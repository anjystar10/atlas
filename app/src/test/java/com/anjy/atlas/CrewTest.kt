package com.anjy.atlas

import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * Atlas Bot v2's model and rules (Crew.kt) give exactly the PC's answers (desktop/renderer/crew.js): the same cases run in
 * desktop/test/logic.test.mjs, from tools/bots2-fixtures.json (made by running the PC's code).
 */
class CrewTest {
    private val fx: JSONObject by lazy {
        var dir: File? = File(System.getProperty("user.dir")).absoluteFile
        while (dir != null && !File(dir, "tools/bots2-fixtures.json").exists()) dir = dir.parentFile
        JSONObject(File(dir!!, "tools/bots2-fixtures.json").readText())
    }
    private fun cases(k: String): List<JSONObject> = fx.getJSONArray(k).let { a -> List(a.length()) { a.getJSONObject(it) } }
    /** Deep JSON equality, numbers by value (the PC writes 5, the phone may hold 5L): Android's org.json has no similar(). */
    private fun eq(a: Any?, b: Any?): Boolean = when {
        a is JSONObject && b is JSONObject -> a.length() == b.length() && a.keys().asSequence().all { b.has(it) && eq(a.opt(it), b.opt(it)) }
        a is JSONArray && b is JSONArray -> a.length() == b.length() && (0 until a.length()).all { eq(a.opt(it), b.opt(it)) }
        a is Number && b is Number -> a.toDouble() == b.toDouble()
        else -> a == b
    }
    private fun same(expected: Any?, actual: Any?, msg: String) = assertTrue("$msg\nexpected: $expected\nactual:   $actual", eq(expected, actual))
    private fun obj(o: JSONObject, k: String): JSONObject? = o.optJSONObject(k)

    @Test fun capabilities() {
        for (c in cases("capabilityOf")) {
            val u = Crew.capabilityOf(c.getString("tool"))
            same(c.getJSONObject("out"), JSONObject().put("cap", u.cap).put("write", u.write), c.getString("tool"))
        }
        same(fx.getJSONObject("defaultAccess"), Crew.defaultAccess(), "defaultAccess")
    }

    @Test fun botsNormaliseLikeThePc() {
        for (c in cases("normalizeBot")) same(c.getJSONObject("out"), Crew.normalizeBot(c.getJSONObject("in"), c.getLong("now"), c.getString("id")), c.getString("id"))
    }

    @Test fun access() {
        val bots = cases("normalizeBot").map { it.getJSONObject("out") }
        for (c in cases("allows")) {
            val got = Crew.allows(if (c.isNull("botIndex")) null else bots[c.getInt("botIndex")], c.getString("tool"), { _, _ -> true }, obj(c, "access"))
            assertEquals("${c.opt("botIndex")} ${c.getString("tool")}", c.getBoolean("out"), got)
        }
        // access that can't be read, or isn't there (R13-R14)
        for (c in cases("accessOf")) assertEquals("${c.getString("what")} ${c.getString("tool")} ${obj(c, "access")}", c.getBoolean("out"), Crew.allows(c.getJSONObject("bot"), c.getString("tool"), { _, _ -> true }, obj(c, "access")))
        for (c in cases("startAccess")) same(c.getJSONObject("out"), Crew.startAccess(c.getJSONObject("bot")), c.toString())
        for (c in cases("narrowAccess")) same(c.getJSONObject("out"), Crew.narrowAccess(obj(c, "parent"), obj(c, "child")), c.toString())
    }

    /** What a job may use, worked out from the jobs that started it; without its bot's record, nothing (R13-R1, R26). */
    @Test fun aJobWithoutItsBotsRecordMayUseNothing() {
        val team = cases("team").associateBy { it.getString("id") }
        for (c in cases("mayUse")) {
            val chain = c.getJSONArray("chain").let { a -> List(a.length()) { a.getJSONObject(it) } }
            if (chain.isEmpty()) continue   // (always a job here)
            // the chain's jobs, each started by the next; a last one that names a parent is an orphan
            val jobs = chain.mapIndexed { i, o -> BotJob("j$i", "g", "", 1).apply { bot = o.optString("bot").ifEmpty { null }; specialist = o.optString("specialist").ifEmpty { null }; parent = if (o.has("parent")) "j${i + 1}" else null; access = obj(o, "access") } }
            val byId = jobs.associateBy { it.id }; val v1 = c.getBoolean("v1")
            assertEquals("${c.getString("name")} ${c.getString("tool")} $v1", c.getBoolean("out"), Crew.mayUse(jobs[0], c.getString("tool"), { byId[it] }, { team[it] }, { _, _ -> v1 }))
            assertEquals(c.getString("name"), c.getBoolean("missing"), Crew.recordMissing(jobs[0], { byId[it] }, { team[it] }))
        }
    }

    @Test fun budgets() {
        for (c in cases("budgetCheck")) same(c.getJSONObject("out"), Crew.budgetCheck(obj(c, "budget"), c.getJSONObject("u")), c.toString())
        for (c in cases("moneyAllowed")) assertEquals(c.toString(), c.getBoolean("out"), Crew.moneyAllowed(obj(c, "budget"), c.getJSONObject("u"), c.getDouble("amount")))
        for (c in cases("agentSlice")) same(c.getJSONObject("out"), Crew.agentSlice(c.getLong("callsLeft"), c.getLong("msLeft")), c.toString())
        for (c in cases("usageToday")) same(c.getJSONObject("out"), Crew.usageToday(obj(c, "u"), c.getString("day")), c.toString())
        for (c in cases("dayOf")) assertEquals(c.toString(), c.getString("out"), Crew.dayOf(c.getLong("ms"), c.getInt("offsetMin")))
    }

    @Test fun plansHaveNoCap() {
        for (c in cases("parsePlanTree")) same(c.getJSONArray("out"), Crew.planJson(Crew.parsePlanTree(c.getString("text"))), c.getString("text").take(40))
        val long = (0 until 120).joinToString("\n") { (if (it % 3 != 0) "  " else "") + "[ ] step $it" }
        assertEquals(120, Crew.parsePlanTree(long).size)
    }

    @Test fun onlyTheUsersOwnWordsAuthorize() {
        for (c in cases("userSaid")) assertEquals(c.getString("text"), c.opt("out").let { if (it == JSONObject.NULL) null else it }, Crew.userSaid(c.getString("text")))
        for (c in cases("consent")) { val o = c.getJSONObject("out"); val k = Crew.consent(c.getString("text")); assertEquals(c.getString("text"), o.getBoolean("yes"), k.yes); assertEquals(c.getString("text"), o.getBoolean("always"), k.always); assertEquals(o.getString("why"), k.why) }
    }

    @Test fun dryRunAndMissions() {
        for (c in cases("dryRunSkips")) assertEquals(c.getString("tool"), c.getBoolean("out"), Crew.dryRunSkips(c.getString("tool"), c.getBoolean("needsApproval")))
        for (c in cases("missionDefaults")) same(c.getJSONObject("out"), Crew.missionDefaults(JSONObject(c.getJSONObject("in").toString())), c.getJSONObject("in").optString("id"))
    }
}
