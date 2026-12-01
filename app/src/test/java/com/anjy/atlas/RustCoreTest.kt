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
 * way the app will call it: every consent and userSaid case in tools/bots2-fixtures.json gives the recorded answer,
 * and the same answer as the phone's own Crew.kt. Phase 0 of the rewrite: the app itself doesn't use the core yet.
 */
class RustCoreTest {
    private val fx: JSONObject by lazy {
        var dir: File? = File(System.getProperty("user.dir") ?: ".").absoluteFile
        while (dir != null && !File(dir, "tools/bots2-fixtures.json").exists()) dir = dir.parentFile
        JSONObject(File(dir!!, "tools/bots2-fixtures.json").readText())
    }
    private fun cases(k: String): List<JSONObject> = fx.getJSONArray(k).let { a -> List(a.length()) { a.getJSONObject(it) } }

    @Test
    fun theCoreLoads() {
        assertTrue(coreVersion().isNotEmpty())
    }

    @Test
    fun consentMatchesTheFixturesAndCrewKt() {
        val all = cases("consent")
        val diffs = mutableListOf<String>()
        for (c in all) {
            val text = c.getString("text")
            val want = c.getJSONObject("out")
            val rust = rustConsent(text)
            val kotlin = Crew.consent(text)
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
            assertEquals("Crew.kt and Rust disagree on ${JSONObject.quote(text)}", Crew.userSaid(text), rust)
        }
    }
}
