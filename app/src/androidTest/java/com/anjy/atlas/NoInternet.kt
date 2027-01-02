package com.anjy.atlas

import java.net.InetSocketAddress
import java.net.Proxy
import java.net.ProxySelector
import java.net.SocketAddress
import java.net.URI
import java.util.concurrent.CopyOnWriteArrayList

/**
 * While the checks on a device run, nothing of Atlas reaches the internet, whichever way it tries: Android's own network code is sent to a door nobody
 * opens, and Rust's refuses by itself. What tried is kept and fails the run (on the PC a test went around its stand-in and reached the real cloud: docs/rewrite/netguard.md).
 */
object NoInternet {
    val tried = CopyOnWriteArrayList<String>()
    /** The update check and the page that says whether there is a connection: refused too, but no surprise. */
    private val expected = mutableListOf("github.com", "githubusercontent.com")
    /** What the run has to answer for, or null: who was asked for in Java, and in Rust, which keeps its own list. Asked once, at the very end. */
    fun failure(): String? = (tried + com.anjy.atlas.rust.netRefused()).filter { real(it) }.distinct().takeIf { it.isNotEmpty() }?.let { "tried to reach the internet: $it" }
    private fun real(h: String) = !h.endsWith(".invalid") && !h.endsWith(".test") && expected.none { h == it || h.endsWith(".$it") }
    /** The guard itself, both ways: refused, and written down. (A name that merely can't be found proves nothing.) */
    fun holds(): Boolean {
        val java = try { java.net.URL("https://java.guard.test/").openConnection().getInputStream(); false } catch (_: java.io.IOException) { "java.guard.test" in tried }
        return java && !com.anjy.atlas.rust.brainTryReach("https://rust.guard.test/") && "rust.guard.test" in com.anjy.atlas.rust.netRefused()
    }
    /** [also]: addresses this check asks for on purpose: refused like the others, but no reason to fail. */
    fun hold(vararg also: String) {
        expected.addAll(also)
        ProxySelector.setDefault(object : ProxySelector() {
            override fun select(uri: URI): List<Proxy> {
                val h = uri.host ?: ""
                if (h == "localhost" || h == "127.0.0.1" || h == "[::1]") return listOf(Proxy.NO_PROXY)
                tried.add(h)
                return listOf(Proxy(Proxy.Type.HTTP, InetSocketAddress("127.0.0.1", 9)))
            }
            override fun connectFailed(uri: URI?, sa: SocketAddress?, e: java.io.IOException?) {}
        })
        com.anjy.atlas.rust.netOnlyThisMachine()
    }
}
