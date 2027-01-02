package com.anjy.atlas

import org.json.JSONArray
import org.json.JSONObject
import kotlin.math.abs
import kotlin.math.floor
import kotlin.math.round

/**
 * Which futures contract is meant, and what it is worth: the same as rust/crates/atlas-rules/src/futures.rs, and both are asked. A contract counts as worth dollars, or as
 * the one he means, only when both say so (LIVE-R7). The sources of the list: docs/rewrite/futures-dollars.md; the cases: tools/futures-fixtures.json.
 */
object FuturesRules {
    /** "name code-in-the-id dollars-per-point step...": "-" where ProjectX's documentation doesn't give the code. */
    private val CONTRACTS = ("ES EP 50 0.25, MES MES 5 0.25, NQ ENQ 20 0.25, MNQ MNQ 2 0.25, RTY RTY 50 0.1, M2K M2K 5 0.1, EMD EMD 100 0.1, YM - 5 1, MYM - 0.5 1, NKD NKD 5 5, MBT MBT 0.1 5, " +
        "MET GMET 0.1 0.5, 6A DA6 100000 0.00005, M6A M6A 10000 0.0001, 6B BP6 62500 0.0001, M6B M6B 6250 0.0001, 6C CA6 100000 0.00005, 6E EU6 125000 0.00005, " +
        "M6E M6E 12500 0.0001, E7 EEU 62500 0.0001, 6J JY6 12500000 0.0000005, 6S SF6 125000 0.00005, 6M MX6 500000 0.00001, 6N NE6 100000 0.00005, HE HE 400 0.025, " +
        "LE GLE 400 0.025, GF GF 500 0.025, CL - 1000 0.01, MCL - 100 0.01, QM NQM 500 0.025, NG - 10000 0.001, MNG - 1000 0.001, QG NQG 2500 0.005, RB - 42000 0.0001, " +
        "HO - 42000 0.0001, GC - 100 0.1, MGC - 10 0.1, SI - 5000 0.005, SIL - 1000 0.005 0.01, HG - 25000 0.0005, MHG - 2500 0.0005, PL - 50 0.1, ZC - 50 0.25, ZW - 50 0.25, " +
        "ZS - 50 0.25, ZM - 100 0.1, ZL - 600 0.01 0.005, ZT - 2000 0.00390625, ZF - 1000 0.0078125, ZN - 1000 0.015625, TN - 1000 0.015625, ZB - 1000 0.03125, UB - 1000 0.03125, " +
        "SR3 SR3 2500 0.005 0.0025").split(", ").map { it.split(" ") }
    private val THIRTY_SECONDS = "ZT ZF ZN TN ZB UB".split(" ").toSet()
    private val NAMED = Regex("([A-Z0-9]+?)([FGHJKMNQUVXZ])([0-9]{1,2})"); private val CONTRACT_ID = Regex("CON\\.F\\.US\\.([A-Z0-9]+)\\.([FGHJKMNQUVXZ])([0-9]{2})")
    data class Kind(val dollars: Boolean, val thirtySeconds: Boolean)
    /** Is this contract surely worth dollars, and quoted in 32nds? Its name, step, worth of a step, month and id must all be those of one contract on the list. */
    internal fun contractKt(id: String, name: String, tick: Double, value: Double): Kind {
        val i = CONTRACT_ID.matchEntire(id)?.groupValues ?: return Kind(false, false); val n = NAMED.matchEntire(name.uppercase())?.groupValues ?: return Kind(false, false)
        fun near(a: Double, b: Double) = abs(a - b) <= b * 1e-6
        val known = CONTRACTS.any { it[1] == i[1] }
        val fits = CONTRACTS.any { c -> c[0] == n[1] && c.drop(3).any { t -> near(tick, t.toDouble()) && near(value, t.toDouble() * c[2].toDouble()) } && (if (c[1] == "-") !known else c[1] == i[1]) }
        val dollars = fits && i[2] == n[2] && i[3].endsWith(n[3]); return Kind(dollars, dollars && n[1] in THIRTY_SECONDS)
    }
    fun contract(id: String, name: String, tick: Double, value: Double): Kind {
        val own = contractKt(id, name, tick, value)
        val rust = RustCore.rule("trade.contract", RustCore.args("id" to id, "name" to name, "tickSize" to tick, "tickValue" to value), { out -> RustCore.obj(out)!!.let { Kind(it.getBoolean("dollars"), it.getBoolean("thirtySeconds")) } }) { own }
        return Kind(own.dollars && rust.dollars, own.thirtySeconds || rust.thirtySeconds)
    }
    /** Which contract of the prop firm's search he means: its place in [list], or the words for him. SI is never SIL. */
    internal fun pickKt(asked: String, list: List<JSONObject>): Pair<Int?, String> {
        val s = asked.trim().uppercase(); fun name(c: JSONObject) = c.optString("name").uppercase()
        val whole = list.indices.filter { s.isNotEmpty() && name(list[it]) == s }
        val fits = whole.ifEmpty { list.indices.filter { list[it].opt("activeContract") == true && NAMED.matchEntire(name(list[it]))?.groupValues?.get(1) == s } }
        if (fits.isNotEmpty() && fits.map { list[it].optString("id").split(".").getOrElse(3) { "" } }.toSet().size == 1) return fits[0] to ""
        val names = (fits.ifEmpty { list.indices.toList() }).map { list[it] }.filter { it.optString("name").isNotEmpty() }.map { c -> c.optString("name") + c.optString("description").let { if (it.isEmpty()) "" else " ($it)" } }.distinct().take(10)
        return null to if (names.isEmpty()) "No contract called $s found. Try the root (NQ, ES, GC, MNQ) or the full name (NQZ6)." else "$s isn't the name of one contract, so nothing was done. These were found: ${names.joinToString("; ")}. Say which one, by its name."
    }
    fun pick(asked: String, list: List<JSONObject>): Pair<Int?, String> {
        val own = pickKt(asked, list)
        val sent = JSONArray().also { a -> list.forEach { c -> a.put(JSONObject().put("id", c.optString("id")).put("name", c.optString("name")).put("description", c.optString("description")).put("activeContract", c.opt("activeContract") == true)) } }
        val rust = RustCore.rule("trade.pickContract", RustCore.args("asked" to asked, "list" to sent), { out -> RustCore.obj(out)!!.let { o -> (if (o.has("at")) o.getInt("at") else null) to o.optString("error") } }) { own }
        return if (rust == own) own else null to "Atlas can't be sure which contract $asked is, so nothing was done. Say its full name (NQZ6)."
    }
    fun onStep(p: Double, tick: Double) = tick > 0 && abs(p / tick - round(p / tick)) < 1e-6
    private fun plain(x: Double) = java.math.BigDecimal(x).stripTrailingZeros().toPlainString()
    fun notAStep(sym: String, p: Double, tick: String) = "$sym is quoted in 32nds of a point, and ${java.math.BigDecimal(p.toString()).stripTrailingZeros().toPlainString()} isn't one of its prices. Written as a decimal, 110'16 is 110.5. Give the price as a decimal that fits its step of $tick."
    /** A price as Treasuries are quoted: 110.515625 is 110'16.5. */
    private fun quoted(p: Double): String { val n = (p - floor(p)) * 32; return "${plain(floor(p))}'${plain(floor(n)).padStart(2, '0')}${plain(n - floor(n)).drop(1)}" }
    fun inThirtySeconds(o: JSONObject): String {
        val l = listOf("price" to "limit", "stop" to "stop", "stopLoss" to "stop loss", "takeProfit" to "take profit").filter { (k, _) -> !o.isNull(k) }.map { (k, w) -> TradeRules.numberOf(o.opt(k)) to w }.filter { it.first.isFinite() }.map { (p, w) -> "$w ${quoted(p)}" }
        return if (l.isEmpty()) "" else " In 32nds: ${l.joinToString(", ")}."
    }
}
