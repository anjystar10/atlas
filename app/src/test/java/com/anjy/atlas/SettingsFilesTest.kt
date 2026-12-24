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
    private val trading get() = File(dir, "trading.json")
    private val connections get() = File(dir, "connections.json")

    private val broker = object : Trading.Broker {
        override fun inst(symbol: String): JSONObject { asked++; return JSONObject("""{"symbol":"BTCUSDT","futures":false,"qtyStep":"0.000001","tickSize":"0.01","minQty":"0.000001","minNotional":"1"}""") }
        override fun quote(symbol: String) = JSONObject("""{"symbol":"BTCUSDT","bid":50000,"ask":50001,"last":50000}""")
        override fun account() = JSONObject("""{"equity":1000,"positions":[],"orders":[]}""")
        override fun place(o: JSONObject, tag: String): Pair<String, List<String>> { placed++; return "o1" to emptyList() }
        override fun cancel(id: String, symbol: String) {}
        override fun closeOrder(symbol: String): JSONObject? = null
        override fun history(days: Int): List<String> = emptyList()
    }

    private fun set(owner: Class<*>, name: String, value: Any?) {
        try { owner.getDeclaredField(name).apply { isAccessible = true }.set(null, value) } catch (_: NoSuchFieldException) {}
    }
    /** A fresh start of Atlas on the same files: nothing kept in memory. */
    private fun restart() {
        for (f in listOf("data", "problem", "pendingStop")) set(Trading::class.java, f, null)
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
            override fun getFilesDir(): File = dir
            override fun getApplicationContext(): Context = this
            override fun checkSelfPermission(permission: String): Int = -1   // no notifications
        }
        val ks = SealedStoresTest.Keystore2(); var n = 0
        val box = StoreKeys.box(ks, StoreKeys.TRADING) { StoreKeys.newAlias(StoreKeys.TRADING.prefix, 1_765_000_000_000L + ++n, byteArrayOf(0, 0, 0, n.toByte())) }
        set(Trading::class.java, "book", NamedBook(SealedFile(SealedStoresTest.MemDisk(), "trading-keys.enc", box, { main, parked -> StoreMerge.byName(main, parked) { true } }, {})))
        restart()
    }
    @After fun stop() { trading.setReadable(true); connections.setReadable(true); restart(); set(Trading::class.java, "book", null); (Trading::class.java.getDeclaredField("brokers").apply { isAccessible = true }.get(null) as MutableMap<*, *>).clear(); dir.deleteRecursively() }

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
        try { Trading.setLimits(ctx, "a", JSONObject().put("maxOrderUsd", 5000)); org.junit.Assert.fail("it must say it wasn't saved") } catch (_: java.io.IOException) {}
        assertArrayEquals(before, trading.readBytes())
        assertEquals("the limit that holds is the one that's saved", 20.0, TradeRules.limitsFor(Trading.accounts(ctx).single()).maxOrderUsd, 0.0)
        assertTrue(File(dir, "trading.json.new").delete())
        // half of a new file left by a crash is not the settings
        File(dir, "trading.json.new").writeText("""{"accounts":["""); restart()
        assertEquals(1, Trading.accounts(ctx).size)
    }

    @Test fun anOrderThatWentOutIsReportedAndCountedEvenWhenTheCountCantBeSaved() {
        trading.writeText("""{"accounts":[$account]}"""); brokers()["a:1"] = object : Trading.Broker by broker {
            override fun place(o: JSONObject, tag: String): Pair<String, List<String>> { File(dir, "trading.json.new").mkdir(); return broker.place(o, tag) }
        }
        val r = runBlocking { Trading.run(ctx, "trade_order", JSONObject("""{"symbol":"BTCUSDT","side":"buy","type":"market","notional":10,"stop_loss":49000}""")) }.out ?: ""
        assertEquals(1, placed); assertTrue(r, r.startsWith("Sent") && r.contains("couldn't be saved"))
        assertEquals("it counts against today's trades", 1, Trading.state(ctx).getJSONObject("days").getJSONObject("a").getInt("ordersToday"))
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
        fresh(); mail.writeText(text.dropLast(30)); assertEquals(null, Email.account(ctx)); assertTrue(Email.notice()!!.contains("damaged")); fresh()
    }

    /** The real [BotExtras] on [ctx]'s files, without its alarms and its sync: the reading and the saving are called here. */
    private fun bots(name: String, vararg args: Any): Any? =
        BotExtras::class.java.declaredMethods.first { it.name == name && it.parameterCount == args.size }.apply { isAccessible = true }.invoke(BotExtras, *args)
    private fun botsAfresh() {
        for (l in listOf(BotExtras.skills, BotExtras.routines, BotExtras.specialists)) l.clear()
        set(BotExtras::class.java, "app", ctx); set(BotExtras::class.java, "closed", false); set(BotExtras::class.java, "aside", null); set(BotExtras::class.java, "seeded", false)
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
        f.delete(); botsAfresh()
        assertEquals("no file yet is not an error", "", BotExtras.policySnapshot().optString("level")); assertEquals(null, BotExtras.notice())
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
