package com.anjy.atlas

import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test
import java.io.IOException
import java.util.Base64
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.SecretKeySpec

/**
 * The phone's other secure stores (Vault, Connections, Trading, Email) on the JVM: their Keystore keys (StoreKeys) and
 * their encrypted files (SealedFile, VaultBook, NamedBook, SealedText), as the stores use them.
 *
 * The same approach as SecretsTest (0.12.1): the Android Keystore is replaced by software AES-256 keys behind
 * KeyRing.Keys, so the real AES-GCM code runs, and the files by a map that can "crash" before or after any operation.
 * The stand-in Keystore here behaves as keystore2 does (AOSP; review R1 of 0.12.1): during a passing error ([Keystore2.
 * lying]) its alias list is empty and a lookup answers "no key", and making a key under an alias that exists *replaces*
 * the old key, so whatever was sealed with it can never be opened again.
 *
 * Every secret here is a fake made for the test ("TEST-CANARY-…"), and no assertion message prints one.
 */
class SealedStoresTest {

    /** A simulated process death: an Error, so nothing that catches Exception can swallow it. */
    class Crash : Error("simulated crash")

    /** keystore2, stood in for. [lying]: a passing error (empty list, "no key"); [failing]: it throws. */
    class Keystore2 : KeyRing.Keys<SecretKey> {
        val store = LinkedHashMap<String, SecretKey>()
        var lying = false; var failing = false
        /** keystore2's alias list swallows an error and comes back empty, while getKey still answers truthfully (review N1 of 0.12.1). */
        var listEmpty = false
        /** Keys made over an alias that already held one: each of those destroyed the old key. */
        var replaced = 0
        override fun aliases(): List<String> { if (failing) throw IllegalStateException("keystore busy"); return if (lying || listEmpty) emptyList() else store.keys.toList() }
        override fun find(alias: String): SecretKey? { if (failing) throw IllegalStateException("keystore busy"); return if (lying) null else store[alias] }
        override fun make(alias: String): SecretKey {
            if (failing) throw IllegalStateException("refused")
            if (alias in store) replaced++                 // keystore2 rebinds the alias: the old key is gone for good
            return KeyGenerator.getInstance("AES").apply { init(256) }.generateKey().also { store[alias] = it }
        }
        /** A key an earlier Atlas made under [alias]. */
        fun earlier(alias: String, key: SecretKey = KeyGenerator.getInstance("AES").apply { init(256) }.generateKey()) = key.also { store[alias] = it }
    }

    /** A cipher with injectable failures in front of a store's real one; [leaky] errors quote the data, as a careless cipher's might. */
    class Flaky(val inner: SecretStore.Box) : SecretStore.Box {
        var sealFails = false; var openFails = false; var leaky = false; var calls = 0
        override fun seal(plain: ByteArray): ByteArray { calls++; if (sealFails) throw IllegalStateException(if (leaky) "refused " + String(plain) else "refused"); return inner.seal(plain) }
        override fun open(sealed: ByteArray): ByteArray { calls++; if (openFails) throw IllegalStateException(if (leaky) "can't open " + String(sealed, Charsets.ISO_8859_1) else "can't open"); return inner.open(sealed) }
    }

    /** The app's files folder in memory. [hook] runs before and after every operation; [readFails] makes the main files unreadable (an I/O error). */
    class MemDisk(var hook: (String) -> Unit = {}) : SealedFile.Disk {
        val files = LinkedHashMap<String, ByteArray>()
        var readFails = false
        override fun read(path: String): ByteArray? {
            hook("before read $path")
            if (readFails && !path.startsWith(SealedFile.PARKED_DIR + "/")) throw IOException("i/o error")
            return files[path]?.copyOf().also { hook("after read $path") }
        }
        override fun write(path: String, bytes: ByteArray) { hook("before write $path"); files[path] = bytes.copyOf(); hook("after write $path") }
        override fun delete(path: String) { hook("before delete $path"); files.remove(path); hook("after delete $path") }
        override fun list(dir: String): List<String> = files.keys.filter { it.startsWith("$dir/") }.map { it.removePrefix("$dir/") }
        fun parked() = files.keys.filter { it.startsWith(SealedFile.PARKED_DIR + "/") }
    }

    private val logs = mutableListOf<String>()
    private var aliasN = 0
    /** A store's cipher as it is in a fresh process (a new KeyRing: nothing read from the Keystore yet). */
    private fun box(ks: Keystore2, f: StoreKeys.Family): SecretStore.Box =
        StoreKeys.box(ks, f) { StoreKeys.newAlias(f.prefix, 1_765_000_000_000L + ++aliasN, byteArrayOf(0, 0, 0, aliasN.toByte())) }

    private fun vault(disk: MemDisk, b: SecretStore.Box) = VaultBook(SealedFile(disk, "vault.enc", b, StoreMerge::byId, { logs.add(it) }, { 1_765_000_000_000L + logs.size }))
    private fun named(disk: MemDisk, name: String, b: SecretStore.Box, keep: (String) -> Boolean = { true }) =
        NamedBook(SealedFile(disk, name, b, { main, parked -> StoreMerge.byName(main, parked, keep) }, { logs.add(it) }, { 1_765_000_000_000L + logs.size }))

    // ------------------------------------------------------------------ what earlier Atlas versions saved (0.12.1 and before)

    /** How Vault.kt, Connections.kt and Trading.kt sealed their files before 0.12.2: iv ‖ ciphertext ‖ tag, one fixed key. */
    private fun oldSeal(key: SecretKey, plain: String): ByteArray {
        val c = Cipher.getInstance("AES/GCM/NoPadding").apply { init(Cipher.ENCRYPT_MODE, key) }
        return c.iv + c.doFinal(plain.toByteArray(Charsets.UTF_8))
    }
    /** How they opened them (so: can an earlier Atlas still open what this one writes?). */
    private fun oldOpen(key: SecretKey, raw: ByteArray): String {
        val c = Cipher.getInstance("AES/GCM/NoPadding").apply { init(Cipher.DECRYPT_MODE, key, GCMParameterSpec(128, raw, 0, 12)) }
        return String(c.doFinal(raw, 12, raw.size - 12), Charsets.UTF_8)
    }
    /** Email.kt before 0.12.2: the password as base64 (NO_WRAP) of iv ‖ ciphertext ‖ tag, inside email.json. */
    private fun oldEmailSeal(key: SecretKey, pw: String) = Base64.getEncoder().encodeToString(oldSeal(key, pw))

    private fun entry(id: String, name: String, pw: String) = JSONObject().put("id", id).put("name", name).put("site", "$name.example").put("username", "king")
        .put("password", pw).put("notes", "").put("trusted", false).put("updated", 1_765_000_000_000L)
    private val gmail = entry("v1", "gmail", "TEST-CANARY-PW-gmail-6d02f1")
    private val shop = entry("v2", "shop", "TEST-CANARY-PW-shop-91ab3e")
    private val oldVault = JSONArray().put(gmail).put(shop).toString()
    private val ghHeaders = JSONObject().put("Authorization", "Bearer TEST-CANARY-TOKEN-gh-5a7c0e")
    private val notionHeaders = JSONObject().put("Authorization", "Bearer TEST-CANARY-TOKEN-notion-e44d19")
    private val oldTokens = JSONObject().put("github", ghHeaders).put("notion", notionHeaders).toString()
    private val bybitKeys = JSONObject().put("key", "TEST-CANARY-BYBIT-KEY-0f3d").put("secret", "TEST-CANARY-BYBIT-SECRET-77e2a9")
    private val topstepKeys = JSONObject().put("userName", "king").put("apiKey", "TEST-CANARY-PX-KEY-c1b580")
    private val oldTradingKeys = JSONObject().put("acct-bybit01", bybitKeys).put("acct-px00001", topstepKeys).toString()
    private val appPassword = "TEST-CANARY-APPPW-b81f"
    private val canaries = listOf("TEST-CANARY", "6d02f1", "91ab3e", "5a7c0e", "e44d19", "0f3d", "77e2a9", "c1b580", "b81f", "3c9e71")

    private fun ids(list: List<JSONObject>) = list.map { it.optString("id") }.toSet()
    private fun assertNoSecretIn(what: String, text: String?) { if (text != null) for (c in canaries) assertFalse("$what holds a secret or a piece of one", text.contains(c)) }

    // ------------------------------------------------------------------ the flaw: a passing Keystore error replaced the key (0.12.1 review R1)

    @Test fun vaultAPassingKeystoreErrorNeverReplacesItsKeyNorLosesASignIn() {
        val ks = Keystore2(); val disk = MemDisk()
        val old = ks.earlier(StoreKeys.VAULT.legacy)
        disk.files["vault.enc"] = oldSeal(old, oldVault)
        // a run during a passing keystore2 error: Me → Vault reads, then the user saves a new sign-in
        ks.lying = true
        val during = vault(disk, box(ks, StoreKeys.VAULT))
        during.all()
        try { during.save(entry("v3", "bank", "TEST-CANARY-PW-bank-0c55aa")) } catch (_: Exception) {}
        assertEquals("no key was made over the vault's key", 0, ks.replaced)
        assertSame("the vault's key is the one it always had", old, ks.store[StoreKeys.VAULT.legacy])
        // the error passes: every sign-in saved before it is still there
        ks.lying = false
        val after = vault(disk, box(ks, StoreKeys.VAULT))
        assertTrue("the sign-ins saved before the error survived", ids(after.all()).containsAll(setOf("v1", "v2")))
        assertNull(after.problem)
    }

    @Test fun connectionsAPassingKeystoreErrorNeverReplacesItsKeyNorLosesAToken() {
        val ks = Keystore2(); val disk = MemDisk()
        val old = ks.earlier(StoreKeys.CONNECTIONS.legacy)
        disk.files["connections.enc"] = oldSeal(old, oldTokens)
        ks.lying = true
        val during = named(disk, "connections.enc", box(ks, StoreKeys.CONNECTIONS))
        during.all()
        try { during.put("linear", JSONObject().put("Authorization", "Bearer TEST-CANARY-TOKEN-linear")) } catch (_: Exception) {}
        assertEquals("no key was made over the connections' key", 0, ks.replaced)
        assertSame(old, ks.store[StoreKeys.CONNECTIONS.legacy])
        ks.lying = false
        val after = named(disk, "connections.enc", box(ks, StoreKeys.CONNECTIONS))
        assertTrue("github's token survived", after.get("github")?.toString() == ghHeaders.toString())
        assertTrue("notion's token survived", after.get("notion")?.toString() == notionHeaders.toString())
    }

    @Test fun tradingAPassingKeystoreErrorNeverReplacesItsKeyNorLosesAnAccountsKeys() {
        val ks = Keystore2(); val disk = MemDisk()
        val old = ks.earlier(StoreKeys.TRADING.legacy)
        disk.files["trading-keys.enc"] = oldSeal(old, oldTradingKeys)
        ks.lying = true
        val during = named(disk, "trading-keys.enc", box(ks, StoreKeys.TRADING))
        assertNull("no keys to trade with during the error: no order goes out", during.get("acct-bybit01"))
        try { during.put("acct-new0001", JSONObject().put("key", "TEST-CANARY-NEWKEY").put("secret", "TEST-CANARY-NEWSECRET")) } catch (_: Exception) {}
        assertEquals("no key was made over the trading keys' key", 0, ks.replaced)
        assertSame(old, ks.store[StoreKeys.TRADING.legacy])
        ks.lying = false
        val after = named(disk, "trading-keys.enc", box(ks, StoreKeys.TRADING))
        assertTrue("Bybit's keys survived", after.get("acct-bybit01")?.toString() == bybitKeys.toString())
        assertTrue("the prop firm's keys survived", after.get("acct-px00001")?.toString() == topstepKeys.toString())
    }

    @Test fun emailAPassingKeystoreErrorNeverReplacesTheKeyThePasswordWasSealedWith() {
        val ks = Keystore2()
        val old = ks.earlier(StoreKeys.EMAIL.legacy)
        val saved = oldEmailSeal(old, appPassword)      // what email.json holds
        // during the error, Atlas tries to read mail: the password can't be opened, and that must cost nothing
        ks.lying = true
        try { SealedText(box(ks, StoreKeys.EMAIL)).open(saved); fail("opened without a key") } catch (_: Exception) {}
        assertEquals("no key was made over the email key", 0, ks.replaced)
        assertSame(old, ks.store[StoreKeys.EMAIL.legacy])
        ks.lying = false
        assertTrue("the saved app password opens after the error", SealedText(box(ks, StoreKeys.EMAIL)).open(saved) == appPassword)
    }

    @Test fun aKeystoreThatThrowsMakesNoKeyAndChangesNothing() {
        val ks = Keystore2(); val disk = MemDisk()
        val old = ks.earlier(StoreKeys.VAULT.legacy)
        val before = oldSeal(old, oldVault); disk.files["vault.enc"] = before
        ks.failing = true
        val v = vault(disk, box(ks, StoreKeys.VAULT))
        assertTrue(v.all().isEmpty()); assertNotNull("Me → Vault says so", v.problem)
        try { v.save(entry("v3", "bank", "TEST-CANARY-PW-bank-0c55aa")); fail("saved without a working Keystore") } catch (e: SealedFile.Refused) { assertNoSecretIn("the error", e.message) }
        assertEquals("no key is made during an error", 1, ks.store.size)
        assertTrue("vault.enc is untouched", disk.files["vault.enc"]!!.contentEquals(before))
        ks.failing = false
        assertEquals(setOf("v1", "v2"), ids(vault(disk, box(ks, StoreKeys.VAULT)).all()))
    }

    @Test fun everyStoresNewKeysSortAfterItsOldKeyAndNeverTakeItsName() {
        val prefixes = StoreKeys.ALL.map { it.prefix } + "atlas_secrets_k"
        for (f in StoreKeys.ALL) {
            val alias = StoreKeys.newAlias(f.prefix, 0L, byteArrayOf(0, 0, 0, 0))
            assertTrue("${f.prefix}: a new key is the newest, so it seals", alias > f.legacy)
            assertTrue("${f.prefix}: a newer key sorts after an older one", StoreKeys.newAlias(f.prefix, 2L, byteArrayOf(0, 0, 0, 0)) > StoreKeys.newAlias(f.prefix, 1L, byteArrayOf(-1, -1, -1, -1)))
            assertFalse("${f.legacy} isn't in ${f.prefix}'s family", f.legacy.startsWith(f.prefix))
            for (p in prefixes) if (p != f.prefix) assertFalse("${f.prefix} and $p don't overlap", p.startsWith(f.prefix) || f.prefix.startsWith(p) || f.legacy.startsWith(p))
            val ks = Keystore2()
            val scoped = StoreKeys.Scoped(ks, f.prefix, f.legacy)
            try { scoped.make(f.legacy); fail("${f.legacy} was made") } catch (_: IllegalArgumentException) {}
            ks.lying = true
            assertTrue("the old alias is asked for by name even when the list comes back empty", f.legacy in scoped.aliases())
        }
    }

    @Test fun anAliasListThatComesBackEmptyStillOpensEverythingWithTheOldKey() {
        val ks = Keystore2(); val disk = MemDisk()
        val old = ks.earlier(StoreKeys.VAULT.legacy)
        val before = oldSeal(old, oldVault); disk.files["vault.enc"] = before
        ks.listEmpty = true
        val v = vault(disk, box(ks, StoreKeys.VAULT))
        assertEquals("the old key is asked for by name", setOf("v1", "v2"), ids(v.all()))
        v.save(entry("v3", "bank", "TEST-CANARY-PW-bank-0c55aa"))
        assertEquals("no second key was needed", 1, ks.store.size)
        assertTrue("nothing was kept aside", disk.parked().isEmpty())
        assertTrue("still sealed with the old key", oldOpen(old, disk.files["vault.enc"]!!).contains("\"v3\""))
    }

    @Test fun aFreshInstallMakesItsFirstKeyUnderANewAliasNeverTheOldOne() {
        val ks = Keystore2(); val disk = MemDisk()
        vault(disk, box(ks, StoreKeys.VAULT)).save(gmail)
        assertEquals(1, ks.store.size)
        assertTrue(ks.store.keys.single().startsWith(StoreKeys.VAULT.prefix))
        assertEquals(setOf("v1"), ids(vault(disk, box(ks, StoreKeys.VAULT)).all()))
    }

    // ------------------------------------------------------------------ old formats: existing users' data opens, and stays as it was

    @Test fun filesSavedByEarlierAtlasOpenByteForByte() {
        // byte-exact fixtures: a fixed key and IV through the pre-0.12.2 seal (see the report). vault.enc, connections.enc and
        // trading-keys.enc share this format; email.json's password is its base64.
        val key = SecretKeySpec(ByteArray(32) { (it + 1).toByte() }, "AES")
        val vaultEnc = hex("a0a1a2a3a4a5a6a7a8a9aaabe2aa1f0f99976026093f8047d3eb41e932f58a3b151140c34a3abc917062fa4658a5fcead5f0d1574e19b5f7d245604076d917a8a9b59dba25c6afd2b745621ac223ce818c116e9ab3fe21b467a29ab2bdf373651b993f54e5d0b65b94b422ce76ba206763b51dfaf0a40d373d27ae9fcc820e5ae2b3e5b4f3d06a9ac8295da19ffe64c513e7c7d13507823466478b84df15ec1ea3a77f46157ea06f48133f7719e0aded6ea9132b75d80d2d544cf11929b924f00c45618666ec0b451a9c3bd2")
        val emailPass = "oKGio6Slpqeoqaqr7ZRuMtD2G0o+XPtGsNVw1AD60iFpDqNssZlg0xyF3TCd/qxkR/E="
        val ks = Keystore2(); ks.earlier(StoreKeys.VAULT.legacy, key); ks.earlier(StoreKeys.EMAIL.legacy, key)
        val disk = MemDisk(); disk.files["vault.enc"] = vaultEnc
        val list = vault(disk, box(ks, StoreKeys.VAULT)).all()
        assertEquals(1, list.size)
        assertEquals("My Gmail", list[0].optString("name")); assertEquals("accounts.google.com", list[0].optString("site"))
        assertTrue(list[0].optString("password") == "TEST-CANARY-PW-3c9e71")
        assertTrue(SealedText(box(ks, StoreKeys.EMAIL)).open(emailPass) == appPassword)
        // Android's Base64.DEFAULT wraps lines; a value with line breaks opens too
        assertTrue(SealedText(box(ks, StoreKeys.EMAIL)).open(emailPass.chunked(20).joinToString("\n")) == appPassword)
    }

    @Test fun whileTheOldKeyIsThereWritesKeepTheOldKeyAndFormatSoAnEarlierAtlasStillOpensThem() {
        val ks = Keystore2(); val disk = MemDisk()
        val keys = StoreKeys.ALL.associateWith { ks.earlier(it.legacy) }
        disk.files["vault.enc"] = oldSeal(keys.getValue(StoreKeys.VAULT), oldVault)
        disk.files["connections.enc"] = oldSeal(keys.getValue(StoreKeys.CONNECTIONS), oldTokens)
        disk.files["trading-keys.enc"] = oldSeal(keys.getValue(StoreKeys.TRADING), oldTradingKeys)
        vault(disk, box(ks, StoreKeys.VAULT)).save(entry("v3", "bank", "TEST-CANARY-PW-bank-0c55aa"))
        named(disk, "connections.enc", box(ks, StoreKeys.CONNECTIONS)).put("linear", JSONObject().put("Authorization", "Bearer TEST-CANARY-TOKEN-linear"))
        named(disk, "trading-keys.enc", box(ks, StoreKeys.TRADING)).remove("acct-px00001")
        val pw = SealedText(box(ks, StoreKeys.EMAIL)).seal(appPassword)
        assertEquals("no new key was needed", 4, ks.store.size)
        assertTrue(disk.parked().isEmpty())
        // the pre-0.12.2 code opens every file with its one key
        assertEquals(setOf("v1", "v2", "v3"), JSONArray(oldOpen(keys.getValue(StoreKeys.VAULT), disk.files["vault.enc"]!!)).let { a -> (0 until a.length()).map { a.getJSONObject(it).getString("id") }.toSet() })
        assertEquals(setOf("github", "notion", "linear"), JSONObject(oldOpen(keys.getValue(StoreKeys.CONNECTIONS), disk.files["connections.enc"]!!)).keys().asSequence().toSet())
        assertEquals(setOf("acct-bybit01"), JSONObject(oldOpen(keys.getValue(StoreKeys.TRADING), disk.files["trading-keys.enc"]!!)).keys().asSequence().toSet())
        assertTrue(oldOpen(keys.getValue(StoreKeys.EMAIL), Base64.getDecoder().decode(pw)) == appPassword)
    }

    // ------------------------------------------------------------------ what can't be opened is never written over

    @Test fun aVaultThatWontOpenIsKeptAsideByteForByteNotWrittenOver() {
        val ks = Keystore2(); val disk = MemDisk()
        val before = oldSeal(ks.earlier(StoreKeys.VAULT.legacy), oldVault)
        // a file that won't open this run (stood in for by one flipped bit), while the key works for new writes
        val wontOpen = before.copyOf().also { it[20] = (it[20].toInt() xor 1).toByte() }
        disk.files["vault.enc"] = wontOpen
        val v = vault(disk, box(ks, StoreKeys.VAULT))
        assertTrue("nothing to show while it won't open", v.all().isEmpty())
        assertNotNull("Me → Vault says so", v.problem)
        assertTrue("a read changes nothing", disk.files["vault.enc"]!!.contentEquals(wontOpen) && disk.parked().isEmpty())
        // saving still works, and the file that won't open is kept aside first
        v.save(entry("v3", "bank", "TEST-CANARY-PW-bank-0c55aa"))
        assertEquals(1, disk.parked().size)
        assertTrue("kept byte for byte", disk.files[disk.parked().single()]!!.contentEquals(wontOpen))
        assertEquals(setOf("v3"), ids(v.all()))
        assertNotNull("Me → Vault still says some couldn't be unlocked", v.problem)
    }

    @Test fun aWriteWhoseCheckFailsChangesNothing() {
        val ks = Keystore2(); val disk = MemDisk()
        val before = oldSeal(ks.earlier(StoreKeys.VAULT.legacy), oldVault); disk.files["vault.enc"] = before
        val flaky = Flaky(box(ks, StoreKeys.VAULT))
        val v = vault(disk, flaky)
        flaky.openFails = true   // it seals, but what it sealed doesn't open: never let that replace a file
        try { v.save(entry("v3", "bank", "TEST-CANARY-PW-bank-0c55aa")); fail("saved without the check") } catch (_: SealedFile.Refused) {}
        assertTrue(disk.files["vault.enc"]!!.contentEquals(before))
        flaky.openFails = false
        assertEquals(setOf("v1", "v2"), ids(vault(disk, box(ks, StoreKeys.VAULT)).all()))
    }

    @Test fun aParkedCopyThatOpensComesBackThenGoesOnlyAfterItsMergeIsOnDisk() {
        val ks = Keystore2(); val disk = MemDisk()
        val old = ks.earlier(StoreKeys.VAULT.legacy)
        disk.files["vault.enc"] = oldSeal(old, oldVault)
        // a run during a lying error: a new key is made (under a new alias), the old file is kept aside
        ks.lying = true
        vault(disk, box(ks, StoreKeys.VAULT)).save(entry("v3", "bank", "TEST-CANARY-PW-bank-0c55aa"))
        assertEquals(1, disk.parked().size)
        assertEquals(2, ks.store.size)
        // the next run: both keys answer; the parked copy opens and shows
        ks.lying = false
        val v = vault(disk, box(ks, StoreKeys.VAULT))
        assertEquals(setOf("v1", "v2", "v3"), ids(v.all()))
        assertNull(v.problem)
        assertEquals("a read doesn't delete it", 1, disk.parked().size)
        // the next write folds it in and only then deletes it
        v.delete("v2")
        assertTrue(disk.parked().isEmpty())
        assertEquals(setOf("v1", "v3"), ids(vault(disk, box(ks, StoreKeys.VAULT)).all()))
    }

    @Test fun aCrashAtAnyStepOfAWriteLosesNothingAndNeverBringsBackWhatWasDeleted() {
        // the state: v1, v2 in a parked copy that opens again; v3 in vault.enc (sealed with a newer key). The write deletes v2.
        var point = 0
        while (true) {
            val ks = Keystore2(); val disk = MemDisk()
            disk.files["vault.enc"] = oldSeal(ks.earlier(StoreKeys.VAULT.legacy), oldVault)
            ks.lying = true
            vault(disk, box(ks, StoreKeys.VAULT)).save(entry("v3", "bank", "TEST-CANARY-PW-bank-0c55aa"))
            ks.lying = false
            var n = 0; var crashed = false
            disk.hook = { if (it.startsWith("before write") || it.startsWith("after write") || it.startsWith("before delete") || it.startsWith("after delete")) { if (n++ == point) { crashed = true; throw Crash() } } }
            try { vault(disk, box(ks, StoreKeys.VAULT)).delete("v2") } catch (_: Crash) {}
            disk.hook = {}
            val after = ids(vault(disk, box(ks, StoreKeys.VAULT)).all())
            assertTrue("crash point $point: nothing that wasn't deleted is lost", after.containsAll(setOf("v1", "v3")))
            // once the write that removes v2 is on disk, v2 is gone: no parked copy may bring it back
            val onDisk = JSONArray(String(box(ks, StoreKeys.VAULT).open(disk.files["vault.enc"]!!))).let { a -> (0 until a.length()).map { a.getJSONObject(it).getString("id") }.toSet() }
            if ("v1" in onDisk && "v2" !in onDisk) assertFalse("crash point $point: a deleted sign-in came back", "v2" in after)
            // the delete, done again after the restart, sticks
            vault(disk, box(ks, StoreKeys.VAULT)).delete("v2")
            assertEquals("crash point $point", setOf("v1", "v3"), ids(vault(disk, box(ks, StoreKeys.VAULT)).all()))
            if (!crashed) break
            point++
        }
        assertTrue("the sweep covered every step (merging write, parked delete, the change's write)", point >= 6)
    }

    @Test fun aFileThatCantBeReadAtAllIsNeverReplaced() {
        val ks = Keystore2(); val disk = MemDisk()
        val before = oldSeal(ks.earlier(StoreKeys.TRADING.legacy), oldTradingKeys); disk.files["trading-keys.enc"] = before
        disk.readFails = true
        val t = named(disk, "trading-keys.enc", box(ks, StoreKeys.TRADING))
        assertTrue(t.all().isEmpty()); assertNotNull(t.problem)
        try { t.put("acct-new0001", bybitKeys); fail("written over a file that couldn't be read") } catch (_: SealedFile.Refused) {}
        assertTrue(disk.files["trading-keys.enc"]!!.contentEquals(before)); assertTrue(disk.parked().isEmpty())
        disk.readFails = false
        assertEquals("the same run tries again", setOf("acct-bybit01", "acct-px00001"), t.all().keys)
    }

    @Test fun aSealTheKeystoreRefusesChangesNothing() {
        val ks = Keystore2(); val disk = MemDisk()
        val before = oldSeal(ks.earlier(StoreKeys.CONNECTIONS.legacy), oldTokens); disk.files["connections.enc"] = before
        val flaky = Flaky(box(ks, StoreKeys.CONNECTIONS)); flaky.sealFails = true
        val c = named(disk, "connections.enc", flaky)
        try { c.remove("github"); fail("removed without a seal") } catch (_: SealedFile.Refused) {}
        try { c.put("linear", ghHeaders); fail("saved without a seal") } catch (_: SealedFile.Refused) {}
        assertTrue(disk.files["connections.enc"]!!.contentEquals(before))
        flaky.sealFails = false
        assertEquals(setOf("github", "notion"), named(disk, "connections.enc", flaky).all().keys)
    }

    @Test fun aRemovedConnectionOrAccountStaysRemovedWhenItsParkedCopyComesBackAndTheNewerTokenWins() {
        val ks = Keystore2(); val disk = MemDisk()
        disk.files["connections.enc"] = oldSeal(ks.earlier(StoreKeys.CONNECTIONS.legacy), oldTokens)
        val configured = mutableSetOf("github", "notion")
        // during an error: the user removes notion and enters github's token again
        ks.lying = true
        val during = named(disk, "connections.enc", box(ks, StoreKeys.CONNECTIONS)) { it in configured }
        val newGh = JSONObject().put("Authorization", "Bearer TEST-CANARY-TOKEN-gh-NEW")
        during.remove("notion"); configured.remove("notion")
        during.put("github", newGh)
        ks.lying = false
        val after = named(disk, "connections.enc", box(ks, StoreKeys.CONNECTIONS)) { it in configured }
        assertEquals("notion stays removed", setOf("github"), after.all().keys)
        assertTrue("the token entered after the error wins", after.get("github").toString() == newGh.toString())
        after.put("linear", notionHeaders)   // the next write folds the parked copy in and deletes it
        assertTrue(disk.parked().isEmpty())
        configured.add("notion")             // even if a connection called notion is added again later, the old token is gone
        assertNull(named(disk, "connections.enc", box(ks, StoreKeys.CONNECTIONS)) { it in configured }.get("notion"))
    }

    @Test fun anUnreadableCopyIsKeptOnlyOnceHoweverManyWritesFail() {
        val ks = Keystore2(); val disk = MemDisk()
        disk.files["vault.enc"] = oldSeal(ks.earlier(StoreKeys.VAULT.legacy), oldVault)
        val flaky = Flaky(box(ks, StoreKeys.VAULT))
        val v = vault(disk, flaky)
        flaky.openFails = true
        repeat(3) { try { v.save(gmail) } catch (_: SealedFile.Refused) {} }   // each parks, then the check fails
        assertEquals(1, disk.parked().size)
    }

    @Test fun anEmptyOrMissingFileIsNothingSavedYet() {
        val ks = Keystore2(); val disk = MemDisk()
        assertTrue(vault(disk, box(ks, StoreKeys.VAULT)).all().isEmpty())
        disk.files["vault.enc"] = ByteArray(0)
        val v = vault(disk, box(ks, StoreKeys.VAULT))
        assertTrue(v.all().isEmpty()); assertNull(v.problem)
        assertEquals("nothing was read from the Keystore for that", 0, ks.store.size)
    }

    @Test fun afterACleanReadTheTokensComeFromMemory() {
        val ks = Keystore2(); val disk = MemDisk()
        disk.files["connections.enc"] = oldSeal(ks.earlier(StoreKeys.CONNECTIONS.legacy), oldTokens)
        val flaky = Flaky(box(ks, StoreKeys.CONNECTIONS))
        val c = named(disk, "connections.enc", flaky)
        c.all(); val calls = flaky.calls
        repeat(1000) { c.get("github") }
        assertEquals(calls, flaky.calls)
    }

    @Test fun aReadThatOverlapsAWriteIsNeverKeptSoANewTokenIsUsedAtOnce() {
        val ks = Keystore2(); val disk = MemDisk()
        disk.files["connections.enc"] = oldSeal(ks.earlier(StoreKeys.CONNECTIONS.legacy), oldTokens)
        val c = named(disk, "connections.enc", box(ks, StoreKeys.CONNECTIONS))
        val newGh = JSONObject().put("Authorization", "Bearer TEST-CANARY-TOKEN-gh-NEW")
        // one thread reads the file's old bytes; before it finishes, another saves a new token
        var once = true
        disk.hook = { if (it == "after read connections.enc" && once) { once = false; c.put("github", newGh) } }
        c.all()
        disk.hook = {}
        assertTrue("the token saved meanwhile is the one used", c.get("github").toString() == newGh.toString())
    }

    // ------------------------------------------------------------------ never a secret in a log line or an error

    @Test fun noSecretInAnyLogLineOrError() {
        val ks = Keystore2(); val disk = MemDisk()
        val old = ks.earlier(StoreKeys.VAULT.legacy)
        disk.files["vault.enc"] = oldSeal(old, oldVault)
        disk.files["trading-keys.enc"] = oldSeal(ks.earlier(StoreKeys.TRADING.legacy), oldTradingKeys)
        val errors = mutableListOf<String?>()
        fun attempt(f: () -> Unit) = try { f() } catch (e: Exception) { errors.add(e.message); errors.add(e.toString()) }
        val vf = Flaky(box(ks, StoreKeys.VAULT)).apply { leaky = true }
        val tf = Flaky(box(ks, StoreKeys.TRADING)).apply { leaky = true }
        val v = vault(disk, vf); val t = named(disk, "trading-keys.enc", tf)
        vf.openFails = true; tf.openFails = true
        v.all(); t.all(); errors.add(v.problem); errors.add(t.problem)
        attempt { v.save(entry("v3", "bank", "TEST-CANARY-PW-bank-0c55aa")) }
        attempt { t.put("acct-new0001", bybitKeys) }
        vf.openFails = false; vf.sealFails = true; tf.openFails = false; tf.sealFails = true
        attempt { v.delete("v1") }; attempt { t.remove("acct-bybit01") }
        vf.sealFails = false; tf.sealFails = false
        v.all(); t.all(); attempt { v.delete("v1") }; attempt { t.remove("acct-bybit01") }
        val et = Flaky(box(ks, StoreKeys.EMAIL)).apply { leaky = true; sealFails = true; openFails = true }
        attempt { SealedText(et).seal(appPassword) }
        attempt { SealedText(et).open(oldEmailSeal(ks.earlier(StoreKeys.EMAIL.legacy), appPassword)) }
        // a saved file whose text isn't the shape expected: the parse error (which quotes the text) is reduced to a class name
        disk.files["vault.enc"] = box(ks, StoreKeys.VAULT).seal("{TEST-CANARY-not-a-list".toByteArray())
        val odd = vault(disk, box(ks, StoreKeys.VAULT)); odd.all(); errors.add(odd.problem)
        attempt { odd.save(gmail) }
        // Android's JSONException quotes the text it was reading ("… at character 9 of <the text>"); the JVM's org.json
        // doesn't, so the same kind of failure is made here by hand: only its class name may come out
        attempt { SealedFile(disk, "vault.enc", box(ks, StoreKeys.VAULT), StoreMerge::byId, { logs.add(it) }).update { throw IllegalStateException("Unterminated string at character 9 of [TEST-CANARY-quoted") } }
        assertTrue("the paths above produced errors to check", errors.filterNotNull().size >= 8)
        for (e in errors) assertNoSecretIn("an error", e)
        for (l in logs) assertNoSecretIn("a log line", l)
    }

    private fun hex(s: String) = ByteArray(s.length / 2) { s.substring(2 * it, 2 * it + 2).toInt(16).toByte() }
}
