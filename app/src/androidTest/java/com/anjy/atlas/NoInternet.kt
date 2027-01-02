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
    /** What the run has to answer for, or null. */
    fun failure(): String? = tried.distinct().takeIf { it.isNotEmpty() }?.let { "tried to reach the internet: $it" }
    /** [also]: addresses this check asks for on purpose: refused like the others, but no reason to fail. */
    fun hold(vararg also: String) {
        expected.addAll(also)
        ProxySelector.setDefault(object : ProxySelector() {
            override fun select(uri: URI): List<Proxy> {
                val h = uri.host ?: ""
                if (h == "localhost" || h == "127.0.0.1" || h == "[::1]") return listOf(Proxy.NO_PROXY)
                if (!h.endsWith(".invalid") && expected.none { h == it || h.endsWith(".$it") }) tried.add(h)
                return listOf(Proxy(Proxy.Type.HTTP, InetSocketAddress("127.0.0.1", 9)))
            }
            override fun connectFailed(uri: URI?, sa: SocketAddress?, e: java.io.IOException?) {}
        })
        com.anjy.atlas.rust.netOnlyThisMachine()
    }
}
