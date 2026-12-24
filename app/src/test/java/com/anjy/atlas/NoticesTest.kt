package com.anjy.atlas

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** No two notifications, and no two buttons on them, may share a number (Notices.kt says why). These read the app's source. */
class NoticesTest {
    private val src = File("src/main/java").walk().filter { it.extension == "kt" }.associate { it.name to it.readText() }

    /** Every fixed notification number in the app, and whose it is: from Notices, or kept in a file of its own. */
    private fun fixed(): List<Pair<Int, String>> {
        val own = src.flatMap { (f, t) ->
            Regex("const val (\\w+) = ([\\d_]+)").findAll(t).filter { m -> Regex("(\\.notify|startForeground|\\bpost)\\((\\w+, )?${m.groupValues[1]}\\b").containsMatchIn(t) }
                .map { it.groupValues[2].replace("_", "").toInt() to "$f ${it.groupValues[1]}" }.toList()
        }
        val list = src["Notices.kt"]?.let { t -> Regex("([A-Z_]+)\\((?:\"[^\"]+\", )?([\\d_]+)[,)]").findAll(t.substringAfter("enum class One").substringBefore("enum class Tap(")).map { it.groupValues[2].replace("_", "").toInt() to "Notices ${it.groupValues[1]}" }.toList() }
        return own + list.orEmpty()
    }
    @Test fun noTwoNotificationsShareANumber() {
        val all = fixed(); assertTrue("the scan sees them: $all", all.size >= 7)
        assertEquals(emptyMap<Int, List<Pair<Int, String>>>(), all.groupBy { it.first }.filterValues { it.size > 1 })
    }
    @Test fun noNumberIsWorkedOutFromAnId() {
        // two ids can give the same one, and then one card or button is the other's
        val bad = Regex("(notify|cancel|nid|notifId|getActivity|getBroadcast)\\([^\\n]*(hashCode\\(\\)|% 50)|val id = 5\\d\\d\\d \\+")
        assertEquals(emptyList<String>(), src.filterKeys { it != "Notices.kt" }.flatMap { (f, t) -> t.lines().filter { bad.containsMatchIn(it) }.map { "$f: ${it.trim().take(120)}" } })
    }
    @Test fun nothingIsMadeOutsideNotices() {
        val others = src.filterKeys { it != "Notices.kt" }
        // the alarms keep their own numbers through an update (EraseRulesTest holds them), and Erase looks them up
        assertEquals(mapOf("Reminders.kt" to 1, "BotExtras.kt" to 1, "HearKept.kt" to 1, "Erase.kt" to 1), others.mapValues { (_, t) -> Regex("PendingIntent\\.get(Activity|Activities|Service|ForegroundService|Broadcast)\\(").findAll(t).count() }.filterValues { it > 0 })
        assertEquals(emptyList<String>(), others.flatMap { (f, t) -> Regex("\\bstartForeground\\((?!Notices\\.One\\.\\w+\\.id,)[^\\n]*").findAll(t).map { "$f: ${it.value.take(90)}" }.toList() })
        assertEquals(listOf("Erase.kt"), others.filterValues { Regex("(nm|NotificationManager::class\\.java\\))\\??\\.notify\\(").containsMatchIn(it) }.keys.toList())
        assertEquals(emptyList<String>(), others.filterValues { Regex("(nm|NotificationManager::class\\.java\\))\\??\\.cancel\\(").containsMatchIn(it) }.keys.toList())
    }
    @Test fun everyNumberIsItsOwn() {
        val cards = Notices.One.entries.map { it.id } + Notices.Each.entries.map { it.id }; assertEquals(cards.size, cards.toSet().size)
        assertEquals(Notices.Each.entries.size, Notices.Each.entries.map { it.tag }.toSet().size)
        val taps = Notices.Tap.entries.map { it.code } + Notices.TapEach.entries.map { it.code } + Notices.ALARMS; assertEquals(taps.size, taps.toSet().size)
        assertTrue(src.getValue("Reminders.kt").contains("PendingIntent.getBroadcast(ctx, 0,")); assertTrue(src.getValue("BotExtras.kt").contains("PendingIntent.getBroadcast(app, 77,"))
        // each is used in one place only, so nothing else can take it over
        val others = src.filterKeys { it != "Notices.kt" }.values.joinToString("\n")
        for (t in Notices.Tap.entries.map { "Tap.$it" } + Notices.TapEach.entries.map { "TapEach.$it" }) assertEquals(t, 1, Regex("Notices\\.$t\\b").findAll(others).count())
        for (e in Notices.Each.entries) assertTrue("$e", others.contains("Notices.Each.$e"))
        for (o in Notices.One.entries) assertEquals("$o in one file", 1, src.filterKeys { it != "Notices.kt" }.values.count { Regex("(show\\(\\w+, |startForeground\\(|notify\\()Notices\\.One\\.$o\\b").containsMatchIn(it) })
    }
    @Test fun idsThatLookAlikeStayApart() {
        assertEquals("the two Java can't tell apart by number", "Aa".hashCode(), "BB".hashCode())
        for (e in Notices.Each.entries) assertTrue(e.tagOf("Aa") != e.tagOf("BB"))
        // a card 0.12.5 left goes with its new one, but never one of today's: a bot's old number could be the update's
        val id = generateSequence(0) { it + 1 }.map { "bot-$it" }.first { 5100 + (it.hashCode() and 0xFFF) == Notices.One.UPDATE.id }
        assertEquals(null, Notices.oldNumber(Notices.Each.BOT, id)); assertEquals("Aa".hashCode(), Notices.oldNumber(Notices.Each.REMINDER, "Aa")); assertEquals(null, Notices.oldNumber(Notices.Each.UNDO, "Aa"))
    }
    @Test fun anAnswerIsForTheRequestItsCardShowed() {
        // Android tells two buttons apart by the identifier, never by what they carry
        val n = src.getValue("Notices.kt"); assertEquals(2, Regex("tap: TapEach, key: String, i: Intent\\): PendingIntent = PendingIntent\\.get\\w+\\(ctx, tap\\.code, Intent\\(i\\)\\.setIdentifier\\(key\\), FLAGS\\)").findAll(n).count())
        for ((f, line) in listOf(
            "Bots.kt" to "Notices.TapEach.BOT_ANSWER, j.id + \" \" + shown,", "LinkTasks.kt" to "Notices.TapEach.LAPTOP_ANSWER, \"\$tid \${shown ?: \"\"}\",", "Remote.kt" to "Notices.TapEach.CONTROL_ANSWER, \"\$sid \$from\",",
            "Remote.kt" to "asking[sid]?.takeIf { it.optString(\"from\") == from } ?: return", "Remote.kt" to "if (!asking.remove(sid, m)) return", "Autonomy.kt" to "act(ctx, ACTION_APPROVE_ALL, it.joinToString(), refs = it)", "Autonomy.kt" to "act(ctx, ACTION_ALWAYS, kind, kind)",
            "ScreenGate.kt" to "Notices.TapEach.SCREEN_ANSWER, ask,", "ScreenGate.kt" to "if (of == ask) { d.complete(ok); answer = null }",
        )) assertTrue("$f: $line", src.getValue(f).contains(line))
    }
}
