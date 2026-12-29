package com.anjy.atlas

import com.anjy.atlas.rust.StoreException
import java.io.IOException

/**
 * Which relay client Device Link uses for a link code: [make]'s (the Rust one) or none (the Kotlin calls in [Link]),
 * decided once per code and kept; and what happens when the Rust one can't do a call.
 *
 * Why once: a client remembers how far it has read in the relay. A second client for the same code starts reading at
 * the relay's newest message, so everything that arrived since the first one last looked would be skipped without an
 * error (P2-R13). [Link] asks from several threads (the listening loop, the sender, task cards), so the check and the
 * making are one locked step.
 *
 * When the Rust client can't connect (P2-R15), nothing was sent, so the Kotlin call is tried at once. If that gets
 * through, Rust was the problem: it's counted ([fellBack]). If Kotlin can't connect either, the phone is offline, and
 * that is the answer. When Rust did send but got no answer, nobody sends again: that is the answer too.
 */
internal class LinkPath<R : Any>(private val fellBack: (op: String) -> Unit = {}, private val ready: (R) -> Unit = {}, private val make: (code: String) -> R?) {
    private var code: String? = null
    private var client: R? = null

    /** The client for [forCode], made on the first ask and made [ready] at each use; null: this code uses the Kotlin calls. */
    @Synchronized fun get(forCode: String): R? {
        if (code != forCode) { client = make(forCode); code = forCode }
        return client?.also { try { ready(it) } catch (_: Exception) {} }
    }

    /** [gone] can't go on: the Kotlin calls take over for its code, and stay. */
    @Synchronized fun leave(gone: R) { if (client === gone) client = null }

    /** One call that doesn't read messages (send, beat, frames). */
    fun <T> call(forCode: String, op: String, rust: (R) -> T, kotlin: () -> T): T {
        val r = get(forCode) ?: return kotlin()
        try { return rust(r) } catch (_: StoreException.CantConnect) {
            // nothing was sent: the Kotlin call below can't do it twice
        } catch (e: StoreException) { throw IllegalStateException(e.message) } catch (t: Throwable) { fellBack(op); return kotlin() }
        return try { kotlin().also { fellBack(op) } } catch (e: Exception) { if (e !is IOException) fellBack(op); throw e }
    }

    /**
     * Reading messages. Rust and Kotlin each read on from a position, so only one of them may own it: once Kotlin has
     * read (or moved the position) it keeps it, from exactly where Rust stopped, and no message is skipped or handled
     * twice. While neither can connect, the position stays Rust's.
     */
    fun pull(forCode: String, rust: (R) -> Unit, rustAt: (R) -> Long, position: () -> Long, setPosition: (Long) -> Unit, kotlin: () -> Unit) {
        val r = get(forCode) ?: return kotlin()
        var offline = false
        try { return rust(r) } catch (_: StoreException.CantConnect) { offline = true } catch (e: StoreException) { throw IllegalStateException(e.message) } catch (_: Throwable) {}
        val from = try { rustAt(r) } catch (_: Throwable) { -1L }
        setPosition(from)
        try { kotlin() } catch (e: Exception) {
            if (!offline || e !is IOException || position() != from) { leave(r); fellBack("pull") }
            throw e
        }
        leave(r); fellBack("pull")
    }
}
