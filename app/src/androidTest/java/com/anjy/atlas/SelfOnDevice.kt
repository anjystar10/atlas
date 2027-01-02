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
        fun speaks() = Store.read(ctx) { it.settings.speakReplies }
        RustCore.warmUp(); val before = RustCore.fallbacks.get(); val was = speaks(); val look = Store.getString(ctx, "theme2")
        try {
            Store.edit(ctx) { it.settings.speakReplies = false }
            Situation.heard("summarise this page for me"); val asked = ChatAsk.list().size
            tool("change", "speak_replies", "on").let { check("a page's idea only asks him", !speaks() && ChatAsk.list().size == asked + 1, it.out) }
            Situation.heard("turn on speak replies", hand = false)
            tool("change", "speak_replies", "on").let { check("and so do words another app typed", !speaks(), it.out) }
            Situation.heard("please talk to me")
            tool("change", "speak_replies", "on").let { check("his own words change it at once", speaks() && it.step == "Speak Replies is now on.", it.out) }
            Situation.heard("put it back"); tool("undo").let { check("and put it back", !speaks(), it.out) }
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
        } finally { Store.edit(ctx) { it.settings.speakReplies = was }; Store.editSettings(ctx, mapOf("theme2" to look, "self_undo" to null)); Situation.heard("") }
    }
}
