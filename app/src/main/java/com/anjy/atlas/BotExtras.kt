package com.anjy.atlas

import android.app.AlarmManager
import android.app.PendingIntent
import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.util.Log
import org.json.JSONArray
import org.json.JSONObject
import java.time.Instant
import java.time.LocalDate
import java.time.LocalDateTime
import java.time.ZoneId
import java.util.UUID

/**
 * Atlas Bot's extras on the phone: skills (how the user likes a kind of job done), routines (bots on a schedule),
 * specialist bots (a small team bots hand parts to), and the approval rules (ask / always / never per kind of action,
 * plus standing rules in the user's words). The same rules and the same saved shape as the PC (desktop/renderer/botx.js),
 * and synced between them (kinds "skill", "routine", "specialist", "botpolicy").
 *
 * [Rules] is pure (tested on the JVM); the store and the routine clock below it need Android.
 */
object BotExtras {
    private const val TAG = "AtlasBotx"

    // ================================================================ the rules (pure)

    object Rules {
        class Category(val id: String, val label: String)
        val CATEGORIES = listOf(
            Category("message", "Send a message or email"),
            Category("publish", "Publish or post something"),
            Category("purchase", "Buy or pay"),
            Category("delete", "Delete or overwrite"),
            Category("account", "Change an account, permission or security setting"),
            Category("terms", "Accept terms or sign up"),
            Category("command", "Run a command that changes things"),
            Category("screen", "Use your screen to work in an app"),   // >>> background first (ScreenGate.kt)
            Category("other", "Anything else that needs an OK"),
        )
        val CATEGORY_IDS = CATEGORIES.map { it.id }
        fun label(id: String?) = (CATEGORIES.firstOrNull { it.id == id } ?: CATEGORIES.last()).label

        private fun rx(p: String) = Regex(p, RegexOption.IGNORE_CASE)
        private val purchase = rx("\\b(buy|purchase|pay|payment|checkout|check out|order|subscribe|donate|transfer money|book(ing)?|ticket)\\b")
        private val delete = rx("\\b(delete|remove|erase|wipe|overwrite|discard|clear|uninstall|trash|empty)\\b")
        private val account = rx("\\b(password|permission|security|account setting|settings|two[- ]factor|2fa|log ?out|sign ?out|privacy|role|access)\\b")
        private val terms = rx("\\b(accept|agree|terms|sign ?up|register|create an account|consent)\\b")
        private val publish = rx("\\b(post|publish|tweet|share publicly|upload|comment|reply publicly|go live)\\b")
        private val message = rx("\\b(send|email|e-mail|message|text|sms|whatsapp|dm|call|invite|reply|forward)\\b")
        private val command = rx("\\b(command|script|install|run)\\b")

        /** The kind of risky action a described action is, from its wording (same order as the PC). */
        fun guessCategory(text: String?): String =
            RustCore.rule("approvals.guess", RustCore.args("text" to (text ?: "")), { RustCore.str(it)!! }) { guessCategoryKt(text) }
        internal fun guessCategoryKt(text: String?): String {
            val t = text ?: ""
            return when {
                purchase.containsMatchIn(t) -> "purchase"
                delete.containsMatchIn(t) -> "delete"
                account.containsMatchIn(t) -> "account"
                terms.containsMatchIn(t) -> "terms"
                publish.containsMatchIn(t) -> "publish"
                message.containsMatchIn(t) -> "message"
                command.containsMatchIn(t) -> "command"
                else -> "other"
            }
        }
        /** From the tool when the wording says nothing. */
        /**
         * The kind of an MCP tool (mcp__server__tool) or web API call (call_api), from the tool's own name or the method
         * and path, so the user's ask / always / never choices cover them too; null when it isn't one. (PC: botx.js.)
         */
        fun connectionCategory(tool: String?, args: JSONObject?): String? = RustCore.rule("approvals.connection",
            RustCore.args("tool" to (tool ?: ""), "args" to (args ?: JSONObject())), { RustCore.str(it) }) { connectionCategoryKt(tool, args) }
        internal fun connectionCategoryKt(tool: String?, args: JSONObject?): String? {
            if (tool == McpWire.CALL_API) {
                if (args?.optString("method").orEmpty().uppercase() == "DELETE") return "delete"
                val words = args?.optString("path").orEmpty().replace(Regex("[/_.?=&-]+"), " ")
                return guessCategoryKt(words + " " + words.replace(Regex("(\\w{3,})s\\b"), "$1")).let { if (it == "command") "other" else it }
            }
            if (tool == null || !tool.startsWith("mcp__")) return null
            return guessCategoryKt(tool.split("__").drop(2).joinToString(" ").replace(Regex("_+"), " ")).let { if (it == "command") "other" else it }
        }
        fun categoryFor(tool: String?, args: JSONObject?): String = RustCore.rule("approvals.categoryFor",
            RustCore.args("tool" to (tool ?: ""), "args" to (args ?: JSONObject())), { JSONObject(it).getString("category") }) { categoryForKt(tool, args) }
        internal fun categoryForKt(tool: String?, args: JSONObject?): String = when (tool) {
            "run_command" -> "command"
            "write_file", "forget", "update_reminder", "calendar_change", "email_delete" -> "delete"
            "email_send", "reply_message", "send_sms" -> "message"   // >>> email; background first (Messages.kt)
            "open_link" -> "message"
            "press_keys", "type_text", "tap", "click", "long_press" -> guessCategoryKt(args?.optString("label") ?: args?.optString("text")).let { if (it == "other") "message" else it }
            else -> "other"
        }
        fun categoryOf(tool: String?, args: JSONObject?, what: String): String = RustCore.rule("approvals.categoryOf",
            RustCore.args("tool" to tool, "args" to (args ?: JSONObject()), "what" to what), { RustCore.str(it)!! }) { categoryOfKt(tool, args, what) }
        internal fun categoryOfKt(tool: String?, args: JSONObject?, what: String): String {
            if (tool == "browser_fill_login") return "account"   // a saved sign-in (vault): always the account kind, whatever the site is called
            connectionCategoryKt(tool, args)?.let { return it }   // connections: MCP tools and web API calls
            val g = guessCategoryKt(what)
            return if (g != "other" || tool == null) g else categoryForKt(tool, args)
        }
        /** "ask" (the default), "allow" or "deny". */
        fun modeFor(policy: JSONObject, category: String): String =
            RustCore.rule("approvals.modeFor", RustCore.args("policy" to policy, "category" to category), { RustCore.str(it)!! }) { modeForKt(policy, category) }
        internal fun modeForKt(policy: JSONObject, category: String): String =
            policy.optJSONObject("modes")?.optString(category)?.takeIf { it == "allow" || it == "deny" } ?: "ask"

        // ---- routines: schedules in plain words

        const val MIN_INTERVAL_MIN = 5
        const val MAX_ROUTINES = 50
        private val DAY_NAMES = listOf("monday", "tuesday", "wednesday", "thursday", "friday", "saturday", "sunday")
        private val DAY_SHORT = listOf("Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun")
        private val PARTS = linkedMapOf("morning" to "08:00", "noon" to "12:00", "midday" to "12:00", "afternoon" to "14:00", "evening" to "18:00", "night" to "21:00", "tonight" to "21:00", "midnight" to "00:00")
        private fun pad(n: Int) = n.toString().padStart(2, '0')

        private fun timeIn(t: String): String? {
            val m = Regex("\\b(?:at\\s+)?(\\d{1,2})[:.](\\d{2})\\s*(am|pm)?\\b").find(t)
                ?: Regex("\\b(?:at\\s+)?(\\d{1,2})()\\s*(am|pm)\\b").find(t)
                ?: Regex("\\bat\\s+(\\d{1,2})()()\\b").find(t)
            if (m != null) {
                var hh = m.groupValues[1].toInt(); val mm = m.groupValues[2].ifEmpty { "0" }.toInt()
                val ap = m.groupValues[3]
                if (ap == "pm" && hh < 12) hh += 12
                if (ap == "am" && hh == 12) hh = 0
                if (hh > 23 || mm > 59) return null
                return "${pad(hh)}:${pad(mm)}"
            }
            for ((w, v) in PARTS) if (Regex("\\b$w\\b").containsMatchIn(t)) return v
            return null
        }

        /** {kind:"interval", everyMin} | {kind:"daily", time, days:[1..7]} | {kind:"monthly", day, time}; null: not a schedule; {error}: not allowed. */
        fun parseSchedule(text: String?, nowMs: Long = System.currentTimeMillis(), zone: ZoneId = ZoneId.systemDefault()): JSONObject? =
            RustCore.rule("schedule.parse", RustCore.args("text" to (text ?: ""), "now" to nowMs, "tz" to zone.id), { RustCore.obj(it) }) { parseScheduleKt(text, nowMs, zone) }
        internal fun parseScheduleKt(text: String?, nowMs: Long = System.currentTimeMillis(), zone: ZoneId = ZoneId.systemDefault()): JSONObject? {
            val t = " " + (text ?: "").lowercase().replace(Regex("[,;]"), " ").replace(Regex("\\s+"), " ").trim() + " "
            if (t.isBlank()) return null
            var m = Regex("\\b(?:every|each)\\s+(\\d+)\\s*(minutes?|mins?|hours?|hrs?)\\b").find(t)
            if (m != null || Regex("\\bhourly\\b|\\bevery hour\\b|\\beach hour\\b").containsMatchIn(t) || Regex("\\bevery half[- ]hour\\b|\\bevery half an hour\\b").containsMatchIn(t)) {
                val every = if (m != null) m.groupValues[1].toInt() * (if (m.groupValues[2].startsWith("h")) 60 else 1) else if (t.contains("half")) 30 else 60
                if (every < MIN_INTERVAL_MIN) return JSONObject().put("error", "Routines can run every $MIN_INTERVAL_MIN minutes at most.")
                if (every > 7 * 24 * 60) return JSONObject().put("error", "For something that rare, name the day instead (like \"every Monday at 9am\").")
                return JSONObject().put("kind", "interval").put("everyMin", every)
            }
            if (Regex("\\b(every|each) month\\b|\\bmonthly\\b").containsMatchIn(t)) {
                m = Regex("\\bon the (\\d{1,2})(?:st|nd|rd|th)?\\b|\\b(\\d{1,2})(?:st|nd|rd|th)\\b").find(t)
                val day = m?.let { (it.groupValues[1].ifEmpty { it.groupValues[2] }).toInt() } ?: 1
                if (day < 1 || day > 31) return null
                val rest = if (m != null) t.replaceFirst(m.value, " ") else t
                return JSONObject().put("kind", "monthly").put("day", day).put("time", timeIn(rest) ?: "09:00")
            }
            val days = sortedSetOf<Int>()
            if (Regex("\\bweekdays?\\b|\\bwork ?days?\\b").containsMatchIn(t)) days.addAll(1..5)
            if (Regex("\\bweekends?\\b").containsMatchIn(t)) days.addAll(6..7)
            DAY_NAMES.forEachIndexed { i, n -> if (Regex("\\b($n|${n.take(3)}|${n.take(4)})s?\\b").containsMatchIn(t)) days.add(i + 1) }
            val everyDay = Regex("\\b(every|each) (day|morning|evening|night|afternoon)\\b|\\bdaily\\b|\\bevery ?day\\b").containsMatchIn(t)
            val weekly = Regex("\\bweekly\\b|\\b(every|each) week\\b").containsMatchIn(t)
            if (days.isEmpty() && !everyDay && !weekly) return null
            if (days.isNotEmpty() && !Regex("\\b(every|each|weekly|on|weekdays?|weekends?)\\b").containsMatchIn(t) && DAY_NAMES.none { Regex("\\b${it}s\\b").containsMatchIn(t) }) return null
            if (days.isEmpty() && weekly) days.add(Instant.ofEpochMilli(nowMs).atZone(zone).dayOfWeek.value)
            return JSONObject().put("kind", "daily").put("time", timeIn(t) ?: "09:00").put("days", JSONArray(if (days.isNotEmpty() && days.size < 7) days.toList() else emptyList<Int>()))
        }

        fun describeSchedule(s: JSONObject?): String =
            RustCore.rule("schedule.describe", RustCore.args("s" to s), { RustCore.str(it)!! }) { describeScheduleKt(s) }
        // What a schedule's fields mean when missing or unreadable (a model or a sync can send any): the same in nextRun
        // and its description, so it runs when it says (botx.js has the same rule)
        private fun everyOf(s: JSONObject) = maxOf(MIN_INTERVAL_MIN, s.optInt("everyMin"))
        private fun dayOfMonth(s: JSONObject) = s.optInt("day", 1).let { if (it == 0) 1 else it }.coerceIn(1, 31)
        private fun clockOf(s: JSONObject): Pair<Int, Int> = s.optString("time").ifEmpty { "09:00" }.split(":")
            .let { (it.getOrNull(0)?.toIntOrNull() ?: 9).coerceIn(0, 23) to (it.getOrNull(1)?.toIntOrNull() ?: 0).coerceIn(0, 59) }
        private fun hhmm(s: JSONObject) = clockOf(s).let { (h, m) -> pad(h) + ":" + pad(m) }

        internal fun describeScheduleKt(s: JSONObject?): String {
            if (s == null) return ""
            return when (s.optString("kind")) {
                "interval" -> everyOf(s).let { e -> if (e % 60 == 0) (if (e == 60) "Every hour" else "Every ${e / 60} hours") else "Every $e minutes" }
                "monthly" -> dayOfMonth(s).let { d ->
                    val suf = if (d % 10 == 1 && d != 11) "st" else if (d % 10 == 2 && d != 12) "nd" else if (d % 10 == 3 && d != 13) "rd" else "th"
                    "Every month on the $d$suf at ${hhmm(s)}"
                }
                else -> {
                    val d = s.optJSONArray("days")?.let { a -> List(a.length()) { a.optInt(it) } } ?: emptyList()
                    val which = when {
                        d.isEmpty() || d.size == 7 -> "Every day"
                        d == listOf(1, 2, 3, 4, 5) -> "Every weekday"
                        d == listOf(6, 7) -> "Every weekend"
                        else -> "Every " + d.joinToString(", ") { DAY_SHORT[it - 1] }
                    }
                    "$which at ${hhmm(s)}"
                }
            }
        }

        /** The next time [s] is due strictly after [after] (ms), in this device's time zone. */
        fun nextRun(s: JSONObject?, after: Long, zone: ZoneId = ZoneId.systemDefault()): Long = RustCore.rule("schedule.nextRun",
            RustCore.args("s" to s, "after" to after, "tz" to zone.id), { RustCore.value(it).let { v -> (v as Number).toLong() } }) { nextRunKt(s, after, zone) }
        internal fun nextRunKt(s: JSONObject?, after: Long, zone: ZoneId = ZoneId.systemDefault()): Long {
            if (s == null) return 0
            // on a fixed grid (not "N minutes after it was set"), so the phone and the laptop agree on each slot (botx.js)
            if (s.optString("kind") == "interval") { val p = everyOf(s) * 60_000L; return (Math.floorDiv(after, p) + 1) * p }
            val (hh, mm) = clockOf(s)   // a bad "time" from sync or a model must not throw in the alarm
            val a = Instant.ofEpochMilli(after).atZone(zone)
            if (s.optString("kind") == "monthly") {
                for (i in 0 until 14) {
                    val first = LocalDate.of(a.year, a.monthValue, 1).plusMonths(i.toLong())
                    val day = minOf(dayOfMonth(s), first.lengthOfMonth())
                    val t = LocalDateTime.of(first.withDayOfMonth(day), java.time.LocalTime.of(hh, mm)).atZone(zone).toInstant().toEpochMilli()
                    if (t > after) return t
                }
                return 0
            }
            val days = s.optJSONArray("days")?.let { arr -> List(arr.length()) { arr.optInt(it) } } ?: emptyList()
            for (i in 0 until 9) {
                val d = a.toLocalDate().plusDays(i.toLong())
                val t = LocalDateTime.of(d, java.time.LocalTime.of(hh, mm)).atZone(zone).toInstant().toEpochMilli()
                if (t > after && (days.isEmpty() || d.dayOfWeek.value in days)) return t
            }
            return 0
        }

        // ---- skills

        private fun clip(s: String?, n: Int) = (s ?: "").trim().take(n)
        fun cleanSkill(x: JSONObject, now: Long, id: String): JSONObject = JSONObject()
            .put("id", x.optString("id").ifEmpty { id }).put("name", clip(x.optString("name"), 60).ifEmpty { "Untitled skill" })
            .put("when", clip(x.optString("when"), 300)).put("inputs", clip(x.optString("inputs"), 400)).put("steps", clip(x.optString("steps"), 3000))
            .put("checks", clip(x.optString("checks"), 600)).put("output", clip(x.optString("output"), 600)).put("permissions", clip(x.optString("permissions"), 400))
            .put("updatedAt", now)
        fun skillsIndex(skills: List<JSONObject>): String =
            if (skills.isEmpty()) "" else "Skills the user has taught you (load one with use_skill before doing that kind of job, and follow it):\n" +
                skills.take(40).joinToString("\n") { "- ${it.optString("name")}: ${it.optString("when").ifEmpty { "no description" }}" }
        fun skillText(s: JSONObject): String {
            fun part(title: String, k: String) = s.optString(k).let { if (it.isNotEmpty()) "\n$title:\n$it\n" else "" }
            return "Skill: ${s.optString("name")}\n" + part("When to use it", "when") + part("What you need first", "inputs") + part("Steps", "steps") +
                part("Checks before finishing", "checks") + part("What the result should look like", "output") + part("Needs the user's OK", "permissions")
        }
        fun findByName(list: List<JSONObject>, name: String?): JSONObject? {
            val n = (name ?: "").trim().lowercase(); if (n.isEmpty()) return null
            return list.firstOrNull { it.optString("name").lowercase() == n } ?: list.firstOrNull { it.optString("id") == name }
                ?: list.firstOrNull { val x = it.optString("name").lowercase(); x.contains(n) || n.contains(x) }
        }
        /** A first draft of a skill from a finished job's journal, for the user to review. */
        fun draftSkill(j: BotJob): JSONObject {
            val plan = j.plan.map { it.text }.filter { it.isNotBlank() }
            val did = j.steps.filter { !Regex("^(Made a plan|Updated the plan|Waiting|You |Asked you|Switched to)").containsMatchIn(it) }
            val steps = (if (plan.isNotEmpty()) plan else did.take(12)).mapIndexed { i, s -> "${i + 1}. $s" }.joinToString("\n")
            val asked = j.steps.filter { Regex("^(You approved|Waiting for your OK): ").containsMatchIn(it) }.map { it.substringAfter(": ") }
            val heads = (j.report ?: "").lines().filter { Regex("^#{1,3}\\s").containsMatchIn(it) }.map { it.replace(Regex("^#+\\s*"), "") }.take(8)
            return JSONObject().put("name", clip(j.goal, 60)).put("when", clip("When asked to: ${j.goal}", 300)).put("inputs", clip(j.details, 400)).put("steps", steps)
                .put("checks", "Check the result does the whole job, and that every number and claim comes from something read or done.")
                .put("output", if (heads.isNotEmpty()) "A report in neat Markdown with these sections: " + heads.joinToString("; ") else "A short report in neat Markdown.")
                .put("permissions", asked.distinct().take(6).joinToString("\n"))
        }

        // ---- specialist bots

        class Group(val id: String, val label: String, val tools: Set<String>)
        val TOOL_GROUPS = listOf(
            Group("web", "Search and read the web", setOf("web_search", "read_page")),
            Group("device", "Use this device (apps, files, screen)", setOf("open_app", "list_apps", "open_link", "open_path", "list_files", "read_file", "write_file", "run_command", "look_at_screen", "click",
                "type_text", "press_keys", "scroll", "read_screen", "tap", "swipe", "go_back", "go_home", "wait", "long_press", "press_key")),
            Group("log", "Your Log, reminders and memory", setOf("set_reminder", "update_reminder", "remember", "forget", "read_log")),
        )
        private val GROUPED = TOOL_GROUPS.flatMap { it.tools }.toSet()
        /** No groups chosen = everything; tools outside the groups are always allowed. */
        fun toolAllowed(sp: JSONObject?, tool: String): Boolean {
            val groups = sp?.optJSONArray("groups")?.let { a -> List(a.length()) { a.optString(it) } } ?: emptyList()
            if (sp == null || groups.isEmpty() || tool !in GROUPED) return true
            return TOOL_GROUPS.any { it.id in groups && tool in it.tools }
        }
        fun cleanSpecialist(x: JSONObject, now: Long, id: String): JSONObject {
            val groups = x.optJSONArray("groups")?.let { a -> List(a.length()) { a.optString(it) } }?.filter { g -> TOOL_GROUPS.any { it.id == g } } ?: emptyList()
            val notes = x.optJSONArray("notes")?.let { a -> List(a.length()) { clip(a.optString(it), 400) } }?.filter { it.isNotEmpty() }?.takeLast(40) ?: emptyList()
            // the v2 standing-bot shape (Crew.normalizeBot), like the PC's botx.cleanSpecialist: triggers, access, budget, icon,
            // home and state survive a save on the phone (they used to be dropped, which lost what the PC had set)
            val src = JSONObject(x.toString()).put("access", Crew.accessOf(x) ?: JSONObject.NULL).put("groups", JSONArray(groups)).put("updatedAt", now)
            val b = Crew.normalizeBot(src, now, x.optString("id").ifEmpty { id })
            return b.put("notes", JSONArray(notes))
        }
        val DEFAULT_SPECIALISTS = listOf(
            JSONObject().put("id", "sp-research").put("name", "Research Bot").put("role", "Finds things out and backs them with sources")
                .put("instructions", "Search widely, read the best primary sources, cross-check key facts in two places, and report with links. Say plainly what you could not verify.").put("groups", JSONArray(listOf("web"))),
            JSONObject().put("id", "sp-planner").put("name", "Planner Bot").put("role", "Turns goals into schedules and step-by-step plans")
                .put("instructions", "Break the goal into clear steps with realistic timings. Check the Log for what is already planned and avoid clashes. Offer to log reminders rather than logging many without being asked.").put("groups", JSONArray(listOf("web", "log"))),
            JSONObject().put("id", "sp-developer").put("name", "Developer Bot").put("role", "Programming, debugging and technical work")
                .put("instructions", "Read before you change. Prefer small, safe steps and check each one worked: code is not done until it has run and its tests pass. Building something new happens on the laptop, in a project. Explain technical findings in plain words.").put("groups", JSONArray()),
            JSONObject().put("id", "sp-finance").put("name", "Finance Bot").put("role", "Numbers, budgets, prices and comparisons")
                .put("instructions", "Show the figures and where each came from. Recheck every sum. Never move money or buy anything; lay out the options and let the user decide.").put("groups", JSONArray(listOf("web", "log"))),
        )
        /**
         * A built-in bot made again after botx.json was lost: what he had turned off for it, and its budget, can't be known, so
         * everything is off and its jobs wait (Crew.recordMissing) until he chooses what it may do, or its real settings come
         * from the PC. Undated, so those win. (R13-R9)
         */
        fun remadeBot(s: JSONObject): JSONObject = cleanSpecialist(JSONObject(s.toString()).put("v", 2).put("access", Crew.cleanAccess(JSONObject())), 0, s.optString("id")).put("remade", true).put("updatedAt", 0)
        /** [b], saved over [old]: a remade bot stays one until its access is changed. */
        fun stillRemade(old: JSONObject?, b: JSONObject): JSONObject {
            fun access(x: JSONObject) = Crew.cleanAccess(x.optJSONObject("access"))?.let { a -> (Crew.CAP_IDS + "other").map { a.optString(it) } }
            if (old != null && old.optBoolean("remade") && access(old) == access(b)) b.put("remade", true).put("updatedAt", 0) else b.remove("remade")
            return b
        }
        fun specialistPrompt(sp: JSONObject?): String {
            if (sp == null) return ""
            val role = sp.optString("role")
            var s = "\n\nYou are working as ${sp.optString("name")}${if (role.isNotEmpty()) " ($role)" else ""}, one of the user's specialist bots."
            sp.optString("instructions").takeIf { it.isNotEmpty() }?.let { s += "\nYour standing instructions: $it" }
            if (!Crew.allows(sp, "trade_order")) s += "\nYou can't place, change or cancel trading orders. If the job asks for one, don't look for another way and don't hand it to another bot: say in your report, in these words, \"${Crew.TRADING_OFF}\""
            val notes = sp.optJSONArray("notes")?.let { a -> List(a.length()) { a.optString(it) } } ?: emptyList()
            if (notes.isNotEmpty()) s += "\nYour own notes from earlier jobs (keep what's still true in mind; fix them with bot_remember / bot_forget):\n" + notes.joinToString("\n") { "- $it" }
            return s
        }
        fun teamIndex(list: List<JSONObject>): String =
            if (list.isEmpty()) "" else "Specialist bots you can hand part of the work to (delegate):\n" + list.joinToString("\n") { "- ${it.optString("name")}: ${it.optString("role").ifEmpty { "general helper" }}" }
        fun rulesPrompt(policy: JSONObject): String {
            val out = mutableListOf<String>()
            val rules = policy.optJSONArray("rules")?.let { a -> List(a.length()) { a.optString(it) } } ?: emptyList()
            if (rules.isNotEmpty()) out.add("The user's standing rules (always follow them):\n" + rules.joinToString("\n") { "- $it" })
            val never = CATEGORY_IDS.filter { modeFor(policy, it) == "deny" }
            if (never.isNotEmpty()) out.add("Never do these, the user has ruled them out: " + never.joinToString("; ") { label(it).lowercase() } + ".")
            return out.joinToString("\n")
        }
    }

    // ================================================================ the store (botx.json) and the routine clock

    private lateinit var app: Context
    private var loaded = false
    private val lock = Any()
    val skills = mutableListOf<JSONObject>()
    val routines = mutableListOf<JSONObject>()
    val specialists = mutableListOf<JSONObject>()
    var policy: JSONObject = emptyPolicy(); private set
    private var seeded = false
    private val listeners = mutableListOf<() -> Unit>()
    fun listen(l: () -> Unit) { synchronized(listeners) { if (l !in listeners) listeners.add(l) } }
    fun unlisten(l: () -> Unit) { synchronized(listeners) { listeners.remove(l) } }
    private val main = android.os.Handler(android.os.Looper.getMainLooper())
    private fun changed(local: Boolean) {
        if (local && ::app.isInitialized) Sync.syncSoon(app)
        main.post { synchronized(listeners) { listeners.toList() }.forEach { try { it() } catch (e: Exception) { Log.w(TAG, "listener", e) } } }
    }

    private fun emptyPolicy() = JSONObject().put("modes", JSONObject()).put("rules", JSONArray()).put("updatedAt", 0)
    // botx.json holds what bots may do without asking and their budgets (R13): what couldn't be read is never written
    // over. Until it can be, there are no bots, skills or routines, everything asks first, and nothing here syncs; a
    // damaged file is kept aside, and Atlas starts again asking before everything.
    private fun file() = SettingsFile(FilesDisk(app.filesDir), "botx.json", SettingsShape::bots)
    /** [at]: when it became the user's policy here (after damage: now, so the PC's older copy doesn't replace it). 0: only while the file can't be read. */
    private fun strictPolicy(at: Long) = emptyPolicy().put("level", "careful").put("updatedAt", at)
    /** botx.json can't be read now: nothing may be written. */
    @Volatile private var closed = false
    /** After botx.json was damaged: {aside, offered?} until the user has chosen again on this phone (a level, or the PC's choices). Saved with the rest, never synced. */
    @Volatile private var held: JSONObject? = null
    /** What the PC allows beyond the strict choices here (R13-R4), or null. Only his own tap ([useOffered]) makes it hold here. */
    fun offered(): JSONObject? = held?.optJSONObject("offered")
    /** That, to be shown as it is: one plain line for each thing it would allow. [key] names this offer and no other. */
    class Offer(val key: String, val lines: List<String>)
    fun offer(): Offer? = synchronized(lock) {
        val o = offered() ?: return null
        val lines = AutonomyRules.allowsMore(Autonomy.policyOf(o), Autonomy.policyOf(policy), rulesOf(o), rulesOf(policy),
            { id -> if (id in Rules.CATEGORY_IDS || id !in AutonomyRules.KINDS) Rules.label(id) else AutonomyRules.kindLabel(id) }, { id -> specialistById(id)?.optString("name") ?: "A bot" })
        if (lines.isEmpty()) null else Offer("$o|$lines", lines)
    }
    /** The user's own tap on the offer he was shown ([key]): it holds here too. False, with nothing changed, when it's another one by now. */
    fun useOffered(key: String): Boolean = synchronized(lock) {
        if (closed || offer()?.key != key) return false
        val o = offered() ?: return false
        editPolicy { p ->
            p.keys().asSequence().toList().forEach { p.remove(it) }
            for (src in listOf(emptyPolicy(), o)) for (k in src.keys()) p.put(k, src.get(k))
        }
        chosen(); true
    }
    /** The user chose for himself here: the strict start is over. */
    fun chosen() { if (held == null || closed) return; held = null; persist(); changed(false) }
    fun isClosed() = closed
    /** Me → Permissions, and the bots' page: why bots and permissions aren't what the user saved, or null. */
    fun notice(): String? = if (closed) "Atlas couldn't read your bots and permissions just now. They're kept as they are and tried again; until then Atlas asks before everything, and changes here aren't saved."
        else held?.optString("aside")?.let { "Your bots and permissions file was damaged and is kept aside ($it). Atlas asks before everything until you choose again here, and the built-in bots wait until you choose on each one's page what they may do." }

    /** Reads botx.json into memory. In [lock]. */
    private fun take() {
        val f = file(); val r = f.read()
        var unread = r.problem == SettingsFile.Problem.UNREAD
        if (r.problem == SettingsFile.Problem.DAMAGED) try { held = JSONObject().put("aside", f.keepAside()); Sync.forgetProgress(app) } catch (e: Exception) { unread = true }
        if (r.problem != null && !(unread && closed)) Log.w(TAG, "botx.json: ${r.problem} (${r.why}); kept as it is")
        closed = unread
        policy = if (r.problem != null) strictPolicy(if (unread) 0 else System.currentTimeMillis()) else emptyPolicy()
        if (unread) return
        skills.clear(); routines.clear(); specialists.clear()
        r.value?.let { raw ->
            val d = JSONObject(KeyEcho.cleanSaved(app, raw.toString(), only = "log"))   // a key an older Atlas let through
            skills.addAll(d.optJSONArray("skills").objs()); routines.addAll(d.optJSONArray("routines").objs()); specialists.addAll(d.optJSONArray("specialists").objs())
            policy = emptyPolicy().also { e -> d.optJSONObject("policy")?.let { p -> p.keys().forEach { k -> e.put(k, p.get(k)) } } }
            seeded = d.optBoolean("seeded"); held = d.optJSONObject("held")
        }
        if (!seeded) { seeded = true; Rules.DEFAULT_SPECIALISTS.forEach { s -> if (specialists.none { it.optString("id") == s.optString("id") }) specialists.add(if (held != null) Rules.remadeBot(s) else Rules.cleanSpecialist(s, 0, s.optString("id"))) } }
    }
    /** Tries the file again when it couldn't be read before. True: it's there now (or always was). */
    private fun recovered(): Boolean {
        if (!closed) return true
        synchronized(lock) { if (closed) take() }
        if (closed) return false
        persist(); schedule(); changed(false); return true
    }
    private fun deviceId() = try { Store.read(app) { it.deviceId } } catch (_: Exception) { "" }
    private fun uid() = UUID.randomUUID().toString()
    private fun JSONArray?.objs(): List<JSONObject> = if (this == null) emptyList() else List(length()) { optJSONObject(it) }.filterNotNull()

    /** Only for the finding: who uses this beside the test's own thread. */
    internal fun diag(what: String, always: Boolean = false) {
        val t = Thread.currentThread(); if (!always && t.name.startsWith("Test worker")) return
        val at = t.stackTrace.drop(3).filter { "atlas" in it.className }.take(9).joinToString(" < ") { "${it.fileName}:${it.lineNumber} ${it.methodName}" }
        try { java.io.File("build").mkdirs(); synchronized(diagLock) { java.io.File("build/measured.txt").appendText("DIAG ${System.currentTimeMillis()} [${t.name}] $what loaded=$loaded app=${if (::app.isInitialized) System.identityHashCode(app) else 0} skills=${skills.size} $at\n") } } catch (_: Throwable) {}
    }
    private val diagLock = Any()
    fun init(ctx: Context) {
        diag("init ctx=${System.identityHashCode(ctx.applicationContext)}")
        if (loaded) { recovered(); return }
        synchronized(lock) {
            if (loaded) return
            app = ctx.applicationContext
            loaded = true
            take(); persist()
        }
        for (kind in listOf("skill", "routine", "specialist", "botpolicy")) {
            Sync.register(kind, Sync.Kind(list = { _ -> synced(kind) }, apply = { _, id, rec -> if (!applySynced(kind, id, rec)) Sync.keptMine("$kind:$id") }, saved = { saved() }))
        }
        schedule()
    }

    /** The last save failed: what's here isn't on the disk. */
    @Volatile private var unsaved = false
    /** Everything here is on the disk when this returns (a save that failed is tried again); it throws when it isn't. */
    private fun saved() { if (unsaved) persist(); check(!unsaved) { "Atlas couldn't save your bots just now." } }
    private val then = AfterSave()
    /** He deleted it here: noted once that is saved, so it stays deleted even if sync's place is lost before the next sync (SY-R2). Call before [persist]. */
    private fun gone(kind: String, id: String) = then.add { if (::app.isInitialized) try { Sync.noteDeleted(app, kind, listOf(id)) } catch (e: Exception) { Log.w(TAG, "noting a deletion (${SecretStore.why(e)})") } }
    private fun persist() {
        diag("persist")
        if (closed) return   // it couldn't be read: never written over
        val (taken, d) = synchronized(lock) {
            then.take() to JSONObject().put("skills", JSONArray(skills)).put("routines", JSONArray(routines)).put("specialists", JSONArray(specialists)).put("policy", policy).put("seeded", seeded).also { o -> held?.let { h -> o.put("held", h) } }.toString()
        }
        val done = synchronized(this) {
            try { file().write(JSONObject(d)); unsaved = false; true } catch (e: Exception) { unsaved = true; then.back(taken); Log.w(TAG, "save failed (${SecretStore.why(e)})"); false }
        }
        if (done) then.run(taken)
    }

    // ---- approvals
    /** A copy of the approval policy (autonomy: level, grants, recipients… live in it too, so they sync; Autonomy.kt). */
    fun policySnapshot(): JSONObject { recovered(); return snapshot() }
    private fun snapshot(): JSONObject = synchronized(lock) { JSONObject(policy.toString()) }
    /** Changes the policy (only from the user's own tap or own words; Autonomy.kt checks that) and syncs it. */
    fun editPolicy(f: (JSONObject) -> Unit) {
        if (!recovered()) return   // what's saved isn't known, so it isn't changed ([notice] says so)
        synchronized(lock) { f(policy); policy.put("updatedAt", System.currentTimeMillis()) }
        if (::app.isInitialized) { persist(); changed(true) }
    }
    /** Replaces the policy only if it is still [old] (as [policySnapshot] printed it): the Rust runtime's changes (RustBots.kt). */
    fun swapPolicy(old: String, new: JSONObject): Boolean {
        val done = synchronized(lock) { (policy.toString() == old).also { if (it) policy = new } }
        if (done && ::app.isInitialized) { persist(); changed(true) }
        return done
    }
    fun mode(category: String) = synchronized(lock) { Rules.modeFor(policy, category) }
    fun setMode(category: String, mode: String) {
        if (category !in Rules.CATEGORY_IDS || !recovered()) return
        synchronized(lock) {
            val modes = policy.optJSONObject("modes") ?: JSONObject().also { policy.put("modes", it) }
            if (mode == "allow" || mode == "deny") modes.put(category, mode) else modes.remove(category)
            policy.put("updatedAt", System.currentTimeMillis())
        }
        persist(); changed(true)
    }
    fun rules(): List<String> = synchronized(lock) { policy.optJSONArray("rules")?.let { a -> List(a.length()) { a.optString(it) } } ?: emptyList() }
    fun addRule(text: String) {
        val t = text.trim().take(200); if (t.isEmpty() || !recovered() || t in rules()) return
        synchronized(lock) {
            val list = rules().toMutableList().apply { add(t); while (size > 20) removeAt(0) }
            policy.put("rules", JSONArray(list)).put("updatedAt", System.currentTimeMillis())
        }
        persist(); changed(true)
    }
    fun removeRule(text: String) {
        if (!recovered()) return
        synchronized(lock) { policy.put("rules", JSONArray(rules().filter { it != text })).put("updatedAt", System.currentTimeMillis()) }
        persist(); changed(true)
    }

    // ---- skills
    fun skill(name: String?) = synchronized(lock) { Rules.findByName(skills, name) }
    fun saveSkill(x: JSONObject): JSONObject {
        recovered()
        val s = synchronized(lock) {
            val old = x.optString("id").takeIf { it.isNotEmpty() }?.let { id -> skills.firstOrNull { it.optString("id") == id } }
                ?: skills.firstOrNull { it.optString("name").equals(x.optString("name").trim().take(60), ignoreCase = true) }
            val merged = JSONObject(old?.toString() ?: "{}").also { m -> x.keys().forEach { k -> m.put(k, x.get(k)) } }.put("id", old?.optString("id") ?: x.optString("id"))
            val s = Rules.cleanSkill(merged, System.currentTimeMillis(), uid())
            if (old != null) skills[skills.indexOf(old)] = s else skills.add(s)
            s
        }
        persist(); changed(true); return s
    }
    fun removeSkill(id: String) { recovered(); synchronized(lock) { skills.removeAll { it.optString("id") == id } }; gone("skill", id); persist(); changed(true) }

    private fun looser(a: JSONObject, b: JSONObject): Boolean {
        return AutonomyRules.looser(Autonomy.policyOf(a), Autonomy.policyOf(b)) || (rulesOf(b) - rulesOf(a).toSet()).isNotEmpty()
    }
    private fun rulesOf(p: JSONObject) = p.optJSONArray("rules")?.let { x -> (0 until x.length()).map { x.optString(it) } } ?: emptyList()

    // ---- specialists
    /** The bot [name] means: its id; null for the general one ("" or Atlas, which has no record). second: why there's no such bot. */
    fun named(name: String): Pair<String?, String?> {
        val n = name.trim(); if (n.isEmpty() || Regex("atlas( bot)?", RegexOption.IGNORE_CASE).matches(n)) return Pair(null, null)
        val id = specialist(n)?.optString("id")
        return if (id != null) Pair(id, null) else Pair(null, if (closed) notice() else "There's no bot called \"$n\", so nothing was started.")
    }
    fun specialist(name: String?): JSONObject? = synchronized(lock) { specialists.firstOrNull { it.optString("id") == name } ?: Rules.findByName(specialists, name) }
    /** By id only (a job's bot, a budget): no guessing by name, so "atlas" never turns into a bot called "Atlas Scout" or "A". */
    fun specialistById(id: String?): JSONObject? = if (id.isNullOrEmpty()) null else synchronized(lock) { specialists.firstOrNull { it.optString("id") == id } }
    fun saveSpecialist(x: JSONObject): JSONObject {
        recovered()
        val s = keep(x)
        persist(); changed(true); schedule(); return s
    }
    /** Changes only what [edit] puts, on the bot as it is at this moment. False: there is no such bot any more, and none is made. */
    fun editSpecialist(id: String, edit: JSONObject.(JSONObject) -> Unit): Boolean {
        recovered()
        synchronized(lock) {
            val x = specialists.firstOrNull { it.optString("id") == id } ?: return false
            keep(JSONObject().put("id", id).apply { edit(x) })
        }
        persist(); changed(true); schedule(); return true
    }
    private fun keep(x: JSONObject): JSONObject = synchronized(lock) {
        val old = x.optString("id").takeIf { it.isNotEmpty() }?.let { id -> specialists.firstOrNull { it.optString("id") == id } }
        val merged = JSONObject(old?.toString() ?: "{}").also { m -> x.keys().forEach { k -> m.put(k, x.get(k)) } }
        val s = Rules.stillRemade(old, Rules.cleanSpecialist(merged, System.currentTimeMillis(), uid()))
        if (old != null) specialists[specialists.indexOf(old)] = s else specialists.add(s)
        s
    }
    fun removeSpecialist(id: String) { recovered(); synchronized(lock) { specialists.removeAll { it.optString("id") == id } }; gone("specialist", id); persist(); changed(true) }
    fun specialistNote(id: String, text: String, forget: Boolean): String {
        val t = text.trim().take(400)
        val r = synchronized(lock) {
            val sp = specialists.firstOrNull { it.optString("id") == id } ?: return@synchronized "Error: nothing to save."
            if (t.isEmpty()) return@synchronized "Error: nothing to save."
            val notes = sp.optJSONArray("notes")?.let { a -> MutableList(a.length()) { a.optString(it) } } ?: mutableListOf()
            if (forget) {
                val i = notes.indexOfFirst { it.contains(t, true) || t.contains(it, true) }
                if (i < 0) return@synchronized "No note like that."
                notes.removeAt(i)
            } else { if (t !in notes) notes.add(t); while (notes.size > 40) notes.removeAt(0) }
            sp.put("notes", JSONArray(notes)).put("updatedAt", System.currentTimeMillis())
            if (forget) "Forgotten." else "Noted for next time."
        }
        persist(); changed(true); return r
    }

    // ---- routines
    fun mine(r: JSONObject) = r.optString("device").let { it.isEmpty() || it == deviceId() }
    /** Returns the routine, or an error sentence. */
    fun saveRoutine(id: String?, goal: String?, scheduleText: String?, name: String?, specialist: String?): Pair<JSONObject?, String?> {
        if (!recovered()) return null to notice()
        val now = System.currentTimeMillis()
        val res = synchronized(lock) {
            val old = id?.let { i -> routines.firstOrNull { it.optString("id") == i } }
            if (old == null && routines.size >= Rules.MAX_ROUTINES) return@synchronized null to "You can have up to ${Rules.MAX_ROUTINES} routines. Delete one first."
            val sched = if (scheduleText != null) Rules.parseSchedule(scheduleText, now) else old?.optJSONObject("schedule")
            if (sched == null) return@synchronized null to "I couldn't read that schedule. Try something like \"every weekday at 8am\", \"every 2 hours\" or \"every Sunday evening\"."
            if (sched.has("error")) return@synchronized null to sched.optString("error")
            val g = (goal ?: old?.optString("goal") ?: "").trim().take(1000)
            if (g.isEmpty()) return@synchronized null to "Say what the routine should do."
            val r = old ?: JSONObject().put("id", uid()).put("device", deviceId()).put("enabled", true).put("createdAt", now).put("lastAt", 0).put("history", JSONArray())
            r.put("name", (name ?: r.optString("name")).trim().take(60).ifEmpty { g.take(60) })
            r.put("goal", g).put("schedule", sched).put("specialist", specialist ?: JSONObject.NULL)
            r.put("nextAt", Rules.nextRun(sched, now)).put("updatedAt", now)
            if (old == null) routines.add(r)
            r to null
        }
        if (res.first != null) { persist(); changed(true); schedule() }
        return res
    }
    fun removeRoutine(id: String) { recovered(); synchronized(lock) { routines.removeAll { it.optString("id") == id } }; gone("routine", id); persist(); changed(true); schedule() }
    fun enableRoutine(id: String, on: Boolean) {
        synchronized(lock) {
            val r = routines.firstOrNull { it.optString("id") == id } ?: return
            r.put("enabled", on).put("updatedAt", System.currentTimeMillis())
            if (on) r.put("nextAt", Rules.nextRun(r.optJSONObject("schedule"), System.currentTimeMillis()))
        }
        persist(); changed(true); schedule()
    }
    /** Runs it now: a test run, or because it's due (main thread: it sends a bot). */
    fun runRoutine(id: String, test: Boolean): BotJob? {
        val r = synchronized(lock) { routines.firstOrNull { it.optString("id") == id } } ?: return null
        val sched = r.optJSONObject("schedule")
        val j = Bots.deploy(app, r.optString("goal"), "This is the routine \"${r.optString("name")}\", which runs ${Rules.describeSchedule(sched).lowercase()}.",
            specialist = r.optString("specialist").takeIf { !r.isNull("specialist") && it.isNotEmpty() }, routine = id)
        val now = System.currentTimeMillis()
        synchronized(lock) {
            val h = r.optJSONArray("history") ?: JSONArray()
            val list = h.objs().toMutableList().apply { add(JSONObject().put("at", now).put("job", j.id).put("test", test)); while (size > 20) removeAt(0) }
            r.put("history", JSONArray(list)).put("lastAt", now)
            if (!test) r.put("nextAt", Rules.nextRun(sched, now)).put("updatedAt", now)
        }
        persist(); changed(!test); schedule()
        return j
    }

    /** Fires what's due (once each, however long the phone was off), on a background thread; then sets the next alarm. */
    fun tick(ctx: Context) {
        init(ctx)
        val now = System.currentTimeMillis()
        val due = synchronized(lock) { routines.filter { it.optBoolean("enabled", true) && it.optLong("nextAt") in 1..now }.map { it to it.optLong("nextAt") } }
        for ((r, at) in due) {
            synchronized(lock) { r.put("nextAt", Rules.nextRun(r.optJSONObject("schedule"), now)) }   // moved on first, so a crash can't fire it twice
            persist()
            // only one device runs each firing: the cloud decides (offline or not linked: the device that made it)
            val run = Sync.claim(app, "routine:${r.optString("id")}:$at", 15 * 60_000L)?.mine ?: mine(r)
            if (run) {
                val latch = java.util.concurrent.CountDownLatch(1)
                main.post { try { runRoutine(r.optString("id"), false) } finally { latch.countDown() } }
                latch.await(10, java.util.concurrent.TimeUnit.SECONDS)
            } else changed(false)
        }
        // Atlas Bot v2 triggers: schedules, new email and price levels (TrigRun)
        try { TrigRun.tick(app) } catch (e: Exception) { Log.w(TAG, "triggers", e) }
        schedule()
    }

    /** The alarm for the next routine due (exact when allowed, so it runs on time even in deep sleep). */
    fun schedule() {
        if (!::app.isInitialized) return
        val am = app.getSystemService(AlarmManager::class.java)
        val pi = PendingIntent.getBroadcast(app, 77, Intent(app, RoutineReceiver::class.java), PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_IMMUTABLE)
        val routineNext = synchronized(lock) { routines.filter { it.optBoolean("enabled", true) && it.optLong("nextAt") > 0 }.minOfOrNull { it.optLong("nextAt") } }
        val trigNext = try { TrigRun.nextWake(app).takeIf { it > 0 } } catch (_: Exception) { null }
        // routines that couldn't be read may be due: look again in a minute
        val next = listOfNotNull(routineNext, trigNext, if (closed) System.currentTimeMillis() + 60_000 else null).minOrNull()
        if (next == null) { am.cancel(pi); return }
        val at = maxOf(next, System.currentTimeMillis() + 1_000)
        try {
            if (am.canScheduleExactAlarms()) am.setExactAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pi)
            else am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pi)
        } catch (e: SecurityException) { am.setAndAllowWhileIdle(AlarmManager.RTC_WAKEUP, at, pi) }
    }

    // ---- sync
    /** null while the file can't be read: sync then leaves these alone (nothing here reads as deleted). */
    private fun synced(kind: String): Map<String, JSONObject>? { if (!recovered()) return null; return records(kind) }
    private fun records(kind: String): Map<String, JSONObject> = synchronized(lock) {
        when (kind) {
            "skill" -> skills.associateBy({ it.optString("id") }, { JSONObject(it.toString()) })
            "specialist" -> specialists.associateBy({ it.optString("id") }, { JSONObject(it.toString()) })
            "routine" -> routines.associateBy({ it.optString("id") }, { r -> JSONObject(r.toString()).also { c -> c.put("history", JSONArray(r.optJSONArray("history").objs().takeLast(5))) } })
            "botpolicy" -> if (policy.optLong("updatedAt") > 0) mapOf("me" to JSONObject(policy.toString())) else emptyMap()
            else -> emptyMap()
        }
    }
    /** Takes one item in from sync; false when this copy is newer and stays (Sync then sends it back, so both devices end with it). */
    private fun applySynced(kind: String, id: String, rec: JSONObject?): Boolean {
        // an older Atlas keeps a mark it doesn't know: a bot with anything turned on has been chosen for (R13-R15)
        if (kind == "specialist" && rec != null && rec.optBoolean("remade") && Crew.cleanAccess(rec.optJSONObject("access"))?.let { a -> a.keys().asSequence().any { a.optString(it) != "off" } } == true) rec.remove("remade")
        var taken = true
        synchronized(lock) {
            // after damage the strict choices here stand until his own tap: what the PC allows beyond them is only offered
            val h = held
            if (kind == "botpolicy" && rec != null && h != null && rec.optLong("updatedAt") >= policy.optLong("updatedAt")) {
                if (looser(rec, policy)) { h.put("offered", rec); persist(); changed(false); return true }
                h.remove("offered")
            }
            if (kind == "botpolicy") { if (rec != null && rec.optLong("updatedAt") >= policy.optLong("updatedAt")) policy = emptyPolicy().also { e -> rec.keys().forEach { k -> e.put(k, rec.get(k)) } } else if (rec != null) taken = false }
            else {
                val arr = when (kind) { "skill" -> skills; "routine" -> routines; "specialist" -> specialists; else -> return true }
                val i = arr.indexOfFirst { it.optString("id") == id }
                when {
                    rec == null -> if (i >= 0) arr.removeAt(i)
                    i < 0 -> arr.add(rec)
                    // a remade built-in bot (its settings were lost) gives way to real ones, whichever is newer, and never to ones never edited
                    kind == "specialist" && rec.optBoolean("remade") != arr[i].optBoolean("remade") -> {
                        val edited = (if (rec.optBoolean("remade")) arr[i] else rec).optLong("updatedAt") > 0
                        if (edited != rec.optBoolean("remade")) arr[i] = rec else taken = false
                    }
                    rec.optLong("updatedAt") >= arr[i].optLong("updatedAt") -> {
                        if (kind == "routine" && mine(arr[i])) {
                            // a routine's run times belong to the device that runs it
                            val keep = arr[i]
                            rec.put("lastAt", keep.optLong("lastAt")).put("history", keep.optJSONArray("history") ?: JSONArray())
                            rec.put("nextAt", if (rec.optBoolean("enabled", true)) Rules.nextRun(rec.optJSONObject("schedule"), System.currentTimeMillis()) else keep.optLong("nextAt"))
                        }
                        arr[i] = rec
                    }
                    else -> taken = false
                }
            }
        }
        if (!taken) return false
        persist(); changed(false); if (kind == "routine" || kind == "specialist") schedule()
        return true
    }
}

/** A routine is due: check what's due on a background thread (the cloud is asked which device runs it). */
class RoutineReceiver : BroadcastReceiver() {
    override fun onReceive(context: Context, intent: Intent) {
        val pending = goAsync()
        Thread {
            try { BotExtras.tick(context.applicationContext) } catch (e: Exception) { Log.e("AtlasBotx", "routine", e) }
            finally { pending.finish() }
        }.start()
    }
}
