package com.anjy.atlas

import android.content.Context
import android.util.Log
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.coroutines.withTimeoutOrNull
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder
import java.time.Instant
import java.time.LocalDateTime
import java.util.concurrent.ConcurrentHashMap

/**
 * Atlas trading on the phone: the same tools, limits and stop switch as the PC (desktop/tradecore.js), with the risk
 * engine in [TradeRules]. Brokers: Bybit spot (PAPER = Bybit Demo Trading) and prop firms on the ProjectX Gateway.
 *
 * The one rule: an order only leaves Atlas from [send], reached only after [TradeRules.check] passed with fresh numbers.
 * A LIVE order also needs the user's tap (a single-use ticket for that exact order, 3 minutes), unless a plan they
 * confirmed covers it. The model never approves anything and can't lift the stop switch. Keys: Android Keystore,
 * never synced, never shown. Every action goes into the Library (Trading/trading-log.csv).
 *
 * The keys file (trading-keys.enc, account id → keys) is a [NamedBook] (SealedFile.kt), in the format it always had.
 * Since 0.12.2 its Keystore key is never made over the old one, and a keys file that can't be opened is never written
 * over: it's kept aside and merged back when it opens (a removed account's keys stay removed). Keys that can't be
 * unlocked mean no order: money fails closed.
 *
 * trading.json (accounts, the user's limits, today's counts, the stop switch) is a [SettingsFile]: what couldn't be read
 * is never written over, and while it can't be, everything here is closed: no accounts, trading stopped, nothing sent. A
 * stop that comes then can't go into the file, so it's kept in memory and in trading-stop.json, and goes into the
 * settings as soon as they can be read. Same as desktop/trading.js.
 */
object Trading {
    private const val TAG = "AtlasTrading"
    private const val FILE = "trading.json"
    private const val SECRETS = "trading-keys.enc"
    private const val TICKET_MS = 3 * 60_000L
    val names = setOf("trade_accounts", "trade_account", "trade_quote", "trade_history", "trade_order", "trade_close", "trade_cancel", "trade_plan", "trade_stop_all")
    private val asking = setOf("trade_order", "trade_close", "trade_plan")

    /** [traded]: it went through all the same (it filled, and was closed again), so it counts. [unsure]: no (readable) answer came back, so a request that was sent may still have been carried out. */
    open class TradeError(msg: String, val unsure: Boolean = false, val traded: Boolean = false) : Exception(msg)
    /** A tool's answer: [out], or [need] (the summary the user must approve) with its [ticket]. */
    class Res(val out: String? = null, val need: String? = null, val ticket: String? = null, val title: String = "Allow This?", val button: String = "Allow",
              /** What a stop couldn't do: shown wherever he pressed it. */
              val warn: String? = null)

    /** Set by the screen while Atlas is open: shows the summary and returns true only on the user's tap. */
    @Volatile var asker: (suspend (title: String, detail: String, button: String) -> Boolean)? = null

    // ================================================================ storage

    private val lock = Any()
    @Volatile private var data: JSONObject? = null
    /** Why trading.json can't be used, as of the last read (null: it can). */
    @Volatile private var problem: SettingsFile.Problem? = null
    /** A stop that isn't in trading.json yet. */
    private var pendingStop: JSONObject? = null
    @Volatile private var book: NamedBook? = null

    private const val UNREAD = "Atlas couldn't read your trading settings (accounts and limits) just now, so no order goes out and nothing was changed. The file is kept as it is and tried again each time."
    private const val DAMAGED = "Your trading settings file (accounts and limits) is damaged, so no order goes out. Atlas keeps the damaged file. To go on, connect your account again in Me → Trading and set its limits."
    private fun why(p: SettingsFile.Problem) = if (p == SettingsFile.Problem.UNREAD) UNREAD else DAMAGED
    private fun settings(ctx: Context) = SettingsFile(FilesDisk(ctx.filesDir), FILE, SettingsShape::trading)
    private fun stopNote(ctx: Context) = SettingsFile(FilesDisk(ctx.filesDir), "trading-stop.json", {})

    /** [d] with [stop] in it: stopped, with no plans and no pre-approved limits. */
    private fun stopped(d: JSONObject, stop: JSONObject): JSONObject = JSONObject(d.toString()).apply {
        put("killed", true).put("killedAt", stop.optLong("killedAt").takeIf { it > 0 } ?: System.currentTimeMillis()).put("killReason", stop.optString("killReason"))
        put("plans", JSONObject()).put("standing", JSONObject())
        stop.opt("cancel")?.let { put("cancelOrders", it); remove("cancelTried") }   // when it was pressed: orders placed later stay
        stop.optString("stopId").takeIf { it.isNotEmpty() }?.let { put("stopId", it).put("stops", TradeRules.addStop(d.optJSONArray("stops"), it)) }
    }
    /** The stop that couldn't go into trading.json, or null. One that can't be read counts as a stop. */
    private fun waitingStop(ctx: Context): JSONObject? = pendingStop ?: stopNote(ctx).read().let { if (it.problem != null) JSONObject().put("killReason", "a stop that couldn't be read") else it.value }
    private fun forgetStop(ctx: Context) { pendingStop = null; try { FilesDisk(ctx.filesDir).delete("trading-stop.json") } catch (_: Exception) {} }

    /** The settings; while they can't be read ([problem]), no accounts and trading stopped (never kept, never saved). */
    fun state(ctx: Context): JSONObject = synchronized(lock) {
        data?.let { return it }
        val r = settings(ctx).read()
        if (r.problem != problem) { problem = r.problem; if (r.problem != null) Log.i(TAG, "$FILE: ${r.problem} (${r.why}); left as it is") }
        val stop = waitingStop(ctx)
        if (r.problem != null) {
            val closed = JSONObject().put("accounts", JSONArray()).put("killed", true).put("killReason", "the trading settings could not be read")
            if (stop != null) lookAgain(ctx.applicationContext)   // also one found after a restart (R13-R12)
            return if (stop != null) stopped(closed, stop) else closed
        }
        var d = r.value ?: JSONObject().put("accounts", JSONArray())
        // (one already taken in, whose note couldn't be deleted, doesn't stop trading a second time)
        val id = stop?.optString("stopId") ?: ""; val had = d.optJSONArray("stops")
        if (stop != null && !(id.isNotEmpty() && had != null && (0 until had.length()).any { had.opt(it) == id })) {
            d = stopped(d, stop)
            try { settings(ctx).write(d) } catch (_: Exception) { pendingStop = stop; data = d; if (d.has("cancelOrders")) finishSoon(ctx); return d }
        }
        if (stop != null) forgetStop(ctx)
        data = d; if (d.has("cancelOrders")) finishSoon(ctx)
        d
    }
    /** Saves the settings; an error says so in plain words (its own hold paths). */
    private fun save(ctx: Context, d: JSONObject) {
        try { settings(ctx).write(d) } catch (e: Exception) { throw TradeError("Atlas couldn't save your trading settings just now (${SecretStore.why(e)}), so nothing was changed or sent. Try again in a moment.") }
    }
    /** Changes the settings. Throws, with nothing changed, when they can't be read or saved. */
    private fun edit(ctx: Context, f: (JSONObject) -> Unit) = synchronized(lock) {
        val now = state(ctx)
        // made from what a closed state() answered: it must never replace settings that are there
        problem?.let { throw TradeError(why(it)) }
        val d = JSONObject(now.toString()); f(d); save(ctx, d); data = d
    }
    /** Counts what was already sent: it holds in this run even when it can't be saved. False: it couldn't be. */
    private fun count(ctx: Context, f: (JSONObject) -> Unit): Boolean = synchronized(lock) {
        val d = JSONObject(state(ctx).toString()); if (problem != null) return false
        f(d); data = d
        try { settings(ctx).write(d); true } catch (e: Exception) { Log.w(TAG, "$FILE: today's count couldn't be saved (${SecretStore.why(e)})"); false }
    }
    /** Which plan this is: a count goes to, and comes back from, the very plan he confirmed, never the one he made after it (LIVE-R4). */
    private fun keyOf(d: JSONObject, id: String): String = d.optJSONObject("plans")?.optJSONObject(id)?.let { "${it.opt("id")} ${it.opt("confirmedAt")} ${it.opt("expiresAt")}" } ?: ""
    private fun use(d: JSONObject, id: String, key: String, n: Int) { if (keyOf(d, id) == key) d.optJSONObject("plans")?.optJSONObject(id)?.let { it.put("used", maxOf(0, it.optInt("used") + n)) } }
    /**
     * A close takes its place in the plan before it goes out, so two never share the last one (LIVE-R2): [sure] and the count in one step, in memory,
     * as closing never waits for the disk. What comes back is the plan it was; null: none.
     */
    private fun takePlace(ctx: Context, id: String, byPlan: Boolean, sure: (JSONObject) -> Unit): String? = synchronized(lock) {
        val now = state(ctx); sure(now)
        if (!byPlan || problem != null) return null
        val d = JSONObject(now.toString()); val key = keyOf(d, id); use(d, id, key, 1); data = d
        key
    }
    /** An order on its way, or sent a moment ago; [done]: when, in [turn]s (0: still on its way). Both under [lock]. */
    private class Going(val symbol: String) { val at = System.currentTimeMillis(); var done = 0L }
    private val going = HashMap<String, MutableList<Going>>()
    private var turn = 0L

    /** [saved]: false when it couldn't be saved anywhere, so it only holds until Atlas closes. [waits]: the settings can't be read, so it goes in later. */
    private class Put(val saved: Boolean, val waits: Boolean)
    /**
     * The stop switch: always takes hold. [own]: he pressed it here, so the open orders go too: by the caller, or, if it
     * [Put.waits], once it goes in. That is decided here, in the lock: the settings may be readable again a moment later.
     */
    private fun putStop(ctx: Context, stop: JSONObject, own: Boolean = false): Put = synchronized(lock) {
        state(ctx)
        if (data == null && own) stop.put("cancel", stop.optLong("killedAt"))
        else if (data == null) waitingStop(ctx)?.opt("cancel")?.let { stop.put("cancel", it) }
        data?.let { d -> val n = stopped(d, stop); data = n; try { settings(ctx).write(n); return Put(true, false) } catch (_: Exception) {} }
        pendingStop = stop; lookAgain(ctx.applicationContext)
        Put(try { stopNote(ctx).write(stop); true } catch (_: Exception) { false }, waits = data == null)
    }
    /** Atlas has just started: a stop that was still waiting goes on (it looks again, and cancels), though nobody uses trading. */
    fun wake(ctx: Context) { state(ctx) }
    @Volatile private var lookingFor: Context? = null
    @Volatile private var lookMs = 5_000L
    /** Looks again by itself while a stop waits to go in (its open orders are cancelled then). */
    private fun lookAgain(app: Context) {
        if (lookingFor === app) return
        lookingFor = app
        kotlin.concurrent.thread(isDaemon = true, name = "atlas-stop") {
            while (lookingFor === app) { Thread.sleep(lookMs); if (lookingFor !== app) break; if (data != null) lookingFor = null else try { state(app) } catch (e: Exception) { Log.w(TAG, "looking again (${SecretStore.why(e)})") } }
        }
    }
    /** What came of the open orders after a stop that had to wait, until trading is turned back on. */
    @Volatile var stopResult: String? = null; private set
    private fun finishSoon(ctx: Context) {
        kotlin.concurrent.thread(isDaemon = true, name = "atlas-stop-orders") { try { finishStop(ctx) } catch (e: Exception) { Log.w(TAG, "the open orders after a stop (${SecretStore.why(e)})") } }
    }
    private var finishing = false
    /**
     * A stop that came while the settings couldn't be read has just gone into them: the orders that were open when he pressed
     * it are cancelled now. cancelOrders holds that time and stays until it's done, so closing Atlas halfway loses nothing;
     * cancelTried says it was begun, so a second try leaves alone what it can't tell the age of. (R13-R12)
     */
    private fun finishStop(ctx: Context) {
        val (before, first) = synchronized(lock) {
            if (finishing || problem(ctx) != null) return
            val s = state(ctx); val at = s.opt("cancelOrders") ?: return
            finishing = true
            Pair((at as? Number)?.toLong() ?: s.optLong("killedAt").takeIf { it > 0 } ?: System.currentTimeMillis(), !s.optBoolean("cancelTried") && count(ctx) { it.put("cancelTried", true) })
        }
        val (notes, warn) = try {
            cancelOpen(ctx, before, undated = first).also { synchronized(lock) { if (state(ctx).has("cancelOrders")) count(ctx) { it.remove("cancelOrders"); it.remove("cancelTried") } } }
        } finally { synchronized(lock) { finishing = false } }
        audit(ctx, "*", "", "stop_all", null, "stopped", note = (listOf("the settings could be read again") + warn + notes).joinToString("; "))
        val orders = if (notes.isNotEmpty()) notes.joinToString("; ") + "." else if (warn.isEmpty()) "There were no open orders to cancel." else null
        val stays = killed(ctx); if (!stays && warn.isEmpty()) return   // he has turned it back on meanwhile
        val said = (warn + listOfNotNull(orders, if (stays) "Trading stays stopped until you turn it back on." else null)).joinToString(" ")
        stopResult = said
        TradingNotify.afterStop(ctx, said)
    }
    /**
     * The user connects an account while the settings are damaged: the damaged file is kept aside first, and new settings
     * start with trading STOPPED, because whether the stop switch was on, and his limits, can't be known. In [lock].
     */
    private fun startAgain(ctx: Context, accounts: JSONArray) {
        val file = settings(ctx)
        if (file.read().problem != SettingsFile.Problem.DAMAGED) throw TradeError("Your trading settings can be read again. Try once more.")
        val stop = waitingStop(ctx) ?: JSONObject().put("killReason", "the trading settings were damaged")
        val aside = try { file.keepAside() } catch (e: Exception) { throw TradeError("Atlas couldn't keep a copy of the damaged trading settings (${SecretStore.why(e)}), so nothing was changed.") }
        val d = stopped(JSONObject().put("accounts", accounts), stop).put("aside", aside)
        save(ctx, d); data = d; problem = null; forgetStop(ctx)
        if (d.has("cancelOrders")) finishSoon(ctx)
    }
    /** Why the accounts and limits can't be used just now (a sentence), or null. */
    fun problem(ctx: Context): String? { state(ctx); return problem?.let { why(it) } }

    // Lock order: the keys file's own lock, then [lock] (stillThere's snapshot needs none). Nothing here calls the keys
    // file while holding [lock].
    private fun book(ctx: Context): NamedBook = book ?: synchronized(lock) {
        book ?: NamedBook(SealedFile(FilesDisk(ctx.applicationContext.filesDir), SECRETS, AndroidKeys.box(StoreKeys.TRADING),
            { main, parked -> StoreMerge.byName(main, parked) { stillThere(ctx.applicationContext, it) } }, { Log.i(TAG, it) })).also { book = it }
    }
    /** A parked account's keys come back only if that account still exists (all of them, if trading.json couldn't be read or a damaged one is kept). */
    private fun stillThere(ctx: Context, id: String): Boolean {
        val d = data ?: return true
        if (settings(ctx).hasAside()) return true
        val a = d.optJSONArray("accounts") ?: return true
        return (0 until a.length()).any { a.optJSONObject(it)?.optString("id") == id }
    }
    /** [id]'s keys; null when there are none, or none that could be unlocked just now ([keysLocked]). */
    private fun keysOf(ctx: Context, id: String): JSONObject? = book(ctx).get(id)
    private fun keysLocked(ctx: Context) = book(ctx).problem != null
    private fun missingKeys(ctx: Context, name: String) = if (keysLocked(ctx)) "Atlas couldn't unlock the keys for $name just now (they're kept), so nothing was sent. Try again in a moment."
        else "The keys for $name are missing; connect it again in Me → Trading."

    /** Me → Trading: a line when the settings or saved keys couldn't be opened when last read, else null. Doesn't touch the Keystore. */
    fun notice(): String? = problem?.let { why(it) }
        ?: data?.optString("aside")?.takeIf { it.isNotEmpty() }?.let { "Your earlier trading settings were damaged and are kept aside ($it). Trading is stopped: check each account's limits before you turn it back on." }
        ?: book?.problem?.let { "Atlas couldn't unlock some accounts' keys just now. They're kept and tried again each time; no order goes out without them." }

    fun accounts(ctx: Context): List<JSONObject> = state(ctx).optJSONArray("accounts")?.let { a -> (0 until a.length()).map { a.getJSONObject(it) } } ?: emptyList()
    fun killed(ctx: Context) = state(ctx).optBoolean("killed")

    /** Adds or changes an account (from Me → Trading only). A key is only replaced when a new one is given. */
    fun saveAccount(ctx: Context, acc: JSONObject, secret: JSONObject?): String {
        problem(ctx)?.let { if (problem == SettingsFile.Problem.UNREAD) throw TradeError(it) }   // before the keys are touched
        val was = accounts(ctx).firstOrNull { it.optString("id") == acc.optString("id") }
        val id = was?.optString("id") ?: ("acct-" + java.util.UUID.randomUUID().toString().take(10))
        val broker = if (acc.optString("broker") == "projectx") "projectx" else "bybit"
        val a = JSONObject().put("id", id).put("name", acc.optString("name").trim().take(60).ifEmpty { "Trading account" }).put("broker", broker)
            .put("mode", if (acc.optString("mode") == "live") "live" else "paper").put("updatedAt", System.currentTimeMillis())
        if (broker == "projectx") {
            val base = acc.optString("base").trim().ifEmpty { "https://api.topstepx.com" }
            if (!Regex("^https://[a-z0-9.-]+(:\\d+)?$", RegexOption.IGNORE_CASE).matches(base)) throw TradeError("The prop firm address must look like https://api.topstepx.com")
            a.put("base", base)
            acc.optString("remoteId").takeIf { it.isNotBlank() }?.toLongOrNull()?.let { a.put("remoteId", it) }
        }
        // becoming LIVE starts from the LIVE defaults: limits set for practice (the sheet saves every field it shows, PAPER's
        // practice-sized defaults included) don't carry over to real money
        val becomesLive = a.optString("mode") == "live" && was?.optString("mode") != "live"
        if (!becomesLive) (acc.optJSONObject("limits") ?: was?.optJSONObject("limits"))?.let { a.put("limits", it) }
        if (secret != null) {
            try { book(ctx).put(id, secret) } catch (e: SealedFile.Refused) { throw TradeError("The keys couldn't be saved: ${e.message}") }
        } else if (was == null) throw TradeError("The keys are needed.")
        synchronized(lock) {
            // the list as it is now, not as it was before the keys were saved: another change made meanwhile stays
            val list = accounts(ctx).toMutableList()
            val i = list.indexOfFirst { it.optString("id") == id }
            if (i >= 0) { if (!becomesLive && !acc.has("limits")) list[i].optJSONObject("limits")?.let { a.put("limits", it) }; list[i] = a } else list.add(a)
            if (problem == SettingsFile.Problem.DAMAGED) startAgain(ctx, JSONArray(list)) else edit(ctx) { it.put("accounts", JSONArray(list)) }
        }
        brokers.clear()
        return id
    }
    fun removeAccount(ctx: Context, id: String) {
        problem(ctx)?.let { throw TradeError(it) }
        // the keys go first: if they can't be removed now (the Keystore refused), nothing changes and the user is told
        val b = book(ctx)
        if (b.all().containsKey(id) || b.problem != null) try { b.remove(id) } catch (e: SealedFile.Refused) { throw TradeError("The account wasn't removed: ${e.message}") }
        edit(ctx) { d -> d.put("accounts", JSONArray(accounts(ctx).filter { it.optString("id") != id })) }
        brokers.clear()
    }
    private val NUMBERS = listOf("maxOrderUsd" to "Most dollars per order", "maxContracts" to "Most contracts per order", "maxDailyLossUsd" to "Most loss in a day", "maxOrdersPerDay" to "Most trades a day", "maxOpenPositions" to "Most open positions")
    /** Limits are the user's alone (Me → Trading; never a tool). */
    fun setLimits(ctx: Context, id: String, limits: JSONObject) = edit(ctx) { d ->
        // (one that was emptied would go back to the default without a word: R26-R10)
        NUMBERS.firstOrNull { (k, _) -> limits.has(k) && !TradeRules.usable(TradeRules.numberOf(limits.opt(k))) }?.let { throw TradeError("${it.second} isn't a number, so no limit was changed.") }
        val list = accounts(ctx).map { if (it.optString("id") == id) JSONObject(it.toString()).put("limits", clean(limits)).put("updatedAt", System.currentTimeMillis()) else it }
        d.put("accounts", JSONArray(list))
    }.also { brokers.clear() }
    private fun clean(l: JSONObject): JSONObject = JSONObject().apply {
        fun n(k: String, lo: Double, hi: Double) { if (l.has(k)) l.optDouble(k).takeIf { it.isFinite() }?.let { put(k, it.coerceIn(lo, hi)) } }
        n("maxOrderUsd", 1.0, 1e7); n("maxContracts", 1.0, 100.0); n("maxDailyLossUsd", 1.0, 1e7); n("maxOpenPositions", 1.0, 50.0); n("maxOrdersPerDay", 1.0, 200.0)
        l.optJSONArray("symbols")?.let { a -> put("symbols", JSONArray((0 until a.length()).map { a.optString(it).trim().uppercase() }.filter { it.isNotEmpty() }.take(30))) }
        val h = l.optJSONObject("hours")
        put("hours", if (h != null && Regex("^\\d{1,2}:\\d{2}$").matches(h.optString("start")) && Regex("^\\d{1,2}:\\d{2}$").matches(h.optString("end"))) JSONObject().put("start", h.optString("start")).put("end", h.optString("end")).put("days", JSONArray()) else JSONObject.NULL)
        put("allowDerivatives", l.optBoolean("allowDerivatives"))
    }
    /** The user (never the model) turns trading back on. */
    /**
     * The user's pre-approved LIVE limits for an account: LIVE orders inside them go without a tap. Only Me → Trading
     * calls this, after the user's own tap on a warning sheet; no tool reaches it. null turns them off.
     * Returns the saved limits, or an error message.
     */
    fun setStanding(ctx: Context, accountId: String, lim: JSONObject?): Pair<JSONObject?, String?> {
        if (lim == null) {
            edit(ctx) { d -> (d.optJSONObject("standing") ?: JSONObject().also { d.put("standing", it) }).remove(accountId) }
            audit(ctx, accountId, "live", "limits", result = "cleared", note = "pre-approved LIVE limits turned off by the user"); return null to null
        }
        val a = accounts(ctx).firstOrNull { it.optString("id") == accountId } ?: return null to "No such account."
        val l = TradeRules.limitsFor(a)
        val syms = (lim.optJSONArray("symbols")?.let { x -> (0 until x.length()).map { x.optString(it) } } ?: lim.optString("symbols").split(Regex("[\\s,]+")))
            .map { it.trim().uppercase() }.filter { it.isNotBlank() }.take(10)
        if (syms.isEmpty()) return null to "List the instruments these limits cover."
        val days = lim.optDouble("days", 7.0).let { if (it.isFinite()) it else 7.0 }.coerceIn(1.0, 90.0)
        fun cap(k: String, max: Double) = lim.optDouble(k, 0.0).let { if (it.isFinite()) it else 0.0 }.coerceIn(0.0, max)
        val now = System.currentTimeMillis()
        val v = JSONObject().put("accountId", accountId).put("enabled", true).put("symbols", JSONArray(syms)).put("setAt", now).put("expiresAt", now + (days * 86_400_000).toLong())
            .put("maxOrderUsd", cap("maxOrderUsd", l.maxOrderUsd)).put("maxContracts", cap("maxContracts", l.maxContracts)).put("maxDailyLossUsd", cap("maxDailyLossUsd", l.maxDailyLossUsd))
        edit(ctx) { d -> (d.optJSONObject("standing") ?: JSONObject().also { d.put("standing", it) }).put(accountId, v) }
        audit(ctx, a.optString("name"), "live", "limits", result = "set", note = "pre-approved: ${syms.joinToString("/")}, ≤${TradeRules.money(v.optDouble("maxOrderUsd"))} or ${v.optDouble("maxContracts")} contract(s) per order, ≤${TradeRules.money(v.optDouble("maxDailyLossUsd"))} loss a day, until ${java.util.Date(v.optLong("expiresAt"))}")
        return v to null
    }
    fun standing(ctx: Context, accountId: String): JSONObject? = state(ctx).optJSONObject("standing")?.optJSONObject(accountId)?.takeIf { it.optLong("expiresAt") > System.currentTimeMillis() }

    // ---- the stop switch across devices (sync kind "tradestop"; desktop/renderer/trade.js)
    /** Registers the kind (before anything is pulled). A record from the other device can only stop trading here, never restart it. */
    fun registerSync() {
        try {
            Sync.register("tradestop", Sync.Kind(list = { ctx -> stopRecords(ctx) }, apply = { ctx, id, rec -> stopFromOther(ctx, id, rec) }, absentMeansDeleted = false))
        } catch (_: Exception) {}
    }
    private fun stopRecords(ctx: Context): Map<String, JSONObject> = try {
        val me = Store.read(ctx) { s -> s.deviceId }; val d = state(ctx)
        // closed only because the settings couldn't be read here: not a stop the user made, so it isn't passed on
        if ((problem != null || d.has("aside")) && d.optString("stopId").isEmpty()) return emptyMap()
        TradeRules.stopRecord(d)?.takeIf { me.isNotEmpty() }?.let { mapOf(me to it) } ?: emptyMap()
    } catch (e: Exception) { Log.w(TAG, "stop record", e); emptyMap() }
    /**
     * The other device's stop switch came on: no new orders here either, plans and pre-approved limits off, until the user
     * turns trading back on here. Open orders on this phone's accounts are left as they are.
     */
    private fun stopFromOther(ctx: Context, id: String, rec: JSONObject?) {
        if (rec == null || id == Store.read(ctx) { s -> s.deviceId }) return
        synchronized(lock) {
            val d = state(ctx); val stop = TradeRules.stopFromOther(d, rec) ?: return
            if (d.optBoolean("killed") && problem == null) { edit(ctx) { it.put("stops", TradeRules.addStop(it.optJSONArray("stops"), stop)) }; return }   // already stopped here
            putStop(ctx, JSONObject().put("killedAt", System.currentTimeMillis()).put("killReason", "stopped on your other device").put("stopId", stop))
        }
        audit(ctx, "*", "", "stop_all", null, "stopped", note = "stopped on your other device")
        TradingNotify.stopped(ctx)
    }

    /** Throws while the settings can't be read: it can't be known what would be turned on. */
    fun resume(ctx: Context) { edit(ctx) { it.remove("aside"); it.remove("cancelOrders"); it.remove("cancelTried"); it.put("killed", false).put("resumedAt", System.currentTimeMillis()) }; stopResult = null; audit(ctx, "*", "", "resume", result = "resumed", note = "by the user") }

    // ---- the audit log, in the Library (bot/Trading/trading-log.csv)
    private val COLS = listOf("at", "account", "mode", "action", "symbol", "side", "qty", "type", "price", "stopLoss", "takeProfit", "result", "orderId", "note")
    private fun csv(v: Any?): String = (v ?: "").toString().let { if (Regex("[\",\n]").containsMatchIn(it)) "\"" + it.replace("\"", "\"\"") + "\"" else it }
    private fun audit(ctx: Context, account: String, mode: String, action: String, o: JSONObject? = null, result: String, orderId: String = "", note: String = "") {
        try {
            val dir = File(File(ctx.filesDir, "bot"), "Trading").apply { mkdirs() }
            val f = File(dir, "trading-log.csv")
            if (!f.exists()) f.writeText(COLS.joinToString(",") + "\n")
            val row = mapOf("at" to Instant.now().toString(), "account" to account, "mode" to mode, "action" to action, "symbol" to o?.optString("symbol"), "side" to o?.optString("side"),
                "qty" to o?.let { x -> x.optString("qty").ifEmpty { x.optString("notional") } }, "type" to o?.optString("type"), "price" to o?.opt("price")?.takeIf { it != JSONObject.NULL },
                "stopLoss" to o?.opt("stopLoss")?.takeIf { it != JSONObject.NULL }, "takeProfit" to o?.opt("takeProfit")?.takeIf { it != JSONObject.NULL }, "result" to result, "orderId" to orderId, "note" to note)
            f.appendText(COLS.joinToString(",") { csv(row[it]) } + "\n")
        } catch (e: Exception) { Log.w(TAG, "audit", e) }
    }

    // ================================================================ the brokers

    private class Http(val code: Int, val body: String)
    private fun http(url: String, method: String, headers: Map<String, String>, body: String?): Http {
        val con = URL(url).openConnection() as HttpURLConnection
        try {
            con.requestMethod = method; con.connectTimeout = 15_000; con.readTimeout = 15_000
            headers.forEach { (k, v) -> KeyEcho.header(con, k, v) { TradeError("The API key $it") } }
            if (body != null) { con.doOutput = true; con.outputStream.use { it.write(body.toByteArray(Charsets.UTF_8)) } }
            val code = con.responseCode
            val text = (if (code < 400) con.inputStream else con.errorStream)?.bufferedReader()?.use { it.readText() } ?: ""
            RustTrade.heard(url, method, body, code, text, null)   // shadow: after the reply, never in its way
            return Http(code, text)
        } catch (e: java.io.IOException) { RustTrade.heard(url, method, body, null, null, e.javaClass.simpleName); throw TradeError("Couldn't reach ${URL(url).host} (${e.javaClass.simpleName}).", unsure = true) }
        finally { con.disconnect() }
    }
    private fun json(h: Http, who: String): JSONObject = try { JSONObject(h.body) } catch (_: Exception) { throw TradeError("$who sent back something unreadable (HTTP ${h.code}).", unsure = true) }

    /** A price or an amount of money as it's put in a broker's answer: a number, or, when it's there but can't be right, as it came (the rules refuse it; left out, it would read as "none"). */
    private fun JSONObject.putMoney(k: String, v: Any?): JSONObject = apply { if (TradeRules.given(v)) TradeRules.numberOf(v).let { put(k, if (TradeRules.sane(it)) it else v.toString()) } }

    internal interface Broker {
        fun inst(symbol: String): JSONObject
        fun quote(symbol: String): JSONObject
        /** { equity, cash, positions:[{symbol,size,...}], orders:[{id,symbol,side,type,qty,price}] } */
        fun account(): JSONObject
        fun place(o: JSONObject, tag: String): Pair<String, List<String>>
        fun cancel(id: String, symbol: String)
        /** The order that closes what he holds of [symbol]; or, without "closing", {many: [symbols]} or {none, held: [symbols]}: which one he means isn't clear, or there is none. */
        fun closeOrder(symbol: String): JSONObject
        fun closeContract(contractId: String) { throw TradeError("Not supported.") }
        fun history(days: Int): List<String>
        fun remoteAccounts(): JSONArray = JSONArray()
        /** What this connection has cached (for the shadow's record: the core starts from the same). */
        fun shadowCache(): JSONObject = JSONObject()
        /** This connection's own secrets, for the shadow's recorder to mask should the exchange ever echo one back. */
        fun shadowSecrets(): List<String> = emptyList()
    }

    /** What he is told when a prop firm account doesn't take an attached stop loss, and what he can do. Same as the PC. */
    private const val BRACKETS_OFF = "This prop firm account doesn't take a stop loss or target with an order yet, so nothing was sent. Turn on \"Auto OCO Brackets\" on the prop firm's trading platform (Settings, then Risk Settings), then try again."
    private val STABLE = setOf("USDT", "USDC", "USD", "DAI", "FDUSD")
    /** A list that must be in a broker's answer: one that is missing isn't an empty one, or "you hold nothing" could be said while he holds something (R26-R13). */
    private fun whole(o: JSONObject, k: String, who: String, what: String): JSONArray = o.optJSONArray(k) ?: throw TradeError("$who sent an incomplete answer (no $what), so Atlas can't tell what is open. Try again in a moment.")
    private fun symbols(a: JSONArray) = JSONArray((0 until a.length()).map { a.getJSONObject(it).optString("symbol") })

    /** Bybit V5, spot only (no margin): bybit-exchange.github.io/docs/v5 . PAPER = Demo Trading. */
    internal class Bybit(val key: String, val secret: String, val base: String) : Broker {
        private var offset = 0L
        /** Its clock minus ours, from its last answer: for when an order was placed. */
        private var ahead = 0L
        private val insts = ConcurrentHashMap<String, JSONObject>()
        override fun shadowSecrets() = listOf(key, secret)
        override fun shadowCache(): JSONObject = JSONObject().put("insts", JSONObject(JSONObject(insts.toMap()).toString()))
        private fun call(method: String, path: String, params: Map<String, Any?>, signed: Boolean, retried: Boolean = false): JSONObject {
            val ts = (System.currentTimeMillis() + offset).toString(); val recv = "5000"
            val clean = params.filterValues { it != null && it.toString().isNotEmpty() }
            var url = base + path; var body: String? = null; val toSign: String
            if (method == "GET") {
                val q = clean.entries.joinToString("&") { "${URLEncoder.encode(it.key, "UTF-8")}=${URLEncoder.encode(it.value.toString(), "UTF-8")}" }
                if (q.isNotEmpty()) url += "?$q"; toSign = q
            } else { body = JSONObject(clean).toString(); toSign = body }
            val headers = mutableMapOf("Content-Type" to "application/json")
            if (signed) { headers["X-BAPI-API-KEY"] = key; headers["X-BAPI-TIMESTAMP"] = ts; headers["X-BAPI-RECV-WINDOW"] = recv; headers["X-BAPI-SIGN"] = TradeRules.hmacHex(secret, TradeRules.bybitPayload(ts, key, recv, toSign)) }
            val h = http(url, method, headers, body)
            if (h.code == 401 || h.code == 403) throw TradeError("Bybit turned down the API key (check it, its permissions and its IP restriction).")
            if (OrderAnswer.fault(h.code)) throw TradeError("Bybit had a problem of its own (HTTP ${h.code}).", unsure = true)
            val j = json(h, "Bybit")
            (j.opt("time") as? Number)?.let { ahead = it.toLong() - System.currentTimeMillis() }
            val rc = (j.opt("retCode") as? Number)?.toInt()
            if (rc == 10002 && !retried) {
                try { val t = json(http("$base/v5/market/time", "GET", emptyMap(), null), "Bybit"); offset = t.optLong("time", System.currentTimeMillis()) - System.currentTimeMillis() } catch (_: Exception) {}
                return call(method, path, params, signed, true)
            }
            if (rc != 0) throw TradeError("Bybit said: ${KeyEcho.mask(j.optString("retMsg").ifEmpty { "error" }, listOf(key, secret))} (code $rc).", unsure = !OrderAnswer.bybitRefused(rc))
            return j.optJSONObject("result") ?: JSONObject()
        }
        override fun inst(symbol: String): JSONObject {
            val s = symbol.uppercase(); insts[s]?.let { return it }
            val i = call("GET", "/v5/market/instruments-info", mapOf("category" to "spot", "symbol" to s), false).optJSONArray("list")?.optJSONObject(0)
                ?: throw TradeError("Bybit has no spot market called $s. Use the pair name, like BTCUSDT.")
            val lot = i.optJSONObject("lotSizeFilter") ?: JSONObject(); val pf = i.optJSONObject("priceFilter") ?: JSONObject()
            return JSONObject().put("symbol", s).put("tickSize", pf.optString("tickSize")).put("qtyStep", lot.optString("basePrecision")).put("minQty", lot.optString("minOrderQty"))
                .put("minNotional", lot.optString("minOrderAmt")).put("pointValue", 1).put("futures", false).put("tpslLimitOnly", true).also { insts[s] = it }
        }
        override fun quote(symbol: String): JSONObject {
            val t = call("GET", "/v5/market/tickers", mapOf("category" to "spot", "symbol" to symbol.uppercase()), false).optJSONArray("list")?.optJSONObject(0) ?: throw TradeError("No price for $symbol on Bybit.")
            return JSONObject().put("symbol", t.optString("symbol")).putMoney("bid", t.opt("bid1Price")).putMoney("ask", t.opt("ask1Price")).putMoney("last", t.opt("lastPrice"))
        }
        private fun wallet() = call("GET", "/v5/account/wallet-balance", mapOf("accountType" to "UNIFIED"), true).let { whole(it, "list", "Bybit", "wallet").optJSONObject(0) ?: JSONObject() }
        /** What can be sold of a coin: never more than is held. NaN when what is locked can't be read, or is below 0. */
        private fun freeOf(c: JSONObject): Double { val locked = if (TradeRules.given(c.opt("locked"))) TradeRules.numberOf(c.opt("locked")) else 0.0; return if (locked >= 0) TradeRules.numberOf(c.opt("walletBalance")) - locked else Double.NaN }
        override fun account(): JSONObject {
            val w = wallet()
            val positions = JSONArray(); var cash = 0.0
            whole(w, "coin", "Bybit", "list of coins").let { a -> for (i in 0 until a.length()) { val c = a.getJSONObject(i); val usd = TradeRules.numberOf(c.opt("usdValue"))
                val held = TradeRules.numberOf(c.opt("walletBalance")); val free = freeOf(c)
                if (c.optString("coin") in STABLE) { if (!usd.isNaN()) cash += usd }
                // (one whose value can't be read is still held; a size that can't be read is left out, and closing it says so)
                else if (usd > 1 || (usd.isNaN() && held != 0.0)) positions.put(JSONObject().put("symbol", c.optString("coin") + "USDT").put("size", c.optString("walletBalance")).also { p -> if (!free.isNaN()) p.put("free", free); if (!usd.isNaN()) p.put("usd", usd) }) } }
            val orders = JSONArray()
            call("GET", "/v5/order/realtime", mapOf("category" to "spot"), true).let { whole(it, "list", "Bybit", "list of open orders") }.let { a -> for (i in 0 until a.length()) { val o = a.getJSONObject(i)
                orders.put(JSONObject().put("id", o.optString("orderId")).put("symbol", o.optString("symbol")).put("side", o.optString("side").lowercase()).put("type", o.optString("orderType").lowercase()).put("qty", o.optString("qty")).put("price", o.optString("price"))
                    .also { x -> o.optString("createdTime").toLongOrNull()?.takeIf { it > 0 }?.let { x.put("at", it - ahead) } }) } }   // at: by this phone's clock
            // an equity that couldn't be read is left out (optDouble: NaN, as on the PC): read as 0 it started the day at $0,
            // and the daily loss limit never stopped anything that day (NaN itself can't go in a JSONObject)
            return JSONObject().put("cash", cash).put("positions", positions).put("orders", orders)
                .putMoney("equity", w.opt("totalEquity"))
        }
        override fun place(o: JSONObject, tag: String): Pair<String, List<String>> {
            if (o.optString("type") == "stop") throw TradeError("Stop entry orders aren't supported on Bybit spot here. Use a market or limit order with a stop loss.")
            val p = linkedMapOf<String, Any?>("category" to "spot", "symbol" to o.optString("symbol"), "side" to if (o.optString("side") == "buy") "Buy" else "Sell",
                "orderType" to if (o.optString("type") == "limit") "Limit" else "Market", "qty" to o.optString("qty"), "isLeverage" to 0, "orderLinkId" to tag)
            if (o.optString("type") == "market") p["marketUnit"] = "baseCoin"
            if (o.optString("type") == "limit") { p["price"] = o.optString("price"); p["timeInForce"] = "GTC" }
            if (!o.isNull("stopLoss")) p["stopLoss"] = o.optString("stopLoss")
            if (!o.isNull("takeProfit")) p["takeProfit"] = o.optString("takeProfit")
            return call("POST", "/v5/order/create", p, true).optString("orderId") to emptyList<String>()
        }
        override fun cancel(id: String, symbol: String) { call("POST", "/v5/order/cancel", mapOf("category" to "spot", "symbol" to symbol.uppercase(), "orderId" to id), true) }
        override fun closeOrder(symbol: String): JSONObject {
            val acct = account(); val coins = whole(wallet(), "coin", "Bybit", "list of coins"); val held = JSONArray()
            // (from the wallet itself: a holding its broker values at 0 is left out of the positions, and is still held)
            for (i in 0 until coins.length()) { val c = coins.getJSONObject(i); if (c.optString("coin") in STABLE || TradeRules.numberOf(c.opt("walletBalance")) == 0.0) continue
                held.put(JSONObject().put("symbol", c.optString("coin") + "USDT").put("free", freeOf(c).let { if (it.isNaN()) JSONObject.NULL else it })) }
            val m = TradeRules.heldMatch(symbol, held); if (!m.has("at")) return m.put("held", symbols(acct.getJSONArray("positions")))
            return held.getJSONObject(m.getInt("at")).let { JSONObject().put("symbol", it.optString("symbol")).put("side", "sell").put("qty", it.get("free")).put("type", "market").put("closing", true) }
        }
        override fun history(days: Int): List<String> {
            val l = call("GET", "/v5/execution/list", mapOf("category" to "spot", "limit" to 50, "startTime" to System.currentTimeMillis() - minOf(days, 7) * 86_400_000L), true).optJSONArray("list") ?: return emptyList()
            return (0 until l.length()).map { val x = l.getJSONObject(it); "${java.util.Date(x.optString("execTime").toLongOrNull() ?: 0L)} ${x.optString("side").lowercase()} ${x.optString("execQty")} ${x.optString("symbol")} @ ${x.optString("execPrice")} fee ${x.optString("execFee")}" }
        }
    }

    /** ProjectX Gateway (TopstepX and other prop firms): gateway.docs.projectx.com . Futures. */
    internal class ProjectX(val userName: String, val apiKey: String, val base: String, val accountId: Long?) : Broker {
        private var token: String? = null; private var tokenAt = 0L
        private val contracts = ConcurrentHashMap<String, JSONObject>()
        override fun shadowSecrets() = listOfNotNull(apiKey, token)
        override fun shadowCache(): JSONObject = JSONObject().put("contracts", JSONObject(JSONObject(contracts.toMap()).toString()))
        private val TYPE = mapOf("limit" to 1, "market" to 2, "stop" to 4)
        private fun login() {
            val j = json(http("$base/api/Auth/loginKey", "POST", mapOf("Content-Type" to "application/json", "accept" to "text/plain"), JSONObject().put("userName", userName).put("apiKey", apiKey).toString()), "The prop firm")
            if (!j.optBoolean("success") || j.optString("token").isEmpty()) throw TradeError("The prop firm turned down the sign-in: ${KeyEcho.mask(j.optString("errorMessage"), listOf(apiKey, j.optString("token"))).ifEmpty { "check the username (not the email) and the API key" }}.")
            token = j.optString("token"); tokenAt = System.currentTimeMillis()
        }
        class PxError(msg: String, val pxCode: Int) : Exception(msg)
        private fun call(path: String, body: JSONObject, retried: Boolean = false): JSONObject {
            if (token == null || System.currentTimeMillis() - tokenAt > 23 * 3600_000L) login()
            val h = http(base + path, "POST", mapOf("Content-Type" to "application/json", "accept" to "text/plain", "Authorization" to "Bearer $token"), body.toString())
            if (h.code == 401 && !retried) { token = null; return call(path, body, true) }
            if (h.code == 429) throw TradeError("The prop firm says too many requests; wait a little and try again.")
            if (h.code == 401) throw TradeError("The prop firm turned down the sign-in.")
            if (OrderAnswer.fault(h.code)) throw TradeError("The prop firm had a problem of its own (HTTP ${h.code}).", unsure = true)
            val j = json(h, "The prop firm"); val code = (j.opt("errorCode") as? Number)?.toInt()
            if (!j.optBoolean("success", !OrderAnswer.pxSends(path)) || (code ?: 0) != 0) {
                val said = "The prop firm said: ${KeyEcho.mask(j.optString("errorMessage").ifEmpty { "error" }, listOf(apiKey, token))} (code $code)."
                if (OrderAnswer.pxRefused(path, code)) throw PxError(said, code ?: 0) else throw TradeError(said, unsure = true)
            }
            return j
        }
        private fun safe(path: String, body: JSONObject): JSONObject = try { call(path, body) } catch (e: PxError) { throw TradeError(e.message ?: "error") }
        private fun acct(): Long = accountId ?: throw TradeError("No trading account is chosen for this connection yet (Me → Trading).")
        private fun contract(symbol: String): JSONObject {
            val s = symbol.uppercase(); contracts[s]?.let { return it }
            val c = if (s.startsWith("CON.")) safe("/api/Contract/searchById", JSONObject().put("contractId", s)).optJSONObject("contract")
            else safe("/api/Contract/search", JSONObject().put("searchText", s).put("live", false)).optJSONArray("contracts")?.let { a ->
                val list = (0 until a.length()).map { a.getJSONObject(it) }
                list.firstOrNull { it.optString("name").uppercase() == s } ?: list.firstOrNull { it.optBoolean("activeContract") && it.optString("name").uppercase().startsWith(s) } ?: list.firstOrNull { it.optBoolean("activeContract") }
            }
            c ?: throw TradeError("No contract called $s found. Try the root (NQ, ES, GC, MNQ) or the full name (NQZ6).")
            // (a step or point value that can't be right stays as text, which the rules refuse; NaN can't go in a JSONObject)
            val tick = TradeRules.numberOf(c.opt("tickSize")); val tv = TradeRules.numberOf(c.opt("tickValue")); val pv = tv / tick
            return JSONObject().put("id", c.optString("id")).put("symbol", c.optString("name").uppercase()).put("tickSize", if (tick.isNaN()) "unreadable" else BigStr(tick)).put("tickValue", if (tv.isNaN()) "unreadable" else tv)
                .put("pointValue", if (pv.isFinite()) pv else "unreadable").put("futures", true).put("qtyStep", "1").put("minQty", "1").also { contracts[s] = it; contracts[it.optString("symbol")] = it }
        }
        private fun BigStr(d: Double) = java.math.BigDecimal(d.toString()).stripTrailingZeros().toPlainString()
        override fun remoteAccounts(): JSONArray = safe("/api/Account/search", JSONObject().put("onlyActiveAccounts", true)).optJSONArray("accounts") ?: JSONArray()
        override fun inst(symbol: String) = contract(symbol)
        override fun quote(symbol: String): JSONObject {
            val c = contract(symbol); val now = System.currentTimeMillis()
            val bars = safe("/api/History/retrieveBars", JSONObject().put("contractId", c.optString("id")).put("live", false).put("startTime", Instant.ofEpochMilli(now - 20 * 60_000).toString())
                .put("endTime", Instant.ofEpochMilli(now).toString()).put("unit", 2).put("unitNumber", 1).put("limit", 20).put("includePartialBar", true)).optJSONArray("bars")
            val b = (0 until (bars?.length() ?: 0)).map { bars!!.getJSONObject(it) }.maxByOrNull { it.optString("t") } ?: throw TradeError("No recent price for ${c.optString("symbol")} (the market may be closed).")
            val px = b.opt("c")
            return JSONObject().put("symbol", c.optString("symbol")).putMoney("bid", px).putMoney("ask", px).putMoney("last", px).put("note", "last 1-minute close")
        }
        override fun account(): JSONObject {
            val id = acct()
            val a = remoteAccounts().let { l -> (0 until l.length()).map { l.getJSONObject(it) }.firstOrNull { it.optLong("id") == id } } ?: throw TradeError("Account $id isn't active at the prop firm any more.")
            val byId = contracts.values.associate { it.optString("id") to it.optString("symbol") }
            val positions = JSONArray(); safe("/api/Position/searchOpen", JSONObject().put("accountId", id)).let { whole(it, "positions", "The prop firm", "list of positions") }.let { p -> for (i in 0 until p.length()) { val x = p.getJSONObject(i)
                positions.put(JSONObject().put("symbol", byId[x.optString("contractId")] ?: x.optString("contractId")).put("contractId", x.optString("contractId")).put("size", TradeRules.numberOf(x.opt("size")).let { if (it == Math.rint(it) && kotlin.math.abs(it) < 1e9) it.toInt() else x.optString("size") }).put("type", x.opt("type") ?: JSONObject.NULL).putMoney("avgPrice", x.opt("averagePrice"))) } }
            val orders = JSONArray(); safe("/api/Order/searchOpen", JSONObject().put("accountId", id)).let { whole(it, "orders", "The prop firm", "list of open orders") }.let { o -> for (i in 0 until o.length()) { val x = o.getJSONObject(i)
                orders.put(JSONObject().put("id", x.optString("id")).put("symbol", byId[x.optString("contractId")] ?: x.optString("contractId")).put("side", when (TradeRules.numberOf(x.opt("side"))) { 0.0 -> "buy"; 1.0 -> "sell"; else -> "" })
                    .put("type", TYPE.entries.firstOrNull { it.value == x.optInt("type") }?.key ?: x.optString("type")).put("qty", x.optString("size")).put("price", x.opt("limitPrice")?.takeIf { it != JSONObject.NULL } ?: x.opt("stopPrice"))
                    .also { r -> try { r.put("at", java.time.OffsetDateTime.parse(x.optString("creationTimestamp")).toInstant().toEpochMilli()) } catch (_: Exception) {} }) } }
            // (a balance that couldn't be read is left out: NaN can't go in a JSONObject, and closing must still work)
            return JSONObject().put("positions", positions).put("orders", orders)
                .putMoney("equity", a.opt("balance")).putMoney("cash", a.opt("balance"))
        }
        override fun place(o: JSONObject, tag: String): Pair<String, List<String>> {
            val id = acct(); val c = contract(o.optString("symbol")); val tick = c.optString("tickSize").toDouble()
            val side = if (o.optString("side") == "buy") 0 else 1
            fun body() = JSONObject().put("accountId", id).put("contractId", c.optString("id")).put("type", TYPE[o.optString("type")] ?: 2).put("side", side).put("size", o.optString("qty").toDouble().toInt())
                .put("limitPrice", if (o.optString("type") == "limit") o.optString("price").toDouble() else JSONObject.NULL).put("stopPrice", if (o.optString("type") == "stop") o.optString("stop").toDouble() else JSONObject.NULL)
                .put("trailPrice", JSONObject.NULL).put("customTag", tag)
            val ref = o.optDouble("refPrice")
            fun ticks(p: String) = maxOf(1, Math.round(kotlin.math.abs(ref - p.toDouble()) / tick).toInt())
            val withBrackets = body().apply {
                if (!o.isNull("stopLoss")) put("stopLossBracket", JSONObject().put("ticks", ticks(o.optString("stopLoss"))).put("type", 4))
                if (!o.isNull("takeProfit")) put("takeProfitBracket", JSONObject().put("ticks", ticks(o.optString("takeProfit"))).put("type", 1))
            }
            // The stop and target never go as orders of their own: nothing would cancel them once the position is gone, and one
            // that fills then opens a new position with no stop. An account that doesn't take them attached gets nothing (R26-R11).
            try { return call("/api/Order/place", withBrackets).optString("orderId") to emptyList<String>() }
            catch (e: PxError) { throw TradeError(if (e.pxCode == 2 && (!o.isNull("stopLoss") || !o.isNull("takeProfit")) && e.message.orEmpty().contains("bracket", ignoreCase = true)) BRACKETS_OFF else e.message ?: "error") }
        }
        override fun cancel(id: String, symbol: String) { safe("/api/Order/cancel", JSONObject().put("accountId", acct()).put("orderId", id.toLong())) }
        override fun closeOrder(symbol: String): JSONObject {
            val pos = account().getJSONArray("positions"); val held = JSONArray()
            // each by its own name: a month he still holds may not be the active one any more
            for (i in 0 until pos.length()) { val p = pos.getJSONObject(i); if (TradeRules.numberOf(p.opt("size")) != 0.0) held.put(p.put("symbol", contract(p.optString("contractId")).optString("symbol"))) }
            val m = TradeRules.heldMatch(symbol, held); if (!m.has("at")) return m.put("held", symbols(held))
            return held.getJSONObject(m.getInt("at")).let { p -> JSONObject().put("symbol", p.optString("symbol")).put("side", if (TradeRules.numberOf(p.opt("type")) == 2.0) "buy" else "sell").put("qty", p.opt("size") ?: JSONObject.NULL).put("type", "market").put("closing", true).put("closeContract", p.optString("contractId")) }
        }
        override fun closeContract(contractId: String) { safe("/api/Position/closeContract", JSONObject().put("accountId", acct()).put("contractId", contractId)) }
        override fun history(days: Int): List<String> {
            val t = safe("/api/Trade/search", JSONObject().put("accountId", acct()).put("startTimestamp", Instant.ofEpochMilli(System.currentTimeMillis() - days * 86_400_000L).toString()).put("endTimestamp", JSONObject.NULL)).optJSONArray("trades") ?: return emptyList()
            return (0 until t.length()).map { t.getJSONObject(it) }.filter { !it.optBoolean("voided") }.map { x -> "${x.optString("creationTimestamp")} ${if (x.optInt("side") == 0) "buy" else "sell"} ${x.optString("size")} ${x.optString("contractId")} @ ${x.optString("price")}${if (x.isNull("profitAndLoss")) "" else " P&L " + x.optString("profitAndLoss")}" }
        }
    }

    private val brokers = ConcurrentHashMap<String, Broker>()
    private fun broker(ctx: Context, a: JSONObject): Broker {
        val b = brokers.getOrPut(a.optString("id") + ":" + a.optLong("updatedAt")) {
            val s = keysOf(ctx, a.optString("id")) ?: run {
                RustTrade.leg(a, keys = false, locked = { keysLocked(ctx) }) { JSONObject() }
                throw TradeError(missingKeys(ctx, a.optString("name")))
            }
            make(a, s)
        }
        RustTrade.leg(a, keys = true, secrets = { b.shadowSecrets() }) { b.shadowCache() }
        return b
    }
    private fun make(a: JSONObject, s: JSONObject): Broker = if (a.optString("broker") == "projectx")
        ProjectX(s.optString("userName"), s.optString("apiKey"), a.optString("base").ifEmpty { "https://api.topstepx.com" }, if (a.has("remoteId") && !a.isNull("remoteId")) a.optLong("remoteId") else null)
    else Bybit(s.optString("key"), s.optString("secret"), if (a.optString("mode") == "live") "https://api.bybit.com" else "https://api-demo.bybit.com")

    /** Checks a connection (Me → Trading); for ProjectX lists the firm's accounts to pick from. */
    suspend fun test(ctx: Context, acc: JSONObject, secret: JSONObject?): String = withContext(Dispatchers.IO) {
        try {
            val s = secret ?: keysOf(ctx, acc.optString("id")) ?: return@withContext "Error: " + (if (keysLocked(ctx)) missingKeys(ctx, acc.optString("name")) else "the keys are needed.")
            // a prop firm's address must be https (as saveAccount): the keys never go to a mistyped or plain-http address
            if (acc.optString("broker") == "projectx" && !Regex("^https://[a-z0-9.-]+(:\\d+)?$", RegexOption.IGNORE_CASE).matches(acc.optString("base").trim().ifEmpty { "https://api.topstepx.com" }))
                return@withContext "Error: the prop firm address must look like https://api.topstepx.com"
            val b = make(JSONObject(acc.toString()).put("base", acc.optString("base").trim()), s)
            if (acc.optString("broker") == "projectx") { val l = b.remoteAccounts(); "OK " + (0 until l.length()).joinToString("|") { val x = l.getJSONObject(it); "${x.optLong("id")}:${x.optString("name")} · ${TradeRules.money(x.optDouble("balance"))}" } }
            else "OK Works. Equity ${TradeRules.money(b.account().optDouble("equity"))}."
        } catch (e: Exception) { "Error: ${e.message}" }
    }

    // ================================================================ what each tool does (same as desktop/tradecore.js)

    private fun label(a: JSONObject) = "${if (a.optString("mode") == "live") "LIVE" else "PAPER"} · ${a.optString("name")}"
    private fun pick(ctx: Context, ref: String?): JSONObject {
        val list = accounts(ctx)
        if (list.isEmpty()) throw TradeError("No trading account is connected yet. The user can connect one in Me → Trading (Bybit, or a prop firm on ProjectX such as TopstepX).")
        if (ref.isNullOrBlank()) return list.singleOrNull() ?: throw TradeError("Say which account: ${list.joinToString(", ") { it.optString("name") }}.")
        val r = ref.lowercase()
        return list.firstOrNull { it.optString("id") == ref } ?: list.firstOrNull { it.optString("name").lowercase() == r }
            ?: list.filter { it.optString("name").lowercase().contains(r) }.singleOrNull()
            ?: throw TradeError("There's no trading account called \"$ref\". Connected: ${list.joinToString(", ") { it.optString("name") }}.")
    }
    private fun localNow(): Triple<String, Int, Int> { val t = LocalDateTime.now(); return Triple(t.toLocalDate().toString(), t.hour * 60 + t.minute, t.dayOfWeek.value) }
    private fun dayState(ctx: Context, a: JSONObject, equity: Any?, closing: Boolean = false): JSONObject {
        val id = a.optString("id"); val day = localNow().first; var out = JSONObject()
        try {
            edit(ctx) { d -> val days = d.optJSONObject("days") ?: JSONObject().also { d.put("days", it) }; out = TradeRules.rollDay(days.optJSONObject(id), day, equity); days.put(id, out) }
        } catch (e: Exception) { if (!closing) throw e; out = TradeRules.rollDay(state(ctx).optJSONObject("days")?.optJSONObject(id), day, equity) }   // closing never waits for the disk
        return out
    }
    /** Asked right before anything that opens a position goes out: the stop switch, or a change he made meanwhile, stops it (R26-R8). */
    private fun still(d: JSONObject, a: JSONObject) {
        if (d.optBoolean("killed")) throw TradeError("Trading is stopped (the stop switch is on). Nothing was sent.")
        val now = d.optJSONArray("accounts")?.let { l -> (0 until l.length()).mapNotNull { l.optJSONObject(it) } }?.firstOrNull { it.optString("id") == a.optString("id") }
        if (now == null || now.optLong("updatedAt") != a.optLong("updatedAt")) throw TradeError("This account or its limits were changed while the order was being checked. Nothing was sent. Ask again.")
    }
    private fun planFor(ctx: Context, a: JSONObject): JSONObject? = state(ctx).optJSONObject("plans")?.optJSONObject(a.optString("id"))?.takeIf { it.optLong("expiresAt") == 0L || it.optLong("expiresAt") > System.currentTimeMillis() }

    private class Assessed(val v: TradeRules.Verdict, val market: JSONObject, val b: Broker, val inst: JSONObject, val state: JSONObject, val since: Long)
    /** His plan was used up, or his limits were changed, while the order was on its way: nothing was sent, and he is asked. */
    private class CoverGone : TradeError("What you had approved for this was used up or changed meanwhile, so nothing was sent.")
    private fun assess(ctx: Context, a: JSONObject, order: JSONObject): Assessed {
        val b = broker(ctx, a); val since = synchronized(lock) { ++turn }
        // closing needs neither a price nor the account's numbers: without them its value isn't shown, and a LIVE one asks (R26-R5)
        val closing = order.optBoolean("closing")
        fun orNone(read: () -> JSONObject): JSONObject = try { read() } catch (e: Exception) { if (!closing) throw e; JSONObject() }
        val inst = b.inst(order.optString("symbol")); val market = orNone { b.quote(inst.optString("symbol")) }; val acct = orNone { b.account() }
        val d = dayState(ctx, a, acct.opt("equity"), closing); val (_, minute, iso) = localNow()
        val open = acct.optJSONArray("positions")?.let { p -> JSONArray((0 until p.length()).map { p.getJSONObject(it).optString("symbol") }) } ?: JSONArray()
        val st = JSONObject().put("killed", killed(ctx)).put("day", d.optString("day")).put("dayStartEquity", d.opt("dayStartEquity") ?: JSONObject.NULL).put("equity", acct.opt("equity") ?: JSONObject.NULL)
            .put("ordersToday", d.optInt("ordersToday")).put("openSymbols", open).put("minuteOfDay", minute).put("isoDay", iso).put("now", System.currentTimeMillis())
            .put("standing", state(ctx).optJSONObject("standing")?.optJSONObject(a.optString("id")) ?: JSONObject.NULL)
        val o = JSONObject(order.toString()).put("symbol", inst.optString("symbol"))
        RustTrade.note("st", st); RustTrade.clock(st.optString("day"), minute, iso, st.optLong("now"))
        return Assessed(TradeRules.check(o, inst, market, a, st, planFor(ctx, a)).also { RustTrade.verdict(it) }, market, b, inst, st, since)
    }

    /** [yes]: he approved this very order (its ticket was just taken). */
    private fun send(ctx: Context, a: JSONObject, v: TradeRules.Verdict, s: Assessed, closeContract: String?, yes: Boolean): String {
        // the one place an order leaves Atlas
        // the price it fills at: a stop entry fills at its stop, so its brackets are measured from there (as check() measured the risk)
        val n = v.order!!
        val quoted = TradeRules.numberOf(s.market.opt(if (n.optString("side") == "buy") "ask" else "bid")).takeIf { it > 0 } ?: TradeRules.numberOf(s.market.opt("last"))
        val fills = when (n.optString("type")) { "limit" -> TradeRules.numberOf(n.opt("price")); "stop" -> TradeRules.numberOf(n.opt("stop")); else -> quoted }
        val o = JSONObject(n.toString()).put("refPrice", if (fills.isNaN()) JSONObject.NULL else fills)
        if (!TradeRules.sendable(o)) throw TradeError("A number in this order can't be right, so nothing was sent." + if (o.optBoolean("closing")) " The position is still open: close it in your broker's own app if you need to." else "")
        val tag = "atlas-" + java.lang.Long.toString(System.currentTimeMillis(), 36) + "-" + (1000..9999).random()
        RustTrade.tag(tag)
        // closing only lowers risk, so it never waits for the disk; it doesn't count as a trade, only against its plan
        val closing = o.optBoolean("closing")
        fun shadowCount() = RustTrade.note("counted", JSONObject().put("orders", !closing).put("plan", v.coveredByPlan))
        var place: String? = null   // the plan this close took a place in
        fun counted(): Boolean { if (closing) shadowCount(); return place == null || count(ctx) {} }
        // LIVE without a question: does the cover still hold in [d], the settings as they are at this very moment? (PC-R11)
        fun sure(d: JSONObject) {
            if (a.optString("mode") != "live" || yes) return
            val id = a.optString("id"); val now = JSONObject(s.state.toString()).put("now", System.currentTimeMillis()).put("standing", d.optJSONObject("standing")?.optJSONObject(id) ?: JSONObject.NULL)
            if (!TradeRules.covered(v, s.inst, s.market, a, now, d.optJSONObject("plans")?.optJSONObject(id))) throw CoverGone()
        }
        // (a run that ends here was stopped by the phone's own state, not by a decision the shadow can check)
        val order = if (closing) { try { place = takePlace(ctx, a.optString("id"), v.coveredByPlan, ::sure) } catch (e: CoverGone) { RustTrade.skip(); throw e }; null } else try { reserve(ctx, a, v.coveredByPlan, ::sure, o.optString("symbol"), s) } catch (e: Exception) { RustTrade.skip(); throw e }
        if (!closing) shadowCount()
        val (id, notes) = try {
            if (o.optBoolean("closing") && closeContract != null) { s.b.closeContract(closeContract); "close" to emptyList<String>() } else s.b.place(o, tag)
        } catch (e: TradeError) {
            if (e.unsure || e.traded) order?.sent?.invoke()
            // no (readable) answer after the order went out: it may be at the broker. Counted against today's limits (fail
            // closed) and reported as unknown, so it is checked rather than sent a second time
            if (!e.unsure) { if (e.traded) { if (place != null) count(ctx) {} } else { order?.back?.invoke(); place?.let { key -> count(ctx) { use(it, a.optString("id"), key, -1) } }; if (!closing) RustTrade.note("counted", null) }; throw e }   // it certainly didn't go through; anything else stays counted
            counted()
            audit(ctx, a.optString("name"), a.optString("mode"), if (o.optBoolean("closing")) "close" else "order", o, "unknown", tag, e.message ?: "")
            if (a.optString("mode") == "live") TradingNotify.unsure(ctx, v.summary)
            return "Not sure it went through: ${e.message} The order was sent, so it may have been placed. ${v.summary}\nDon't send it again: check trade_account (open orders and positions) first.${if (a.optString("mode") == "live") " This was a LIVE order with real money." else ""}"
        }
        catch (e: Exception) { order?.sent?.invoke(); throw e }   // it may have gone out: it stays counted
        order?.sent?.invoke()
        val saved = counted()
        audit(ctx, a.optString("name"), a.optString("mode"), if (o.optBoolean("closing")) "close" else "order", o, "sent", id, notes.joinToString("; ").ifEmpty { if (v.needsApproval) "" else if (v.coveredByPlan) "inside the confirmed plan" else if (v.coveredByLimits) "inside your pre-approved LIVE limits" else "" })
        TradingNotify.sent(ctx, a.optString("mode") == "live", v.summary)
        return "Sent. ${v.summary}\nOrder id: $id${if (notes.isNotEmpty()) "\n" + notes.joinToString("\n") else ""}\n${if (a.optString("mode") == "live") "This was a LIVE order with real money." else "PAPER: no real money."} Check fills with trade_account.${if (saved) "" else "\nToday's count couldn't be saved, so it only holds until Atlas closes."}"
    }

    /**
     * Before an order goes out: it's counted, on disk, against today's trades and its plan. Throws, with nothing sent, when it
     * can't be. Returns how to take that back (for an order that certainly didn't go through). (R13-R7)
     */
    private fun reserve(ctx: Context, a: JSONObject, byPlan: Boolean, sure: (JSONObject) -> Unit, symbol: String, s: Assessed): Reserved {
        val id = a.optString("id"); val day = localNow().first; var plan = ""; val g = Going(symbol)
        fun add(d: JSONObject, n: Int) {
            val days = d.optJSONObject("days") ?: JSONObject().also { d.put("days", it) }
            val cur = days.optJSONObject(id)?.takeIf { it.optString("day") == day } ?: JSONObject().put("day", day).put("ordersToday", 0).also { days.put(id, it) }
            cur.put("ordersToday", maxOf(0, cur.optInt("ordersToday") + n))
            if (byPlan) use(d, id, plan, n)
        }
        // the look and the note of it in one step
        synchronized(lock) { edit(ctx) { d ->
            // the stop switch, or another order, may have come in while the broker was answering
            still(d, a); sure(d)
            val cur = d.optJSONObject("days")?.optJSONObject(id)
            if (cur?.optString("day") == day && cur.optInt("ordersToday") >= TradeRules.limitsFor(a).maxOrdersPerDay) throw TradeError("Today's number of trades is used up. Nothing was sent.")
            // orders sent since his positions were read may be positions by now: two at once never pass the most he allows (LIVE-R3)
            val mine = going.getOrPut(id) { mutableListOf() }; mine.removeAll { System.currentTimeMillis() - it.at > 600_000 }
            val open = s.state.getJSONArray("openSymbols").let { o -> (0 until o.length()).map { o.getString(it) } }; val most = TradeRules.limitsFor(a).maxOpenPositions
            if (!TradeRules.room(open, mine.filter { it.done == 0L || it.done > s.since }.map { it.symbol }, symbol, most)) throw TradeError("With the orders sent a moment ago there may already be $most open positions, the most this account allows. Nothing was sent.")
            plan = keyOf(d, id); add(d, 1)
        }; going.getOrPut(id) { mutableListOf() }.add(g) }   // (last: an order that couldn't be counted never went out)
        return Reserved(back = { synchronized(lock) { going[id]?.remove(g) }; try { if (localNow().first == day) edit(ctx) { add(it, -1) } } catch (_: Exception) {} },   // can't be saved: it stays counted
            sent = { synchronized(lock) { g.done = ++turn } })
    }

    private class Reserved(val back: () -> Unit, val sent: () -> Unit)
    private class Ticket(val kind: String, val accountId: String, val payload: JSONObject, val expires: Long)
    private val tickets = ConcurrentHashMap<String, Ticket>()
    private fun ticketFor(kind: String, a: JSONObject, payload: JSONObject): String {
        tickets.entries.removeIf { it.value.expires < System.currentTimeMillis() }
        val id = "t" + java.util.UUID.randomUUID().toString().replace("-", "").take(16)
        tickets[id] = Ticket(kind, a.optString("id"), payload, System.currentTimeMillis() + TICKET_MS)
        RustTrade.note("ticketIssued", JSONObject().put("kind", kind).put("accountId", a.optString("id")).put("payload", payload))
        return id
    }
    private fun takeTicket(ctx: Context, id: String, kind: String): Pair<Ticket, JSONObject> {
        val t = tickets.remove(id)
        RustTrade.ticket(t != null, t?.kind ?: "", t?.accountId ?: "", t?.payload, t?.expires ?: 0L, System.currentTimeMillis())
        if (t == null || t.kind != kind) throw TradeError("That approval has expired or was already used. Ask again.")
        if (t.expires < System.currentTimeMillis()) throw TradeError("That approval has expired (3 minutes). Check the price again and ask again.")
        val a = accounts(ctx).firstOrNull { it.optString("id") == t.accountId } ?: throw TradeError("That account was removed.")
        return t to a
    }
    /** What every answer to a close that didn't go through ends with (R26-R5). */
    private fun stillOpen(said: String) = if (said.contains("still open")) said else "$said The position is still open: try again in a moment, or close it in your broker's own app."
    private fun refused(ctx: Context, a: JSONObject, order: JSONObject, v: TradeRules.Verdict): Res {
        audit(ctx, a.optString("name"), a.optString("mode"), "refused", order, "refused", note = v.reasons.joinToString(" ") { it.code })
        return Res("Not done (${label(a)}): ${v.reasons.joinToString(" ") { it.text }}".let { if (order.optBoolean("closing")) stillOpen(it) else it })
    }

    /** Runs a trading tool. [prepare]: only say whether it needs the user's OK (nothing is sent). [ticket]: the user approved. */
    suspend fun run(ctx: Context, name: String, args: JSONObject, prepare: Boolean = false, ticket: String? = null): Res = withContext(Dispatchers.IO) {
        // shadow mode (RustTrade): the run is recorded as it happens and the Rust core decides it afterwards, off this thread
        if (!(prepare && name !in asking) && (try { problem(ctx) } catch (_: Exception) { "" }) == null) RustTrade.begin(ctx, name, args, prepare, try { state(ctx) } catch (_: Exception) { JSONObject() })
        val res = try {
            if (prepare && name !in asking) return@withContext Res(out = "ok")
            if (name != "trade_stop_all") problem(ctx)?.let { throw TradeError(it) }   // limits that can't be read mean no order
            when (name) {
                "trade_accounts" -> accountsList(ctx)
                "trade_account" -> accountInfo(ctx, args)
                "trade_quote" -> pick(ctx, args.optString("account")).let { a -> val b = broker(ctx, a); val i = b.inst(args.optString("symbol")); val q = b.quote(i.optString("symbol"))
                    Res("${q.optString("symbol")} (${if (a.optString("broker") == "bybit") "Bybit" else "ProjectX"}${q.optString("note").let { if (it.isNotEmpty()) ", $it" else "" }}): bid ${q.opt("bid")}, ask ${q.opt("ask")}, last ${q.opt("last")}.${if (i.optBoolean("futures")) " Tick ${i.optString("tickSize")} = $${i.optDouble("tickValue")}." else ""}") }
                "trade_history" -> pick(ctx, args.optString("account")).let { a -> val h = broker(ctx, a).history(args.optInt("days", 7).coerceIn(1, 30))
                    Res(if (h.isEmpty()) "${label(a)}: no fills in that time." else "${label(a)}, recent fills:\n" + h.take(40).joinToString("\n") { "- $it" }) }
                "trade_order" -> order(ctx, args, prepare, ticket)
                "trade_close" -> close(ctx, args, prepare, ticket)
                "trade_cancel" -> cancel(ctx, args)
                "trade_plan" -> plan(ctx, args, prepare, ticket)
                "trade_stop_all" -> stopAll(ctx, args.optString("reason"))
                else -> Res("Error: no trading tool called $name.")
            }
        } catch (e: TradeError) { RustTrade.note("error", JSONObject().put("crash", false)); Res(failed(name, "Error: ${e.message}")) }
        catch (e: Exception) { RustTrade.note("error", JSONObject().put("crash", true)); Log.w(TAG, "$name (${SecretStore.why(e)})"); Res(failed(name, "Error: something went wrong (${SecretStore.why(e)}).")) }
        RustTrade.end(res, ticket != null)
        res
    }
    private fun failed(tool: String, said: String) = if (tool == "trade_close") stillOpen(said) else said

    private fun order(ctx: Context, args: JSONObject, prepare: Boolean, ticket: String?): Res {
        if (ticket != null) {
            val (t, a) = takeTicket(ctx, ticket, "order")
            val s = assess(ctx, a, t.payload)
            return if (!s.v.ok) refused(ctx, a, t.payload, s.v) else Res(send(ctx, a, s.v, s, null, yes = true))
        }
        val a = pick(ctx, args.optString("account"))
        val asked = TradeRules.askedOrder(args); val o = asked.value ?: return Res("Error: ${asked.error}")
        val s = assess(ctx, a, o)
        if (prepare && !(s.v.ok && s.v.needsApproval)) return Res(out = "ok")
        if (!s.v.ok) return refused(ctx, a, o, s.v)
        fun ask(): Res {
            val n = s.v.order!!
            val frozen = JSONObject().put("symbol", n.optString("symbol")).put("side", n.optString("side")).put("type", n.optString("type")).put("qty", n.optString("qty"))
                .put("limit", n.opt("price")).put("stop", n.opt("stop")).put("stopLoss", n.opt("stopLoss")).put("takeProfit", n.opt("takeProfit"))
            return Res(need = s.v.summary, ticket = ticketFor("order", a, frozen), title = if (a.optString("mode") == "live") "Place This LIVE Order?" else "Place This PAPER Order?", button = "Place Order")
        }
        return if (s.v.needsApproval) ask() else try { Res(send(ctx, a, s.v, s, null, yes = false)) } catch (_: CoverGone) { ask() }
    }

    private fun close(ctx: Context, args: JSONObject, prepare: Boolean, ticket: String?): Res {
        if (ticket != null) {
            val (t, a) = takeTicket(ctx, ticket, "close")
            val s = assess(ctx, a, t.payload)
            return if (!s.v.ok) refused(ctx, a, t.payload, s.v) else Res(send(ctx, a, s.v, s, t.payload.optString("closeContract").ifEmpty { null }, yes = true))
        }
        val a = pick(ctx, args.optString("account"))
        TradeRules.unknownArgs("trade_close", args)?.let { return Res(stillOpen("Error: $it")) }
        if ((args.opt("symbol") as? String).isNullOrBlank()) return Res(stillOpen("Error: Nothing was sent: say which symbol to close."))
        val co = broker(ctx, a).closeOrder(args.optString("symbol"))
        if (!co.optBoolean("closing")) {
            fun names(k: String) = co.optJSONArray(k)?.let { l -> (0 until l.length()).map { l.getString(it) } } ?: emptyList()
            return if (prepare) Res(out = "ok")
            else if (co.has("many")) Res("${label(a)}: which one do you mean, ${names("many").joinToString(" or ")}? Nothing was closed. Say its full name.")
            else Res("${label(a)}: there's no open position in ${args.optString("symbol").trim().uppercase()}. ${names("held").let { if (it.isEmpty()) "Nothing is open." else "Open: ${it.joinToString(", ")}." }}")
        }
        val s = assess(ctx, a, co)
        if (prepare && !(s.v.ok && s.v.needsApproval)) return Res(out = "ok")
        if (!s.v.ok) return refused(ctx, a, co, s.v)
        fun ask() = Res(need = s.v.summary, ticket = ticketFor("close", a, co), title = if (a.optString("mode") == "live") "Close This LIVE Position?" else "Close This PAPER Position?", button = "Close It")
        return if (s.v.needsApproval) ask() else try { Res(send(ctx, a, s.v, s, co.optString("closeContract").ifEmpty { null }, yes = false)) } catch (_: CoverGone) { ask() }
    }

    private fun plan(ctx: Context, args: JSONObject, prepare: Boolean, ticket: String?): Res {
        if (ticket != null) {
            val (t, a) = takeTicket(ctx, ticket, "plan")
            edit(ctx) { d -> (d.optJSONObject("plans") ?: JSONObject().also { d.put("plans", it) }).put(a.optString("id"), JSONObject(t.payload.toString()).put("confirmed", true).put("confirmedAt", System.currentTimeMillis())) }
            audit(ctx, a.optString("name"), a.optString("mode"), "plan", null, "confirmed", note = t.payload.optString("summary"))
            return Res("Plan confirmed for ${label(a)}. Orders inside it go ahead without asking until ${java.util.Date(t.payload.optLong("expiresAt"))} or ${t.payload.optInt("maxOrders")} orders; every account limit still applies. Losses are possible.")
        }
        val a = pick(ctx, args.optString("account")); val now = System.currentTimeMillis()
        val made = TradeRules.planOf(args, a, now); val p = made.value ?: return Res("Error: ${made.error}")
        RustTrade.now(now); RustTrade.note("plan", p)
        val text = TradeRules.planText(p, label(a), now)   // from what will be saved, never from what was asked
        if (a.optString("mode") != "live") {
            if (prepare) return Res(out = "ok")
            edit(ctx) { d -> (d.optJSONObject("plans") ?: JSONObject().also { d.put("plans", it) }).put(a.optString("id"), JSONObject(p.toString()).put("confirmed", true)) }
            return Res("PAPER plan saved (no OK needed for paper):\n$text")
        }
        return Res(need = text, ticket = ticketFor("plan", a, p), title = "Confirm This Trading Plan?", button = "Confirm Plan")
    }

    private fun cancel(ctx: Context, args: JSONObject): Res {
        val a = pick(ctx, args.optString("account")); val b = broker(ctx, a)
        val acct = b.account()
        val orders = acct.optJSONArray("orders")?.let { o -> (0 until o.length()).map { o.getJSONObject(it) } } ?: emptyList()
        val which = if (args.optString("order_id").isNotEmpty()) orders.filter { it.optString("id") == args.optString("order_id") } else if (args.optBoolean("all")) orders else emptyList()
        if (which.isEmpty()) return Res(if (args.optString("order_id").isNotEmpty()) "${label(a)}: no open order #${args.optString("order_id")}." else "Say which order (order_id), or all: true.")
        val positions = acct.optJSONArray("positions")
        val done = which.map { o ->
            // LIVE: the stop loss or target of an open futures position isn't cancelled here (that would leave it unprotected)
            val oid = o.optString("id")
            fun sh(result: String, more: JSONObject.() -> Unit = {}) = RustTrade.add("cancels", JSONObject().put("id", oid).put("result", result).apply(more))
            val guard = if (a.optString("mode") == "live") TradeRules.guardOf(o, positions) else "no"
            if (guard == "unsure") { sh("unsure"); "#$oid (not cancelled: ${unsureGuard(o)})" }
            else if (guard == "yes") { sh("kept"); "#$oid (not cancelled: it guards your open ${o.optString("symbol")} position; close the position with trade_close instead)" }
            else try { b.cancel(oid, o.optString("symbol")); sh("cancelled"); "#$oid" }
            catch (e: Exception) { sh("failed") { if (e is TradeError) put("text", e.message) else put("crash", true) }; "#$oid (not cancelled: ${e.message})" }
        }
        audit(ctx, a.optString("name"), a.optString("mode"), "cancel", null, "sent", note = done.joinToString(" "))
        return Res("${label(a)}: cancelled ${done.joinToString(", ")}.")
    }

    /** The stop switch: no new orders anywhere, open orders cancelled. Only the user can turn trading back on. */
    fun stopAll(ctx: Context, reason: String): Res {
        // a new stop, with its own id: the other device stops too (sync kind "tradestop", TradeRules.stopFromOther)
        val at = System.currentTimeMillis()
        val stopId = "stop-$at-${java.util.UUID.randomUUID().toString().take(8)}"
        val put = putStop(ctx, JSONObject().put("killedAt", at).put("killReason", reason.take(200)).put("stopId", stopId), own = true)
        try { Sync.syncSoon(ctx, 500) } catch (_: Exception) {}   // the other device hears it straight away
        val warn = mutableListOf<String>()
        if (!put.saved) warn.add("The stop couldn't be saved, so it only holds until Atlas closes: press it again after a restart.")
        if (put.waits) warn.add("Atlas can't read your trading settings, so open orders couldn't be cancelled yet. It cancels them once it can; until then, check them at your broker.")
        val (notes, left) = if (put.waits) Pair(emptyList(), emptyList()) else cancelOpen(ctx); warn.addAll(left)
        val w = warn.joinToString(" ").ifEmpty { null }
        audit(ctx, "*", "", "stop_all", null, "stopped", note = (listOf(reason) + warn + notes).filter { it.isNotBlank() }.joinToString("; "))
        TradingNotify.stopped(ctx, w)
        return Res("Trading is STOPPED on every account. ${if (w != null) "$w " else ""}${if (notes.isNotEmpty()) notes.joinToString("; ") + ". " else ""}Open positions were left as they are, with their stop losses and targets (close them with trade_close if the user wants). Only the user can turn trading back on, in Me → Trading.", warn = w)
    }
    /** An order that may guard a position Atlas can't read. */
    private fun unsureGuard(o: JSONObject) = "Atlas couldn't read your ${o.optString("symbol")} position, so it can't be sure this order isn't its stop loss or target. Check it at your broker."
    private fun plainly(e: Exception) = if (e is TradeError) e.message else SecretStore.why(e)
    /**
     * Cancels every open order that only adds risk. first: what was done; second: what wasn't cancelled. [before]: only those
     * placed by then; a later one is his own (Atlas sends none while stopped). [undated]: also those whose broker gives no time.
     */
    private fun cancelOpen(ctx: Context, before: Long? = null, undated: Boolean = true): Pair<List<String>, List<String>> {
        val notes = mutableListOf<String>(); val warn = mutableListOf<String>()
        for (a in accounts(ctx)) { val shadow = JSONObject().put("account", a.optString("id")).put("orders", JSONArray())
            fun sh(id: String, result: String, crash: Boolean? = null) { shadow.getJSONArray("orders").put(JSONObject().put("id", id).put("result", result).also { if (crash != null) it.put("crash", crash) }) }
            try {
            val b = broker(ctx, a); val acct = b.account(); val o = acct.optJSONArray("orders"); val positions = acct.optJSONArray("positions")
            for (i in 0 until (o?.length() ?: 0)) { val x = o!!.getJSONObject(i)
                // an open position's stop loss and target stay: stopping must never strip a position of its protection
                val guard = TradeRules.guardOf(x, positions)
                if (guard == "unsure") { warn.add("${a.optString("name")}: order #${x.optString("id")} was left open. ${unsureGuard(x)}"); sh(x.optString("id"), "unsure"); continue }
                if (guard == "yes") { notes.add("${a.optString("name")} #${x.optString("id")} kept (it guards the open ${x.optString("symbol")} position)"); sh(x.optString("id"), "kept"); continue }
                val at = x.optLong("at")
                if (before != null && at > before) { warn.add("${a.optString("name")}: order #${x.optString("id")} was placed after the stop, so Atlas left it open. Cancel it at your broker if you don't want it."); continue }
                if (!undated && at <= 0) { warn.add("${a.optString("name")}: order #${x.optString("id")} is still open, and Atlas can't tell whether it's from before the stop. Check it at your broker."); continue }
                try { b.cancel(x.optString("id"), x.optString("symbol")); notes.add("${a.optString("name")} #${x.optString("id")} cancelled"); sh(x.optString("id"), "cancelled") }
                catch (e: Exception) { warn.add("${a.optString("name")}: order #${x.optString("id")} was NOT cancelled (${plainly(e)}) Cancel it at your broker."); sh(x.optString("id"), "failed", e !is TradeError) } }
            } catch (e: Exception) { warn.add("${a.optString("name")}: open orders couldn't be cancelled (${plainly(e)}) Check them at your broker."); shadow.put("unreachable", true).put("crash", e !is TradeError) }
            RustTrade.add("stops", shadow)
        }
        return notes to warn
    }

    private fun accountsList(ctx: Context): Res {
        val list = accounts(ctx)
        if (list.isEmpty()) return Res("No trading accounts are connected. The user can connect one in Me → Trading.")
        return Res((if (killed(ctx)) "TRADING IS STOPPED (stop switch on).\n" else "") + list.joinToString("\n") { a -> val l = TradeRules.limitsFor(a)
            "- ${a.optString("name")}: ${if (a.optString("mode") == "live") "LIVE (real money; each order asks unless a confirmed plan or the user's pre-approved limits cover it)${if (standing(ctx, a.optString("id")) != null) " [pre-approved limits on]" else ""}" else "PAPER (practice; no OK needed)"}, ${if (a.optString("broker") == "bybit") "Bybit spot" else "ProjectX futures"}. Limits: ${if (a.optString("broker") == "bybit") TradeRules.money(l.maxOrderUsd) + " per order" else "${l.maxContracts.toInt()} contract(s) per order"}, ${TradeRules.money(l.maxDailyLossUsd)} daily loss, ${l.maxOrdersPerDay} trades a day, ${l.maxOpenPositions} open positions${if (l.symbols.isNotEmpty()) ", only " + l.symbols.joinToString("/") else ""}${l.hours?.let { ", ${it.start}–${it.end}" } ?: ""}." })
    }

    private fun accountInfo(ctx: Context, args: JSONObject): Res {
        val a = pick(ctx, args.optString("account")); val acct = broker(ctx, a).account(); val eq = TradeRules.numberOf(acct.opt("equity"))
        val d = dayState(ctx, a, acct.opt("equity")); val l = TradeRules.limitsFor(a); val start = d.optDouble("dayStartEquity", eq); val p = planFor(ctx, a)
        val pos = acct.optJSONArray("positions")!!; val ord = acct.optJSONArray("orders")!!
        return Res(listOf(
            "${label(a)} (${if (a.optString("broker") == "bybit") "Bybit spot" else "ProjectX futures"})${if (killed(ctx)) " — TRADING STOPPED (stop switch on)" else ""}",
            "Equity: ${TradeRules.money(eq)}. Today: ${if (eq >= start) "up " + TradeRules.money(eq - start) else "down " + TradeRules.money(start - eq)} since the day started; ${d.optInt("ordersToday")} of ${l.maxOrdersPerDay} trades used; daily loss limit ${TradeRules.money(l.maxDailyLossUsd)}.",
            "Positions: ${if (pos.length() == 0) "none" else (0 until pos.length()).joinToString("; ") { val x = pos.getJSONObject(it); "${x.optString("symbol")} ${x.optString("size")}${if (x.has("avgPrice")) " @ " + x.optString("avgPrice") else ""}${if (x.has("usd")) " (" + TradeRules.money(x.optDouble("usd")) + ")" else ""}" }}.",
            "Open orders: ${if (ord.length() == 0) "none" else (0 until ord.length()).joinToString("; ") { val x = ord.getJSONObject(it); "#${x.optString("id")} ${x.optString("side")} ${x.optString("qty")} ${x.optString("symbol")} ${x.optString("type")}" }}.",
            if (p != null && p.optBoolean("confirmed")) "Confirmed plan: ${p.optInt("used")} of ${p.optInt("maxOrders")} orders used, until ${java.util.Date(p.optLong("expiresAt"))}." else "No confirmed plan (LIVE orders each ask).",
        ).joinToString("\n"))
    }

    // ================================================================ chat, bots, the brief

    /** Chat: a LIVE order shows the confirm sheet on screen; only a tap sends it ("yes" typed in chat can't move money). */
    suspend fun runChat(ctx: Context, c: Gemini.Call): Tools.Result {
        var r = run(ctx, c.name, c.args)
        if (r.need != null) {
            val ask = asker ?: return Tools.Result("Not sent: this LIVE action needs the user's tap on screen, and Atlas isn't open on screen right now. Tell them what you'd do (${r.need}); ask them to open Atlas and ask again.")
            val yes = withTimeoutOrNull(180_000) { ask(r.title, r.need!!, r.button) } ?: false
            if (!yes) return Tools.Result("The user didn't approve it, so nothing was sent: ${r.need}", "You said no: ${r.need!!.take(60)}")
            r = run(ctx, c.name, JSONObject(), ticket = r.ticket)
        }
        return Tools.Result(r.out ?: "", stepLabel(c))
    }

    private val botTickets = ConcurrentHashMap<String, String>()
    private fun botKey(jobId: String, c: Gemini.Call) = "$jobId|${c.name}|${c.args}"
    /** Before a bot's trade runs: the summary the user must approve on the job page (money: "always allow" never covers it). */
    suspend fun needForBot(ctx: Context, jobId: String, c: Gemini.Call): String? {
        val r = run(ctx, c.name, c.args, prepare = true)
        if (r.need == null || r.ticket == null) return null
        botTickets[botKey(jobId, c)] = r.ticket; return r.need
    }
    suspend fun runForBot(ctx: Context, jobId: String, c: Gemini.Call, approved: Boolean): String {
        val t = if (approved) botTickets.remove(botKey(jobId, c)) else null
        val r = run(ctx, c.name, c.args, ticket = t)
        return if (r.need != null) "Not sent: this LIVE order needs the user's OK and the earlier approval expired. Ask again (it will wait for their tap)." else r.out ?: ""
    }

    fun stepLabel(c: Gemini.Call): String = when (c.name) {
        "trade_order" -> "Order: ${c.args.optString("side")} ${c.args.optString("symbol")}".trim()
        "trade_close" -> "Closed ${c.args.optString("symbol")}"
        "trade_cancel" -> "Cancelled an order"
        "trade_plan" -> "Proposed a trading plan"
        "trade_stop_all" -> "Stopped all trading"
        "trade_quote" -> "Checked a price"
        else -> "Checked trading"
    }

    fun brief(ctx: Context): String? {
        problem(ctx)?.let { return "Trading: $it" }
        val list = accounts(ctx); if (list.isEmpty()) return null
        val days = state(ctx).optJSONObject("days"); val plans = state(ctx).optJSONObject("plans")
        return "Trading${if (killed(ctx)) " (STOPPED: the stop switch is on)" else ""}: " + list.joinToString("; ") { a -> val d = days?.optJSONObject(a.optString("id"))
            "${a.optString("name")} ${if (a.optString("mode") == "live") "LIVE" else "PAPER"}${if (d != null && d.optString("day") == localNow().first) ", ${d.optInt("ordersToday")}/${TradeRules.limitsFor(a).maxOrdersPerDay} trades today" else ""}${if (plans?.optJSONObject(a.optString("id"))?.optBoolean("confirmed") == true) ", plan active" else ""}" } + ". \"Stop all trading\" → trade_stop_all."
    }

    val cap: Capabilities.Cap by lazy {
        Capabilities.Cap("trading", { _ -> TradeTools.declarations }, { ctx, c -> if (c.name in names) runChat(ctx, c) else null }, { ctx -> brief(ctx) }, forBots = true)
    }
}
