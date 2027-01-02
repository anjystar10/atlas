package com.anjy.atlas

import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import java.io.File

/**
 * Atlas's own settings on the phone: the shared cases (tools/settings-fixtures.json) through the Rust core, which is what
 * decides, and through its Kotlin fallback; and that the phone reaches exactly the settings the list lets Atlas change.
 */
class SettingsRulesTest {
    private fun fixtures(): JSONObject {
        var dir: File? = File(System.getProperty("user.dir") ?: ".").absoluteFile
        while (dir != null && !File(dir, "tools/settings-fixtures.json").exists()) dir = dir.parentFile
        return JSONObject(File(dir!!, "tools/settings-fixtures.json").readText())
    }
    private fun each(a: JSONArray, f: (JSONObject) -> Unit) { assertTrue(a.length() > 10); for (i in 0 until a.length()) f(a.getJSONObject(i)) }
    private val failed = mutableListOf<String>()
    private fun eq(what: String, want: Any?, got: Any?) { if (want.toString() != got.toString()) failed += "$what: want $want, got $got" }
    private fun same(what: String, want: JSONObject, got: JSONObject) { eq("$what (fields)", want.length(), got.length()); for (k in want.keys()) eq("$what $k", want.opt(k), got.opt(k)) }

    @Before fun rust() { RustCore.forceKotlin = false; RustCore.fallbacks.set(0) }

    @Test fun theSharedCases() {
        val fx = fixtures()
        each(fx.getJSONArray("said")) { c -> val x = c.getJSONObject("x"); val want = c.getString("want")   // written by hand: what counts as his own request
            eq("his request $x in Rust", want, SettingsRules.decide(x).optString("do")); eq("his request $x in Kotlin", want, SettingsRules.decideKt(x).optString("do")) }
        each(fx.getJSONArray("back")) { c -> val x = c.getJSONObject("x"); val want = c.getString("want") + " " + c.getString("id")   // and by hand: what "put it back" takes
            eq("back $x in Rust", want, SettingsRules.undo(x).let { it.optString("do") + " " + it.optString("id") }); eq("back $x in Kotlin", want, SettingsRules.undoKt(x).let { it.optString("do") + " " + it.optString("id") }) }
        each(fx.getJSONArray("ids")) { c -> val x = c.getJSONObject("x"); val want = c.getJSONObject("out"); val undo = c.getString("rule") == "undo"   // two services with one name
            eq("ids $x", c.getString("want") + " " + c.getString("why"), want.getString("do") + " " + want.getString("why"))
            same("ids $x in Rust", want, if (undo) SettingsRules.undo(x) else SettingsRules.decide(x)); same("ids $x in Kotlin", want, if (undo) SettingsRules.undoKt(x) else SettingsRules.decideKt(x)) }
        each(fx.getJSONArray("address")) { c -> val b = c.getString("base"); val want = if (c.getString("want").isEmpty()) "X" else "X at " + c.getString("want")   // (seen through its name, as he sees it)
            eq("address $b in Kotlin", c.getString("want"), SettingsRules.addressKt(b)); eq("address $b in Rust", want, SettingsRules.labels(listOf("X" to b, "X" to "https://other.example"))[0]) }
        fx.getJSONArray("labels").let { a -> for (i in 0 until a.length()) { val c = a.getJSONObject(i); val l = c.getJSONObject("x").getJSONArray("list"); val want = RustCore.strings(c.getJSONArray("want"))
            val list = (0 until l.length()).map { l.getJSONObject(it).let { p -> p.getString("name") to p.getString("base") } }
            eq("labels $l in Rust", want, SettingsRules.labels(list)); eq("labels $l in Kotlin", want, SettingsRules.labelsKt(list)) } }
        each(fx.getJSONArray("find")) { c ->
            val w = c.getString("words"); val d = c.getString("device"); val want = RustCore.strings(c.getJSONArray("out"))
            eq("find $w $d in Rust", want, SettingsRules.find(w, d)); eq("find $w $d in Kotlin", want, SettingsRules.findKt(w, d))
        }
        each(fx.getJSONArray("own")) { c -> eq("own ${c.getString("text")}", c.getString("out"), SettingsRules.ownWords(c.getString("text"))) }
        each(fx.getJSONArray("decide")) { c -> val x = c.getJSONObject("x"); val want = c.getJSONObject("out")
            same("decide $x in Rust", want, SettingsRules.decide(x)); same("decide $x in Kotlin", want, SettingsRules.decideKt(x)) }
        each(fx.getJSONArray("undo")) { c -> val x = c.getJSONObject("x"); val want = c.getJSONObject("out")
            same("undo $x in Rust", want, SettingsRules.undo(x)); same("undo $x in Kotlin", want, SettingsRules.undoKt(x)) }
        each(fx.getJSONArray("describe")) { c -> val x = c.getJSONObject("x")
            eq("describe $x in Rust", c.getString("out"), SettingsRules.describe(x)); eq("describe $x in Kotlin", c.getString("out"), SettingsRules.describeKt(x)) }
        assertTrue(failed.take(20).joinToString("\n"), failed.isEmpty())
        assertEquals("Rust calls that fell back to Kotlin", 0, RustCore.fallbacks.get())
        assertTrue("the Rust core answered", RustCore.enabled)
    }

    @Test fun thePhoneReachesWhatTheListAllowsAndNothingElse() = assertEquals(SettingsRules.idsOn("phone").toSortedSet(), Self.ids.toSortedSet())
}
