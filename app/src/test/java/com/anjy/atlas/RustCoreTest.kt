package com.anjy.atlas

import com.anjy.atlas.rust.Said
import com.anjy.atlas.rust.coreVersion
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.After
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import java.io.File
import com.anjy.atlas.rust.consent as rustConsent
import com.anjy.atlas.rust.userSaid as rustUserSaid

/**
 * The Rust core (rust/, docs/rewrite/ARCHITECTURE.md) called from Kotlin through its generated UniFFI bindings, the
 * way the app calls it (RustCore): every fixture case gives the recorded answer, and the same answer as the phone's
 * own Kotlin copy of the rule (the fallback, kept until phase 8). The other unit tests (AutonomyTest, TradeRulesTest…)
 * now run through the Rust core too, since the rule objects call it; this one holds the Kotlin copies to it.
 */
class RustCoreTest {
    private fun fixture(name: String): JSONObject {
        var dir: File? = File(System.getProperty("user.dir") ?: ".").absoluteFile
        while (dir != null && !File(dir, "tools/$name").exists()) dir = dir.parentFile
        return JSONObject(File(dir!!, "tools/$name").readText())
    }
    // Every comparison goes through the switched functions, which answer from Kotlin when the Rust call or its reader
    // fails; a misnamed rule or a shape mismatch would then compare Kotlin with Kotlin. So no test may fall back.
    @Before fun countFallbacks() { RustCore.forceKotlin = false; RustCore.fallbacks.set(0) }
    @After fun noFallbacks() = assertEquals("Rust calls that fell back to Kotlin", 0, RustCore.fallbacks.get())

    private val fx: JSONObject by lazy { fixture("bots2-fixtures.json") }
    private fun list(o: JSONObject, k: String): List<JSONObject> = o.getJSONArray(k).let { a -> List(a.length()) { a.getJSONObject(it) } }
    private fun differences(rule: String, diffs: List<String>, total: Int) {
        assertTrue("$rule: no cases", total > 0)
        assertTrue("$rule: ${diffs.size} differences in $total cases:\n" + diffs.take(40).joinToString("\n"), diffs.isEmpty())
    }
    /** Structural JSON equality (Android's org.json, which the compiler sees, has no `similar`). */
    private fun Any?.similar(o: Any?): Boolean = when {
        this is JSONObject && o is JSONObject -> length() == o.length() && keys().asSequence().all { o.has(it) && opt(it).similar(o.opt(it)) }
        this is org.json.JSONArray && o is org.json.JSONArray -> length() == o.length() && (0 until length()).all { opt(it).similar(o.opt(it)) }
        this is Number && o is Number -> toDouble() == o.toDouble()
        else -> this == o
    }
    private fun cases(k: String): List<JSONObject> = fx.getJSONArray(k).let { a -> List(a.length()) { a.getJSONObject(it) } }

    @Test
    fun theCoreLoads() {
        assertTrue(coreVersion().isNotEmpty())
        assertTrue(RustCore.enabled)
        assertTrue("first call ${RustCore.firstCallMs} ms", RustCore.firstCallMs >= 0)
        println("RustCore: ${RustCore.status()}")
        // an unknown rule is an error the app catches (its Kotlin copy answers), never a crash
        assertTrue(runCatching { com.anjy.atlas.rust.rulesCall("no.such.rule", "{}") }.isFailure)
        assertEquals(null, RustCore.call("no.such.rule", JSONObject()))
        assertEquals("that call is counted as a fallback", 1, RustCore.fallbacks.getAndSet(0))
    }

    @Test
    fun theKotlinSwitchFallsBack() {
        RustCore.forceKotlin = true
        try { assertEquals(Crew.consentKt("yes"), Crew.consent("yes")) } finally { RustCore.forceKotlin = false }
    }

    // ---------------------------------------------------------------- autonomy (AutonomyRules.kt)

    private fun nul(o: JSONObject, k: String): String? = if (!o.has(k) || o.isNull(k)) null else o.optString(k)
    private fun strs(a: org.json.JSONArray?): List<String> = if (a == null) emptyList() else List(a.length()) { a.optString(it) }
    private fun map(o: JSONObject?): Map<String, String> = o?.keys()?.asSequence()?.associateWith { o.optString(it) } ?: emptyMap()
    private fun grant(g: JSONObject) = AutonomyRules.Grant(g.optString("kind"), g.optString("scope"), nul(g, "botId"), nul(g, "missionId"), nul(g, "day"), g.optLong("at"))
    private fun policy(o: JSONObject?): AutonomyRules.Policy? = o?.let { p ->
        AutonomyRules.Policy(nul(p, "level"), map(p.optJSONObject("botLevels")),
            p.optJSONArray("grants")?.let { a -> List(a.length()) { grant(a.getJSONObject(it)) } } ?: emptyList(),
            map(p.optJSONObject("modes")), strs(p.optJSONArray("recipients")), strs(p.optJSONArray("suggested")))
    }

    @Test
    fun autonomyMatchesTheFixturesAndAutonomyRulesKt() {
        val af = fixture("autonomy-fixtures.json")
        val policies = af.getJSONArray("policies").let { a -> List(a.length()) { policy(a.optJSONObject(it)) } }
        val diffs = mutableListOf<String>()
        val decide = list(af, "decide")
        for (c in decide) {
            val w = c.getJSONObject("where"); val p = policies[c.getInt("policy")]
            val args = listOf(c.getString("kind"), w.optBoolean("mustAsk"), nul(w, "botId"), nul(w, "missionId"), nul(w, "day"))
            val plan = w.optJSONArray("planKinds")?.let { strs(it) }
            val rust = AutonomyRules.decide(p, c.getString("kind"), w.optBoolean("mustAsk"), nul(w, "botId"), nul(w, "missionId"), nul(w, "day"), plan)
            val kt = AutonomyRules.decideKt(p, c.getString("kind"), w.optBoolean("mustAsk"), nul(w, "botId"), nul(w, "missionId"), nul(w, "day"), plan)
            val out = c.getJSONObject("out")
            if (rust.act != out.getString("act") || rust.why != out.getString("why") || rust.tier != out.getString("tier") || rust.kind != out.getString("kind")) diffs += "fixture $args: $rust"
            if (rust != kt) diffs += "Kotlin $args: Rust $rust, Kotlin $kt"
        }
        for (c in list(af, "kindFor")) {
            val x = c.getJSONObject("ctx")
            val ctx = AutonomyRules.Ctx(strs(x.optJSONArray("known")), x.optBoolean("replyThread"), nul(x, "to"), x.optBoolean("live"), x.optBoolean("money"), x.optString("what"))
            val rust = AutonomyRules.kindFor(nul(c, "tool"), map(c.getJSONObject("args")), nul(c, "category"), ctx)
            if (rust != c.getString("out")) diffs += "fixture kindFor $c: $rust"
            if (rust != AutonomyRules.kindForKt(nul(c, "tool"), map(c.getJSONObject("args")), nul(c, "category"), ctx)) diffs += "Kotlin kindFor $c"
        }
        for (c in list(af, "makeGrant")) {
            val o = c.getJSONObject("o")
            val r = AutonomyRules.makeGrant(c.getString("kind"), c.getString("scope"), nul(o, "botId"), nul(o, "missionId"), nul(o, "day"), 7)
            val k = AutonomyRules.makeGrantKt(c.getString("kind"), c.getString("scope"), nul(o, "botId"), nul(o, "missionId"), nul(o, "day"), 7)
            if (r != k) diffs += "makeGrant $c: Rust $r, Kotlin $k"
        }
        for (c in list(af, "canChangeLevel")) {
            val o = c.getJSONObject("o")
            val r = AutonomyRules.canChangeLevel(c.getString("from"), c.getString("to"), o.optBoolean("byTap"), o.optBoolean("consentYes"))
            if (r != AutonomyRules.canChangeLevelKt(c.getString("from"), c.getString("to"), o.optBoolean("byTap"), o.optBoolean("consentYes"))) diffs += "canChangeLevel $c: $r"
        }
        differences("autonomy", diffs, decide.size)
    }

    // ---------------------------------------------------------------- trade (TradeRules.kt)

    @Test
    fun tradeMatchesTheFixturesAndTradeRulesKt() {
        val tf = fixture("trade-fixtures.json")
        val diffs = mutableListOf<String>()
        val cases = list(tf, "cases") + list(fixture("trade-number-fixtures.json"), "cases")   // and the absurd numbers (R26)
        for (c in cases) {
            val plan = c.optJSONObject("plan")
            val r = TradeRules.check(c.getJSONObject("order"), c.getJSONObject("inst"), c.getJSONObject("market"), c.getJSONObject("account"), c.getJSONObject("state"), plan)
            val k = TradeRules.checkKt(c.getJSONObject("order"), c.getJSONObject("inst"), c.getJSONObject("market"), c.getJSONObject("account"), c.getJSONObject("state"), plan)
            val e = c.getJSONObject("expect"); val name = c.getString("name")
            if (r.ok != e.getBoolean("ok")) diffs += "fixture $name: ok ${r.ok}"
            if (r.ok != k.ok || r.reasons.map { it.code } != k.reasons.map { it.code } || r.reasons.map { it.text } != k.reasons.map { it.text }) diffs += "Kotlin $name: reasons ${r.reasons.map { it.code }} vs ${k.reasons.map { it.code }}"
            if (r.ok && k.ok && (r.order.toString() != k.order.toString() || r.needsApproval != k.needsApproval || r.summary != k.summary || r.coveredByPlan != k.coveredByPlan || r.coveredByLimits != k.coveredByLimits))
                diffs += "Kotlin $name: ${r.order} ${r.summary} vs ${k.order} ${k.summary}"
        }
        for (c in tf.getJSONArray("symbols").let { a -> List(a.length()) { a.getJSONArray(it) } })
            if (TradeRules.symbolAllowed(c.getString(0), c.getString(1)) != c.getBoolean(2) || TradeRules.symbolAllowedKt(c.getString(0), c.getString(1)) != c.getBoolean(2)) diffs += "symbol $c"
        val ss = tf.getJSONObject("stopSync")
        for (c in list(ss, "fromOther")) {
            val r = TradeRules.stopFromOther(c.getJSONObject("state"), c.optJSONObject("rec"))
            if (r != TradeRules.stopFromOtherKt(c.getJSONObject("state"), c.optJSONObject("rec"))) diffs += "stopFromOther ${c.optString("name")}: $r"
        }
        differences("trade", diffs, cases.size)
    }

    @Test
    fun consentMatchesTheFixturesAndCrewKt() {
        val all = cases("consent")
        val diffs = mutableListOf<String>()
        for (c in all) {
            val text = c.getString("text")
            val want = c.getJSONObject("out")
            val rust = rustConsent(text)
            val kotlin = Crew.consentKt(text)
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
            assertEquals("Crew.kt and Rust disagree on ${JSONObject.quote(text)}", Crew.userSaidKt(text), rust)
        }
    }
    // ---------------------------------------------------------------- when (core/When.kt)

    @Test
    fun whenMatchesTheFixturesAndWhenKt() {
        val af = fixture("accuracy-fixtures.json")
        val diffs = mutableListOf<String>()
        val cases = list(af, "when")
        for (c in cases) {
            val z = java.time.ZoneId.of(c.getString("tz"))
            val r = com.anjy.atlas.core.When.resolve(c.getString("input"), c.getLong("now"), z)
            val k = com.anjy.atlas.core.When.resolveKt(c.getString("input"), c.getLong("now"), z)
            if (r != k) diffs += "${c.getString("input")} @ ${c.getString("nowLocal")} ${c.getString("tz")}: Rust $r, Kotlin $k"
        }
        differences("when", diffs, cases.size)
    }

    // ---------------------------------------------------------------- triggers (TriggerRules.kt)

    @Test
    fun triggersMatchTheFixturesAndTriggerRulesKt() {
        val tf = fixture("trigger-fixtures.json")
        val diffs = mutableListOf<String>()
        val clean = list(tf, "clean")
        for (c in clean) {
            val r = TriggerRules.cleanTrigger(c.getJSONObject("input"), c.getInt("i"))
            val k = TriggerRules.cleanTriggerKt(c.getJSONObject("input"), c.getInt("i"))
            if (!r.similar(k)) diffs += "clean ${c.getJSONObject("input")}: Rust $r, Kotlin $k"
            if (TriggerRules.summary(r) != TriggerRules.summaryKt(r)) diffs += "summary $r: ${TriggerRules.summary(r)} vs ${TriggerRules.summaryKt(r)}"
        }
        for (c in list(tf, "goal")) {
            val bot = c.getJSONObject("bot"); val t = c.getJSONObject("trigger"); val ev = c.getJSONObject("event")
            if (TriggerRules.goalFor(bot, t, ev) != TriggerRules.goalForKt(bot, t, ev)) diffs += "goal $c"
        }
        for (c in list(tf, "glob")) {
            val r = TriggerRules.globMatch(c.getString("pattern"), c.getString("name"))
            if (r != c.getBoolean("out") || r != TriggerRules.globMatchKt(c.getString("pattern"), c.getString("name"))) diffs += "glob $c"
        }
        var s1 = JSONObject(); var s2 = JSONObject()
        for (c in list(tf, "dedupe")) {
            val r = TriggerRules.dedupe(s1, c.getString("key"), c.getLong("at")); val k = TriggerRules.dedupeKt(s2, c.getString("key"), c.getLong("at"))
            s1 = r.state; s2 = k.state
            if (r.value != c.getBoolean("fresh") || r.value != k.value) diffs += "dedupe $c"
        }
        s1 = JSONObject(); s2 = JSONObject()
        for (c in list(tf, "rate")) {
            val r = TriggerRules.rateAllow(s1, "b|t", 2, c.getLong("at")); val k = TriggerRules.rateAllowKt(s2, "b|t", 2, c.getLong("at"))
            s1 = r.state; s2 = k.state
            if (r.value != c.getBoolean("ok") || r.value != k.value) diffs += "rate $c"
        }
        for (c in list(tf, "notification")) {
            val n = c.getJSONObject("n").let { TriggerRules.Note(it.optString("pkg"), it.optString("app"), it.optString("title"), it.optString("text")) }
            if (TriggerRules.notificationMatches(c.getJSONObject("cfg"), n) != TriggerRules.notificationMatchesKt(c.getJSONObject("cfg"), n)) diffs += "notification $c"
        }
        val price = tf.getJSONObject("price"); var p1: JSONObject? = JSONObject(); var p2: JSONObject? = JSONObject()
        for (st in list(price, "steps")) {
            val r = TriggerRules.priceEvents(p1, st.opt("price"), st.getLong("at"), price.getJSONObject("cfg"))
            val k = TriggerRules.priceEventsKt(p2, st.opt("price"), st.getLong("at"), price.getJSONObject("cfg"))
            p1 = r.state; p2 = k.state
            if (r.value.map { it.optString("key") } != k.value.map { it.optString("key") } || r.value.map { it.optString("title") } != k.value.map { it.optString("title") }) diffs += "price step $st"
        }
        differences("triggers", diffs, clean.size)
    }

    // ---------------------------------------------------------------- threads (ThreadRules.kt)

    @Test
    fun threadsMatchTheFixturesAndThreadRulesKt() {
        val hf = fixture("threads-fixtures.json")
        val bots = list(hf, "bots").map { ThreadRules.Bot(it.getString("id"), it.getString("name")) }
        val diffs = mutableListOf<String>()
        val mentions = list(hf, "mentions")
        for (c in mentions) {
            val t = c.getString("text")
            if (ThreadRules.mentionsIn(t, bots) != ThreadRules.mentionsInKt(t, bots)) diffs += "mentions $t: ${ThreadRules.mentionsIn(t, bots)} vs ${ThreadRules.mentionsInKt(t, bots)}"
            if (ThreadRules.stripMentions(t, bots) != ThreadRules.stripMentionsKt(t, bots)) diffs += "strip $t: ${ThreadRules.stripMentions(t, bots)} vs ${ThreadRules.stripMentionsKt(t, bots)}"
        }
        for (c in list(hf, "decide")) {
            val t = ThreadRules.cleanThread(c.getJSONObject("thread")); val m = ThreadRules.cleanMessage(c.getJSONObject("msg"))
            val r = ThreadRules.decide(t, m, bots); val k = ThreadRules.decideKt(t, m, bots)
            if (r.starts != k.starts || r.waiting != k.waiting || r.hint != k.hint) diffs += "decide ${c.getString("name")}: ${r.starts} ${r.waiting} vs ${k.starts} ${k.waiting}"
        }
        differences("threads", diffs, mentions.size)
    }

    // ---------------------------------------------------------------- sync plan (SyncPlan.kt)

    @Test
    fun syncPlanMatchesTheFixturesAndSyncPlanKt() {
        val sf = fixture("sync-fixtures.json")
        val diffs = mutableListOf<String>()
        val stamp = list(sf, "stamp")
        for (c in stamp) {
            fun run(rust: Boolean): Pair<JSONObject, JSONObject> {
                val sent = JSONObject(c.getJSONObject("sent").toString()); val dirty = JSONObject(c.getJSONObject("dirty").toString())
                val lo = c.getJSONObject("local"); val local = lo.keys().asSequence().associateWith { lo.getJSONObject(it).let { l -> SyncPlan.Local(l.getString("fp"), l.getLong("ownTime")) } }
                val go = c.getJSONObject("gone"); val gone = go.keys().asSequence().associateWith { go.getLong(it) }
                val skip = RustCore.strings(c.getJSONArray("skip")).toSet(); val extra = RustCore.strings(c.getJSONArray("extraImplicit")).toSet()
                if (rust) SyncPlan.stamp(sent, dirty, local, gone, c.getLong("now"), c.getBoolean("first"), skip, extra)
                else SyncPlan.stampKt(sent, dirty, local, gone, c.getLong("now"), c.getBoolean("first"), skip, extra)
                return sent to dirty
            }
            val r = run(true); val k = run(false)
            if (!r.first.similar(c.getJSONObject("expectSent")) || !r.second.similar(c.getJSONObject("expectDirty"))) diffs += "fixture stamp ${c.getString("name")}: ${r.first} ${r.second}"
            if (!r.first.similar(k.first) || !r.second.similar(k.second)) diffs += "Kotlin stamp ${c.getString("name")}: ${r.second} vs ${k.second}"
        }
        for (c in list(sf, "problem")) {
            val r = SyncPlan.problem(c.getInt("status"), c.getString("body")); val k = SyncPlan.problemKt(c.getInt("status"), c.getString("body"))
            if (r.kind != k.kind || r.text != k.text || r.fix != k.fix) diffs += "problem $c"
        }
        for (c in list(sf, "profileOf")) if (!SyncPlan.profileOf(c.getJSONObject("settings")).similar(SyncPlan.profileOfKt(c.getJSONObject("settings")))) diffs += "profileOf $c"
        for (c in list(sf, "untouchedProfile")) {
            val r = SyncPlan.untouchedProfile(c.getJSONObject("profile"))
            if (r != c.getBoolean("want") || r != SyncPlan.untouchedProfileKt(c.getJSONObject("profile"))) diffs += "untouched ${c.getString("name")}"
        }
        differences("sync plan", diffs, stamp.size)
    }

    // ---------------------------------------------------------------- the smaller rules (plain, attach, link, around, updates, mail, ui shape, browser, files)

    @Test
    fun theSmallerRulesMatchTheirKotlinCopies() {
        val diffs = mutableListOf<String>()
        var n = 0
        fun same(what: String, a: Any?, b: Any?) { n++; if (a != b) diffs += "$what: Rust $a, Kotlin $b" }
        for (c in fixture("accuracy-fixtures.json").getJSONArray("plain").let { a -> List(a.length()) { a.getJSONArray(it) } }) {
            val t = c.getString(0)
            same("plain.reply $t", Plain.reply(t), Plain.replyKt(t)); same("plain.memory $t", Plain.memory(t), Plain.memoryKt(t)); same("plain.spoken $t", Plain.spoken(t), Plain.spokenKt(t))
        }
        val at = fixture("attach-fixtures.json")
        for (c in at.getJSONArray("kinds").let { a -> List(a.length()) { a.getJSONArray(it) } }) same("attach.kind $c", AttachRules.kind(c.getString(0), c.getString(1)), AttachRules.kindKt(c.getString(0), c.getString(1)))
        for (c in at.getJSONArray("routes").let { a -> List(a.length()) { a.getJSONArray(it) } })
            same("attach.route $c", AttachRules.route(c.getString(0), c.getLong(1), c.getString(2), c.getInt(3)), AttachRules.routeKt(c.getString(0), c.getLong(1), c.getString(2), c.getInt(3)))
        for (c in list(fixture("link-fixtures.json"), "inputs"))
            same("link.input $c", LinkCore.inputPlan(c.getJSONObject("input"), c.getInt("w"), c.getInt("h"))?.toString(), LinkCore.inputPlanKt(c.getJSONObject("input"), c.getInt("w"), c.getInt("h"))?.toString())
        for (c in list(fixture("around-fixtures.json"), "cases")) {
            val f = c.getJSONObject("facts"); val x = c.getJSONObject("ctx")
            same("around.now ${c.getString("name")}", com.anjy.atlas.core.Around.nowLine(f), com.anjy.atlas.core.Around.nowLineKt(f))
            same("around.alerts ${c.getString("name")}", com.anjy.atlas.core.Around.alerts(f, x).map { it.key to it.text }, com.anjy.atlas.core.Around.alertsKt(f, x).map { it.key to it.text })
            same("around.detail ${c.getString("name")}", com.anjy.atlas.core.Around.detail(f), com.anjy.atlas.core.Around.detailKt(f))
        }
        val uf = fixture("updates-fixtures.json")
        for (c in list(uf, "compare")) same("updates.compare $c", com.anjy.atlas.core.Updates.compareVersions(c.getString("a"), c.getString("b")), com.anjy.atlas.core.Updates.compareVersionsKt(c.getString("a"), c.getString("b")))
        for (c in list(uf, "launch")) {
            val last = if (c.isNull("last")) null else c.getString("last")
            val r = com.anjy.atlas.core.Updates.launchState(last, c.getString("current"), c.getBoolean("hadData")); val k = com.anjy.atlas.core.Updates.launchStateKt(last, c.getString("current"), c.getBoolean("hadData"))
            same("updates.launch $c", r.kind to r.from, k.kind to k.from)
        }
        val mf = fixture("mail-fixtures.json")
        for (c in list(mf, "htmlToText")) same("mail.html ${c.getString("in")}", MailText.htmlToText(c.getString("in")), MailText.htmlToTextKt(c.getString("in")))
        for (c in list(mf, "stripQuoted")) {
            val r = MailText.stripQuoted(c.getString("in")); val k = MailText.stripQuotedKt(c.getString("in"))
            same("mail.strip ${c.getString("in")}", r.text to r.hidden, k.text to k.hidden)
        }
        for (c in list(mf, "splitAddresses")) same("mail.split ${c.getString("in")}", MailText.splitAddresses(c.getString("in")), MailText.splitAddressesKt(c.getString("in")))
        for (l in listOf("Now: Code Atlas", "23:30 stretch", "- **Blocked:** Fix bike", "• 8.05 – Gym", "Done today: 1", "Here's your day:", "https://example.com/page", "", "This sentence has far too many words before its colon: really"))
            same("uishape.row $l", UiShape.row(l), UiShape.rowKt(l))
        for (u in listOf("https://example.com", "http://127.0.0.1:8080/x", "example.com/a?b=1", "shop.example.co.uk:8443/p", "http://news.example.com/a", "localhost:8000/t", "javascript:alert(1)", "file:///sdcard/x", "intent://scan#Intent;end", "", "hello world", "https://", "notadomain"))
            same("browser.normalizeUrl $u", BrowserRules.normalizeUrl(u), BrowserRules.normalizeUrlKt(u))
        for (f in listOf("https://x.com/files/report.pdf?token=1#p", "my%20file.pdf", "../../etc/passwd", "", "...", "a:b*c.txt", "x".repeat(300) + ".pdf", "100%.txt"))
            same("browser.safeFileName $f", BrowserRules.safeFileName(f), BrowserRules.safeFileNameKt(f))
        val none = JSONObject()
        for ((tool, label) in listOf("browser_click" to "Place order", "browser_click" to "Next page", "browser_click" to null, "browser_fill_login" to null, "browser_press" to "Comment"))
            same("browser.approval $tool $label", BrowserRules.approval(tool, JSONObject().put("key", "Enter"), label, true, "shop.com"), BrowserRules.approvalKt(tool, JSONObject().put("key", "Enter"), label, true, "shop.com"))
        same("browser.approval money", BrowserRules.approval("browser_click", none, "Reply", false, "mail.example", BrowserRules.Signals(url = "https://mail.example/inbox", formText = "/orders/pay")),
            BrowserRules.approvalKt("browser_click", none, "Reply", false, "mail.example", BrowserRules.Signals(url = "https://mail.example/inbox", formText = "/orders/pay")))
        for (f in listOf("../../evil.txt", "..\\..\\evil.txt", "a:b.csv", "", "...", "Report.PDF", "nul.txt", "COM1.csv", "x/../../y.html")) same("files.fileName $f", BotFileRules.fileName(f), BotFileRules.fileNameKt(f))
        val csv = "Name,Note\r\n\"Pixel, 9a\",\"says \"\"hi\"\"\"\r\n\"two\nlines\",\" padded \"\r\n"
        same("files.parseCsv", BotFileRules.parseCsv(csv), BotFileRules.parseCsvKt(csv))
        differences("smaller rules", diffs, n)
    }

}
