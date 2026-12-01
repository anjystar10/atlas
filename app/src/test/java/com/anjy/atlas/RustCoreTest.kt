package com.anjy.atlas

import com.anjy.atlas.rust.Said
import com.anjy.atlas.rust.coreVersion
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import com.anjy.atlas.rust.consent as rustConsent
import com.anjy.atlas.rust.userSaid as rustUserSaid

/**
 * The Rust core (rust/, docs/rewrite/ARCHITECTURE.md) called from Kotlin through its generated UniFFI bindings, the
 * way the app calls it (RustCore): every fixture case gives the recorded answer, and the same answer as the phone's
 * own Kotlin copy of the rule (the fallback, kept until phase 8). The other unit tests (AutonomyTest, TradeRulesTest…)
 * now run through the Rust core too, since the rule objects call it; this one holds the Kotlin copies to it.
 */
class RustCoreTest {
    private fun fixture(name: String): JSONObject {
        var dir: File? = File(System.getProperty("user.dir") ?: ".").absoluteFile
        while (dir != null && !File(dir, "tools/$name").exists()) dir = dir.parentFile
        return JSONObject(File(dir!!, "tools/$name").readText())
    }
    private val fx: JSONObject by lazy { fixture("bots2-fixtures.json") }
    private fun list(o: JSONObject, k: String): List<JSONObject> = o.getJSONArray(k).let { a -> List(a.length()) { a.getJSONObject(it) } }
    private fun differences(rule: String, diffs: List<String>, total: Int) {
        assertTrue("$rule: no cases", total > 0)
        assertTrue("$rule: ${diffs.size} differences in $total cases:\n" + diffs.take(40).joinToString("\n"), diffs.isEmpty())
    }
    private fun cases(k: String): List<JSONObject> = fx.getJSONArray(k).let { a -> List(a.length()) { a.getJSONObject(it) } }

    @Test
    fun theCoreLoads() {
        assertTrue(coreVersion().isNotEmpty())
        assertTrue(RustCore.enabled)
        assertTrue("first call ${RustCore.firstCallMs} ms", RustCore.firstCallMs >= 0)
        println("RustCore: ${RustCore.status()}")
        // an unknown rule is an error the app catches (its Kotlin copy answers), never a crash
        assertTrue(runCatching { com.anjy.atlas.rust.rulesCall("no.such.rule", "{}") }.isFailure)
        assertEquals(null, RustCore.call("no.such.rule", JSONObject()))
    }

    @Test
    fun theKotlinSwitchFallsBack() {
        RustCore.forceKotlin = true
        try { assertEquals(Crew.consentKt("yes"), Crew.consent("yes")) } finally { RustCore.forceKotlin = false }
    }

    // ---------------------------------------------------------------- autonomy (AutonomyRules.kt)

    private fun nul(o: JSONObject, k: String): String? = if (!o.has(k) || o.isNull(k)) null else o.optString(k)
    private fun strs(a: org.json.JSONArray?): List<String> = if (a == null) emptyList() else List(a.length()) { a.optString(it) }
    private fun map(o: JSONObject?): Map<String, String> = o?.keys()?.asSequence()?.associateWith { o.optString(it) } ?: emptyMap()
    private fun grant(g: JSONObject) = AutonomyRules.Grant(g.optString("kind"), g.optString("scope"), nul(g, "botId"), nul(g, "missionId"), nul(g, "day"), g.optLong("at"))
    private fun policy(o: JSONObject?): AutonomyRules.Policy? = o?.let { p ->
        AutonomyRules.Policy(nul(p, "level"), map(p.optJSONObject("botLevels")),
            p.optJSONArray("grants")?.let { a -> List(a.length()) { grant(a.getJSONObject(it)) } } ?: emptyList(),
            map(p.optJSONObject("modes")), strs(p.optJSONArray("recipients")), strs(p.optJSONArray("suggested")))
    }

    @Test
    fun autonomyMatchesTheFixturesAndAutonomyRulesKt() {
        val af = fixture("autonomy-fixtures.json")
        val policies = af.getJSONArray("policies").let { a -> List(a.length()) { policy(a.optJSONObject(it)) } }
        val diffs = mutableListOf<String>()
        val decide = list(af, "decide")
        for (c in decide) {
            val w = c.getJSONObject("where"); val p = policies[c.getInt("policy")]
            val args = listOf(c.getString("kind"), w.optBoolean("mustAsk"), nul(w, "botId"), nul(w, "missionId"), nul(w, "day"))
            val plan = w.optJSONArray("planKinds")?.let { strs(it) }
            val rust = AutonomyRules.decide(p, c.getString("kind"), w.optBoolean("mustAsk"), nul(w, "botId"), nul(w, "missionId"), nul(w, "day"), plan)
            val kt = AutonomyRules.decideKt(p, c.getString("kind"), w.optBoolean("mustAsk"), nul(w, "botId"), nul(w, "missionId"), nul(w, "day"), plan)
            val out = c.getJSONObject("out")
            if (rust.act != out.getString("act") || rust.why != out.getString("why") || rust.tier != out.getString("tier") || rust.kind != out.getString("kind")) diffs += "fixture $args: $rust"
            if (rust != kt) diffs += "Kotlin $args: Rust $rust, Kotlin $kt"
        }
        for (c in list(af, "kindFor")) {
            val x = c.getJSONObject("ctx")
            val ctx = AutonomyRules.Ctx(strs(x.optJSONArray("known")), x.optBoolean("replyThread"), nul(x, "to"), x.optBoolean("live"), x.optBoolean("money"), x.optString("what"))
            val rust = AutonomyRules.kindFor(nul(c, "tool"), map(c.getJSONObject("args")), nul(c, "category"), ctx)
            if (rust != c.getString("out")) diffs += "fixture kindFor $c: $rust"
            if (rust != AutonomyRules.kindForKt(nul(c, "tool"), map(c.getJSONObject("args")), nul(c, "category"), ctx)) diffs += "Kotlin kindFor $c"
        }
        for (c in list(af, "makeGrant")) {
            val o = c.getJSONObject("o")
            val r = AutonomyRules.makeGrant(c.getString("kind"), c.getString("scope"), nul(o, "botId"), nul(o, "missionId"), nul(o, "day"), 7)
            val k = AutonomyRules.makeGrantKt(c.getString("kind"), c.getString("scope"), nul(o, "botId"), nul(o, "missionId"), nul(o, "day"), 7)
            if (r != k) diffs += "makeGrant $c: Rust $r, Kotlin $k"
        }
        for (c in list(af, "canChangeLevel")) {
            val o = c.getJSONObject("o")
            val r = AutonomyRules.canChangeLevel(c.getString("from"), c.getString("to"), o.optBoolean("byTap"), o.optBoolean("consentYes"))
            if (r != AutonomyRules.canChangeLevelKt(c.getString("from"), c.getString("to"), o.optBoolean("byTap"), o.optBoolean("consentYes"))) diffs += "canChangeLevel $c: $r"
        }
        differences("autonomy", diffs, decide.size)
    }

    // ---------------------------------------------------------------- trade (TradeRules.kt)

    @Test
    fun tradeMatchesTheFixturesAndTradeRulesKt() {
        val tf = fixture("trade-fixtures.json")
        val diffs = mutableListOf<String>()
        val cases = list(tf, "cases")
        for (c in cases) {
            val plan = c.optJSONObject("plan")
            val r = TradeRules.check(c.getJSONObject("order"), c.getJSONObject("inst"), c.getJSONObject("market"), c.getJSONObject("account"), c.getJSONObject("state"), plan)
            val k = TradeRules.checkKt(c.getJSONObject("order"), c.getJSONObject("inst"), c.getJSONObject("market"), c.getJSONObject("account"), c.getJSONObject("state"), plan)
            val e = c.getJSONObject("expect"); val name = c.getString("name")
            if (r.ok != e.getBoolean("ok")) diffs += "fixture $name: ok ${r.ok}"
            if (r.ok != k.ok || r.reasons.map { it.code } != k.reasons.map { it.code } || r.reasons.map { it.text } != k.reasons.map { it.text }) diffs += "Kotlin $name: reasons ${r.reasons.map { it.code }} vs ${k.reasons.map { it.code }}"
            if (r.ok && k.ok && (r.order.toString() != k.order.toString() || r.needsApproval != k.needsApproval || r.summary != k.summary || r.coveredByPlan != k.coveredByPlan || r.coveredByLimits != k.coveredByLimits))
                diffs += "Kotlin $name: ${r.order} ${r.summary} vs ${k.order} ${k.summary}"
        }
        for (c in tf.getJSONArray("symbols").let { a -> List(a.length()) { a.getJSONArray(it) } })
            if (TradeRules.symbolAllowed(c.getString(0), c.getString(1)) != c.getBoolean(2) || TradeRules.symbolAllowedKt(c.getString(0), c.getString(1)) != c.getBoolean(2)) diffs += "symbol $c"
        val ss = tf.getJSONObject("stopSync")
        for (c in list(ss, "fromOther")) {
            val r = TradeRules.stopFromOther(c.getJSONObject("state"), c.optJSONObject("rec"))
            if (r != TradeRules.stopFromOtherKt(c.getJSONObject("state"), c.optJSONObject("rec"))) diffs += "stopFromOther ${c.optString("name")}: $r"
        }
        differences("trade", diffs, cases.size)
    }

    @Test
    fun consentMatchesTheFixturesAndCrewKt() {
        val all = cases("consent")
        val diffs = mutableListOf<String>()
        for (c in all) {
            val text = c.getString("text")
            val want = c.getJSONObject("out")
            val rust = rustConsent(text)
            val kotlin = Crew.consentKt(text)
            if (rust.yes != want.getBoolean("yes") || rust.always != want.getBoolean("always") || rust.why != want.getString("why"))
                diffs += "fixture  ${JSONObject.quote(text)}: want $want, Rust $rust"
            if (rust.yes != kotlin.yes || rust.always != kotlin.always || rust.why != kotlin.why)
                diffs += "Crew.kt  ${JSONObject.quote(text)}: Kotlin $kotlin, Rust $rust"
        }
        assertTrue(all.isNotEmpty())
        assertTrue("${diffs.size} differences in ${all.size} cases:\n" + diffs.joinToString("\n"), diffs.isEmpty())
    }

    @Test
    fun userSaidMatchesTheFixturesAndCrewKt() {
        val all = cases("userSaid")
        assertTrue(all.isNotEmpty())
        for (c in all) {
            val text = c.getString("text")
            val want = c.opt("out").let { if (it == JSONObject.NULL) null else it as String }
            val rust = when (rustUserSaid(text)) { Said.YES -> "yes"; Said.NO -> "no"; null -> null }
            assertEquals(text, want, rust)
            assertEquals("Crew.kt and Rust disagree on ${JSONObject.quote(text)}", Crew.userSaidKt(text), rust)
        }
    }
}
