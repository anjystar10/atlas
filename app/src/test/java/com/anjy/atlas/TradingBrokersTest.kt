package com.anjy.atlas

import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Before
import org.junit.Test
import java.net.InetAddress
import java.net.ServerSocket
import java.net.URI
import java.net.URLDecoder

/** The phone's broker clients against a local stand-in for Bybit V5 and the ProjectX Gateway (same shapes as desktop/test/fixtures/brokers.js). */
class TradingBrokersTest {
    private lateinit var srv: ServerSocket
    /** One request as the stand-in sees it, and how it answers. */
    private class Ex(val requestMethod: String, val requestURI: URI, val headers: Map<String, String>, val body: String) {
        var code = 200; var out = ""
    }
    private lateinit var base: String
    private val orders = mutableListOf<JSONObject>()
    private var bracketsMode = true
    /** Every tag an order was sent with, refused or not: they must be unique across the account (ProjectX's docs), and a repeat is errorCode 2. */
    private val tags = mutableListOf<String>()
    private var pxPositions = "[]"
    private var btc = """"walletBalance":"0.002","locked":"0","usdValue":"134""""
    private var equity = "634"
    private var coins: String? = null
    private var ask = "67000.1"
    private var nqTick = """"tickSize":0.25,"tickValue":5"""
    /** The answers to the next orders and closes, first to last (null: a good one). */
    private val canned = ArrayDeque<Pair<Int, String>?>()

    @Before fun start() {
        srv = ServerSocket(0, 50, InetAddress.getByName("127.0.0.1"))
        Thread {
            while (!srv.isClosed) {
                val sock = try { srv.accept() } catch (_: Exception) { break }
                sock.use { so ->
                    val inp = so.getInputStream().buffered()
                    fun line(): String { val b = StringBuilder(); while (true) { val c = inp.read(); if (c < 0 || c == '\n'.code) break; if (c != '\r'.code) b.append(c.toChar()) }; return b.toString() }
                    val first = line().split(" "); if (first.size < 2) return@use
                    val headers = mutableMapOf<String, String>()
                    while (true) { val l = line(); if (l.isEmpty()) break; headers[l.substringBefore(":").trim().lowercase()] = l.substringAfter(":").trim() }
                    val n = headers["content-length"]?.toIntOrNull() ?: 0
                    val raw = ByteArray(n); var got = 0; while (got < n) { val r = inp.read(raw, got, n - got); if (r < 0) break; got += r }
                    val ex = Ex(first[0], URI(first[1]), headers, String(raw, Charsets.UTF_8))
                    handle(ex)
                    val b = ex.out.toByteArray()
                    so.getOutputStream().apply { write("HTTP/1.1 ${ex.code} X\r\nContent-Type: application/json\r\nContent-Length: ${b.size}\r\nConnection: close\r\n\r\n".toByteArray()); write(b); flush() }
                }
            }
        }.apply { isDaemon = true }.start()
        base = "http://127.0.0.1:${srv.localPort}"
    }
    @After fun stop() { srv.close() }

    /** More pairs, when a test asks for them: what the exchange says of each. */
    private var pairs = mapOf<String, String>()
    private var nqName = """"id":"CON.F.US.ENQ.Z26","name":"NQZ6""""
    private fun handle(ex: Ex) {
        run {
            val body = ex.body
            val path = ex.requestURI.path; val query = ex.requestURI.rawQuery ?: ""
            fun send(code: Int, s: String) { ex.code = code; ex.out = s }
            if (path in listOf("/v5/order/create", "/api/Order/place", "/api/Position/closeContract")) canned.removeFirstOrNull()?.let { return@run send(it.first, it.second) }
            fun ok(result: String) = send(200, """{"retCode":0,"retMsg":"OK","result":$result}""")
            if (path.startsWith("/v5/")) {
                if (!path.startsWith("/v5/market/")) {
                    val h = ex.headers
                    val payload = h["x-bapi-timestamp"] + h["x-bapi-api-key"] + h["x-bapi-recv-window"] + (if (ex.requestMethod == "GET") query else body)
                    if (h["x-bapi-api-key"] != "k1" || h["x-bapi-sign"] != TradeRules.hmacHex("s1", payload)) return@run send(200, """{"retCode":10004,"retMsg":"error sign!","result":{}}""")
                }
                val q = query.split("&").filter { it.contains("=") }.associate { it.substringBefore("=") to URLDecoder.decode(it.substringAfter("="), "UTF-8") }
                when (path) {
                    "/v5/market/instruments-info" -> if (pairs.containsKey(q["symbol"].orEmpty())) ok("""{"list":[{${pairs[q["symbol"].orEmpty()]},"lotSizeFilter":{"basePrecision":"0.0001","minOrderQty":"0.0001","minOrderAmt":"0.0001"},"priceFilter":{"tickSize":"0.01"}}]}""") else if (q["symbol"] != "BTCUSDT") ok("""{"list":[]}""") else
                        ok("""{"list":[{"symbol":"BTCUSDT","baseCoin":"BTC","quoteCoin":"USDT","lotSizeFilter":{"basePrecision":"0.000001","minOrderQty":"0.000048","minOrderAmt":"1"},"priceFilter":{"tickSize":"0.01"}}]}""")
                    "/v5/market/tickers" -> ok("""{"list":[{"symbol":"BTCUSDT","bid1Price":"66999.9","ask1Price":"$ask","lastPrice":"67000"}]}""")
                    "/v5/account/wallet-balance" -> ok("""{"list":[{"totalEquity":"$equity","coin":${coins ?: """[{"coin":"BTC",$btc},{"coin":"USDT","walletBalance":"500","locked":"0","usdValue":"500"}]"""}}]}""")
                    "/v5/order/realtime" -> ok("""{"list":[]}""")
                    "/v5/order/create" -> { orders.add(JSONObject(body)); ok("""{"orderId":"by1"}""") }
                    else -> send(404, "{}")
                }
                return@run
            }
            val b = if (body.isEmpty()) JSONObject() else JSONObject(body)
            if (path == "/api/Auth/loginKey") return@run send(200, if (b.optString("apiKey") == "pk1") """{"token":"tok","success":true,"errorCode":0}""" else """{"token":null,"success":false,"errorCode":3,"errorMessage":"bad key"}""")
            if (ex.headers["authorization"] != "Bearer tok") return@run send(401, "{}")
            val nq = """{$nqName,$nqTick,"activeContract":true}"""
            when (path) {
                "/api/Account/search" -> send(200, """{"accounts":[{"id":465,"name":"PRAC-V2-1","balance":50000,"canTrade":true}],"success":true,"errorCode":0}""")
                "/api/Contract/search" -> send(200, """{"contracts":[$nq],"success":true,"errorCode":0}""")
                "/api/Contract/searchById" -> send(200, """{"contract":${if (b.optString("contractId").endsWith("H27")) nq.replace("Z26", "H27").replace("NQZ6", "NQH7") else nq},"success":true,"errorCode":0}""")
                "/api/Position/searchOpen" -> send(200, """{"positions":$pxPositions,"success":true,"errorCode":0}""")
                "/api/Position/closeContract" -> send(200, """{"success":true,"errorCode":0}""")
                "/api/Order/searchOpen" -> send(200, """{"orders":[],"success":true,"errorCode":0}""")
                "/api/Order/place" -> {
                    val tag = b.optString("customTag"); if (tag in tags) return@run send(200, """{"orderId":null,"success":false,"errorCode":2,"errorMessage":"Duplicate customTag"}"""); tags.add(tag)
                    if ((b.has("stopLossBracket") || b.has("takeProfitBracket")) && !bracketsMode) return@run send(200, """{"orderId":null,"success":false,"errorCode":2,"errorMessage":"Brackets need Auto OCO"}""")
                    orders.add(b); send(200, """{"orderId":${9000 + orders.size},"success":true,"errorCode":0}""")
                }
                else -> send(404, """{"success":false,"errorCode":404}""")
            }
        }
    }

    private val fx by lazy { JSONObject(java.io.File(generateSequence(java.io.File(System.getProperty("user.dir")!!).absoluteFile) { it.parentFile }.first { java.io.File(it, "tools/order-answer-fixtures.json").exists() }, "tools/order-answer-fixtures.json").readText()) }
    private fun codes(k: String) = fx.getJSONArray(k).let { a -> List(a.length()) { a.getInt(it) } }
    private val spot get() = JSONObject().put("symbol", "BTCUSDT").put("side", "buy").put("type", "market").put("qty", "0.001").put("stopLoss", JSONObject.NULL).put("takeProfit", JSONObject.NULL)
    private val nq get() = JSONObject().put("symbol", "NQZ6").put("side", "buy").put("type", "market").put("qty", "1").put("refPrice", 21000.0).put("stopLoss", JSONObject.NULL).put("takeProfit", JSONObject.NULL)
    private fun failing(vararg answers: Pair<Int, String>?, f: () -> Unit): Trading.TradeError { canned.clear(); canned.addAll(answers); try { f() } catch (e: Trading.TradeError) { return e }; throw AssertionError("it went through: ${answers.toList()}") }

    /** "I don't know" is never taken for a refusal (R13-R10). */
    @Test fun anAnswerThatMeansItMayExistIsUnsure() {
        val by = Trading.Bybit("k1", "s1", base); val p = Trading.ProjectX("jane", "pk1", base, 465)
        for ((k, unsure) in listOf("bybitUnsure" to true, "bybitRefused" to false)) for (c in codes(k)) assertEquals("$c", unsure, failing(200 to """{"retCode":$c,"retMsg":"m"}""") { by.place(spot, "t") }.unsure)
        for ((k, unsure) in listOf("projectxUnsure" to true, "projectxRefused" to false)) for (c in codes(k)) assertEquals("$c", unsure, failing(200 to """{"success":false,"errorCode":$c}""") { p.place(nq, "t") }.unsure)
        fx.getJSONArray("answers").let { a -> for (i in 0 until a.length()) { val c = a.getJSONObject(i); val r = c.getInt("http") to c.getString("body")
            assertEquals("$c", c.getBoolean("unsure"), (if (c.getString("broker") == "bybit") failing(r, r) { by.place(spot, "t") } else failing(r, r) { p.place(nq, "t") }).unsure) } }
        for (r in listOf(200 to """{"success":false,"errorCode":5}""", 200 to "{}", 502 to "")) assertTrue("$r", failing(r) { p.closeContract("CON.F.US.ENQ.Z26") }.unsure)
    }

    /** An order whose stop loss isn't taken is sent once, never again without it (R26-R11, R26-R12). */
    @Test fun anOrderWhoseStopLossIsntTakenIsSentOnce() {
        val p = Trading.ProjectX("jane", "pk1", base, 465); val o = nq.put("stopLoss", "20990").put("takeProfit", "21020"); bracketsMode = false; orders.clear(); tags.clear()
        failing { p.place(o, "t1") }.let { assertTrue(it.message!!, it.message!!.contains("nothing was sent. Turn on \"Auto OCO Brackets\"") && it.message!!.contains("Risk Settings")); assertFalse(it.unsure) }
        assertEquals(listOf("t1"), tags); assertTrue(orders.isEmpty())
        failing(200 to """{"orderId":777,"success":false,"errorCode":2,"errorMessage":"Invalid size"}""") { p.place(o, "t2") }.let { assertTrue(it.message!!, it.message!!.contains("Invalid size") && !it.message!!.contains("Auto OCO")) }
        assertEquals("nothing after the refused one", listOf("t1"), tags); assertTrue(orders.isEmpty())
        failing(504 to "") { p.place(o, "t3") }.let { assertTrue(it.unsure) }
    }

    /** R26-R13: found by the name he uses, in any month; two of them: asked which; an incomplete answer is never "none". */
    @Test fun aPositionIsFoundByTheNameHeUses() {
        val b = Trading.Bybit("k1", "s1", base)
        for (n in listOf("BTC", "BTC/USDT", " btcusdt ")) assertEquals(n, "BTCUSDT", b.closeOrder(n).optString("symbol"))
        b.closeOrder("ETH").let { assertTrue("$it", it.optBoolean("none") && it.getJSONArray("held").toString() == "[\"BTCUSDT\"]") }
        val p = Trading.ProjectX("jane", "pk1", base, 465); val h = """{"contractId":"CON.F.US.ENQ.H27","size":1,"type":1}"""; val z = """{"contractId":"CON.F.US.ENQ.Z26","size":1,"type":2}"""
        pxPositions = "[$h]"; p.closeOrder("NQ").let { assertEquals("NQH7", it.optString("symbol")); assertEquals("sell", it.optString("side")); assertEquals("CON.F.US.ENQ.H27", it.optString("closeContract")) }
        pxPositions = "[$h,$z]"; assertEquals("[\"NQH7\",\"NQZ6\"]", p.closeOrder("NQ").getJSONArray("many").toString()); assertEquals("buy", p.closeOrder("NQZ6").optString("side"))
        pxPositions = "null"; failing { p.closeOrder("NQ") }.let { assertTrue(it.message!!, it.message!!.contains("incomplete answer")) }
        coins = "null"; failing { b.closeOrder("BTC") }.let { assertTrue(it.message!!, it.message!!.contains("incomplete answer")) }
    }

    @Test fun bybitSignsReadsAndPlacesPlainSpot() {
        val b = Trading.Bybit("k1", "s1", base)
        val inst = b.inst("btcusdt")
        assertEquals("0.000001", inst.optString("qtyStep")); assertEquals("0.01", inst.optString("tickSize")); assertEquals(false, inst.optBoolean("futures"))
        assertEquals(67000.1, b.quote("BTCUSDT").optDouble("ask"), 1e-9)
        val acct = b.account()
        assertEquals(634.0, acct.optDouble("equity"), 1e-9); assertEquals(500.0, acct.optDouble("cash"), 1e-9)
        assertEquals("BTCUSDT", acct.getJSONArray("positions").getJSONObject(0).optString("symbol"))
        val (id, _) = b.place(JSONObject().put("symbol", "BTCUSDT").put("side", "buy").put("type", "market").put("qty", "0.000746").put("stopLoss", JSONObject.NULL).put("takeProfit", JSONObject.NULL), "atlas-t1")
        assertEquals("by1", id)
        val o = orders.single()
        assertEquals("spot", o.optString("category")); assertEquals("Buy", o.optString("side")); assertEquals("Market", o.optString("orderType"))
        assertEquals("0.000746", o.optString("qty")); assertEquals("baseCoin", o.optString("marketUnit")); assertEquals(0, o.optInt("isLeverage", -1))
        try { Trading.Bybit("k1", "wrong", base).account(); fail("a bad secret must fail") } catch (e: Trading.TradeError) { assertTrue(e.message!!.contains("error sign")) }
        try { b.inst("NOPEUSDT"); fail() } catch (e: Trading.TradeError) { assertTrue(e.message!!.contains("no spot market")) }
    }

    /** LIVE-R1: every limit is in dollars, so only what the broker itself says is priced in dollars can be opened. */
    @Test fun onlyWhatIsSurelyPricedInDollarsIsOpened() {
        val live = JSONObject("""{"id":"a","name":"A","mode":"live","limits":{"maxOrderUsd":50,"maxDailyLossUsd":40}}"""); val paper = JSONObject("""{"id":"a","name":"A","mode":"paper"}""")
        val state = JSONObject("""{"minuteOfDay":600,"isoDay":1,"now":1,"equity":1000,"dayStartEquity":1000,"standing":{"accountId":"a","enabled":true,"symbols":["ETH","BTC"],"maxOrderUsd":50,"maxContracts":1,"maxDailyLossUsd":40,"expiresAt":9}}""")
        val market = JSONObject("""{"bid":10,"ask":10,"last":10}"""); val all = JSONObject("""{"accountId":"a","confirmed":true,"maxOrders":5,"used":0,"maxOrderUsd":50}""")
        fun eth(symbol: String, base: String, quote: String?) = """"symbol":"$symbol","baseCoin":"$base"""" + (if (quote == null) "" else ""","quoteCoin":"$quote"""")
        fun check(symbol: String, a: JSONObject, plan: JSONObject?) = TradeRules.check(JSONObject().put("symbol", symbol).put("side", "buy").put("qty", 1), Trading.Bybit("k1", "s1", base).inst(symbol), market, a, state, plan)
        pairs = mapOf("ETHBTC" to eth("ETHBTC", "ETH", "BTC"), "ETHEUR" to eth("ETHEUR", "ETH", "EUR"), "ETHUSDT" to eth("ETHUSDT", "ETH", null), "ETHUSDC" to eth("ETHUSDC", "ETH", "BTC"), "ETHUSD" to eth("ETHBTC", "ETH", "USD"), "ETHDAI" to eth("ETHDAI", "WETH", "DAI"))
        for (s in pairs.keys) for ((a, p) in listOf(live to null, live to all, paper to null)) assertEquals("$s $a", listOf("currency"), check(s, a, p).reasons.map { it.code })
        pairs = listOf("USDT", "USDC", "USD").associate { "ETH$it" to eth("ETH$it", "ETH", it) }
        for (s in pairs.keys) for ((a, p) in listOf(live to null, live to all, paper to null)) check(s, a, p).let { assertTrue("$s $a", it.ok && !it.needsApproval) }
        // closing stays possible, and always asks
        pairs = mapOf("BTCUSDT" to """"symbol":"BTCUSDT"""")
        val b = Trading.Bybit("k1", "s1", base); val close = b.closeOrder("BTC")
        for (a in listOf(live, paper)) TradeRules.check(close, b.inst("BTCUSDT"), market, a, state, all).let { assertTrue("$a", it.ok && it.needsApproval && it.estUsd.isNaN() && "$" !in it.summary) }
        // contracts: dollars on the US exchanges only
        for ((id, name, dollars) in listOf(Triple("CON.F.US.ENQ.Z26", "NQZ6", true), Triple("CON.F.US.EP.H27", "ESH27", true), Triple("CON.F.EU.FDAX.Z26", "FDAXZ6", false), Triple("CON.F.US.RP.Z26", "RPZ6", false), Triple("CON.F.US.NIY.Z26", "NIYZ26", false), Triple("CON.F.US.XYZ.Z26", "XYZZ6", false), Triple("CON.F.US.ENQ.Z26", "XYZZ6", false), Triple("CON.F.US.CLE.F27", "CLF7", false), Triple("x CON.F.US.ENQ.Z26", "NQZ6", false))) {
            nqName = """"id":"$id","name":"$name""""; nqTick = if (name.startsWith("ES")) """"tickSize":0.25,"tickValue":12.5""" else """"tickSize":0.25,"tickValue":5"""
            val inst = Trading.ProjectX("jane", "pk1", base, 465).inst(name); assertEquals(name, if (dollars) "USD" else "", inst.optString("quote"))
            val v = TradeRules.check(JSONObject().put("symbol", name).put("side", "buy").put("qty", 1).put("stopLoss", 20990), inst, JSONObject("""{"ask":21000}"""), paper, state, null)
            assertEquals(name, if (dollars) emptyList<String>() else listOf("currency"), v.reasons.map { it.code })
        }
    }

    @Test fun projectXBracketsInTicksAndClosingAShort() {
        val p = Trading.ProjectX("jane", "pk1", base, 465)
        val inst = p.inst("NQ")
        assertEquals("NQZ6", inst.optString("symbol")); assertEquals(20.0, inst.optDouble("pointValue"), 1e-9)
        val o = JSONObject().put("symbol", "NQZ6").put("side", "buy").put("type", "market").put("qty", "1").put("refPrice", 21000.0).put("stopLoss", "20990").put("takeProfit", "21020")
        p.place(o, "atlas-t2")
        val first = orders.last()
        assertEquals(2, first.optInt("type")); assertEquals(0, first.optInt("side"))
        assertEquals(40, first.getJSONObject("stopLossBracket").optInt("ticks")); assertEquals(80, first.getJSONObject("takeProfitBracket").optInt("ticks"))
        pxPositions = """[{"contractId":"CON.F.US.ENQ.Z26","size":1,"type":2,"averagePrice":21000}]"""
        assertEquals("buy", p.closeOrder("NQ").optString("side"))   // closing a short buys
        try { Trading.ProjectX("jane", "bad", base, 465).inst("NQ"); fail() } catch (e: Trading.TradeError) { assertTrue(e.message!!.contains("turned down")) }
    }

    // ---- scan 3: with brackets refused, a limit or stop entry isn't placed with its stop resting on its own
    @Test fun projectXRefusesAnUnprotectableEntryAndBybitFlagsLimitOnlyTpSl() {
        val p = Trading.ProjectX("jane", "pk1", base, 465)
        bracketsMode = false; orders.clear()
        val o = JSONObject().put("symbol", "NQZ6").put("side", "buy").put("type", "limit").put("qty", "1").put("price", "20990").put("refPrice", 20990.0).put("stopLoss", "20980").put("takeProfit", JSONObject.NULL)
        try { p.place(o, "atlas-t4"); fail("must refuse") } catch (e: Trading.TradeError) { assertTrue(e.message!!.contains("nothing was sent")); assertTrue(!e.unsure) }
        assertTrue(orders.isEmpty())
        assertEquals(true, Trading.Bybit("k1", "s1", base).inst("BTCUSDT").optBoolean("tpslLimitOnly"))
        // no answer at all is "unsure" (the order may have gone out), never a plain refusal
        try { Trading.Bybit("k1", "s1", "http://127.0.0.1:1").place(JSONObject().put("symbol", "BTCUSDT").put("side", "buy").put("type", "market").put("qty", "0.001").put("stopLoss", JSONObject.NULL).put("takeProfit", JSONObject.NULL), "atlas-t5"); fail() }
        catch (e: Trading.TradeError) { assertTrue(e.unsure) }
    }

    // ---- absurd numbers from a broker (R26): reading them never fails the whole account, and the rules see that they can't be right
    @Test fun absurdNumbersReachTheRulesAsTheyCame() {
        val b = Trading.Bybit("k1", "s1", base); val account = JSONObject("""{"id":"a","name":"A","mode":"paper"}"""); val state = JSONObject("""{"minuteOfDay":600,"isoDay":1}""")
        fun close() = b.closeOrder("BTCUSDT").let { TradeRules.check(it, b.inst("BTCUSDT"), b.quote("BTCUSDT"), account, state, null) }
        assertEquals("0.002000", close().order!!.getString("qty"))
        for (v in listOf("1e306", "1e309", "NaN", "0x10", "1,000", "-1")) {
            btc = """"walletBalance":"$v","locked":"0","usdValue":"134""""
            val c = close(); assertEquals(v, listOf("bad_holding"), c.reasons.map { it.code })
        }
        btc = """"walletBalance":"0.002","locked":"0","usdValue":"1e309""""   // its value can't be read: it's still held, and still closes
        equity = "1e309"; ask = "1e309"
        assertTrue(close().ok)
        val acct = b.account(); assertEquals("1e309", acct.get("equity"))
        val buy = TradeRules.check(JSONObject("""{"symbol":"BTCUSDT","side":"buy","notional":50}"""), b.inst("BTCUSDT"), b.quote("BTCUSDT"), account, state, null)
        assertEquals(listOf("no_price"), buy.reasons.map { it.code })
        for ((size, type) in listOf("\"x\"" to "1", "1e306" to "1", "1" to "\"x\"", "null" to "1", "1" to "0")) {
            pxPositions = """[{"contractId":"CON.F.US.ENQ.Z26","size":$size,"type":$type}]"""; val p = Trading.ProjectX("jane", "pk1", base, 465); p.inst("NQ")
            assertEquals("$size $type", "unsure", TradeRules.guardOf(JSONObject("""{"symbol":"NQZ6","side":"sell"}"""), p.account().getJSONArray("positions")))
        }
        // R26-R7: never more than is held, and a holding its broker values at 0 is still found
        for (locked in listOf("-5", "x", "1,000")) { btc = """"walletBalance":"0.002","locked":"$locked","usdValue":"134""""; assertEquals(locked, listOf("bad_holding"), close().reasons.map { it.code }) }
        btc = """"walletBalance":"0.002","locked":"0","usdValue":"0""""; assertEquals("0.002000", close().order!!.getString("qty"))
        btc = """"walletBalance":"0","locked":"0","usdValue":"0""""; assertTrue(b.closeOrder("BTCUSDT").optBoolean("none"))
        for (t in listOf(""""tickSize":0,"tickValue":5""", """"tickSize":0.25,"tickValue":"1e309"""", """"tickSize":0.25,"tickValue":1e-300""")) {
            nqTick = t; val p = Trading.ProjectX("jane", "pk1", base, 465)
            val v = TradeRules.check(JSONObject("""{"symbol":"NQZ6","side":"buy","qty":1,"stopLoss":20990}"""), p.inst("NQ"), JSONObject("""{"ask":21000}"""), account, state, null)
            assertTrue(t, v.reasons.any { it.code == "bad_instrument" })
        }
    }
}
