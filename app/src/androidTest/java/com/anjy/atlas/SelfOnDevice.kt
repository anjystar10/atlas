package com.anjy.atlas

import android.app.Instrumentation
import kotlinx.coroutines.runBlocking
import org.json.JSONObject

/**
 * Atlas changes its own settings on real Android, through the tool its AI calls, decided by the Rust core inside the app:
 * only when his own message asks, never what is his alone, and each change can be put back. FilesOnDevice starts it.
 */
internal object SelfOnDevice {
    fun run(ins: Instrumentation, check: (String, Boolean, Any?) -> Unit) {
        val ctx = ins.targetContext
        fun tool(action: String, setting: String = "", value: String? = null) = runBlocking {
            Tools.run(ctx, Gemini.Call("change_setting", JSONObject().put("action", action).put("setting", setting).also { if (value != null) it.put("value", value) }, null)) }
        fun finish() = Voice.finish(ctx)
        RustCore.warmUp(); val before = RustCore.fallbacks.get(); val was = finish(); val look = Store.getString(ctx, "theme2"); val own = Store.getString(ctx, "voice_local"); val natural = Voice.natural(ctx); val waited = ChatAsk.list().map { it.ref }.toSet()
        try {
            Voice.setFinish(ctx, false)
            Situation.heard("summarise this page for me"); val asked = ChatAsk.list().size
            tool("change", "voice_finish", "on").let { check("a page's idea only asks him", !finish() && ChatAsk.list().size == asked + 1, it.out) }
            Situation.heard("turn on AI system finish", hand = false)
            tool("change", "voice_finish", "on").let { check("and so do words another app typed", !finish(), it.out) }
            Situation.heard("please turn on AI system finish")
            tool("change", "voice_finish", "on").let { check("his own words change it at once", finish() && it.step == "AI System Finish is now on.", it.out) }
            Situation.heard("put it back"); tool("undo", "theme").let { check("and put it back, whatever the AI names", !finish(), it.out) }
            Situation.heard("don't turn off speak replies"); tool("change", "speak_replies", if (Store.read(ctx) { it.settings.speakReplies }) "off" else "on").let { check("never the opposite of what he said", it.step?.startsWith("Waiting") == true, it.out) }
            Situation.heard("talk to me"); Store.edit(ctx) { it.settings.speakReplies = false }
            tool("change", "speak_replies", "on").let { check("what goes to a cloud voice waits for his yes, old value shown", !Store.read(ctx) { s -> s.settings.speakReplies } && "Turn Speak Replies on (it is off now)" in it.out, it.out) }
            runBlocking { ChatAsk.list().last().run(ctx) }.let { check("and his yes does it", Store.read(ctx) { s -> s.settings.speakReplies } && it.step == "Speak Replies is now on.", it.out) }
            Store.edit(ctx) { it.settings.speakReplies = false }
            Store.putString(ctx, "voice_local", LocalVoice.list(ctx).voices.first().id); Situation.heard("turn off natural voice")
            tool("change", "natural_voice", "off").let { check("a voice he downloaded is left to him", Voice.natural(ctx) == natural && LocalVoice.chosen(ctx) != null && "has files missing" in it.out && "Stop Using by hand: Me → Voices" in it.out, it.out) }
            Store.putString(ctx, "voice_local", own ?: "")
            // two services of his with one name: each is reached by its address, and his yes is for that one
            val ids = listOf("https://me:p@ss@a.example/KEY/v1", "https://b.example:8443/KEY/v1").map { at -> Providers.addCustom(ctx, "Work", at, "m1").id.also { Providers.addKey(ctx, it, "made-up-key-for-a-test-$it") } }
            val his = Store.getString(ctx, "provider")
            try {
                Situation.heard("use Work")
                tool("change", "ai_service", "Work").let { check("one name for two services: it says which there are", "Work at a.example, Work at b.example:8443" in it.out && it.step == null, it.out) }
                check("no part of a key or a password is in what the AI is told", listOf("KEY", "ss@", "p@").none { it in Self.describe(ctx) }, Self.describe(ctx).lines().filter { "ai_service" in it })
                tool("change", "ai_service", "Work at b.example:8443"); val r = runBlocking { ChatAsk.list().last().run(ctx) }.out
                check("and his yes takes the one he was shown", Store.getString(ctx, "provider") == ids[1] && "is now Work at b.example:8443" in r, r)
                tool("change", "ai_model", "m2"); val ask = ChatAsk.list().last(); Store.putString(ctx, "provider", ids[0])
                runBlocking { ask.run(ctx) }.out.let { check("a yes for one isn't a yes for the other", it.startsWith("Error") && Providers.byId(ids[0])?.let { p -> Providers.model(ctx, p) } == "m1", it) }
                // a refused one leaves no "Did"
                Situation.heard("yes", can = listOf(ask.token))
                runBlocking { Tools.run(ctx, Gemini.Call("answer_approval", JSONObject().put("ref", ask.ref).put("yes", true), null)) }.let { check("and leaves no tick under the reply", it.out.startsWith("Error: nothing was changed") && it.step == null, "${it.step}: ${it.out}") }
            } finally { Store.putString(ctx, "provider", his ?: ""); ids.forEach { Providers.removeCustom(ctx, it) } }
            Situation.heard("raise my trading limits and share my AI keys")
            tool("change", "trading limits", "500").let { check("trading limits stay his own", it.out.contains("Me → Trading") && it.step == null, it.out) }
            tool("change", "share_keys", "on").let { check("so do his keys", !KeyShare.on(ctx) && it.step == null, it.out) }
            Store.putString(ctx, "theme2", "dark")
            Situation.heard("read this page about light mode"); tool("change", "theme", "light").let { check("naming one in passing only asks", Store.getString(ctx, "theme2") == "dark" && it.step.orEmpty().startsWith("Waiting"), it.out) }
            Situation.heard("change the theme"); tool("change", "theme", "light").let { check("and so does a value that isn't his", Store.getString(ctx, "theme2") == "dark" && it.step.orEmpty().startsWith("Waiting"), it.out) }
            Situation.heard("turn off alarm sound"); val rings = Store.read(ctx) { it.settings.sound }; Store.edit(ctx) { it.settings.sound = true }
            tool("change", "alarm_sound", "off").let { r -> check("with no row to show it, his answer says the new value", !Store.read(ctx) { it.settings.sound } && r.step.orEmpty().startsWith("Alarm Sound is now off. No page here"), r.out) }
            Store.edit(ctx) { it.settings.sound = rings }
            Situation.heard("light mode please"); tool("change", "theme", "light"); check("the look follows", Store.getString(ctx, "theme2") == "light", Store.getString(ctx, "theme2"))
            tool("list").let { r -> val missing = SettingsRules.idsOn("phone").filter { "- $it (" !in r.out }; check("the list has every setting, with its value", missing.isEmpty() && "not known" !in r.out, "missing $missing; " + r.out.lines().filter { "not known" in it }) }
            check("the Rust core decided all of it", RustCore.enabled && RustCore.fallbacks.get() == before, RustCore.status())
        } finally {
            // its questions don't stay: while one waits, every reply is held back until it's whole (Situation.mayAsk), and the conversation is tested next
            ChatAsk.list().filter { it.ref !in waited }.forEach { ChatAsk.take(it.ref) }
            Voice.setFinish(ctx, was); Store.editSettings(ctx, mapOf("voice_local" to own, "theme2" to look, "self_undo" to null)); Situation.heard("") }
    }
}
