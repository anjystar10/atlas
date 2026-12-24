package com.anjy.atlas

import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale

/**
 * How often the old Kotlin code stepped in for each part that runs in Rust, kept across restarts, with the day counting
 * began. The old code may only be deleted after two weeks without a single fallback (rewrite phase 8), and a count that
 * starts again with every start of Atlas can't show that.
 *
 * [read] and [write] are a small settings file on the phone (SharedPreferences "rust_counts"); a map in the tests.
 */
internal class FallbackCounts(private val read: (String) -> String?, private val write: (Map<String, String>) -> Unit, private val now: () -> Long) {
    /** When counting began: the first time anything asked. */
    @Synchronized fun since(): Long = read("since")?.toLongOrNull() ?: now().also { write(mapOf("since" to it.toString())) }

    /**
     * Atlas started, with the new engine switched on or not. After a time on the old code there is nothing to show for the
     * days before: counting starts again, from zero and from today, with the first start that has it on (R19-R3).
     */
    @Synchronized fun started(on: Boolean) {
        if (!on) write(mapOf("was_off" to "yes"))
        else if (read("was_off") == "yes") write(mapOf("was_off" to "", "since" to now().toString()) + PARTS.flatMap { listOf("n_$it" to "0", "last_$it" to "") })
        since()
    }

    /**
     * The same for a part with its own switch (the brain, which is off until he turns it on): its count starts from zero on
     * the first start that has it on. Returns that day, or null while it's off.
     */
    @Synchronized fun startedPart(part: String, on: Boolean): Long? {
        val began = read("since_$part")?.toLongOrNull()
        if (!on) { if (began != null) write(mapOf("since_$part" to "")); return null }
        return began ?: now().also { write(mapOf("since_$part" to it.toString(), "n_$part" to "0", "last_$part" to "")) }
    }

    @Synchronized fun add(part: String) { since(); write(mapOf("n_$part" to (count(part) + 1).toString(), "last_$part" to now().toString())) }
    @Synchronized fun count(part: String): Int = read("n_$part")?.toIntOrNull() ?: 0
    /** When the old code last stepped in for [part], or null. */
    @Synchronized fun last(part: String): Long? = read("last_$part")?.toLongOrNull()

    companion object {
        private val PARTS = listOf("rules", "store", "sync", "link", "voice")
        fun day(ms: Long, zone: ZoneId = ZoneId.systemDefault()): String = DateTimeFormatter.ofPattern("d MMM yyyy", Locale.ENGLISH).format(Instant.ofEpochMilli(ms).atZone(zone))
    }
}
