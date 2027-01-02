package com.anjy.atlas

import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** Futures (LIVE-R7): which contracts are surely worth dollars, which one a short name means, and prices in 32nds. The cases are Rust's and the PC's too; here the Kotlin beside Rust, and both together. */
class FuturesRulesTest {
    private val fx by lazy { var dir: File? = File("").absoluteFile; while (dir != null && !File(dir, "tools/futures-fixtures.json").exists()) dir = dir.parentFile; JSONObject(File(dir!!, "tools/futures-fixtures.json").readText()) }
    private fun JSONArray.all() = List(length()) { getJSONObject(it) }

    @Test fun onlyContractsWhoseFiguresAllFit() {
        val before = RustCore.fallbacks.get(); val all = fx.getJSONArray("contracts").all(); assertTrue(all.size > 200)
        for (c in all) { val o = c.getJSONObject("out"); val want = FuturesRules.Kind(o.getBoolean("dollars"), o.getBoolean("thirtySeconds")); val tick = c.optDouble("tickSize", Double.NaN); val value = c.optDouble("tickValue", Double.NaN)
            assertEquals(c.getString("name"), want, FuturesRules.contractKt(c.getString("id"), c.getString("contract"), tick, value)); assertEquals(c.getString("name"), want, FuturesRules.contract(c.getString("id"), c.getString("contract"), tick, value)) }
        assertEquals("every answer came from Rust too", before, RustCore.fallbacks.get())
    }

    @Test fun aShortNameMeansThatVeryContractOrNone() {
        for (c in fx.getJSONArray("pick").all()) { val o = c.getJSONObject("out"); val want = (if (o.has("at")) o.getInt("at") else null) to o.optString("error"); val list = c.getJSONArray("list").all()
            assertEquals(c.getString("name"), want, FuturesRules.pickKt(c.getString("asked"), list)); assertEquals(c.getString("name"), want, FuturesRules.pick(c.getString("asked"), list)) }
    }

    @Test fun treasuriesAreReckonedIn32nds() {
        val account = JSONObject("""{"id":"a","name":"Prop","mode":"paper"}"""); val state = JSONObject("""{"minuteOfDay":600,"isoDay":1,"now":1}"""); RustCore.differed.set(0)
        for (c in fx.getJSONArray("treasuries").all()) { val o = c.getJSONObject("out"); val name = c.getString("name"); val v = TradeRules.check(c.getJSONObject("order"), c.getJSONObject("inst"), c.getJSONObject("market"), account, state, null)
            assertEquals("$name ${v.reasons.map { it.text }}", o.getBoolean("ok"), v.ok)
            if (v.ok) { assertEquals(name, o.getDouble("estUsd"), v.estUsd, 0.0); assertEquals(name, o.getDouble("worstCaseUsd"), v.worstCaseUsd!!, 0.0); assertTrue("$name: ${v.summary}", v.summary.endsWith(o.getString("thirtySeconds"))) }
            else assertEquals(name, listOf(o.getString("code") to o.getString("text")), v.reasons.map { it.code to it.text }) }
        assertEquals("Rust and the Kotlin beside it agreed on every one", 0, RustCore.differed.get())
    }
}
