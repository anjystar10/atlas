package com.anjy.atlas

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** The phone's risk engine gives the same answers as the PC's (tools/trade-fixtures.json was made by desktop/traderules.js). */
class TradeRulesTest {
    private fun fixtures(): JSONObject {
        var dir: File? = File("").absoluteFile
        while (dir != null && !File(dir, "tools/trade-fixtures.json").exists()) dir = dir.parentFile
        return JSONObject(File(dir!!, "tools/trade-fixtures.json").readText())
    }

    @Test fun everyCaseMatchesThePc() {
        val cases = fixtures().getJSONArray("cases")
        assertTrue(cases.length() >= 25)
        for (i in 0 until cases.length()) {
            val c = cases.getJSONObject(i); val name = c.getString("name"); val e = c.getJSONObject("expect")
            val plan = if (c.isNull("plan")) null else c.getJSONObject("plan")
            val v = TradeRules.check(c.getJSONObject("order"), c.getJSONObject("inst"), c.getJSONObject("market"), c.getJSONObject("account"), c.getJSONObject("state"), plan)
            assertEquals(name, e.getBoolean("ok"), v.ok)
            if (!v.ok) {
                val codes = e.getJSONArray("codes").let { a -> (0 until a.length()).map { a.getString(it) } }
                assertEquals(name, codes, v.reasons.map { it.code })
                continue
            }
            val eo = e.getJSONObject("order"); val o = v.order!!
            for (k in listOf("symbol", "side", "type", "qty", "price", "stop", "stopLoss", "takeProfit")) assertEquals("$name: $k", if (eo.isNull(k)) "null" else eo.getString(k), if (o.isNull(k)) "null" else o.getString(k))
            assertEquals("$name: closing", eo.getBoolean("closing"), o.getBoolean("closing"))
            assertEquals("$name: asks", e.getBoolean("needsApproval"), v.needsApproval)
            // (null: a value that can't be worked out, NaN, as JSON writes it)
            if (e.isNull("estUsd")) assertTrue("$name: est", v.estUsd.isNaN()) else assertEquals("$name: est", e.getDouble("estUsd"), Math.round(v.estUsd * 100) / 100.0, 0.001)
            if (e.isNull("worstCaseUsd")) assertEquals(name, null, v.worstCaseUsd) else assertEquals("$name: worst", e.getDouble("worstCaseUsd"), Math.round(v.worstCaseUsd!! * 100) / 100.0, 0.001)
            assertEquals("$name: summary", e.getString("summary"), v.summary)
        }
    }

    /** PC-R9: a yes is looked at once more, whoever gave it, even if both copies were wrong in the same way. */
    @Test fun aYesIsLookedAtOnceMoreWhoeverGaveIt() {
        val later = 2_000_000_000_000L; val live = JSONObject("""{"id":"a","mode":"live"}""")
        val plan = """{"accountId":"a","confirmed":true,"symbols":["BTC"],"maxOrderUsd":20,"maxOrders":2,"used":1,"expiresAt":$later}"""; val limits = """{"accountId":"a","enabled":true,"symbols":["BTC"],"maxOrderUsd":20,"maxDailyLossUsd":5,"expiresAt":$later}"""
        fun order() = JSONObject("""{"symbol":"BTCUSDT","side":"buy","type":"limit","qty":"1","price":"9","stop":null,"stopLoss":"8","takeProfit":"12","closing":false}""")
        val asked = JSONObject("""{"symbol":"btcusdt","side":"BUY","type":"limit","qty":1,"limit":9,"stopLoss":8,"takeProfit":12}""")
        fun settled(o: JSONObject = order(), byPlan: Boolean = false, byLimits: Boolean = false, p: String? = null, l: String? = null, account: JSONObject = live, money: String = ""","base":"BTC","quote":"USDT""""): TradeRules.Verdict {
            val v = TradeRules.Verdict(true, emptyList(), o, false, byPlan, 9.0, 1.0, "s", byLimits)
            return TradeRules.settle(asked, JSONObject("""{"tickSize":"0.5"$money}"""), JSONObject("""{"bid":8.9,"ask":9,"last":9}"""), account, JSONObject().put("now", 1_900_000_000_000L).put("standing", l?.let { JSONObject(it) } ?: JSONObject.NULL), p?.let { JSONObject(it) }, v, v)
        }
        RustCore.differed.set(0)
        for (v in listOf(settled(byPlan = true, p = plan), settled(byLimits = true, l = limits), settled(account = JSONObject("""{"id":"a","mode":"paper"}""")))) assertTrue(v.ok && !v.needsApproval)
        assertEquals("nothing to count", 0, RustCore.differed.get())
        val asks = mapOf("no cover named" to settled(p = plan, l = limits), "a plan that isn't there" to settled(byPlan = true, l = limits), "limits that aren't there" to settled(byLimits = true, p = plan),
            "not confirmed" to settled(byPlan = true, p = plan.replace("true", "false")), "over" to settled(byPlan = true, p = plan.replace("$later", "1000")), "used up" to settled(byPlan = true, p = plan.replace("\"used\":1", "\"used\":2")),
            "unreadable" to settled(byPlan = true, p = plan.replace("$later", "\"soon\"")), "another account's" to settled(byPlan = true, p = plan.replace("\"a\"", "\"b\"")), "off" to settled(byLimits = true, l = limits.replace("true", "false")),
            "a plan for less" to settled(byPlan = true, p = plan.replace("\"maxOrderUsd\":20", "\"maxOrderUsd\":8")), "for another coin" to settled(byPlan = true, p = plan.replace("BTC", "ETH")), "limits for less" to settled(byLimits = true, l = limits.replace(":5,", ":0.5,")),
            "limits without an end" to settled(byLimits = true, l = limits.replace("$later", "null")), "another account's limits" to settled(byLimits = true, l = limits.replace("\"a\"", "\"b\"")))
        for ((what, v) in asks) assertTrue("$what: he is asked", v.ok && v.needsApproval)
        assertEquals("each is counted", asks.size, RustCore.differed.getAndSet(0))
        // in another currency than dollars, or one nobody can name, nothing covers it (LIVE-R1)
        for (m in listOf("", ""","base":"BTC","quote":"EUR"""", ""","base":"ETH","quote":"USDT"""")) { assertTrue(m, settled(byPlan = true, p = plan, money = m).needsApproval); assertTrue(m, settled(byLimits = true, l = limits, money = m).needsApproval) }
        RustCore.differed.set(0)
        val wrong = mapOf<String, Any>("symbol" to "ETHUSDT", "side" to "sell", "closing" to true, "price" to JSONObject.NULL, "type" to "market", "stopLoss" to JSONObject.NULL, "takeProfit" to JSONObject.NULL)
        for ((k, x) in wrong) { val v = settled(order().put(k, x), byPlan = true, p = plan); assertTrue("$k isn't what was asked: refused", !v.ok && v.reasons.single().code == "differ") }
        assertEquals(wrong.size, RustCore.differed.getAndSet(0))
        // the size and the prices themselves (PC-R14): never more than was asked for, each price within a step
        for ((k, x) in listOf("qty" to "1.01", "qty" to "x", "price" to "9.6", "price" to "8.4", "stopLoss" to "7.4", "takeProfit" to "12.6")) assertFalse("$k $x", settled(order().put(k, x), byPlan = true, p = plan).ok)
        for ((k, x) in listOf("qty" to "0.9", "price" to "9.5", "stopLoss" to "8.5", "takeProfit" to "11.5")) assertTrue("$k $x", settled(order().put(k, x), byPlan = true, p = plan).ok)
        RustCore.differed.set(0)
    }

    /** PC-R13: a stop from the other device holds if either copy sees it; an answer without its field is a stop. */
    @Test fun aStopEitherCopySeesHolds() {
        val stop = JSONObject("""{"killed":true,"stop":"s9"}"""); val new = JSONObject("{}"); val had = JSONObject("""{"stops":["s9"]}""")
        fun said(answer: String, state: JSONObject, rec: JSONObject? = stop): String? { RustStandIn.pretend = { rule, _ -> if (rule == "trade.stop") answer else null }; return try { TradeRules.stopFromOther(state, rec) } finally { RustStandIn.pretend = null } }
        RustCore.differed.set(0)
        assertEquals("s9", said("""{"fromOther":"s9"}""", new)); assertEquals(null, said("""{"fromOther":null}""", had)); assertEquals(0, RustCore.differed.get())
        assertEquals("Rust sees none", "s9", said("""{"fromOther":null}""", new)); assertEquals("only Rust sees one", "s9", said("""{"fromOther":"s9"}""", had))
        for (part in listOf("{}", """{"fromOther":7}""")) for (state in listOf(new, had)) assertEquals("$part means stopped", "s9", said(part, state))
        assertEquals("each is counted", 6, RustCore.differed.getAndSet(0))
        assertEquals("a stop that is off there stops nothing", null, said("{}", new, JSONObject("""{"killed":false,"stop":"s9"}"""))); assertEquals(null, said("{}", new, null))
        RustCore.differed.set(0)
    }

    /** PC-R10: nothing in the app can stand in for Rust, not in a debug build either (the one he installs is one). */
    @Test fun theAppItselfHasNoStandInForRust() {
        var dir: File? = File("").absoluteFile; val at = "app/src/main/java/com/anjy/atlas"
        while (dir != null && !File(dir, at).exists()) dir = dir.parentFile
        val own = File(dir!!, "$at/RustStandIn.kt").readText().substringAfter("object RustStandIn")
        assertTrue(own, own.contains("JSONObject): String? = null") && !Regex("\\bva[rl]\\b").containsMatchIn(own)); assertFalse(File(dir, "$at/RustCore.kt").readText().contains("pretend"))
    }

    @Test fun roundingMatches() {
        val r = fixtures().getJSONArray("rounding")
        for (i in 0 until r.length()) {
            val c = r.getJSONObject(i)
            assertEquals(c.toString(), c.getString("floor"), TradeRules.floorTo(c.getString("value").toDouble(), c.getString("step")))
            assertEquals(c.toString(), c.getString("round"), TradeRules.roundTo(c.getString("value").toDouble(), c.getString("step")))
        }
    }

    @Test fun hoursMatch() {
        val h = fixtures().getJSONArray("hours")
        for (i in 0 until h.length()) {
            val c = h.getJSONArray(i)
            val hours = if (c.isNull(0)) null else TradeRules.Hours.from(c.getJSONObject(0))
            assertEquals(c.toString(), c.getBoolean(3), TradeRules.inHours(hours, c.getInt(1), c.getInt(2)))
        }
    }

    /** LIVE-R7: only contracts surely worth dollars; Rust and the Kotlin beside it say the same of every one. */
    @Test fun onlyContractsSurelyInDollars() {
        val before = RustCore.fallbacks.get()
        for (id in listOf("CON.F.US.ENQ.Z26", "CON.F.US.EP.H7", "CON.F.US.CLE.F27", "CON.F.US.RP.Z26", "CON.F.US.XYZ.Z26", "CON.F.EU.FDAX.Z26", "x CON.F.US.ENQ.Z26", "CON.F.US.enq.Z26", "")) for (name in listOf("NQZ6", "esh27", "CLF7", "RPZ6", "XYZZ6", "NQ", "")) for (pv in listOf(20.0, 50.0, 0.0, -20.0, Double.NaN)) {
            val rust = RustCore.bool(RustCore.call("trade.dollarContract", RustCore.args("id" to id, "name" to name, "pointValue" to pv))!!); assertEquals("$id $name $pv", rust, TradeRules.dollarContractKt(id, name, pv)); assertEquals("$id $name $pv", rust, TradeRules.dollarContract(id, name, pv))
        }
        assertTrue(TradeRules.dollarContract("CON.F.US.ENQ.Z26", "NQZ6", 20.0)); assertFalse(TradeRules.dollarContract("CON.F.US.ENQ.Z26", "NQZ6", 50.0)); assertFalse(TradeRules.dollarContract("CON.F.US.CLE.Z26", "CLZ6", 1000.0)); assertEquals(before, RustCore.fallbacks.get())
    }

    @Test fun allowedSymbolsNeedMoreThanAPrefix() {
        val a = fixtures().getJSONArray("symbols")
        for (i in 0 until a.length()) {
            val c = a.getJSONArray(i)
            assertEquals(c.toString(), c.getBoolean(2), TradeRules.symbolAllowed(c.getString(0), c.getString(1)))
        }
    }

    @Test fun signingFollowsTheDocsAndRfc4231() {
        val f = fixtures()
        val h = f.getJSONObject("hmac")
        assertEquals(h.getString("hex"), TradeRules.hmacHex(h.getString("key"), h.getString("data")))
        val b = f.getJSONObject("bybitPayload")
        assertEquals(b.getString("expect"), TradeRules.bybitPayload(b.getString("ts"), b.getString("key"), b.getString("recv"), b.getString("query")))
    }

    @Test fun theStopSwitchCrossesDevicesLikeThePc() {
        val fx = fixtures().getJSONObject("stopSync")
        fun arr(k: String) = fx.getJSONArray(k).let { a -> (0 until a.length()).map { a.getJSONObject(it) } }
        for (c in arr("stopIdOf")) assertEquals(c.getString("name"), c.getString("out"), TradeRules.stopIdOf(c.getJSONObject("state")))
        for (c in arr("record")) {
            val got = TradeRules.stopRecord(c.getJSONObject("state"))
            if (c.isNull("out")) assertEquals(c.getString("name"), null, got)
            else {
                val o = c.getJSONObject("out"); val n = c.getString("name")
                assertEquals(n, 3, got!!.length())
                assertEquals(n, o.getBoolean("killed"), got.getBoolean("killed")); assertEquals(n, o.getString("stop"), got.getString("stop")); assertEquals(n, o.getLong("updatedAt"), got.getLong("updatedAt"))
            }
        }
        val cases = arr("fromOther"); assertTrue(cases.size >= 100)
        for (c in cases) {
            val rec = c.opt("rec") as? JSONObject   // null, or a string that isn't a record at all
            assertEquals(c.getString("name"), if (c.isNull("out")) null else c.getString("out"), TradeRules.stopFromOther(c.getJSONObject("state"), rec))
        }
        for (c in arr("addStop")) assertEquals(c.getJSONArray("out").toString(), TradeRules.addStop(c.optJSONArray("stops"), c.getString("id")).toString())
    }

    @Test fun theModelCannotRaiseTheLimitsItself() {
        // limits come only from the account the user saved; a live account with no limits gets the strict defaults
        val l = TradeRules.limitsFor(JSONObject().put("mode", "live"))
        assertEquals(50.0, l.maxOrderUsd, 0.0); assertEquals(2, l.maxOrdersPerDay); assertFalse(l.allowDerivatives)
        assertEquals("$1,234,567.89", TradeRules.money(1234567.891))
        assertEquals("an unknown amount", TradeRules.money(Double.NaN))   // an equity that couldn't be read (it threw before)
    }

    // ---- scan 3: generated (property-style) cases made by the PC's traderules.js (desktop/test/make-scan3-fixtures.mjs)
    @Test fun everyGeneratedCaseMatchesThePc() {
        val cases = fixtures().getJSONArray("generated")
        assertTrue(cases.length() >= 400)
        for (i in 0 until cases.length()) {
            val c = cases.getJSONObject(i); val name = c.getString("name"); val e = c.getJSONObject("expect")
            val plan = if (c.isNull("plan")) null else c.getJSONObject("plan")
            val v = TradeRules.check(c.getJSONObject("order"), c.getJSONObject("inst"), c.getJSONObject("market"), c.getJSONObject("account"), c.getJSONObject("state"), plan)
            if (!e.getBoolean("ok")) {
                val codes = e.getJSONArray("codes").let { a -> (0 until a.length()).map { a.getString(it) } }
                assertEquals(name, codes.toString(), if (v.ok) "ok" else v.reasons.map { it.code }.toString())
                continue
            }
            assertTrue(name, v.ok)
            val eo = e.getJSONObject("order"); val o = v.order!!
            for (k in listOf("symbol", "side", "type", "qty", "price", "stop", "stopLoss", "takeProfit")) assertEquals("$name: $k", if (eo.isNull(k)) "null" else eo.getString(k), if (o.isNull(k)) "null" else o.getString(k))
            assertEquals("$name: closing", eo.getBoolean("closing"), o.getBoolean("closing"))
            assertEquals("$name: asks", e.getBoolean("needsApproval"), v.needsApproval)
            assertEquals("$name: plan", e.getBoolean("coveredByPlan"), v.coveredByPlan)
            assertEquals("$name: limits", e.getBoolean("coveredByLimits"), v.coveredByLimits)
            // (null: a value that can't be known, NaN, as JSON writes it)
            if (e.isNull("estUsd")) assertTrue("$name: est", v.estUsd.isNaN()) else assertEquals("$name: est", e.getDouble("estUsd"), v.estUsd, 1e-9 * maxOf(1.0, Math.abs(v.estUsd)))
            if (e.isNull("worstCaseUsd")) assertEquals(name, null, v.worstCaseUsd) else assertEquals("$name: worst", e.getDouble("worstCaseUsd"), v.worstCaseUsd!!, 1e-9 * maxOf(1.0, e.getDouble("worstCaseUsd")))
            assertEquals("$name: summary", e.getString("summary"), v.summary)
        }
    }

    @Test fun ordersGuardingAPositionLikeThePc() {
        val cases = fixtures().getJSONArray("protects")
        for (i in 0 until cases.length()) {
            val c = cases.getJSONObject(i)
            assertEquals(c.toString(), c.getBoolean("want"), TradeRules.protectsPosition(c.optJSONObject("order"), c.optJSONArray("positions")))
        }
    }

    // ---------------------------------------------------------------- absurd numbers from a broker or the AI (R26)

    private val absurd: JSONObject by lazy {
        var dir: File? = File("").absoluteFile
        while (dir != null && !File(dir, "tools/trade-number-fixtures.json").exists()) dir = dir.parentFile
        JSONObject(File(dir!!, "tools/trade-number-fixtures.json").readText())
    }
    private fun all(k: String) = absurd.getJSONArray(k).let { a -> List(a.length()) { a.getJSONObject(it) } }

    @Test fun numbersAreReadLikeOnThePc() {
        for (c in all("numbers")) {
            val x = TradeRules.numberOf(c.opt("v"))
            if (c.isNull("out")) assertTrue(c.toString(), x.isNaN()) else assertEquals(c.toString(), c.getDouble("out"), x, 0.0)
            assertEquals(c.toString(), c.getBoolean("usable"), TradeRules.usable(x)); assertEquals(c.toString(), c.getBoolean("sane"), TradeRules.sane(x))
        }
        for (c in all("rounding")) {
            val v = TradeRules.numberOf(c.opt("value"))
            assertEquals(c.toString(), if (c.isNull("floor")) null else c.getString("floor"), TradeRules.floorTo(v, c.opt("step")))
            assertEquals(c.toString(), if (c.isNull("round")) null else c.getString("round"), TradeRules.roundTo(v, c.opt("step")))
        }
        for (c in all("sendable")) assertEquals(c.toString(), c.getBoolean("out"), TradeRules.sendable(c.getJSONObject("o")))
    }

    /** An order that may guard a position that can't be read is left alone. */
    @Test fun ordersThatMayGuardAPositionLikeThePc() {
        for (c in all("guards")) {
            assertEquals(c.toString(), c.getString("out"), TradeRules.guardOf(c.getJSONObject("order"), c.optJSONArray("positions")))
            assertEquals(c.toString(), c.getString("out") != "no", TradeRules.protectsPosition(c.getJSONObject("order"), c.optJSONArray("positions")))
        }
    }

    /** What the AI put in an order, a close or a plan, what a plan says to him, and what a day starts from (R26-R1, R2, R10). */
    @Test fun whatWasAskedForIsReadLikeOnThePc() {
        fun plain(o: Any?): Any? = when (o) { is JSONObject -> o.keys().asSequence().associateWith { plain(o.get(it)) }; is org.json.JSONArray -> List(o.length()) { plain(o.get(it)) }; is Number -> o.toDouble(); else -> o }
        fun error(c: JSONObject) = if (c.isNull("error")) null else c.getString("error")
        for (c in all("asked")) TradeRules.askedOrder(c.getJSONObject("args")).let { assertEquals("$c", error(c), it.error); assertEquals("$c", plain(c.optJSONObject("order")), plain(it.value)) }
        for (c in all("closes")) assertEquals("$c", error(c), TradeRules.unknownArgs("trade_close", c.getJSONObject("args")))
        for (c in all("plans")) TradeRules.planOf(c.getJSONObject("args"), c.getJSONObject("account"), 1000).let {
            assertEquals("$c", error(c), it.error); assertEquals("$c", plain(c.optJSONObject("plan")), plain(it.value))
            it.value?.let { p -> assertEquals(c.getString("text"), TradeRules.planText(p, "LIVE · Bybit", 1000)) }
        }
        for (c in all("held")) assertEquals("$c", plain(c.getJSONObject("out")), plain(TradeRules.heldMatch(if (c.isNull("asked")) null else c.getString("asked"), c.getJSONArray("held"))))
        for (c in all("days")) assertEquals("$c", plain(c.getJSONObject("out")), plain(TradeRules.rollDay(c.getJSONObject("state"), "d", c.opt("equity"))))
    }

    @Test fun ordersWithAbsurdNumbersMatchThePc() {
        for (c in all("cases")) {
            val name = c.getString("name"); val e = c.getJSONObject("expect")
            for (v in listOf(run(c, TradeRules::check), run(c, TradeRules::checkKt))) {
                assertEquals(name, if (e.getBoolean("ok")) "ok" else e.getJSONArray("codes").toString(), if (v.ok) "ok" else org.json.JSONArray(v.reasons.map { it.code }).toString())
                if (!v.ok) continue
                val eo = e.getJSONObject("order"); val o = v.order!!
                for (k in listOf("symbol", "side", "type", "qty", "price", "stop", "stopLoss", "takeProfit")) assertEquals("$name: $k", if (eo.isNull(k)) "null" else eo.getString(k), if (o.isNull(k)) "null" else o.getString(k))
                assertEquals(name, listOf(e.getBoolean("needsApproval"), e.getBoolean("coveredByPlan"), e.getBoolean("coveredByLimits")), listOf(v.needsApproval, v.coveredByPlan, v.coveredByLimits))
                assertEquals(name, e.getString("summary"), v.summary)
            }
        }
    }
    private fun run(c: JSONObject, check: (JSONObject, JSONObject, JSONObject, JSONObject, JSONObject, JSONObject?) -> TradeRules.Verdict) =
        check(c.getJSONObject("order"), c.getJSONObject("inst"), c.getJSONObject("market"), c.getJSONObject("account"), c.getJSONObject("state"), c.optJSONObject("plan"))

    /** The case a random test found: an absurd holding was sized "Infinity". */
    @Test fun closingAnAbsurdHoldingIsRefusedAndSaysItIsStillOpen() {
        val v = run(all("cases")[0], TradeRules::checkKt)
        assertFalse(v.ok); assertTrue(v.reasons[0].text, v.reasons[0].text.contains("still open") && v.reasons[0].text.contains("your broker's own app"))
    }

    /** Random orders with absurd numbers in any field, from a fixed seed (a red run is never bad luck): what passes is real. */
    @Test fun whateverIsAbsurdWhatPassesIsReal() {
        val rnd = java.util.Random(20261224); val nul = JSONObject.NULL
        val odd = listOf<Any>(1e306, -1e306, 5e-324, 1e-300, 0, -1, "1e309", "NaN", "Infinity", "0x10", "1,000", "", "abc", "5d", "0x1p3", true, nul, org.json.JSONArray().put(5), 1e16, 9e14)
        fun n(good: Any): Any = if (rnd.nextInt(8) == 0) odd[rnd.nextInt(odd.size)] else good
        fun given(o: JSONObject, k: String) = !o.isNull(k) && o.opt(k) != ""
        fun real(v: Any?) = v is String && Regex("[0-9]+(\\.[0-9]+)?").matches(v) && TradeRules.usable(v.toDouble())
        var passed = 0; var closed = 0
        repeat(6000) {
            val type = listOf("market", "market", "limit", "stop")[rnd.nextInt(4)]; val closing = rnd.nextBoolean()
            val o = JSONObject().put("symbol", "BTCUSDT").put("side", if (rnd.nextBoolean()) "buy" else "sell").put("type", type).put("closing", closing).put("qty", n(0.001))
            if (type != "market") o.put(type, n(67000)); if (rnd.nextInt(3) == 0) o.put("stopLoss", n(66000)); if (rnd.nextInt(3) == 0) o.put("takeProfit", n(68000))
            val inst = JSONObject().put("tickSize", n("0.01")).put("qtyStep", n("0.000001")).put("minQty", n("0.000048")).put("minNotional", n("1")).put("pointValue", n(1)).put("base", "BTC").put("quote", "USDT")
            val market = JSONObject().put("bid", n(66999)).put("ask", n(67001)).put("last", n(67000))
            val a = JSONObject().put("id", "a").put("name", "A").put("mode", if (rnd.nextBoolean()) "live" else "paper").put("limits", JSONObject().put("maxOrderUsd", n(1000)).put("maxDailyLossUsd", n(1000)).put("maxOpenPositions", n(5)).put("maxOrdersPerDay", n(20)))
            val st = JSONObject().put("dayStartEquity", n(50000)).put("equity", n(49990)).put("ordersToday", n(1)).put("minuteOfDay", 600).put("isoDay", 1).put("now", 1000)
            val plan = JSONObject().put("accountId", "a").put("confirmed", true).put("maxOrders", n(5)).put("used", n(0)).put("maxOrderUsd", n(100)).put("expiresAt", n(5000))
            val v = TradeRules.checkKt(o, inst, market, a, st, plan); val all = "$o $inst $market $a $st $plan ${v.order} ${v.reasons.map { it.code }}"
            val step = TradeRules.numberOf(inst.opt("qtyStep")); val qty = TradeRules.numberOf(o.opt("qty"))
            if (closing && type == "market" && !given(o, "stopLoss") && !given(o, "takeProfit") && qty == 0.001 && step == 0.000001) {
                val tooSmall = TradeRules.numberOf(inst.opt("minQty")).let { TradeRules.usable(it) && it > qty } || TradeRules.numberOf(inst.opt("minNotional")).let { TradeRules.usable(it) && it > 60 }
                assertTrue("a real position couldn't be closed: $all", v.ok || tooSmall); closed++
            }
            if (!v.ok) { assertTrue(all, v.reasons.isNotEmpty()); return@repeat }
            passed++; val x = v.order!!
            assertTrue(all, real(x.opt("qty")))
            for ((k, must) in listOf("price" to (type == "limit"), "stop" to (type == "stop"), "stopLoss" to given(o, "stopLoss"), "takeProfit" to given(o, "takeProfit"))) assertTrue("$k $all", if (must) real(x.opt(k)) else x.isNull(k))
            assertTrue(all, TradeRules.usable(v.estUsd) || (closing && !v.coveredByPlan && !v.coveredByLimits))
            assertFalse(v.summary, Regex("NaN|Infinity|E[0-9]").containsMatchIn(v.summary))
        }
        assertTrue("$passed passed, $closed real closes", passed > 800 && closed > 300)
    }
}
