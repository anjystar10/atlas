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

    @Synchronized fun add(part: String) { since(); write(mapOf("n_$part" to (count(part) + 1).toString(), "last_$part" to now().toString())) }
    @Synchronized fun count(part: String): Int = read("n_$part")?.toIntOrNull() ?: 0
    /** When the old code last stepped in for [part], or null. */
    @Synchronized fun last(part: String): Long? = read("last_$part")?.toLongOrNull()

    companion object {
        fun day(ms: Long, zone: ZoneId = ZoneId.systemDefault()): String = DateTimeFormatter.ofPattern("d MMM yyyy", Locale.ENGLISH).format(Instant.ofEpochMilli(ms).atZone(zone))
    }
}
