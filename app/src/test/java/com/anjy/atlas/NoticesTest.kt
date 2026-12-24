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
}
