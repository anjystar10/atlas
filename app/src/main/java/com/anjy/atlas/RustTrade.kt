package com.anjy.atlas

import android.content.Context
import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.net.URL
import java.util.concurrent.Executors
import java.util.concurrent.atomic.AtomicInteger

/**
 * Trading in shadow mode (rewrite phase 6, docs/rewrite/phase-6.md): the Rust core decides every trading tool run
 * beside [Trading], which still does everything. Nothing here can change, delay or stop what Kotlin sends.
 *
 * How: while a deciding tool runs ([Trading.run] for trade_order, trade_close, trade_cancel, trade_plan,
 * trade_stop_all), this records on the same thread what it needs, after the fact: each request Kotlin made and the reply
 * (never a header, never the ProjectX sign-in's request or token), the state before, the clock, and what Kotlin decided.
 * When the run has finished, the record goes to a background thread, the core replays the run on it
 * (`trade_shadow`) and answers with every difference. Differences are kept in the Library
 * (Trading/trading-shadow.jsonl) and counted (Trading/trading-shadow.json), for Health and for the user's decision to
 * let Rust execute after the shadow period.
 *
 * Every hook swallows its own failures (counted as recorder failures): the shadow can't break trading.
 */
object RustTrade {
    /** The switch: off, nothing is recorded. */
    @Volatile var on = true
    private val DECIDING = setOf("trade_order", "trade_close", "trade_cancel", "trade_plan", "trade_stop_all")
    private const val LOG_CAP = 512 * 1024
    val recorderFailures = AtomicInteger()
    /** The ones not in trading-shadow.json yet. */
    private val unsavedFailures = AtomicInteger()
    @Volatile private var app: Context? = null

    /** The record of one tool run, built on the run's own thread. */
    class Session(val ctx: Context, val tool: String, val args: JSONObject, val prepare: Boolean, val pre: JSONObject) {
        val legs = JSONArray()
        var leg: JSONObject? = null
        val notes = JSONObject()
        var clock = JSONObject()
        var tag = ""
        var ticket: JSONObject? = null
        /** Asks each connection the run used for its secrets, only to mask them (see [mask]). */
        val secrets = mutableListOf<() -> List<String>>()
    }
    private val current = ThreadLocal<Session?>()
    private val worker = Executors.newSingleThreadExecutor { r -> Thread(r, "atlas-trade-shadow").apply { isDaemon = true; priority = Thread.MIN_PRIORITY } }

    private inline fun quietly(f: () -> Unit) { try { f() } catch (_: Throwable) { failed() } }
    /** Counted, and kept: a run that couldn't be recorded is never compared, so nothing else would write it down. */
    private fun failed() {
        recorderFailures.incrementAndGet(); unsavedFailures.incrementAndGet()
        try { worker.execute { try { app?.let { count(it) {} } } catch (_: Throwable) {} } } catch (_: Throwable) {}
    }

    /** The op name of a request path, shared with the core (atlas-trade's wire.rs). */
    fun opOf(path: String): String = when {
        path.endsWith("/v5/market/time") -> "bybit.time"
        path.endsWith("/v5/market/instruments-info") -> "bybit.instruments"
        path.endsWith("/v5/market/tickers") -> "bybit.tickers"
        path.endsWith("/v5/account/wallet-balance") -> "bybit.wallet"
        path.endsWith("/v5/order/realtime") -> "bybit.orders"
        path.endsWith("/v5/execution/list") -> "bybit.executions"
        path.endsWith("/v5/order/create") -> "bybit.create"
        path.endsWith("/v5/order/cancel") -> "bybit.cancel"
        path.endsWith("/api/Auth/loginKey") -> "px.login"
        path.endsWith("/api/Account/search") -> "px.accounts"
        path.endsWith("/api/Contract/search") -> "px.contract"
        path.endsWith("/api/Contract/searchById") -> "px.contractById"
        path.endsWith("/api/History/retrieveBars") -> "px.bars"
        path.endsWith("/api/Position/searchOpen") -> "px.positions"
        path.endsWith("/api/Order/searchOpen") -> "px.orders"
        path.endsWith("/api/Trade/search") -> "px.trades"
        path.endsWith("/api/Order/place") -> "px.place"
        path.endsWith("/api/Order/cancel") -> "px.cancel"
        path.endsWith("/api/Position/closeContract") -> "px.closeContract"
        else -> "unknown"
    }

    /** A tool run starts. [pre]: trading.json now (no keys: they live in trading-keys.enc). */
    fun begin(ctx: Context, tool: String, args: JSONObject, prepare: Boolean, pre: JSONObject) {
        current.set(null)
        if (!on || tool !in DECIDING) return
        app = ctx
        quietly { current.set(Session(ctx.applicationContext ?: ctx, tool, JSONObject(args.toString()), prepare, JSONObject(pre.toString()))) }
    }

    /** The run uses an account's broker connection: later requests belong to it. [cache] (what it had cached) is only asked for, inside
     *  the guard, when a run is being recorded and this account is new to it: it copies the whole cache. */
    fun leg(account: JSONObject, keys: Boolean, locked: () -> Boolean = { false }, secrets: () -> List<String> = { emptyList() }, cache: () -> JSONObject) = quietly {
        val s = current.get() ?: return@quietly
        val id = account.optString("id")
        for (i in 0 until s.legs.length()) { val l = s.legs.getJSONObject(i); if (l.optString("account") == id) { s.leg = l; return@quietly } }
        val l = JSONObject().put("account", id).put("keys", keys).put("locked", locked()).put("cache", JSONObject(cache().toString())).put("exchanges", JSONArray())
        s.legs.put(l); s.leg = l; s.secrets.add(secrets)
    }

    /** One request and what came back ([io]: the exception's class when nothing did). Called after the reply. */
    fun heard(url: String, method: String, body: String?, code: Int?, reply: String?, io: String?) = quietly {
        val s = current.get() ?: return@quietly
        val leg = s.leg ?: return@quietly
        val u = URL(url); val op = opOf(u.path)
        val x = JSONObject().put("op", op).put("path", u.path).put("host", u.host)
        if (io != null) x.put("io", io) else x.put("code", code)
        if (op == "px.login") {
            // the sign-in: its request carries the API key and its reply the session token. Only what decides kept
            if (io == null) {
                val j = try { JSONObject(reply ?: "") } catch (_: Exception) { null }
                if (j == null) x.put("unreadable", true)
                else x.put("reply", JSONObject().put("success", j.opt("success")).put("token", if (j.optString("token").isEmpty()) "" else "[token]")
                    .put("errorMessage", j.opt("errorMessage")).toString())
            }
        } else {
            if (method == "GET") x.put("query", u.query ?: "") else x.put("body", body ?: "")
            if (io == null) x.put("reply", reply ?: "")
        }
        leg.getJSONArray("exchanges").put(x)
    }

    /** One of Kotlin's decisions (st, verdict, ticketIssued, counted, cancels, stops, plan, error). */
    fun note(key: String, value: Any?) = quietly {
        // a copy, made inside the guard: what Kotlin goes on to do with its own object can't change the record
        current.get()?.notes?.put(key, if (value is JSONObject) JSONObject(value.toString()) else value ?: JSONObject.NULL)
    }
    fun add(key: String, value: JSONObject) = quietly {
        val n = current.get()?.notes ?: return@quietly
        (n.optJSONArray(key) ?: JSONArray().also { n.put(key, it) }).put(value)
    }
    fun clock(day: String, minuteOfDay: Int, isoDay: Int, now: Long) = quietly {
        current.get()?.clock = JSONObject().put("day", day).put("minuteOfDay", minuteOfDay).put("isoDay", isoDay).put("now", now)
    }
    fun now(now: Long) = quietly { current.get()?.let { it.clock = JSONObject(it.clock.toString()).put("now", now) } }
    fun tag(tag: String) = quietly { current.get()?.tag = tag }
    /** What takeTicket found for the approval id the run came with. */
    fun ticket(found: Boolean, kind: String, accountId: String, payload: JSONObject?, expires: Long, now: Long) = quietly {
        current.get()?.ticket = JSONObject().put("found", found).put("kind", kind).put("accountId", accountId)
            .put("payload", JSONObject((payload ?: JSONObject()).toString())).put("expires", expires).put("now", now)
    }
    fun verdict(v: TradeRules.Verdict) = quietly { note("verdict", if (!v.ok) JSONObject().put("codes", JSONArray(v.reasons.map { it.code })).put("texts", JSONArray(v.reasons.map { it.text })).put("ok", false)
        else JSONObject().put("ok", true).put("order", v.order).put("needsApproval", v.needsApproval).put("coveredByPlan", v.coveredByPlan)
            .put("coveredByLimits", v.coveredByLimits).put("estUsd", v.estUsd.takeIf { it.isFinite() } ?: JSONObject.NULL)
            .put("worstCaseUsd", v.worstCaseUsd?.takeIf { it.isFinite() } ?: JSONObject.NULL).put("summary", v.summary)) }

    /** This run isn't recorded after all: the phone itself stopped it (a count that couldn't be saved, a stop pressed meanwhile). */
    fun skip() = current.set(null)

    /** The run ended with [res] ([hadTicket]: it came with an approval id). Everything after this is off the run's thread. */
    fun end(res: Trading.Res, hadTicket: Boolean) {
        val s = current.get() ?: return
        current.set(null)
        try { worker.execute { quietly { compare(s.ctx, record(s, res, hadTicket)) } } } catch (_: Throwable) { failed() }
    }

    private fun record(s: Session, res: Trading.Res, hadTicket: Boolean): String {
        val r = JSONObject().put("v", 1).put("tool", s.tool).put("args", s.args).put("prepare", s.prepare).put("pre", s.pre).put("clock", s.clock)
            .put("tag", s.tag).put("legs", s.legs).put("ticket", if (hadTicket) s.ticket ?: JSONObject().put("found", false) else JSONObject.NULL)
            .put("kotlin", JSONObject().put("notes", s.notes).put("res", JSONObject().put("out", res.out ?: JSONObject.NULL)
                .put("need", res.need ?: JSONObject.NULL).put("ticket", res.ticket != null).put("title", res.title).put("button", res.button)))
        // no request header is ever recorded, but an exchange could echo a key in an error: masked everywhere alike, so
        // both sides still read the same words. (If this fails there is no record: never an unmasked one.)
        val hide = s.secrets.flatMap { it() }.filter { it.length >= 8 }.distinct().sortedByDescending { it.length }
        return (mask(r, hide) as JSONObject).toString()
    }
    private fun mask(v: Any?, hide: List<String>): Any? = when (v) {
        is String -> hide.fold(if (v.length < 60_000) KeyEcho.mask(v, hide) else v) { t, k -> t.replace(k, KeyEcho.MASK).replace(k.replace("/", "\\/"), KeyEcho.MASK) }   // as the chat shows it (P3-R20), so both engines read the same words; a long answer (a list of markets) stays whole
        is JSONObject -> JSONObject().also { o -> v.keys().forEach { k -> o.put(k, mask(v.opt(k), hide)) } }
        is JSONArray -> JSONArray().also { a -> for (i in 0 until v.length()) a.put(mask(v.opt(i), hide)) }
        else -> v
    }

    /** Tests only: sees each record exactly as the core gets it. */
    @Volatile internal var tap: ((String) -> Unit)? = null

    private fun compare(ctx: Context, record: String) {
        tap?.invoke(record)
        val report = if (RustCore.enabled) try { JSONObject(com.anjy.atlas.rust.tradeShadow(record)) } catch (t: Throwable) { RustCore.fellBack("trade.shadow", t); null } else null
        count(ctx) { c ->
            fun inc(k: String) { c.put(k, c.optInt(k) + 1) }
            when {
                report == null -> inc("unavailable")
                report.has("rejected") -> inc("rejected")
                !report.optBoolean("compared") -> {}
                !report.optBoolean("matched") -> inc("mismatched")
                // saved keys couldn't be unlocked, so nothing was decided: neither agreement nor a difference
                report.optString("refusal") == "keys_locked" -> inc("keysLocked")
                else -> inc("matched")
            }
        }
        val dir = countsFile(ctx).parentFile!!
        if (report != null && (report.has("rejected") || report.optJSONArray("mismatches")?.length() ?: 0 > 0)) {
            val log = File(dir, "trading-shadow.jsonl")
            if (log.exists() && log.length() > LOG_CAP) log.writeText(log.readLines().takeLast(200).joinToString("\n", postfix = "\n"))
            log.appendText(report.put("at", java.time.Instant.now().toString()).toString() + "\n")
        }
    }

    private fun countsFile(ctx: Context) = File(File(File(ctx.filesDir, "bot"), "Trading"), "trading-shadow.json")
    /** Changes the kept counts (on the worker only), and adds the recorder's failures since the last time. */
    private fun count(ctx: Context, change: (JSONObject) -> Unit) {
        val f = countsFile(ctx).apply { parentFile?.mkdirs() }
        val c = try { JSONObject(f.readText()) } catch (_: Exception) { JSONObject().put("since", System.currentTimeMillis()) }
        change(c)
        val more = unsavedFailures.getAndSet(0)
        c.put("recorderFailures", c.optInt("recorderFailures") + more)
        try { f.writeText(c.toString()) } catch (e: Exception) { unsavedFailures.addAndGet(more); throw e }
    }

    /** One line for Health: how the shadow has gone since it started. */
    fun status(ctx: Context): String = try {
        line(JSONObject(countsFile(ctx).readText()))
    } catch (_: Exception) { "Trading shadow: nothing compared yet" }
    /** "Refused" would read like a refused order: a record the core couldn't use is one that couldn't be checked. */
    internal fun line(c: JSONObject) = "Trading shadow: ${c.optInt("matched")} matched, ${c.optInt("mismatched")} differed, ${c.optInt("rejected")} couldn't be checked, " +
        "${c.optInt("unavailable")} without the core, ${c.optInt("keysLocked")} with the keys locked, ${c.optInt("recorderFailures")} recording problems"
}
