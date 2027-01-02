package com.anjy.atlas

import android.content.Context
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject

/**
 * Atlas's say over itself: the change_setting tool. What may change, and whether his own words asked for it, is decided by
 * [SettingsRules] (the Rust core); this only knows how each setting is read and set on the phone.
 */
object Self {
    private const val PHONE = "phone"
    private const val HISTORY = "self_undo"
    private const val KEEP = 10   // how many of Atlas's own changes can be put back

    /** [get]: its value now. [set]: throws [AtlasError] when it can't be done here now. [names]: what there is to choose from. */
    private class Item(val get: (Context) -> String?, val names: ((Context) -> List<String>)? = null,
        /** The service it belongs to now ("" when there is none). */ val of: (Context) -> String = { "" },
        /** Why it can't be changed here now, or null. */ val blocked: (Context) -> String? = { null },
        /** Whether its value now is the one that was set. */ val took: (String, String) -> Boolean = { now, v -> now == v },
        val set: (Context, String) -> Unit)
    private fun flagOf(get: (Context) -> Boolean, set: (Context, Boolean) -> Unit) = Item({ onOff(get(it)) }) { c, v -> set(c, v == "on") }

    private const val OWN_VOICE = "A voice on this phone is in use. You choose those by hand: Me → Voices."
    /** A voice he downloaded is in use: what would take its place, or stop it, is his to choose. */
    private fun ownVoice(ctx: Context): String? = if (LocalVoice.chosen(ctx) != null) OWN_VOICE else null
    /** The services whose voices Atlas may switch between: not the downloaded ones, which he picks himself. */
    private fun voiceServices(ctx: Context) = Voice.engines(ctx).filter { it != LocalVoice.ID }
    private fun services(ctx: Context): List<Providers.Provider> { Providers.load(ctx); return Providers.all.filter { Providers.hasKeys(ctx, it.id) } }

    private val map: Map<String, Item> = mapOf(
        "speak_replies" to flagOf({ c -> Store.read(c) { it.settings.speakReplies } }) { c, on -> Store.edit(c) { it.settings.speakReplies = on } },
        "natural_voice" to Item({ onOff(Voice.natural(it)) }, blocked = { ownVoice(it) }) { c, v -> Voice.setNatural(c, v == "on") },
        "voice" to Item({ Voice.currentLabel(it) }, { c -> Voice.engine(c).let { if (it == null || it == LocalVoice.ID) emptyList() else Voice.choices(c) } },
            of = { c -> Voice.engine(c)?.let { Voice.engineName(it) } ?: "" }, blocked = { ownVoice(it) }) { c, v -> Voice.choose(c, v) },
        "voice_service" to Item({ Voice.engineName(Voice.engine(it)) }, { c -> voiceServices(c).map { Voice.engineName(it) } }, blocked = { ownVoice(it) }) { c, v ->
            Voice.setEngine(c, voiceServices(c).firstOrNull { Voice.engineName(it) == v } ?: throw AtlasError("$v can't speak now.")) },
        "voice_finish" to flagOf(Voice::finish, Voice::setFinish),
        "call_me_sir" to flagOf(Voice::sir, Voice::setSir),
        "speaking_speed" to Item({ Voice.speed(it) }) { c, v -> Voice.setSpeed(c, v) },
        "keep_listening" to flagOf(Hear::handsFree, Hear::setHandsFree),
        "hearing" to Item({ Hear.mode(it) }) { c, v -> Hear.setMode(c, v) },
        "laptop_hearing" to flagOf(LaptopHear::enabled) { c, on -> linked(c); LaptopHear.setEnabled(c, on) },
        "laptop_voice" to flagOf(LaptopVoice::enabled) { c, on -> linked(c); LaptopVoice.setEnabled(c, on) },
        "other_languages" to flagOf(LaptopHear::alsoSpeaks, LaptopHear::setAlsoSpeaks),
        "listen_language" to Item({ Hear.language(it) ?: "auto" }) { c, v -> Hear.setLanguage(c, v) },
        "time_to_finish" to flagOf(Hear::patient, Hear::setPatient),
        "known_words" to Item({ Hear.taughtWords(it).joinToString("\n") }) { c, v -> Hear.setTaughtWords(c, v.split("\n")) },
        "theme" to Item({ c -> Store.getString(c, "theme2") ?: Store.read(c) { it.settings.theme } }) { c, v -> Store.putString(c, "theme2", v) },
        "color_theme" to Item({ Themes.current.name }, { Themes.ALL.map { it.name } }) { c, v -> Themes.set(c, Themes.ALL.first { it.name == v }) },
        "reduce_motion" to flagOf(Prefs::reduceMotion) { c, on -> Store.setFlag(c, "reduceMotion", on); Mind.hold(on) },
        "on_screen" to flagOf({ c -> Store.read(c) { it.settings.avatarOn } }) { c, on ->
            if (on && !android.provider.Settings.canDrawOverlays(c)) throw AtlasError("I need your permission to float over other apps first: Me → Atlas On Screen → Allow Display Over Apps.")
            Store.edit(c) { it.settings.avatarOn = on }
            if (on || Store.read(c) { it.settings.wakeWord }) AvatarService.refresh(c) else AvatarService.stop(c) },
        "hey_atlas" to flagOf({ c -> Store.read(c) { it.settings.wakeWord } }) { c, on ->
            if (on && (!HotwordFiles.ready(c) || c.checkSelfPermission(android.Manifest.permission.RECORD_AUDIO) != android.content.pm.PackageManager.PERMISSION_GRANTED))
                throw AtlasError("Hey Atlas needs a one-time setup first (the microphone and a small download): Me → Voice.")
            Store.edit(c) { it.settings.wakeWord = on }; AvatarService.refresh(c) },
        "wake_easily" to flagOf(HotwordFiles::sensitive) { c, on ->
            HotwordFiles.setSensitive(c, on)
            // the listener reads it when it starts again, so it lets go of the microphone and takes it back (as Me does)
            if (Store.read(c) { it.settings.wakeWord }) { AvatarService.holdMic(c, true); android.os.Handler(android.os.Looper.getMainLooper()).postDelayed({ AvatarService.holdMic(c, false) }, 700) } },
        "alarm_sound" to flagOf({ c -> Store.read(c) { it.settings.sound } }) { c, on -> Store.edit(c) { it.settings.sound = on } },
        "your_name" to Item({ c -> Store.read(c) { it.settings.name } }) { c, v -> Store.edit(c) { it.settings.name = v.take(40) }; ModelManager.markStale() },
        "dont_switch" to flagOf(KeyRouter::dontSwitch, KeyRouter::setDontSwitch),
        "ai_service" to Item({ Providers.active(it)?.name ?: "" }, { c -> services(c).map { it.name } }) { c, v ->
            Providers.choose(c, services(c).firstOrNull { it.name == v }?.id ?: throw AtlasError("$v isn't ready: Me → Brain.")) },
        "ai_model" to Item({ c -> Providers.active(c)?.let { Providers.model(c, it) } ?: "" }, of = { Providers.active(it)?.name ?: "" }) { c, v ->
            Providers.setModel(c, (Providers.active(c) ?: throw AtlasError("No AI service is set up: Me → Brain.")).id, v) },
        "brain_kotlin" to Item({ if (RustBrain.forceKotlin) "all" else RustBrain.kotlinProviderIds().joinToString(",").ifEmpty { "off" } },
            took = { now, v -> val w = v.trim().lowercase(); val on = w.substringBefore(':').trim()
                when { w in listOf("all", "on", "true") -> now == "all"; w in listOf("off", "none", "rust", "false") -> now == "off"
                    ',' in w -> now == w; ':' in w && flag(w.substringAfter(':')) == false -> now != "all" && on !in now.split(","); else -> now == "all" || on in now.split(",") } }) { c, v ->
            Providers.load(c)
            val known = Providers.all.mapTo(LinkedHashSet()) { it.id }
            if ("," in v) RustBrain.clearOverrides(c)   // a list is what it was before: that, and nothing else
            v.split(",").forEach { one -> changeBrainKotlin(one, known, { RustBrain.setForceKotlin(true, c) }, { RustBrain.clearOverrides(c) }, { id, on -> RustBrain.setUseKotlin(id, on, c) }) } },
    )
    internal fun called(list: List<Pair<String, String>>) = list.map { it.first }   // RED
    /** Every setting this phone can reach (a test holds it against the list). */
    internal val ids: Set<String> get() = map.keys

    private fun linked(ctx: Context) { if (!Sync.linked(ctx)) throw AtlasError("This phone isn't linked to your laptop: Me → Your Devices.") }
    private fun get(ctx: Context, id: String): String? = try { map[id]?.get?.invoke(ctx) } catch (_: Exception) { null }
    private fun names(ctx: Context, id: String): List<String> = try { map[id]?.names?.invoke(ctx) ?: emptyList() } catch (_: Exception) { emptyList() }
    private fun of(ctx: Context, id: String): String = try { map[id]?.of?.invoke(ctx) ?: "" } catch (_: Exception) { "" }
    private fun now(ctx: Context) = JSONObject().also { o -> map.keys.forEach { id -> get(ctx, id)?.let { o.put(id, it) } } }

    /** For the model: what each setting is and its value now. [words]: only those they find. */
    fun describe(ctx: Context, words: String = ""): String = SettingsRules.describe(JSONObject().put("device", PHONE).put("words", words).put("now", now(ctx))
        .put("choices", JSONObject().also { o -> map.forEach { (id, m) -> if (m.names != null) o.put(id, JSONArray(names(ctx, id))) } }))

    private fun onOff(b: Boolean) = if (b) "on" else "off"
    @Volatile private var moved = false
    /** Whether a setting was changed since this was last asked (Me then shows it). */
    fun takeMoved(): Boolean { val m = moved; moved = false; return m }

    suspend fun run(ctx: Context, a: JSONObject): Tools.Result = when (a.optString("action").ifBlank { if (a.has("value")) "change" else "list" }) {
        "list" -> withContext(Dispatchers.Default) { Tools.Result(describe(ctx, a.optString("setting"))) }
        "change" -> change(ctx, a, undoing = false)
        "undo" -> change(ctx, a, undoing = true)
        else -> Tools.Result("Error: action is list, change or undo.")
    }

    private fun history(ctx: Context): JSONArray = try { JSONArray(Store.getString(ctx, HISTORY) ?: "[]") } catch (_: Exception) { JSONArray() }

    /** "the gold theme" is a colour theme, "green" is one's other name, and "deep voice" has the voice's name in it. */
    private fun meant(a: JSONObject): Pair<String, String> {
        val setting = a.optString("setting"); val value = a.optString("value")
        val id = setting.trim().lowercase().replace(' ', '_')
        if (id == "theme" || id == "color_theme") {
            val t = Themes.find(value.lowercase().replace("theme", "").replace("the ", "").trim())
            if (t != null && (id == "color_theme" || !Regex("light|dark", RegexOption.IGNORE_CASE).containsMatchIn(value))) return "color_theme" to t.name
        }
        return setting to value
    }

    private fun no(why: String) = Tools.Result("Error: nothing was changed. $why Tell them that plainly.")

    private suspend fun change(ctx: Context, a: JSONObject, undoing: Boolean): Tools.Result {
        val (setting, value) = if (undoing) "" to "" else meant(a)
        val (said, hand, sure) = Situation.ownRequest()
        // off the main thread: there the Rust core is waited for, not skipped, while it is still loading
        suspend fun decide(yes: String): JSONObject = withContext(Dispatchers.Default) {
            val x = JSONObject().put("device", PHONE).put("said", said).put("hand", hand).put("sure", sure).put("yes_to", yes)
            if (undoing) SettingsRules.undo(x.put("history", history(ctx)).put("now", now(ctx)).put("of", JSONObject().also { o -> map.keys.forEach { o.put(it, of(ctx, it)) } }))
            else {
                x.put("setting", setting).put("value", value)
                val id = SettingsRules.decide(x).optString("id")   // which one it is: its value and choices decide the rest
                get(ctx, id)?.let { x.put("current", it) }
                SettingsRules.decide(x.put("choices", JSONArray(names(ctx, id))).put("of", of(ctx, id)))
            }
        }
        val d = decide(""); val say = d.optString("say"); val m = map[d.optString("id")]
        if (d.optString("why") != "elsewhere") m?.blocked?.invoke(ctx)?.let { return no(it) }
        return when (d.optString("do")) {
            "change" -> apply(ctx, d, undoing)
            "ask" -> {
                // his yes is for these very words: it is worked out again with them, and anything that has changed since is a no
                val ref = ChatAsk.add(say) { c ->
                    val again = decide(say)
                    when (again.optString("do")) { "change" -> apply(c, again, undoing).out; "same" -> again.optString("say"); else -> no(again.optString("say")).out }
                }
                Tools.Result("Needs the user's OK first [$ref]: $say. Ask them in one short line; when they say yes, call answer_approval with ref $ref.", "Waiting for your OK: $say")
            }
            "same" -> Tools.Result(say)
            else -> no(if (d.optString("do") == "bad" && d.optString("id") == "voice" && names(ctx, "voice").isEmpty()) "Natural voices need an ElevenLabs, Gemini or OpenAI key: Me → Brain." else say)
        }
    }

    /** Makes a decided change, reads it back, and remembers it, so that "put it back" can. What isn't so afterwards isn't said. */
    private suspend fun apply(ctx: Context, d: JSONObject, undoing: Boolean): Tools.Result = withContext(Dispatchers.Main) {
        val id = d.optString("id"); val value = d.optString("value"); val m = map[id] ?: return@withContext no("It can't be reached here.")
        m.blocked(ctx)?.let { return@withContext no(it) }
        if (of(ctx, id) != d.optString("of")) return@withContext no("The service it belongs to has changed.")
        val from = get(ctx, id); var failed = ""
        try { m.set(ctx, value) } catch (e: kotlinx.coroutines.CancellationException) { throw e } catch (e: Exception) { failed = e.message ?: e.javaClass.simpleName }
        val to = get(ctx, id)
        if (from != null && to != null && from != to) {
            val old = history(ctx); val next = JSONArray().put(JSONObject().put("id", id).put("from", from).put("to", to).put("of", d.optString("of")))
            var left = undoing   // the change that was undone gives way to this one
            for (i in 0 until old.length()) old.optJSONObject(i)?.let { if (left && it.optString("id") == id) left = false else if (next.length() < KEEP) next.put(it) }
            Store.putString(ctx, HISTORY, next.toString())
        }
        moved = true
        val name = d.optString("say").substringBefore(" is now ")
        if (to == null || !m.took(to, value)) return@withContext if (to != null && to == from) no(failed.ifEmpty { "$name is still ${to.ifEmpty { "not set" }}." })
            else Tools.Result("Error: it didn't work as asked. $failed ${if (to == null) "Atlas can't tell what $name is now." else "$name is now ${to.ifEmpty { "not set" }}."} Tell them that plainly.")
        val say = d.optString("say")
        Tools.Result("$say Tell them so in one short line${if (undoing) "" else ", and that they can say “put it back”"}.", say)
    }

    private fun flag(v: String): Boolean? = when (v.trim().lowercase()) {
        "on", "true", "yes", "enable", "enabled", "1" -> true
        "off", "false", "no", "disable", "disabled", "0" -> false
        else -> null
    }

    internal fun changeBrainKotlin(
        rawValue: String,
        knownIds: Set<String>,
        onForceAll: () -> Unit,
        onClearAll: () -> Unit,
        onSetProvider: (String, Boolean) -> Unit,
    ): String {
        val lv = rawValue.trim().lowercase()
        fun checkKnown(id: String): String {
            if (id !in knownIds) {
                throw AtlasError("Unknown AI service \"$id\". Known services: ${knownIds.joinToString(", ")}.")
            }
            return id
        }
        return when {
            lv == "all" || lv == "on" || lv == "true" -> { onForceAll(); "Brain engine switched to Kotlin for all services." }
            lv == "off" || lv == "none" || lv == "rust" || lv == "false" -> { onClearAll(); if (RustBrain.allowed) "Brain engine switched back to Rust." else "No service is pinned to the old engine any more. The new one is still off: the user can turn it on in Me → About, “New Engine for Thinking”." }
            lv.contains(":") -> {
                val id = lv.substringBefore(":").trim()
                val on = flag(lv.substringAfter(":")) ?: throw AtlasError("Use '<service>:on' or '<service>:off'.")
                if (id.isEmpty()) throw AtlasError("Name a service id.")
                checkKnown(id)
                onSetProvider(id, on)
                "Brain engine for $id switched to ${if (on) "Kotlin" else "Rust"}."
            }
            else -> {
                if (lv.isEmpty()) throw AtlasError("Name a service id, 'all', or 'off'.")
                checkKnown(lv)
                onSetProvider(lv, true)
                "Brain engine for $lv switched to Kotlin."
            }
        }
    }

    internal fun changeBrainKotlinForTest(
        rawValue: String,
        knownIds: Set<String>,
        onForceAll: () -> Unit,
        onClearAll: () -> Unit,
        onSetProvider: (String, Boolean) -> Unit,
    ): String = try {
        changeBrainKotlin(rawValue, knownIds, onForceAll, onClearAll, onSetProvider)
    } catch (e: AtlasError) {
        "Error: ${e.message}"
    }

    private class AtlasError(msg: String) : Exception(msg)
}
