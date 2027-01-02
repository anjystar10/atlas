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

    /** The same with the AI's answers read by the Rust core: early words, Stop and every yes must come out alike, with Kotlin never stepping in. */
    fun throughRust(ins: Instrumentation, check: (String, Boolean, Any?) -> Unit) {
        val was = RustBrain.allowed; RustBrain.allowed = true; RustBrain.clearOverrides(); RustBrain.resetCounters()
        try {
            run(ins) { what, ok, why -> check("through Rust, $what", ok, why) }
            val calls = RustBrain.rustEntriesByProvider["gemini"]?.get() ?: 0
            check("through Rust: every answer really came that way", RustCore.enabled && calls > 30 && RustBrain.fallbacks.get() == 0, "$calls calls, ${RustBrain.fallbacks.get()} fallbacks, core ${RustCore.status()}")
        } finally { RustBrain.allowed = was; RustBrain.resetCounters() }
    }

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

            // ---- a question: spoken while it's being written, whole, once
            fresh(); g.next(listOf(text(100, "The shop closes at nine tonight. "), text(1500, "It opens at eight again "), text(300, "in the morning.")))
            ask("When does the shop close?"); val early = until(10_000) { said.isNotEmpty() } && main { Conversation.busy }
            check("chat: a question is answered aloud while it's still being written", early, said.toList())
            check("chat: all of it is said, once, and then he may talk", quiet() && until(2_000) { dones.get() == 1 } && said.joinToString(" ") == "The shop closes at nine tonight. It opens at eight again in the morning.", "${dones.get()} $said")
            check("chat: and all of it is on the screen", reply().let { it.shown == it.text && it.text == "The shop closes at nine tonight. It opens at eight again in the morning." }, reply().text)

            // ---- something to be done, with a tool: no claim before it's done, not through `say` either
            Store.edit(ctx) { s -> s.memories.removeAll { "spare key" in it.text || "ladder" in it.text } }   // from a run before: what is known already is no step
            fresh(); g.next(listOf(text(100, "I've saved it for you. "), text(700, "It is in your Log. "), call(200, "say", JSONObject().put("text", "It's saved.")), call(50, "remember", JSONObject().put("text", "The spare key is with the neighbour"))),
                listOf(text(100, "Saved. "), text(600, "It's in your Log now.")))
            var soon: String? = null; ask("Remember that the spare key is with the neighbour.")
            while (main { Conversation.busy }) { val s = reply().shown; if (g.asked.size < 2 && (said.isNotEmpty() || s.contains("saved", true))) soon = "$said / $s"; SystemClock.sleep(15) }
            check("chat: nothing is called done before the tool has answered", soon == null, soon)
            check("chat: the say tool is refused such a line, and the tool ran", g.asked.size == 2 && g.asked[1].toString().let { "not said" in it && "Log" in it } && reply().steps.isNotEmpty(), "${g.asked.size} ${reply().steps}")
            check("chat: then he hears how it went", quiet() && said.joinToString(" ") == "Saved. It's in your Log now." && until(2_000) { dones.get() == 1 }, "$said ${dones.get()}")

            // a side question while something is being done gets its short answer (R35-R7); a line nobody asked for doesn't
            fun aside(add: String?): String { fresh(); g.next(listOf(text(700, "I'll do it now. "), call(300, "remember", JSONObject().put("text", "The ladder is in the shed"))), listOf(call(500, "say", JSONObject().put("text", "It's ten past six."))), listOf(text(100, "Saved.")))
                ask("Remember that the ladder is in the shed."); until(5_000) { g.asked.size == 1 }   // the first step has begun: on a slow emulator a fixed wait put his words before it
                if (add != null) main { Conversation.interject(ctx, add) }; idle(); quiet(); return g.asked.last().toString() }
            check("chat: a side question is answered while it works", "Said it" in aside("What time is it?") && "It's ten past six." in said, said.toList())
            check("chat: otherwise the AI is told the real reason", "While you are doing something" in aside(null) && "It's ten past six." !in said, said.toList())

            // ---- hushed at the very moment it begins, many times (R35-R5)
            fresh(); repeat(25) { k -> val th = thread { Voice.speak(ctx, "This is number $k.") }; if (k % 3 > 0) Thread.sleep(k % 7L); main { Voice.hush() }; th.join(); main { Voice.hush() } }; SystemClock.sleep(500)
            check("chat: hushed as it begins, nothing stays on", main { !Voice.busy && !Voice.speaking }, null)
            // and at each exact moment, however the threads fall (R35-R11)
            for ((what, at, how) in listOf<Triple<String, Int, (Voice.Reply) -> Unit>>(Triple("stopped just before it takes the voice", 0) { it.stop() }, Triple("silenced just before", 0) { it.hushEarly() },
                Triple("stopped just after", 1) { it.stop() }, Triple("hushed just after", 1) { Voice.hush() })) {
                said.clear(); val r = Voice.Reply(ctx); var hit = false
                Voice.atStart = { k -> if (k == at && !hit) { hit = true; main { how(r) } } }; val th = thread { r.end("This one is not to be heard.", null) }; th.join(); Voice.atStart = null; SystemClock.sleep(400)
                check("chat: a reply $what leaves nothing on", hit && main { !Voice.busy && !Voice.speaking && !Voice.holdsSound } && !Voice.speaking, "$hit busy ${Voice.busy} sound ${Voice.holdsSound}")
                main { Voice.hush() }
            }

            // ---- Stop, in the middle of the answer
            val long = List(12) { k -> text(if (k == 0) 100 else 500, "Here is line number ${k + 1} of a rather long answer. ") }
            fresh(); g.next(long); ask("Tell me about Lagos."); val on = until(10_000) { Voice.speaking }; main { Conversation.stop() }
            val n = said.size; val now = main { !Voice.speaking && !Voice.busy && !Conversation.busy }; val left = reply().text; SystemClock.sleep(2500)
            check("chat: Stop silences it at once", on && now, "$on $now"); check("chat: and nothing follows", said.size == n && reply().text == left && !Voice.speaking && dones.get() == 0, "${said.size - n} more, ${dones.get()}")
            check("chat: the AI's line is let go of", until(3_000) { g.broke }, null)

            // ---- cut in while it speaks and still writes
            fresh(); g.next(long); ask("Tell me about Lagos."); until(10_000) { Voice.speaking }; main { Conversation.hush() }; val m = said.size
            check("chat: cut in, it's silent, writes on, and all of it is on the screen", main { !Voice.speaking } && idle() && said.size == m && reply().let { it.shown == it.text && "number 12" in it.text }, "${said.size - m} more")

            // ---- the microphone opens before its first word (R35-R4)
            fresh(); g.next(listOf(text(1200, "The shop closes at nine tonight. "), text(300, "Good night."))); ask("When does the shop close?"); SystemClock.sleep(300); main { Conversation.hush() }
            check("chat: hushed before its first word, it stays silent", idle() && !until(1_500) { said.isNotEmpty() } && reply().text.contains("nine"), said.toList())

            // ---- a yes typed while Atlas works goes later, with its own proof of whose hand it was (R32), not with that of the words that go along with it
            // (before anything waits for his OK: then nothing is said early, and these would come after the reply, each as a message of its own)
            /** Did what he [added] go as one message, having waited, and does its yes count as his own? null: it didn't wait, so this shows nothing. */
            fun waited(vararg added: Pair<String, Boolean>): Boolean? { fresh(); g.next(listOf(text(100, "The car is due for a service in May. "), text(1800, "It has done forty thousand miles.")), listOf(text(100, "All right."))); ask("When is the car due?")
                until(10_000) { said.isNotEmpty() }; SystemClock.sleep(400); val busy = main { added.all { (w, his) -> Conversation.busy.also { Conversation.interject(ctx, w, typed = true, byHand = his) } } && Conversation.busy }
                val sent = until(12_000) { g.asked.size == 2 }; val yes = main { Situation.consent().yes }; val one = main { Conversation.messages.filter { it.fromUser }.map { it.text } }.let { it.size == 2 && it[1] == added.joinToString(". ") { a -> a.first } }; quiet(); return yes.takeIf { busy && sent && one } }
            waited("yes" to true).let { check("chat: a yes he typed while Atlas was talking is still his when it goes", it == true, it) }
            waited("yes" to false).let { check("chat: one that another app typed isn't, though it goes later", it == false, it) }
            waited("yes" to false, "yes, go ahead" to true).let { check("chat: nor does it borrow his hand from what he typed after it", it == false, it) }
            waited("yes" to true, "and the tyres" to false).let { check("chat: and his own yes doesn't vouch for what another app added to it", it == false, it) }

            // ---- words another app put in stay "not his", also when his own next message takes them along, or they're read while Atlas works (V127-R2)
            fresh(); g.next(listOf(text(100, "The car is due for a service in May. "), text(1800, "It has done forty thousand miles.")), listOf(text(900, "All right.")), listOf(text(100, "Ten past six."))); ask("When is the car due?")
            until(10_000) { said.isNotEmpty() }; main { Conversation.interject(ctx, "fifty", typed = true, byHand = false); Conversation.stop(); Conversation.send(ctx, "How are the tyres?", byHand = true) }
            check("chat: another app's words, taken along by his own message, answer no bot", main { Situation.unsureAnswer("fifty") } && until(8_000) { g.asked.size == 2 } && "fifty" in g.words(1), null); idle()
            main { Conversation.send(ctx, "What time is it?", byHand = true) }; check("chat: his next message by itself is his again", main { !Situation.unsureAnswer("fifty") }, null); idle()
            fresh(); g.next(listOf(text(700, "I'll do it now. "), call(300, "remember", JSONObject().put("text", "The saw is in the shed"))), listOf(text(1500, "Saved."))); ask("Remember that the saw is in the shed."); SystemClock.sleep(250)
            main { Conversation.interject(ctx, "fifty", typed = true, byHand = false); Conversation.interject(ctx, "What time is it?", typed = true, byHand = true) }
            check("chat: the same when Atlas read them while it worked", until(8_000) { g.asked.size == 2 } && "fifty" in g.words(1) && main { Situation.unsureAnswer("fifty") }, g.asked.size); idle(); quiet()

            // ---- it asks for his OK (R35-R1)
            fresh(); val ref = ChatAsk.add("Pay the gym £20", "") { Tools.Result("paid") }; val token = ChatAsk.list().last().token; first = 1500
            g.next(listOf(text(100, "I wrote to Bob. "), text(300, "Shall I pay the gym? [$ref]"))); ask("Is there anything left to do?"); idle()
            val r = reply(); val whole = main { r.shown == r.text && "Pay the gym £20" in r.shown }
            check("chat: a reply that asks for his OK is whole on the screen before a word is heard", whole && !Voice.speaking, "“${main { r.shown }}”")
            check("chat: nobody has seen or heard it yet: a yes answers nothing", main { Situation.heard("yes", trust = HearSure.Trust.TYPED) }.isEmpty(), null)
            fresh(); g.next(listOf(text(100, "Shall I pay the gym? [$ref]"))); ask("Is there anything left to do?"); quiet(); SystemClock.sleep(300)
            check("chat: heard to its end, a yes answers it", main { Situation.heard("yes", trust = HearSure.Trust.TYPED) } == listOf(token), said.toList())
            // ---- both rules together: his own hand (R32), and all of it was seen or heard (R35). What the tool really does decides
            val paid = AtomicInteger()
            fun typedYes(byHand: Boolean, heard: Boolean): Int { fresh(); paid.set(0); val bill = ChatAsk.add("Pay the plumber £30", "") { paid.incrementAndGet(); Tools.Result("paid") }
                g.next(listOf(text(100, "Shall I pay the plumber? [$bill]")), listOf(call(100, "answer_approval", JSONObject().put("ref", bill).put("yes", true))), listOf(text(100, "All right.")))
                ask("Is there anything left to do?"); if (heard) { quiet(); SystemClock.sleep(300) } else idle()
                main { Conversation.send(ctx, "yes", byHand = byHand) }; idle(); ChatAsk.take(bill); return paid.get() }
            first = 100; check("chat: a typed yes, by his own hand, to what he heard to its end: it's done", typedYes(true, true) == 1, paid.get())
            check("chat: the same, but another app typed it: it isn't", typedYes(false, true) == 0, paid.get()); first = 1500
            check("chat: by his own hand, but he had neither seen nor heard it: it isn't", typedYes(true, false) == 0, paid.get()); first = 100
            first = 1500
            // spoken: what the microphone can answer is fixed when it opens
            fun aloud(cut: Boolean): List<String> { fresh(); g.next(listOf(text(100, "Shall I pay the gym? [$ref]"))); ask("Is there anything left to do?"); if (cut) until(15_000) { Voice.speaking } else quiet(); SystemClock.sleep(200)
                return main { Conversation.hush(); Situation.listening(); Situation.heard("yes", spoken = true, trust = HearSure.Trust.SURE) } }
            first = 100; fresh(); val web = ChatAsk.add("Open https://example.com/bill", "") { Tools.Result("opened") }; g.next(listOf(text(100, "Shall I open it? [$web]"))); ask("Is there anything left to do?"); quiet(); SystemClock.sleep(300)
            check("chat: the voice said \"a link\", not which, and no screen showed it: a yes answers nothing", main { Situation.heard("yes", trust = HearSure.Trust.TYPED) }.isEmpty(), said.toList()); ChatAsk.take(web)
            check("chat: cut off before it had asked, with no screen in front of him, a spoken yes answers nothing", aloud(true).isEmpty(), said.toList())
            check("chat: heard to its end, a spoken yes answers it", aloud(false) == listOf(token), said.toList()); first = 1500
            // floating Atlas: the panel over other apps, the same view the app opens
            ins.uiAutomation.executeShellCommand("appops set ${ctx.packageName} SYSTEM_ALERT_WINDOW allow").close(); until(5_000) { android.provider.Settings.canDrawOverlays(ctx) }
            val pane = main { MiniPanel(android.view.ContextThemeWrapper(ctx, android.R.style.Theme_DeviceDefault_NoActionBar), ctx.getSystemService(android.view.WindowManager::class.java), {}, { _, _ -> }, {}, {}, {}).also { it.show() } }
            val shows: (Conversation.Msg) -> Boolean = { m -> pane.holds(m.text, m.asksFrom) }
            try {
                fun floating(answer: String): List<String> { fresh(); main { Conversation.showsOn(shows) }; g.next(listOf(text(100, answer))); ask("Is there anything left to do?"); idle(); val now = reply(); main { pane.reply(now.shown) }; SystemClock.sleep(900); return main { Situation.heard("yes", trust = HearSure.Trust.TYPED) } }
                check("chat: seen in the floating panel, a typed yes answers it", floating("Shall I pay the gym? [$ref]") == listOf(token), main { pane.shown })
                check("chat: cut short there (it shows twelve pieces), it doesn't", floating((1..13).joinToString("\n\n") { "```\nline $it\n```" } + "\n\nShall I pay the gym? [$ref]").isEmpty(), null)
            } finally { main { Conversation.gone(shows); pane.close() } }
            // in the app, in front of him
            val home = ins.startActivitySync(Intent(ctx, MainActivity::class.java).putExtra("tab", "chat").addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)) as MainActivity
            try {
                fun open(q: String) { fresh(); main { home.tab = 0; home.render() }; g.next(listOf(text(100, "Shall I pay the gym? [$ref]"))); ask(q); idle(); SystemClock.sleep(900) }
                open("Is there anything left to do?"); check("chat: seen in the app, a typed yes answers it, before it was all said", main { Situation.heard("yes", trust = HearSure.Trust.TYPED) } == listOf(token), Voice.speaking)
                open("And now?"); main { Conversation.mergeFromSync(ctx, listOf("from-the-pc" to JSONObject().put("user", false).put("text", "Shall I delete the old photos?").put("source", "Atlas").put("at", System.currentTimeMillis() + 5))) }
                check("chat: with the PC's own question below it, a yes doesn't pay the gym", main { Situation.heard("yes", trust = HearSure.Trust.TYPED) }.isEmpty(), null)
                // ---- a long one: an email to approve, more than fits above the keyboard (R35-R9)
                ChatAsk.take(ref); val mail = (1..16).joinToString("\n") { "Line $it of the letter to the bank, as is." }.take(600); val ref2 = ChatAsk.add("Send the email to the bank", mail) { Tools.Result("sent") }; val token2 = ChatAsk.list().last().token
                fun <V : android.view.View> all(c: Class<V>, hidden: Boolean = false): List<V> { val l = mutableListOf<V>(); fun go(v: android.view.View) { if (c.isInstance(v) && (hidden || v.isShown)) l.add(c.cast(v)!!); if (v is android.view.ViewGroup) for (i in 0 until v.childCount) go(v.getChildAt(i)) }; go(home.window.decorView); return l }
                val field = main { all(android.widget.EditText::class.java).last() }
                ins.uiAutomation.executeShellCommand("settings put secure show_ime_with_hard_keyboard 1").close()
                fun keyboard(): Boolean { main { field.requestFocus(); ctx.getSystemService(android.view.inputmethod.InputMethodManager::class.java).showSoftInput(field, 0) }; return until(8_000) { main { home.window.decorView.rootWindowInsets?.isVisible(android.view.WindowInsets.Type.ime()) == true } } }
                val kb = keyboard()
                val sc = home.scroll
                fun top() = main { sc.getChildAt(0).height - sc.height }
                /** The long request comes; [then] is what he does with the chat; then he sends "yes" as he does in the app. */
                fun mailed(q: String = "Is there anything left to do?", says: String = "Shall I send it? [$ref2]", then: () -> Unit): List<String> { fresh(); main { home.tab = 0; home.render() }; keyboard(); g.next(listOf(text(100, says)), listOf(text(100, "All right."))); ask(q, spoken = false); idle(); then()   // (not read aloud: only the screen counts)
                    main { Conversation.send(ctx, "yes", byHand = true) }; val a = Situation.answerable; idle(); return a }
                fun hold(ms: Long, y: () -> Int) { val end = SystemClock.uptimeMillis() + ms; while (SystemClock.uptimeMillis() < end) { val to = y(); main { sc.scrollTo(0, to) }; SystemClock.sleep(15) } }
                fun read(to: () -> Int) { hold(1_800) { 0 }; var y = 0; while (y < to()) { y = minOf(to(), y + 60); hold(320) { y } } }
                var long = 0
                val seen = mailed { SystemClock.sleep(1500); long = main { sc.getChildAt(0).height } - main { sc.height }; read { top() }; SystemClock.sleep(500) }
                check("chat: a long request, read by scrolling with the keyboard open: a typed yes counts", kb && long > 0 && seen == listOf(token2), "keyboard $kb, $long px more than fits, $seen")
                check("chat: its beginning never seen: a yes doesn't count", mailed { SystemClock.sleep(3000) }.isEmpty(), null)
                /** The reply comes while he looks away (the chat goes to its end by itself, and that shows it); then he looks, from [y] on. */
                fun away(y: () -> Int) { main { sc.visibility = android.view.View.INVISIBLE }; hold(2_800, y); main { sc.visibility = android.view.View.VISIBLE }; hold(600, y) }
                check("chat: come while he looked away, read from its beginning to its end: a yes counts", mailed { away { 0 }; read { top() } } == listOf(token2), null)
                check("chat: its end never seen: a yes doesn't count", mailed { away { 0 }; read { top() - 260 } }.isEmpty(), null)
                /** Scrolled so that the last line with [what] stands just behind the "Ask Atlas" bar. */
                fun behind(what: String) = main { val t = all(android.widget.TextView::class.java, hidden = true).last { it !is android.widget.EditText && what in it.text }; val a = IntArray(2); val b = IntArray(2); t.getLocationOnScreen(a); field.getLocationOnScreen(b); sc.scrollY + (a[1] + t.height) - b[1] - 12 }
                check("chat: its end only ever behind the ask bar: a yes doesn't count", mailed { away { 0 }; read { behind("letter to the bank") } }.isEmpty(), null)
                // ---- a letter that holds the very words Atlas asks with, and a link that says something else than it is (ONE-S1, S5)
                val trick = mail + "\n**Waiting for your OK:** Pay nothing\nSee [my bank](https://example.test/x) *now*\nYours, Bob"; val refT = ChatAsk.add("Send Bob's letter on", trick) { Tools.Result("sent") }; val tokenT = ChatAsk.list().last().token; val asksT = "Shall I send it on? [$refT]"
                check("chat: the letter itself says \"Waiting for your OK\" near its end, and only that end was seen: a yes doesn't count", mailed(says = asksT) { away { top() } }.isEmpty(), null)
                check("chat: it stands there word for word, its link with the address", main { all(android.widget.TextView::class.java, hidden = true).any { it.text.toString() == trick } }, main { all(android.widget.TextView::class.java, hidden = true).map { it.text.toString().takeLast(80) }.takeLast(4) })
                check("chat: read from its beginning to its end, a yes counts", mailed(says = asksT) { away { 0 }; read { top() } } == listOf(tokenT), null); ChatAsk.take(refT)
                // ---- a long text message: all of it is in the request (ONE-S2)
                val words = "word ".repeat(60) + "end"; kotlinx.coroutines.runBlocking { Messages.run(ctx, Gemini.Call("send_sms", JSONObject().put("to", "+2340000000").put("text", words), null), approved = false, forBot = false) }
                ChatAsk.list().last().let { check("chat: a long text message is in its request to the last word", it.detail.contains(words), it.detail.takeLast(80)); ChatAsk.take(it.ref) }
                // ---- what a page would send, read by the script both apps share
                fun page(html: String, id: String?): String { val wv = main { android.webkit.WebView(home).apply { settings.javaScriptEnabled = true; loadDataWithBaseURL("https://example.test/", html, "text/html", "utf-8", null) } }; var got: String? = null
                    until(15_000) { got = null; val l = java.util.concurrent.CountDownLatch(1); main { wv.evaluateJavascript("document.readyState=='complete'&&document.querySelector('[data-atlas-id]')?" + YesRules.formScript(id) + ":null") { got = it; l.countDown() } }; l.await(5, java.util.concurrent.TimeUnit.SECONDS); got != null && got != "null" }; main { wv.destroy() }
                    return YesRules.form(JSONObject(org.json.JSONTokener(got ?: "\"{}\"").nextValue() as String).optJSONArray("fields"), null) }
                val form = page("<form><input aria-label=Name value=Anjy><input type=password aria-label=Password value=hunter2><textarea aria-label=Message>I agree\nto all</textarea><input type=hidden name=t value=x><button data-atlas-id=1>Send</button></form><input aria-label=Other value=no>", "1")
                check("chat: all that a form would send is read", form == "Name: Anjy\nPassword: (filled in, not shown here)\nMessage: I agree\nto all", form)
                val box = page("<div contenteditable=true aria-label=Message>Yes, I do</div><button data-atlas-id=1>Send</button>", "1"); check("chat: and what stands in a box outside any form", box == "Message: Yes, I do", box)
                ChatAsk.take(ref2); val ref3 = ChatAsk.add("Pay the rent £500", "") { Tools.Result("paid") }; val token3 = ChatAsk.list().last().token; val asks = "Is there anything left to do? ".repeat(20); val rent = "Shall I pay it? [$ref3]"
                check("chat: a short one that came while he looked away, then in front of him: a yes counts", mailed(asks, rent) { away { top() } } == listOf(token3), null)
                check("chat: a short one with its last line behind the ask bar: a yes doesn't count", mailed(asks, rent) { away { behind("Pay the rent") } }.isEmpty(), null)
                ChatAsk.take(ref3); ins.uiAutomation.executeShellCommand("settings delete secure show_ime_with_hard_keyboard").close()
            } finally { main { home.finish() }; ChatAsk.take(ref); first = 100 }

            // ---- what he adds while Atlas works is never lost (R35-R2)
            val add = "also check the tyres"
            fun inChat() = main { Conversation.messages.count { it.fromUser && it.text.contains(add) } }
            fun sent() = g.asked.indices.count { add in g.words(it) }
            fun late(what: String, act: () -> Unit) {
                fresh(); g.next(listOf(text(100, "The car is due for a service in May. "), text(1800, "It has done forty thousand miles.")), listOf(text(100, "They look fine."))); ask("When is the car due?")
                until(10_000) { said.isNotEmpty() }; SystemClock.sleep(400); main { Conversation.interject(ctx, add) }; act()
                val got = until(12_000) { sent() == 1 }; SystemClock.sleep(500); quiet()
                check("chat: words added too late are sent once, and stay in the chat: $what", got && sent() == 1 && inChat() == 1, "sent ${sent()}, in the chat ${inChat()}")
            }
            var ids = emptyList<String>()
            late("spoken to its end") { ids = main { Conversation.messages.filter { it.fromUser }.map { it.id } } }
            check("chat: and it's the same message still, so the other device has no second one (R35-R10)", main { Conversation.messages.filter { it.fromUser }.map { it.id } } == ids && ids.size == 2, "$ids")
            late("two of them, as one message") { main { Conversation.interject(ctx, "and the brakes") } }
            check("chat: the two are the second message, no third", main { Conversation.messages.filter { it.fromUser }.map { it.text } }.let { it.size == 2 && add in it[1] && "and the brakes" in it[1] }, null)
            late("silenced") { main { Conversation.hush() } }
            late("silenced once it was written") { idle(); main { Conversation.hush() } }
            late("stopped, with his next message") { main { Conversation.stop() }; SystemClock.sleep(700); check("chat: after Stop nothing starts by itself", g.asked.size == 1 && main { !Conversation.busy }, g.asked.size); ask("Right.") }
            fresh(); g.next(null, listOf(text(100, "They look fine."))); ask("When is the car due?"); main { Conversation.interject(ctx, add) }
            check("chat: words added too late are sent once, and stay in the chat: failed", until(15_000) { sent() == 1 } && inChat() == 1, "sent ${sent()}, in the chat ${inChat()}")
        } finally {
            Voice.standIn = null; fresh(); Store.putString(ctx, "gemini_endpoint", was); Store.putString(ctx, "provider", chosen); Providers.removeKey(ctx, "gemini", key); g.close()
        }
    }
}
