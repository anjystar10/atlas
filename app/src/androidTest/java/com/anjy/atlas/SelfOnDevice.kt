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
        RustCore.warmUp(); val before = RustCore.fallbacks.get(); val was = finish(); val look = Store.getString(ctx, "theme2"); val own = Store.getString(ctx, "voice_local"); val natural = Voice.natural(ctx)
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
            runBlocking { ChatAsk.list().last().run(ctx) }.let { check("and his yes does it", Store.read(ctx) { s -> s.settings.speakReplies } && it.startsWith("Speak Replies is now on."), it) }
            Store.edit(ctx) { it.settings.speakReplies = false }
            Store.putString(ctx, "voice_local", LocalVoice.list(ctx).voices.first().id); Situation.heard("turn off natural voice")
            tool("change", "natural_voice", "off").let { check("a voice he downloaded is left to him", Voice.natural(ctx) == natural && LocalVoice.chosen(ctx) != null && "choose those by hand" in it.out, it.out) }
            Store.putString(ctx, "voice_local", own ?: "")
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
        } finally { Voice.setFinish(ctx, was); Store.editSettings(ctx, mapOf("voice_local" to own, "theme2" to look, "self_undo" to null)); Situation.heard("") }
    }
}
