package com.anjy.atlas

import org.json.JSONArray
import org.json.JSONObject
import java.math.BigDecimal
import java.math.RoundingMode
import java.util.Locale
import kotlin.math.abs
import kotlin.math.floor
import kotlin.math.max
import kotlin.math.roundToLong

/**
 * Atlas trading: the risk engine on the phone. Pure (no Android, no network) and held to the PC's answers
 * (desktop/traderules.js) by tools/trade-fixtures.json — see TradeRulesTest.
 *
 * Every order passes [check] in [Trading] right before it would be sent; an order it refuses never reaches the broker.
 * The model can't change the limits, can't lift the stop switch and can't approve a LIVE order: only the user can.
 */
object TradeRules {
    data class Limits(
        val maxOrderUsd: Double, val maxContracts: Double, val maxDailyLossUsd: Double, val maxOpenPositions: Int,
        val maxOrdersPerDay: Int, val symbols: List<String>, val hours: Hours?, val allowDerivatives: Boolean,
    ) {
        fun toJson(): JSONObject = JSONObject().put("maxOrderUsd", maxOrderUsd).put("maxContracts", maxContracts)
            .put("maxDailyLossUsd", maxDailyLossUsd).put("maxOpenPositions", maxOpenPositions).put("maxOrdersPerDay", maxOrdersPerDay)
            .put("symbols", JSONArray(symbols)).put("hours", hours?.toJson() ?: JSONObject.NULL).put("allowDerivatives", allowDerivatives)
    }
    data class Hours(val start: String, val end: String, val days: List<Int>) {
        fun toJson(): JSONObject = JSONObject().put("start", start).put("end", end).put("days", JSONArray(days))
        companion object {
            fun from(o: JSONObject?): Hours? = o?.let { h ->
                Hours(h.optString("start"), h.optString("end"), h.optJSONArray("days")?.let { a -> (0 until a.length()).map { a.getInt(it) } } ?: emptyList())
            }
        }
    }

    val DEFAULT = Limits(50.0, 1.0, 25.0, 2, 2, emptyList(), null, false)
    val PAPER = DEFAULT.copy(maxOrderUsd = 1000.0, maxContracts = 2.0, maxDailyLossUsd = 1000.0, maxOpenPositions = 5, maxOrdersPerDay = 20)

    fun limitsFor(account: JSONObject): Limits {
        val base = if (account.optString("mode") == "live") DEFAULT else PAPER
        val l = account.optJSONObject("limits") ?: return base
        fun d(k: String, v: Double) = if (l.has(k) && !l.isNull(k)) l.optDouble(k, v) else v
        fun i(k: String, v: Int) = if (l.has(k) && !l.isNull(k)) l.optInt(k, v) else v
        return Limits(
            d("maxOrderUsd", base.maxOrderUsd), d("maxContracts", base.maxContracts), d("maxDailyLossUsd", base.maxDailyLossUsd),
            i("maxOpenPositions", base.maxOpenPositions), i("maxOrdersPerDay", base.maxOrdersPerDay),
            l.optJSONArray("symbols")?.let { a -> (0 until a.length()).map { a.getString(it) } } ?: base.symbols,
            if (l.has("hours")) Hours.from(l.optJSONObject("hours")) else base.hours,
            if (l.has("allowDerivatives")) l.optBoolean("allowDerivatives") else base.allowDerivatives,
        )
    }

    // ---------------------------------------------------------------- numbers from a broker or the AI
    //
    // Every number that sizes, prices, counts or limits an order is read here, the same way on the PC and in the Rust core
    // (tools/trade-number-fixtures.json), and must be finite and sensible; otherwise the order is refused in plain words (R26).

    private val NUMBER = Regex(" *[+-]?([0-9]+(\\.[0-9]*)?|\\.[0-9]+)([eE][+-]?[0-9]+)? *")
    /** A JSON number, or a plain decimal as text ("0.5", "-3", "1e-8"). Anything else is NaN: "1,000", "0x10", "1e309", "NaN", true, a list. */
    fun numberOf(v: Any?): Double {
        val x = when (v) { is Number -> v.toDouble(); is String -> if (NUMBER.matches(v)) v.trim(' ').toDouble() else Double.NaN; else -> Double.NaN }
        return if (x.isFinite()) x else Double.NaN
    }
    private fun numberOf(o: JSONObject, k: String) = numberOf(o.opt(k))
    /** Something is there: not missing, null or "". */
    fun given(v: Any?) = v != null && v != JSONObject.NULL && v != ""
    private const val NUMBER_MAX = 1e15
    private const val NUMBER_MIN = 1e-12
    /** An amount that may be 0 or a debt, but not absurd (NaN: false). */
    fun sane(x: Double) = abs(x) <= NUMBER_MAX
    /** A price, size, step, point value or limit (NaN: false). */
    fun usable(x: Double) = x >= NUMBER_MIN && x <= NUMBER_MAX
    /** A limit inside a plan or pre-approval: NaN (which nothing is ever inside) unless it's a real one. */
    private fun limitOf(o: JSONObject, k: String) = numberOf(o, k).let { if (usable(it)) it else Double.NaN }
    /** The most steps a size or price may be: up to here (steps × step) is exact to its last decimal, on every device. */
    private const val STEPS_MAX = 1e13

    // ---------------------------------------------------------------- exact decimals (prices and sizes as strings)

    /** The decimals a step is written with ("0.001" → 3, "5e-7" → 7). */
    fun decimalsOf(step: String): Int {
        val m = STEP.matchEntire(step) ?: return 0
        val exp = m.groupValues[2].let { if (it.isEmpty()) 0.0 else it.toDouble() }
        return (m.groupValues[1].length - exp).coerceIn(0.0, 1e6).toInt()
    }
    private val STEP = Regex(" *\\+?[0-9]*\\.?([0-9]*)(?:[eE]([+-]?[0-9]+))? *")
    private fun stepStr(step: Any?): String = when (step) { is String -> step; is Number -> BigDecimal(step.toString()).stripTrailingZeros().toPlainString(); else -> step.toString() }

    /** value rounded DOWN to a multiple of step (sizes: never more than asked), as a plain decimal string. Same as the PC. */
    fun floorTo(value: Double, step: Any?): String? {
        val s = stepStr(step); val st = numberOf(s)
        if (!usable(st) || !sane(value) || decimalsOf(s) > 100) return null
        val n = floor(value / st + 1e-9).also { if (abs(it) > STEPS_MAX) return null }.toLong()
        return BigDecimal(s.trim(' ')).multiply(BigDecimal(n)).setScale(decimalsOf(s), RoundingMode.HALF_UP).toPlainString()
    }
    /** value rounded to the NEAREST multiple of step (prices), as a plain decimal string. Same as the PC (Math.round). */
    fun roundTo(value: Double, step: Any?): String? {
        val s = stepStr(step); val st = numberOf(s)
        if (!usable(st) || !sane(value) || decimalsOf(s) > 100) return null
        val n = Math.floor(value / st + 0.5).also { if (abs(it) > STEPS_MAX) return null }.toLong()   // Math.round in JS: halves go up
        return BigDecimal(s.trim(' ')).multiply(BigDecimal(n)).setScale(decimalsOf(s), RoundingMode.HALF_UP).toPlainString()
    }
    fun money(x: Double): String = RustCore.rule("trade.money", RustCore.args("x" to x), { RustCore.str(it)!! }) { moneyKt(x) }
    internal fun moneyKt(x: Double): String = if (!x.isFinite()) "an unknown amount" else "$" + String.format(Locale.US, "%,.2f", (x * 100).roundToLong() / 100.0)

    // ---------------------------------------------------------------- time

    private fun minutesOf(hhmm: String?): Int? = Regex("^(\\d{1,2}):(\\d{2})$").find(hhmm?.trim().orEmpty())?.let { it.groupValues[1].toInt() * 60 + it.groupValues[2].toInt() }
    /** Is local time (minute of day, ISO weekday 1..7) inside the trading hours? Windows that cross midnight work too. */
    private val QUOTES = setOf("USDT", "USDC", "USD", "BUSD", "FDUSD", "TUSD", "DAI", "EUR", "BTC")
    private val MONTH = Regex("^[FGHJKMNQUVXZ]\\d{1,2}$")
    /**
     * Whether [sym] is covered by an allowed-list entry: the same symbol, the entry plus a quote currency (BTC → BTCUSDT),
     * or a futures month of it (NQ → NQZ6). A bare prefix isn't enough: "ETH" must not let ETHFIUSDT through. Same as the PC.
     */
    fun symbolAllowed(sym: String, entry: String): Boolean =
        RustCore.rule("trade.symbol", RustCore.args("sym" to sym, "entry" to entry), { RustCore.bool(it) }) { symbolAllowedKt(sym, entry) }
    /** The Kotlin copy (the fallback, and RustCoreTest's comparison), until phase 8 of the rewrite. */
    internal fun symbolAllowedKt(sym: String, entry: String): Boolean {
        val s = sym.trim().uppercase(); val e = entry.trim().uppercase()
        if (e.isEmpty() || !s.startsWith(e)) return false
        val rest = s.substring(e.length)
        return rest.isEmpty() || rest in QUOTES || MONTH.matches(rest)
    }

    fun inHours(h: Hours?, minuteOfDay: Int, isoDay: Int): Boolean {
        if (h == null) return true
        if (h.days.isNotEmpty() && isoDay !in h.days) return false
        val s = minutesOf(h.start) ?: return true; val e = minutesOf(h.end) ?: return true
        return if (s <= e) minuteOfDay in s until e else minuteOfDay >= s || minuteOfDay < e
    }
    fun lossToday(dayStartEquity: Double?, equity: Double?): Double = if (dayStartEquity == null || equity == null) 0.0 else max(0.0, dayStartEquity - equity)

    // ---------------------------------------------------------------- the check

    class Reason(val code: String, val text: String)
    class Verdict(val ok: Boolean, val reasons: List<Reason> = emptyList(), val order: JSONObject? = null, val needsApproval: Boolean = false,
                  val coveredByPlan: Boolean = false, val estUsd: Double = 0.0, val worstCaseUsd: Double? = null, val summary: String = "",
                  /** Inside the user's pre-approved LIVE limits (Me → Trading), so no tap is needed. */
                  val coveredByLimits: Boolean = false)

    /** An amount of money that was read and can be right, or null. */
    private fun money(o: JSONObject, k: String): Double? = numberOf(o, k).takeIf { sane(it) }

    /**
     * order:   { symbol, side, qty?, notional?, type, limit?, stop?, stopLoss?, takeProfit?, closing? }
     * inst:    { tickSize, qtyStep, minQty, minNotional, pointValue, integerQty, futures }
     * market:  { bid, ask, last }
     * account: { id, name, broker, mode: paper|live, limits }
     * state:   { killed, dayStartEquity, equity, ordersToday, openSymbols, minuteOfDay, isoDay, now }
     * plan:    the user's confirmed plan for this account, or null
     */
    fun check(order: JSONObject, inst: JSONObject, market: JSONObject, account: JSONObject, state: JSONObject, plan: JSONObject?): Verdict =
        RustCore.rule("trade.check", RustCore.args("order" to order, "inst" to inst, "market" to market, "account" to account, "state" to state, "plan" to plan),
            { verdictOf(JSONObject(it)) }) { checkKt(order, inst, market, account, state, plan) }

    /** The core's answer (traderules.js's shape) as a Verdict. */
    fun verdictOf(o: JSONObject): Verdict {
        if (!o.getBoolean("ok")) {
            val a = o.getJSONArray("reasons")
            return Verdict(false, List(a.length()) { a.getJSONObject(it).let { r -> Reason(r.getString("code"), r.getString("text")) } })
        }
        return Verdict(true, emptyList(), o.getJSONObject("order"), o.getBoolean("needsApproval"), o.getBoolean("coveredByPlan"),
            if (o.isNull("estUsd")) Double.NaN else o.getDouble("estUsd"), if (o.isNull("worstCaseUsd")) null else o.getDouble("worstCaseUsd"),
            o.getString("summary"), o.getBoolean("coveredByLimits"))
    }

    /** The Kotlin copy (the fallback, and RustCoreTest's comparison), until phase 8 of the rewrite. */
    // What the risk engine relies on must be a real number, finite and above 0: a point value or an account limit that
    // isn't one refuses the order instead of switching that check off (traderules.js and the core: the same rule)
    private fun positive(v: Any?): Double? = (v as? Number)?.toDouble()?.takeIf { usable(it) }
    /** What he sees when a position can't be closed from here, and what he can do: he must never be left thinking it's closed. */
    private const val CLOSE_YOURSELF = "Nothing was sent, so the position is still open. Try again in a moment; if it stays like this, close it in your broker's own app."
    /** The account limits an opening order is checked against that aren't readable numbers (their names). */
    private fun badLimits(account: JSONObject, futures: Boolean): List<String> {
        val raw = account.optJSONObject("limits") ?: return emptyList()   // a limit not set is the default
        return listOf(if (futures) "maxContracts" else "maxOrderUsd", "maxOpenPositions", "maxOrdersPerDay", "maxDailyLossUsd")
            .filter { raw.has(it) && positive(raw.opt(it)) == null }
    }

    internal fun checkKt(order: JSONObject, inst: JSONObject, market: JSONObject, account: JSONObject, state: JSONObject, plan: JSONObject?): Verdict {
        val l = limitsFor(account); val live = account.optString("mode") == "live"
        val reasons = mutableListOf<Reason>(); fun no(c: String, t: String) { reasons.add(Reason(c, t)) }
        val side = order.optString("side").lowercase()
        val type = order.optString("type").ifEmpty { "market" }.lowercase()
        val sym = order.optString("symbol").uppercase()
        val closing = order.optBoolean("closing", false)
        val futures = inst.optBoolean("futures", false)
        val pvRaw = inst.opt("pointValue")
        val pv = if (pvRaw == null || pvRaw == JSONObject.NULL) 1.0 else positive(pvRaw) ?: Double.NaN   // none: spot (1)

        if (side != "buy" && side != "sell") no("side", "Say buy or sell.")
        if (type !in listOf("market", "limit", "stop")) no("type", "The order type must be market, limit or stop.")
        if (state.optBoolean("killed") && !closing) no("killed", "Trading is stopped (the stop switch is on). Only the user can turn it back on, in Me → Trading.")
        if (live && futures && !l.allowDerivatives && !closing) no("derivatives_off", "This is a LIVE futures account and futures trading is off for it. The user can turn it on in Me → Trading.")
        if (!closing && l.symbols.isNotEmpty() && l.symbols.none { symbolAllowedKt(sym, it) }) no("symbol", "$sym isn't on this account's allowed list (${l.symbols.joinToString(", ")}).")
        if (!closing && !inHours(l.hours, state.optInt("minuteOfDay"), state.optInt("isoDay"))) no("hours", "It's outside the trading hours set for this account (${l.hours?.start}–${l.hours?.end}).")
        if (!closing && !(pv > 0)) no("bad_instrument", "This instrument's point value (its contract size) isn't a readable number, so the order can't be sized or checked.")

        val first = if (side == "buy") market.opt("ask") else market.opt("bid")   // none (or 0): the last price; one that can't be read is never replaced
        var ref = when (type) {
            "limit" -> numberOf(order, "limit")
            "stop" -> numberOf(order, "stop")
            else -> if (given(first) && numberOf(first) != 0.0) numberOf(first) else numberOf(market, "last")
        }
        if (type == "limit" && !usable(ref)) no("price_needed", "A limit order needs a limit price.")
        if (type == "stop" && !usable(ref)) no("price_needed", "A stop order needs a stop price.")
        // (closing at market needs no price: it goes through without a value shown, and a LIVE one still asks)
        if (reasons.none { it.code == "price_needed" } && !usable(ref) && !(closing && type == "market")) no("no_price", "There's no current price for this symbol, so the order can't be sized or checked.")
        if (reasons.isNotEmpty()) return Verdict(false, reasons)

        if (!usable(ref)) ref = Double.NaN   // (closing at market: its value is shown as unknown)
        val qty = if (given(order.opt("qty"))) numberOf(order, "qty") else if (given(order.opt("notional")) && !futures) numberOf(order, "notional") / ref else Double.NaN
        if (closing && qty >= 0 && qty < NUMBER_MIN) { no("nothing_free", "There's nothing of $sym free to close: it may all be held by your open orders. Cancel those first, then close it."); return Verdict(false, reasons) }
        if (closing && !usable(qty)) { no("bad_holding", "The size of your $sym position can't be read, or can't be right. $CLOSE_YOURSELF"); return Verdict(false, reasons) }
        if (!usable(qty)) { no("size", if (futures) "Say how many contracts." else "Say how much: a quantity, or an amount in dollars."); return Verdict(false, reasons) }
        val step: Any = if (futures || inst.optBoolean("integerQty")) "1" else inst.opt("qtyStep") ?: ""
        val q = floorTo(qty, step)
        if (q == null) {   // the lot size can't be read, or the size is more lots than can be counted exactly
            if (closing) no("bad_holding", "The size of your $sym position, or its lot size, can't be right. $CLOSE_YOURSELF")
            else if (!usable(numberOf(step))) no("bad_instrument", "This instrument's lot size isn't a readable number, so the order can't be sized.")
            else no("size", "That size can't be right, so nothing was sent.")
            return Verdict(false, reasons)
        }
        val qn = q.toDouble()
        val estUsd = qn * ref * pv
        fun least(k: String) = if (given(inst.opt(k))) money(inst, k) ?: Double.NaN else 0.0
        val minQty = least("minQty"); val minNotional = if (futures) 0.0 else least("minNotional")
        // (closing: a smallest size that can't be read is left to the broker, so it never keeps him in a position)
        if (!closing && !(minQty >= 0 && minNotional >= 0)) no("bad_instrument", "This instrument's smallest order isn't a readable number, so the order can't be checked.")
        else if (!(qn > 0) || qn < minQty - 1e-12) no("too_small", "That's below the smallest order for $sym (${inst.optString("minQty").ifEmpty { step.toString() }}).")
        else if (estUsd < minNotional - 1e-9) no("too_small", "That's below the smallest order value for $sym (${money(minNotional)}).")
        else if (!closing && !usable(estUsd)) no("unknown_size", "The order's value can't be worked out, so it can't be checked against this account's limits.")
        val tick = inst.opt("tickSize")
        // a price that was asked for and can't be read refuses the order: it must never go out without its stop loss or its limit
        fun px(wanted: Boolean, k: String, what: String): String? {
            if (!wanted) return null
            val x = numberOf(order, k)
            val p = if (usable(x)) roundTo(x, tick)?.takeIf { usable(it.toDouble()) } else null
            if (p != null) return p
            if (usable(x) && !usable(numberOf(tick))) { if (reasons.none { it.code == "bad_instrument" }) no("bad_instrument", "This instrument's price step isn't a readable number, so the order's prices can't be set.") }
            else no("bad_price", "The $what isn't a price that can be used, so nothing was sent.")
            return null
        }
        val price = px(type == "limit", "limit", "limit price")
        val stopPx = px(type == "stop", "stop", "stop price")
        val sl = px(given(order.opt("stopLoss")), "stopLoss", "stop loss")
        val tp = px(given(order.opt("takeProfit")), "takeProfit", "take profit")
        val refShown = if (ref.isNaN()) "unknown" else BigDecimal(ref.toString()).stripTrailingZeros().toPlainString()
        if (sl != null && ((side == "buy" && sl.toDouble() >= ref) || (side == "sell" && sl.toDouble() <= ref))) no("stop_side", "The stop loss ($sl) is on the wrong side of the price ($refShown).")
        if (tp != null && ((side == "buy" && tp.toDouble() <= ref) || (side == "sell" && tp.toDouble() >= ref))) no("tp_side", "The take profit ($tp) is on the wrong side of the price ($refShown).")
        // Bybit spot takes a stop loss / take profit only with a limit order (its docs): on a market order it would not protect anything
        if (inst.optBoolean("tpslLimitOnly") && type != "limit" && (sl != null || tp != null)) no("tpsl_needs_limit", "On $sym a stop loss or take profit only goes with a limit order. Use a limit order, or leave them out.")

        // worst case. With a stop: the distance to it. Spot bought with no stop: to zero (shown; the size limit bounds it). Futures, no stop: no cap.
        var worst: Double? = null
        if (sl != null) worst = abs(ref - sl.toDouble()) * qn * pv
        else if (!futures && side == "buy") worst = estUsd
        val stopRisk = if (sl != null) worst else null
        val bad = if (closing) emptyList() else badLimits(account, futures)
        if (bad.isNotEmpty()) no("bad_limits", "This account's limits can't be read (${bad.joinToString(", ")}), so the order can't be checked. The user can set them again in Me → Trading.")
        else if (!closing) {
            if (futures && qn > l.maxContracts) no("contracts", "That's ${fmt(qn)} contracts; this account allows at most ${fmt(l.maxContracts)} per order.")
            if (!futures && estUsd > l.maxOrderUsd + 1e-9) no("order_size", "That's about ${money(estUsd)}; this account allows at most ${money(l.maxOrderUsd)} per order.")
            if (live && futures && sl == null) no("needs_stop", "A LIVE futures order needs a stop loss, so the most it can lose is known.")
            val open = state.optJSONArray("openSymbols")?.let { a -> (0 until a.length()).map { a.getString(it).uppercase() } } ?: emptyList()
            if (sym !in open && open.size >= l.maxOpenPositions) no("positions", "There are already ${open.size} open positions; this account allows ${l.maxOpenPositions}.")
            val today = if (given(state.opt("ordersToday"))) numberOf(state, "ordersToday") else 0.0
            if (!(today >= 0 && today < l.maxOrdersPerDay)) no("orders_today", "That would be more than ${l.maxOrdersPerDay} trades today, the daily limit for this account.")
            // LIVE: an equity that couldn't be read would make today's loss look like 0, so the loss limit would never stop it
            // (PAPER may go without one, but not with one that can't be right)
            val lost = lossToday(money(state, "dayStartEquity"), money(state, "equity"))
            fun unread(k: String) = (live || given(state.opt(k))) && money(state, k) == null
            if (unread("dayStartEquity") || unread("equity")) no("no_equity", "Couldn't read this account's equity, so today's loss can't be checked against the daily limit. Try again in a moment.")
            else if (lost >= l.maxDailyLossUsd - 1e-9) no("daily_loss", "Today's loss is ${money(lost)}, at the daily limit of ${money(l.maxDailyLossUsd)}. No new trades until tomorrow.")
            else if (stopRisk != null && lost + stopRisk > l.maxDailyLossUsd + 1e-9) no("risk_exceeds", "If this goes wrong it could lose ${money(stopRisk)}; with ${money(lost)} lost today that passes the daily limit of ${money(l.maxDailyLossUsd)}. Use a smaller size or a tighter stop.")
        }
        if (reasons.isNotEmpty()) return Verdict(false, reasons)

        val norm = JSONObject().put("symbol", sym).put("side", side).put("type", type).put("qty", q)
            .put("price", price ?: JSONObject.NULL).put("stop", stopPx ?: JSONObject.NULL).put("stopLoss", sl ?: JSONObject.NULL)
            .put("takeProfit", tp ?: JSONObject.NULL).put("closing", closing)
        val byPlan = live && planCovers(plan, account, norm, estUsd, futures, state)
        val byLimits = live && !byPlan && standingCovers(state.optJSONObject("standing"), account, norm, estUsd, worst, futures, state)
        return Verdict(true, emptyList(), norm, live && !byPlan && !byLimits, byPlan, estUsd, worst, summary(account, norm, estUsd, worst, futures), byLimits)
    }

    /**
     * The user's pre-approved LIVE limits (set only by their own tap in Me → Trading, never by the model): orders inside
     * them go without a tap. They need an expiry and a list of instruments, and the worst case must be known. Same as the PC.
     */
    fun standingCovers(s: JSONObject?, account: JSONObject, o: JSONObject, estUsd: Double, worst: Double?, futures: Boolean, state: JSONObject): Boolean {
        if (s == null || !s.optBoolean("enabled") || s.optString("accountId") != account.optString("id")) return false
        if (!usable(estUsd)) return false   // a value that can't be worked out is never pre-approved
        val exp = numberOf(s, "expiresAt")
        if (!(exp > 0) || !(numberOf(state, "now") <= exp)) return false
        val syms = s.optJSONArray("symbols")?.let { a -> (0 until a.length()).map { a.optString(it).uppercase() }.filter { it.isNotBlank() } } ?: emptyList()
        val sym = o.optString("symbol")
        if (syms.isEmpty() || syms.none { symbolAllowedKt(sym, it) }) return false
        if (o.optBoolean("closing")) return true   // closing or reducing on an allowed instrument only lowers the risk
        val sizeOk = if (futures) numberOf(o, "qty") <= limitOf(s, "maxContracts") else estUsd <= limitOf(s, "maxOrderUsd") + 1e-9
        if (!sizeOk || worst == null) return false   // a loss with no cap is never pre-approved
        val lost = lossToday(money(state, "dayStartEquity"), money(state, "equity"))
        return lost + worst <= limitOf(s, "maxDailyLossUsd") + 1e-9
    }

    private fun fmt(x: Double): String = BigDecimal(x.toString()).stripTrailingZeros().toPlainString()

    /** The user confirmed a plan: LIVE orders inside it don't ask again (they still pass every account limit). */
    fun planCovers(plan: JSONObject?, account: JSONObject, o: JSONObject, estUsd: Double, futures: Boolean, state: JSONObject): Boolean {
        if (plan == null || plan.optString("accountId") != account.optString("id") || !plan.optBoolean("confirmed")) return false
        if (!usable(estUsd)) return false   // nor covered by a plan
        // (what can't be read in a plan never covers anything: each test asks "is it inside?", which NaN never is)
        val exp = numberOf(plan, "expiresAt")
        if (given(state.opt("now")) && given(plan.opt("expiresAt")) && exp != 0.0 && !(numberOf(state, "now") <= exp)) return false
        val used = if (given(plan.opt("used"))) numberOf(plan, "used") else 0.0
        if (!(used >= 0 && used < limitOf(plan, "maxOrders"))) return false
        val sym = o.optString("symbol")
        plan.optJSONArray("symbols")?.let { a -> val list = (0 until a.length()).map { a.getString(it).uppercase() }; if (list.isNotEmpty() && list.none { symbolAllowedKt(sym, it) }) return false }
        plan.optJSONArray("sides")?.let { a -> val list = (0 until a.length()).map { a.getString(it) }; if (list.isNotEmpty() && o.optString("side") !in list) return false }
        return if (futures) numberOf(o, "qty") <= limitOf(plan, "maxContracts") else estUsd <= limitOf(plan, "maxOrderUsd") + 1e-9
    }

    private val PLAIN = Regex("[0-9]+(\\.[0-9]+)?")
    /** The last look before a checked order goes to a broker: every number in it is a plain decimal above 0. */
    fun sendable(o: JSONObject): Boolean {
        fun ok(v: Any?) = v is String && PLAIN.matches(v) && usable(v.toDouble())
        fun part(k: String, must: Boolean) = if (!o.has(k) || o.isNull(k)) !must else ok(o.opt(k))
        val type = o.optString("type")
        return part("qty", true) && part("price", type == "limit") && part("stop", type == "stop") && part("stopLoss", false) && part("takeProfit", false) &&
            ((o.isNull("stopLoss") && o.isNull("takeProfit")) || usable(numberOf(o, "refPrice")))
    }

    fun summary(account: JSONObject, o: JSONObject, estUsd: Double, worst: Double?, futures: Boolean): String {
        val mode = if (account.optString("mode") == "live") "LIVE" else "PAPER"
        val qty = o.optString("qty")
        val what = "${o.optString("side").uppercase()} $qty${if (futures) (if (qty.toDouble() == 1.0) " contract" else " contracts") else ""} ${o.optString("symbol")}"
        val at = when (o.optString("type")) { "limit" -> "limit ${o.optString("price")}"; "stop" -> "stop ${o.optString("stop")}"; else -> "at market" }
        val parts = mutableListOf("$mode · ${account.optString("name")}: $what $at (about ${if (futures) money(estUsd) + " of contract value" else money(estUsd)}).")
        if (!o.isNull("stopLoss")) parts.add("Stop loss ${o.optString("stopLoss")}.")
        if (!o.isNull("takeProfit")) parts.add("Take profit ${o.optString("takeProfit")}.")
        parts.add(when {
            o.optBoolean("closing") -> "This closes or reduces a position."
            worst == null -> "Worst case: no stop, so the loss isn't capped."
            !o.isNull("stopLoss") -> "Worst case: about ${money(worst)} lost if the stop is hit (more if the price jumps past it)."
            else -> "Worst case: the whole ${money(worst)} if the price went to zero; there's no stop."
        })
        return parts.joinToString(" ")
    }

    // ---------------------------------------------------------------- the stop switch across devices (sync kind "tradestop")
    //
    // A stop on one device stops trading on the other too; turning trading back on is only ever done on the device itself
    // (the user's own tap there). Each device shares its own record { killed, stop, updatedAt }: [stop] is the id of the
    // latest stop it made or took in. A device takes in another's stop while that one is still on, unless it has already had
    // that stop (and maybe lifted it here). A record never lifts a stop. Same as traderules.js (trade-fixtures.json: stopSync).

    private const val STOPS_KEPT = 20
    /** The id of the stop this device is under or last had ("" for none). A stop from before 0.11.4 has no id: only while it's on. */
    fun stopIdOf(state: JSONObject): String {
        val id = state.opt("stopId"); if (id is String && id.isNotEmpty()) return id
        return if (state.optBoolean("killed")) "legacy-${state.optLong("killedAt")}" else ""
    }
    /** This device's record for the other device, or null (never stopped here: nothing to say). */
    fun stopRecord(state: JSONObject): JSONObject? =
        RustCore.rule("trade.stop", RustCore.args("state" to state, "rec" to null), { JSONObject(it).optJSONObject("record") }) { stopRecordKt(state) }
    internal fun stopRecordKt(state: JSONObject): JSONObject? {
        val stop = stopIdOf(state); if (stop.isEmpty()) return null
        val killed = state.optBoolean("killed"); val k = state.optLong("killedAt"); val r = state.optLong("resumedAt")
        return JSONObject().put("killed", killed).put("stop", stop).put("updatedAt", if (killed) k else maxOf(k, r))
    }
    /** The stop to take in from the other device's record ([rec]), or null: only a stop that is still on there and is new here. */
    fun stopFromOther(state: JSONObject, rec: JSONObject?): String? =
        RustCore.rule("trade.stop", RustCore.args("state" to state, "rec" to rec), { JSONObject(it).let { o -> if (o.isNull("fromOther")) null else o.getString("fromOther") } }) {
            stopFromOtherKt(state, rec)
        }
    /** The Kotlin copy (the fallback, and RustCoreTest's comparison), until phase 8 of the rewrite. */
    internal fun stopFromOtherKt(state: JSONObject, rec: JSONObject?): String? {
        if (rec == null || rec.opt("killed") != true) return null
        val raw = rec.opt("stop") as? String ?: return null
        val stop = raw.trim().take(100); if (stop.isEmpty()) return null
        if (stop == stopIdOf(state)) return null
        val seen = state.optJSONArray("stops"); if (seen != null && (0 until seen.length()).any { seen.opt(it) == stop }) return null
        return stop
    }
    /** The stops this device has had, with [id] added (the last few). */
    fun addStop(stops: JSONArray?, id: String): JSONArray =
        RustCore.rule("trade.addStop", RustCore.args("stops" to stops, "id" to id), { JSONArray(it) }) { addStopKt(stops, id) }
    internal fun addStopKt(stops: JSONArray?, id: String): JSONArray {
        val list = (0 until (stops?.length() ?: 0)).mapNotNull { stops!!.opt(it) as? String }.filter { it != id } + id
        return JSONArray(list.takeLast(STOPS_KEPT))
    }

    // ---------------------------------------------------------------- orders that guard an open position

    /**
     * Whether an open order guards an open futures position: in the same contract, on the other side of it (its stop loss or
     * its target). Cancelling it would leave the position without its protection, so the stop switch keeps it and a LIVE
     * cancel refuses it. [positions]: {symbol, size, type: 1 long | 2 short} (spot holdings have no type). Same as the PC.
     *
     * "yes", "no", or "unsure": a futures position is there in that contract, but its size or direction, or the order's side,
     * can't be read, so the order may be its protection. It's kept then too, and he's told (R26): an order left open can be
     * cancelled later, a position that lost its stop loss can't be helped.
     */
    fun guardOf(order: JSONObject?, positions: JSONArray?): String {
        val sym = order?.optString("symbol").orEmpty().trim().uppercase(); val side = order?.optString("side").orEmpty().lowercase()
        if (sym.isEmpty() || positions == null) return "no"
        var unsure = false
        for (i in 0 until positions.length()) {
            val p = positions.optJSONObject(i) ?: continue
            if (p.optString("symbol").trim().uppercase() != sym || !(given(p.opt("type")) || given(p.opt("contractId")))) continue
            val size = numberOf(p, "size"); val t = numberOf(p, "type")
            if (size == 0.0) continue   // read, and closed
            val guard = when (t) { 1.0 -> "sell"; 2.0 -> "buy"; else -> null }; val sided = side == "buy" || side == "sell"
            if (guard != null && sided && side != guard) continue   // on the position's own side: it adds to it
            if (guard != null && sided && sane(size)) return "yes"
            unsure = true
        }
        return if (unsure) "unsure" else "no"
    }
    /** Whether an order must be left alone: it guards a position, or may. */
    fun protectsPosition(order: JSONObject?, positions: JSONArray?): Boolean =
        RustCore.rule("trade.protects", RustCore.args("order" to order, "positions" to positions), { RustCore.bool(it) }) { protectsPositionKt(order, positions) }
    internal fun protectsPositionKt(order: JSONObject?, positions: JSONArray?): Boolean = guardOf(order, positions) != "no"

    // ---------------------------------------------------------------- Bybit request signing (bybit-exchange.github.io/docs/v5/guide)

    /** The string Bybit signs: timestamp + api key + recv window + (query string for GET | JSON body for POST). */
    fun bybitPayload(ts: String, apiKey: String, recvWindow: String, queryOrBody: String): String = ts + apiKey + recvWindow + queryOrBody
    // (stays in Kotlin's javax.crypto: the core has the same HMAC, but the API secret has no business in a JSON string)
    fun hmacHex(key: String, data: String): String {
        val mac = javax.crypto.Mac.getInstance("HmacSHA256").apply { init(javax.crypto.spec.SecretKeySpec(key.toByteArray(Charsets.UTF_8), "HmacSHA256")) }
        return mac.doFinal(data.toByteArray(Charsets.UTF_8)).joinToString("") { "%02x".format(it) }
    }
}
