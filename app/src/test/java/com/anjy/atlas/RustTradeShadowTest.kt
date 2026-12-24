package com.anjy.atlas

import android.content.Context
import android.content.ContextWrapper
import kotlinx.coroutines.runBlocking
import org.json.JSONArray
import org.json.JSONObject
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import java.io.File
import java.net.InetAddress
import java.net.ServerSocket
import java.nio.file.Files

/**
 * The phone's recorder and the Rust core, together: the real [Trading.run] with the real broker classes trades against a
 * local stand-in for Bybit and ProjectX, the real [RustTrade] records it, and the bytes it makes go to the real core
 * (`trade_shadow`, the library built from this commit). Each run must be compared, not refused, with no difference; the
 * same records with a decision altered must be reported; and no secret may be in any of them.
 *
 * Nothing is committed as a fixture: the records are made and judged in the same run, so they can't go stale.
 * Only the phone's storage is replaced: the Keystore's keys and the brokers' addresses are put in by reflection.
 */
class RustTradeShadowTest {
    private val byKey = "FAKEbybitKEY00000001"; private val bySecret = "FAKEbybitSECRET000000000000000000001"
    private val pxKey = "FAKEpx/KEY+000000000000000001="; private val token = "FAKEpxSESSIONtoken00000000001"
    private val fakes = listOf(byKey, bySecret, pxKey, token)
    private lateinit var dir: File
    private lateinit var ctx: Context
    private lateinit var srv: ServerSocket
    private val records = mutableListOf<String>()
    private val seen = mutableListOf<String>()
    /** Replies that replace the stand-in's usual one, by op, used once each: status to body. */
    private val next = mutableMapOf<String, ArrayDeque<Pair<Int, String>>>()
    private val nq = "CON.F.US.ENQ.Z26"
    private val disk = SealedStoresTest.MemDisk()
    private lateinit var lock: SealedStoresTest.Flaky
    /** The keys file as a fresh process opens it: nothing read yet. */
    private fun freshBook() = NamedBook(SealedFile(disk, "trading-keys.enc", lock, { main, parked -> StoreMerge.byName(main, parked) { true } }, {}))

    private fun field(name: String) = Trading::class.java.getDeclaredField(name).apply { isAccessible = true }

    @Before fun start() {
        assertTrue("the Rust core must load for this test: ${RustCore.failure}", RustCore.enabled)
        dir = Files.createTempDirectory("atlas-shadow").toFile()
        ctx = object : ContextWrapper(null) {
            override fun getFilesDir(): File = dir
            override fun getApplicationContext(): Context = this
            override fun checkSelfPermission(permission: String): Int = -1   // no notifications
        }
        srv = ServerSocket(0, 50, InetAddress.getByName("127.0.0.1"))
        Thread { serve() }.apply { isDaemon = true }.start()
        val base = "http://127.0.0.1:${srv.localPort}"
        fun acc(id: String, name: String, broker: String, mode: String) = JSONObject().put("id", id).put("name", name).put("broker", broker).put("mode", mode).put("updatedAt", 1)
            .also { if (broker == "projectx") it.put("remoteId", 465).put("base", "https://api.topstepx.com") }
            .also { if (mode == "live") it.put("limits", JSONObject().put("allowDerivatives", true).put("maxDailyLossUsd", 500).put("maxOrdersPerDay", 10).put("maxOpenPositions", 5)) }
        field("data").set(null, JSONObject().put("accounts", JSONArray(listOf(acc("b", "Demo Coins", "bybit", "paper"), acc("bl", "Real Coins", "bybit", "live"),
            acc("p", "Practice Firm", "projectx", "paper"), acc("pl", "Funded Firm", "projectx", "live"), acc("gone", "No Keys", "bybit", "paper")))))
        // the real keys file and its real cipher, over a stand-in Keystore and disk: "gone" has none in it
        val ks = SealedStoresTest.Keystore2(); var n = 0
        lock = SealedStoresTest.Flaky(StoreKeys.box(ks, StoreKeys.TRADING) { StoreKeys.newAlias(StoreKeys.TRADING.prefix, 1_765_000_000_000L + ++n, byteArrayOf(0, 0, 0, n.toByte())) })
        freshBook().also { k ->
            for (id in listOf("b", "bl")) k.put(id, JSONObject().put("key", byKey).put("secret", bySecret))
            for (id in listOf("p", "pl")) k.put(id, JSONObject().put("userName", "jane").put("apiKey", pxKey))
        }
        field("book").set(null, freshBook())
        @Suppress("UNCHECKED_CAST") val brokers = field("brokers").get(null) as MutableMap<String, Trading.Broker>
        brokers.clear()
        for (id in listOf("b", "bl")) brokers["$id:1"] = Trading.Bybit(byKey, bySecret, base)
        for (id in listOf("p", "pl")) brokers["$id:1"] = Trading.ProjectX("jane", pxKey, base, 465)
        RustTrade.recorderFailures.set(0)
        RustTrade.tap = { r -> synchronized(records) { records.add(r) } }
    }
    @After fun stop() {
        RustTrade.tap = null; srv.close()
        field("data").set(null, null); field("book").set(null, null); (field("brokers").get(null) as MutableMap<*, *>).clear()
        dir.deleteRecursively()
    }

    // ---------------------------------------------------------------- the stand-in exchange

    private fun serve() {
        while (!srv.isClosed) {
            val sock = try { srv.accept() } catch (_: Exception) { return }
            try { sock.use { so ->
                val inp = so.getInputStream().buffered()
                fun line(): String { val b = StringBuilder(); while (true) { val c = inp.read(); if (c < 0 || c == '\n'.code) break; if (c != '\r'.code) b.append(c.toChar()) }; return b.toString() }
                val path = line().split(" ").getOrElse(1) { "" }.substringBefore("?"); var n = 0
                while (true) { val l = line(); if (l.isEmpty()) break; if (l.startsWith("content-length:", true)) n = l.substringAfter(":").trim().toInt() }
                val raw = ByteArray(n); var got = 0; while (got < n) { val r = inp.read(raw, got, n - got); if (r < 0) break; got += r }
                val op = RustTrade.opOf(path)
                val (code, body) = synchronized(next) { seen.add(op); next[op]?.removeFirstOrNull() } ?: (200 to usual(op))
                val b = body.toByteArray()
                so.getOutputStream().apply { write("HTTP/1.1 $code X\r\nContent-Type: application/json\r\nContent-Length: ${b.size}\r\nConnection: close\r\n\r\n".toByteArray()); write(b); flush() }
            } } catch (_: java.io.IOException) {}
        }
    }
    private fun by(r: String) = """{"retCode":0,"retMsg":"OK","result":$r}"""
    private fun px(fields: String) = """{$fields"success":true,"errorCode":0,"errorMessage":null}"""
    private fun usual(op: String): String = when (op) {
        "bybit.instruments" -> by("""{"list":[{"symbol":"BTCUSDT","lotSizeFilter":{"basePrecision":"0.000001","minOrderQty":"0.000048","minOrderAmt":"1"},"priceFilter":{"tickSize":"0.01"}}]}""")
        "bybit.tickers" -> by("""{"list":[{"symbol":"BTCUSDT","bid1Price":"66999.9","ask1Price":"67000.1","lastPrice":"67000"}]}""")
        "bybit.wallet" -> by("""{"list":[{"totalEquity":"634.21","coin":[{"coin":"BTC","walletBalance":"0.002","locked":"0.0005","usdValue":"134.2"},{"coin":"USDT","walletBalance":"500","locked":"0","usdValue":"500.01"}]}]}""")
        // the first is partly filled: half of it is done, the rest still rests
        "bybit.orders" -> by("""{"list":[{"orderId":"o1","symbol":"BTCUSDT","side":"Buy","orderType":"Limit","price":"60000","qty":"0.002","leavesQty":"0.001","cumExecQty":"0.001","orderStatus":"PartiallyFilled"},{"orderId":"o2","symbol":"BTCUSDT","side":"Sell","orderType":"Limit","price":"70000.5","qty":"0.0005","orderStatus":"New"}]}""")
        "bybit.create", "bybit.cancel" -> by("""{"orderId":"by-1"}""")
        "bybit.time" -> """{"retCode":0,"time":${System.currentTimeMillis()}}"""
        "px.login" -> """{"token":"$token","success":true,"errorCode":0,"errorMessage":null}"""
        "px.contract" -> px(""""contracts":[{"id":"$nq","name":"NQZ6","tickSize":0.25,"tickValue":5,"activeContract":true}],""")
        "px.bars" -> px(""""bars":[{"t":"2026-12-21T09:58:00+00:00","c":20999.75},{"t":"2026-12-21T09:59:00+00:00","c":21000.5}],""")
        "px.accounts" -> px(""""accounts":[{"id":465,"name":"PRAC","balance":50000.5}],""")
        "px.positions" -> px(""""positions":[{"contractId":"$nq","type":1,"size":2,"averagePrice":20990.25}],""")
        // the position's stop, and an entry with one of its three contracts filled
        "px.orders" -> px(""""orders":[{"id":31,"contractId":"$nq","type":4,"side":1,"size":2,"limitPrice":null,"stopPrice":20950,"fillVolume":0},{"id":32,"contractId":"$nq","type":1,"side":0,"size":3,"limitPrice":20900.5,"stopPrice":null,"fillVolume":1}],""")
        "px.place" -> px(""""orderId":9001,""")
        else -> px("")
    }
    private fun once(op: String, vararg replies: Pair<Int, String>) = synchronized(next) { next[op] = ArrayDeque(replies.toList()) }

    // ---------------------------------------------------------------- running and judging

    private fun run(tool: String, args: String, prepare: Boolean = false, ticket: String? = null): Trading.Res {
        val before = synchronized(records) { records.size }
        val res = runBlocking { Trading.run(ctx, tool, JSONObject(args), prepare, ticket) }
        val until = System.currentTimeMillis() + 15_000
        while (synchronized(records) { records.size } == before && System.currentTimeMillis() < until) Thread.sleep(5)
        assertEquals("$tool made one record", before + 1, synchronized(records) { records.size })
        return res
    }
    private fun judge(record: String) = JSONObject(com.anjy.atlas.rust.tradeShadow(record))
    private fun said(r: Trading.Res, words: String) = assertTrue("wanted \"$words\" in: ${r.out ?: r.need}", (r.out ?: r.need ?: "").contains(words))

    /** Every kind of run, on both exchanges. What each must have done is checked, so none passes by failing early. */
    private fun trade() {
        // opens with a stop (Bybit takes one only on a limit order; ProjectX as brackets, then as its own order)
        said(run("trade_order", """{"account":"b","symbol":"btcusdt","side":"buy","qty":"0.001","limit":66000,"stop_loss":65000,"take_profit":70000}"""), "Sent.")
        said(run("trade_order", """{"account":"b","symbol":"BTCUSDT","side":"buy","notional":50}"""), "Sent.")
        said(run("trade_order", """{"account":"p","symbol":"NQ","side":"buy","qty":1,"stop_loss":20990,"take_profit":21020}"""), "Sent.")
        once("px.place", 200 to """{"orderId":null,"success":false,"errorCode":2,"errorMessage":"Brackets need Auto OCO"}""")
        said(run("trade_order", """{"account":"p","symbol":"NQ","side":"buy","qty":1,"stop_loss":20990}"""), "stop placed as its own order")
        // the entry fills, its stop is refused: closed at once, and it counts as a trade on both sides
        once("px.place", 200 to """{"orderId":null,"success":false,"errorCode":2,"errorMessage":"Brackets need Auto OCO"}""", 200 to px(""""orderId":9002,"""), 200 to """{"success":false,"errorCode":9,"errorMessage":"No stops now"}""")
        said(run("trade_order", """{"account":"p","symbol":"NQ","side":"buy","qty":1,"stop_loss":20990}"""), "closed the position straight away")
        assertTrue("it counted", JSONObject(synchronized(records) { records.last() }).getJSONObject("kotlin").getJSONObject("notes").getJSONObject("counted").getBoolean("orders"))
        // LIVE: asks first, and goes only with the approval; a bot's "prepare" too
        for (o in listOf("""{"account":"bl","symbol":"BTCUSDT","side":"buy","qty":"0.0005"}""", """{"account":"pl","symbol":"NQ","side":"sell","qty":1,"stop_loss":21010}""")) {
            assertTrue(run("trade_order", o, prepare = true).ticket != null)
            val ask = run("trade_order", o); said(ask, "LIVE")
            said(run("trade_order", "{}", ticket = ask.ticket), "This was a LIVE order with real money.")
            said(run("trade_order", "{}", ticket = ask.ticket), "already used")
        }
        // refusals: by the limits, by the exchange
        said(run("trade_order", """{"account":"b","symbol":"BTCUSDT","side":"buy","qty":1}"""), "at most")
        said(run("trade_order", """{"account":"p","symbol":"NQ","side":"buy","qty":9}"""), "at most")
        said(run("trade_order", """{"account":"nobody","symbol":"NQ","side":"buy","qty":1}"""), "no trading account called")
        said(run("trade_order", """{"account":"gone","symbol":"BTCUSDT","side":"buy","qty":1}"""), "keys for No Keys are missing")
        once("bybit.create", 200 to """{"retCode":170131,"retMsg":"Insufficient balance.","result":{}}""")
        said(run("trade_order", """{"account":"b","symbol":"BTCUSDT","side":"buy","qty":"0.001"}"""), "Insufficient balance")
        // unreadable replies: to a read (nothing is sent), and to the order itself (it may have gone out)
        once("bybit.wallet", 502 to "<html>Bad Gateway</html>")
        said(run("trade_order", """{"account":"b","symbol":"BTCUSDT","side":"buy","qty":"0.001"}"""), "a problem of its own (HTTP 502)")
        once("px.positions", 200 to "")
        said(run("trade_order", """{"account":"p","symbol":"NQ","side":"buy","qty":1}"""), "something unreadable (HTTP 200)")
        once("bybit.create", 504 to "<html>timeout</html>")
        said(run("trade_order", """{"account":"b","symbol":"BTCUSDT","side":"buy","qty":"0.001"}"""), "Not sure it went through")
        once("px.place", 200 to """{"orderId":90""")
        said(run("trade_order", """{"account":"p","symbol":"NQ","side":"buy","qty":1}"""), "Not sure it went through")
        // the clock and the session: Bybit's 10002, ProjectX's 401
        once("bybit.create", 200 to """{"retCode":10002,"retMsg":"timestamp","result":{}}""")
        said(run("trade_order", """{"account":"b","symbol":"BTCUSDT","side":"buy","qty":"0.001"}"""), "Sent.")
        once("px.place", 401 to "{}")
        said(run("trade_order", """{"account":"p","symbol":"NQ","side":"buy","qty":1}"""), "Sent.")
        // an exchange that echoes the keys back in its error
        once("bybit.create", 200 to """{"retCode":10003,"retMsg":"bad key $byKey / $bySecret","result":{}}""")
        said(run("trade_order", """{"account":"b","symbol":"BTCUSDT","side":"buy","qty":"0.001"}"""), "bad key")
        once("px.place", 200 to JSONObject().put("success", false).put("errorCode", 9).put("errorMessage", "bad key $pxKey or $token").toString())
        said(run("trade_order", """{"account":"p","symbol":"NQ","side":"buy","qty":1}"""), "bad key")
        // closes
        said(run("trade_close", """{"account":"b","symbol":"BTCUSDT"}"""), "Sent.")
        said(run("trade_close", """{"account":"b","symbol":"ETHUSDT"}"""), "no open position")
        said(run("trade_close", """{"account":"p","symbol":"NQ"}"""), "Sent.")
        val close = run("trade_close", """{"account":"pl","symbol":"NQ"}"""); said(close, "LIVE")
        said(run("trade_close", "{}", ticket = close.ticket), "Sent.")
        // cancels, with a partly filled order among them; LIVE keeps the stop that guards the position
        said(run("trade_cancel", """{"account":"b","order_id":"o1"}"""), "cancelled #o1")
        once("bybit.cancel", 200 to """{"retCode":170213,"retMsg":"Order does not exist.","result":{}}""")
        said(run("trade_cancel", """{"account":"b","all":true}"""), "not cancelled: Bybit said")
        said(run("trade_cancel", """{"account":"pl","all":true}"""), "it guards your open")
        said(run("trade_cancel", """{"account":"p","order_id":"77"}"""), "no open order #77")
        // plans
        said(run("trade_plan", """{"account":"p","summary":"Scalp the open","symbols":["nq"],"max_orders":3,"hours":2}"""), "PAPER plan saved")
        val plan = run("trade_plan", """{"account":"pl","summary":"Scalp the open","symbols":["nq"],"sides":["buy"],"max_orders":3,"max_contracts":1}""")
        said(run("trade_plan", "{}", ticket = plan.ticket), "Plan confirmed")
        said(run("trade_order", """{"account":"pl","symbol":"NQ","side":"buy","qty":1,"stop_loss":20990}"""), "Sent.")   // inside the plan: no tap
        // the stop switch, over every account (one unreadable, one without keys), and an order after it
        once("bybit.wallet", 200 to "garbage")
        said(run("trade_stop_all", """{"reason":"test"}"""), "Trading is STOPPED")
        said(run("trade_order", """{"account":"b","symbol":"BTCUSDT","side":"buy","qty":"0.001"}"""), "Trading is stopped")
    }

    @Test fun whatThePhoneRecordsTheCoreReadsAndDecidesTheSame() {
        trade()
        val made = synchronized(records) { records.toList() }
        assertEquals("the recorder failed", 0, RustTrade.recorderFailures.get())
        val bad = made.mapNotNull { r -> val j = judge(r); if (j.optBoolean("matched") && !j.has("rejected")) null else "${JSONObject(r).optString("args")}: $j" }
        assertEquals("${bad.size} of ${made.size} records refused or different:\n${bad.joinToString("\n")}", 0, bad.size)
        // both exchanges, every order action, and every tool were in there
        for (op in listOf("bybit.create", "bybit.cancel", "bybit.time", "px.login", "px.place", "px.cancel", "px.closeContract")) assertTrue("$op never happened", op in seen)
        assertEquals(setOf("trade_order", "trade_close", "trade_cancel", "trade_plan", "trade_stop_all"), made.map { JSONObject(it).optString("tool") }.toSet())

        // no secret, in any record or in what the shadow keeps on the phone
        assertTrue("the echoed keys were in the replies", made.any { it.contains("bad key ${KeyEcho.MASK}") })
        val kept = File(dir, "bot/Trading").listFiles { f -> f.name.startsWith("trading-shadow") }!!.map { it.readText() }
        for (text in made + kept) for (f in fakes + fakes.map { it.replace("/", "\\/") } + fakes.map { it.replace("/", "\\\\/") } + "X-BAPI" + "Bearer")
            assertFalse("${f.take(8)}… is in: ${text.take(200)}", text.contains(f))
        println("shadow records: ${made.size}, ${made.minOf { it.length }}-${made.maxOf { it.length }} characters")
    }

    @Test fun aDecisionThatWasAlteredIsReported() {
        trade()
        var bodies = 0; var dropped = 0; var expired = 0; var words = 0; var verdicts = 0
        val orders = setOf("bybit.create", "bybit.cancel", "px.place", "px.cancel", "px.closeContract")
        fun reported(what: String, field: String, altered: JSONObject) {
            val j = judge(altered.toString())
            assertTrue("$what went unreported: $j", j.optBoolean("compared") && !j.optBoolean("matched") && !j.has("rejected"))
            val f = j.getJSONArray("mismatches").let { m -> (0 until m.length()).map { m.getJSONObject(it).optString("field") } }
            assertTrue("$what reported under $f", f.any { it.startsWith(field) })
        }
        for (r in synchronized(records) { records.toList() }) {
            fun fresh() = JSONObject(r)
            val legs = fresh().getJSONArray("legs")
            for (l in 0 until legs.length()) for (x in 0 until legs.getJSONObject(l).getJSONArray("exchanges").length()) {
                fun ex(o: JSONObject) = o.getJSONArray("legs").getJSONObject(l).getJSONArray("exchanges")
                val e = ex(fresh()).getJSONObject(x); if (e.optString("op") !in orders) continue
                // Kotlin sent another size (or, where there is none, another order or contract)
                val o = fresh(); val b = JSONObject(e.optString("body"))
                val k = listOf("qty", "size", "orderId", "contractId").first { b.has(it) }
                b.put(k, if (b.opt(k) is Number) b.getLong(k) + 1 else b.getString(k) + "1")
                ex(o).getJSONObject(x).put("body", b.toString()); reported("an altered ${e.optString("op")} $k", "reads", o); bodies++
                // Kotlin didn't send it at all. (Not the attempt a 401 turned away: without it the record is a sign-in and
                // the same one order, which is a valid run with the same decision.)
                if (e.optInt("code") == 401) { expired++; continue }
                val d = fresh(); ex(d).remove(x); reported("a missing ${e.optString("op")}", "reads", d); dropped++
            }
            val notes = fresh().getJSONObject("kotlin").getJSONObject("notes")
            if (notes.has("verdict")) { val o = fresh(); val v = o.getJSONObject("kotlin").getJSONObject("notes").getJSONObject("verdict")
                v.put("ok", !v.getBoolean("ok")); reported("a flipped verdict", "verdict", o); verdicts++ }
            // the confirmation of a plan quotes a Java date, the one answer whose words aren't compared
            val res = fresh().getJSONObject("kotlin").getJSONObject("res")
            if (!res.optString("out").startsWith("Plan confirmed")) { val key = if (res.isNull("out")) "need" else "out"
                val o = fresh(); o.getJSONObject("kotlin").getJSONObject("res").put(key, res.getString(key) + "!"); reported("altered words", "res.", o); words++ }
        }
        assertTrue("$bodies $dropped $expired $verdicts $words", bodies >= 15 && expired == 1 && dropped == bodies - expired && verdicts >= 15 && words >= 30)
    }

    @Test fun keysThatCantBeUnlockedAreARefusalOfTheirOwn() {
        // a new process whose Keystore won't open the file: no broker made yet, nothing read
        (field("brokers").get(null) as MutableMap<*, *>).clear()
        lock.openFails = true; field("book").set(null, freshBook())
        val words = "couldn't unlock the keys for"
        for ((tool, args) in listOf("trade_order" to """{"account":"b","symbol":"BTCUSDT","side":"buy","qty":"0.001"}""", "trade_order" to """{"account":"pl","symbol":"NQ","side":"buy","qty":1,"stop_loss":20990}""",
            "trade_close" to """{"account":"p","symbol":"NQ"}""", "trade_cancel" to """{"account":"bl","all":true}""", "trade_stop_all" to "{}")) said(run(tool, args), words)
        assertTrue("nothing may reach an exchange: $seen", synchronized(next) { seen.isEmpty() })
        val made = synchronized(records) { records.toList() }
        for (r in made) {
            val j = judge(r)
            assertTrue("$j", j.optBoolean("compared") && j.optBoolean("matched") && !j.has("rejected") && j.optString("refusal") == "keys_locked")
            for (f in fakes) assertFalse(r.contains(f))
            // told as missing instead, it is a difference
            val o = JSONObject(r); o.getJSONArray("legs").getJSONObject(0).put("locked", false)
            assertFalse("missing told apart from locked", judge(o.toString()).optBoolean("matched"))
        }
        // counted on its own: neither agreement nor a difference
        val f = File(dir, "bot/Trading/trading-shadow.json"); val until = System.currentTimeMillis() + 15_000
        fun counts() = try { JSONObject(f.readText()) } catch (_: Exception) { JSONObject() }
        while (counts().optInt("keysLocked") < made.size && System.currentTimeMillis() < until) Thread.sleep(10)
        assertEquals(made.size, counts().optInt("keysLocked")); assertEquals(0, counts().optInt("mismatched")); assertEquals(0, counts().optInt("matched"))
        // and once the file opens, the same keys are there again
        lock.openFails = false
        assertEquals(byKey, freshBook().get("b")?.optString("key"))
    }
}
