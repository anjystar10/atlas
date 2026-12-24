package com.anjy.atlas

import java.io.File
import java.net.HttpURLConnection
import java.net.InetAddress
import java.net.ServerSocket
import java.net.Socket
import java.net.URL
import java.util.concurrent.CopyOnWriteArrayList
import kotlin.concurrent.thread

/** A small web server on this machine that hands out files and misbehaves when told to: the download tests' stand-in for the real one. */
class StandInServer : AutoCloseable {
    private val socket = ServerSocket(0, 20, InetAddress.getByName("127.0.0.1"))
    val files = HashMap<String, ByteArray>()
    /** Hang up after this many bytes of a body (once, unless [cutAlways]). */
    @Volatile var cutAt = -1; @Volatile var cutAlways = false
    @Volatile var ignoreRange = false; @Volatile var status = 0
    /** Milliseconds to wait after each 16 KB, to be caught in the middle. */
    @Volatile var slow = 0L
    /** Every request: "name from-byte". */
    val asked = CopyOnWriteArrayList<String>()

    init { thread(isDaemon = true) { while (!socket.isClosed) { val s = try { socket.accept() } catch (_: Exception) { break }; thread(isDaemon = true) { try { s.use(::answer) } catch (_: Exception) {} } } } }

    private fun answer(s: Socket) {
        val r = s.getInputStream().bufferedReader(); val name = (r.readLine() ?: return).split(' ')[1].substringAfterLast('/')
        var from = 0
        while (true) { val h = r.readLine() ?: break; if (h.isEmpty()) break; if (h.startsWith("Range:", true)) from = h.substringAfter("bytes=").substringBefore('-').trim().toInt() }
        asked.add("$name $from")
        val o = s.getOutputStream(); val body = files[name]
        fun head(code: Int, more: String) = o.write("HTTP/1.1 $code X\r\n${more}Connection: close\r\n\r\n".toByteArray())
        if (status != 0) { head(status, "Content-Length: 0\r\n"); return }
        if (body == null) { head(404, "Content-Length: 0\r\n"); return }
        if (ignoreRange) from = 0
        if (from > 0) head(206, "Content-Range: bytes $from-${body.size - 1}/${body.size}\r\nContent-Length: ${body.size - from}\r\n") else head(200, "Content-Length: ${body.size}\r\n")
        var at = from
        while (at < body.size) {
            val stop = if (cutAt >= 0) minOf(body.size, from + cutAt) else body.size
            val n = minOf(1 shl 14, stop - at)
            if (n <= 0) { if (!cutAlways) cutAt = -1; o.flush(); return }
            o.write(body, at, n); at += n; if (slow > 0) { o.flush(); Thread.sleep(slow) }
        }
        o.flush()
    }

    /** What VoiceFetch opens instead of the real address. */
    fun open(url: String, from: Long): HttpURLConnection = (URL("http://127.0.0.1:${socket.localPort}/" + url.substringAfterLast('/')).openConnection() as HttpURLConnection).apply {
        connectTimeout = 5_000; readTimeout = 10_000; if (from > 0) setRequestProperty("Range", "bytes=$from-") }
    fun fetch(store: VoiceStore, space: Long = Long.MAX_VALUE / 2) = VoiceFetch(store, { space }, ::open)
    override fun close() = socket.close()

    companion object {
        /** A made-up voice: its own small file, and a bigger one it may share. */
        fun part(name: String, body: ByteArray): VoiceList.Part { val f = File.createTempFile("sha", null); return try { f.writeBytes(body); VoiceList.Part(name, "https://example.test/$name", body.size.toLong(), VoiceStore.sha(f)) } finally { f.delete() } }
        fun voice(id: String, vararg files: VoiceList.Part, sample: String? = null) = VoiceList.Item(id, id.replaceFirstChar { it.uppercase() }, "British", true, true, "kokoro", "Made up", "MIT", "Nobody", files.toList(), sample)
    }
}
