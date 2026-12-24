package com.anjy.atlas

import java.io.File

/**
 * English written → the sounds a voice on the phone is told to make ("Good morning." → "ɡˈʊd mˈɔːnɪŋ."). The voice makers' own tool
 * for this (misaki, Apache-2.0) is Python; this follows its rules with its dictionaries. For a word it doesn't know, misaki asks
 * espeak-ng, whose licence (GPL-3) Atlas can't take on, or a small model ([VoiceGuess], Apache-2.0): this asks the model, after [NAMES].
 * No Android in here, so it's tested on the computer. Capital letters in the sounds are the makers' shorthand: A as in day, I as in eye,
 * Q (British) and O (American) as in go, W as in how, Y as in boy.
 */
class VoicePhonemes(private val gold: Dict, private val silver: Dict, private val british: Boolean = true, private val guess: (String) -> String? = { null }) {
    private val known = if (british) NAMES else NAMES.mapValues { american(it.value) }
    /** The names for this sentence: Atlas's own, and over them the user's. */
    private var names = known

    /**
     * One of misaki's dictionaries, read where it lies: a JSON object of "word": "sounds", or "word": {"NOUN": "…", "DEFAULT": "…"}.
     * Building 90,000 strings took a phone most of a second and 30 MB; this keeps the file's bytes and a table of where each word starts.
     */
    class Dict(private val b: ByteArray) {
        private var table = IntArray(1 shl 18) { -1 }
        var size = 0; private set
        private fun hash(from: Int, to: Int): Int { var h = 7; for (i in from until to) h = h * 31 + b[i]; return (h xor (h ushr 15)) and (table.size - 1) }
        private fun quote(from: Int): Int { var i = from; while (i < b.size && b[i] != '"'.code.toByte()) i++; return i }
        init {
            var i = quote(0); var deep = 0
            // (the dictionaries have no backslashes; a file that isn't one is refused by its checksum long before this)
            while (i < b.size) {
                val end = quote(i + 1); if (end >= b.size) break
                put(i + 1, end)
                var j = end + 1; while (j < b.size && b[j] != '"'.code.toByte() && b[j] != '{'.code.toByte()) j++
                if (j < b.size && b[j] == '{'.code.toByte()) { deep++; while (j < b.size && b[j] != '}'.code.toByte()) j++ } else j = quote(j + 1)
                i = quote(j + 1)
            }
            if (size == 0) throw IllegalArgumentException("not a dictionary")
        }
        private fun put(from: Int, to: Int) {
            if (++size > table.size * 2 / 3) throw IllegalArgumentException("a dictionary bigger than expected")
            var h = hash(from, to); while (table[h] >= 0) h = (h + 1) and (table.size - 1); table[h] = from
        }
        private fun at(word: String): Int {
            val w = word.toByteArray(); var h = 7; for (c in w) h = h * 31 + c; h = (h xor (h ushr 15)) and (table.size - 1)
            while (table[h] >= 0) {
                val s = table[h]; var k = 0; while (k < w.size && s + k < b.size && b[s + k] == w[k]) k++
                if (k == w.size && b.getOrNull(s + k) == '"'.code.toByte()) return s + k + 1
                h = (h + 1) and (table.size - 1)
            }
            return -1
        }
        operator fun contains(word: String) = at(word) >= 0
        /** Kind of word → sounds ("" when it says there is none); a plain entry has only DEFAULT. Null: not in it. */
        operator fun get(word: String): Map<String, String>? {
            var i = at(word); if (i < 0) return null
            while (b[i] != '"'.code.toByte() && b[i] != '{'.code.toByte()) i++
            if (b[i] == '"'.code.toByte()) return mapOf("DEFAULT" to String(b, i + 1, quote(i + 1) - i - 1))
            var end = i; while (b[end] != '}'.code.toByte()) end++
            return PAIR.findAll(String(b, i, end - i)).associate { it.groupValues[1] to it.groupValues[2] }
        }
        companion object {
            private val PAIR = Regex("\"([^\"]+)\"\\s*:\\s*(?:\"([^\"]*)\"|null)")
            fun of(f: File) = Dict(f.readBytes())
        }
    }

    /** What comes after a word: whether it starts with a vowel sound (null: nothing, or a pause), and whether it's "to". */
    private class After(val vowel: Boolean?, val to: Boolean)

    /** [text], one clause or a few sentences, as sounds with its punctuation. [own]: the user's list of names, "Anjy" → "AN-jee" ([respelt]). */
    @Synchronized fun say(text: String, own: Map<String, String> = emptyMap()): String {
        names = known
        if (own.isNotEmpty()) names = known + own.mapNotNull { (n, how) -> saidAs(how)?.let { n.trim().lowercase() to it } }
        val toks = TOKEN.findAll(VoiceNumbers.words(text)).map { it.value }.toMutableList()
        val out = arrayOfNulls<String>(toks.size)
        var after = After(null, false)
        for (i in toks.indices.reversed()) {
            val t = toks[i]
            if (t.isBlank()) { out[i] = " "; continue }
            if (!t.any { it.isLetter() }) { out[i] = t.filter { it in PUNCT }.also { p -> if (p.any { it in ";:,.!?—…" }) after = After(null, false) }; continue }
            fun near(step: Int): String? { var k = i + step; while (k in toks.indices) { if (!toks[k].isBlank()) return toks[k].lowercase(); k += step }; return null }
            val ps = word(t, near(-1), near(1), after)
            out[i] = ps
            after = After(ps.firstOrNull { it in VOWELS || it in CONSONANTS }?.let { it in VOWELS } ?: after.vowel, t.lowercase() == "to")
        }
        return out.joinToString("").replace('ɾ', 'T').replace('ʔ', 't').replace(Regex("\\s+"), " ").replace(Regex(" ([,.;:!?…])"), "$1").trim()
    }

    /** One written word, which may be several run together ("ProjectX", "well-known", "PDFs"). */
    private fun word(raw: String, before: String?, next: String?, after: After): String {
        val w = raw.trim('\'', '-').ifEmpty { return "" }
        whole(w, kind(w, before, next), after)?.let { return it }
        if (Regex("\\p{Lu}{2,}s").matches(w)) letters(w.dropLast(1))?.let { return s(it) }   // "PDFs"
        val parts = SPLIT.findAll(w).map { it.value }.filter { p -> p.any { it.isLetter() } }.toList()
        if (parts.size > 1) {
            val said = parts.mapIndexed { i, p -> whole(p, "", if (i == parts.lastIndex) after else After(false, false)) ?: unknown(p) }
            return said.joinToString(if ('-' in w) " " else "") { it }
        }
        return unknown(w)
    }

    /** How the user says a name is said: in syllables, the loud one in capitals (AN-jee), or as another word (Angie). */
    private fun saidAs(how: String): String? {
        val h = how.trim(); if (h.isEmpty()) return null
        if ('-' in h || Regex("\\p{Lu}{2}").containsMatchIn(h)) return respelt(h, british).ifEmpty { null }
        return h.split(Regex("\\s+")).joinToString(" ") { word(it, null, null, After(null, false)) }.ifBlank { null }
    }

    private fun unknown(raw: String): String {
        val w = java.text.Normalizer.normalize(raw, java.text.Normalizer.Form.NFD).filter { it.code < 128 }.ifEmpty { return "" }   // café, Ọlá
        if (w != raw) whole(w, "", After(false, false))?.let { return it }
        val l = w.lowercase()
        // PDF, GPU: letter by letter; so is a word with nothing to sing in it
        if (w.length > 1 && w == w.uppercase() && w.length <= 4 || l.none { it in "aeiouy" }) letters(w)?.let { return it }
        return guess(w)?.takeIf { it.isNotEmpty() }?.let { if ('ˈ' in it) it else stressed(it, 2.0) } ?: letters(w) ?: ""
    }

    /** Roughly which kind of word this is, from its neighbours: enough to tell "I read it" and "a record" from "to record". */
    private fun kind(w: String, before: String?, next: String?): String {
        val forms = gold[w] ?: gold[w.lowercase()] ?: return ""
        if (forms.size == 1) return ""
        val plainNext = next != null && next[0].isLetter() && next !in SMALL
        return when {
            before == null || !before[0].isLetter() -> if (next in STARTS) "VERB" else ""
            before in VERB_BEFORE -> "VERB"
            before in HAVE || before.endsWith("'ve") -> if ("VBN" in forms) "VBN" else ""
            before in BE || before.endsWith("'re") || before.endsWith("'s") -> if ("VBN" in forms) "VBN" else "ADJ"
            before in NOUN_BEFORE -> if (plainNext) "ADJ" else "NOUN"
            else -> ""
        }
    }

    private fun listed(w: String) = w in gold || w in silver || w.lowercase() in gold || w.lowercase() in silver

    private fun whole(w: String, kind: String, after: After): String? {
        val l = w.lowercase()
        names[l]?.let { return it }
        if (l.endsWith("'s") || l.endsWith("s'")) names[l.dropLast(2)]?.let { return s(it) }
        if (Regex("(\\p{L}\\.)+\\p{L}?\\.?").matches(w)) return letters(w)
        when (l) {
            "a" -> if (w == "a" || after.vowel != null) return "ɐ"
            "an" -> if (w != "AN") return "ɐn"
            "am" -> if (w == "am" && after.vowel != null) return "ɐm"
            "i" -> return "ˌI"
            "to" -> return when (after.vowel) { null -> "tuː"; true -> "tʊ"; else -> "tə" }
            "in" -> return if (after.vowel == null) "ˈɪn" else "ɪn"
            "the" -> return if (after.vowel == true) "ði" else "ðə"
            "used" -> return if (after.to) "jˈuːst" else "jˈuːzd"
        }
        // SHOUTED and Capitalised words carry a little more stress, as in misaki
        val stress = if (w == l) null else if (w == w.uppercase() && w.length > 1) 2.0 else 0.5
        look(w, l, kind, stress, after)?.let { return it }
        if (w.length > 1 && w == w.uppercase() && w.length <= 5 && !listed(l)) return null
        stem(l, kind, stress, after)?.let { return it }
        return null
    }

    private fun look(w: String, l: String, kind: String, stress: Double?, after: After?): String? {
        val cap = l.replaceFirstChar { it.uppercase() }
        val forms = gold[w] ?: gold[l] ?: (if (w != l || l.length > 1) gold[cap] else null) ?: silver[w] ?: silver[l] ?: silver[cap] ?: return null
        val ps = (if (after != null && after.vowel == null) forms["None"] else null) ?: forms[kind] ?: (if (kind == "VBN") forms["VERB"] else null) ?: forms["DEFAULT"]
        if (ps.isNullOrEmpty()) return letters(w)
        return stressed(ps, stress)
    }

    private fun stem(l: String, kind: String, stress: Double?, after: After): String? {
        fun base(x: String) = if (listed(x)) look(x, x, kind, stress, After(false, false)) else null
        if (l.endsWith("'")) base(l.dropLast(1))?.let { return it }
        if (l.length > 2 && l.endsWith("s") && !l.endsWith("ss")) {
            (base(l.dropLast(1)) ?: (if (l.endsWith("'s") || l.length > 4 && l.endsWith("es") && !l.endsWith("ies")) base(l.dropLast(2)) else null) ?: (if (l.length > 4 && l.endsWith("ies")) base(l.dropLast(3) + "y") else null))?.let { return s(it) }
        }
        if (l.length > 3 && l.endsWith("d")) ((if (!l.endsWith("dd")) base(l.dropLast(1)) else null) ?: (if (l.length > 4 && l.endsWith("ed") && !l.endsWith("eed")) base(l.dropLast(2)) else null) ?: (if (l.length > 5 && DOUBLED_ED.containsMatchIn(l)) base(l.dropLast(3)) else null))?.let { return ed(it) }
        if (l.length > 4 && l.endsWith("ing")) ((if (l.length > 5) base(l.dropLast(3)) else null) ?: base(l.dropLast(3) + "e") ?: (if (l.length > 5 && DOUBLED.containsMatchIn(l)) base(l.dropLast(4)) else null))?.let { p ->
            return (if (british && p.last() in "əɔː" && !p.endsWith("iː") && !p.endsWith("uː")) p + "ɹ" else soft(p)) + "ɪŋ" }
        return null
    }
    private fun s(p: String) = p + when (p.last()) { in "ptkfθ" -> "s"; in "szʃʒʧʤ" -> if (british) "ɪz" else "ᵻz"; else -> "z" }
    /** In American, a t between vowels turns soft: "waited", "writing". */
    private fun soft(p: String) = if (!british && p.length > 1 && p.last() == 't' && p[p.length - 2] in "AIOWYiuæɑəɛɪɹʊʌ") p.dropLast(1) + 'ɾ' else p
    private fun ed(p: String) = when (p.last()) { in "pkfθʃsʧ" -> p + "t"; in "td" -> soft(p) + if (british) "ɪd" else "ᵻd"; else -> p + "d" }

    /** Letter by letter, the stress on the last ("PDF"). */
    private fun letters(w: String): String? {
        val ps = w.filter { it.isLetter() }.map { gold[it.uppercase()]?.get("DEFAULT") ?: LETTERS[it.uppercaseChar()] ?: return null }
        if (ps.isEmpty()) return null
        val all = ps.joinToString("") { it.replace('ˈ', 'ˌ') }; val i = all.lastIndexOf('ˌ')
        return if (i < 0) all else all.substring(0, i) + 'ˈ' + all.substring(i + 1)
    }

    companion object {
        private const val PUNCT = ";:,.!?—…\"“”()"
        private const val VOWELS = "AIOQWYaiuæɑɒɔəɛɜɪʊʌɐᵻ"
        private const val CONSONANTS = "bdfhjklmnpstvwzðŋɡɹɾʃʒʤʧθ"
        private val TOKEN = Regex("""(?:\p{L}\.){2,}|[\p{L}\p{M}]+(?:['-][\p{L}\p{M}]+)*'?|\s+|[^\p{L}\s]""")
        private val SPLIT = Regex("""\p{Lu}+(?=\p{Lu}\p{Ll})|\p{Lu}?\p{Ll}+(?:'\p{L}+)?|\p{Lu}+(?:'\p{L}+)?|\p{L}+""")
        private val DOUBLED = Regex("([bcdgklmnprstvxz])\\1ing$|cking$")
        private val DOUBLED_ED = Regex("([bdgklmnprt])\\1ed$")
        private val HAVE = "have has had having already just never".split(' ').toSet()
        private val BE = "is are was were be been being am get got it's that's very so too quite".split(' ').toSet()
        private val VERB_BEFORE = "to will would can could should must may might shall let's don't doesn't didn't won't can't cannot couldn't wouldn't shouldn't i you we they please i'll you'll we'll they'll he'll she'll it'll".split(' ').toSet()
        private val NOUN_BEFORE = "the a an my your his her its our their this that these those no some any each every another of in on for with from by one first last next new".split(' ').toSet()
        private val SMALL = "of in on at to for with from by and or but is are was were be been has have had will would can could should that which who when if as than then so".split(' ').toSet()
        private val STARTS = "the a an my your his her its our their this that these those it them me us him all every some with up down".split(' ').toSet()

        /**
         * Names and words the dictionaries don't have, or say wrongly for Atlas's owner. The key is lower-case. ("anjy" is how the name
         * reads; if he says it differently, this is the line to change.)
         */
        val NAMES = mapOf(
            "anjy" to "ˈanʤi", "atlas" to "ˈatləs", "chidinma" to "ʧɪdˈiːnmə", "wifi" to "wˈIfI", "wi-fi" to "wˈIfI", "bybit" to "bˈIbɪt", "topstep" to "tˈɒpstɛp",
            "supabase" to "sˈuːpəbAs", "gemini" to "ʤˈɛmɪnI", "openai" to "ˌQpənˌAˈI", "elevenlabs" to "ɪlˈɛvᵊnlˌabz", "github" to "ɡˈɪthʌb", "whatsapp" to "wˈɒtsap", "youtube" to "jˈuːʧuːb",
            "kokoro" to "kˈQkəɹQ", "groq" to "ɡɹˈɒk", "ios" to "ˌIˌQˈɛs", "naira" to "nˈIɹə", "bitcoin" to "bˈɪtkYn", "crypto" to "kɹˈɪptQ", "todo" to "tədˈuː",
        )
        private val LETTERS = mapOf('A' to "ˈA", 'B' to "bˈiː", 'C' to "sˈiː", 'D' to "dˈiː", 'E' to "ˈiː", 'F' to "ˈɛf", 'G' to "ʤˈiː", 'H' to "ˈAʧ", 'I' to "ˈI", 'J' to "ʤˈA", 'K' to "kˈA", 'L' to "ˈɛl", 'M' to "ˈɛm", 'N' to "ˈɛn",
            'O' to "ˈQ", 'P' to "pˈiː", 'Q' to "kjˈuː", 'R' to "ˈɑː", 'S' to "ˈɛs", 'T' to "tˈiː", 'U' to "jˈuː", 'V' to "vˈiː", 'W' to "dˈʌbᵊljuː", 'X' to "ˈɛks", 'Y' to "wˈI", 'Z' to "zˈɛd")

        /** misaki's apply_stress: null leaves the sounds alone, 0.5 gives a word that has no stress a light one, 2 makes it strong. */
        internal fun stressed(ps: String, stress: Double?): String {
            if (stress == null) return ps
            val has = 'ˈ' in ps || 'ˌ' in ps
            if (!has) { val v = ps.indexOfFirst { it in VOWELS }; return if (v < 0) ps else ps.substring(0, v) + (if (stress > 1) 'ˈ' else 'ˌ') + ps.substring(v) }
            return if (stress >= 1 && 'ˈ' !in ps) ps.replace('ˌ', 'ˈ') else ps
        }

        /** "AN-jee" → "ˈanʤi": syllables as an English reader would say them, the one in capitals (or the first) stressed. The PC reads them the same way. */
        internal fun respelt(how: String, british: Boolean): String {
            val parts = how.trim().split(Regex("[-\\s]+")).filter { it.isNotEmpty() }
            val loud = parts.indexOfFirst { it.length > 1 && it == it.uppercase() }.coerceAtLeast(0)
            return parts.mapIndexed { k, p ->
                var s = p.lowercase(); val o = StringBuilder()
                while (s.isNotEmpty()) { val hit = SAID.firstOrNull { s.startsWith(it[0]) }; if (hit != null) { o.append(hit[if (british) 1 else 2]); s = s.drop(hit[0].length) } else { if (s[0] in 'a'..'z') o.append(s[0]); s = s.drop(1) } }
                val t = o.replace(Regex("([bdfklmnpstvz])\\1"), "$1").let { if (british && k != loud && it.endsWith("iː")) it.dropLast(1) else it }
                val at = if (k == loud) t.indexOfFirst { it in VOWELS } else -1
                if (at < 0) t else t.substring(0, at) + 'ˈ' + t.substring(at)
            }.joinToString("")
        }
        /** Letters, how the British say them, how Americans do. The first that fits counts. */
        private val SAID = listOf(
            "tch ʧ ʧ", "igh I I", "eye I I", "eer ɪə ɪɹ", "air ɛː ɛɹ", "ear ɪə ɪɹ", "ee iː i", "ea iː i", "oo uː u", "ay A A", "ai A A", "ei A A", "oh Q O", 
            "oa Q O", "ow W W", "ou W W", "oy Y Y", "oi Y Y", "aw ɔː ɔ", "ah ɑː ɑ", "uh ʌ ʌ", "eh ɛ ɛ", "ih ɪ ɪ", "ar ɑː ɑɹ", "or ɔː ɔɹ", "er ɜː ɜɹ", "ur ɜː ɜɹ", 
            "ir ɜː ɜɹ", "sh ʃ ʃ", "ch ʧ ʧ", "th θ θ", "zh ʒ ʒ", "ph f f", "ng ŋ ŋ", "ck k k", "kh k k", "gh ɡ ɡ", "qu kw kw", "a a æ", "e ɛ ɛ", "i ɪ ɪ", "o ɒ ɑ", 
            "u ʊ ʊ", "y j j", "j ʤ ʤ", "g ɡ ɡ", "r ɹ ɹ", "c k k", "x ks ks", "q k k",
        ).map { it.split(' ') }

        /** A British name in [NAMES], said the American way. */
        internal fun american(p: String) = p.replace('Q', 'O').replace('ɒ', 'ɑ').replace('a', 'æ').replace("ː", "")

        // ---- the voice's own numbers for the sounds (Kokoro's config.json; its tokenizer.json on Hugging Face says the same)
        private val IDS: Map<Char, Int> = run {
            val m = HashMap<Char, Int>()
            fun row(from: Int, s: String) = s.forEachIndexed { i, c -> m[c] = from + i }
            row(1, ";:,.!?"); row(9, "—…\"()“” "); row(17, "\u0303ʣʥʦʨᵝ\uAB67"); m['A'] = 24; m['I'] = 25; m['O'] = 31; m['Q'] = 33; m['S'] = 35; m['T'] = 36; m['W'] = 39; m['Y'] = 41
            m['ᵊ'] = 42; row(43, "abcdef"); row(50, "hijklmnopqrstuvwxyz"); row(69, "ɑɐɒæ"); m['β'] = 75; m['ɔ'] = 76; m['ɕ'] = 77; m['ç'] = 78; m['ɖ'] = 80; m['ð'] = 81; m['ʤ'] = 82; m['ə'] = 83; m['ɚ'] = 85; m['ɛ'] = 86; m['ɜ'] = 87
            m['ɟ'] = 90; m['ɡ'] = 92; m['ɥ'] = 99; m['ɨ'] = 101; m['ɪ'] = 102; m['ʝ'] = 103; row(110, "ɯɰŋɳɲɴø"); m['ɸ'] = 118; m['θ'] = 119; m['œ'] = 120; m['ɹ'] = 123; m['ɾ'] = 125; m['ɻ'] = 126; m['ʁ'] = 128; row(129, "ɽʂʃʈʧ")
            m['ʊ'] = 135; m['ʋ'] = 136; m['ʌ'] = 138; m['ɣ'] = 139; m['ɤ'] = 140; m['χ'] = 142; m['ʎ'] = 143; m['ʒ'] = 147; m['ʔ'] = 148; m['ˈ'] = 156; m['ˌ'] = 157; m['ː'] = 158; m['ʰ'] = 162; m['ʲ'] = 164; m['↓'] = 169; m['→'] = 171; m['↗'] = 172; m['↘'] = 173; m['ᵻ'] = 177
            m
        }
        /** The same sounds as a Piper voice was taught them, which is espeak-ng's way of writing them down. */
        internal fun piper(sounds: String, british: Boolean): String {
            var t = sounds
            for ((from, to) in if (british) PIPER_GB else PIPER_US) t = t.replace(from, to)
            for ((from, to) in PIPER) t = t.replace(from, to)
            return t
        }
        private val PIPER_GB = listOf("ɛː" to "eə", "O" to "əʊ", "Q" to "əʊ", "T" to "t")
        private val PIPER_US = listOf("əɹ" to "ɚ", "ɜɹ" to "ɜː", "ɑ" to "ɑː", "ɔ" to "ɔː", "ˈi" to "ˈiː", "ˌi" to "ˌiː", "u" to "uː", "O" to "oʊ", "Q" to "oʊ", "T" to "ɾ")
        private val PIPER = listOf("a" to "æ", "A" to "eɪ", "I" to "aɪ", "W" to "aʊ", "Y" to "ɔɪ", "ʤ" to "dʒ", "ʧ" to "tʃ", "ᵊ" to "ə", "…" to ".", "—" to ",", "“" to "", "”" to "", "\"" to "")

        /** As numbers from the voice's own .json file, a sound of two signs first where it has one ("aɪ"). Piper wants a blank between any two, a start and an end. */
        fun piperIds(sounds: String, british: Boolean, ids: Map<String, Long>): LongArray {
            val t = piper(sounds, british); val out = mutableListOf(ids["^"] ?: 1L, 0L); var i = 0
            while (i < t.length) {
                val two = if (i + 1 < t.length) ids[t.substring(i, i + 2)] else null
                (two ?: ids[t.substring(i, i + 1)])?.let { out.add(it); out.add(0L) }
                i += if (two != null) 2 else 1
            }
            out.add(ids["$"] ?: 2L)
            return out.toLongArray()
        }

        /** The longest run of sounds the voice takes at once. */
        const val MAX = 510
        fun ids(sounds: String): LongArray = sounds.mapNotNull { IDS[it]?.toLong() }.toLongArray()
    }
}
