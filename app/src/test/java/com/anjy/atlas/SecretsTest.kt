package com.anjy.atlas

import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test
import java.security.SecureRandom
import java.util.concurrent.Executor
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * The rules of Secrets.kt (SecretStore) on the JVM: the Keystore is replaced by a software AES-256-GCM key behind the
 * same Box interface, and the two settings files by maps that can "crash" (stop the process) before or after any
 * operation. Every secret here is a fake made for the test ("TEST-CANARY-…"), and no assertion message ever prints one.
 */
class SecretsTest {

    /** A simulated process death: an Error, so nothing that catches Exception can swallow it. */
    class Crash : Error("simulated crash")

    /** One settings file in memory. [hook] runs before and after every operation ("before put x", "after remove x"…). */
    open class MapKv(val label: String, val m: MutableMap<String, String> = LinkedHashMap(), var hook: (String) -> Unit = {}) : SecretStore.Kv {
        override fun all(): Map<String, String> { hook("before $label.all"); return LinkedHashMap(m).also { hook("after $label.all") } }
        override fun get(name: String): String? { hook("before $label.get $name"); return m[name].also { hook("after $label.get $name") } }
        override fun put(name: String, value: String): Boolean { hook("before $label.put $name"); m[name] = value; hook("after $label.put $name"); return true }
        override fun remove(name: String): Boolean { hook("before $label.remove $name"); m.remove(name); hook("after $label.remove $name"); return true }
    }

    /** AES-256-GCM in software, standing in for the Keystore. Can refuse, lose its key, or leak data in its errors. */
    class FakeBox : SecretStore.Box {
        private var key: SecretKey = newKey()
        var sealFails = false
        var openFails = false
        var calls = 0
        /** The worst case for leaks: an exception whose message quotes the data it was given. */
        var leakyErrors = false
        private fun newKey(): SecretKey = KeyGenerator.getInstance("AES").apply { init(256) }.generateKey()
        /** The Keystore key is gone (wiped by the OS): envelopes sealed before can never be opened again. */
        fun wipeKey() { key = newKey() }
        override fun seal(plain: ByteArray): ByteArray {
            calls++
            if (sealFails) throw IllegalStateException(if (leakyErrors) "refused " + String(plain) else "refused")
            val iv = ByteArray(SecretStore.IV_BYTES).also { SecureRandom().nextBytes(it) }
            val c = Cipher.getInstance("AES/GCM/NoPadding").apply { init(Cipher.ENCRYPT_MODE, key, GCMParameterSpec(128, iv)) }
            return iv + c.doFinal(plain)
        }
        override fun open(sealed: ByteArray): ByteArray {
            calls++
            if (openFails) throw IllegalStateException(if (leakyErrors) "can't open " + String(sealed) else "can't open")
            val c = Cipher.getInstance("AES/GCM/NoPadding").apply { init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(128, sealed, 0, SecretStore.IV_BYTES)) }
            return c.doFinal(sealed, SecretStore.IV_BYTES, sealed.size - SecretStore.IV_BYTES)
        }
    }

    private val direct = Executor { it.run() }
    private val logs = mutableListOf<String>()

    // fake secrets, as Atlas keeps them: a key pool, the sync code, Share My AI Keys' bookkeeping, a single pre-pool key
    private val pool = JSONArray().put(JSONObject().put("key", "TEST-CANARY-KEY-7f3a91c0d2b4e6a8").put("restUntil", 0).put("bad", false).put("fails", 0).put("problem", "")).toString()
    private val code = "ATLS-TQ7M-CANR-Y2K9-XW4P-HB3D"
    private val meta = JSONObject().put("gemini", JSONObject().put("added", JSONObject().put("TEST-CANARY-KEY-7f3a91c0d2b4e6a8", 5)).put("seen", JSONArray().put("TEST-CANARY-KEY-7f3a91c0d2b4e6a8"))).toString()
    private val legacy = "TEST-CANARY-KEY-legacy-5e1f02aa9c3b"
    private val secrets = mapOf("keys_gemini" to pool, "sync_code" to code, "keyshare_meta" to meta, "gemini_key" to legacy)
    private val distinctive = listOf("7f3a91c0d2b4e6a8", "TQ7M-CANR-Y2K9", "legacy-5e1f02aa9c3b")

    private fun store(plain: MapKv, sealed: MapKv, box: FakeBox, writer: Executor = direct) =
        SecretStore(plain, sealed, box, Secrets::isSecret, { logs.add(it) }, writer)

    private fun oldPhone(): MapKv = MapKv("plain", LinkedHashMap(secrets + ("theme2" to "dark") + ("provider" to "gemini")))

    /** Fails (without printing any secret) if [text] holds a secret or a recognisable piece of one. */
    private fun assertNoSecretIn(what: String, text: String?) {
        if (text == null) return
        for (v in secrets.values) assertFalse("$what holds a whole secret", text.contains(v))
        for (d in distinctive) assertFalse("$what holds part of a secret", text.contains(d))
    }

    private fun assertNoSecretOnDisk(plain: MapKv, sealed: MapKv) {
        for ((k, v) in plain.m) assertNoSecretIn("the plain file ($k)", k + "=" + v)
        for ((k, v) in sealed.m) {
            assertTrue("envelope $k is enc1", v.startsWith("enc1:"))
            assertNoSecretIn("envelope $k", v)
            assertNoSecretIn("envelope $k's bytes", String(SecretStore.bytes(v), Charsets.ISO_8859_1))
        }
    }

    // ------------------------------------------------------------------ plain → encrypted

    @Test fun plainSecretsMoveIntoEnvelopesAndOnlyTheyLeaveThePlainFile() {
        val plain = oldPhone(); val sealed = MapKv("sealed"); val box = FakeBox()
        val s = store(plain, sealed, box)
        s.unlock()
        for ((k, v) in secrets) assertEquals("$k reads back the same", true, s.get(k) == v)
        assertEquals(setOf("theme2", "provider"), plain.m.keys)          // settings that aren't secret stay where they were
        assertEquals(secrets.keys, sealed.m.keys)
        assertNoSecretOnDisk(plain, sealed)
        assertEquals(4, s.moved)
        assertNull(s.problem)
        assertTrue(s.plainNames().isEmpty() && s.unreadableNames().isEmpty())
    }

    @Test fun anEnvelopeIsVersionedWithAFreshRandomIvForEveryValue() {
        val box = FakeBox()
        val a = SecretStore.bytes(SecretStore.envelope(box.seal("same value".toByteArray())))
        val b = SecretStore.bytes(SecretStore.envelope(box.seal("same value".toByteArray())))
        assertEquals(SecretStore.IV_BYTES + "same value".length + 16, a.size)   // iv ‖ ciphertext ‖ 16-byte tag
        assertFalse("two seals of one value share an IV", a.copyOfRange(0, 12).contentEquals(b.copyOfRange(0, 12)))
        assertTrue(SecretStore.envelope(a).startsWith("enc1:"))
    }

    @Test fun aSecondStartMovesNothingAndReadsTheEnvelopes() {
        val plain = oldPhone(); val sealed = MapKv("sealed"); val box = FakeBox()
        store(plain, sealed, box).unlock()
        val again = store(plain, sealed, box); again.unlock()
        assertEquals(0, again.moved)
        for ((k, v) in secrets) assertTrue("$k after a restart", again.get(k) == v)
    }

    // ------------------------------------------------------------------ a crash between any two steps

    @Test fun aCrashAtAnyStepOfTheMoveLeavesAWorkingCopyAndTheNextStartFinishes() {
        // how many operations a clean move takes: a crash is tried before and after each one of them
        val probe = mutableListOf<String>()
        run { val p = oldPhone(); val q = MapKv("sealed"); p.hook = { probe.add(it) }; q.hook = { probe.add(it) }; store(p, q, FakeBox()).unlock() }
        assertTrue(probe.size > 10)
        for (n in probe.indices) {
            val plain = oldPhone(); val sealed = MapKv("sealed"); val box = FakeBox()
            var i = 0
            val crashAt: (String) -> Unit = { if (i++ == n) throw Crash() }
            plain.hook = crashAt; sealed.hook = crashAt
            try { store(plain, sealed, box).unlock(); fail("no crash at step $n") } catch (_: Crash) {}
            plain.hook = {}; sealed.hook = {}
            // at the moment of the crash, every secret still has a working copy: plain, or an envelope that opens
            for ((k, v) in secrets) {
                val plainOk = plain.m[k] == v
                val envOk = sealed.m[k]?.let { e -> try { String(box.open(SecretStore.bytes(e))) == v } catch (_: Exception) { false } } ?: false
                assertTrue("after a crash at step $n (${probe[n]}) $k has no working copy", plainOk || envOk)
            }
            // the next start finishes the job: every secret readable, none left in plain text
            val next = store(plain, sealed, box); next.unlock()
            for ((k, v) in secrets) assertTrue("after a crash at step $n, $k reads back", next.get(k) == v)
            assertNoSecretOnDisk(plain, sealed)
        }
    }

    // ------------------------------------------------------------------ both copies present

    @Test fun bothCopiesTheVerifiedEnvelopeWinsAndThePlainCopyGoes() {
        val box = FakeBox(); val sealed = MapKv("sealed")
        sealed.m["sync_code"] = SecretStore.envelope(box.seal(code.toByteArray()))
        val plain = MapKv("plain", linkedMapOf("sync_code" to "ATLS-AAAA-BBBB-CCCC-DDDD-EEEE"))   // a different plain copy
        val before = sealed.m["sync_code"]
        val s = store(plain, sealed, box); s.unlock()
        assertTrue("the envelope's value is used", s.get("sync_code") == code)
        assertFalse(plain.m.containsKey("sync_code"))
        assertEquals(before, sealed.m["sync_code"])
    }

    @Test fun bothCopiesAnEnvelopeThatWontOpenLosesToThePlainCopy() {
        val box = FakeBox(); val sealed = MapKv("sealed")
        sealed.m["sync_code"] = SecretStore.envelope(box.seal("ATLS-OLD0-OLD0-OLD0-OLD0-OLD0".toByteArray()))
        box.wipeKey()                                            // that envelope can't be opened any more
        val plain = MapKv("plain", linkedMapOf("sync_code" to code))
        val s = store(plain, sealed, box); s.unlock()
        assertTrue(s.get("sync_code") == code)
        assertFalse(s.unreadable("sync_code"))
        assertFalse(plain.m.containsKey("sync_code"))
        assertTrue("moved afresh under the current key", String(box.open(SecretStore.bytes(sealed.m["sync_code"]!!))) == code)
    }

    // ------------------------------------------------------------------ the Keystore unavailable

    @Test fun keystoreRefusesThePlainCopyIsKeptAndFlaggedThenMovedAtTheNextStart() {
        val plain = oldPhone(); val sealed = MapKv("sealed"); val box = FakeBox().apply { sealFails = true }
        val s = store(plain, sealed, box); s.unlock()
        for ((k, v) in secrets) assertTrue("$k still works", s.get(k) == v)
        for ((k, v) in secrets) assertTrue("$k still in plain text", plain.m[k] == v)
        assertTrue(sealed.m.isEmpty())
        assertNotNull(s.problem)
        assertEquals(secrets.keys, s.plainNames())
        // the next start, with the Keystore working again
        box.sealFails = false
        val next = store(plain, sealed, box); next.unlock()
        assertNull(next.problem)
        assertNoSecretOnDisk(plain, sealed)
        for ((k, v) in secrets) assertTrue(next.get(k) == v)
    }

    @Test fun aWriteTheKeystoreRefusesStaysInPlainTextAndTheOlderEnvelopeGoes() {
        val plain = oldPhone(); val sealed = MapKv("sealed"); val box = FakeBox()
        val s = store(plain, sealed, box); s.unlock()
        box.sealFails = true
        val newer = "ATLS-NEW0-NEW0-NEW0-NEW0-NEW0"
        s.put("sync_code", newer)
        assertTrue(s.get("sync_code") == newer)
        assertTrue(plain.m["sync_code"] == newer)
        assertFalse("an older envelope must not win at the next start", sealed.m.containsKey("sync_code"))
        assertNotNull(s.problem)
        box.sealFails = false
        val next = store(plain, sealed, box); next.unlock()
        assertTrue(next.get("sync_code") == newer)
        assertFalse(plain.m.containsKey("sync_code"))
    }

    @Test fun aCheckThatFailsKeepsThePlainCopyAndPutsTheOldEnvelopeBack() {
        val box = FakeBox()
        // a file that, once written, reads back another value than the one written (a damaged write)
        val sealed = object : MapKv("sealed") {
            override fun get(name: String): String? = super.get(name)?.let { SecretStore.envelope(box.seal("ATLS-XXXX-XXXX-XXXX-XXXX-XXXX".toByteArray())) }
        }
        val plain = MapKv("plain", linkedMapOf("sync_code" to code))
        val s = store(plain, sealed, box); s.unlock()
        assertTrue(s.get("sync_code") == code)
        assertTrue("the plain copy stays when the check fails", plain.m["sync_code"] == code)
        assertNull("the envelope that failed the check is taken back", sealed.m["sync_code"])
        assertNotNull(s.problem)
    }

    // ------------------------------------------------------------------ an envelope that won't open later

    @Test fun anEnvelopeThatWontOpenReadsAsMissingIsFlaggedAndIsKeptUntilReplaced() {
        val plain = oldPhone(); val sealed = MapKv("sealed"); val box = FakeBox()
        store(plain, sealed, box).unlock()
        val kept = LinkedHashMap(sealed.m)
        box.wipeKey()                                            // the OS wiped the Keystore key
        val s = store(plain, sealed, box); s.unlock()
        for (k in secrets.keys) { assertNull("$k reads as missing", s.get(k)); assertTrue(s.unreadable(k)) }
        assertEquals("nothing was deleted", kept, sealed.m)
        // another secret written meanwhile leaves the unreadable ones alone
        s.put("keys_groq", "[]")
        for (k in secrets.keys) assertEquals(kept[k], sealed.m[k])
        // the user adds the key again: that one envelope is replaced, the rest stay kept
        s.put("keys_gemini", pool)
        assertFalse(s.unreadable("keys_gemini"))
        assertNotEquals(kept["keys_gemini"], sealed.m["keys_gemini"])
        assertEquals(kept["sync_code"], sealed.m["sync_code"])
        assertTrue(store(plain, sealed, box).let { it.unlock(); it.get("keys_gemini") == pool })
    }

    @Test fun aPassingErrorAtTheUnlockDestroysNothing() {
        val plain = oldPhone(); val sealed = MapKv("sealed"); val box = FakeBox()
        store(plain, sealed, box).unlock()
        box.openFails = true
        val s = store(plain, sealed, box); s.unlock()
        assertTrue(s.unreadable("sync_code"))
        box.openFails = false                                    // the Keystore is fine again by the next start
        val next = store(plain, sealed, box); next.unlock()
        for ((k, v) in secrets) assertTrue("$k survived the passing error", next.get(k) == v)
    }

    @Test fun shareMyAiKeysNeverReadsKeysItCouldntUnlockAsRemoved() {
        // this device saw two keys; this run its pool couldn't be unlocked, so the pool looks empty
        val m = JSONObject().put("added", JSONObject().put("TEST-CANARY-KEY-a", 10).put("TEST-CANARY-KEY-b", 10))
        val seen = listOf("TEST-CANARY-KEY-a", "TEST-CANARY-KEY-b")
        val other = JSONObject().put("added", JSONObject().put("TEST-CANARY-KEY-c", 20)).put("removed", JSONObject())
        // the danger: observing the empty pool would mark both as removed, and the other device would delete them too
        val naive = KeyShare.merge(KeyShare.observe(JSONObject(m.toString()), seen, emptyList(), 30), other)
        assertEquals(listOf("TEST-CANARY-KEY-c"), KeyShare.present(naive))
        // what Atlas does: nothing is observed, so nothing is removed, and the other device's keys fill the pool
        val safe = KeyShare.merge(KeyShare.mine(JSONObject(m.toString()), seen, emptyList(), 30, lost = true), other)
        assertEquals(listOf("TEST-CANARY-KEY-a", "TEST-CANARY-KEY-b", "TEST-CANARY-KEY-c"), KeyShare.present(safe))
        assertEquals(0, safe.getJSONObject("removed").length())
    }

    // ------------------------------------------------------------------ speed: one unlock per process

    @Test fun afterTheUnlockReadsAndUnchangedWritesNeverTouchTheCipher() {
        val plain = oldPhone(); val sealed = MapKv("sealed"); val box = FakeBox()
        val s = store(plain, sealed, box); s.unlock()
        val after = box.calls
        repeat(1000) { for (k in secrets.keys) s.get(k) }
        s.put("sync_code", code)                                 // the same value: nothing to seal
        assertEquals(after, box.calls)
    }

    @Test fun writesGoThroughTheWriterAndOnlyTheNewestValueIsSealed() {
        val plain = MapKv("plain"); val sealed = MapKv("sealed"); val box = FakeBox()
        val queue = ArrayDeque<Runnable>()
        val s = store(plain, sealed, box, Executor { queue.add(it) }); s.unlock()
        s.put("sync_code", "ATLS-1111-1111-1111-1111-1111"); s.put("sync_code", code)
        assertTrue("readable at once, before the writer runs", s.get("sync_code") == code)
        assertEquals(1, queue.size)                              // two quick writes of one name: one job
        while (queue.isNotEmpty()) queue.removeFirst().run()
        assertTrue(String(box.open(SecretStore.bytes(sealed.m["sync_code"]!!))) == code)
        s.remove("sync_code"); while (queue.isNotEmpty()) queue.removeFirst().run()
        assertFalse(sealed.m.containsKey("sync_code") || plain.m.containsKey("sync_code"))
    }

    // ------------------------------------------------------------------ no secret in a log line or an error

    @Test fun noSecretInAnyLogLineProblemOrError() {
        val box = FakeBox().apply { leakyErrors = true }
        // every path that logs or explains: a clean move, a refusal, a write refused, an envelope that won't open
        val plain = oldPhone(); val sealed = MapKv("sealed")
        store(plain, sealed, box).unlock()
        box.sealFails = true
        val p2 = oldPhone(); val s2 = store(p2, MapKv("sealed2"), box); s2.unlock()
        s2.put("keys_openai", pool)
        box.sealFails = false; box.openFails = true
        val s3 = store(plain, sealed, box); s3.unlock()
        assertTrue(logs.isNotEmpty())
        for (line in logs) assertNoSecretIn("a log line", line)
        assertNoSecretIn("the problem shown in Me", s2.problem)
        for (n in s3.unreadableNames()) assertNoSecretIn("an unreadable name", n)
        // the reasons come from exception class names, never their messages
        assertEquals("IllegalStateException", SecretStore.why(IllegalStateException("refused " + code)))
        try { SecretStore.bytes(code); fail() } catch (e: IllegalArgumentException) { assertNoSecretIn("an error message", e.message) }
    }

    @Test fun onlySecretNamesAreSecret() {
        for (n in listOf("sync_code", "keys_gemini", "keys_c_lx2", "keys_elevenlabs", "key_openai", "gemini_key", "keyshare_meta", "keyshare_inbox"))
            assertTrue(n, Secrets.isSecret(n))
        for (n in listOf("provider", "share_keys", "theme2", "model_gemini", "gemini_model", "gemini_endpoint", "base_custom", "eleven_voice", "link_name"))
            assertFalse(n, Secrets.isSecret(n))
    }
}
