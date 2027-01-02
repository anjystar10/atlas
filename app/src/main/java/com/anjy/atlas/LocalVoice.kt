package com.anjy.atlas

import android.app.ActivityManager
import android.content.BroadcastReceiver
import android.content.ComponentName
import android.content.Context
import android.content.Intent
import android.content.IntentFilter
import android.content.ServiceConnection
import android.net.ConnectivityManager
import android.net.NetworkCapabilities
import android.os.Bundle
import android.os.Handler
import android.os.IBinder
import android.os.Looper
import android.os.Message
import android.os.Messenger
import android.os.PowerManager
import android.os.SystemClock
import android.util.Log
import java.io.File
import java.util.concurrent.CompletableFuture
import java.util.concurrent.ConcurrentHashMap
import java.util.concurrent.ExecutionException
import java.util.concurrent.TimeUnit
import java.util.concurrent.TimeoutException

/**
 * Voices that run on this phone, with no key and, once downloaded, no internet (George, first of all). This is Atlas's side: which voices
 * there are, downloading and deleting them, which one is used, and asking VoiceService for each piece of a reply. Voice.kt speaks it like
 * any other voice, so stopping, turning music down, headphones and the finish work the same.
 *
 * Downloads and deletions are for the user's finger only: nothing but the Voices section (VoicesUi.kt) calls [download] and [delete], and
 * the AI's touches never reach that screen (OwnScreen).
 */
object LocalVoice {
    const val ID = "local"
    /**
     * Daniel, the backup voice (King Anjy, 30 December 2026), as an engine of its own in Voice.kt: he speaks when none of the chosen voices can,
     * whether or not he is "in use". Every other downloaded voice still speaks only while it's used (R21-R14).
     */
    const val BACKUP = "backup"
    const val DANIEL = "kokoro-bm_daniel"
    private const val TAG = "AtlasLocalVoice"
    /** The voice is put away this long after it last spoke: long enough for a conversation, short enough that it costs nothing after. */
    const val IDLE_MS = 60_000L
    /** After it failed or was too slow, other voices speak for this long before it's tried again. */
    private const val REST_MS = 10 * 60_000L
    private val main = Handler(Looper.getMainLooper())

    @Volatile private var cached: VoiceList? = null
    /** Atlas's list of voices (in the app itself, so it's the one this version was tested with). */
    fun list(ctx: Context): VoiceList = cached ?: VoiceList.of(ctx.assets.open("voices.json").use { String(it.readBytes()) }).also { cached = it }
    fun store(ctx: Context) = VoiceStore(File(ctx.noBackupFilesDir, "voices"))
    fun item(ctx: Context, id: String?) = list(ctx).voices.firstOrNull { it.id == id }

    /** Why this phone can't run these voices, in a sentence, or null. */
    fun unfit(ctx: Context): String? { val p = DeviceProfiler.read(ctx); return VoiceRules.unfit(if (roomy) 0 else p.totalRamMb, p.abi) }
    /** The emulator has less memory than any phone this is offered on: its test sets this once it has seen the refusal. */
    internal var roomy = false

    // ---------------------------------------------------------------- which one speaks

    /** The voice the user pressed Use on, if all of it is here. A downloaded voice never speaks by itself, not even when every other voice fails. Its
     *  setting is its own: Use, Stop Using and Delete touch none of his others (0.12.5, if he goes back to it, finds them as they were). */
    fun used(ctx: Context): VoiceList.Item? = try { chosen(ctx)?.takeIf { store(ctx).ready(it) } } catch (e: Exception) { Log.w(TAG, "voices", e); null }
    /** The same, even if a file of it has gone missing or bad. */
    fun chosen(ctx: Context): VoiceList.Item? = try { Store.getString(ctx, "voice_local")?.takeIf { it.isNotEmpty() }?.let { item(ctx, it) } } catch (e: Exception) { null }
    fun use(ctx: Context, id: String?) {
        Store.putString(ctx, "voice_local", id ?: "")
        restUntil = 0L; problem = null
        if (id == null) release()
    }
    @Volatile private var restUntil = 0L
    /** Why it last couldn't speak, for Me; and how fast it was ("2.4 s of speech took 1.1 s to make"). */
    @Volatile var problem: String? = null; private set
    @Volatile var speed: String? = null; private set

    /** Daniel, if all of him is on this phone. */
    fun backup(ctx: Context): VoiceList.Item? = try { item(ctx, DANIEL)?.takeIf { store(ctx).ready(it) } } catch (e: Exception) { Log.w(TAG, "backup voice", e); null }
    /** A chosen voice failed, so Daniel is loaded and gets ready whenever he's talked to for the next [NEEDED_MS]; the rest of the time he takes no memory. */
    fun needed(ctx: Context) { val first = System.currentTimeMillis() - neededAt > IDLE_MS; neededAt = System.currentTimeMillis(); if (first) getReady(ctx) }
    @Volatile private var neededAt = 0L
    private const val NEEDED_MS = 10 * 60_000L
    /** Who should be loaded while he talks: the voice in use; Daniel when he's the only one who can answer, or was just needed. */
    private fun next(ctx: Context) = used(ctx)?.takeIf { available(ctx) } ?: backup(ctx)?.takeIf { System.currentTimeMillis() - neededAt < NEEDED_MS || Voice.engine(ctx) == null }

    // ---- Daniel is offered once, the first time he was needed and wasn't there; he is only ever downloaded by the user's own press
    /** A reply couldn't be spoken. */
    fun wanted(ctx: Context) { if (backup(ctx) == null && unfit(ctx) == null && Store.getString(ctx, OFFER).isNullOrEmpty()) { Store.putString(ctx, OFFER, "due"); main.post { onOffer?.invoke() } } }
    fun offerDue(ctx: Context) = Store.getString(ctx, OFFER) == "due" && backup(ctx) == null && job == null
    fun offered(ctx: Context) = Store.putString(ctx, OFFER, "made")
    /** The app on screen, to make the offer at once. */
    var onOffer: (() -> Unit)? = null
    private const val OFFER = "voice_backup_offer"

    /** Ready to speak now: chosen, downloaded, and not resting after a failure. Cheap: safe on the main thread. */
    fun available(ctx: Context) = System.currentTimeMillis() >= restUntil && used(ctx) != null

    /** The user's list of names and how they're said, one to a line: "Anjy = AN-jee". */
    fun namesText(ctx: Context) = Store.getString(ctx, "voice_names") ?: ""
    fun setNames(ctx: Context, text: String) = Store.putString(ctx, "voice_names", text.trim())
    fun names(ctx: Context) = VoiceRules.names(namesText(ctx))

    // ---------------------------------------------------------------- the line to VoiceService

    private var remote: Messenger? = null
    private var binding: CompletableFuture<Messenger>? = null
    private val asked = VoiceRules.Asked<Bundle>()
    private var seq = 0
    private var pace = VoiceRules.Pace()
    private var app: Context? = null
    /** The number of the voice's process, to end it by force if it hangs. */
    @Volatile private var pid = 0
    /** The tests' way to be patient with a slow emulator. */
    internal var patience = 1.0

    private val replies = Messenger(Handler(Looper.getMainLooper()) { m -> pid = m.data?.getInt("pid") ?: 0; asked.answer(m.arg1, m.data); true })
    private val conn = object : ServiceConnection {
        override fun onServiceConnected(n: ComponentName?, b: IBinder?) { synchronized(this@LocalVoice) { val m = Messenger(b); remote = m; binding?.complete(m)
            try { m.send(Message.obtain(null, VoiceService.HELLO, 0, 0).apply { replyTo = replies }) } catch (_: Exception) {} } }
        override fun onServiceDisconnected(n: ComponentName?) {
            Log.w(TAG, "the voice's process died")
            asked.drop(IllegalStateException("it stopped; the phone may have run out of memory")); release()
        }
    }
    private val idle = object : Runnable { override fun run() { if (Voice.busy || !asked.none) main.postDelayed(this, IDLE_MS) else release() } }
    private val dark = object : BroadcastReceiver() { override fun onReceive(c: Context?, i: Intent?) { if (!Voice.busy) release() } }

    @Synchronized private fun connect(ctx: Context): CompletableFuture<Messenger> {
        binding?.let { return it }
        val a = ctx.applicationContext; val f = CompletableFuture<Messenger>(); binding = f; app = a
        if (!a.bindService(Intent(a, VoiceService::class.java), conn, Context.BIND_AUTO_CREATE)) f.completeExceptionally(IllegalStateException("its engine didn't start"))
        a.registerReceiver(dark, IntentFilter(Intent.ACTION_SCREEN_OFF))
        return f
    }
    /** Puts the voice away: its process ends and all its memory is free again. */
    @Synchronized fun release() {
        main.removeCallbacks(idle); asked.drop(InterruptedException("stopped"))   // (Android says nothing more about a process we let go of, so nor will it)
        binding?.completeExceptionally(InterruptedException("stopped"))
        val a = app ?: return
        app = null; remote = null; binding = null; pid = 0
        try { a.unbindService(conn) } catch (_: Exception) {}
        try { a.unregisterReceiver(dark) } catch (_: Exception) {}
    }
    /** It hangs: ended by force, so the next try starts afresh and nothing goes on working the battery. */
    private fun kill() {
        val p = pid; release(); pid = 0
        if (p > 0) android.os.Process.killProcess(p)
    }
    /** For the tests, and Health: whether a voice is in memory. */
    val loaded: Boolean @Synchronized get() = binding != null
    internal val asking get() = !asked.none

    private val starting = Any()
    /**
     * [connect], once the process that was put away is really gone. It ends itself a moment after it's let go of; asked again in that
     * moment, Android starts the voice inside the dying process, sees it die, and tries again only a second to half a minute later. He
     * would be given up on as too slow, and rest ten minutes. Not on the main thread.
     */
    private fun afresh(ctx: Context): CompletableFuture<Messenger> = synchronized(starting) {
        val by = SystemClock.uptimeMillis() + 2_000
        while (!loaded) {   // (nobody holds it, so whatever still runs is the old one)
            val old = ctx.getSystemService(ActivityManager::class.java).runningAppProcesses?.firstOrNull { it.processName.endsWith(":voice") } ?: break
            android.os.Process.killProcess(old.pid)
            if (SystemClock.uptimeMillis() > by) break
            Thread.sleep(20)
        }
        connect(ctx)
    }

    private fun request(ctx: Context, what: Int, v: VoiceList.Item, more: Bundle): Pair<Int, CompletableFuture<Bundle>> {
        val m = afresh(ctx).get(10, TimeUnit.SECONDS); val st = store(ctx)
        more.putString("voice", v.id); more.putString("engine", v.engine); more.putBoolean("british", v.british)
        more.putStringArrayList("files", ArrayList(v.files.map { st.file(it).path })); more.putStringArrayList("shas", ArrayList(v.files.map { it.sha })); more.putInt("threads", VoiceRules.threads(DeviceProfiler.read(ctx).bigCores))
        val (id, f) = synchronized(this) {
            if (remote !== m) throw InterruptedException("stopped")   // put away meanwhile: nobody there would answer
            val n = ++seq; n to asked.ask(n) { m.send(Message.obtain(null, what, n, 0).apply { data = more; replyTo = replies }) }
        }
        main.removeCallbacks(idle); main.postDelayed(idle, IDLE_MS)
        return id to f
    }

    /** Someone started talking to Atlas, so an answer is coming: the voice loads meanwhile. Returns at once. */
    fun getReady(ctx: Context) {
        val a = ctx.applicationContext
        Thread { try { val v = next(a); if (v != null && refusal(a) == null) request(a, VoiceService.LOAD, v, Bundle()) } catch (e: Exception) { Log.w(TAG, "getting ready", e) } }.start()
    }
    private fun refusal(ctx: Context): String? { val p = DeviceProfiler.read(ctx); return VoiceRules.notNow(if (loaded || roomy) -1 else p.availRamMb, p.lowRamLineMb, p.thermal) }

    /** One piece of speech, as (rate, 16-bit mono sound). [first]: it opens a reply. Blocking. */
    fun speech(ctx: Context, text: String, first: Boolean, backup: VoiceList.Item? = null): Pair<Int, ByteArray> {
        // (Daniel as the backup never rests: nobody is left to speak for him, and a slow voice is better than none)
        val v = backup ?: used(ctx) ?: throw IllegalStateException("no voice is downloaded")
        val out = File(ctx.cacheDir, "voice-${System.nanoTime()}.pcm"); var id = 0
        try {
            refusal(ctx)?.let { throw IllegalStateException(it) }
            if (first) pace = VoiceRules.Pace()
            request(ctx, VoiceService.LOAD, v, Bundle()).second.get((VoiceRules.LOAD_WAIT_MS * minOf(patience, 3.0)).toLong(), TimeUnit.MILLISECONDS).let { r ->
                // a file that went bad since it came is removed, so the voice counts as not downloaded and can be fetched again
                r.getString("damaged")?.let { bad -> store(ctx).let { st -> v.files.filter { st.file(it).path == bad }.forEach { st.file(it).delete() } }; said[v.id] = "One of its files was damaged, so it was removed. Download it again." }
                r.getString("error")?.let { throw IllegalStateException(it) }
            }
            val (n, f) = request(ctx, VoiceService.SPEAK, v, Bundle().apply { putString("text", text); putString("out", out.path); putBundle("names", Bundle().apply { names(ctx).forEach { (n, how) -> putString(n, how) } }) }); id = n
            val r = f.get((VoiceRules.waitMs(first, text.length) * patience).toLong(), TimeUnit.MILLISECONDS)
            r.getString("error")?.let { throw if (it == "stopped") InterruptedException(it) else IllegalStateException(it) }
            val pcm = out.readBytes(); val rate = r.getInt("rate"); val plays = pcm.size / 2 * 1000L / rate; val made = r.getLong("ms")
            speed = "%.1f s of speech took %.1f s to make".format(java.util.Locale.US, plays / 1000.0, made / 1000.0)
            Log.i(TAG, "${v.id}: ${text.length} letters, $speed")
            // this piece is fine to play; if the phone can't keep up, the next ones come from another voice
            if (backup != null) {} else if (pace.tooSlow((made / patience).toLong(), plays)) { rest("it's too slow on this phone ($speed)") } else problem = null
            return rate to pcm
        } catch (e: InterruptedException) { throw e }
        catch (e: Exception) {
            if (e is ExecutionException && e.cause is InterruptedException) throw e.cause!!   // put away, not failed
            val why = when (e) { is TimeoutException -> "it took too long to answer"; is ExecutionException -> e.cause?.message; else -> e.message } ?: e.javaClass.simpleName
            if (e is TimeoutException) kill() else if (id != 0) call(VoiceService.CANCEL, id)
            if (backup == null) rest(why)
            throw IllegalStateException(why)
        } finally { out.delete() }
    }
    private fun rest(why: String) { problem = why; restUntil = System.currentTimeMillis() + REST_MS }
    @Synchronized private fun call(what: Int, id: Int) { try { remote?.send(Message.obtain(null, what, id, 0)) } catch (_: Exception) {} }

    /** Stop at once: whatever is being made is dropped, down in the engine. The voice stays loaded for the next thing to say. */
    fun hush() {
        val n = synchronized(this) { seq }
        if (asked.none) return
        call(VoiceService.CANCEL, n)
    }

    /** A bot's voice memo is made with nobody listening, so with the screen off this voice stays put away. */
    fun mayMakeFiles(ctx: Context) = try { ctx.getSystemService(PowerManager::class.java).isInteractive } catch (_: Exception) { false }

    // ---------------------------------------------------------------- downloads: only ever from the user's press

    class Job(val id: String) { @Volatile var here = 0L; @Volatile var stop = false }
    @Volatile var job: Job? = null; private set
    /** What to tell the user about a voice's last download, by its id. */
    val said = ConcurrentHashMap<String, String>()
    /** How the tests point it at a server of their own. */
    internal var fetcher: (VoiceStore) -> VoiceFetch = { VoiceFetch(it) }

    /** On mobile data, or any network Android counts as costing money. */
    fun metered(ctx: Context) = mobile?.invoke() ?: try { ctx.getSystemService(ConnectivityManager::class.java).isActiveNetworkMetered } catch (_: Exception) { false }

    /** The same for a network that is really there: with none at all Android says "costs money", and a download only waits for it. */
    private fun onMobile(ctx: Context) = mobile?.invoke() ?: try {
        val cm = ctx.getSystemService(ConnectivityManager::class.java); cm.activeNetwork?.let { cm.getNetworkCapabilities(it) }?.hasCapability(NetworkCapabilities.NET_CAPABILITY_NOT_METERED) == false
    } catch (_: Exception) { false }
    /** The tests' way to go from Wi-Fi to mobile data. */
    internal var mobile: (() -> Boolean)? = null

    /** Starts (or goes on with) a download. [agreed]: he said yes to mobile data; if not, it stops when Wi-Fi goes and only mobile data is left. One at a time. [done] runs on the main thread, however it ends. */
    @Synchronized fun download(ctx: Context, v: VoiceList.Item, agreed: Boolean = false, done: () -> Unit) {
        if (job != null) return
        val a = ctx.applicationContext; val j = Job(v.id); job = j; said.remove(v.id)
        Thread({
            var left = false   // Wi-Fi is gone
            try {
                unfit(a)?.let { throw VoiceFetch.Failed(it) }
                val st = store(a); st.tidy(list(a))
                fetcher(st).run(v, { if (!agreed && !left && onMobile(a)) left = true; j.stop || left }) { j.here = it }
            } catch (_: VoiceFetch.Stopped) { if (left && !j.stop) said[v.id] = "Wi-Fi went away, so the download stopped before using mobile data. What's here is kept; press Continue to go on." }
            catch (e: Exception) { Log.w(TAG, "download", e); said[v.id] = (e as? VoiceFetch.Failed)?.message ?: "The download didn't work: ${e.message ?: e.javaClass.simpleName}." }
            finally { job = null; main.post(done) }
        }, "atlas-voice-download").start()
    }
    fun cancel() { job?.stop = true }

    /** Deletes a voice. If it was the one in use, the voices from before speak again. Not while something downloads: it may share its files. */
    @Synchronized fun delete(ctx: Context, v: VoiceList.Item) {
        if (job != null) return
        if (Store.getString(ctx, "voice_local") == v.id) { Voice.hush(); use(ctx, null) } else if (v.id == DANIEL) { Voice.hush(); release() }
        if (store(ctx).delete(v, list(ctx))) said.remove(v.id) else said[v.id] = "Not all of it could be removed. Press Delete again in a moment."
    }
    /** What's left of voices that are gone, in bytes, and the way to be rid of it. */
    fun leftover(ctx: Context) = if (job != null) 0L else store(ctx).leftover(list(ctx))
    @Synchronized fun freeLeftover(ctx: Context) { if (job == null) store(ctx).freeLeftover(list(ctx)) }
}
