package com.anjy.atlas

import android.content.Context
import android.os.Handler
import android.os.Looper
import android.util.Log
import com.anjy.atlas.rust.BotHost
import com.anjy.atlas.rust.BotRuntime
import com.anjy.atlas.rust.botApprovalToken
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.runBlocking
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.util.UUID
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.CountDownLatch
import java.util.concurrent.TimeUnit
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicLong

/**
 * The bots runtime in Rust (rust/crates/atlas-agents), behind a switch. With it on, Rust owns the journal and decides
 * everything ([Bots] only passes the user's taps on and shows a copy of the missions); this file is the other half:
 * what only the app can do (the key pool, running a tool, notifications, the synced bots and policy).
 *
 * Which runtime works is chosen once per run of the app, in [Bots.init], and never changes until Atlas restarts: two
 * runtimes on one journal could do the same action twice. If the Rust one can't start, the Kotlin one takes over for
 * this run and the fallback is counted. Both read and write the same files, so the switch can go back at any time.
 *
 * Nothing here may throw into Rust: a callback that fails returns its safe answer (an action that couldn't be checked
 * is refused, a tool that failed says so).
 */
object RustBots {
    private const val TAG = "AtlasRustBots"
    private const val PREFS = "rust_core"
    private const val KEY = "bots"

    /** Times the Kotlin runtime (or a safe answer) stood in because the Rust one couldn't. */
    val fallbacks = AtomicInteger()
    /** The running Rust runtime; null: the Kotlin one works. */
    @Volatile var runtime: BotRuntime? = null; private set
    val on get() = runtime != null

    /** The switch: off until it has been tried on the phone. A change counts from the next start of Atlas. */
    fun wanted(ctx: Context) = ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE).getBoolean(KEY, false)
    fun setWanted(ctx: Context, yes: Boolean) = ctx.getSharedPreferences(PREFS, Context.MODE_PRIVATE).edit().putBoolean(KEY, yes).apply()

    /** Starts the Rust runtime if it's switched on. False: the Kotlin runtime does the work. */
    fun start(app: Context): Boolean {
        if (runtime != null) return true
        if (!wanted(app) || RustCore.forceKotlin) return false
        return try {
            runtime = BotRuntime(Phone(app), app.filesDir.path, app.packageName); true
        } catch (t: Throwable) { fellBack("start", t); false }
    }

    fun fellBack(what: String, t: Throwable) {
        fallbacks.incrementAndGet()
        RustCore.fellBack("bots.$what", t)
    }

    /** Runs [f] on the Rust runtime. A failure is counted and [default] returned: never a second try in Kotlin, which could do it twice. */
    inline fun <T> call(what: String, default: T, f: (BotRuntime) -> T): T {
        val r = runtime ?: return default
        return try { f(r) } catch (t: Throwable) { fellBack(what, t); default }
    }
    /** The same for the watcher's waiting calls. Background thread. */
    fun <T> wait(what: String, default: T, f: suspend (BotRuntime) -> T): T = call(what, default) { r -> runBlocking { f(r) } }

    /**
     * The user's answer to [a], the request in this app's copy of the mission. A yes counts only if [shown] (what the
     * button or the chat carried) is that very request; Rust then compares it with the one really waiting, and again
     * just before it runs. Rust works its token out from [a] itself, because Kotlin writes some numbers differently
     * (5.0E-4 for 0.0005), which would make the same request look like another. Nothing is ever filled in: no [shown], no yes.
     */
    fun approve(id: String, a: Approval, yes: Boolean, always: Boolean, scope: String?, shown: String?): Boolean {
        if (!yes) return call("approve", false) { it.approve(id, null, false, false, null) }
        val token = named(a, listOfNotNull(shown)) ?: return false
        return call("approve", false) { it.approve(id, token, true, always, scope) }
    }
    /** "Approve All": the requests among [waiting] that are in [shown], and no others. */
    fun approveAll(waiting: List<Approval>, shown: Set<String>) { val tokens = waiting.mapNotNull { named(it, shown) }; call("approveAll", Unit) { it.approveAll(tokens) } }
    /** The request [a] as Rust names it, if it's one of [shown]. */
    private fun named(a: Approval, shown: Collection<String>): String? =
        if (ApprovalId.token(a) in shown) call<String?>("token", null) { botApprovalToken(BotJob.approvalJson(a).toString()) } else null

    fun jobs(json: String): List<BotJob> = BotJob.parseList(json)

    // ---------------------------------------------------------------- the app's half

    private val main by lazy { Handler(Looper.getMainLooper()) }

    /** On the main thread, where the bots' screens and lists live, and wait for it. */
    private fun <T> onMain(default: T, f: () -> T): T {
        val safe = { try { f() } catch (e: Exception) { Log.w(TAG, "callback", e); default } }
        if (Looper.myLooper() == Looper.getMainLooper()) return safe()
        var out = default
        val latch = CountDownLatch(1)
        main.post { try { out = safe() } finally { latch.countDown() } }
        return if (latch.await(20, TimeUnit.SECONDS)) out else { Log.w(TAG, "the main thread didn't answer"); default }
    }
    private fun later(f: () -> Unit) { main.post { try { f() } catch (e: Exception) { Log.w(TAG, "callback", e) } } }
    private fun <T> safe(default: T, f: () -> T): T = try { f() } catch (e: Exception) { Log.w(TAG, "callback", e); default }

    private fun callOf(json: String): Gemini.Call = JSONObject(json).let { o -> Gemini.Call(o.optString("name"), o.optJSONObject("args") ?: JSONObject(), if (o.isNull("id")) null else o.optString("id")) }
    private fun job(json: String) = BotJob.from(JSONObject(json))

    private class Phone(val app: Context) : BotHost {
        private class Open(val p: Providers.Provider, val s: Providers.Session)
        private val sessions = ConcurrentHashMap<Long, Open>()
        private val nextSession = AtomicLong()
        private val providers = ConcurrentHashMap<String, Providers.Provider>()
        private val refreshing = AtomicBoolean()

        // ---- the model, through the key pool
        private fun known(p: Providers.Provider): JSONObject { providers[p.id] = p; return JSONObject().put("id", p.id).put("name", p.name) }
        override fun provider(): String? = safe(null) { Providers.active(app)?.let { known(it).toString() } }
        override fun openSession(provider: String, brief: String, tools: String): ULong? = safe(null) {
            val p = providers[JSONObject(provider).getString("id")] ?: return@safe null
            val id = nextSession.incrementAndGet()
            sessions[id] = Open(p, Providers.session(app, p, emptyList(), brief, tools = JSONArray(tools)))
            id.toULong()
        }
        override suspend fun sessionCall(session: ULong, system: String): String {
            val o = sessions[session.toLong()] ?: return JSONObject().put("fatal", "The conversation was closed.").toString()
            return try {
                val turn = withContext(Dispatchers.Main) {
                    KeyRouter.call(app, o.p, o.s, onStatus = { st -> call("status", Unit) { it.sessionStatus(session, st) } }) { o.s.call(system) }
                }
                val calls = JSONArray()
                turn.calls.forEach { c -> calls.put(JSONObject().put("name", c.name).put("args", c.args).put("id", c.id ?: JSONObject.NULL)) }
                JSONObject().put("ok", JSONObject().put("text", turn.text).put("calls", calls)).toString()
            } catch (e: CancellationException) { throw e }
            catch (sw: KeyRouter.SwitchService) { JSONObject().put("switch", known(sw.to).put("message", sw.message ?: "")).toString() }
            catch (f: Gemini.Failure) {
                val busy = f.offline || f.code in setOf(429, 500, 502, 503, 504)
                JSONObject().put(if (busy) "retry" else "fatal", f.message ?: "").toString()
            } catch (e: Exception) { Log.w(TAG, "model", e); JSONObject().put("fatal", "Something went wrong: ${e.message ?: e.javaClass.simpleName}").toString() }
        }
        override fun sessionResults(session: ULong, results: String) = safe(Unit) {
            val a = JSONArray(results)
            sessions[session.toLong()]?.s?.results(List(a.length()) { i -> a.getJSONObject(i).let { callOf(it.getJSONObject("call").toString()) to it.optString("out") } })
            Unit
        }
        override fun sessionClose(session: ULong) { sessions.remove(session.toLong()) }
        override fun systemPrompt(job: String): String = onMain("") { Bots.systemPrompt(app, job(job)) }

        // ---- tools
        override fun tools(): String = safe("[]") {
            JSONArray().apply {
                for (list in listOf(Bots.declarations, Connections.declarations(app, "bots"), Capabilities.botDeclarations(app)))
                    for (i in 0 until list.length()) put(list.getJSONObject(i))
            }.toString()
        }
        override suspend fun runTool(call: String, approved: Boolean, approvedWhat: String?, job: String): String {
            val out = JSONObject()
            try {
                val c = callOf(call); val j = job(job)
                withContext(Dispatchers.Main) {
                    when (c.name) {
                        in Bots.browserTools -> BotBrowser.run(app, j.id, c.name, c.args).let { r -> out.put("out", r.text).put("step", r.step).put("url", r.url).put("waitForUser", r.waitForUser) }
                        in BotFiles.names -> BotFiles.run(app, j.id, j.goal, c.name, c.args).let { r -> out.put("out", r.text).put("step", r.step) }
                        in Trading.names -> out.put("out", Trading.runForBot(app, j.id, c, approved))
                        // the last look before the screen is touched: Atlas may have come to the front since it was approved
                        else -> (if (c.name in ScreenGate.driving) BotRules.ownScreenRefusal(c.name, c.args, front(), app.packageName) else null)?.let { out.put("out", it) }
                            ?: Bots.runPlain(j.id, c).let { r -> out.put("out", r.out).put("step", r.step) }
                    }
                }
            } catch (e: CancellationException) { throw e }
            catch (e: Exception) { Log.w(TAG, "tool", e); out.put("out", "Error: that didn't work (${e.message ?: e.javaClass.simpleName}). It may have been done in part: check before trying again.") }
            return out.toString()
        }
        private suspend fun front(): String? = withContext(Dispatchers.Default) { try { AtlasAccess.instance?.rootInActiveWindow?.packageName?.toString() } catch (_: Exception) { null } }
        override fun labelFor(call: String): String? = safe(null) { callOf(call).let { c -> if (c.name in Trading.names) Trading.stepLabel(c) else Bots.label(c) } }

        /** The facts about a call, and what the app's own rules ask, in the order [Bots] looks at them. */
        override suspend fun look(job: String, call: String): String = try {
            val c = callOf(call); val id = job(job).id
            withContext(Dispatchers.Main) {
                val o = JSONObject()
                when (c.name) {
                    in BotFiles.names -> {}
                    in Bots.browserTools -> {
                        val (label, inForm) = BotBrowser.inspect(app, id, c.name, c.args)
                        val sig = if (c.name in BrowserRules.moneyTools) BotBrowser.signals(app, id, c.name, c.args) else BrowserRules.Signals()
                        val money = BrowserRules.moneyRisk(c.name, sig)
                        val trusted = !money && c.name == "browser_fill_login" && withContext(Dispatchers.IO) { Vault.find(Vault.all(app), c.args.optString("entry")) }
                            ?.let { it.trusted && Vault.siteMatches(it.site, BotBrowser.site()) } == true
                        if (!trusted) BotBrowser.need(id, c.name, c.args, label, inForm, sig)?.let { what ->
                            val kind = if (c.name == "browser_fill_login" && !money) "account" else BotExtras.Rules.guessCategory(BrowserRules.riskText(label, sig) + " " + what)
                            o.put("need", need(what, kind, money, null, label))
                        }
                    }
                    in Trading.names -> Trading.needForBot(app, id, c)?.let { o.put("need", need(it, "purchase", true, "live_trade", null)) }
                    else -> {
                        val label = if (c.name == "tap" || c.name == "long_press") withContext(Dispatchers.Default) { PhoneControl.labelOf(c.args.optInt("element", -1)) } else null
                        val front = if (c.name in ScreenGate.driving) front() else null
                        o.put("label", label).put("frontApp", front)
                        val asks = BotRules.phoneApproval(c.name, c.args, label)
                        o.put("extra", asks)   // the app's own rules (calendar, connections, email, messages); Rust judges its own tools first
                        if (asks == null && !BotRules.approvalControl(label) && BotRules.ownScreenRefusal(c.name, c.args, front, app.packageName) == null)
                            ScreenGate.botHeadsUp(app, id, c.name, c.args)?.let { what ->
                                val stopped = ScreenGate.stops.mustAsk(id)
                                o.put("need", need(what, "screen", stopped, if (stopped) Autonomy.kindFor(app, c.name, c.args, "screen", what) else null, label))
                            }
                    }
                }
                o.toString()
            }
        } catch (e: CancellationException) { throw e }
        catch (e: Exception) { Log.w(TAG, "look", e); "" }   // unreadable on purpose: Rust refuses an action nobody could check
        private fun need(what: String, category: String?, mustAsk: Boolean, kind: String?, label: String?) =
            JSONObject().put("what", what).put("category", category).put("mustAsk", mustAsk).put("kind", kind).put("elementLabel", label)

        override suspend fun approvalExtra(job: String, call: String): String = try { val c = callOf(call); withContext(Dispatchers.Main) { Bots.approvalExtraNow(job(job), c.name, c.args) } }
        catch (e: CancellationException) { throw e } catch (e: Exception) { Log.w(TAG, "extra", e); "(couldn't be read)" }
        override suspend fun labelNow(job: String, call: String): String? = try {
            val c = callOf(call)
            if (c.name in Bots.browserTools) withContext(Dispatchers.Main) { BotBrowser.inspect(app, job(job).id, c.name, c.args).first }
            else withContext(Dispatchers.Default) { PhoneControl.labelOf(c.args.optInt("element", -1)) }
        } catch (e: CancellationException) { throw e } catch (e: Exception) { null }

        // ---- the user
        override fun notify(title: String, body: String, job: String, alert: String) = later { Bots.notifyAlert(job(job), title, body, approval = alert == "approval", browser = alert == "browser") }
        override fun cancelAlert(job: String) = later { Bots.cancelAlert(job(job)) }
        override fun post(markdown: String) = later { Conversation.postFromBot(app, markdown) }
        override suspend fun countdown(what: String): Boolean? = try { Autonomy.countdown(app, what) } catch (e: CancellationException) { throw e } catch (e: Exception) { null }
        override fun batch(pending: String) = later {
            val a = JSONArray(pending)
            val l = List(a.length()) { a.getJSONObject(it) }
            Autonomy.batchNotify(app, l.map { AutonomyRules.Pending(it.optString("ref"), it.optString("what"), it.optString("kind"), it.optBoolean("mustAsk")) },
                l.mapNotNull { p -> p.optJSONObject("approval")?.let { p.optString("ref") to ApprovalId.token(BotJob.approvalOf(it)) } }.toMap())
        }
        override fun offerAlways(kind: String, count: Long) = later { Autonomy.offerAlways(app, kind, count.toInt()) }
        override fun onFinal(job: String) = later { BotBrowser.release(job(job).id) }
        override fun reportFooter(job: String): String = safe("") { BotFileRules.footer(BotFiles.madeBy(app, job(job).id)) }
        override fun voiceMemo(job: String) = later { Bots.sendMemo(job(job)) }
        /** Many small changes in a row are one look at the journal. */
        override fun onEvent(event: String) { if (refreshing.compareAndSet(false, true)) later { refreshing.set(false); Bots.refreshFromRust() } }

        // ---- the device
        override fun slots(): UInt = try { ModelDirector.botSlots(DeviceProfiler.read(app)).coerceAtLeast(1).toUInt() } catch (_: Exception) { 1u }
        override fun deviceId(): String = try { Store.read(app) { it.deviceId } } catch (_: Exception) { "" }
        override fun newId(): String = UUID.randomUUID().toString()

        // ---- the synced bots, skills and policy
        private fun list(l: List<JSONObject>): String = synchronized(l) { JSONArray().apply { l.forEach { put(JSONObject(it.toString())) } }.toString() }
        /** null, not "none", while botx.json can't be read (it's tried again first): his bots' jobs wait for it (014-R3). */
        override fun bots(): String? = onMain<String?>(null) { BotExtras.init(app); if (BotExtras.isClosed()) null else list(BotExtras.specialists) }
        override fun skills(): String = onMain("[]") { list(BotExtras.skills) }
        override fun skillText(skill: String): String = safe("") { BotExtras.Rules.skillText(JSONObject(skill)) }
        override fun specialistNote(botId: String, text: String, forget: Boolean): String = onMain("Error: that couldn't be saved.") { BotExtras.specialistNote(botId, text, forget) }
        override fun legacyAllows(bot: String, tool: String): Boolean = safe(false) { BotExtras.Rules.toolAllowed(if (bot == "null") null else JSONObject(bot), tool) }
        override fun policy(): String? = safe<String?>(null) { BotExtras.policySnapshot().toString() }
        /** False: the user (or sync) changed it meanwhile, so the runtime looks again and nothing of theirs is lost. */
        override fun swapPolicy(old: String, new: String): Boolean = safe(false) { BotExtras.swapPolicy(old, JSONObject(new)) }
        private val prefs get() = app.getSharedPreferences("autonomy", Context.MODE_PRIVATE)
        override fun approvalCounts(): String = safe("{}") { prefs.getString("counts", "{}") ?: "{}" }
        override fun swapApprovalCounts(old: String, new: String): Boolean = safe(false) {
            synchronized(refreshing) { (approvalCounts() == old).also { if (it) prefs.edit().putString("counts", new).apply() } }
        }
        override fun noteDone(what: String, kind: String) = safe(Unit) { Autonomy.noteDone(app, what, kind) }
        override fun draftRecipients(draftId: String): String? = safe(null) { Email.draftTo(draftId)?.let { JSONObject().put("to", it).put("reply", Email.draftIsReply(draftId)).toString() } }

        // ---- triggers
        override suspend fun mailList(folder: String): String = try {
            val a = JSONArray()
            Email.list(app, folder.ifEmpty { "INBOX" }, false, null, 25).messages.forEach { m ->
                a.put(JSONObject().put("uid", MailText.parseId(m.id)?.uid ?: 0L).put("id", m.id).put("from", m.from).put("subject", m.subject).put("unread", m.unread))
            }
            a.toString()
        } catch (e: CancellationException) { throw e } catch (e: Exception) { JSONObject().put("error", (e.message ?: e.toString()).take(200)).toString() }
        override suspend fun quote(symbol: String, account: String): String = try {
            Trading.run(app, "trade_quote", JSONObject().put("symbol", symbol).put("account", account)).out ?: ""
        } catch (e: CancellationException) { throw e } catch (e: Exception) { "Error: ${(e.message ?: e.toString()).take(150)}" }
        override suspend fun claim(key: String): Boolean? = try { withContext(Dispatchers.IO) { Sync.claim(app, key, 10 * 60_000L)?.mine } } catch (e: CancellationException) { throw e } catch (_: Exception) { null }
    }
}
