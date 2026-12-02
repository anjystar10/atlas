package com.anjy.atlas

import org.json.JSONArray
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import java.io.File

/**
 * The rest of the switched rules (RustCoreTest has the first ones): each public function, which now answers from the
 * Rust core, against its Kotlin copy (`…Kt`), over the fixtures and extra inputs the fixtures don't reach (numbers as
 * strings, NaN, negatives, nulls). JSON is compared strictly: 5 and 5.0 differ, as they would on screen.
 */
class RustCoreRulesTest {
    @Before fun countFallbacks() { RustCore.forceKotlin = false; RustCore.fallbacks.set(0) }
    @After fun noFallbacks() = assertEquals("Rust calls that fell back to Kotlin", 0, RustCore.fallbacks.get())

    private fun fixture(name: String): JSONObject {
        var dir: File? = File(System.getProperty("user.dir") ?: ".").absoluteFile
        while (dir != null && !File(dir, "tools/$name").exists()) dir = dir.parentFile
        return JSONObject(File(dir!!, "tools/$name").readText())
    }
    private fun list(o: JSONObject, k: String): List<JSONObject> = o.getJSONArray(k).let { a -> List(a.length()) { a.getJSONObject(it) } }
    private fun obj(o: JSONObject, k: String): JSONObject? = o.optJSONObject(k)
    private fun copy(o: JSONObject?): JSONObject? = o?.let { JSONObject(it.toString()) }

    private fun isInt(n: Number) = n is Int || n is Long || n is Short || n is Byte || n is java.math.BigInteger
    /** Strict JSON equality: same keys, same types of number (5 isn't 5.0), same values. */
    private fun same(a: Any?, b: Any?): Boolean = when {
        a is JSONObject && b is JSONObject -> a.length() == b.length() && a.keys().asSequence().all { b.has(it) && same(a.opt(it), b.opt(it)) }
        a is JSONArray && b is JSONArray -> a.length() == b.length() && (0 until a.length()).all { same(a.opt(it), b.opt(it)) }
        a is Number && b is Number -> isInt(a) == isInt(b) && a.toDouble().let { x -> x == b.toDouble() || (x.isNaN() && b.toDouble().isNaN()) }
        a is List<*> && b is List<*> -> a.size == b.size && a.indices.all { same(a[it], b[it]) }
        else -> a == b
    }
    private class Diffs(val rule: String) {
        val list = mutableListOf<String>(); var n = 0
        fun check(what: Any?, rust: Any?, kotlin: Any?, ok: (Any?, Any?) -> Boolean) { n++; if (!ok(rust, kotlin)) list += "$what: Rust $rust, Kotlin $kotlin" }
    }
    private val failed = mutableListOf<String>()
    private fun diffs(rule: String, body: Diffs.() -> Unit) {
        val d = Diffs(rule).apply(body)
        assertTrue("$rule: no cases", d.n > 0)
        if (d.list.isNotEmpty()) failed += "$rule: ${d.list.size} differences in ${d.n} cases:\n" + d.list.take(System.getenv("DIFFS")?.toInt() ?: 12).joinToString("\n")
    }
    @After fun noDifferences() = assertTrue(failed.joinToString("\n\n"), failed.isEmpty())
    private fun Diffs.eq(what: Any?, rust: Any?, kotlin: Any?) = check(what, rust, kotlin) { a, b -> same(a, b) }

    // odd values for numeric fields: what a model or an old record might hold
    private val odd: List<Any?> = listOf(null, 0, 1, -5, 7, 2.5, 1e12, "30", " 42 ", "", "abc", true, false, JSONObject.NULL, Double.NaN)
    private fun put(o: JSONObject, k: String, v: Any?): JSONObject = when {
        v == null -> o
        v is Double && v.isNaN() -> o.put(k, "NaN")
        else -> o.put(k, v)
    }

    // ---------------------------------------------------------------- bots v2 (Crew.kt)

    private val bots2 by lazy { fixture("bots2-fixtures.json") }

    @Test
    fun crewMatchesItsKotlinCopy() {
        val f = bots2
        val tools = (list(f, "capabilityOf").map { it.getString("tool") } + list(f, "allows").map { it.getString("tool") } +
            listOf("", "mcp__x__y", "MCP__x", "unknown_tool", "web_search ", "email_send")).distinct()
        diffs("capabilityOf") { for (t in tools) eq(t, Crew.capabilityOf(t), Crew.capabilityOfKt(t)) }
        diffs("dryRunSkips") { for (t in tools) for (n in listOf(true, false)) eq("$t $n", Crew.dryRunSkips(t, n), Crew.dryRunSkipsKt(t, n)) }

        val bots = list(f, "normalizeBot").map { it.getJSONObject("out") } + listOf(JSONObject(), JSONObject().put("access", JSONObject.NULL),
            JSONObject().put("access", JSONObject().put("web", "read").put("email", "write")))
        val accesses = listOf(null, JSONObject().put("web", "write"), JSONObject().put("email", "read").put("other", "write"), JSONObject())
        diffs("allows") {
            for (b in bots) for (t in tools) for (a in accesses) for (legacy in listOf<((JSONObject?, String) -> Boolean)?>(null, { _, _ -> true }, { _, tool -> tool.startsWith("web") })) {
                eq("${b.optString("id")} $t $a ${legacy != null}", Crew.allows(b, t, legacy, a), Crew.allowsKt(b, t, legacy, a))
            }
        }
        val maps = listOf(null, JSONObject(), JSONObject().put("web", "write").put("email", "read"), JSONObject().put("web", "bogus").put("files", 3),
            Crew.defaultAccess(), JSONObject().put("web", "off").put("other", "read"))
        diffs("narrowAccess") { for (p in maps) for (c in maps) eq("$p / $c", Crew.narrowAccess(copy(p), copy(c)), Crew.narrowAccessKt(copy(p), copy(c))) }

        val budgets = mutableListOf<JSONObject?>(null, JSONObject())
        for (v in odd) for (k in listOf("minutesPerDay", "callsPerDay", "moneyPerDay")) budgets += put(JSONObject(), k, v)
        diffs("cleanBudget") { for (b in budgets) eq(b, Crew.cleanBudget(copy(b)), Crew.cleanBudgetKt(copy(b))) }
        // usage is the phone's own file (Bots.spend writes whole numbers) and is always read through usageToday, which
        // fills every field: compared on those. On a malformed record JavaScript (so the core) passes a value through
        // where Kotlin's optLong coerced it; the core must still answer (no fallback).
        val usages = mutableListOf(JSONObject(), JSONObject().put("day", "2026-12-02"), JSONObject().put("day", "2026-12-02").put("calls", 4).put("ms", 9).put("money", 1))
        for (v in listOf(0L, 1L, 299L, 300L, 301L, 7_199_999L, 7_200_000L, 1_000_000_000_000L)) for (k in listOf("calls", "ms", "money", "extraCalls", "extraMs"))
            usages += JSONObject().put("day", "2026-12-02").put(k, v)
        diffs("usageToday") {
            for (c in list(f, "usageToday")) eq(c, Crew.usageToday(obj(c, "u"), c.getString("day")), Crew.usageTodayKt(obj(c, "u"), c.getString("day")))
            for (u in usages + listOf<JSONObject?>(null)) for (day in listOf("2026-12-02", "2026-12-03", "")) eq("$u $day", Crew.usageToday(copy(u), day), Crew.usageTodayKt(copy(u), day))
        }
        for (v in odd) for (k in listOf("calls", "ms", "money", "extraCalls", "extraMs")) Crew.usageToday(put(JSONObject().put("day", "d"), k, v), "d")
        val filled = usages.map { Crew.usageTodayKt(it, "2026-12-02") }
        diffs("budgetCheck") {
            for (c in list(f, "budgetCheck")) eq(c, Crew.budgetCheck(obj(c, "budget"), c.getJSONObject("u")), Crew.budgetCheckKt(obj(c, "budget"), c.getJSONObject("u")))
            for (b in budgets) for (u in filled) eq("$b $u", Crew.budgetCheck(copy(b), JSONObject(u.toString())), Crew.budgetCheckKt(copy(b), JSONObject(u.toString())))
        }
        diffs("moneyAllowed") {
            for (c in list(f, "moneyAllowed")) eq(c, Crew.moneyAllowed(obj(c, "budget"), c.getJSONObject("u"), c.getDouble("amount")),
                Crew.moneyAllowedKt(obj(c, "budget"), c.getJSONObject("u"), c.getDouble("amount")))
            // fails closed in all three: an unreadable, infinite or negative amount is never allowed
            for (b in budgets) for (u in filled.take(12)) for (amt in listOf(0.0, 1.0, 10.5, -3.0, 1e9, Double.NaN, Double.POSITIVE_INFINITY, -0.0)) {
                eq("$b $u $amt", Crew.moneyAllowed(copy(b), JSONObject(u.toString()), amt), Crew.moneyAllowedKt(copy(b), JSONObject(u.toString()), amt))
            }
            for (amt in listOf(Double.NaN, -0.01, Double.NEGATIVE_INFINITY)) assertTrue("$amt", !Crew.moneyAllowed(JSONObject().put("moneyPerDay", 20), filled[0], amt))
        }
        diffs("agentSlice") {
            for (calls in listOf(-5L, 0L, 1L, 7L, 8L, 9L, 300L, 100_001L)) for (ms in listOf(-1L, 0L, 59_999L, 120_001L, 7_200_000L, 86_400_001L)) {
                eq("$calls $ms", Crew.agentSlice(calls, ms), Crew.agentSliceKt(calls, ms))
            }
        }
        diffs("dayOf") {
            for (ms in listOf(0L, 1762900000000L, 1798761599999L, -86_400_001L, 1767225600000L)) for (off in listOf(-720, -60, 0, 1, 60, 345, 840)) {
                eq("$ms $off", Crew.dayOf(ms, off), Crew.dayOfKt(ms, off))
            }
        }
        val plans = list(f, "parsePlanTree").map { it.getString("text") } + listOf("", "\n\n", "- a\n  - b\n    * c\n\t- d", "1.2) [X] done\n[ ] open\n✓ tick",
            "• one\n• two", "[x]", "1.", "   ", "a".repeat(300), (1..310).joinToString("\n") { "- s$it" }, "1. [✓] 2. inner", "-not a bullet\n- a bullet")
        diffs("parsePlanTree") { for (t in plans) eq(t, Crew.parsePlanTree(t), Crew.parsePlanTreeKt(t)) }

        val normal = list(f, "normalizeBot").map { it.getJSONObject("in") } + listOf(JSONObject(), JSONObject().put("v", 2), JSONObject().put("v", "2"),
            JSONObject().put("access", JSONObject.NULL).put("v", 2), JSONObject().put("name", "  ").put("home", "pc").put("state", "paused").put("createdBy", "atlas"),
            JSONObject().put("name", "x".repeat(60)).put("home", 3).put("updatedAt", "12").put("notes", JSONArray().put("a").put(JSONObject.NULL).put("")),
            JSONObject().put("triggers", JSONArray().put(JSONObject().put("type", "schedule")).put(JSONObject())).put("budget", JSONObject().put("callsPerDay", "7")))
        diffs("normalizeBot") {
            for (b in normal) for (now in listOf(0L, 1762900000000L)) eq(b, Crew.normalizeBot(copy(b), now, "gen-1"), Crew.normalizeBotKt(copy(b), now, "gen-1"))
            eq("null", Crew.normalizeBot(null, 5, "g"), Crew.normalizeBotKt(null, 5, "g"))
        }
        diffs("addLog") {
            for (b in normal) for (m in listOf(null, "m1")) {
                val r = copy(b)!!; val k = copy(b)!!
                val back = Crew.addLog(r, 9, m, "did a thing")
                assertTrue("addLog changes the bot it is given", back === r)
                eq("$b $m", r, Crew.addLogKt(k, 9, m, "did a thing"))
            }
        }
        diffs("missionDefaults") {
            val jobs = list(f, "missionDefaults").map { it.getJSONObject("in") } + listOf(JSONObject(), JSONObject().put("v", "1").put("routine", "r1"),
                JSONObject().put("parent", "p").put("createdAt", 5L).put("cost", JSONObject.NULL).put("dryRun", true),
                JSONObject().put("source", JSONObject().put("type", "")).put("plan", JSONArray().put(JSONObject().put("depth", JSONObject.NULL)).put("x")))
            for (j in jobs) {
                val r = copy(j)!!; val back = Crew.missionDefaults(r)
                assertTrue("missionDefaults changes the job it is given", back === r)
                eq(j, r, Crew.missionDefaultsKt(copy(j)!!))
            }
        }
    }

    // ---------------------------------------------------------------- approvals and schedules (BotExtras.Rules)

    private val phrases = listOf("", "Buy now", "PAY", "café payment", "épay", "Delete my account", "Sign up", "post it", "send email", "run script",
        "İnstall it", "checkout", "check out", "booking", "booked", "pay-pal", "unsubscribe", "re-run", "ＰＡＹ", "naïve order", "orderly",
        "e-mail", "two-factor", "2FA", "logout", "log out", "Sign Out", "reply publicly", "go live", "whatsapp", "DM me", "transfer money",
        "Delete", "remove the file", "wipe", "privacy settings", "accept terms", "Tweet this", "upload photo", "Text mom", "invite Ana",
        "npm install", "Commandé", "Ödeme pay", "über-send", "Ticket", "permission", "access", "role", "agree", "register now")

    @Test
    fun approvalsMatchTheirKotlinCopy() {
        val R = BotExtras.Rules
        // A letter outside ASCII next to a risky word ("épay", "Commandé"): JavaScript's \b (so the core's) sees a word
        // boundary there and matches; Android's ICU regex and JDK 17 don't (JDK 19+ does), so the Kotlin copy's answer
        // depends on the runtime. The core's is the stricter one (purchase / command rather than "other"); pinned here.
        val asciiEdges = { t: String? -> t == null || Regex("[^\\x00-\\x7F]").findAll(t).none { m ->
            listOf(m.range.first - 1, m.range.last + 1).any { i -> i in t.indices && t[i].isLetterOrDigit() } } }
        diffs("guessCategory") { for (t in phrases.filter(asciiEdges)) eq(t, R.guessCategory(t), R.guessCategoryKt(t)) }
        assertEquals("purchase", R.guessCategory("épay")); assertEquals("command", R.guessCategory("Commandé"))
        val tools = listOf(null, "", "run_command", "write_file", "forget", "update_reminder", "calendar_change", "email_delete", "email_send", "reply_message",
            "send_sms", "open_link", "press_keys", "type_text", "tap", "click", "long_press", "call_api", "mcp__srv__delete_file", "mcp__x__send_message",
            "mcp__x__run_script", "mcp__x__get_orders", "mcp__a", "browser_fill_login", "browser_click", "web_search", "project_run", "unknown")
        val argsList = listOf(null, JSONObject(), JSONObject().put("label", "Pay now"), JSONObject().put("text", "delete all"),
            JSONObject().put("label", "Delete").put("text", "pay"), JSONObject().put("method", "delete").put("path", "/x"),
            JSONObject().put("method", "POST").put("path", "/orders/1"), JSONObject().put("path", "/users?invite=1"), JSONObject().put("method", "GET").put("path", "/scripts"))
        diffs("connectionCategory") { for (t in tools) for (a in argsList) eq("$t $a", R.connectionCategory(t, a), R.connectionCategoryKt(t, a)) }
        // A tap or typed text with no label: JavaScript (so the core) goes by the text ("delete all" is a delete), where
        // Kotlin's optString("label") gave "" and so "message". categoryFor is only reached for tools that aren't
        // connections (categoryOf asks connectionCategory first), so those aren't compared on their own.
        val textOnly = { a: JSONObject? -> a != null && !a.has("label") && a.has("text") }
        val connection = { t: String? -> t == "call_api" || t?.startsWith("mcp__") == true }
        diffs("categoryFor") { for (t in tools.filterNot(connection)) for (a in argsList.filterNot(textOnly)) eq("$t $a", R.categoryFor(t, a), R.categoryForKt(t, a)) }
        // project_* tools are the PC's (the core gives them their project kind, as botx.js does); the phone has none
        diffs("categoryOf") {
            for (t in tools.filterNot { it?.startsWith("project_") == true }) for (a in argsList.filterNot(textOnly)) for (w in phrases.take(16).filter(asciiEdges)) eq("$t $a $w", R.categoryOf(t, a, w), R.categoryOfKt(t, a, w))
        }
        for (t in listOf("tap", "type_text", "press_keys", "click", "long_press")) assertEquals(t, "delete", R.categoryFor(t, JSONObject().put("text", "delete all")))
        val policies = listOf(JSONObject(), JSONObject().put("modes", JSONObject().put("purchase", "allow").put("delete", "deny").put("message", "ask").put("terms", true)))
        diffs("modeFor") { for (p in policies) for (c in listOf("purchase", "delete", "message", "terms", "other", "")) eq("$p $c", R.modeFor(p, c), R.modeForKt(p, c)) }
    }

    private val scheduleTexts = listOf("", "   ", "every 5 minutes", "every 4 minutes", "each 2 hours", "every 3 hrs", "hourly", "every hour", "every half hour",
        "every half an hour", "every 20000 minutes", "monthly", "every month on the 15th", "each month 31st at 6pm", "monthly on the 0", "every month on the 32nd",
        "every day at 7", "daily at 7:30pm", "every morning", "every evening", "weekdays at 9am", "weekends at noon", "every monday", "on tuesdays at 8",
        "mon and wed at 10:15", "every weekday", "weekly", "every week at midnight", "tuesday", "thursdays", "every friday at 25:00", "every sat at 9:61",
        "every day at noon; and midnight", "EVERY MONDAY AT 6PM", "every sunday 6 am", "every workday at 08:00", "each night", "every day at 12am", "every day at 12pm")
    private val zones = listOf("Africa/Lagos", "America/New_York", "Europe/London", "Australia/Lord_Howe", "UTC").map { java.time.ZoneId.of(it) }
    private val instants = listOf(1764633600000L, 1774746000000L, 1762000000000L, 1767225599999L, 1793318400000L)

    @Test
    fun schedulesMatchTheirKotlinCopy() {
        val R = BotExtras.Rules
        val parsed = mutableListOf<JSONObject?>()
        diffs("parseSchedule") {
            for (t in scheduleTexts) for (z in zones) for (now in instants.take(2)) {
                val k = R.parseScheduleKt(t, now, z); parsed += k
                eq("$t $z $now", R.parseSchedule(t, now, z), k)
            }
        }
        val odd = listOf(null, JSONObject(), JSONObject().put("kind", "interval").put("everyMin", 1), JSONObject().put("kind", "interval").put("everyMin", "90"),
            JSONObject().put("kind", "daily").put("time", "7"), JSONObject().put("kind", "daily").put("time", "x:y").put("days", JSONArray().put(9)),
            JSONObject().put("kind", "monthly").put("day", 31).put("time", "23:59"), JSONObject().put("kind", "monthly").put("day", 30).put("time", "02:30"),
            JSONObject().put("kind", "daily").put("time", "02:30").put("days", JSONArray().put(7)), JSONObject().put("kind", "daily").put("time", "01:30"),
            JSONObject().put("kind", "monthly").put("time", "10:00"), JSONObject().put("kind", "monthly").put("day", "15").put("time", "10:00"),
            JSONObject().put("kind", "monthly").put("day", 0).put("time", "10:00"), JSONObject().put("kind", "daily").put("time", "25:61"),
            JSONObject().put("kind", "daily").put("time", "-1:-5"), JSONObject().put("kind", "daily").put("time", ""), JSONObject().put("kind", "daily").put("time", " 7:30"),
            JSONObject().put("kind", "daily").put("time", "7:30:15"), JSONObject().put("kind", "daily").put("time", 730), JSONObject().put("kind", "interval"))
        val all = (parsed.filter { it != null && !it.has("error") } + odd).distinctBy { it.toString() }
        // Kotlin threw on a day outside 1-7 (from sync or a model); the core answers
        diffs("describeSchedule") { for (s in all) runCatching { R.describeScheduleKt(copy(s)) }.onSuccess { k -> eq(s, R.describeSchedule(copy(s)), k) }.onFailure { R.describeSchedule(copy(s)) } }
        diffs("nextRun") { for (s in all) for (z in zones) for (a in instants) eq("$s $z $a", R.nextRun(copy(s), a, z), R.nextRunKt(copy(s), a, z)) }
    }

    // ---------------------------------------------------------------- mail, attachments, updates, times, around, rows

    private fun presetJson(p: MailText.Preset) = JSONObject().put("id", p.id).put("name", p.name).put("webmail", p.webmail).put("help", p.help).put("known", p.known)
        .put("imap", p.imap?.let { "${it.host}:${it.port}:${it.secure}" }).put("smtp", p.smtp?.let { "${it.host}:${it.port}:${it.secure}" })
    private fun queryJson(q: MailText.Query) = listOf(q.from, q.to, q.cc, q.subject, q.unread, q.starred, q.since, q.before, q.text)

    @Test
    fun mailMatchesItsKotlinCopy() {
        val f = fixture("mail-fixtures.json")
        val emails = list(f, "presetFor").map { it.getString("in") } + listOf("", "  King@GMAIL.com ", "a@b", "x@ymail.com", "x@sub.gmail.com", "two@@x.com", "@x.com", "no-at")
        diffs("presetFor") { for (e in emails) eq(e, presetJson(MailText.presetFor(e)), presetJson(MailText.presetForKt(e))) }
        val names = listOf(null, "", "Anna", " Anna Smith ", "Smith, Anna", "A \"quoted\" one", "x@y", "(paren)", "back\\slash", "semi;colon")
        diffs("addr") { for (n in names) for (a in listOf(null, "", "a@x.org")) eq("$n $a", MailText.addr(n, a), MailText.addrKt(n, a)) }
        val subjects = listOf(null, "", "Lunch", " Re: Lunch", "RE:Lunch", "AW: x", "sv:x", "Antw: y", "Fwd: x", "re lunch", "Ré: x", "Re : spaced")
        diffs("replySubject") { for (t in subjects) eq(t, MailText.replySubject(t), MailText.replySubjectKt(t)) }
        val queries = list(f, "parseQuery").map { it.getString("in") } + listOf("", "FROM:Anna", "is:FLAGGED", "after:2026/1/5 before:2026-13-40", "subject:\"two words\" more",
            "cc:a@b to:c@d hello \"quoted text\"", "newer:2026-01-01 older:2026-02-02", "since:yesterday", "is:read is:unread", "label:x", "  spaced   out  ", "é:x ü")
        diffs("parseQuery") { for (q in queries) eq(q, queryJson(MailText.parseQuery(q)), queryJson(MailText.parseQueryKt(q))) }
        val ids = listOf(null, "", "INBOX#12", "a#b#3", "#5", "INBOX#0", "INBOX#-1", "INBOX#x", " Sent#99 ", "INBOX#9999999999999", "INBOX#12.5", "INBOX#+3")
        diffs("parseId") { for (i in ids) eq(i, MailText.parseId(i)?.let { "${it.folder}|${it.uid}" }, MailText.parseIdKt(i)?.let { "${it.folder}|${it.uid}" }) }
        val dates = listOf(null, 0L, 1762682400000L, 1762682400123L, 1798761599999L)
        diffs("quoteForReply") {
            for (d in dates) for (from in listOf(null, "", "Anna <a@x.org>")) for (o in listOf(null, "", "Lunch?\r\nFriday at 1", "  one\n\ntwo  ")) for (b in listOf(null, " Yes ")) {
                eq("$d $from $o $b", MailText.quoteForReply(b, d, from, o), MailText.quoteForReplyKt(b, d, from, o))
            }
        }
    }

    @Test
    fun attachmentsAndRowsMatchTheirKotlinCopy() {
        diffs("size") { for (b in listOf(0L, 1L, 1023L, 1024L, 1536L, 1048575L, 1048576L, 1572864L, 1073741823L, 1073741824L, 5_368_709_120L, -5L)) eq(b, AttachRules.size(b), AttachRules.sizeKt(b)) }
        val texts = listOf("", "a", "abc\ndef\nghi", "x".repeat(1000), ("line\n").repeat(300), "é😀".repeat(400), ("a".repeat(97) + "\n").repeat(20), "\n".repeat(50))
        diffs("chunkStarts") { for (t in texts) for (n in listOf(1, 7, 64, 100, 999, 5000)) eq("${t.take(20)}… $n", AttachRules.chunkStarts(t, n), AttachRules.chunkStartsKt(t, n)) }
        val replies = listOf("", "Plain prose.", "Here:\n- 09:00 Stand-up\n- 10:30 Review\n- 13:00 Lunch\nDone.", "Now: Code Atlas\nNext: Gym\nLater: Read",
            "```\n09:00 a\n10:00 b\n11:00 c\n```", "1. Blocked: Fix bike\n2. Done: Taxes\n3. Waiting: Visa\n\nok", "09:00 a\n10:00 b", "**Mon:** x\n**Tue:** y\n**Wed:** z")
        fun segs(l: List<UiShape.Seg>) = l.map { when (it) { is UiShape.Seg.Text -> "T:" + it.text; is UiShape.Seg.Rows -> "R:" + it.rows.joinToString("|") { r -> "${r.key}/${r.value}/${r.tone}" } } }
        diffs("split") { for (r in replies) for (n in listOf(2, 3, 4)) eq("$r $n", segs(UiShape.split(r, n)), segs(UiShape.splitKt(r, n))) }
        // 0.11.5: prices, rates, versions and seconds aren't times; a bold pair inside a value stays (this screen draws it)
        val lines = listOf("12.50 for a coffee", "1.0845 entry", "0.11.4: fixes", "12:30:45 log", "8.05 am Gym", "8.05 - Gym", "8.05 Gym", "24:00 late", "23:59 late",
            "9:60 x", "07:05, then", "08:00 — **leg day**", "**Now: Code Atlas**", "**Now:** **x** y", "Now: ***", "- 7:15 pm stretch", "Done today: **taxes**", "1.5x faster")
        diffs("row") { for (l in lines) eq(l, UiShape.row(l)?.let { "${it.key}|${it.value}|${it.tone}" }, UiShape.rowKt(l)?.let { "${it.key}|${it.value}|${it.tone}" }) }
        diffs("split rows") { val t = lines.joinToString("\n"); for (n in listOf(2, 3)) eq(n, segs(UiShape.split(t, n)), segs(UiShape.splitKt(t, n))) }
    }

    @Test
    fun updatesMatchTheirKotlinCopy() {
        val f = fixture("updates-fixtures.json")
        var dir: File? = File(System.getProperty("user.dir") ?: ".").absoluteFile
        while (dir != null && !File(dir, "CHANGELOG.json").exists()) dir = dir.parentFile
        val text = File(dir!!, "CHANGELOG.json").readText()
        fun entries(l: List<com.anjy.atlas.core.Updates.Entry>) = l.map { listOf(it.version, it.versionCode, it.date, it.released, it.notes, it.abilities) }
        val U = com.anjy.atlas.core.Updates
        // (a note that is JSON null: JavaScript keeps "null", Kotlin dropped it; CHANGELOG.json is ours and has none)
        diffs("parseChangelog") { for (t in listOf(text, "", "[]", "{\"versions\":[{\"version\":\"1.2\"},{\"version\":\"x\"},{\"version\":\"0.9\",\"notes\":[\"a\",3]}]}", "not json"))
            eq(t.take(30), entries(U.parseChangelog(t)), entries(U.parseChangelogKt(t))) }
        val cl = U.parseChangelogKt(text)
        diffs("updatedMessage") {
            for (c in list(f, "messages")) eq(c, U.updatedMessage(cl, c.optString("from").ifEmpty { null }, c.getString("to"), c.optString("where")),
                U.updatedMessageKt(cl, c.optString("from").ifEmpty { null }, c.getString("to"), c.optString("where")))
            for (from in listOf(null, "", "0.1.0", "9.9.9")) for (to in listOf("0.11.0", cl.firstOrNull()?.version ?: "1.0")) eq("$from $to", U.updatedMessage(cl, from, to), U.updatedMessageKt(cl, from, to))
        }
        val latests = list(f, "latest").map { it.getString("in") } + listOf("", "{}", "{\"version\":\"1.0\",\"url\":\"http://x\"}", "{\"version\":\"v2\",\"url\":\"https://x\",\"size\":\"12.7\",\"versionCode\":\"3\"}")
        fun latestJson(l: com.anjy.atlas.core.Updates.Latest?) = l?.let { listOf(it.version, it.versionCode, it.url, it.sha256, it.size, it.notes, it.builtFrom) }
        diffs("parseLatest") { for (t in latests) eq(t, latestJson(U.parseLatest(t)), latestJson(U.parseLatestKt(t))) }
        val ls = latests.mapNotNull { U.parseLatestKt(it) }
        diffs("isNewer") { for (l in ls) for (v in listOf("0.10.2", "0.11.0", "1.0", "")) for (code in listOf(0, 20, 21, 99)) eq("${l.version} $v $code", U.isNewer(l, v, code), U.isNewerKt(l, v, code)) }
        diffs("availableMessage") { for (l in ls) for (w in listOf("", "for the phone")) eq("${l.version} $w", U.availableMessage(l, "0.10.2", w), U.availableMessageKt(l, "0.10.2", w)) }
        diffs("briefLines") {
            for (c in list(f, "brief")) {
                val o = c.getJSONObject("s")
                val others = o.optJSONArray("others")?.let { a -> List(a.length()) { a.getJSONObject(it).let { x -> com.anjy.atlas.core.Updates.Other(x.optString("platform"), x.optString("name"), x.optString("app")) } } } ?: emptyList()
                val s = com.anjy.atlas.core.Updates.State(o.getString("version"), o.optInt("versionCode"), o.optString("device"), o.optString("from").ifEmpty { null }, o.optLong("updatedAt"), o.optLong("now"),
                    others, o.optJSONObject("latest")?.let { U.parseLatestKt(it.toString()) })
                eq(c, U.briefLines(cl, s), U.briefLinesKt(cl, s))
            }
        }
    }

    @Test
    fun timesMatchTheirKotlinCopy() {
        val W = com.anjy.atlas.core.When
        diffs("format") {
            for (z in zones) for (ms in instants + listOf(0L, -1L, 1774746000000L - 1, 1798761599999L)) for (now in instants.take(3)) {
                eq("$ms $z", W.fmtLocal(ms, z), W.fmtLocalKt(ms, z)); eq("$ms $z", W.fmtLong(ms, z), W.fmtLongKt(ms, z))
                eq("$ms $now $z", W.relativeDay(ms, now, z), W.relativeDayKt(ms, now, z))
            }
        }
        val repeats = listOf(null, "", "none", "No", "once", "never", "Daily", "every day", "everyday", "each day", "weekdays", "Every Weekday", "monday to friday", "weekly",
            "every week", "each week", "monthly", "every-day", "daily!", " weekly ")
        diffs("normRepeat") { for (r in repeats) eq(r, W.normRepeat(r), W.normRepeatKt(r)) }
        // ("  ": unreadable in JavaScript and the core, missing in Kotlin; a model's blank duration is now an error it can fix)
        val mins = listOf<Any?>(null, "", "30", "1.5 hours", "2h", "2 hrs", "90 m", "45 mins", "1 minute", "0", "1441", "abc", 30, 1.5, 600, 601, "10.25", "1e3", "-5", "24 hours")
        diffs("normMinutes") { for (v in mins) for ((lo, hi) in listOf(1 to 1440, 1 to 600)) eq("$v $lo $hi", W.normMinutes(v, lo, hi), W.normMinutesKt(v, lo, hi)) }
    }

    @Test
    fun aroundSectionMatchesItsKotlinCopy() {
        val f = fixture("around-fixtures.json")
        diffs("section") {
            for (c in list(f, "cases")) for (seen in listOf(emptyList(), listOf("battery-low", "offline"), listOf("x"))) {
                val a = com.anjy.atlas.core.Around.section(c.getJSONObject("facts"), c.optJSONObject("ctx") ?: JSONObject(), seen)
                val k = com.anjy.atlas.core.Around.sectionKt(c.getJSONObject("facts"), c.optJSONObject("ctx") ?: JSONObject(), seen)
                eq("${c.optString("name")} $seen", listOf(a.first, a.second), listOf(k.first, k.second))
            }
        }
    }

    // ---------------------------------------------------------------- autonomy, triggers, threads, sync, trade (the rest)

    @Test
    fun theRestMatchTheirKotlinCopies() {
        val A = AutonomyRules
        val recips = listOf(null, "", "Anna <A@X.org>", "+234 803 123 4567", "08031234567, b@y.com; ;", "Mom", "  Two   Words ", "1-800-FLOWERS", "a+b@x.io", "+1 (555) 010-9999")
        diffs("normRecipient") { for (r in recips) eq(r, A.normRecipient(r), A.normRecipientKt(r)) }
        diffs("recipientsIn") { for (r in recips) eq(r, A.recipientsIn(r), A.recipientsInKt(r)) }
        val af = fixture("autonomy-fixtures.json")
        val policies = listOf<AutonomyRules.Policy?>(null) + af.getJSONArray("policies").let { a -> (0 until a.length()).mapNotNull { a.optJSONObject(it) } }.map { p -> AutonomyRules.Policy(if (p.has("level") && !p.isNull("level")) p.getString("level") else null,
            botLevels = p.optJSONObject("botLevels")?.let { o -> o.keys().asSequence().associateWith { o.getString(it) } } ?: emptyMap(),
            grants = p.optJSONArray("grants")?.let { a -> List(a.length()) { i -> a.getJSONObject(i).let { g -> AutonomyRules.Grant(g.optString("kind"), g.optString("scope"), g.optString("botId").ifEmpty { null }, g.optString("missionId").ifEmpty { null }, g.optString("day").ifEmpty { null }, g.optLong("at")) } } } ?: emptyList()) }
        diffs("effectiveLevel") { for (p in policies) for (b in listOf(null, "b1", "b2", "nope")) eq("$b", A.effectiveLevel(p, b), A.effectiveLevelKt(p, b)) }
        diffs("briefLine") { for (p in policies) eq(p?.level, A.briefLine(p), A.briefLineKt(p)) }
        fun gs(l: List<AutonomyRules.Grant>) = l.map { listOf(it.kind, it.scope, it.botId, it.missionId, it.day, it.at) }
        val grants = policies.filterNotNull().flatMap { it.grants }.distinct()
        diffs("addGrant") {
            for (g in grants + listOf(AutonomyRules.Grant("send_message", "today", null, null, "2026-12-02", 5))) for (today in listOf(null, "2026-12-02", "2026-11-01")) {
                eq("$g $today", gs(A.addGrant(grants, g, today)), gs(A.addGrantKt(grants, g, today)))
            }
            val many = List(120) { AutonomyRules.Grant("send_message", "bot", "b$it", null, null, it.toLong()) }
            eq("cap", gs(A.addGrant(many, many[3], null)), gs(A.addGrantKt(many, many[3], null)))
        }
        val kinds = AutonomyRules.KINDS.keys.toList()
        diffs("afterApproval") { for (k in kinds + "nope") for (n in 0..4) for (sug in listOf(emptyList(), listOf(k))) eq("$k $n $sug", A.afterApproval(mapOf(k to n), sug, k), A.afterApprovalKt(mapOf(k to n), sug, k)) }
        // (a negative ask time, which the app never writes, counts as asked in JavaScript and the core, as never in Kotlin)
        diffs("expired") { for (at in listOf(0L, 1000L, 1764633600000L)) for (now in listOf(0L, 1764633600000L, 1764720000001L, 1767225600000L)) for (w in listOf("bot", "chat", "laptop", "")) eq("$at $now $w", A.expired(at, now, w), A.expiredKt(at, now, w)) }
        val plans = listOf(emptyList(), listOf("Search flights", "Book the cheapest one", "Email Anna the receipt", "Delete old drafts", "Post it on X", "Read the page"), listOf("", "other"))
        diffs("planKindsOf") {
            for (steps in plans) for (guess in listOf<((String) -> String?)?>(null, { BotExtras.Rules.guessCategoryKt(it) }, { if (it.length > 12) "purchase" else null })) {
                eq("$steps", A.planKindsOf(steps, guess), A.planKindsOfKt(steps, guess))
            }
        }

        val T = TriggerRules
        val tf = fixture("trigger-fixtures.json")
        val bots = (list(tf, "awake").map { it.optJSONObject("bot") } + list(tf, "where").map { it.optJSONObject("bot") } +
            listOf(null, JSONObject(), JSONObject().put("home", "pc").put("triggers", JSONArray().put(JSONObject().put("type", "email").put("enabled", true))))).distinctBy { it.toString() }
        diffs("where") { for (b in bots) for (d in listOf("phone", "pc", "")) eq("$b $d", T.where(b, d), T.whereKt(b, d)) }
        diffs("awakeLabel") { for (b in bots) eq(b, T.awakeLabel(b), T.awakeLabelKt(b)) }
        diffs("watchable") { for (t in listOf("email", "price", "notification", "app", "file", "schedule", "manual", "remote", "thread", "")) for (d in listOf("phone", "pc", "any")) eq("$t $d", T.watchable(t, d), T.watchableKt(t, d)) }

        val H = ThreadRules
        val thf = fixture("threads-fixtures.json")
        val raws = (thf.keys().asSequence().flatMap { k -> (thf.opt(k) as? JSONArray)?.let { a -> (0 until a.length()).mapNotNull { (a.opt(it) as? JSONObject)?.optJSONObject("thread") } } ?: emptyList() }.toList() +
            listOf(JSONObject(), JSONObject().put("id", "direct:b1").put("messages", JSONArray().put(JSONObject().put("id", "m").put("at", "12").put("text", "hi").put("mission", false))),
                JSONObject().put("title", "x".repeat(100)).put("participants", JSONArray().put("b2").put("atlas").put("b2").put(3)).put("custom", 1).put("links", JSONArray().put("l")).put("updatedAt", " 7 "),
                JSONObject().put("messages", JSONArray().put(JSONObject().put("id", "k").put("kind", "approval").put("from", "b1")).put(JSONObject().put("text", "no id")))))
        fun th(t: ThreadRules.Thread) = t.json().toString()
        diffs("cleanThread") { for (r in raws) for (now in listOf(0L, 99L)) eq(r, th(H.cleanThread(copy(r), now, "gen")), th(H.cleanThreadKt(copy(r), now, "gen"))) }
        val threads = raws.map { H.cleanThreadKt(copy(it), 1, "gen") }
        val tbots = listOf(ThreadRules.Bot("b1", "Research Bot"), ThreadRules.Bot("b2", "Ana"))
        diffs("botTurnsSinceUser") { for (t in threads + listOf<ThreadRules.Thread?>(null)) eq(t?.id, H.botTurnsSinceUser(t), H.botTurnsSinceUserKt(t)) }
        diffs("transcript") { for (t in threads) for (max in listOf(10, 60, 6000)) eq("${t.id} $max", H.transcript(t, tbots, max), H.transcriptKt(t, tbots, max)) }

        val P = SyncPlan
        diffs("mineWins") { for (a in listOf(0L, 5L, 9L)) for (b in listOf(0L, 5L, 9L)) for ((me, them) in listOf("a" to "b", "b" to "a", "x" to "x", "Phone" to "phone")) eq("$a $b $me $them", P.mineWins(a, me, b, them), P.mineWinsKt(a, me, b, them)) }
        val now = 1764633600000L
        val recents = listOf(emptyList(), listOf((now - 3_600_000) to 5L, (now - 1000) to 9L, (now + 3_600_000) to 11L), List(30) { (now - it * 60_000L) to it.toLong() })
        diffs("advance") { for (c in listOf(0L, 7L, 50L)) for (r in recents) eq("$c $r", P.advance(c, r, now), P.advanceKt(c, r, now)) }
        diffs("alreadyTaken") { for (a in listOf(0L, 5L, 9L)) for (b in listOf(-1L, 0L, 5L, 9L)) eq("$a $b", P.alreadyTaken(a, b), P.alreadyTakenKt(a, b)) }
        val sizes = listOf(emptyList(), listOf(10, 20), List(450) { 100 }, listOf(1_000_000, 900_000, 5, 1_799_999, 1), List(10) { 400_000 })
        diffs("batches") { for (z in sizes) eq(z.size, P.batches(z), P.batchesKt(z)) }
        diffs("presenceDue") { for (l in listOf(0L, -3L, now - 1, now - 600_000, now - 6_000_000, now + 5)) eq(l, P.presenceDue(l, now), P.presenceDueKt(l, now)) }

        val R = TradeRules
        val tfx = fixture("trade-fixtures.json")
        diffs("protectsPosition") {
            for (c in tfx.getJSONArray("protects").let { a -> List(a.length()) { a.getJSONObject(it) } }) {
                val o = c.optJSONObject("order"); val p = c.optJSONArray("positions")
                eq(c, R.protectsPosition(o, p), R.protectsPositionKt(o, p))
                assertEquals(c.toString(), c.getBoolean("want"), R.protectsPosition(o, p))
            }
        }
        diffs("money") { for (x in listOf(0.0, 1.0, 1.005, 2.675, -3.5, 1234567.891, 1e-9, -0.004, Double.NaN, Double.POSITIVE_INFINITY, 0.125, 99.995)) eq(x, R.money(x), R.moneyKt(x)) }
        val states = listOf(JSONObject(), JSONObject().put("killed", true).put("killedAt", 5), JSONObject().put("killed", false).put("killedAt", 5).put("resumedAt", 9).put("stopId", "s1"),
            JSONObject().put("stopId", "").put("killed", true), JSONObject().put("stopId", 3).put("killed", "true"))
        diffs("stopRecord") { for (st in states) eq(st, R.stopRecord(copy(st)!!), R.stopRecordKt(copy(st)!!)) }
        // (the list is the app's own stop ids; JavaScript keeps a non-string entry, Kotlin dropped it)
        val stops = listOf(null, JSONArray(), JSONArray().put("a").put("b"), JSONArray(List(25) { "s$it" }), JSONArray().put("a").put("a"))
        diffs("addStop") { for (s in stops) for (id in listOf("a", "new", "s3")) eq("$s $id", R.addStop(s?.let { JSONArray(it.toString()) }, id), R.addStopKt(s?.let { JSONArray(it.toString()) }, id)) }
    }

    // ---------------------------------------------------------------- the bot's browser and files

    @Test
    fun browserAndFilesMatchTheirKotlinCopies() {
        val B = BrowserRules
        val cds = listOf(null, "", "attachment", "attachment; filename=\"report.pdf\"", "inline; filename=a b.txt", "attachment; filename*=UTF-8''na%C3%AFve.csv",
            "attachment; FILENAME=\"x;y.zip\"", "attachment; filename*=utf-8'en'%E2%82%AC.txt; filename=\"fallback.txt\"")
        diffs("nameFromDisposition") { for (c in cds) eq(c, B.nameFromDisposition(c), B.nameFromDispositionKt(c)) }
        val els = JSONArray().put(JSONObject().put("n", 1).put("kind", "button").put("label", "  Search   now ").put("inForm", true))
            .put(JSONObject().put("n", 2).put("kind", "link").put("label", "Checkout").put("href", "https://shop.example/checkout"))
            .put(JSONObject().put("n", 3).put("kind", "input").put("label", "Email").put("value", "").put("disabled", true))
            .put(JSONObject().put("n", 4).put("label", "Remember me").put("checked", false).put("href", "javascript:void(0)"))
            .put(JSONObject().put("n", 12).put("kind", "button").put("label", "Pay £20.00"))
        val pages = listOf(JSONObject(), JSONObject().put("title", "Shop").put("url", "https://shop.example/").put("elements", els).put("more", 3)
            .put("text", "Hello   world\n\n\n\nBuy  things " + "x".repeat(300)), JSONObject().put("password", true).put("captcha", true).put("title", " ").put("text", "short"))
        diffs("pageText") { for (p in pages) for (n in listOf(10, 100, 4000)) eq("${p.optString("title")} $n", B.pageText(p, n), B.pageTextKt(p, n)) }
        val parsed = B.parseElements(els)
        diffs("pick") { for (t in listOf("", "1", "[12]", " 2 ", "99", "search now", "SEARCH", "pay", "remember", "nothing", "[x]")) eq(t, B.pick(t, parsed)?.n, B.pickKt(t, parsed)?.n) }
        val signals = listOf(BrowserRules.Signals(), BrowserRules.Signals("https://shop.example/checkout/pay", false, "Continue", ""),
            BrowserRules.Signals("https://x.example/a", true, "", ""), BrowserRules.Signals("https://x.example/a", false, "Place order", "card number"),
            BrowserRules.Signals("https://x.example/payment-methods", false, "", ""), BrowserRules.Signals("https://x.example", false, "Delete account", "Total: $20"),
            // a page that couldn't be checked counts as a payment page, and is said as it is (0.11.5)
            BrowserRules.Signals("https://news.example/a", false, "", "", unread = true), BrowserRules.Signals("https://shop.example/checkout", true, "", "", unread = true))
        val tools = listOf("browser_click", "browser_type", "browser_press", "browser_select", "browser_fill_login", "browser_open", "")
        diffs("moneyRisk") { for (t in tools) for (sg in signals) eq("$t ${sg.url}", B.moneyRisk(t, sg), B.moneyRiskKt(t, sg)) }
        val bargs = listOf(JSONObject().put("target", "Next"), JSONObject().put("text", "hi").put("submit", true), JSONObject().put("option", "Large"),
            JSONObject().put("key", "Enter"), JSONObject().put("entry", "Amazon"))
        diffs("approval") { for (t in tools) for (sg in signals) for (a in bargs) for (inForm in listOf(false, true)) {
            eq("$t ${sg.url} ${sg.unread} $a", B.approval(t, JSONObject(a.toString()), "Buy now", inForm, "shop.example", sg), B.approvalKt(t, JSONObject(a.toString()), "Buy now", inForm, "shop.example", sg))
        } }
        diffs("riskText") { for (l in listOf(null, "", "Buy now")) for (sg in signals) eq("$l ${sg.url}", B.riskText(l, sg), B.riskTextKt(l, sg)) }
        diffs("host") { for (u in listOf("", "https://www.Amazon.com/x", "http://sub.example.org:8080/p?q", "not a url", "https://user@host.io", "file:///etc/x", "https://[::1]/")) eq(u, B.host(u), B.hostKt(u)) }

        val F = BotFileRules
        diffs("size") { for (n in listOf(0L, 1023L, 1024L, 1048575L, 1048576L, 1572864L, 5_000_000_000L)) eq(n, F.size(n), F.sizeKt(n)) }
        val tables = listOf(null, JSONArray(), JSONArray().put(JSONObject().put("title", "T").put("columns", JSONArray().put("a").put(2)).put("rows", JSONArray().put(JSONArray().put(1).put("x")).put(JSONArray().put(JSONObject.NULL).put(2.5)))))
        val charts = listOf(null, JSONArray().put(JSONObject().put("type", "bar").put("title", "C").put("labels", JSONArray().put("a")).put("series", JSONArray().put(JSONObject().put("name", "s").put("data", JSONArray().put(1).put("2").put("x"))))))
        diffs("cleanSpec") { for (t in tables) for (c in charts) for (title in listOf("", "Report " + "x".repeat(300))) eq("$t $c", F.cleanSpec(title, "intro", t?.let { JSONArray(it.toString()) }, c?.let { JSONArray(it.toString()) }),
            F.cleanSpecKt(title, "intro", t?.let { JSONArray(it.toString()) }, c?.let { JSONArray(it.toString()) })) }
        val rowsets = listOf(emptyList(), listOf(listOf("a", "b,c", "d\"e"), listOf("1", "", " x ")), listOf(listOf("=SUM(A1)", "007", "1e5", "-0.5", "line\nbreak")))
        diffs("toCsv") { for (r in rowsets) eq(r, F.toCsv(r), F.toCsvKt(r)) }
        val sheets = listOf(emptyList(), listOf("Data" to rowsets[1]), listOf("A/B:C*?" to rowsets[2], "a/b:c*?" to rowsets[1], "" to emptyList()))
        fun unzip(b: ByteArray): Map<String, String> = java.util.zip.ZipInputStream(b.inputStream()).use { z -> generateSequence { z.nextEntry }.associate { it.name to z.readBytes().toString(Charsets.UTF_8) } }
        diffs("xlsx") { for (sh in sheets) eq(sh.map { it.first }, unzip(F.xlsx(sh)).toSortedMap().toString(), F.xlsxFilesKt(sh).toSortedMap().toString()) }
        // (built fresh each time, not copied through text: desktop org.json reads 1.0E20 back as a BigDecimal, Android's as a Double)
        fun argsList() = listOf(JSONObject(), JSONObject().put("columns", JSONArray().put("a").put("b")).put("rows", JSONArray().put(JSONArray().put(1).put(2.5)).put(JSONArray().put(true).put(JSONObject.NULL))),
            JSONObject().put("sheets", JSONArray().put(JSONObject().put("name", "One").put("columns", JSONArray().put("x")).put("rows", JSONArray().put(JSONArray().put(1e20)))).put(JSONObject().put("rows", JSONArray()))))
        diffs("sheetsFrom") { for (i in argsList().indices) eq(i, F.sheetsFrom("Title", argsList()[i]), F.sheetsFromKt("Title", argsList()[i])) }
        diffs("footer") { for (m in listOf(emptyList(), listOf("a.csv"), List(15) { "f$it.txt" })) eq(m.size, F.footer(m), F.footerKt(m)) }
        fun parts(l: List<BotFileRules.Part>) = l.map { when (it) { is BotFileRules.Part.Text -> "T:" + it.md; is BotFileRules.Part.Table -> "G:" + it.rows } }
        val mds = listOf("", "plain", "intro\n| a | b |\n|---|:-:|\n| 1 | 2 |\n| 3 |\nafter", "```\n| a | b |\n|---|---|\n```", "| x |\r\n| - |\r\n| y |", "|a|b|\n|--|--|")
        diffs("split") { for (m in mds) eq(m, parts(F.split(m)), parts(F.splitKt(m))) }
    }
}
