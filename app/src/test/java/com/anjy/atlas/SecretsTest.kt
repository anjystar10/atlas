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
import java.util.concurrent.Executor
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey

/**
 * The rules of Secrets.kt (SecretStore, KeyRing, RingBox) on the JVM. The Android Keystore is replaced by software
 * AES-256 keys behind the same KeyRing.Keys interface (so RingBox's real AES-GCM code runs), and the two settings files
 * by maps that can "crash" (stop the process) before or after any operation. Every secret here is a fake made for the
 * test ("TEST-CANARY-…"), and no assertion message ever prints one.
 */
class SecretsTest {

    /** A simulated process death: an Error, so nothing that catches Exception can swallow it. */
    class Crash : Error("simulated crash")

    /** One settings file in memory. [hook] runs before and after every operation ("before sealed.put x"…). */
    open class MapKv(val label: String, val m: MutableMap<String, String> = LinkedHashMap(), var hook: (String) -> Unit = {}) : SecretStore.Kv {
        override fun all(): Map<String, String> { hook("before $label.all"); return LinkedHashMap(m).also { hook("after $label.all") } }
        override fun get(name: String): String? { hook("before $label.get $name"); return m[name].also { hook("after $label.get $name") } }
        override fun put(name: String, value: String): Boolean { hook("before $label.put $name"); m[name] = value; hook("after $label.put $name"); return true }
        override fun remove(name: String): Boolean { hook("before $label.remove $name"); m.remove(name); hook("after $label.remove $name"); return true }
        override fun putRemoving(name: String, value: String, gone: String): Boolean {
            hook("before $label.putRemoving $name"); m[name] = value; m.remove(gone); hook("after $label.putRemoving $name"); return true
        }
        override fun putAll(values: Map<String, String>): Boolean { hook("before $label.putAll"); m.putAll(values); hook("after $label.putAll"); return true }
        override fun removeAll(names: Collection<String>): Boolean { hook("before $label.removeAll"); names.forEach { m.remove(it) }; hook("after $label.removeAll"); return true }
    }

    /**
     * The Keystore, stood in for: software AES keys under aliases. [lying]: during a passing error it answers "no key"
     * (as keystore2's getEntry/containsAlias do); [failing]: it throws.
     */
    class FakeKeys : KeyRing.Keys<SecretKey> {
        val store = LinkedHashMap<String, SecretKey>()
        var lying = false; var failing = false
        override fun aliases(): List<String> { if (failing) throw IllegalStateException("keystore busy"); return if (lying) emptyList() else store.keys.toList() }
        override fun find(alias: String): SecretKey? { if (failing) throw IllegalStateException("keystore busy"); return if (lying) null else store[alias] }
        override fun make(alias: String): SecretKey {
            if (failing) throw IllegalStateException("refused")
            check(alias !in store) { "a key was made over an existing alias" }
            return KeyGenerator.getInstance("AES").apply { init(256) }.generateKey().also { store[alias] = it }
        }
        /** The OS wiped every key: envelopes sealed before can never be opened again. */
        fun wipe() = store.clear()
    }

    /** The cipher the phone uses (RingBox over a KeyRing), on [keys]; [sealFails]/[openFails] inject refusals; [leakyErrors] quote data. */
    class FakeBox(val keys: FakeKeys = FakeKeys()) : SecretStore.Box {
        private var n = 0
        private var ring = newRing()
        private fun newRing() = KeyRing(keys) { "atlas_secrets_k" + "%013d".format(++n + keys.store.size * 1000) }
        var sealFails = false; var openFails = false; var leakyErrors = false; var calls = 0
        /** A new process: the ring forgets which keys it had read. */
        fun restart() { ring = newRing() }
        override fun seal(plain: ByteArray): ByteArray {
            calls++
            if (sealFails) throw IllegalStateException(if (leakyErrors) "refused " + String(plain) else "refused")
            return RingBox(ring).seal(plain)
        }
        override fun open(sealed: ByteArray): ByteArray {
            calls++
            if (openFails) throw IllegalStateException(if (leakyErrors) "can't open " + String(sealed) else "can't open")
            return RingBox(ring).open(sealed)
        }
    }

    private val direct = Executor { it.run() }
    private val logs = mutableListOf<String>()

    // fake secrets as 0.12.0 left them in atlas_ui: a key pool, the sync code, Share My AI Keys' bookkeeping, and a
    // pre-pool key whose service never got a pool (key_openai): these four are moved and must read back
    private val pool = JSONArray().put(JSONObject().put("key", "TEST-CANARY-KEY-7f3a91c0d2b4e6a8").put("restUntil", 0).put("bad", false).put("fails", 0).put("problem", "")).toString()
    private val code = "ATLS-TQ7M-CANR-Y2K9-XW4P-HB3D"
    private val meta = JSONObject().put("gemini", JSONObject().put("added", JSONObject().put("TEST-CANARY-KEY-7f3a91c0d2b4e6a8", 5)).put("seen", JSONArray().put("TEST-CANARY-KEY-7f3a91c0d2b4e6a8"))).toString()
    private val single = "TEST-CANARY-KEY-single-5e1f02aa9c3b"
    private val secrets = mapOf("keys_gemini" to pool, "sync_code" to code, "keyshare_meta" to meta, "key_openai" to single)
    // and what the move deletes instead of sealing (review R4): empty pools 0.12.0 saved for services it looked at, and
    // a pre-pool Gemini key 0.12.0 had already folded into keys_gemini (review R5)
    private val folded = "TEST-CANARY-KEY-folded-0b8c66d41e2f"
    private val obsoleteOnes = mapOf("keys_groq" to "[]", "keys_cohere" to "[]", "gemini_key" to folded)
    private val distinctive = listOf("7f3a91c0d2b4e6a8", "TQ7M-CANR-Y2K9", "single-5e1f02aa9c3b", "folded-0b8c66d41e2f")

    private fun store(plain: MapKv, sealed: MapKv, box: FakeBox, writer: Executor = direct): SecretStore {
        box.restart()
        return SecretStore(plain, sealed, box, Secrets::isSecret, Secrets::obsolete, { logs.add(it) }, writer)
    }
    private fun oldPhone(): MapKv = MapKv("plain", LinkedHashMap(secrets + obsoleteOnes + ("theme2" to "dark") + ("provider" to "gemini")))
    private fun opens(box: FakeBox, env: String?): String? = try { env?.let { String(box.open(SecretStore.bytes(it))) } } catch (_: Exception) { null }

    /** Fails (without printing any secret) if [text] holds a secret or a recognisable piece of one. */
    private fun assertNoSecretIn(what: String, text: String?) {
        if (text == null) return
        for (v in secrets.values + folded) assertFalse("$what holds a whole secret", text.contains(v))
        for (d in distinctive) assertFalse("$what holds part of a secret", text.contains(d))
    }

    private fun assertNoSecretOnDisk(plain: MapKv, sealed: MapKv) {
        for ((k, v) in plain.m) assertNoSecretIn("the plain file ($k)", k + "=" + v)
        for ((k, v) in sealed.m) {
            assertTrue("$k is an enc1 envelope", v.startsWith("enc1:"))
            assertNoSecretIn("envelope $k", v)
            assertNoSecretIn("envelope $k's bytes", String(SecretStore.bytes(v), Charsets.ISO_8859_1))
        }
    }

    // ------------------------------------------------------------------ plain → encrypted

    @Test fun plainSecretsMoveIntoEnvelopesWhatIsntWorthKeepingIsDeletedAndOnlyTheyLeaveThePlainFile() {
        val plain = oldPhone(); val sealed = MapKv("sealed"); val box = FakeBox()
        val s = store(plain, sealed, box)
        s.unlock()
        for ((k, v) in secrets) assertTrue("$k reads back the same", s.get(k) == v)
        for (k in obsoleteOnes.keys) assertNull("$k isn't kept", s.get(k))
        assertEquals(setOf("theme2", "provider"), plain.m.keys)          // settings that aren't secret stay where they were
        assertEquals(secrets.keys, sealed.m.keys)                         // no envelope for an empty pool or a folded key
        assertNoSecretOnDisk(plain, sealed)
        assertEquals(4, s.moved)
        assertNull(s.problem)
        assertTrue(s.plainNames().isEmpty() && s.unreadableNames().isEmpty())
        assertEquals("one Keystore key", 1, box.keys.store.size)
    }

    @Test fun anEnvelopeIsVersionedWithAFreshRandomIvForEveryValue() {
        val box = FakeBox()
        val a = box.seal("same value".toByteArray()); val b = box.seal("same value".toByteArray())
        assertEquals(SecretStore.IV_BYTES + "same value".length + 16, a.size)   // iv ‖ ciphertext ‖ 16-byte tag
        assertFalse("two seals of one value share an IV", a.copyOfRange(0, 12).contentEquals(b.copyOfRange(0, 12)))
        assertTrue(SecretStore.envelope(a).startsWith("enc1:"))
    }

    @Test fun aSecondStartMovesNothingAndOpensOneEnvelopePerSecret() {
        val plain = oldPhone(); val sealed = MapKv("sealed"); val box = FakeBox()
        store(plain, sealed, box).unlock()
        val again = store(plain, sealed, box); again.unlock()
        assertEquals(0, again.moved)
        assertEquals("only the four kept secrets cost a Keystore open", 4, again.opened)
        for ((k, v) in secrets) assertTrue("$k after a restart", again.get(k) == v)
    }

    // ------------------------------------------------------------------ a crash between any two steps

    @Test fun aCrashAtAnyStepOfTheMoveLeavesAWorkingCopyAndTheNextStartFinishes() {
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
            for ((k, v) in secrets) assertTrue("after a crash at step $n (${probe[n]}) $k has no working copy",
                plain.m[k] == v || opens(box, sealed.m[k]) == v)
            val next = store(plain, sealed, box); next.unlock()
            for ((k, v) in secrets) assertTrue("after a crash at step $n, $k reads back", next.get(k) == v)
            assertNoSecretOnDisk(plain, sealed)
        }
    }

    @Test fun aCrashDuringTheMoveNeverBringsBackAPrePoolKeyTheUserHadRemoved() {
        // review R8: 0.12.0 left an emptied pool and the pre-pool copy of the key the user removed from it
        val probe = mutableListOf<String>()
        fun disk() = MapKv("plain", linkedMapOf("keys_gemini" to "[]", "gemini_key" to folded))
        run { val p = disk(); val q = MapKv("sealed"); p.hook = { probe.add(it) }; q.hook = { probe.add(it) }; store(p, q, FakeBox()).unlock() }
        for (n in probe.indices) {
            val plain = disk(); val sealed = MapKv("sealed"); val box = FakeBox(); var i = 0
            val h: (String) -> Unit = { if (i++ == n) throw Crash() }
            plain.hook = h; sealed.hook = h
            try { store(plain, sealed, box).unlock() } catch (_: Crash) {}
            plain.hook = {}; sealed.hook = {}
            val next = store(plain, sealed, box); next.unlock()
            assertNull("a crash at step $n (${probe[n]}) brought the removed key back", next.get("gemini_key"))
            assertFalse(sealed.m.containsKey("gemini_key") || plain.m.containsKey("gemini_key"))
        }
    }

    @Test fun aCrashAtAnyStepOfAWriteKeepsTheNewestValueThatReachedTheDisk() {
        // review R2: a write the Keystore refuses must not leave an older envelope that wins at the next start
        val newer = "ATLS-NEW0-NEW0-NEW0-NEW0-NEW0"
        for (refused in listOf(false, true)) {
            // the code is sealed, then a newer one is written (the Keystore refusing that seal, if [refused]); a crash at [crashAt]
            fun run(crashAt: Int, steps: MutableList<String>?): Triple<MapKv, MapKv, FakeBox> {
                val plain = MapKv("plain", linkedMapOf("sync_code" to code)); val sealed = MapKv("sealed"); val box = FakeBox()
                val s = store(plain, sealed, box); s.unlock()
                box.sealFails = refused
                var i = 0
                val h: (String) -> Unit = { steps?.add(it); if (i++ == crashAt) throw Crash() }
                plain.hook = h; sealed.hook = h
                try { s.put("sync_code", newer) } catch (_: Crash) {}
                plain.hook = {}; sealed.hook = {}; box.sealFails = false
                return Triple(plain, sealed, box)
            }
            val steps = mutableListOf<String>(); run(-1, steps)
            assertTrue(steps.isNotEmpty())
            for (n in steps.indices) {
                val (plain, sealed, box) = run(n, null)
                val newOnDisk = plain.m["sync_code"] == newer || sealed.m["sync_code"] == SecretStore.RAW + newer || opens(box, sealed.m["sync_code"]) == newer
                val next = store(plain, sealed, box); next.unlock()
                assertTrue("refused=$refused, a crash at write step $n (${steps[n]}): the newest value on disk must win",
                    next.get("sync_code") == (if (newOnDisk) newer else code))
            }
        }
    }

    @Test fun aCrashWhileSealingAPlainKeptValueLeavesItReadable() {
        val probe = mutableListOf<String>()
        fun disk(): Pair<MapKv, MapKv> = MapKv("plain") to MapKv("sealed", linkedMapOf("sync_code" to SecretStore.RAW + code))
        run { val (p, q) = disk(); p.hook = { probe.add(it) }; q.hook = { probe.add(it) }; store(p, q, FakeBox()).unlock() }
        assertTrue(probe.any { it.contains("#next") })
        for (n in probe.indices) {
            val (plain, sealed) = disk(); val box = FakeBox(); var i = 0
            val h: (String) -> Unit = { if (i++ == n) throw Crash() }
            plain.hook = h; sealed.hook = h
            try { store(plain, sealed, box).unlock() } catch (_: Crash) {}
            plain.hook = {}; sealed.hook = {}
            val next = store(plain, sealed, box); next.unlock()
            assertTrue("crash at step $n (${probe[n]}): the code reads back", next.get("sync_code") == code)
            assertNoSecretOnDisk(plain, sealed)
        }
    }

    // ------------------------------------------------------------------ both copies present

    @Test fun bothCopiesTheVerifiedEnvelopeWinsAndThePlainCopyGoes() {
        val box = FakeBox(); val sealed = MapKv("sealed")
        sealed.m["sync_code"] = SecretStore.envelope(box.seal(code.toByteArray()))
        val plain = MapKv("plain", linkedMapOf("sync_code" to "ATLS-AAAA-BBBB-CCCC-DDDD-EEEE"))   // 0.12.0's older copy
        val before = sealed.m["sync_code"]
        val s = store(plain, sealed, box); s.unlock()
        assertTrue("the envelope's value is used", s.get("sync_code") == code)
        assertFalse(plain.m.containsKey("sync_code"))
        assertEquals(before, sealed.m["sync_code"])
    }

    @Test fun bothCopiesAnEnvelopeThatWontOpenThisRunIsNeitherOverwrittenNorReplacedByTheOlderCopy() {
        // review R3: the plain copy 0.12.0 left may be older than the envelope; a passing open error must not let it win
        val box = FakeBox(); val sealed = MapKv("sealed")
        sealed.m["sync_code"] = SecretStore.envelope(box.seal("ATLS-NEW1-NEW1-NEW1-NEW1-NEW1".toByteArray()))
        val plain = MapKv("plain", linkedMapOf("sync_code" to "ATLS-OLD1-OLD1-OLD1-OLD1-OLD1"))
        val env = sealed.m["sync_code"]
        box.openFails = true
        val s = store(plain, sealed, box); s.unlock()
        assertNull("neither copy is used this run", s.get("sync_code"))
        assertTrue(s.unreadable("sync_code"))
        assertEquals("the envelope is untouched", env, sealed.m["sync_code"])
        assertTrue("the plain copy is untouched", plain.m["sync_code"] == "ATLS-OLD1-OLD1-OLD1-OLD1-OLD1")
        box.openFails = false
        val next = store(plain, sealed, box); next.unlock()
        assertTrue("the newer envelope wins once it opens", next.get("sync_code") == "ATLS-NEW1-NEW1-NEW1-NEW1-NEW1")
        assertFalse(plain.m.containsKey("sync_code"))
    }

    // ------------------------------------------------------------------ the Keystore unavailable

    @Test fun keystoreRefusesThePlainCopyIsKeptWhereItIsAndFlaggedThenMovedAtTheNextStart() {
        val plain = oldPhone(); val sealed = MapKv("sealed"); val box = FakeBox().apply { sealFails = true }
        val s = store(plain, sealed, box); s.unlock()
        for ((k, v) in secrets) assertTrue("$k still works", s.get(k) == v)
        for ((k, v) in secrets) assertTrue("$k still in plain text", plain.m[k] == v)
        assertTrue(sealed.m.isEmpty())
        assertNotNull(s.problem)
        assertEquals(secrets.keys, s.plainNames())
        box.sealFails = false
        val next = store(plain, sealed, box); next.unlock()
        assertNull(next.problem)
        assertNoSecretOnDisk(plain, sealed)
        for ((k, v) in secrets) assertTrue(next.get(k) == v)
    }

    @Test fun aWriteTheKeystoreRefusesReplacesItsEnvelopeInOneWriteAndIsSealedAtTheNextStart() {
        val plain = oldPhone(); val sealed = MapKv("sealed"); val box = FakeBox()
        val s = store(plain, sealed, box); s.unlock()
        box.sealFails = true
        val newer = "ATLS-NEW0-NEW0-NEW0-NEW0-NEW0"
        s.put("sync_code", newer)
        assertTrue(s.get("sync_code") == newer)
        assertTrue("kept in plain text in place of the envelope", sealed.m["sync_code"] == SecretStore.RAW + newer)
        assertFalse(plain.m.containsKey("sync_code"))
        assertNotNull(s.problem)
        box.sealFails = false
        val next = store(plain, sealed, box); next.unlock()
        assertTrue(next.get("sync_code") == newer)
        assertNull(next.problem)
        assertNoSecretOnDisk(plain, sealed)
    }

    @Test fun aCheckThatFailsKeepsThePlainCopyAndTakesItsEnvelopeBack() {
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
        box.keys.wipe()                                          // the OS wiped the Keystore key
        val s = store(plain, sealed, box); s.unlock()
        for (k in secrets.keys) { assertNull("$k reads as missing", s.get(k)); assertTrue(s.unreadable(k)) }
        assertEquals("nothing was deleted", kept, sealed.m)
        s.put("keys_groq", "[]")                                  // another secret written meanwhile leaves them alone
        for (k in secrets.keys) assertEquals(kept[k], sealed.m[k])
        s.put("keys_gemini", pool)                                // the user adds the key again: that one is replaced
        assertFalse(s.unreadable("keys_gemini"))
        assertNotEquals(kept["keys_gemini"], sealed.m["keys_gemini"])
        assertEquals(kept["sync_code"], sealed.m["sync_code"])
        assertTrue(store(plain, sealed, box).let { it.unlock(); it.get("keys_gemini") == pool })
    }

    @Test fun anUnexpectedErrorInTheUnlockNeverCrashesAtlasOrLosesAKey() {
        val plain = oldPhone()
        val broken = object : MapKv("sealed") { override fun all(): Map<String, String> = throw IllegalStateException("unexpected") }
        val s = store(plain, broken, FakeBox())
        s.unlock()                                               // no exception reaches the caller
        for ((k, v) in secrets) assertTrue("$k works from its plain copy", s.get(k) == v)
        for ((k, v) in secrets) assertTrue("$k's plain copy is kept", plain.m[k] == v)
        assertNotNull(s.problem)
    }

    @Test fun aPassingErrorAtTheUnlockDestroysNothing() {
        val plain = oldPhone(); val sealed = MapKv("sealed"); val box = FakeBox()
        store(plain, sealed, box).unlock()
        box.openFails = true
        val s = store(plain, sealed, box); s.unlock()
        assertTrue(s.unreadable("sync_code"))
        box.openFails = false
        val next = store(plain, sealed, box); next.unlock()
        for ((k, v) in secrets) assertTrue("$k survived the passing error", next.get(k) == v)
    }

    // ------------------------------------------------------------------ the Keystore key itself (review R1)

    @Test fun aKeystoreThatWronglySaysNoKeyNeverGetsTheOldKeyReplaced() {
        val keys = FakeKeys(); val box = FakeBox(keys)
        val plain = oldPhone(); val sealed = MapKv("sealed")
        store(plain, sealed, box).unlock()
        val first = keys.store.keys.single(); val firstKey = keys.store[first]
        // a passing keystore2 error: the key "isn't there", and the first write of the run has to seal
        keys.lying = true
        val s = store(plain, sealed, box); s.unlock()
        s.put("keys_openai", pool)
        assertTrue("the old key is still there, unchanged", keys.store[first] === firstKey)
        assertEquals("the write sealed under a new alias, never the old one", 2, keys.store.size)
        // the error passes: old and new envelopes both open
        keys.lying = false
        val next = store(plain, sealed, box); next.unlock()
        for ((k, v) in secrets) assertTrue("$k opens after the error", next.get(k) == v)
        assertTrue(next.get("keys_openai") == pool)
        assertTrue(next.unreadableNames().isEmpty())
    }

    @Test fun aKeystoreThatThrowsMakesNoKeyAndKeepsTheValueInPlainText() {
        val keys = FakeKeys(); val box = FakeBox(keys)
        val plain = oldPhone(); val sealed = MapKv("sealed")
        store(plain, sealed, box).unlock()
        keys.failing = true
        val s = store(plain, sealed, box); s.unlock()
        s.put("sync_code", "ATLS-NEW0-NEW0-NEW0-NEW0-NEW0")
        assertEquals("no key is made during an error", 1, keys.store.size)
        assertTrue(sealed.m["sync_code"] == SecretStore.RAW + "ATLS-NEW0-NEW0-NEW0-NEW0-NEW0")
        keys.failing = false
        val next = store(plain, sealed, box); next.unlock()
        assertTrue(next.get("sync_code") == "ATLS-NEW0-NEW0-NEW0-NEW0-NEW0")
        assertTrue(next.get("keys_gemini") == pool)
    }

    @Test fun anEmptyPoolIsNeverSavedInPlaceOfKeysThatCouldntBeUnlocked() {
        // review R7: removeKey, wakeKey, rest and worked save the pool; on an unreadable pool that list is empty
        val k = Providers.KeyEntry("TEST-CANARY-KEY-r7")
        assertFalse(Providers.mayReplace(emptyList(), unreadable = true))
        assertTrue(Providers.mayReplace(listOf(k), unreadable = true))      // a key the user (or a share) adds replaces them
        assertTrue(Providers.mayReplace(emptyList(), unreadable = false))   // removing the last readable key is fine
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
        assertTrue(opens(box, sealed.m["sync_code"]) == code)
        s.remove("sync_code"); while (queue.isNotEmpty()) queue.removeFirst().run()
        assertFalse(sealed.m.containsKey("sync_code") || plain.m.containsKey("sync_code"))
    }

    // ------------------------------------------------------------------ no secret in a log line or an error

    @Test fun noSecretInAnyLogLineProblemOrError() {
        val box = FakeBox().apply { leakyErrors = true }
        val plain = oldPhone(); val sealed = MapKv("sealed")
        store(plain, sealed, box).unlock()                       // a clean move
        box.sealFails = true
        val p2 = oldPhone(); val s2 = store(p2, MapKv("sealed2"), box); s2.unlock()   // the Keystore refusing the move
        s2.put("keys_openai", pool)                              // and a write
        box.sealFails = false; box.openFails = true
        val s3 = store(plain, sealed, box); s3.unlock()          // envelopes that won't open
        assertTrue(logs.isNotEmpty())
        for (line in logs) assertNoSecretIn("a log line", line)
        assertNoSecretIn("the problem shown in Me", s2.problem)
        for (n in s3.unreadableNames()) assertNoSecretIn("an unreadable name", n)
        assertEquals("IllegalStateException", SecretStore.why(IllegalStateException("refused " + code)))
        try { SecretStore.bytes(code); fail() } catch (e: IllegalArgumentException) { assertNoSecretIn("an error message", e.message) }
    }

    @Test fun rememberedVoicesAreNamedByAFingerprintNeverByTheKeysLastCharacters() {
        val gem = "TEST-CANARY-KEY-voice-3c9e51a0d7b2"; val el = "TEST-CANARY-KEY-eleven-8d2b71f04c6a"
        val tag = Speech.VoiceCache.keyTag(gem)
        assertEquals("a787ee0ae709", tag)                         // the same fingerprint the PC's speech.js makes
        val before = linkedMapOf(
            "atlas_voice_designed@a0d7b2" to "v3-1|a0d7b2|voice_x|1000",   // a key still in the pool: renamed
            "atlas_voice_library@zz9zz9" to "v3-1|zz9zz9|-|1000",         // a key that's gone: deleted
            "eleven_voice" to "f04c6a|voice_e")
        val edits = Speech.VoiceCache.retag(before, listOf(gem), listOf(el))
        val after = LinkedHashMap(before); edits.forEach { (k, v) -> if (v == null) after.remove(k) else after[k] = v }
        assertEquals("v3-1|$tag|voice_x|1000", after["atlas_voice_designed@$tag"])
        assertEquals(Speech.VoiceCache.keyTag(el) + "|voice_e", after["eleven_voice"])
        assertEquals(2, after.size)
        for ((k, v) in after) for (tail in listOf("a0d7b2", "f04c6a", "zz9zz9")) assertFalse("a key's last characters stay in $k", (k + v).contains(tail))
        assertTrue("a second run changes nothing", Speech.VoiceCache.retag(after, listOf(gem), listOf(el)).isEmpty())
        // review R9: a pool that couldn't be unlocked this run (null) leaves its voices alone until a later start
        assertTrue(Speech.VoiceCache.retag(before, null, null).isEmpty())
        assertEquals(setOf("atlas_voice_designed@a0d7b2", "atlas_voice_library@zz9zz9"), Speech.VoiceCache.retag(before, listOf(gem), null).filterValues { it == null }.keys)
    }

    @Test fun aServicesErrorThatQuotesAKeyKeepsNoPieceOfIt() {
        // review R12: the same vectors as desktop/test/secrets.test.mjs
        assertEquals("DeepSeek turned the key down: Authentication Fails, Your api key: [key] is invalid",
            Providers.explain("DeepSeek", 401, "{\"error\":{\"message\":\"Authentication Fails, Your api key: ****abcd is invalid\"}}"))
        assertEquals("OpenAI turned the key down: Incorrect API key provided: [key]. You can find your API key at https://platform.openai.com/account/api-keys.",
            Providers.explain("OpenAI", 401, "{\"error\":{\"message\":\"Incorrect API key provided: sk-ab12************************wxyz. You can find your API key at https://platform.openai.com/account/api-keys.\"}}"))
        assertEquals("Invalid API key: [key]", KeyRouter.scrubKeys("Invalid API key: gsk_abcdefgh1234"))
        assertEquals("API key [key] is invalid", KeyRouter.scrubKeys("API key AIzaSyA-abcdefghijklmnopqrstu is invalid"))
        for (same in listOf("API key not valid. Please pass a valid API key.", "invalid x-api-key", "skip the risk-free sk- path", "press_keys failed"))
            assertEquals(same, KeyRouter.scrubKeys(same))
    }

    @Test fun onlySecretNamesAreSecret() {
        for (n in listOf("sync_code", "keys_gemini", "keys_c_lx2", "keys_elevenlabs", "key_openai", "gemini_key", "keyshare_meta", "keyshare_inbox"))
            assertTrue(n, Secrets.isSecret(n))
        for (n in listOf("provider", "share_keys", "theme2", "model_gemini", "gemini_model", "gemini_endpoint", "base_custom", "eleven_voice", "link_name"))
            assertFalse(n, Secrets.isSecret(n))
    }
}
