// The sounds the phone makes of the R37 lines, by its own code (VoicePhonemes.kt and friends, branch fix-voice-delay-phone),
// written out for gen.mjs. Its way of cutting: the first sentence, then the rest (VoiceRules.pieces; these lines have two at most).
package com.anjy.atlas
import java.io.File
import org.json.JSONArray
import org.json.JSONObject

fun main(a: Array<String>) {
    val dir = File(a[0]); fun f(n: String) = File(dir, n)
    val say = VoicePhonemes(VoicePhonemes.Dict.of(f("gb_gold.json")), VoicePhonemes.Dict.of(f("gb_silver.json")), true, VoiceGuess(f("oov_gb.safetensors").readBytes(), true)::say)
    val lines = JSONArray(File(a[1]).readText()); val out = JSONObject()
    for (i in 0 until lines.length()) {
        val l = lines.getJSONObject(i); val s = l.getString("text").split(Regex("(?<=[.!?])\\s+"))
        val cut = if (s.size == 2 && s[0].length < 25 && s[0].length + 1 + s[1].length <= 60) listOf(s.joinToString(" ")) else s
        out.put(l.getString("id"), JSONArray(cut.map { JSONObject().put("text", it).put("sounds", say.say(it)).put("pause", 260) }))
    }
    File(a[2]).writeText(out.toString()); println(out.toString(1))
}
