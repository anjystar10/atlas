package com.anjy.atlas

import android.app.Instrumentation
import android.content.Intent
import android.os.SystemClock
import org.json.JSONArray
import org.json.JSONObject
import java.net.InetAddress
import java.net.ServerSocket
import java.util.concurrent.CopyOnWriteArrayList
import java.util.concurrent.atomic.AtomicInteger
import kotlin.concurrent.thread

/**
 * R35-R3: the real [Conversation] and [Voice.Reply], joined as in the app, with a pretend Gemini on this phone (127.0.0.1) and a pretend voice.
 * The key is made up, nothing leaves the phone, and the only tool used writes a line in this emulator's own Log.
 */
object ConversationOnDevice {
    /** Answers streamGenerateContent with the next of [answers]: parts, each after its wait. */
    private class PretendGemini : AutoCloseable {
        class Part(val wait: Long, val part: JSONObject)
        private val socket = ServerSocket(0, 5, InetAddress.getByName("127.0.0.1")); val at = "http://127.0.0.1:${socket.localPort}/models/"
        val asked = CopyOnWriteArrayList<JSONObject>(); val answers = ArrayDeque<List<Part>?>(); @Volatile var broke = false
        init { thread(isDaemon = true) { while (!socket.isClosed) { val s = try { socket.accept() } catch (_: Exception) { break }
            thread(isDaemon = true) { try { s.use {
                val i = s.getInputStream(); val head = StringBuilder(); while (!head.endsWith("\r\n\r\n")) { val c = i.read(); if (c < 0) return@use; head.append(c.toChar()) }
                val n = Regex("(?i)content-length: (\\d+)").find(head)!!.groupValues[1].toInt(); val body = ByteArray(n); var got = 0; while (got < n) { val k = i.read(body, got, n - got); if (k < 0) return@use; got += k }
                val o = s.getOutputStream(); val parts = synchronized(answers) { asked.add(JSONObject(String(body))); if (answers.isEmpty()) listOf(text(0, "Nothing more.")) else answers.removeFirst() }
                if (parts == null) { val e = """{"error":{"code":400,"message":"no such thing"}}"""; o.write("HTTP/1.1 400 X\r\nContent-Type: application/json\r\nContent-Length: ${e.length}\r\nConnection: close\r\n\r\n$e".toByteArray()); o.flush(); return@use }
                o.write("HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n".toByteArray()); o.flush()
                parts.forEachIndexed { k, p -> Thread.sleep(p.wait); val c = JSONObject().put("content", JSONObject().put("role", "model").put("parts", JSONArray().put(p.part))); if (k == parts.lastIndex) c.put("finishReason", "STOP")
                    o.write("data: ${JSONObject().put("candidates", JSONArray().put(c))}\r\n\r\n".toByteArray()); o.flush() }
            } } catch (_: Exception) { broke = true } }
        } } }
        fun next(vararg a: List<Part>?) = synchronized(answers) { asked.clear(); answers.clear(); broke = false; a.forEach { answers.addLast(it) } }
        /** Everything he is quoted as saying in the last request. */
        fun words(k: Int = asked.lastIndex): String { val c = asked[k].getJSONArray("contents"); val sys = asked[k].optJSONObject("systemInstruction")?.toString() ?: ""
            return (0 until c.length()).map { c.getJSONObject(it) }.filter { it.optString("role") == "user" }.joinToString("\n") + sys }
        override fun close() = socket.close()
    }
    private fun text(wait: Long, t: String) = PretendGemini.Part(wait, JSONObject().put("text", t))
    private fun call(wait: Long, name: String, args: JSONObject) = PretendGemini.Part(wait, JSONObject().put("functionCall", JSONObject().put("name", name).put("args", args)))

    fun run(ins: Instrumentation, check: (String, Boolean, Any?) -> Unit) {
        val ctx = ins.targetContext; val g = PretendGemini(); val said = CopyOnWriteArrayList<String>()
        fun <T> main(f: () -> T): T { var r: Result<T>? = null; ins.runOnMainSync { r = runCatching(f) }; return r!!.getOrThrow() }
        fun until(ms: Long, f: () -> Boolean): Boolean { val end = SystemClock.uptimeMillis() + ms; while (SystemClock.uptimeMillis() < end) { if (f()) return true; SystemClock.sleep(20) }; return f() }
        fun reply() = main { Conversation.messages.last { !it.fromUser } }
        fun idle(ms: Long = 20_000) = until(ms) { main { !Conversation.busy } }
        fun quiet(ms: Long = 30_000) = until(ms) { main { !Conversation.busy && !Voice.busy } }
        val dones = AtomicInteger(); val key = "AIza-made-up-for-the-test-1111111111111"; val was = Store.getString(ctx, "gemini_endpoint") ?: ""; val chosen = Store.getString(ctx, "provider") ?: ""
        fun ask(q: String, spoken: Boolean = true) = main { Conversation.send(ctx, q, spoken = spoken, onSpoken = { dones.incrementAndGet() }) }
        fun fresh() { main { Conversation.stop(); Voice.hush(); Conversation.clear(ctx) }; SystemClock.sleep(200); said.clear(); dones.set(0) }
        try {
            Providers.addKey(ctx, "gemini", key); Store.putString(ctx, "gemini_endpoint", g.at); Store.putString(ctx, "provider", "gemini")
            // a voice that says what it was asked, 40 ms a letter, its sound arriving four times faster than it plays
            var first = 100L
            Voice.standIn = Speaker.Make { t, _, _, sink -> said.add(t); Thread.sleep(first); repeat(t.length) { if (!sink.gone) { sink.sound(24_000, 1f, ByteArray(24_000 * 40 / 1000 * 2)); Thread.sleep(10) } } }

            val ref = ""; val token = ""
            val paid = AtomicInteger()
            fun typedYes(byHand: Boolean, heard: Boolean): Int { fresh(); paid.set(0); val bill = ChatAsk.add("Pay the plumber £30") { paid.incrementAndGet(); "paid" }
                g.next(listOf(text(100, "Shall I pay the plumber? [$bill]")), listOf(call(100, "answer_approval", JSONObject().put("ref", bill).put("yes", true))), listOf(text(100, "All right.")))
                ask("Is there anything left to do?"); if (heard) { quiet(); SystemClock.sleep(300) } else idle()
                main { Conversation.send(ctx, "yes", byHand = byHand) }; idle(); ChatAsk.take(bill); return paid.get() }
            first = 100; check("chat: a typed yes, by his own hand, to what he heard to its end: it's done", typedYes(true, true) == 1, paid.get())
            check("chat: the same, but another app typed it: it isn't", typedYes(false, true) == 0, paid.get()); first = 1500
            check("chat: by his own hand, but he had neither seen nor heard it: it isn't", typedYes(true, false) == 0, paid.get()); first = 100
            // a yes that had to wait goes with its own proof, not with that of the words sent along with it, or after it
            fun waited(vararg added: Pair<String, Boolean>): Boolean { fresh(); g.next(listOf(text(100, "The car is due for a service in May. "), text(1800, "It has done forty thousand miles.")), listOf(text(100, "All right."))); ask("When is the car due?")
                until(10_000) { said.isNotEmpty() }; SystemClock.sleep(400); for ((w, his) in added) main { Conversation.interject(ctx, w, typed = true, byHand = his) }
                val sent = until(12_000) { g.asked.size == 2 }; val c = main { Situation.consent() }; val yes = c.yes
                check("TRACE asked=${g.asked.size} yes=$yes why=${c.why.take(40)} users=${main { Conversation.messages.map { (if (it.fromUser) "U:" else "A:") + it.text.take(30) } }}", true, "")
                Situation.trace.forEach { check("TRACE   $it", true, "") }; Situation.trace.clear(); quiet(); return sent && yes }
            check("chat: a yes he typed while Atlas was talking is still his when it goes", waited("yes" to true), null)
            check("chat: one that another app typed isn't, though it goes later", !waited("yes" to false), null)
            check("chat: nor does it borrow his hand from what he typed after it", !waited("yes" to false, "yes, go ahead" to true), null); first = 1500
        } finally {
            Voice.standIn = null; fresh(); Store.putString(ctx, "gemini_endpoint", was); Store.putString(ctx, "provider", chosen); Providers.removeKey(ctx, "gemini", key); g.close()
        }
    }
}
