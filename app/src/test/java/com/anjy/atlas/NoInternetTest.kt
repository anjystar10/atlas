package com.anjy.atlas

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.net.HttpURLConnection
import java.net.ServerSocket
import java.net.URL
import kotlin.concurrent.thread

/** No test reaches the internet, in Kotlin or in Rust (app/build.gradle.kts, atlas-core http.rs), and nothing in the app can do the same to his phone. */
class NoInternetTest {
    @Test fun bothWaysOutAreShut() {
        // the door's own answer, both ways: a name that merely can't be found would prove nothing
        val said = try { (URL("https://java.guard.test/").openConnection() as HttpURLConnection).responseCode.toString() } catch (e: java.io.IOException) { e.message ?: "" }
        // (another test's pretend cloud may already stand before the door in this JVM: then https goes nowhere at all. The plain one below still asks the door itself)
        assertTrue(said, "403" in said || said == "tests never reach the internet")
        assertEquals(false, com.anjy.atlas.rust.brainTryReach("https://rust.guard.test/")); assertTrue("rust.guard.test" in com.anjy.atlas.rust.netRefused())
        val plain = URL("http://java.guard.test/").openConnection() as HttpURLConnection; assertEquals(403, plain.responseCode)
        assertEquals("on", System.getenv("ATLAS_GUARD"))
    }
    @Test fun thisMachineIsWithinReach() {
        ServerSocket(0).use { s -> thread { s.accept().use { it.getInputStream().read(ByteArray(64)); it.getOutputStream().write("HTTP/1.1 204 X\r\n\r\n".toByteArray()) } }
            assertEquals(204, (URL("http://127.0.0.1:${s.localPort}/").openConnection() as HttpURLConnection).responseCode) }
    }
    @Test fun nothingInTheAppShutsHisPhoneOffFromTheWorld() {
        val main = generateSequence(File(System.getProperty("user.dir") ?: ".").absoluteFile) { it.parentFile }.map { File(it, "app/src/main") }.first { it.isDirectory }
        val said = main.walkTopDown().filter { it.extension in setOf("kt", "java", "xml") && "rust" !in it.parentFile.name }.filter { f -> f.readText().let { "netOnlyThisMachine" in it || "brainTryReach" in it || "ATLAS_GUARD" in it || "ProxySelector.setDefault" in it } }.toList()
        assertTrue("$said", said.isEmpty())
    }
}
