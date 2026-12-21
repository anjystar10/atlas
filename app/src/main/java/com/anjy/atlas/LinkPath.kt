package com.anjy.atlas

/**
 * Which relay client Device Link uses for a link code: [make]'s (the Rust one) or none (the Kotlin calls in [Link]),
 * decided once per code and kept.
 *
 * Why once: a client remembers how far it has read in the relay. A second client for the same code starts reading at
 * the relay's newest message, so everything that arrived since the first one last looked would be skipped without an
 * error (P2-R13). [Link] asks from several threads (the listening loop, the sender, task cards), so the check and the
 * making are one locked step.
 */
internal class LinkPath<R : Any>(private val make: (code: String) -> R?) {
    private var code: String? = null
    private var client: R? = null

    /** The client for [forCode], made on the first ask; null: this code uses the Kotlin calls. */
    @Synchronized fun get(forCode: String): R? {
        if (code == forCode) return client
        val made = make(forCode)
        client = made; code = forCode
        return made
    }

    /** [gone] can't go on: the Kotlin calls take over for its code, and stay. */
    @Synchronized fun leave(gone: R) { if (client === gone) client = null }
}
