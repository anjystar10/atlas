package com.anjy.atlas

import com.anjy.atlas.core.AtlasException
import com.anjy.atlas.core.AtlasState
import com.anjy.atlas.core.Engine
import com.anjy.atlas.core.Task
import org.json.JSONArray
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import java.time.LocalDateTime
import java.time.ZoneId
import java.util.Random

/** What a reminder does (rust/crates/atlas-rules/src/remind.rs): the Kotlin behind it says the same for any reminder, so nothing changes the day it has to step in. */
class RemindRulesTest {
    private val now = LocalDateTime.parse("2026-12-28T08:00:00").atZone(ZoneId.of("Africa/Lagos")).toInstant().toEpochMilli(); private val day = 24 * 60 * Engine.MIN
    private var zone = Engine.zone
    @Before fun on() { RustCore.forceKotlin = false; RustCore.fallbacks.set(0); zone = Engine.zone }
    @After fun off() { RustCore.forceKotlin = false; Engine.zone = zone }

    /** Everything kept, but the log's own ids, which are new each time. */
    private fun all(s: AtlasState): String { val o = Store.toJson(s); val l = o.getJSONArray("log"); for (i in 0 until l.length()) l.getJSONObject(i).remove("id"); return ApprovalId.canonical(o) }
    private fun <T> inKotlin(f: () -> T): T { RustCore.forceKotlin = true; try { return f() } finally { RustCore.forceKotlin = false } }

    @Test fun bothSayTheSameForAnyReminder() {
        val r = Random(20270102); fun <T> pick(vararg x: T) = x[r.nextInt(x.size)]
        fun time(): Long? = pick(null, now, now + (r.nextInt(400) - 200) * 17 * Engine.MIN, now - day * r.nextInt(40), now + r.nextInt(60_000))
        var steps = 0
        for (round in 1..250) {
            Engine.zone = ZoneId.of(pick("Africa/Lagos", "Europe/London", "America/New_York"))
            val a = AtlasState("d1")
            for (i in 0..r.nextInt(5)) { val at = time(); val rep = if (at == null) "none" else pick("none", "daily", "weekdays", "weekly")
                a.tasks.add(Task("t$i", pick("Gym", "Pill", "Ẹ 😀"), startAt = at, recurrence = rep, status = pick("planned", "planned", "active", "awaiting", "done", "skipped", "blocked"), durationMin = pick(5, 30, 720), createdAt = now - day,
                    seriesId = pick(null, null, "t0", "t1"), seriesAt = if (rep == "none") null else pick(at, time()), remindedAt = pick(null, null, now - day))) }
            val b = Store.fromJson(Store.toJson(a)); assertEquals(all(a), all(b))
            for (step in 1..6) {
                val id = "t${r.nextInt(5)}"; val at = time(); val t = now + step * Engine.MIN; val title = pick("New", " x ", " "); val rep = pick("none", "daily", "weekly", "x"); val min = pick(null, 0, 3, 45, 9999); val kind = pick("done", "skipped", "delay", "unblock", "progress", "blocked", "x")
                val before = a.tasks.filter { r.nextInt(4) == 0 }.associate { "${it.startAt}:${it.id}" to now - r.nextInt(3) * day }; val what = r.nextInt(5)
                fun go(s: AtlasState): String = try { when (what) {
                    0 -> Engine.create(s, title, t, at, min, "n", "high", rep, null, "new$step").id
                    1 -> Engine.update(s, id, title, t, at, min, "m", "normal", rep).id
                    2 -> Engine.cancel(s, id, t).id
                    3 -> Engine.respond(s, id, kind, t, min, at, " ill ").let { "${it.first.id} ${it.second?.id}" }
                    else -> Engine.due(s, t, before).let { d -> "${d.rung.map { it.id }} ${d.ring.map { it.id }} ${d.next}" }
                } } catch (e: AtlasException) { "no: ${e.message}" }
                val rust = go(a); val kotlin = inKotlin { go(b) }
                assertEquals("round $round, step $step: $what $id $kind $at", kotlin, rust); assertEquals("round $round, step $step: $what $id $kind $at", all(b), all(a)); steps++
            }
        }
        assertEquals(1500, steps); assertEquals("every answer came from Rust", 0, RustCore.fallbacks.get())
    }

    /** The record as it's saved and synced is the one Rust gets and gives back. */
    @Test fun theRecordKeepsEveryField() {
        val s = AtlasState("d1"); val t = Engine.create(s, "Gym", now, now, 30, "n", "high", "daily", null, "a"); val saved = Store.toJson(s).getJSONArray("tasks").getJSONObject(0)
        assertEquals(21, saved.length()); assertEquals(t, Engine.find(s, "a")); assertEquals("the same one, changed where it stands", t, Engine.update(s, "a", "Swim", now, now, 30, "n", "high", "daily")); assertEquals("Swim", t.title)
        assertEquals(1, JSONArray(Store.toJson(s).getJSONArray("tasks").toString()).length()); assertTrue(JSONObject(saved.toString()).isNull("completedAt"))
    }
}
