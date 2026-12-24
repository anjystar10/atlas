package com.anjy.atlas

import java.io.File
import java.io.IOException
import java.io.OutputStream
import java.nio.channels.Channels
import java.nio.channels.FileChannel
import java.nio.file.Files
import java.nio.file.LinkOption
import java.nio.file.StandardOpenOption

/**
 * Atlas's own files (its settings, chats, keys, logs) are off limits to its AI, whatever was approved and whatever the
 * autonomy level says: they say what Atlas may do without asking. The PC's copy of the idea is desktop/ownfolder.js.
 *
 * On Android no app can write in another's private folder, and Atlas asks for no access to the phone's files, so the
 * AI can only reach files through Atlas's own tools. Those write in exactly one kind of place: "bot/<a job>/<a file>"
 * inside Atlas's private folder. Every file a bot, a web page, an email or a connection names is written and removed
 * through here, and this holds them to that place, judged by where the path really leads (links and ".." undone).
 *
 * The other way out is a link handed to Android to open ([linkRefusal]): web and app links are fine, addresses of files
 * and of Android's own parts aren't.
 */
object OwnFiles {
    /** The message is a sentence for the AI. An IOException, so a caller that only knows "couldn't write" still stops. */
    class Refused(why: String) : IOException(why)

    private const val OWN = "that's outside this job's folder, among Atlas's own files, so Atlas's AI can't touch it, whatever was approved."
    /** Folders beside the jobs' that Atlas keeps itself: the trading log, and what the user sent in the chat. */
    private val KEPT = setOf("trading", "uploads")

    /** The folder of the job [id] inside [files] (Atlas's private folder). */
    fun jobDir(files: File, id: String): File = File(files, "bot/${BrowserRules.safeFileName(id, "job")}")

    /** The real place of [f] when it's a plain file name in a job's folder inside [files] (Atlas's private folder). Throws [Refused] otherwise. */
    fun place(files: File, f: File): File {
        val job = f.absoluteFile.parentFile?.name ?: throw Refused(OWN)
        if (job.isEmpty() || job.startsWith(".") || job.lowercase() in KEPT || f.name.isEmpty() || f.name.startsWith(".")) throw Refused(OWN)
        val want = File(files.canonicalFile, "bot${File.separator}$job${File.separator}${f.name}")
        if (f.canonicalFile != want) throw Refused(OWN)   // elsewhere, or a link on the way
        // a link to something that isn't there yet doesn't show in the real path: writing would make it, wherever that is
        var up: File? = want; repeat(3) { if (up != null && Files.isSymbolicLink(up!!.toPath())) throw Refused(OWN); up = up?.parentFile }
        return want
    }

    /**
     * Writes [f] through [put], making the job's folder; [append]: adds to the end. The file is opened first, then its
     * place is checked again, and only then is it changed: what it held stays when the answer is no.
     */
    fun write(files: File, f: File, append: Boolean = false, put: (OutputStream) -> Unit): File {
        val at = place(files, f)
        at.parentFile?.mkdirs()
        FileChannel.open(at.toPath(), setOf(StandardOpenOption.WRITE, StandardOpenOption.CREATE, LinkOption.NOFOLLOW_LINKS)).use { ch ->
            place(files, f)
            // one file under several names: the other could be one of Atlas's (a phone that can't say has none)
            val names = try { (Files.getAttribute(at.toPath(), "unix:nlink", LinkOption.NOFOLLOW_LINKS) as? Number)?.toInt() ?: 1 } catch (_: Exception) { 1 }
            if (names > 1) throw Refused(OWN)
            if (append) ch.position(ch.size()) else ch.truncate(0)
            Channels.newOutputStream(ch).let { put(it); it.flush() }
        }
        return at
    }
    fun write(files: File, f: File, text: String, append: Boolean = false): File = write(files, f, append) { it.write(text.toByteArray()) }

    /** Removes a file a tool made (a download cut short), under the same rule. False when it may not or couldn't. */
    fun remove(files: File, f: File): Boolean = try { place(files, f).delete() } catch (_: IOException) { false }

    /** Kinds of address that name a file or a part of Android, not a page or an app's link. */
    private val NOT_LINKS = setOf("file", "content", "package", "intent", "android-app", "android.resource", "jar", "javascript", "data")
    /** Why the AI may not have Android open [url], or null. Android's own files and Atlas's are reached by such addresses, never by web or app links. */
    fun linkRefusal(url: String): String? {
        val kind = url.trim().substringBefore(':', "").trim().lowercase()
        return if (kind in NOT_LINKS) "that isn't a web or app link but the address of a file or a part of the phone, so it was NOT opened." else null
    }
}
