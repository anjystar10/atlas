package com.anjy.atlas

import android.content.Context
import android.os.Handler
import android.os.HandlerThread
import android.os.Looper
import android.util.Log

/**
 * What every Atlas Mind on screen shows: gathered from Atlas's own lists (MindData.kt turns them into clusters) whenever
 * bots, reminders, memories, devices or connections change, and only while a Mind is on screen. Views read [parts] and
 * [shape]; they never look at the lists themselves.
 */
object Mind {
    @Volatile var parts: List<MindData.Part> = MindData.partsFrom(); private set
    private val main by lazy { Handler(Looper.getMainLooper()) }
    /** Gathering and the still picture (MindStill) happen here, never on the main thread. */
    internal val worker by lazy { Handler(HandlerThread("atlas-mind", android.os.Process.THREAD_PRIORITY_BACKGROUND).apply { start() }.looper) }
    private val views = LinkedHashSet<MindView>()

    val needs get() = parts[MindData.BOTS].needs
    val busy get() = parts[MindData.BOTS].busy

    /** What Atlas is doing now, for a Mind to show. [listening]: the microphone is waiting for the user. */
    fun doing(listening: Boolean): MindState = when {
        listening -> MindState.LISTENING
        Voice.speaking -> MindState.SPEAKING
        Conversation.busy -> if (Conversation.usingPhone) MindState.WORKING else MindState.THINKING
        else -> MindState.IDLE
    }

    private val made = arrayOfNulls<Pair<String, MindShape>>(2)
    /** The points and lines for the clusters as they are now; built once for each size, however many Minds show it. */
    fun shape(full: Boolean): MindShape = synchronized(made) {
        val now = parts; val key = MindData.shapeOf(now); val i = if (full) 1 else 0
        (made[i]?.takeIf { it.first == key } ?: (key to MindShape.build(now, !full)).also { made[i] = it }).second
    }

    // ---- main thread
    private val onChange: () -> Unit = { ctx?.let { soon(it) } }
    private var ctx: Context? = null
    internal fun add(v: MindView) {
        val first = views.isEmpty(); views.add(v); ctx = v.context.applicationContext
        if (first) { Bots.listen(onChange); Sync.listen(onChange); Link.listen(onChange); Connections.onChange(onChange) }
        soon(v.context)
    }
    internal fun remove(v: MindView) {
        if (!views.remove(v) || views.isNotEmpty()) return
        Bots.unlisten(onChange); Sync.unlisten(onChange); Link.unlisten(onChange); Connections.offChange(onChange)
    }

    /** Reduce Motion was switched: every Mind on screen follows. */
    fun hold(on: Boolean) = views.forEach { it.still = on }

    private val lookAgain = Runnable { ctx?.let { soon(it) } }
    private var asked = false
    /** Looks again, a moment from now: many changes at once (a sync) are one look. */
    fun soon(c: Context) {
        val app = c.applicationContext
        main.post {
            if (asked || views.isEmpty()) return@post
            asked = true
            main.postDelayed({
                asked = false
                val jobs = Bots.jobs.map { MindData.Job(it.state, it.specialist ?: it.bot, it.parent) }
                worker.post {
                    val p = try { MindData.partsFrom(gather(app, jobs)) } catch (e: Exception) { Log.w(MindView.TAG, "gathering", e); return@post }
                    main.post { parts = p; views.toList().forEach { it.changed() } }
                }
            }, 200)
        }
    }

    private fun <T> list(f: () -> List<T>): List<T> = try { f() } catch (e: Exception) { Log.w(MindView.TAG, "one list", e); emptyList() }

    /** This phone and the linked ones, "Online" only for one that is at this moment (looked at again when the list is opened). */
    internal fun devices() = listOf(MindData.Named("This phone")) + list { Link.peers.map { MindData.Named(it.name.ifBlank { it.platform }, if (it.online) "Online" else "Seen ${Link.ago(it.ago)}") } }

    private fun gather(c: Context, jobs: List<MindData.Job>): MindData.Src {
        val (memories, tasks) = Store.read(c) { s -> s.memories.map { it.text } to s.tasks.map { t -> MindData.Task(Plain.memory(t.title), t.status, t.startAt, t.startAt?.let { "${Brain.dayLabel(it).replaceFirstChar { x -> x.uppercase() }} ${Reminders.fmt(it)}" } ?: "") } }
        return MindData.Src(memories, tasks, com.anjy.atlas.core.Engine.OPEN,
            bots = list { BotExtras.specialists.toList().map { MindData.Named(it.optString("name"), id = it.optString("id")) } }, jobs = jobs, waiting = BotRules.WAITING_ON_USER, running = BotRules.RUNNING,
            accounts = list { Trading.accounts(c).map { MindData.Named(it.optString("name").ifBlank { it.optString("id") }, if (it.optString("mode") == "live") "Live" else "Paper") } },
            devices = devices(), pcWaits = try { LinkTasks.waiting(c).isNotEmpty().also { main.removeCallbacks(lookAgain); if (it) main.postDelayed(lookAgain, 60_000) } } catch (e: Exception) { false },   // (looked at again: a PC goes offline without a word)
            apps = list { listOfNotNull(Email.account(c)?.let { MindData.Named("Email · ${it.email}") }) + Connections.servers(c).map { MindData.Named(it.name) } + Connections.apis(c).map { MindData.Named(it.name) } })
    }
}
