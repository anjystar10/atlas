package com.anjy.atlas

import java.text.Normalizer

/**
 * From written text to the words a person would say: "£3.50 at 7:05" becomes "three pounds and fifty pence at seven oh five". A voice on
 * the phone only knows words, so every number, time, date, sum of money and sign is spelled out here first. (Cloud voices do it
 * themselves.) The PC has the same rules, in the same order, in desktop/voices/say.js; both are held to tools/voice-say.json.
 */
object VoiceNumbers {
    private val ONES = "zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen".split(' ')
    private val TENS = listOf("", "", "twenty", "thirty", "forty", "fifty", "sixty", "seventy", "eighty", "ninety")
    private val BIG = listOf("", " thousand", " million", " billion", " trillion", " quadrillion")

    private fun below100(n: Int) = if (n < 20) ONES[n] else TENS[n / 10] + if (n % 10 > 0) "-" + ONES[n % 10] else ""
    private fun below1000(n: Int) = if (n < 100) below100(n) else ONES[n / 100] + " hundred" + if (n % 100 > 0) " and " + below100(n % 100) else ""
    fun digits(s: String) = s.filter { it in '0'..'9' }.map { ONES[it - '0'] }.joinToString(" ")

    /** "1204" → "one thousand two hundred and four". A string of digits; very long ones are read one by one. */
    fun cardinal(v: String): String {
        val s = v.trimStart('0').ifEmpty { "0" }
        if (s.length > 18) return digits(s)
        val groups = s.reversed().chunked(3).map { it.reversed().toInt() }
        if (groups.size == 1) return below1000(groups[0])
        val sb = StringBuilder()
        for (i in groups.indices.reversed()) if (groups[i] > 0) sb.append(if (sb.isEmpty()) "" else if (i == 0 && groups[i] < 100) " and " else " ").append(below1000(groups[i])).append(BIG[i])
        return sb.toString()
    }
    private val ORD = mapOf("one" to "first", "two" to "second", "three" to "third", "five" to "fifth", "eight" to "eighth", "nine" to "ninth", "twelve" to "twelfth")
    fun ordinal(v: String): String { val c = cardinal(v); val last = c.takeLastWhile { it in 'a'..'z' }
        return c.dropLast(last.length) + (ORD[last] ?: if (last.endsWith("y")) last.dropLast(1) + "ieth" else last + "th") }
    /** 1999 → "nineteen ninety-nine", 2005 → "two thousand and five", 2026 → "twenty twenty-six". */
    fun year(v: String): String {
        val n = v.toInt(); val hi = n / 100; val lo = n % 100
        if (n in 2000..2009) return cardinal(v)
        if (lo == 0) return if (hi % 10 == 0) cardinal(v) else below100(hi) + " hundred"
        return below100(hi) + " " + if (lo < 10) "oh " + ONES[lo] else below100(lo)
    }
    /** "1,204.50" → words; what's after the point is read digit by digit, as people do. */
    fun number(s: String): String { val t = s.replace(",", ""); val whole = t.substringBefore('.'); val part = t.substringAfter('.', "")
        return (if (whole.isEmpty()) "zero" else cardinal(whole)) + if (part.isEmpty()) "" else " point " + digits(part) }

    /** One, a small one, small ones, and the plural where it isn't just an s. */
    private class Coin(val one: String, val small: String = "", val smalls: String = small + "s", val many: String = one + "s")
    private val MONEY = Coin("naira", "kobo", "kobo", "naira").let { n -> val yen = Coin("yen", many = "yen"); val dollar = Coin("dollar", "cent"); val pound = Coin("pound", "penny", "pence"); val euro = Coin("euro", "cent"); val rupee = Coin("rupee", "paisa", "paise")
        mapOf("$" to dollar, "£" to pound, "€" to euro, "₦" to n, "¥" to yen, "₹" to rupee, "USD" to dollar, "GBP" to pound, "EUR" to euro, "NGN" to n, "JPY" to yen, "INR" to rupee,
            "USDT" to Coin("Tether", many = "Tether"), "CAD" to Coin("Canadian dollar", "cent"), "AUD" to Coin("Australian dollar", "cent")) }
    private val SCALE = mapOf("k" to "thousand", "m" to "million", "mn" to "million", "b" to "billion", "bn" to "billion", "t" to "trillion", "tn" to "trillion")
    private const val SIGNS = "$£€₦¥₹"
    private const val CODES = "USDT|USD|GBP|EUR|NGN|JPY|INR|CAD|AUD"
    /** An amount as written, with commas gone and a point for decimals: 1.234,56, 1.234.567 and 1 234,56 (Europe), 12,50, 1,234.56. "1.234" alone is a decimal. */
    private fun plain(raw: String): String {
        val a = raw.replace(" ", "")
        if (EURO.matches(a) || THOUSANDS.matches(a)) return a.replace(".", "").replace(',', '.')
        return if (DECIMAL_COMMA.matches(a)) a.replace(',', '.') else a.replace(",", "")
    }
    private val EURO = Regex("""\d{1,3}(\.\d{3})+,\d{1,2}"""); private val THOUSANDS = Regex("""[1-9]\d{0,2}(\.\d{3}){2,}"""); private val DECIMAL_COMMA = Regex("""\d+,\d{1,2}""")
    private fun amountWords(a: String) = if (a.count { it == '.' } > 1) a.split('.').joinToString(" point ") { cardinal(it) } else number(a)
    private fun scaled(s: String) = SCALE[s.lowercase()] ?: s.lowercase()

    /** One sum: its sign (- or +), amount ([plain]), size (k, bn, "") and currency. */
    private class Sum(val sign: String, val a: String, val size: String, val unit: String) {
        val worth get() = (a.toDoubleOrNull() ?: 0.0) * when (if (size.isEmpty()) "" else scaled(size)) { "thousand" -> 1e3; "million" -> 1e6; "billion" -> 1e9; "trillion" -> 1e12; else -> 1.0 }
        val signed get() = if (sign == "-") -worth else worth
    }
    private fun money(m: Sum): String {
        val u = MONEY.getValue(m.unit.uppercase()); val before = when (m.sign) { "-" -> "minus "; "+" -> "plus "; else -> "" }
        if (m.size.isNotEmpty()) return "$before${amountWords(m.a)} ${scaled(m.size)} ${u.many}"
        val whole = m.a.substringBefore('.').ifEmpty { "0" }; val part = m.a.substringAfter('.', "")
        if (part.length > 2 || part.isNotEmpty() && u.small.isEmpty()) return "$before${amountWords(m.a)} ${u.many}"   // a price like $0.00042
        val cents = if (part.isEmpty()) 0 else part.padEnd(2, '0').toInt()
        val major = cardinal(whole) + " " + if (whole.trimStart('0') == "1") u.one else u.many
        if (cents == 0) return before + major
        val minor = cardinal(cents.toString()) + " " + if (cents == 1) u.small else u.smalls
        return before + if (whole.all { it == '0' }) minor else "$major and $minor"
    }

    // ---- every sum of money in a text, said whole: single ones, ranges ("to") and subtractions ("minus")
    private const val AMT = """(\d{1,3}(?: \d{3})+(?:,\d{1,2})?(?=\s?[€₦£])|\d[\d.,]*\d|\d|\.\d+)"""
    private const val SIZE = """(?:\s?(thousand|million|billion|trillion|mn|bn|tn|[kmbt])(?![A-Za-z]))?"""
    private const val PRE = "([+-]?)(?:([$SIGNS])|\\b($CODES) ?)([+-]?)\\s?$AMT$SIZE"                // 6 groups
    private const val POST = "([+-]?)$AMT$SIZE\\s?(?:([$SIGNS])(?!\\s?\\d)|($CODES)\\b)"         // 5 groups
    private const val ONE = "(?:$PRE|$POST)"
    private const val NOT = """(?<![\w.,])"""
    private const val DASH = """(\s?[-–]\s?|—)"""
    /** A number with no money sign (3 groups), and what may not follow it in a pair. */
    private const val PLAIN = "([+-]?)$AMT$SIZE"
    private const val END = """(?![\d%:]|\s?percent|[-–]\d|[.,]\d)"""
    private fun loose(re: String) = Regex(re, RegexOption.IGNORE_CASE)
    private val SUM_FIRST = loose("$NOT$ONE$DASH(?:$ONE|$PLAIN$END)"); private val SUM_SECOND = loose("$NOT$PLAIN$DASH$ONE")
    private val BELONGS = Regex("(?<=[A-Za-z)])-(?=[$SIGNS])"); private val SUM_PRE = loose(PRE); private val SUM_POST = loose("$NOT$POST"); private val TWICE = loose("""\b(dollars?|pounds?|euros?|naira|yen|rupees?) (?:\1|USD|GBP|EUR|NGN)\b""")
    private val CODE_AFTER = loose("([$£€₦])\\s?(\\d[\\d.,]*\\d|\\d)((?:\\s?(?:thousand|million|billion|trillion|mn|bn|tn|[kmbt]))?)\\s?(USD|CAD|AUD|GBP|EUR|NGN)\\b")
    private val PERCENT_OF = loose("((?:[$SIGNS]\\s?\\d[\\d.,]*|\\d[\\d.,]*\\s?[$SIGNS])(?:\\s?(?:thousand|million|billion|[kmb]))?)(\\s?[-+]\\s?|–)(?=\\d[\\d.,]*\\s?(?:%|percent\\b))")
    /** The sum whose 11 groups of [ONE] begin at [k]. */
    private fun read(g: List<String>, k: Int) = if (g[k + 4].isNotEmpty()) pre(g, k) else post(g, k + 6)
    private fun pre(g: List<String>, k: Int) = Sum(g[k].ifEmpty { g[k + 3] }, plain(g[k + 4]), g[k + 5], g[k + 1].ifEmpty { g[k + 2] })
    private fun post(g: List<String>, k: Int) = Sum(g[k], plain(g[k + 1]), g[k + 2], g[k + 3].ifEmpty { g[k + 4] })
    /** The size of a range's first number, when the second doesn't say the same one. */
    private fun ownSize(s: String, next: String) = if (s.isNotEmpty() && (next.isEmpty() || scaled(s) != scaled(next))) " " + scaled(s) else ""
    private val MORE_AFTER = loose("""^\s(?:more|left|extra|up|down|off|short|each|to go|remaining)\b"""); private val EQUALS = Regex("""^\s?="""); private val CENTS = Regex("""\.\d\d$""")
    /**
     * Two amounts with a dash [d] between them, at least one of them money ([Sum.unit]). Before an "=" it's "minus". Close together it's "to". With
     * spaces it's "to" if it can be a range, else the end of a thought (left as a pause: "$64,000 – 3 left"), or, for a hyphen between two sums
     * that go down, "minus". "$60-62k" and "$1.5 – 2 million" share the second one's size. [whole]: the pair as written; [after]: what follows it.
     */
    private fun pair(first: Sum, d: String, y: Sum, whole: String, after: String): String {
        val n = first.a.toDoubleOrNull() ?: 0.0
        val x = if (y.size.isNotEmpty() && first.size.isEmpty() && n > 0 && n < (y.a.toDoubleOrNull() ?: 0.0)) Sum(first.sign, first.a, y.size, first.unit) else first
        val both = x.unit.isNotEmpty() && y.unit.isNotEmpty(); val a = x.signed; val b = y.signed; val spaced = d.any { it.isWhitespace() }; var word = " to "
        if (EQUALS.containsMatchIn(after)) word = " minus "
        else if (spaced && both) { if (b < a) { if (MORE_AFTER.containsMatchIn(after)) return whole; if ('-' in d) word = " minus " } }
        else if (spaced && !(b > a && b <= a * (if (x.unit.isNotEmpty()) 100 else 10)) && !(a < 0 && b > a)) return whole
        if (both) return " " + money(x) + word + money(y)
        val unit = x.unit.ifEmpty { y.unit }; fun of(m: Sum) = Sum(m.sign, m.a, m.size, unit)
        fun cents(m: Sum) = CENTS.containsMatchIn(m.a) && x.size.isEmpty() && y.size.isEmpty() && MONEY.getValue(unit.uppercase()).small.isNotEmpty()
        if (word == " minus " || cents(x) || cents(y)) return " " + money(of(x)) + word + money(of(y))
        return " " + (when (x.sign) { "-" -> "minus "; "+" -> "plus "; else -> "" }) + amountWords(x.a) + ownSize(x.size, y.size) + " to " + money(of(y))
    }
    /** A number with no money sign, from its 3 groups at [k]. */
    private fun bare(g: List<String>, k: Int) = Sum(g[k], plain(g[k + 1]), g[k + 2], "")
    private fun sums(text: String): String {
        var t = text.replace("US$", "$").replace(Regex("\\b(?:CA|C)[$]"), "CAD ").replace(Regex("\\b(?:AU|A)[$]"), "AUD ").replace(Regex("""\bN(?=\d{1,3}(?:,\d{3})+\b|\d{3,}\b|\d+(?:\.\d+)?[km]\b)"""), "₦")
        // the code after a sum with its sign says which money it is: $500USD, $20 CAD
        t = CODE_AFTER.replace(t) { val g = it.groupValues; g[4].uppercase() + " " + g[2] + g[3] }
        // a percentage taken off or added to a sum: $100-5%, $100 + 5%
        t = PERCENT_OF.replace(t) { val g = it.groupValues; g[1] + (if ('+' in g[2]) " plus " else " minus ") }
        t.let { all -> t = SUM_FIRST.replace(all) { m -> val g = m.groupValues; pair(read(g, 1), g[12], if (g[17].isNotEmpty() || g[20].isNotEmpty()) read(g, 13) else bare(g, 24), m.value, all.substring(m.range.last + 1)) } }
        t.let { all -> t = SUM_SECOND.replace(all) { m -> val g = m.groupValues; pair(bare(g, 1), g[4], read(g, 5), m.value, all.substring(m.range.last + 1)) } }
        t = BELONGS.replace(t, ", ")   // a hyphen that belongs to the word before it is no minus: "Rent-$500"
        t = SUM_PRE.replace(t) { " " + money(pre(it.groupValues, 1)) }
        t = SUM_POST.replace(t) { " " + money(post(it.groupValues, 1)) }
        return TWICE.replace(t) { it.groupValues[1] }   // "₦5,000 naira"
    }

    private val MONTHS = "January February March April May June July August September October November December".split(' ')
    private const val MON = "(Jan(?:uary)?|Feb(?:ruary)?|Mar(?:ch)?|Apr(?:il)?|May|June?|July?|Aug(?:ust)?|Sept?(?:ember)?|Oct(?:ober)?|Nov(?:ember)?|Dec(?:ember)?)"
    private fun month(m: String) = MONTHS.first { it.take(3) == m.take(3) }
    private fun date(d: String, m: String, y: String) = "the ${ordinal(d)} of $m" + if (y.isEmpty()) "" else " " + year(y)

    private fun clock(h: String, m: String, half: String): String? {
        val hh = h.toInt(); val mm = m.toInt(); val end = if (half.isEmpty()) "" else " " + half[0].lowercase() + " m"
        if (hh > 24 || mm > 59) return null
        if (mm == 0) return when { half.isNotEmpty() -> below100(hh) + end; hh == 0 || hh == 24 -> "midnight"; hh > 12 -> below100(hh) + " hundred"; else -> below100(hh) + " o'clock" }
        return (if (hh == 0) "zero" else below100(hh)) + " " + (if (mm < 10) "oh " + ONES[mm] else below100(mm)) + end
    }

    private val UNITS = mapOf("km" to "kilometre", "m" to "metre", "cm" to "centimetre", "mm" to "millimetre", "kg" to "kilogram", "g" to "gram", "mg" to "milligram", "lb" to "pound", "lbs" to "pound", "ml" to "millilitre", "l" to "litre",
        "kb" to "kilobyte", "mb" to "megabyte", "gb" to "gigabyte", "tb" to "terabyte", "ms" to "millisecond", "s" to "second", "sec" to "second", "secs" to "second", "min" to "minute", "mins" to "minute", "h" to "hour", "hr" to "hour", "hrs" to "hour",
        "w" to "watt", "kw" to "kilowatt", "kwh" to "kilowatt hour", "hz" to "hertz", "khz" to "kilohertz", "mhz" to "megahertz", "ghz" to "gigahertz", "ft" to "foot", "mi" to "mile", "mph" to "mile per hour", "km/h" to "kilometre per hour", "kmh" to "kilometre per hour", "mbps" to "megabit per second", "bps" to "basis point")
    private val PLURAL = mapOf("hertz" to "hertz", "kilohertz" to "kilohertz", "megahertz" to "megahertz", "gigahertz" to "gigahertz", "foot" to "feet", "mile per hour" to "miles per hour", "kilometre per hour" to "kilometres per hour", "megabit per second" to "megabits per second")
    private fun unit(u: String, one: Boolean): String { val w = UNITS.getValue(u.lowercase()); return if (one) w else PLURAL[w] ?: w + "s" }

    /** The rules, in order: each takes the text as the one before left it. */
    private val steps = mutableListOf<(String) -> String>()
    private fun on(re: String, any: Boolean = false, to: (List<String>) -> String) { val r = if (any) loose(re) else Regex(re); steps.add { t -> r.replace(t) { to(it.groupValues) } } }
    private fun some(n: String, w: String) = cardinal(n) + " " + w + if (n.trimStart('0') == "1") "" else "s"
    private fun phone(m: String) = (if (m[0] == '+') "plus " else "") + m.removePrefix("+").split(Regex("[ ().-]+")).filter { it.isNotEmpty() }.joinToString(", ") { digits(it) }

    init {
        on("""\.{3,}""") { "…" }; on("\u2044") { "/" }
        on("""https?://(?:www\.)?([^\s/]+)\S*""", true) { g -> " " + g[1].split('.').joinToString(" dot ") + " " }
        on("""\b([\w.+-]+)@([\w-]+(?:\.[\w-]+)+)\b""") { g -> g[1].replace(Regex("[._]"), " dot ") + " at " + g[2].split('.').joinToString(" dot ") }
        on("""(\d) ?percent\b""", true) { g -> g[1] + "%" }   // (Plain.spoken has already written some out)
        for ((re, to) in listOf("""\bDr\.(?=\s)""" to "Doctor", """\bMr\.?(?=\s)""" to "Mister", """\bMrs\.?(?=\s)""" to "Missus", """\bMs\.(?=\s)""" to "Miz", """\bProf\.(?=\s)""" to "Professor", """\betc\.?(?=\s*$)""" to "et cetera.", """\betc\.""" to "et cetera", """\bNo\.\s?(?=\d)""" to "number ")) on(re) { to }
        for ((re, to) in listOf("""\be\.g\.,?""" to "for example,", """\bi\.e\.,?""" to "that is,", """\bvs\.?(?=\s)""" to "versus", """\bapprox\.(?=\s)""" to "about", """\ba\.m\.(?=\s*$)""" to "am.", """\bp\.m\.(?=\s*$)""" to "pm.", """\ba\.m\.""" to "am", """\bp\.m\.""" to "pm")) on(re, true) { to }

        // signs that carry the meaning, before anything drops them. ">" after the name of a menu is a path (Me > Voice);
        // anywhere else it's a condition (Price > Target)
        on("""</?(?:b|i|u|em|strong|br|p|span|div|a|code|li|ul|ol)(?:\s[^<>]*)?/?>""", true) { " " }
        for ((re, to) in listOf("""\s?(?:→|⇒|-+>|=>(?=\s))\s?""" to " to ", """\s?(?:←|<--+)\s?""" to " from ", """\s?(?:\+/-|±)\s?""" to " plus or minus ", """\s?(?:<=|≤|⩽|≦)\s?""" to " at most ", """\s?(?:>=|≥|⩾|≧)\s?""" to " at least ",
            """\s?(?:!=|≠)\s?""" to " not equal to ", """\s?={2,3}\s?""" to " equals ", """\s?(?:>>|≫)\s?""" to " much more than ", """\s?(?:<<|≪)\s?""" to " much less than ", """\s?<\s?""" to " less than ")) on(re) { to }
        on("""\b(?:Me|Settings|Menu|Start Menu|File|Edit|Tools|Preferences|Control Panel)(?:\s>\s[A-Z][\w']*(?:\s(?=[A-Z][\w']*\s>)[A-Z][\w']*)*)+""") { g -> g[0].replace(" > ", ", ") }
        for ((re, to) in listOf("""\s?>\s?""" to " more than ", """\s?[≈≅∼]\s?""" to " about ", "×" to " times ", "÷" to " divided by ")) on(re) { to }
        on("""(?<=[\w%)])\s?/\s?([+-])(?=\s?[$£€₦¥₹]?\s?\.?\d)""") { g -> if (g[1] == "-") ", minus " else ", plus " }   // +5%/-3%
        on("""(?<=[\d%)])\+(?=[$£€₦¥₹]?\.?\d)""") { " plus " }; on("""(?<=\d)\s?\*\s?(?=[$£€₦¥₹]?\.?\d)""") { " times " }
        on("""(?<=[\dkKmMbB%])\+(?=\s|[.,;:!?)]|$)""") { " plus" }; on("""\b([A-F])\+(?=\s|[.,;:!?)]|$)""") { g -> g[1] + " plus" }   // 18+, 5+ people, A+
        val greek = mapOf("α" to "alpha", "β" to "beta", "γ" to "gamma", "δ" to "delta", "λ" to "lambda", "μ" to "mu", "π" to "pi", "σ" to "sigma", "Ω" to "omega", "ω" to "omega")
        on("""[αβγδλμπσΩω](?!\p{L})""") { g -> greek.getValue(g[0]) }
        on("""\b24/7\b""") { "twenty-four seven" }

        // dates: 2026-12-24, 24/12/2026 (day first, unless only month-first makes sense), 24 Dec 2026, Dec 24
        on("""\b(\d{4})-(\d\d)-(\d\d)(?:T(\d\d):(\d\d)(?::\d\d(?:\.\d+)?)?Z?)?\b""") { g -> val m = g[2].toInt(); if (m in 1..12 && g[3].toInt() in 1..31) date(g[3], MONTHS[m - 1], g[1]) + (if (g[4].isEmpty()) "" else " at " + clock(g[4], g[5], "")) else g[0] }
        on("""\b(\d{1,2})([/.-])(\d{1,2})\2(\d{4})\b""") { g -> val a = g[1].toInt(); val b = g[3].toInt(); if (b in 1..12 && a in 1..31) date(g[1], MONTHS[b - 1], g[4]) else if (a in 1..12 && b in 1..31) date(g[3], MONTHS[a - 1], g[4]) else g[0] }
        val th = "(?:st|nd|rd|th)?"
        on("""\b(\d{1,2})$th\s?[-–]\s?(\d{1,2})$th $MON\b(?:,? (\d{4})\b)?""") { g -> if (g[1].toInt() >= 1 && g[2].toInt() <= 31 && g[1].toInt() < g[2].toInt()) "the ${ordinal(g[1])} to " + date(g[2], month(g[3]), g[4]) else g[0] }
        on("""\b$MON\.? (\d{1,2})$th\s?[-–]\s?(\d{1,2})$th\b(?![:.,]\d)(?:,? (\d{4})\b)?""") { g -> if (g[2].toInt() >= 1 && g[3].toInt() <= 31 && g[2].toInt() < g[3].toInt()) month(g[1]) + " the ${ordinal(g[2])} to the ${ordinal(g[3])}" + (if (g[4].isEmpty()) "" else ", " + year(g[4])) else g[0] }
        on("""\b(?:the )?(\d{1,2})(?:st|nd|rd|th)?(?: of)? $MON\b(?:\.(?=\s+[a-z\d]))?(?:,? (\d{4})\b)?""") { g -> if (g[1].toInt() in 1..31) date(g[1], month(g[2]), g[3]) else g[0] }
        on("""\b$MON\.? (\d{1,2})(?:st|nd|rd|th)?\b(?![:.,]\d)(?:,? (\d{4})\b)?""") { g -> if (g[2].toInt() in 1..31) month(g[1]) + " the " + ordinal(g[2]) + (if (g[3].isEmpty()) "" else ", " + year(g[3])) else g[0] }
        on("""\b(1[1-9]|20)(\d0)s\b""") { g -> below100(g[1].toInt()) + if (g[2] == "00") " hundreds" else " " + below100(g[2].toInt()).let { if (it.endsWith("y")) it.dropLast(1) + "ies" else it } }

        steps.add(::sums)   // before anything else can take its digits

        // phone numbers: one digit at a time, in the groups they were written in
        on("""(?<![\w.,])(?:\+\d{1,3}(?:[ .-]?\(?\d{2,5}\)?){2,5}|(?:1[ -])?\(\d{3}\) ?\d{3}[ .-]\d{4}|(?:1-)?\d{3}-\d{3}-\d{4}|0\d{2,4}(?:[ -]\d{3,4}){2}|0\d{9,10})(?!\w*\d)""") { g -> phone(g[0]) }
        on("""\b(call|phone|ring|dial|text|number is|tel:?) (\d{3}-\d{4})\b""", true) { g -> g[1] + " " + phone(g[2]) }
        val per = mapOf("mo" to "month", "yr" to "year", "hr" to "hour", "kg" to "kilogram", "lb" to "pound")
        on("""(?<=[a-z\d€$£₦%)] ?)/ ?(day|week|month|mo|year|yr|hour|hr|person|share|coin|night|kg|lb|litre|mile|unit)\b""", true) { g -> " per " + (per[g[1].lowercase()] ?: g[1]) }

        // times: 7:05, 19:30, 6pm, 7.30pm, 9:00-17:00, and lengths of time: 1:30:45, 2h 15m, 5m ago
        on("""(?<![\w.,+] ?)[1-9]\d{0,2}(?:(?: \d{3})* 000\b|(?: \d{3})+(?= (?:naira|dollars|euros|pounds|yen|rupees)\b))(?! ?\d)""") { g -> cardinal(g[0].replace(" ", "")) }   // 1 000 000
        on("""\b(\d{1,2})\.([0-5]\d)(?=\s?[ap]m\b)""", true) { g -> g[1] + ":" + g[2] }
        on("""\b(\d{1,2}):([0-5]\d):([0-5]\d)(?:\s?([ap]m)\b)?""", true) { g -> clock(g[1], g[2], "")?.let { it + (if (g[3] == "00") "" else " and " + some(g[3], "second")) + if (g[4].isEmpty()) "" else " ${g[4][0].lowercase()} m" } ?: g[0] }
        on("""\b(\d+)\s?h(?:rs?)?\s?(\d+)\s?m(?:ins?)?(?:\s?(\d+)\s?s(?:ecs?)?)?\b""", true) { g -> some(g[1], "hour") + (if (g[3].isEmpty()) " and " else ", ") + some(g[2], "minute") + if (g[3].isEmpty()) "" else " and " + some(g[3], "second") }
        on("""\b(\d+)\s?m\s?(\d+)\s?s\b""") { g -> some(g[1], "minute") + " and " + some(g[2], "second") }
        on("""\b(\d+)([mhd]) (chart|candle|timer|timeframe|call|meeting|walk|drive)(s?)\b""") { g -> cardinal(g[1]) + " " + mapOf("m" to "minute", "h" to "hour", "d" to "day")[g[2]] + " " + g[3] + g[4] }
        on("""\b(\d+(?:\.\d+)?)m(?= (?:users|people|views|followers|downloads|shares|tokens|coins|customers|subscribers|streams|visitors|naira|dollars|euros|pounds)\b)""") { g -> number(g[1]) + " million" }
        on("""\b(\d+)([md])(?= (?:ago|left|later|remaining|away|more|late|early)\b)""") { g -> some(g[1], if (g[2] == "m") "minute" else "day") }
        on("""\b(in|every|within|after|for|last|next) (\d+)m\b(?! (?:deep|high|tall|long|wide|of|from))""", true) { g -> g[1] + " " + some(g[2], "minute") }
        on("""(\d(?::\d\d)?(?:\s?[ap]m)?)\s?[-–]\s?(\d{1,2}(?::\d\d|\s?[ap]m))""", true) { g -> g[1] + " to " + g[2] }
        on("""\b(\d{1,2}):(\d\d)(?::\d\d)?(?:\s?([ap]m)\b)?""", true) { g -> clock(g[1], g[2], g[3]) ?: g[0] }
        on("""\b(\d{1,2})\s?([ap]m)\b""", true) { g -> if (g[1].toInt() in 1..12) clock(g[1], "0", g[2])!! else g[0] }

        on("""(?<![\w.,])(?:\d{1,3}(?:\.\d{3})+,\d{1,2}|[1-9]\d{0,2}(?:\.\d{3}){2,})\b""") { g -> number(plain(g[0])) }   // 1.234,56 and 1.000.000
        on("""\bv?(\d+(?:\.\d+){2,})\b""", true) { g -> g[1].split('.').joinToString(" point ") { cardinal(it) } }
        on("""(^|\s)(\d+)/(\d+)(?=[\s,.;!?])""") { g -> g[1] + (mapOf("1/2" to "a half", "1/4" to "a quarter", "3/4" to "three quarters", "1/3" to "a third", "2/3" to "two thirds")[g[2] + "/" + g[3]] ?: "${cardinal(g[2])} out of ${cardinal(g[3])}") }
        on("""\ba half an?\b""") { g -> g[0].drop(2) }
        on("""(\d) (a half|a quarter|three quarters|a third|two thirds)\b""") { g -> g[1] + " and " + g[2] }
        on("""(?<![\w.])([+-]?)(\d[\d,]*(?:\.\d+)?)\s?°\s?([CF]\b)?""") { g -> (if (g[1] == "-") "minus " else "") + number(g[2]) + " degrees" + when (g[3]) { "C" -> " Celsius"; "F" -> " Fahrenheit"; else -> "" } }
        on("""(\d\s?%?)\s?[–-]\s?(?=\d[\d,.]*\s?%?\s?=)""") { g -> g[1] + " minus " }   // what's taken away: 5% - 3% = 2%
        val sc = """(?:\s?(k|thousand|million|billion|trillion|mn|bn|tn)(?![A-Za-z]))"""
        on("""(?<![\w.-])(\d[\d,.]*)$sc?(\s?)[–-]\s?(\d(?:[\d,.]*\d)?)$sc""", true) { g ->   // 60-62k, 1.5 – 2 million
            val a = plain(g[1]); val b = plain(g[4]); fun n(x: String) = x.toDoubleOrNull() ?: 0.0
            val own = g[2].ifEmpty { if (n(a) < n(b)) g[5] else "" }
            if (g[3].isNotEmpty() && Sum("", b, g[5], "").worth <= Sum("", a, own, "").worth) g[0] else g[1] + ownSize(g[2], g[5]) + " to " + g[4] + " " + scaled(g[5]) }
        on("""(\d\s?(${UNITS.keys.joinToString("|")}))\s?[–-]\s?(?=\d[\d,.]*\s?\2\b)""", true) { g -> g[1] + " to " }   // 5 km – 10 km
        on("""(?<![\w.-])(\d[\d,.]*(?:\s?%)?)(\s?)[–-]\s?(\d[\d,.]*%?)(?!\w*[A-Za-z]-|-\d)""") { g ->   // ("Sold 5 – 3 left" is no range)
            fun n(x: String) = Regex("""^\d*\.?\d*""").find(x.replace(",", ""))?.value?.toDoubleOrNull() ?: 0.0
            if (g[2].isNotEmpty() && n(g[3]) <= n(g[1])) g[1] + " — " + g[3] else g[1] + " to " + g[3] }
        on("""(?<![\w.])([+-]?)(\d[\d,]*(?:\.\d+)?)\s?%""") { g -> (when (g[1]) { "-" -> "minus "; "+" -> "plus "; else -> "" }) + number(g[2]) + " percent" }
        on("""(?<![\w.])(-?)(\d[\d,]*(?:\.\d+)?)\s?(km/h|kmh|kwh|khz|mhz|ghz|mbps|bps|mph|km|cm|mm|kg|mg|lbs?|ml|kb|mb|gb|tb|ms|secs?|mins?|hrs?|hz|kw|ft|mi)\b""", true) { g -> (if (g[1].isEmpty()) "" else "minus ") + number(g[2]) + " " + unit(g[3], g[2] == "1") }
        on("""(?<![\w.])(\d[\d,]*(?:\.\d+)?)M\b""") { g -> number(g[1]) + " million" }
        on("""(?<![\w:])(\d+):(\d)(?![\d:])""") { g -> g[1] + " to " + g[2] }   // a ratio: 1:2
        on("""(?<![\w.])(\d[\d,]*(?:\.\d+)?)(m|g|l|s|h|w)\b""") { g -> number(g[1]) + " " + unit(g[2], g[1] == "1") }
        on("""(?<![\w.])(\d[\d,]*(?:\.\d+)?)\s?(k|bn|x)\b""", true) { g -> number(g[1]) + " " + mapOf("k" to "thousand", "bn" to "billion", "x" to "times")[g[2].lowercase()] }
        on("""\b(\d+)(st|nd|rd|th)\b""", true) { g -> ordinal(g[1]) }
        // a year only where the words around it say so; "1500 people" stays a number
        on("""\b(in|since|by|until|till|from|to|of|during|before|after|year|late|early|mid|summer|winter|spring|autumn|${MONTHS.joinToString("|")}),? (1[1-9]\d\d|20\d\d)\b(?![.,]?\d)(?! (?!and|to|or|the|it|is|was|with|at|on|by|for|when|but|we|you|I|a|as)[a-z]+s\b)""", true) { g -> g[0].dropLast(4) + year(g[2]) }
        on("""(?<![\w.,])(19\d\d|20\d\d)\b(?![.,]?\d)(?! (?!is|was|has|its|this|yes)[a-z]+s\b)""") { g -> year(g[1]) }
        on("""#\s?(\d+)""") { g -> "number " + g[1] }
        // letters stuck to digits: GPT4, 3D, M5
        on("""([A-Za-z])-?(\d)""") { g -> g[1] + " " + g[2] }; on("""(\d)([A-Za-z])""") { g -> g[1] + " " + g[2] }
        on("""(^|[\s("])-(?=\d)""") { g -> g[1] + "minus " }; on("""(^|[\s("])\+(?=\d)""") { g -> g[1] + "plus " }
        on("""(?<![\d.,])0\d+\b(?![.,]\d)""") { g -> digits(g[0]) }   // a code: 007
        on("""\d[\d,]*\.\d+|\d[\d,]*\d|\d""") { g -> number(g[0]) }

        // signs
        on("""\s?&\s?""") { " and " }; on("""~\s?""") { "about " }; on("""\s?=\s?""") { " equals " }; on("""\s\+\s?""") { " plus " }; on("%") { " percent" }; on("@") { " at " }
        on("""\band/or\b""", true) { "and or" }; on("""\s/\s""") { ", " }; on("""([A-Z]{2,})/([A-Z]{2,})\b""") { g -> g[1] + " " + g[2] }; on("""([a-z])/([a-z])""", true) { g -> g[1] + " or " + g[2] }; on("""\s[-–—]+\s|—|–""") { " — " }; on("""[*_`#|<>\\^{}\[\]=/]""") { " " }
        on("""[^\p{L}\p{M}\s'".,;:!?…—()-]""") { " " }   // emoji and anything else that has no sound
        on("""\s+([.,;:!?…])""") { g -> g[1] }; on("""([.,;:!?])\1+""") { g -> g[1] }; on("""\s+""") { " " }
    }

    /** The whole job: written text in, words and punctuation out. */
    fun words(text: String): String {
        var t = " " + Normalizer.normalize(text.replace(Regex("[½¼¾⅓⅔]")) { " " + it.value }, Normalizer.Form.NFKC).replace(Regex("[\u2018\u2019\u02BC]"), "'").replace(Regex("[\u201C\u201D]"), "\"").replace('\u2212', '-').replace('\u2012', '–').replace(Regex("\\s+"), " ") + " "
        for (step in steps) t = step(t)
        return t.trim()
    }

    /** Whether [t] can be cut at [n] with nothing said differently: never inside a sum, a time or a date. */
    fun safeCut(t: String, n: Int): Boolean {
        val from = maxOf(0, n - 80).let { if (it == 0) 0 else t.indexOf(' ', it).let { k -> if (k in 0 until n) k + 1 else it } }; val to = minOf(t.length, n + 80)
        fun bare(x: String) = words(x).filter { it.isLetter() || it == ' ' }.replace(Regex(" +"), " ").trim()
        return (bare(t.substring(from, n)) + " " + bare(t.substring(n, to))).trim() == bare(t.substring(from, to))
    }

    /**
     * Signs that tidying a reply for the ear (Plain.spoken) would drop or soften, kept for a voice that reads them itself: "5–10", "~$450", "$20*3", a
     * line that starts with "> 70" or ">= $64,000" (a condition far more often than a quotation that opens with a number). The PC: forEar in voice.js.
     */
    fun keepSigns(text: String): String {
        var t = text.replace(EN_DASH, "\u2012").replace(LONG, "\u2012").replace(TIMES, "$1 times ").replace(ABOUT, "about ")
        t = AT_LEAST.replace(t) { it.groupValues[1] + "at least " }
        return MORE.replace(t) { it.groupValues[1] + "more than " }
    }
    // an en dash next to a number (or a long one squeezed between two) becomes a figure dash, which Plain.spoken leaves alone and words() knows
    private val EN_DASH = Regex("""(?<=[\p{L}\d$£€₦¥₹%)]\s?)–(?=\s?[+-]?(?:[$£€₦¥₹]|[A-Z]{3,4} ?)?\s?\.?\d)"""); private val LONG = Regex("""(?<=[\d$£€₦¥₹%kKmMbBn])—(?=[$£€₦¥₹]?\d)"""); private val TIMES = Regex("""(\d)\s?\*\s?(?=[$£€₦¥₹]?\.?\d)""")
    private val ABOUT = Regex("""[~∼](?=\s?[$£€₦¥₹]?\d)"""); private const val START = """^([ \t]*(?:(?:[-*•]|\d+[.)])[ \t]+)?)"""
    private val AT_LEAST = Regex(START + """>=[ \t]*""", RegexOption.MULTILINE); private val MORE = Regex(START + """>[ \t]*(?=[+-]?[$£€₦¥₹]?\.?\d)""", RegexOption.MULTILINE)
}
