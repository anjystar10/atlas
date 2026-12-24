package com.anjy.atlas

import org.json.JSONArray
import org.json.JSONObject
import java.io.File
import java.io.IOException
import java.io.InputStream
import java.net.HttpURLConnection
import java.net.URI
import java.net.URL
import java.nio.ByteBuffer
import java.nio.channels.FileChannel
import java.nio.file.Files
import java.nio.file.LinkOption
import java.nio.file.StandardCopyOption
import java.nio.file.StandardOpenOption
import java.security.MessageDigest

/**
 * Atlas's own list of free voices, the same file on both devices (tools/voices.json, written by the PC's side). Every address is a
 * fixed version, with its size and SHA-256. There is no way to add a voice from a recording, on purpose.
 */
class VoiceList(val default: String, val voices: List<Item>) {
    class Part(val path: String, val url: String, val size: Long, val sha: String) {
        /** What it's called on the phone: its content's fingerprint first, so another version never lands on it. */
        val file get() = sha.take(12) + "-" + path
    }
    class Item(val id: String, val name: String, val accent: String, val man: Boolean, val british: Boolean, val engine: String, val about: String, val licence: String, val credit: String,
        /** Everything it needs, its own files first; the rest is shared with others. */
        val files: List<Part>, /** A few seconds of it, among the app's own files. */ val sample: String? = null,
        /** Who made it and what it needs, each with its licence and where to read it. */ val credits: List<String> = listOf(credit)) {
        val size get() = files.sumOf { it.size }
        fun file(end: String) = files.first { it.path.endsWith(end) }
    }

    companion object {
        private val NAME = Regex("[A-Za-z0-9][A-Za-z0-9._-]{0,80}")
        /** The voices an Android phone can run. A part that isn't for Android is left out; a file with a bad name, address or checksum stops it all. */
        fun of(json: String): VoiceList {
            val o = JSONObject(json)
            require(o.getInt("format") == 1) { "a list of voices this version can't read" }
            fun <T> each(a: JSONArray, f: (JSONObject) -> T) = (0 until a.length()).map { f(a.getJSONObject(it)) }
            fun files(a: JSONArray) = each(a) { f ->
                Part(f.getString("path"), f.getString("url"), f.getLong("size"), f.getString("sha256").lowercase()).also {
                    require(NAME.matches(it.path) && it.url.startsWith("https://") && it.size in 1..2_000_000_000 && Regex("[0-9a-f]{64}").matches(it.sha)) { "a file in the list of voices is wrong: ${it.path}" }
                }
            }
            val parts = o.getJSONObject("parts")
            val all = each(o.getJSONArray("voices")) { v ->
                fun thanks(o: JSONObject) = o.getJSONObject("licence").let { "${o.getString("credit")} Licence: ${it.getString("id")}, ${it.getString("url")}" }
                val need = v.getJSONArray("needs").let { a -> (0 until a.length()).map { parts.getJSONObject(a.getString(it)) } }
                    .filter { p -> p.getJSONArray("platforms").let { a -> (0 until a.length()).any { a.getString(it) == "android" } } }
                Item(v.getString("id"), v.getString("name"), v.getString("accent"), v.optString("gender") == "man", v.getString("language") == "en-GB", v.getString("engine"), v.getString("about"),
                    v.getJSONObject("licence").getString("id"), v.getString("credit"), files(v.getJSONArray("files")) + need.flatMap { files(it.getJSONArray("files")) }, v.optJSONObject("sample")?.getString("path")?.let { require(NAME.matches(it)) { "a sample in the list of voices is wrong: $it" }; "voice-samples/$it" }, (listOf(v) + need).map(::thanks))
            }.filter { it.engine == "kokoro" }   // (the engine this version has)
            return VoiceList(o.getString("default"), all)
        }
    }
}

/**
 * The downloaded files, in one folder of Atlas's private storage that isn't backed up. A file appears under its own name only once all of
 * it is here and its checksum is right; until then it's a ".part", which nothing ever reads as a voice. The folder is held to the rules
 * Atlas's other files have since 0.12.4 (OwnFiles): plain names in this one place, never through a link. The AI's file tools can't reach
 * it at all, because they only ever write in a job's folder.
 */
class VoiceStore(private val dir: File) {
    private fun place(name: String): File {
        val f = File(dir, name)
        if (name.isEmpty() || name.startsWith(".") || f.canonicalFile != File(dir.canonicalFile, name) || Files.isSymbolicLink(f.toPath()) || Files.isSymbolicLink(dir.toPath())) throw IOException("that isn't a voice's file")
        return f
    }
    fun file(p: VoiceList.Part) = place(p.file)
    fun part(p: VoiceList.Part) = place(p.file + ".part")
    fun has(p: VoiceList.Part) = try { file(p).length() == p.size } catch (_: IOException) { false }
    fun ready(v: VoiceList.Item) = v.files.all(::has)
    /** Whether the user began to fetch [v]: some of its own file is here. (What it shares with another voice says nothing about it.) */
    fun started(v: VoiceList.Item) = try { has(v.files[0]) || part(v.files[0]).exists() } catch (_: IOException) { false }
    /** How much of [v] is still to come, and how much of a stopped download is kept. */
    fun missing(v: VoiceList.Item) = v.files.filterNot(::has).sumOf { it.size }
    fun begun(v: VoiceList.Item) = v.files.filterNot(::has).sumOf { try { minOf(part(it).length(), it.size) } catch (_: IOException) { 0L } }
    fun free(): Long { var d: File? = dir; while (d != null && !d.exists()) d = d.parentFile; return d?.usableSpace ?: 0 }

    /** Opens the unfinished file to go on writing at [from]; a link in its place is refused. */
    internal fun open(p: VoiceList.Part, from: Long): FileChannel {
        val f = part(p); dir.mkdirs()
        return FileChannel.open(f.toPath(), setOf(StandardOpenOption.WRITE, StandardOpenOption.CREATE, LinkOption.NOFOLLOW_LINKS)).also { it.truncate(from); it.position(from) }
    }
    fun drop(p: VoiceList.Part) { try { part(p).delete() } catch (_: IOException) {} }

    /** The last step: the whole file is read again from the phone, and only the right content gets its name. False: it was wrong, and is gone. */
    internal fun finish(p: VoiceList.Part): Boolean {
        val f = part(p); val ok = f.length() == p.size && sha(f) == p.sha
        if (!ok) { f.delete(); return false }
        Files.move(f.toPath(), file(p).toPath(), StandardCopyOption.ATOMIC_MOVE, StandardCopyOption.REPLACE_EXISTING)
        return true
    }

    /**
     * Removes [v] and what only it needed; what another voice the user has (or has begun) uses stays. The shared parts go first and [v]'s
     * own file last, and only if they went: whatever goes wrong, its Delete button stays. False: something couldn't be removed.
     */
    fun delete(v: VoiceList.Item, list: VoiceList): Boolean {
        val kept = list.voices.filter { it.id != v.id && started(it) }.flatMap { it.files }.map { it.file }.toSet()
        return v.files.drop(1).filter { it.file !in kept }.all(::remove) && remove(v.files[0])
    }
    private fun remove(p: VoiceList.Part) = try { listOf(part(p), file(p)).all { !it.exists() || it.delete() } } catch (_: IOException) { false }

    /** Bytes no voice of the user's needs any more: the model, after a voice's own file was damaged and went. There's a button to free them. */
    fun leftover(list: VoiceList): Long { val kept = list.voices.filter(::started).flatMap { it.files }.flatMap { listOf(it.file, it.file + ".part") }.toSet()
        return dir.listFiles()?.filter { it.isFile && it.name !in kept }?.sumOf { it.length() } ?: 0L }
    fun freeLeftover(list: VoiceList) = list.voices.filterNot(::started).forEach { delete(it, list) }

    /** Files of voices an update took off the list: nobody could delete them any more. */
    fun tidy(list: VoiceList) {
        val known = list.voices.flatMap { it.files }.flatMap { listOf(it.file, it.file + ".part") }.toSet()
        dir.listFiles()?.forEach { if (it.isFile && it.name !in known) it.delete() }
    }

    companion object {
        fun sha(f: File): String {
            val md = MessageDigest.getInstance("SHA-256"); val buf = ByteArray(1 shl 17)
            f.inputStream().use { i -> while (true) { val n = i.read(buf); if (n < 0) break; md.update(buf, 0, n) } }
            return md.digest().joinToString("") { "%02x".format(it) }
        }
    }
}

/**
 * Fetches one voice's files, one after another, going on where a stopped download left off. Plain Java, so the tests run it against a
 * server of their own. Blocking: never on the main thread.
 */
class VoiceFetch(private val store: VoiceStore, private val space: () -> Long = store::free, private val open: (String, Long) -> HttpURLConnection = ::https) {
    class Stopped : IOException("Stopped")
    /** The message is for the user. */
    class Failed(why: String, val again: Boolean = false) : IOException(why)

    /** [progress]: bytes here so far, of all of [v]. [stop] is asked all the time. Throws [Stopped] or [Failed]; what was whole or resumable stays. */
    fun run(v: VoiceList.Item, stop: () -> Boolean, progress: (Long) -> Unit) {
        val all = v.size; val left = store.missing(v) - store.begun(v)
        if (space() < left + SPARE) throw Failed("There isn't enough room: ${v.name} needs ${mb(left + SPARE)} free, and the phone has ${mb(space())}.")
        for (p in v.files) {
            var tries = 0
            while (!store.has(p)) {
                if (stop()) throw Stopped()
                val before = store.part(p).length()
                try { one(p, stop) { progress(all - store.missing(v) + it) } }
                catch (e: Stopped) { throw e }
                catch (e: IOException) {
                    if (e is Failed && !e.again) throw e
                    if (store.part(p).length() > before) tries = 0   // it is getting on, however slowly
                    if (++tries >= TRIES) throw if (e is Failed) e else Failed("The download stopped: the internet dropped out. What's here is kept; press Continue to go on.")
                    for (i in 1..tries * 10) { if (stop()) throw Stopped(); Thread.sleep(PAUSE_MS) }
                }
            }
        }
        progress(all)
    }

    private fun one(p: VoiceList.Part, stop: () -> Boolean, here: (Long) -> Unit) {
        var from = store.part(p).length()
        if (from > p.size) { store.drop(p); from = 0 }
        if (from < p.size) {
            val con = open(p.url, from)
            try {
                val code = con.responseCode
                when {
                    code == 200 -> from = 0   // the server sends it from the start
                    code == 206 && Regex("bytes $from-.*").matches(con.getHeaderField("Content-Range") ?: "") -> {}
                    code == 206 || code == 416 -> { store.drop(p); throw Failed("The download server mixed up the file.", again = true) }
                    code == 429 || code >= 500 -> throw Failed("The download server is busy ($code). Try again later.", again = true)
                    else -> throw Failed("The download server answered $code, so ${p.path} couldn't be fetched.")
                }
                store.open(p, from).use { ch ->
                    con.inputStream.use { copy(it, ch, p, from, stop, here) }
                    ch.force(true)
                }
            } finally { con.disconnect() }
        }
        if (store.part(p).length() < p.size) throw IOException("cut short")
        if (!store.finish(p)) throw Failed("What arrived was damaged, so it was thrown away. Press Download to try again.")
        here(0)
    }
    private fun copy(i: InputStream, ch: FileChannel, p: VoiceList.Part, from: Long, stop: () -> Boolean, here: (Long) -> Unit) {
        val buf = ByteArray(1 shl 16); var at = from
        while (true) {
            if (stop()) throw Stopped()
            val n = i.read(buf); if (n < 0) break
            if (at + n > p.size) { ch.truncate(0); throw Failed("The download server sent something else, so it was thrown away.") }
            val b = ByteBuffer.wrap(buf, 0, n); while (b.hasRemaining()) ch.write(b)
            at += n; here(at)
        }
    }

    companion object {
        /** Left free on the phone after a download. */
        const val SPARE = 200L * 1_000_000
        private const val TRIES = 4
        internal var PAUSE_MS = 200L
        fun mb(n: Long) = "${(n + 500_000) / 1_000_000} MB"

        /** Only ever over https, also where the server sends it on to (the files live on a delivery network). */
        private fun https(url: String, from: Long): HttpURLConnection {
            var at = url
            repeat(6) {
                if (!at.startsWith("https://")) throw Failed("The download server sent Atlas to an unsafe address, so it stopped.")
                val con = URL(at).openConnection() as HttpURLConnection
                con.instanceFollowRedirects = false; con.connectTimeout = 20_000; con.readTimeout = 30_000
                con.setRequestProperty("Accept-Encoding", "identity"); con.setRequestProperty("User-Agent", "Atlas")
                if (from > 0) con.setRequestProperty("Range", "bytes=$from-")
                if (con.responseCode !in listOf(301, 302, 303, 307, 308)) return con
                val to = con.getHeaderField("Location"); con.disconnect()
                at = URI(at).resolve(to ?: throw Failed("The download server sent Atlas nowhere.")).toString()
            }
            throw Failed("The download server kept sending Atlas on.")
        }
    }
}
