package com.anjy.atlas

import android.content.Context
import android.content.ContextWrapper
import kotlinx.coroutines.runBlocking
import org.json.JSONArray
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertArrayEquals
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import java.io.File
import java.nio.file.Files

/**
 * The phone's plain settings files when they can't be read or are damaged (board R13): trading.json (accounts, the
 * user's limits, today's counts, the stop switch) and connections.json (the connection list). What couldn't be read is
 * never written over, unreadable limits mean no order, and a stop is never lost.
 *
 * The real [Trading] and [Connections] run, on real files in a temporary folder; a read error is a file this process
 * may not read. The broker is a stand-in that only counts: no exchange is ever contacted. The PC's half is
 * desktop/test/settingsfile.test.mjs.
 */
class SettingsFilesTest {
    private lateinit var dir: File
    private lateinit var ctx: Context
    private var placed = 0
    private var asked = 0
    private var onPlace: (() -> Unit)? = null
    @Volatile private var onCancel: (() -> Unit)? = null
    /** Called each time Atlas is about to use a file. */
    @Volatile private var onFiles: (() -> Unit)? = null
    private var open = listOf<JSONObject>()
    private var positions = "[]"
    private var price: () -> String = { """{"symbol":"BTCUSDT","bid":50000,"ask":50001,"last":50000}""" }
    private var equity: Any = 1000
    private var toClose: JSONObject? = null
    private var onRead: (() -> Unit)? = null
    private val cancelled = java.util.Collections.synchronizedList(mutableListOf<String>())
    private val trading get() = File(dir, "trading.json")
    private val connections get() = File(dir, "connections.json")

    private val broker = object : Trading.Broker {
        override fun inst(symbol: String): JSONObject { asked++; return JSONObject("""{"symbol":"${if (symbol == "ETHUSDT") symbol else "BTCUSDT"}","futures":false,"qtyStep":"0.000001","tickSize":"0.01","minQty":"0.000001","minNotional":"1"}""") }
        override fun quote(symbol: String): JSONObject { onRead?.invoke(); return JSONObject(price()) }
        override fun account() = JSONObject().put("equity", equity).put("positions", JSONArray(positions)).put("orders", JSONArray(open))
        override fun place(o: JSONObject, tag: String): Pair<String, List<String>> { onPlace?.invoke(); placed++; return "o1" to emptyList() }
        override fun cancel(id: String, symbol: String) { onCancel?.invoke(); if (id == "stuck") throw Trading.TradeError("busy."); cancelled.add(id) }
        override fun closeOrder(symbol: String): JSONObject = toClose ?: JSONObject().put("none", true)
        override fun history(days: Int): List<String> = emptyList()
    }

    private fun set(owner: Class<*>, name: String, value: Any?) {
        try { owner.getDeclaredField(name).apply { isAccessible = true }.set(null, value) } catch (_: NoSuchFieldException) {}
    }
    /** A fresh start of Atlas on the same files: nothing kept in memory. */
    private fun restart() {
        // what the Atlas before it was still doing ends with it: a thread of its own left over could read its files, or these, a moment later
        for (t in Thread.getAllStackTraces().keys.filter { it.name == "atlas-stop" || it.name == "atlas-stop-orders" }) { t.interrupt(); t.join(10_000); assertFalse("${t.name} still runs", t.isAlive) }
        for (f in listOf("data", "problem", "pendingStop", "lookingFor", "stopResult")) set(Trading::class.java, f, null)
        set(Trading::class.java, "finishing", false); set(Trading::class.java, "lookMs", 5_000L)
        set(Connections::class.java, "loaded", false); set(Connections::class.java, "problem", null); set(Connections::class.java, "aside", null)
        for (l in listOf("servers", "apis")) (Connections::class.java.getDeclaredField(l).apply { isAccessible = true }.get(null) as MutableList<*>).clear()
        brokers().clear(); brokers()["a:1"] = broker
    }
    @Suppress("UNCHECKED_CAST") private fun brokers() = Trading::class.java.getDeclaredField("brokers").apply { isAccessible = true }.get(null) as MutableMap<String, Trading.Broker>
    /** Every account there is gets the stand-in broker, so no order in these tests can ever reach a real exchange. */
    private fun standIns() { for (a in Trading.accounts(ctx)) brokers()[a.optString("id") + ":" + a.optLong("updatedAt")] = broker }
    @Before fun start() {
        dir = Files.createTempDirectory("atlas-settings").toFile()
        ctx = object : ContextWrapper(null) {
            override fun getFilesDir(): File { onFiles?.invoke(); return dir }
            override fun getApplicationContext(): Context = this
            override fun checkSelfPermission(permission: String): Int = -1   // no notifications
        }
        val ks = SealedStoresTest.Keystore2(); var n = 0
        val box = StoreKeys.box(ks, StoreKeys.TRADING) { StoreKeys.newAlias(StoreKeys.TRADING.prefix, 1_765_000_000_000L + ++n, byteArrayOf(0, 0, 0, n.toByte())) }
        set(Trading::class.java, "book", NamedBook(SealedFile(SealedStoresTest.MemDisk(), "trading-keys.enc", box, { main, parked -> StoreMerge.byName(main, parked) { true } }, {})))
        restart()
    }
    @After fun stop() { RustStandIn.pretend = null; onPlace = null; onCancel = null; onFiles = null; open = emptyList(); positions = "[]"; trading.setReadable(true); connections.setReadable(true); restart(); set(Trading::class.java, "book", null); (Trading::class.java.getDeclaredField("brokers").apply { isAccessible = true }.get(null) as MutableMap<*, *>).clear(); dir.deleteRecursively() }

    private val account = """{"id":"a","name":"Demo","broker":"bybit","mode":"paper","updatedAt":1,"limits":{"maxOrderUsd":20,"maxDailyLossUsd":5,"maxOrdersPerDay":3,"symbols":[],"hours":null}}"""
    private fun unreadable(f: File, body: () -> Unit) {
        assertTrue(f.setReadable(false)); assertFalse("this test needs a file it can't read (is it running as root?)", f.canRead())
        try { body() } finally { f.setReadable(true) }
    }
    private fun run(tool: String, args: String = "{}", prepare: Boolean = false) = runBlocking { standIns(); Trading.run(ctx, tool, JSONObject(args), prepare) }.let { it.out ?: it.need ?: "" }
    private fun buy(notional: Int = 10) = run("trade_order", """{"symbol":"BTCUSDT","side":"buy","type":"market","notional":$notional,"stop_loss":49000}""")
    private fun addAccount(name: String = "New"): String? = try {
        Trading.saveAccount(ctx, JSONObject().put("name", name).put("broker", "bybit").put("mode", "paper"), JSONObject().put("key", "k").put("secret", "s")); null
    } catch (e: Exception) { e.message ?: "?" }
    private fun aside(name: String) = File(dir, "unopened").listFiles()?.filter { it.name.startsWith("$name.") } ?: emptyList()

    // ---------------------------------------------------------------- LIVE: his yes, or a cover Kotlin finds itself

    /** Atlas starts with this LIVE account and, if any, this plan and these pre-approved limits. */
    private fun live(plan: String? = null, standing: String? = null, mode: String = "live") {
        trading.writeText(JSONObject().put("accounts", JSONArray().put(JSONObject(account).put("mode", mode)))
            .also { d -> plan?.let { d.put("plans", JSONObject().put("a", JSONObject(it))) }; standing?.let { d.put("standing", JSONObject().put("a", JSONObject(it))) } }.toString())
        placed = 0; restart()
    }
    private val later = System.currentTimeMillis() + 3_600_000
    private fun hisPlan(more: String = "") = JSONObject("""{"accountId":"a","confirmed":true,"symbols":["BTCUSDT"],"sides":["buy","sell"],"maxOrders":5,"maxOrderUsd":20,"maxContracts":1,"used":0,"expiresAt":$later}""").also { p -> if (more.isNotEmpty()) JSONObject(more).let { m -> for (k in m.keys()) p.put(k, m.get(k)) } }.toString()
    private fun hisLimits(more: String = "") = JSONObject("""{"accountId":"a","enabled":true,"symbols":["BTCUSDT"],"maxOrderUsd":20,"maxContracts":1,"maxDailyLossUsd":5,"expiresAt":$later}""").also { p -> if (more.isNotEmpty()) JSONObject(more).let { m -> for (k in m.keys()) p.put(k, m.get(k)) } }.toString()
    /** A pretended Rust: it says what Kotlin says, but for what [wrong] changes in it. */
    private fun rustSays(wrong: (JSONObject) -> Unit) {
        RustStandIn.pretend = { rule, x ->
            if (rule != "trade.check") null else {
                val v = TradeRules.checkKt(x.getJSONObject("order"), x.getJSONObject("inst"), x.getJSONObject("market"), x.getJSONObject("account"), x.getJSONObject("state"), x.optJSONObject("plan"))
                (if (v.ok) JSONObject().put("ok", true).put("order", JSONObject(v.order.toString())).put("needsApproval", v.needsApproval).put("coveredByPlan", v.coveredByPlan).put("coveredByLimits", v.coveredByLimits)
                    .put("estUsd", v.estUsd).put("worstCaseUsd", v.worstCaseUsd ?: JSONObject.NULL).put("summary", v.summary)
                else JSONObject().put("ok", false).put("reasons", JSONArray(v.reasons.map { JSONObject().put("code", it.code).put("text", it.text) }))).also(wrong).toString()
            }
        }
        RustCore.differed.set(0)
    }
    private val order = """{"symbol":"BTCUSDT","side":"buy","type":"market","notional":10,"stop_loss":49000}"""
    private fun trade(tool: String = "trade_order", args: String = order, prepare: Boolean = false, ticket: String? = null) = runBlocking { standIns(); Trading.run(ctx, tool, JSONObject(args), prepare, ticket) }
    private fun asks(why: String, tool: String = "trade_order", args: String = order) {
        assertTrue("$why: a bot is told that it has to ask", trade(tool, args, prepare = true).need != null)
        val r = trade(tool, args); assertTrue("$why: ${r.out}", r.need != null && r.ticket != null); assertEquals(why, 0, placed)
        val sent = trade(tool, "{}", ticket = r.ticket).out ?: ""; assertTrue("$why, with his yes: $sent", sent.startsWith("Sent")); assertEquals(why, 1, placed)
    }
    private fun says(wrong: (JSONObject) -> Unit) = wrong
    private val free: (JSONObject) -> Unit = { it.put("needsApproval", false) }

    @Test fun aLiveOrderWithoutACoverAsksWhateverRustSays() {
        val covers = listOf("nothing" to (null to null), "a plan that is over" to (hisPlan("{\"expiresAt\":1000}") to null), "a plan he never confirmed" to (hisPlan("{\"confirmed\":false}") to null),
            "a plan that is used up" to (hisPlan("{\"used\":5}") to null), "a plan without its number of orders" to (hisPlan("{\"maxOrders\":null}") to null), "a plan for another coin" to (hisPlan("{\"symbols\":[\"ETHUSDT\"]}") to null),
            "limits that are over" to (null to hisLimits("{\"expiresAt\":1000}")), "limits without an end" to (null to hisLimits("{\"expiresAt\":null}")), "limits that are off" to (null to hisLimits("{\"enabled\":false}")),
            "limits without an amount" to (null to hisLimits("{\"maxOrderUsd\":null}")), "limits too small" to (null to hisLimits("{\"maxOrderUsd\":5}")))
        for ((what, c) in covers) for ((says, wrong) in listOf<Pair<String, (JSONObject) -> Unit>>("no question" to free,
            "his plan covers it" to says { free(it); it.put("coveredByPlan", true) }, "his limits cover it" to says { free(it); it.put("coveredByLimits", true) })) {
            live(c.first, c.second); rustSays(wrong); asks("$what, and Rust says: $says")
        }
        // closing a position too: nothing but his yes or a cover lets a LIVE order go
        toClose = JSONObject("""{"symbol":"BTCUSDT","side":"sell","type":"market","qty":"0.001","closing":true}""")
        live(); rustSays(free); asks("a close", "trade_close", """{"symbol":"BTCUSDT"}""")
    }
    @Test fun aCoverIsForTheVeryOrderKotlinChecked() {
        for ((what, wrong) in listOf<Pair<String, (JSONObject) -> Unit>>("a larger size" to says { it.getJSONObject("order").put("qty", "0.000300") }, "no stop loss" to says { it.getJSONObject("order").remove("stopLoss") },
            "the other side" to says { it.getJSONObject("order").put("side", "sell") })) { live(hisPlan()); rustSays(wrong); val r = trade()
            assertTrue("$what: ${r.need}", r.need == null && r.out!!.contains("didn't agree")); assertEquals(what, 0, placed); assertTrue("$what is counted", RustCore.differed.get() > 0) }
    }
    @Test fun aYesFromRustNeverLiftsWhatKotlinRefuses() {
        live(hisPlan()); RustStandIn.pretend = { rule, x -> if (rule != "trade.check") null else JSONObject().put("ok", true).put("order", JSONObject().put("symbol", "BTCUSDT").put("side", "buy").put("type", "market").put("qty", "0.01").put("stopLoss", "49000").put("closing", false))
            .put("needsApproval", false).put("coveredByPlan", x.has("plan")).put("coveredByLimits", false).put("estUsd", 10).put("worstCaseUsd", 10).put("summary", "fine").toString() }
        assertTrue(buy(500).startsWith("Not done")); assertEquals(0, placed)
        rustSays { o -> for (k in o.keys().asSequence().toList()) o.remove(k); o.put("ok", false).put("reasons", JSONArray()) }
        assertTrue("a no without a reason is a no", trade().out!!.contains("didn't agree")); assertEquals(0, placed)
    }
    /** PC-R11: [now] happens while an order is being checked, once: after its plan and limits were read, before it is counted. */
    private fun meanwhile(now: () -> Unit) { var done = false; RustStandIn.pretend = { rule, _ -> if (rule == "trade.check" && !done) { done = true; now() }; null } }
    @Test fun aCoverThatIsGoneByTheTimeTheOrderIsCountedAsks() {
        val close = """{"symbol":"BTCUSDT"}"""; toClose = JSONObject("""{"symbol":"BTCUSDT","side":"sell","type":"market","qty":"0.001","closing":true}""")
        // two bots, one place left in the plan
        var other: Trading.Res? = null
        live(hisPlan("{\"maxOrders\":1}")); meanwhile { other = trade() }
        val r = trade(); assertTrue("the other one went: ${other?.out}", other!!.out!!.startsWith("Sent"))
        assertTrue("he is asked about the second: ${r.out}", r.need != null && r.ticket != null); assertEquals(1, placed)
        assertEquals(1, JSONObject(trading.readText()).getJSONObject("plans").getJSONObject("a").getInt("used")); assertEquals("only what was sent is counted", 1, ordersToday())
        assertTrue(trade(ticket = r.ticket).out!!.startsWith("Sent")); assertEquals(2, placed)
        // he turns his limits off in between, for an order and for a close
        for ((tool, args) in listOf("trade_order" to order, "trade_close" to close)) {
            live(null, hisLimits()); meanwhile { Trading.setStanding(ctx, "a", null) }
            val q = trade(tool, args); assertTrue("$tool: ${q.out}", q.need != null); assertEquals(tool, 0, placed)
            assertTrue(trade(tool, "{}", ticket = q.ticket).out!!.startsWith("Sent")); assertEquals(tool, 1, placed)
            // and nothing changed in between: no question
            live(null, hisLimits()); meanwhile {}; assertTrue(tool, trade(tool, args).out!!.startsWith("Sent")); assertEquals(tool, 1, placed)
        }
    }
    /** PC-R12: he is never left in a position because the two checks don't agree. */
    @Test fun aCloseTheCopiesDontAgreeOnAsks() {
        toClose = JSONObject("""{"symbol":"BTCUSDT","side":"sell","type":"market","qty":"0.001","closing":true}""")
        for ((what, wrong) in listOf<Pair<String, (JSONObject) -> Unit>>("Rust refuses" to says { o -> o.put("ok", false).put("reasons", JSONArray().put(JSONObject().put("code", "x").put("text", "No."))) },
            "Rust closes more" to says { it.getJSONObject("order").put("qty", "0.005") }, "Rust sells something else" to says { it.getJSONObject("order").put("symbol", "ETHUSDT") })) {
            live(null, hisLimits()); rustSays(wrong); val r = trade("trade_close", """{"symbol":"BTCUSDT"}""")
            assertTrue("$what: ${r.out}", r.need != null && r.need!!.contains("0.001000 BTCUSDT") && r.need!!.contains("didn't agree")); assertEquals(what, 0, placed)
            assertTrue(what, trade("trade_close", "{}", ticket = r.ticket).out!!.startsWith("Sent")); assertEquals(what, 1, placed)
        }
    }
    private fun used() = JSONObject(trading.readText()).getJSONObject("plans").getJSONObject("a").getInt("used")
    private val sells = """{"symbol":"BTCUSDT","side":"sell","type":"market","qty":"0.0002","closing":true}"""; private val closing = """{"symbol":"BTCUSDT"}"""
    /** LIVE-R2: two closes at once never share the last place in a plan, and one the broker refuses gives it back. */
    @Test fun twoClosesNeverShareTheLastPlaceInAPlan() {
        toClose = JSONObject(sells); var other: Trading.Res? = null
        live(hisPlan("{\"maxOrders\":1}")); onPlace = { onPlace = null; other = trade("trade_close", closing) }
        val r = trade("trade_close", closing); assertTrue("${r.out}", r.out!!.startsWith("Sent"))
        assertTrue("the second asks: ${other!!.out}", other!!.need != null && other!!.ticket != null); assertEquals(1, placed); assertEquals(1, used())
        live(hisPlan("{\"maxOrders\":1}")); onPlace = { throw Trading.TradeError("no.") }
        assertTrue(trade("trade_close", closing).out!!.contains("still open")); onPlace = null; assertEquals("nothing was closed: the place is free again", 0, used())
        assertTrue(trade("trade_close", closing).out!!.startsWith("Sent")); assertEquals(1, used())
    }
    /** LIVE-R3: orders on their way count as positions, so two at once never pass the most he allows. */
    @Test fun ordersOnTheirWayCountAsPositions() {
        val eth = order.replace("BTCUSDT", "ETHUSDT")
        fun one() { live(hisPlan("{\"symbols\":[],\"maxOrders\":9}")); trading.writeText(trading.readText().replace("\"maxOrdersPerDay\":3", "\"maxOrdersPerDay\":9,\"maxOpenPositions\":1")); restart() }
        var other: Trading.Res? = null
        one(); onPlace = { onPlace = null; other = trade(args = eth) }; val r = trade(); assertTrue("${r.out}", r.out!!.startsWith("Sent"))
        assertTrue("still on its way: ${other!!.out}", other!!.out.orEmpty().contains("may already be 1 open positions")); assertEquals(1, placed); assertEquals(1, ordersToday())
        // the broker had answered the first before the second was counted, but the second had read the positions before that
        one(); meanwhile { other = trade() }; val late = trade(args = eth); assertTrue(other!!.out!!.startsWith("Sent")); assertTrue("${late.out}", late.out.orEmpty().contains("may already be 1")); assertEquals(1, placed)
        // one after the other, or after one that was refused: no new refusal
        assertTrue(trade(args = eth).out!!.startsWith("Sent"))
        one(); onPlace = { onPlace = null; throw Trading.TradeError("no.") }; trade(); assertTrue(trade(args = eth).out!!.startsWith("Sent"))
    }
    /** LIVE-R4: an order the broker refuses gives its place back to its own plan, never to the next one. */
    @Test fun aRefusedOrderGivesItsPlaceBackToItsOwnPlan() {
        toClose = JSONObject(sells)
        for ((tool, args) in listOf("trade_order" to order, "trade_close" to closing)) {
            live(hisPlan("{\"id\":\"A\",\"used\":2}"))
            onPlace = {
                val d = JSONObject(trading.readText()); d.getJSONObject("plans").put("a", JSONObject(hisPlan("{\"id\":\"B\",\"used\":1,\"maxOrders\":1}"))); trading.writeText(d.toString()); set(Trading::class.java, "data", d)
                throw Trading.TradeError("no.")
            }
            trade(tool, args); assertEquals(tool, 1, used())
            live(hisPlan("{\"id\":\"A\",\"used\":2}")); onPlace = { throw Trading.TradeError("no.") }; trade(tool, args); assertEquals("$tool: its own plan gets it back", 2, used()); onPlace = null
        }
    }
    @Test fun ordinaryOrdersGetNoNewQuestionAndCountAgainstTheirPlan() {
        for (engine in listOf("the app's own", "a pretended Rust")) {
            RustStandIn.pretend = null; if (engine != "the app's own") rustSays {}; RustCore.differed.set(0)
            live(hisPlan()); assertEquals("ok", trade(prepare = true).out); assertTrue(engine, trade().out!!.startsWith("Sent")); assertEquals(1, placed); assertEquals(engine, 1, used())
            live(null, hisLimits()); assertEquals("ok", trade(prepare = true).out); assertTrue(engine, trade().out!!.startsWith("Sent")); assertEquals(1, placed)
            live(mode = "paper"); assertTrue(engine, trade().out!!.startsWith("Sent")); assertEquals(1, placed)
            live(); asks("LIVE without a cover, $engine"); assertEquals("$engine: nothing differed", 0, RustCore.differed.get())
        }
        // Rust names the other cover: he is asked, and the plan is used up all the same
        live(hisPlan()); rustSays { it.put("coveredByPlan", false).put("coveredByLimits", true) }
        asks("another cover"); assertEquals(1, used()); assertTrue(RustCore.differed.get() > 0)
    }

    // ---------------------------------------------------------------- trading.json

    @Test fun theStandInsWork() {
        trading.writeText("""{"accounts":[$account]}""")
        assertTrue(buy(500).startsWith("Not done")); assertEquals(0, placed)
        val r = buy(); assertTrue(r, r.startsWith("Sent")); assertEquals(1, placed)
    }

    @Test fun tradingSettingsThatCantBeReadAreNeverWrittenOverAndComeBackWithoutARestart() {
        trading.writeText("""{"accounts":[$account],"killed":false}"""); val before = trading.readBytes()
        var said: String? = null; var order = ""; var list = ""; var prepared = ""
        unreadable(trading) { said = addAccount(); order = buy(); list = run("trade_accounts"); prepared = run("trade_order", """{"symbol":"BTCUSDT","side":"buy","notional":10}""", prepare = true) }
        assertArrayEquals("the file is byte for byte what it was", before, trading.readBytes())
        for (s in listOf(said ?: "", order, list, prepared)) assertTrue(s, s.contains("couldn't read your trading settings"))
        assertEquals(0, asked); assertEquals(0, placed)
        assertEquals("the user's own limit", 20.0, TradeRules.limitsFor(Trading.accounts(ctx).single()).maxOrderUsd, 0.0)
        assertFalse(Trading.killed(ctx))
        assertTrue("over the user's own limit", buy(500).startsWith("Not done"))
        assertEquals(null, addAccount())
        assertEquals(2, JSONObject(trading.readText()).getJSONArray("accounts").length())
    }

    @Test fun damagedTradingSettingsMeanNoOrderAndAreKeptAsideBeforeAnythingReplacesThem() {
        val cases = mapOf("cut off" to """{"accounts":[{"id":"a","na""", "empty" to "", "zeroed by a power cut" to "\u0000".repeat(300), "null" to "null", "a list" to "[]",
            "accounts not a list" to """{"accounts":"x"}""", "no accounts list" to """{"killed":true}""", "an account that isn't one" to """{"accounts":[7]}""",
            "limits that aren't limits" to """{"accounts":[${account.replace(Regex("\"limits\":\\{.*\\}\\}"), "\"limits\":\"lots\"}")}]}""",
            "a limit that isn't a number" to """{"accounts":[${account.replace(":20,", ":\"lots\",")}]}""",
            "a stop switch that isn't one" to """{"accounts":[$account],"killed":{}}""",
            "today's count that isn't a number" to """{"accounts":[$account],"days":{"a":{"day":"x","ordersToday":"many"}}}""")
        for ((what, text) in cases) {
            restart(); File(dir, "unopened").deleteRecursively(); trading.writeText(text); placed = 0; asked = 0
            val order = buy()
            assertEquals("$what: $order", 0, placed); assertEquals("$what: the broker isn't even asked", 0, asked)
            assertEquals("$what: reading changes nothing", text, trading.readText())
            assertEquals(what, null, addAccount())
            assertEquals("$what: kept aside, byte for byte", listOf(text), aside("trading.json").map { it.readText() })
            for (again in listOf(false, true)) {
                if (again) restart()
                assertTrue("$what: stopped until the user turns it on (the old limits and stop switch are unknown)", Trading.killed(ctx))
                assertFalse(what, buy().startsWith("Sent"))
            }
            assertTrue("$what: $order", order.contains("damaged"))
        }
    }

    @Test fun ifTheDamagedSettingsCantBeKeptAsideNothingChanges() {
        trading.writeText("{\"accounts\":[{"); File(dir, "unopened").writeText("a file where the folder should be")
        val said = addAccount()
        assertEquals("{\"accounts\":[{", trading.readText()); assertTrue(said ?: "", said!!.contains("nothing was changed"))
    }

    @Test fun aStopPressedWhileTheSettingsCantBeReadHoldsOnceTheyCanAlsoAfterARestart() {
        for (again in listOf(false, true)) {
            restart(); trading.writeText("""{"accounts":[$account],"standing":{"a":{"enabled":true}}}""")
            var said = ""
            unreadable(trading) { said = run { standIns(); Trading.stopAll(ctx, "test") }.out ?: "" }
            if (again) restart()
            assertTrue("still stopped (restart: $again)", Trading.killed(ctx)); assertFalse(buy().startsWith("Sent")); assertEquals(0, placed)
            val d = JSONObject(trading.readText())
            assertTrue(d.getBoolean("killed")); assertEquals(0, d.getJSONObject("standing").length())
            assertEquals("the limits are still there", 20, d.getJSONArray("accounts").getJSONObject(0).getJSONObject("limits").getInt("maxOrderUsd"))
            assertTrue(said, said.contains("STOPPED") && said.contains("couldn't be cancelled"))
            Trading.resume(ctx); restart()
            assertFalse("the user's own tap lifts it, once", Trading.killed(ctx))
        }
    }

    @Test fun tradingIsntTurnedBackOnWhileTheSettingsCantBeRead() {
        trading.writeText("""{"accounts":[$account],"killed":true,"killedAt":1,"stopId":"s1"}"""); val before = trading.readBytes()
        unreadable(trading) { try { Trading.resume(ctx) } catch (_: Exception) {} }
        assertArrayEquals(before, trading.readBytes()); assertTrue(Trading.killed(ctx))
    }

    @Test fun twoChangesAtOnceBothStay() {
        trading.writeText("""{"accounts":[$account]}""")
        val all = (1..12).map { n -> Thread { if (n % 3 == 0) Trading.setLimits(ctx, "a", JSONObject().put("maxOrderUsd", 7)) else addAccount("New $n") } }
        all.forEach { it.start() }; all.forEach { it.join() }
        restart()
        val list = Trading.accounts(ctx)
        assertEquals("no account added at the same moment is lost", 9, list.size)
        assertEquals("nor the limit set meanwhile", 7.0, TradeRules.limitsFor(list.first { it.optString("id") == "a" }).maxOrderUsd, 0.0)
        assertFalse(File(dir, "trading.json.new").exists())
    }

    @Test fun aWriteThatStopsHalfwayLeavesTheOldSettingsAndTheChangeDoesntCount() {
        trading.writeText("""{"accounts":[$account]}"""); val before = trading.readBytes()
        Trading.accounts(ctx)
        assertTrue(File(dir, "trading.json.new").mkdir())   // the temporary file can't be written
        try { Trading.setLimits(ctx, "a", JSONObject().put("maxOrderUsd", 5000)); org.junit.Assert.fail("it must say it wasn't saved") } catch (e: Trading.TradeError) { assertTrue(e.message!!.contains("couldn't save") && !e.message!!.contains(dir.path)) }
        assertArrayEquals(before, trading.readBytes())
        assertEquals("the limit that holds is the one that's saved", 20.0, TradeRules.limitsFor(Trading.accounts(ctx).single()).maxOrderUsd, 0.0)
        assertTrue(File(dir, "trading.json.new").delete())
        // half of a new file left by a crash is not the settings
        File(dir, "trading.json.new").writeText("""{"accounts":["""); restart()
        assertEquals(1, Trading.accounts(ctx).size)
    }

    private fun ordersToday() = JSONObject(trading.readText()).getJSONObject("days").getJSONObject("a").getInt("ordersToday")
    @Test fun anOrderIsCountedOnDiskBeforeItGoesOut() {
        trading.writeText("""{"accounts":[$account]}""")   // 3 trades a day
        val blocked = File(dir, "trading.json.new")
        repeat(8) { onPlace = { blocked.mkdir() }; buy(); onPlace = null; blocked.delete(); restart() }   // the disk fails as the broker takes the order, then Atlas restarts
        assertEquals("nothing extra gets through", 3, placed); assertEquals(3, ordersToday())
        trading.writeText("""{"accounts":[$account]}"""); restart(); placed = 0; assertTrue(blocked.mkdir())
        val r = buy(); assertEquals("one that can't be counted isn't sent", 0, placed); assertTrue(r, r.contains("couldn't save") && !r.contains(dir.path))
    }

    @Test fun anOrderTheBrokerRefusedDoesntCountOneThatMayHaveGoneOutDoes() {
        trading.writeText("""{"accounts":[$account]}""")
        onPlace = { throw Trading.TradeError("no") }; assertTrue(buy().startsWith("Error")); assertEquals(0, ordersToday())
        onPlace = { throw Trading.TradeError("no answer", unsure = true) }; assertTrue(buy().startsWith("Not sure")); assertEquals(1, ordersToday())
        onPlace = { throw Trading.TradeError("filled, then closed", traded = true) }; assertTrue(buy().startsWith("Error")); assertEquals(2, ordersToday())
    }

    @Test fun damagedTradingHoursMeanNoOrderNotAnyTime() {
        fun withHours(h: String) = """{"accounts":[${account.replace("\"hours\":null", "\"hours\":$h")}]}"""
        for (h in listOf("""{"start":"xx","end":"23:59","days":[]}""", "{}", """{"start":9,"end":"23:59","days":[]}""", """{"start":"00:00","end":"23:59"}""", """{"start":"00:00","end":"23:59","days":"all"}""", """{"start":"00:00","end":"23:59","days":[9]}""")) {
            restart(); trading.writeText(withHours(h)); val r = buy(); assertTrue("$h: $r", r.contains("damaged")); assertEquals(0, placed)
        }
        restart(); trading.writeText(withHours("""{"start":"00:00","end":"23:59","days":[1,7]}""")); assertEquals(null, Trading.problem(ctx))
    }

    private fun until(what: String, ok: () -> Boolean) { val t = System.currentTimeMillis(); while (!ok()) { assertTrue(what, System.currentTimeMillis() - t < 5000); Thread.sleep(10) } }
    @Test fun aStopThatHadToWaitCancelsTheOpenOrdersOnceItGoesIn() {
        for (again in listOf(false, true)) {
            restart(); cancelled.clear(); trading.writeText("""{"accounts":[$account]}""")
            open = listOf("o7", "stuck").map { JSONObject().put("id", it).put("symbol", "BTCUSDT").put("side", "buy").put("type", "limit").put("qty", "1") }
            unreadable(trading) { val r = Trading.stopAll(ctx, "test"); assertTrue(r.warn ?: "", r.warn!!.contains("couldn't be cancelled yet")); assertTrue(r.out!!.contains(r.warn!!)) }
            assertEquals(emptyList<String>(), cancelled.toList())
            if (again) restart()
            Trading.accounts(ctx); until("it says what came of it") { Trading.stopResult != null }
            assertEquals(listOf("o7"), cancelled.toList()); assertTrue(Trading.stopResult!!, Trading.stopResult!!.contains("o7 cancelled") && Trading.stopResult!!.contains("stuck was NOT cancelled"))
            assertTrue(Trading.killed(ctx)); restart(); Trading.accounts(ctx); Thread.sleep(100); assertEquals("only once", listOf("o7"), cancelled.toList())
        }
        open = emptyList(); Trading.resume(ctx); assertEquals("nothing wrong, nothing to add", null, Trading.stopAll(ctx, "again").warn)
    }

    private fun limit(id: String, at: Long?) = JSONObject().put("id", id).put("symbol", "BTCUSDT").put("side", "buy").put("type", "limit").put("qty", "1").also { if (at != null) it.put("at", at) }
    /** A stop pressed while the settings can't be read; [then] runs before they can. */
    private fun blindStop(then: () -> Unit = {}) { restart(); cancelled.clear(); trading.writeText("""{"accounts":[$account]}"""); unreadable(trading) { Trading.stopAll(ctx, "test"); then() } }

    @Test fun aStopStillWaitingAfterARestartLooksAgainByItself() {
        open = listOf(limit("o1", 5)); blindStop { restart(); set(Trading::class.java, "lookMs", 50L); Trading.killed(ctx) }   // seen once as Atlas starts, and nobody uses trading after that
        until("it goes in by itself") { cancelled.isNotEmpty() }; assertEquals(listOf("o1"), cancelled.toList()); assertTrue(JSONObject(trading.readText()).getBoolean("killed"))
    }

    /** The real stop switch, with the stand-in broker (R26). */
    @Test fun aStopNeverCancelsAnOrderThatMayGuardAPositionItCantRead() {
        trading.writeText("""{"accounts":[$account]}"""); Trading.accounts(ctx)
        open = listOf("stoploss" to "sell", "entry" to "buy").map { (id, side) -> JSONObject().put("id", id).put("symbol", "NQZ6").put("side", side).put("type", "stop").put("qty", "1") }
        fun stop(p: String): Trading.Res { cancelled.clear(); positions = "[$p]"; return Trading.stopAll(ctx, "test") }
        var r = stop("""{"symbol":"NQZ6","contractId":"c","size":1,"type":1}"""); assertEquals(listOf("entry"), cancelled.toList()); assertEquals(null, r.warn)
        for (size in listOf("\"x\"", "\"1e309\"", "1e306", "null", "\"\"")) {
            r = stop("""{"symbol":"NQZ6","contractId":"c","size":$size,"type":1}"""); assertEquals(size, listOf("entry"), cancelled.toList())
            assertTrue(r.warn ?: "", r.warn!!.contains("#stoploss was left open. Atlas couldn't read your NQZ6 position, so it can't be sure"))
        }
        r = stop("""{"symbol":"NQZ6","contractId":"c","size":1,"type":0}"""); assertEquals(emptyList<String>(), cancelled.toList()); assertTrue(r.warn!!.contains("#entry"))
        stop("""{"symbol":"NQZ6","contractId":"c","size":0,"type":1}"""); assertEquals(listOf("stoploss", "entry"), cancelled.toList())
    }

    // ---------------------------------------------------------------- the review of R26: the real tools, with the stand-in broker

    private val live = account.replace("\"paper\"", "\"live\"")
    private fun plan(more: String = "") = """{"accounts":[$live],"plans":{"a":{"accountId":"a","confirmed":true,"maxOrders":9,"used":0,"maxOrderUsd":20,"maxContracts":1,"symbols":[],"sides":[]$more}}}"""
    private fun order(more: String) = run("trade_order", """{"symbol":"BTCUSDT","side":"buy",$more}""")

    /** R26-R1: he approves what is kept, and a plan that can't be read is refused. */
    @Test fun aPlanHoldsToWhatTheSheetSaid() {
        trading.writeText("""{"accounts":[$live]}"""); Trading.accounts(ctx); standIns()
        val r = runBlocking { Trading.run(ctx, "trade_plan", JSONObject("""{"summary":"Buy dips.","sides":["Buy"],"symbols":["btcusdt"],"max_orders":3}""")) }
        assertTrue(r.need!!, r.need!!.contains("only in BTCUSDT (buy only)"))
        runBlocking { Trading.run(ctx, "trade_plan", JSONObject(), ticket = r.ticket) }
        assertEquals("[\"buy\"]", JSONObject(trading.readText()).getJSONObject("plans").getJSONObject("a").getJSONArray("sides").toString())
        val sell = run("trade_order", """{"symbol":"BTCUSDT","side":"sell","qty":0.0002}"""); assertEquals("a sell still asks: $sell", 0, placed); assertTrue(sell, sell.startsWith("LIVE"))
        order(""""notional":10""").let { assertTrue(it, it.startsWith("Sent")) }; assertEquals(1, placed)
        for (more in listOf("\"sides\":\"buy\"", "\"sides\":[\"long\"]", "\"side\":\"buy\"", "\"symbols\":\"BTC\"", "\"symbols\":[5]")) run("trade_plan", """{"summary":"s",$more}""").let { assertTrue("$more: $it", it.startsWith("Error")) }
    }

    /** R26-R2 and R26-R3: named and refused; and a wrong price never makes an order that is too big, or one he isn't asked about. */
    @Test fun aPriceInTheWrongFieldSendsNothingAndAWrongPriceAsks() {
        trading.writeText(plan())
        for ((more, says) in listOf("\"stop\":49000" to "stop_loss", "\"type\":\"limit\",\"limit\":49900,\"stop\":49000" to "stop_loss", "\"type\":\"market\",\"limit\":40000" to "type limit", "\"stopLoss\":49000" to "no field called stopLoss", "\"limit\":0" to "limit price", "\"qty\":0.0001" to "not both"))
            order("\"notional\":10,$more").let { assertTrue("$more: $it", it.contains(says)) }
        run("trade_order", """{"symbol":"BTCUSDT","side":"sell","type":"limit","limit":20,"qty":1}""").let { assertTrue(it, it.contains("at most $20.00")) }
        price = { """{"bid":50000,"ask":0.5,"last":50000}""" }; order("\"notional\":10").let { assertTrue(it, it.contains("couldn't confirm the current price")) }
        assertEquals(0, placed)
    }

    /** R26-R5: a close needs neither a price nor the disk; and one that can't go says the position is still open. */
    @Test fun aCloseGoesThroughOrSaysItIsStillOpen() {
        trading.writeText("""{"accounts":[$account]}"""); Trading.accounts(ctx); toClose = JSONObject("""{"symbol":"BTCUSDT","side":"sell","qty":0.002,"type":"market","closing":true}""")
        fun close(args: String = "") = run("trade_close", """{"symbol":"BTCUSDT"$args}""")
        price = { throw Trading.TradeError("No recent price for BTCUSDT (the market may be closed).") }
        close().let { assertTrue(it, it.startsWith("Sent")) }; assertEquals(1, placed); assertTrue(order("\"notional\":10").contains("No recent price")); assertEquals(1, placed)
        val blocked = File(dir, "trading.json.new"); assertTrue(blocked.mkdir())
        close().let { assertTrue(it, it.startsWith("Sent")) }; assertEquals(2, placed); blocked.delete()
        close(",\"qty\":0.001").let { assertTrue(it, it.contains("no field called qty") && it.contains("still open")) }
        onPlace = { throw Trading.TradeError("Bybit said: no.") }; close().let { assertTrue(it, it.contains("no.") && it.contains("still open")) }; onPlace = null
        toClose!!.put("qty", 0.0000001); close().let { assertTrue(it, it.startsWith("Not done") && it.contains("still open")) }; assertEquals(2, placed)
        trading.writeText("""{"accounts":[$live]}"""); restart(); toClose!!.put("qty", 0.002); close().let { assertTrue(it, it.startsWith("LIVE") && it.contains("an unknown amount")) }; assertEquals("LIVE asks", 2, placed)
    }

    /** R26-R8: limits he lowers, an account he removes or a stop he presses while the broker is answering. */
    @Test fun whatHeChangesWhileTheBrokerIsAnsweringCounts() {
        for ((change, says) in listOf<Pair<() -> Unit, String>>({ Trading.setLimits(ctx, "a", JSONObject("{\"maxOrderUsd\":5}")) } to "were changed", { Trading.removeAccount(ctx, "a") } to "were changed", { runBlocking { Trading.stopAll(ctx, "test") }; Unit } to "stopped")) {
            trading.writeText("""{"accounts":[$account]}"""); restart(); onRead = { onRead = null; change() }
            order("\"notional\":10").let { assertTrue("$says: $it", it.contains(says)) }; assertEquals(0, placed)
        }
    }

    /** R26-R9: the last look before sending. A number the rules let through by mistake never reaches a broker. */
    @Test fun aNumberTheRulesLetThroughByMistakeIsNeverSent() {
        trading.writeText("""{"accounts":[$account]}"""); val a = Trading.accounts(ctx).single()
        val assessed = Class.forName("com.anjy.atlas.Trading\$Assessed").declaredConstructors.single { it.parameterCount == 6 }.apply { isAccessible = true }
        val send = Trading::class.java.declaredMethods.single { it.name == "send" }.apply { isAccessible = true }
        fun go(more: String): String {
            val o = JSONObject("""{"symbol":"BTCUSDT","side":"buy","type":"market","qty":"0.0002","closing":false}"""); JSONObject("{$more}").let { m -> for (k in m.keys()) o.put(k, m.get(k)) }
            val v = TradeRules.Verdict(true, order = o)
            return try { send.invoke(Trading, ctx, a, v, assessed.newInstance(v, JSONObject(price()), broker, broker.inst(""), JSONObject().put("openSymbols", JSONArray()), 0L), null, false) as String } catch (e: java.lang.reflect.InvocationTargetException) { (e.cause as Trading.TradeError).message!! }
        }
        for (bad in listOf("\"qty\":\"Infinity\"", "\"qty\":\"1e+21\"", "\"qty\":\"0\"", "\"type\":\"limit\",\"price\":\"5x\"", "\"stopLoss\":\"NaN\"")) go(bad).let { assertTrue("$bad: $it", it.contains("nothing was sent")) }
        assertEquals(0, placed); assertTrue(go("").startsWith("Sent")); assertEquals(1, placed)
    }

    /** R26-R9 and R26-R10: an absurd equity, or one of 0, never starts the day; and an emptied limit isn't the default. */
    @Test fun theDaysStartAndHisLimitsAreRealNumbers() {
        trading.writeText("""{"accounts":[$account]}""")
        fun start() = JSONObject(trading.readText()).getJSONObject("days").getJSONObject("a").opt("dayStartEquity")
        for (v in listOf<Any>("1e306", 1e306, 0, -3)) { equity = v; run("trade_account"); assertEquals("$v", JSONObject.NULL, start() ?: JSONObject.NULL) }
        equity = 900; run("trade_account"); assertEquals(900.0, (start() as Number).toDouble(), 0.0)
        for (v in listOf("", "1,000", "x")) try { Trading.setLimits(ctx, "a", JSONObject().put("maxDailyLossUsd", v)); org.junit.Assert.fail(v) } catch (e: Trading.TradeError) { assertTrue(e.message!!, e.message!!.contains("Most loss in a day")) }
        assertEquals(5.0, TradeRules.limitsFor(Trading.accounts(ctx).single()).maxDailyLossUsd, 0.0)
    }

    @Test fun aStopThatHadToWaitNeverCancelsAnOrderPlacedAfterIt() {
        val now = System.currentTimeMillis(); open = listOf(limit("before", now - 5000), limit("byhand", now + 60_000))
        blindStop(); Trading.accounts(ctx); until("it says so") { Trading.stopResult != null }
        assertEquals(listOf("before"), cancelled.toList()); assertTrue(Trading.stopResult!!, Trading.stopResult!!.contains("byhand was placed after the stop, so Atlas left it open"))
    }

    @Test fun closingAtlasHalfwayOrADiskThatTakesNoSaveCancelsNothingTwiceAndLosesNothing() {
        // closed while the broker is being asked: the next start finishes, and he is told
        val old = System.currentTimeMillis() - 5000; val begun = java.util.concurrent.CountDownLatch(1); val never = java.util.concurrent.CountDownLatch(1)
        open = listOf(limit("a", old), limit("b", old)); onCancel = { begun.countDown(); try { never.await() } catch (_: InterruptedException) {}; throw Error("closed") }
        blindStop(); Trading.accounts(ctx); assertTrue(begun.await(5, java.util.concurrent.TimeUnit.SECONDS))
        assertTrue("the mark is still there", JSONObject(trading.readText()).has("cancelOrders")); onCancel = null; restart(); cancelled.clear()
        Trading.accounts(ctx); until("the next start finishes") { Trading.stopResult != null }; assertEquals(listOf("a", "b"), cancelled.toList()); assertFalse(JSONObject(trading.readText()).has("cancelOrders"))
        // begun before, not known to be finished: an order the broker gives no time for may be his own new one
        restart(); cancelled.clear(); open = listOf(limit("undated", null), limit("old", 40), limit("new", 60))
        trading.writeText("""{"accounts":[$account],"killed":true,"killedAt":50,"stopId":"s","cancelOrders":50,"cancelTried":true}""")
        Trading.accounts(ctx); until("done") { Trading.stopResult != null }; assertEquals(listOf("old"), cancelled.toList()); assertTrue(Trading.stopResult!!, Trading.stopResult!!.contains("undated is still open"))
        // nothing can be saved: the same care, now and after a restart
        open = listOf(limit("undated", null), limit("new", System.currentTimeMillis() + 60_000)); blindStop()
        val blocked = File(dir, "trading.json.new"); assertTrue(blocked.mkdir())
        repeat(2) { Trading.accounts(ctx); until("done") { Trading.stopResult != null }; restart() }
        assertEquals(emptyList<String>(), cancelled.toList()); assertTrue(blocked.delete())
    }

    @Test fun wheneverTheSettingsReadAgainWhileHePressesStopItHoldsAndEachOrderIsCancelledOnce() {
        val went = HashSet<Boolean>()
        for (n in 1..14) {
            restart(); cancelled.clear(); open = listOf(limit("o1", 5)); trading.writeText("""{"accounts":[$account],"standing":{"a":{"enabled":true}}}""")
            val seen = java.util.concurrent.atomic.AtomicInteger(); lateinit var r: Trading.Res
            unreadable(trading) { onFiles = { if (seen.incrementAndGet() == n) trading.setReadable(true) }; r = Trading.stopAll(ctx, "test"); onFiles = null }
            val waits = (r.warn ?: "").contains("couldn't be cancelled yet"); went.add(waits); assertTrue(r.out!!.contains("STOPPED")); if (!waits) assertEquals("$n: it said nothing was left", listOf("o1"), cancelled.toList())
            assertTrue("$n", Trading.killed(ctx)); until("$n: cancelled") { cancelled.isNotEmpty() }
            until("$n: done") { !JSONObject(trading.readText()).has("cancelOrders") }
            restart(); assertTrue("$n: also after a restart", Trading.killed(ctx)); assertFalse(buy().startsWith("Sent")); assertEquals(0, placed)
            restart(); assertEquals("$n: once", listOf("o1"), cancelled.toList()); assertEquals(0, JSONObject(trading.readText()).getJSONObject("standing").length())
        }
        assertEquals("both ways were tried", 2, went.size)
    }

    @Test fun tradingTurnedBackOnWhileOrdersAreStillBeingCancelledIsntCalledStoppedAfterwards() {
        val begun = java.util.concurrent.CountDownLatch(1); val go = java.util.concurrent.CountDownLatch(1)
        open = listOf(limit("o1", 5)); onCancel = { begun.countDown(); go.await() }; blindStop(); Trading.accounts(ctx); assertTrue(begun.await(5, java.util.concurrent.TimeUnit.SECONDS))
        val t = Thread.getAllStackTraces().keys.first { it.name == "atlas-stop-orders" }; Trading.resume(ctx); go.countDown(); t.join(5000)
        assertEquals(listOf("o1"), cancelled.toList()); assertFalse(Trading.killed(ctx)); assertEquals(null, Trading.stopResult); assertTrue(buy().startsWith("Sent"))
    }

    @Test fun aFolderThatCantBeSearchedDoesntMakeTheFilesLookMissing() {
        trading.writeText("""{"accounts":[$account]}"""); connections.writeText(listed)
        assertTrue(dir.setExecutable(false))   // the names can be listed, the files can't be opened: exists() says no
        try {
            assertFalse(trading.exists())
            assertTrue(Trading.problem(ctx) ?: "", Trading.problem(ctx)!!.contains("couldn't read")); assertEquals(emptyList<String>(), names())
            assertTrue(Connections.notice() ?: "", Connections.notice()!!.contains("couldn't read"))
        } finally { dir.setExecutable(true) }
        assertEquals(null, Trading.problem(ctx)); assertEquals(1, Trading.accounts(ctx).size); assertEquals(listOf("notes", "weather"), names())
    }

    @Test fun neitherLimitsNorPreApprovalsNorRemovingWriteOverSettingsThatCantBeRead() {
        trading.writeText("""{"accounts":[$account],"killed":true,"killedAt":1,"stopId":"s1"}"""); val before = trading.readBytes()
        unreadable(trading) {
            assertTrue(tryTo { Trading.setLimits(ctx, "a", JSONObject().put("maxOrderUsd", 5000)) }!!.contains("couldn't read"))
            assertTrue(tryTo { Trading.setStanding(ctx, "a", null) }!!.contains("couldn't read"))
            assertTrue(tryTo { Trading.removeAccount(ctx, "a") }!!.contains("couldn't read"))
        }
        assertArrayEquals(before, trading.readBytes())
    }

    // ---------------------------------------------------------------- the rule itself, and the other files that use it

    /** A bot's restrictions live in its record; without it a job may do nothing (R13-R1). */
    @Test fun aJobWhoseBotHasNoRecordMayUseNothing() {
        val off = JSONObject().put("id", "sp1").put("access", JSONObject().put("trading", "off").put("web", "write"))
        val jobs = HashMap<String, BotJob>()
        fun job(id: String, bot: String? = null, parent: String? = null, access: JSONObject? = null) = BotJob(id, "g", "", 1).apply { this.bot = bot; specialist = bot; this.parent = parent; this.access = access; jobs[id] = this }
        fun may(j: BotJob, tool: String, there: Boolean) = Crew.mayUse(j, tool, { jobs[it] }, { id -> off.takeIf { there && id == "sp1" } }, { _, _ -> true })
        val mine = job("j", "sp1"); val agent = job("a", parent = "j", access = JSONObject().put("trading", "write")); val lost = job("l", parent = "gone")
        assertFalse(may(mine, "trade_order", true)); assertTrue(may(mine, "web_search", true))
        for (j in listOf(mine, agent, lost)) { for (t in listOf("trade_order", "web_search", "note", "delegate")) assertFalse("${j.id} $t", may(j, t, false)); assertTrue(may(j, "finish", false)) }
        // plain jobs never had a bot: nothing in them names one, up to the job that started them
        for (j in listOf(job("p"), job("k", parent = "p"), job("q", bot = "atlas"))) assertTrue(j.id, may(j, "trade_order", false))
    }

    @Test fun aLooserPolicyIsAnyThatLetsAtlasDoSomethingNew() {
        val base = AutonomyRules.Policy("careful", modes = mapOf("command" to "deny"), recipients = listOf("a"))
        assertFalse(AutonomyRules.looser(base, base)); assertFalse(AutonomyRules.looser(base, base.copy(level = "autopilot", modes = emptyMap())))
        for (p in listOf(base.copy(level = "balanced"), base.copy(level = null), base.copy(modes = emptyMap()), base.copy(recipients = listOf("a", "b")), base.copy(grants = listOf(AutonomyRules.Grant("x", "always"))))) assertTrue("$p", AutonomyRules.looser(p, base))
        assertTrue(AutonomyRules.looser(base.copy(level = "autopilot"), base.copy(level = "autopilot", botLevels = mapOf("b" to "careful"))))
    }

    @Test fun whatEachFileMustLookLike() {
        fun bad(check: (JSONObject) -> Unit, vararg text: String) { for (t in text) assertTrue(t, try { check(JSONObject(t)); false } catch (_: IllegalArgumentException) { true }) }
        SettingsShape.bots(JSONObject("""{"skills":[],"routines":[],"specialists":[],"policy":{"level":"careful","modes":{"send":"deny"},"rules":["x"],"grants":[],"updatedAt":5},"seeded":true}"""))
        bad(SettingsShape::bots, """{"policy":7}""", """{"policy":{"level":1}}""", """{"policy":{"modes":[]}}""", """{"policy":{"rules":{}}}""", """{"specialists":{}}""")
        SettingsShape.email(JSONObject("""{"email":"a@b.example","imap":{"host":"h","port":993,"secure":true},"smtp":null,"pass":"x"}"""))
        bad(SettingsShape::email, "{}", """{"email":""}""", """{"email":"a@b.example","imap":{}}""", """{"email":"a@b.example","smtp":"x"}""")
        bad(SettingsShape::connections, "{}", """{"servers":[{"name":"n","chat":"no"}]}""", """{"servers":[{"name":"n","trust":1}]}""")
        bad(SettingsShape::trading, """{"accounts":[{"id":"a","limits":{"allowDerivatives":"no"}}]}""", """{"accounts":[],"standing":{"a":{"maxOrderUsd":"lots"}}}""", """{"accounts":[],"days":{"a":{"dayStartEquity":"x"}}}""")
    }

    @Test fun textAfterTheEndIsDamageAndADamagedFileIsKeptOnce() {
        val f = SettingsFile(FilesDisk(dir), "x.json", {}); val file = File(dir, "x.json")
        assertEquals(null, f.read().problem); assertEquals(null, f.read().value)
        file.writeText("{\"a\":1}\n"); assertEquals(1, f.read().value!!.getInt("a"))
        file.writeText("{\"a\":1}\"b\":2}"); assertEquals(SettingsFile.Problem.DAMAGED, f.read().problem)
        assertEquals(f.keepAside(), f.keepAside()); assertEquals(1, aside("x.json").size)
        f.write(JSONObject().put("a", 2)); assertEquals(2, f.read().value!!.getInt("a"))
    }

    @Test fun anEmailAccountThatCantBeReadComesBackAndADamagedOneSaysSo() {
        val mail = File(dir, "email.json"); val text = """{"email":"me@example.test","name":"","user":"me@example.test","provider":"","providerName":"","webmail":"https://mail.example","pass":null,"imap":null,"smtp":null}"""
        fun fresh() { for (f in listOf("account", "problem")) set(Email::class.java, f, null); set(Email::class.java, "loaded", false) }
        fresh(); mail.writeText(text)
        unreadable(mail) { assertEquals(null, Email.account(ctx)); assertTrue(Email.notice()!!.contains("couldn't read")) }
        assertEquals("me@example.test", Email.account(ctx)?.email); assertEquals(null, Email.notice()); assertEquals(text, mail.readText())
        fresh(); mail.writeText(text.dropLast(30)); assertEquals(null, Email.account(ctx)); assertTrue(Email.notice()!!.contains("damaged"))
        // Forget: over nothing that couldn't be read
        assertEquals(null, tryTo { bots2(Email::class.java, "saveAccount", ctx, null) }); assertEquals(listOf(text.dropLast(30)), aside("email.json").map { it.readText() }); assertFalse(mail.exists())
        fresh(); mail.writeText(text); unreadable(mail) { assertTrue(tryTo { bots2(Email::class.java, "saveAccount", ctx, null) } != null) }; assertEquals(text, mail.readText()); fresh()
    }

    /** The real [BotExtras] on [ctx]'s files, without its alarms and its sync: the reading and the saving are called here. */
    private fun bots(name: String, vararg args: Any): Any? =
        BotExtras::class.java.declaredMethods.first { it.name == name && it.parameterCount == args.size }.apply { isAccessible = true }.invoke(BotExtras, *args)
    private fun bots2(owner: Class<*>, name: String, vararg args: Any?): Any? =
        owner.declaredMethods.first { it.name == name && it.parameterCount == args.size }.apply { isAccessible = true }.invoke(owner.getDeclaredField("INSTANCE").get(null), *args)
    private fun botsAfresh() {
        for (l in listOf(BotExtras.skills, BotExtras.routines, BotExtras.specialists)) l.clear()
        set(BotExtras::class.java, "app", ctx); set(BotExtras::class.java, "closed", false); set(BotExtras::class.java, "held", null); set(BotExtras::class.java, "seeded", false)
        bots("take"); bots("persist")
    }

    @Test fun whatBotsMayDoIsNeverWrittenOverAndUnknownMeansAskingFirst() {
        val f = File(dir, "botx.json")
        val text = """{"skills":[],"routines":[],"specialists":[{"id":"s1","name":"Scout","budget":{"calls":5}}],"policy":{"level":"autopilot","modes":{"send":"deny"},"rules":[],"updatedAt":5},"seeded":true}"""
        f.writeText(text)
        unreadable(f) {
            botsAfresh()
            assertEquals("careful", BotExtras.policySnapshot().optString("level")); assertTrue(BotExtras.notice()!!.contains("couldn't read"))
            assertEquals("sync leaves the bots alone: they aren't deleted", null, bots("synced", "specialist"))
            BotExtras.editPolicy { it.put("level", "autopilot") }; assertEquals("careful", BotExtras.policySnapshot().optString("level"))
        }
        assertEquals("byte for byte what it was", text, f.readText())
        bots("take")
        assertEquals(null, BotExtras.notice()); assertEquals("deny", BotExtras.mode("send")); assertEquals(1, BotExtras.specialists.size)

        for (damaged in listOf(text.dropLast(40), "", """{"policy":{"modes":[]}}""")) {
            File(dir, "unopened").deleteRecursively(); f.writeText(damaged); File(dir, "sync-state.json").writeText("""{"cursor":5,"sent":{"specialist:s1":"x"}}""")
            botsAfresh()
            assertEquals(listOf(damaged), aside("botx.json").map { it.readText() })
            assertEquals("careful", JSONObject(f.readText()).getJSONObject("policy").getString("level")); assertTrue(BotExtras.notice()!!.contains("kept aside"))
            assertFalse("sync starts afresh, so what was lost here isn't deleted on the PC", File(dir, "sync-state.json").exists())
        }
        // the strict choices hold: an older copy loses, a looser newer one is only offered, also after a restart, until his tap (R13-R4)
        fun fromPc(level: String, at: Long, more: String = "") = bots("applySynced", "botpolicy", "me", JSONObject("""{"level":"$level","modes":{},"rules":[],"updatedAt":$at$more}"""))
        fun level() = BotExtras.policySnapshot().optString("level")
        val now = System.currentTimeMillis()
        assertEquals("ours is newer and goes back", false, fromPc("autopilot", 5)); assertEquals("careful", level()); assertEquals(null, BotExtras.offered())
        assertEquals(true, fromPc("autopilot", now + 60_000)); assertEquals("careful", level()); assertEquals("autopilot", BotExtras.offered()!!.getString("level"))
        assertEquals(true, fromPc("careful", now + 61_000, ""","grants":[{"kind":"send_known","scope":"always"}]""")); assertEquals(0, BotExtras.policySnapshot().optJSONArray("grants")?.length() ?: 0)
        bots("take"); assertTrue(BotExtras.notice()!!.contains("kept aside")); assertTrue(BotExtras.offered() != null)
        assertEquals(true, fromPc("careful", now + 62_000)); assertEquals("not looser: simply taken", null, BotExtras.offered())
        f.delete(); botsAfresh()
        assertEquals("no file yet is not an error", "", BotExtras.policySnapshot().optString("level")); assertEquals(null, BotExtras.notice())
    }

    /** After damage nobody knows what he had turned off for the built-in bots, so they wait (R13-R9). */
    @Test fun aBuiltInBotMadeAgainAfterDamageDoesNothingUntilHeChooses() {
        val f = File(dir, "botx.json"); f.writeText("""{"specialists":[{"id":"sp-finance","access":{"trading":"off"}}],"seeded":tr"""); botsAfresh()
        fun missing(id: String) = Crew.recordMissing(BotJob("j", "g", "", 1).apply { bot = id; specialist = id }, { null }) { BotExtras.specialistById(it) }
        fun may(id: String, tool: String) = Crew.mayUse(BotJob("j", "g", "", 1).apply { bot = id; specialist = id }, tool, { null }, { BotExtras.specialistById(it) }) { b, t -> BotExtras.Rules.toolAllowed(b, t) }
        val ids = BotExtras.Rules.DEFAULT_SPECIALISTS.map { it.getString("id") }; assertEquals(4, ids.size)
        for (again in listOf(false, true)) { if (again) bots("take"); for (id in ids) { assertTrue(id, missing(id)); assertFalse(id, may(id, "trade_order")); assertFalse(id, may(id, "web_search")) } }
        fun save(more: JSONObject) = bots("keep", JSONObject(BotExtras.specialistById("sp-finance").toString()).also { b -> more.keys().forEach { k -> b.put(k, more.get(k)) } })
        // a budget, a name or a pause doesn't say what it may do
        save(JSONObject("""{"budget":{"callsPerDay":5},"role":"x"}""")); assertTrue(missing("sp-finance")); assertEquals(0L, BotExtras.specialistById("sp-finance")!!.getLong("updatedAt"))
        // its real settings come from the PC, whichever is newer; ones never edited there say nothing; and it never replaces real ones
        val real = JSONObject("""{"id":"sp-finance","name":"Finance Bot","v":2,"access":{"web":"write","trading":"off"},"updatedAt":3}"""); val remade = JSONObject(BotExtras.specialistById("sp-finance").toString()).put("updatedAt", 99)
        assertEquals(false, bots("applySynced", "specialist", "sp-finance", JSONObject(real.toString()).put("updatedAt", 0))); assertTrue(missing("sp-finance"))
        try { bots("applySynced", "specialist", "sp-finance", real) } catch (_: java.lang.reflect.InvocationTargetException) {}   // (it is taken in; then the alarms, which a JVM test has none of)
        assertTrue(may("sp-finance", "web_search")); assertFalse(may("sp-finance", "trade_order"))
        assertEquals(false, bots("applySynced", "specialist", "sp-finance", remade)); assertFalse(missing("sp-finance"))
        // his own choice for another
        val b = BotExtras.specialistById("sp-research")!!; bots("keep", JSONObject(b.toString()).put("access", JSONObject(b.getJSONObject("access").toString()).put("web", "read")))
        assertFalse(missing("sp-research")); assertTrue(may("sp-research", "web_search")); assertFalse(may("sp-research", "trade_order"))
        f.delete(); botsAfresh(); for (id in ids) assertFalse("a first start is as it always was", missing(id))
    }

    /** A bot chosen for on an older Atlas, which kept the remade mark, works here (R13-R15); one whose access can't be read may use nothing (R13-R14). */
    @Test fun whatArrivesBySyncIsHeldToTheSameRules() {
        val f = File(dir, "botx.json"); f.writeText("{"); botsAfresh()
        fun sync(rec: JSONObject) { try { bots("applySynced", "specialist", rec.getString("id"), rec) } catch (_: java.lang.reflect.InvocationTargetException) {} }
        fun may(id: String, tool: String) = Crew.mayUse(BotJob("j", "g", "", 1).apply { bot = id; specialist = id }, tool, { null }, { BotExtras.specialistById(it) }) { b, t -> BotExtras.Rules.toolAllowed(b, t) }
        val there = BotExtras.specialistById("sp-finance").toString()
        sync(JSONObject(there).put("name", "New").put("updatedAt", 50)); assertFalse(may("sp-finance", "web_search"))
        sync(JSONObject(there).put("updatedAt", 60).also { it.getJSONObject("access").put("web", "read") }); assertTrue(may("sp-finance", "web_search")); assertFalse(may("sp-finance", "trade_order"))
        for (x in listOf("""{"access":"write"}""", """{"access":7}""", """{"access":[]}""", "{}", """{"v":2,"groups":["web"]}""")) {
            sync(JSONObject(x).put("id", "odd").put("updatedAt", System.currentTimeMillis())); for (t in listOf("trade_order", "web_search")) assertFalse("$x $t", may("odd", t)); assertTrue(may("odd", "finish"))
            val kept = BotExtras.Rules.cleanSpecialist(JSONObject(x), 1, "odd"); for (t in listOf("trade_order", "web_search")) assertFalse("saved: $x $t", Crew.allows(kept, t, { _, _ -> true }))
        }
    }

    /** A built-in bot places no orders until he turns Trading on for it, and says so (R13-R14). */
    @Test fun aBuiltInBotPlacesNoOrdersUntilTradingIsTurnedOn() {
        botsAfresh()
        fun fin() = BotExtras.specialistById("sp-finance")!!
        val off = "Trading is off for this bot. Turn it on in Bots."
        fun may(tool: String, own: JSONObject? = null) = Crew.mayUse(BotJob("j", "g", "", 1).apply { bot = "sp-finance"; specialist = "sp-finance"; access = own }, tool, { null }, { BotExtras.specialistById(it) }) { b, t -> BotExtras.Rules.toolAllowed(b, t) }
        assertTrue(fin().isNull("access")); for (t in listOf("trade_order", "trade_close", "trade_cancel", "trade_plan")) { assertFalse(t, may(t)); assertFalse(t, may(t, JSONObject().put("trading", "write"))) }
        for (t in listOf("web_search", "trade_quote", "trade_stop_all", "browser_open")) assertTrue(t, may(t)); assertFalse(may("tap")); assertTrue(BotExtras.Rules.specialistPrompt(fin()).contains("\"$off\""))
        bots("keep", JSONObject(fin().toString()).put("access", Crew.startAccess(fin()).put("trading", "write")))
        assertTrue(may("trade_order")); assertFalse("none of the kinds it never had", may("tap")); assertFalse(BotExtras.Rules.specialistPrompt(fin()).contains(off))
    }

    /** "Allow the Same Here" takes the offer that was on screen, and no other (R13-R11). */
    @Test fun theOfferTakenIsTheOneThatWasShown() {
        val f = File(dir, "botx.json"); f.writeText("{"); botsAfresh(); val at = System.currentTimeMillis() + 60_000
        fun fromPc(modes: String, t: Long) = bots("applySynced", "botpolicy", "me", JSONObject("""{"level":"careful","modes":$modes,"rules":[],"updatedAt":$t}"""))
        fromPc("""{"command":"allow"}""", at); val shown = BotExtras.offer()!!
        assertEquals(listOf("Without asking you: Run a command that changes things"), shown.lines)
        fromPc("""{"command":"allow","delete":"allow"}""", at + 1)
        assertFalse(BotExtras.useOffered(shown.key)); assertEquals("ask", BotExtras.mode("command")); assertEquals("ask", BotExtras.mode("delete"))
        assertEquals(2, BotExtras.offer()!!.lines.size)
        val ui = File(generateSequence(File(System.getProperty("user.dir")!!).absoluteFile) { it.parentFile }.first { File(it, "tools/offer-fixtures.json").exists() }, "app/src/main/java/com/anjy/atlas/PermissionCenter.kt").readText()
        assertTrue("an Allow that a double tap can't press", ui.contains("AllowTap.guard(TextView(a).apply { text = \"Allow the Same Here\"") && ui.contains("{ o.key })"))
    }

    /** Sync's old place is never used once it should have been reset, even when the file can't be deleted (R13-R13). */
    @Test fun aSyncPlaceThatCantBeResetIsNeverUsedAgain() {
        val f = File(dir, "sync-state.json"); val old = """{"cursor":5,"sent":{"specialist:s1":"x"}}"""; f.writeText(old); set(Sync::class.java, "owed", false)
        assertEquals(5, Sync.place(ctx).optInt("cursor"))
        assertTrue(dir.setWritable(false))
        try { Sync.forgetProgress(ctx); assertTrue(f.exists()); repeat(2) { assertEquals("nothing to call deleted", 0, Sync.place(ctx).length()) } } finally { dir.setWritable(true) }
        assertEquals(0, Sync.place(ctx).length()); assertFalse(f.exists())
        f.writeText(old); assertEquals("a new place is kept", 5, Sync.place(ctx).optInt("cursor"))
        // noted beside it, so it also holds after a restart
        File(dir, "sync-state.reset").writeText(""); assertEquals(0, Sync.place(ctx).length()); assertFalse(f.exists())
    }

    /** A file found damaged just as a sync writes down how far it got: the old place must not come back. */
    @Test fun damageFoundWhileASyncSavesItsPlaceStillResetsIt() {
        val f = File(dir, "sync-state.json"); val old = """{"cursor":5,"sent":{"specialist:s1":"x"}}"""; set(Sync::class.java, "owed", false)
        Sync.savePlace(ctx, Sync.begin()) { old }; assertEquals("an ordinary one is saved", 5, Sync.place(ctx).optInt("cursor"))
        var landed = false
        Sync.savePlace(ctx, Sync.begin()) { Sync.forgetProgress(ctx); landed = true; old }   // after the check, before the write
        assertTrue(landed); assertFalse(f.exists()); assertEquals(0, Sync.place(ctx).length())
        val began = Sync.begin(); Sync.forgetProgress(ctx); Sync.savePlace(ctx, began) { old }; assertFalse("nor by one that began before", f.exists())
        // from another part of Atlas at the same moment
        val at = java.util.concurrent.CountDownLatch(1); val t = Thread { at.await(); Sync.forgetProgress(ctx) }.apply { start() }
        Sync.savePlace(ctx, Sync.begin()) { at.countDown(); Thread.sleep(50); old }; t.join(); assertFalse(f.exists()); assertEquals(0, Sync.place(ctx).length())
    }

    // ---------------------------------------------------------------- connections.json

    @Test fun twoConnectionsAddedAtOnceBothStay() {
        connections.writeText(listed)
        val all = (1..8).map { n -> Thread { Connections.saveServer(ctx, "s$n", "https://s$n.example", null) } }
        all.forEach { it.start() }; all.forEach { it.join() }
        restart(); assertEquals((listOf("notes", "weather") + (1..8).map { "s$it" }).toSet(), names().toSet())
    }

    @Test fun aConnectionThatCouldntBeSavedIsntThere() {
        connections.writeText(listed); assertEquals(listOf("notes", "weather"), names())
        val blocked = File(dir, "connections.json.new"); assertTrue(blocked.mkdir())
        assertTrue(tryTo { Connections.saveServer(ctx, "new", "https://new.example", null) } != null)
        assertTrue(tryTo { Connections.setServer(ctx, "notes", trust = "all") } != null)
        assertEquals(listOf("notes", "weather"), names()); assertEquals("ask", Connections.servers(ctx).single().trust); assertEquals(listed, connections.readText())
    }

    private val listed = """{"servers":[{"name":"notes","url":"https://notes.example","trust":"ask"}],"apis":[{"name":"weather","base":"https://weather.example","description":"d"}]}"""
    private fun names() = Connections.servers(ctx).map { it.name } + Connections.apis(ctx).map { it.name }
    private fun tryTo(f: () -> Unit): String? = try { f(); null } catch (e: Exception) { e.message ?: "?" }

    @Test fun aConnectionListThatCantBeReadIsNeverWrittenOverAndComesBackWithoutARestart() {
        connections.writeText(listed); val said = mutableListOf<String?>()
        unreadable(connections) {
            assertEquals(emptyList<String>(), names())
            said += tryTo { Connections.saveServer(ctx, "new", "https://new.example", null) }
            said += tryTo { Connections.saveApi(ctx, "newapi", "https://api.example", "d", null) }
            tryTo { Connections.setServer(ctx, "notes", trust = "all") }
        }
        assertEquals("the file is what it was", listed, connections.readText())
        for (s in said) assertTrue(s ?: "", (s ?: "").contains("couldn't read"))
        assertEquals(listOf("notes", "weather"), names())
        Connections.saveServer(ctx, "new", "https://new.example", null); restart()
        assertEquals(listOf("notes", "new", "weather"), names())
        assertEquals("ask", Connections.servers(ctx).first { it.name == "notes" }.trust)
    }

    @Test fun aDamagedConnectionListIsKeptAsideBeforeAnythingReplacesIt() {
        for (text in listOf(listed.dropLast(20), "", "\u0000".repeat(50), "[]", """{"servers":{},"apis":[]}""", """{"servers":[{"name":"notes","url":"https://notes.example"},{"url":"x"}],"apis":[]}""")) {
            restart(); File(dir, "unopened").deleteRecursively(); connections.writeText(text)
            assertEquals("none of a damaged list is used", emptyList<String>(), names())
            tryTo { Connections.setServer(ctx, "notes", trust = "all") }
            assertEquals("a change to nothing writes nothing", text, connections.readText())
            Connections.saveServer(ctx, "new", "https://new.example", null)
            assertEquals("kept aside, byte for byte", listOf(text), aside("connections.json").map { it.readText() })
            restart(); assertEquals(listOf("new"), names())
            assertTrue("still told after a restart", Connections.notice()!!.contains("kept aside")); Connections.seen(ctx); restart(); names(); assertEquals("until he has seen it", null, Connections.notice())
        }
    }

    @Test fun nothingSavedYetIsNotAnError() {
        assertEquals(emptyList<String>(), names()); assertEquals(0, Trading.accounts(ctx).size); assertFalse(Trading.killed(ctx))
        assertTrue(run("trade_accounts").startsWith("No trading accounts")); assertEquals(null, addAccount())
        Connections.saveServer(ctx, "new", "https://new.example", null); restart()
        assertEquals(listOf("new"), names()); assertEquals(1, Trading.accounts(ctx).size); assertFalse(Trading.killed(ctx))
        assertFalse(File(dir, "unopened").exists())
    }
}
