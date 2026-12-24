package com.anjy.atlas

import org.json.JSONObject
import java.nio.ByteBuffer
import java.nio.ByteOrder
import kotlin.math.abs
import kotlin.math.exp
import kotlin.math.sqrt

/**
 * How a word no dictionary has is probably said: a very small language model by Peter Reid (3 MB, Apache-2.0) that reads letters and
 * writes sounds ("Chidinma", "Kubernetes"). One layer that reads, one that writes, one head each, so the arithmetic is written out here
 * rather than run by the big engine. It writes one sound at a time, always the likeliest next one, until it says it's done.
 */
class VoiceGuess(file: ByteArray, british: Boolean) {
    private class M(val rows: Int, val cols: Int, val v: FloatArray)
    private val w = HashMap<String, M>()
    private val letters = if (british) "____AIQWYabdfhijklmnpstuvwz'-.BCDEFGHJKLMNOPRSTUVXZcegoqrxy" else "____AIOWYbdfhijklmnpstuvwz'-.BCDEFGHJKLMNPQRSTUVXZacegoqrxy"
    private val sounds = if (british) "____AIQWYabdfhijklmnpstuvwzðŋɑɒɔəɛɜɡɪɹʃʊʌʒʤʧˈˌːθᵊ" else "____AIOWYbdfhijklmnpstuvwzæðŋɑɔəɛɜɡɪɹɾʃʊʌʒʔʤʧˈˌθᵊᵻ"
    private val seen = object : LinkedHashMap<String, String>(64, 0.75f, true) { override fun removeEldestEntry(e: MutableMap.MutableEntry<String, String>) = size > 200 }

    init {
        // safetensors: the length of a JSON table, the table (name → shape and place), then the numbers
        val b = ByteBuffer.wrap(file).order(ByteOrder.LITTLE_ENDIAN)
        val n = b.getLong(0); require(n in 2..100_000) { "not a model file" }
        val table = JSONObject(String(file, 8, n.toInt())); val start = 8 + n.toInt()
        for (k in table.keys()) {
            if (k == "__metadata__") continue
            val e = table.getJSONObject(k); val shape = e.getJSONArray("shape")
            val rows = if (shape.length() == 2) shape.getInt(0) else 1; val cols = shape.getInt(shape.length() - 1)
            val v = FloatArray(rows * cols); b.position(start + e.getJSONArray("data_offsets").getInt(0)); b.asFloatBuffer().get(v)
            w[k] = M(rows, cols, v)
        }
    }
    private fun m(name: String) = w[name] ?: throw IllegalStateException("$name is missing")

    /** Each row of [x] through one layer: x·Wᵀ + b. */
    private fun lin(p: String, x: Array<FloatArray>): Array<FloatArray> {
        val a = m("$p.weight"); val b = m("$p.bias").v
        return Array(x.size) { r -> FloatArray(a.rows) { i -> var s = b[i]; val o = i * a.cols; val row = x[r]; for (j in row.indices) s += row[j] * a.v[o + j]; s } }
    }
    private fun norm(p: String, x: Array<FloatArray>): Array<FloatArray> {
        val g = m("$p.weight").v; val b = m("$p.bias").v
        return Array(x.size) { r -> val row = x[r]; val mean = row.average().toFloat(); var s = 0f; for (q in row) s += (q - mean) * (q - mean)
            val d = sqrt(s / row.size + 1e-5f); FloatArray(row.size) { (row[it] - mean) / d * g[it] + b[it] } }
    }
    private fun plus(a: Array<FloatArray>, b: Array<FloatArray>) = Array(a.size) { r -> FloatArray(a[r].size) { a[r][it] + b[r][it] } }
    /** Each row of [q] looks at the rows of [kv] ([past]: only at those up to its own). */
    private fun look(p: String, q: Array<FloatArray>, kv: Array<FloatArray>, past: Boolean): Array<FloatArray> {
        val qs = lin("$p.q_proj", q); val ks = lin("$p.k_proj", kv); val vs = lin("$p.v_proj", kv); val size = qs[0].size
        return lin("$p.out_proj", Array(q.size) { r ->
            val n = if (past) r + 1 else kv.size
            val a = FloatArray(n) { k -> var s = 0f; for (j in 0 until size) s += qs[r][j] * ks[k][j]; s / sqrt(size.toFloat()) }
            val top = a.max(); var sum = 0f; for (k in a.indices) { a[k] = exp(a[k] - top); sum += a[k] }
            FloatArray(size).also { o -> for (k in a.indices) { val f = a[k] / sum; for (j in 0 until size) o[j] += f * vs[k][j] } }
        })
    }
    private fun gelu(x: Float): Float {   // ½x(1 + erf(x/√2)), erf by Abramowitz and Stegun 7.1.26 (off by less than 0.0000002)
        val z = x / 1.41421356f; val t = 1 / (1 + 0.3275911 * abs(z))
        val e = 1 - t * (0.254829592 + t * (-0.284496736 + t * (1.421413741 + t * (-1.453152027 + t * 1.061405429)))) * exp(-z.toDouble() * z)
        return (0.5 * x * (1 + if (z < 0) -e else e)).toFloat()
    }
    private fun think(p: String, x: Array<FloatArray>): Array<FloatArray> {
        val h = lin("$p.fc1", x); for (r in h) for (i in r.indices) r[i] = gelu(r[i])
        return norm("$p.final_layer_norm", plus(x, lin("$p.fc2", h)))
    }
    private fun start(p: String, t: List<Int>): Array<FloatArray> {
        val e = m("model.shared.weight"); val at = m("$p.embed_positions.weight"); val n = e.cols
        return norm("$p.layernorm_embedding", Array(t.size) { r -> FloatArray(n) { e.v[t[r] * n + it] + at.v[(r + 2) * n + it] } })
    }

    @Synchronized fun say(word: String): String {
        if (word.isEmpty() || word.length > 40) return ""
        seen[word]?.let { return it }
        val r = "model.encoder.layers.0"; val d = "model.decoder.layers.0"
        val x = start("model.encoder", listOf(1) + word.map { c -> letters.indexOf(c, 4).let { if (it < 0) 3 else it } } + 2)
        val read = think(r, norm("$r.self_attn_layer_norm", plus(x, look("$r.self_attn", x, x, false))))
        val e = m("model.shared.weight"); val bias = m("final_logits_bias").v
        val t = mutableListOf(1)
        while (t.size < 60) {
            var y = start("model.decoder", t)
            y = norm("$d.self_attn_layer_norm", plus(y, look("$d.self_attn", y, y, true)))
            y = norm("$d.encoder_attn_layer_norm", plus(y, look("$d.encoder_attn", y, read, false)))
            val last = think(d, arrayOf(y.last()))[0]
            var best = 0; var top = Float.NEGATIVE_INFINITY
            for (i in 0 until e.rows) { var s = bias[i]; for (j in last.indices) s += last[j] * e.v[i * e.cols + j]; if (s > top) { top = s; best = i } }
            if (best == 2) break
            t.add(best)
        }
        return t.filter { it > 3 }.mapNotNull { sounds.getOrNull(it) }.joinToString("").also { seen[word] = it }
    }
}
