package com.anjy.atlas

/**
 * Before a voice on the phone can say a sentence, everything in it must be a word: "£1,250.50 at 21:30" becomes "one thousand two
 * hundred and fifty pounds fifty at twenty-one thirty". (Cloud voices do this themselves.) British, plain logic, no Android.
 */
object VoiceNumbers {
    private val ONES = "zero one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen seventeen eighteen nineteen".split(' ')
    private val TENS = " | |twenty|thirty|forty|fifty|sixty|seventy|eighty|ninety".split('|')
    private val BIG = listOf(1_000_000_000_000L to "trillion", 1_000_000_000L to "billion", 1_000_000L to "million", 1_000L to "thousand")
    private val MONTHS = "January February March April May June July August September October November December".split(' ')

    /** 1250 → "one thousand two hundred and fifty". */
    fun cardinal(n: Long): String {
        if (n < 0) return "minus " + if (n == Long.MIN_VALUE) digits(n.toString()) else cardinal(-n)
        if (n < 20) return ONES[n.toInt()]
        if (n < 100) return TENS[(n / 10).toInt()] + if (n % 10 > 0) "-" + ONES[(n % 10).toInt()] else ""
        if (n < 1000) return ONES[(n / 100).toInt()] + " hundred" + if (n % 100 > 0) " and " + cardinal(n % 100) else ""
        for ((size, name) in BIG) if (n >= size) {
            val rest = n % size
            return cardinal(n / size) + " " + name + when { rest == 0L -> ""; rest < 100 -> " and " + cardinal(rest); else -> " " + cardinal(rest) }
        }
        return digits(n.toString())
    }

    private val ORD = mapOf("one" to "first", "two" to "second", "three" to "third", "five" to "fifth", "eight" to "eighth", "nine" to "ninth", "twelve" to "twelfth")
    /** 23 → "twenty-third". */
    fun ordinal(n: Long): String {
        val c = cardinal(n); val cut = maxOf(c.lastIndexOf(' '), c.lastIndexOf('-')) + 1; val last = c.substring(cut)
        return c.substring(0, cut) + (ORD[last] ?: if (last.endsWith("y")) last.dropLast(1) + "ieth" else last + "th")
    }

    /** 2026 → "twenty twenty-six", 1905 → "nineteen oh five", 2005 → "two thousand and five". */
    fun year(n: Int): String {
        val hi = n / 100; val lo = n % 100
        return when {
            n in 2000..2009 || n % 1000 == 0 -> cardinal(n.toLong())
            lo == 0 -> cardinal(hi.toLong()) + " hundred"
            lo < 10 -> cardinal(hi.toLong()) + " oh " + ONES[lo]
            else -> cardinal(hi.toLong()) + " " + cardinal(lo.toLong())
        }
    }

    fun digits(s: String) = s.filter { it in '0'..'9' }.map { ONES[it - '0'] }.joinToString(" ")

    /** A number as written, "1,250" or "3.14" or "007": in words. */
    fun number(raw: String): String {
        val s = raw.replace(",", "")
        if (s.count { it == '.' } > 1) return s.split('.').filter { it.isNotEmpty() }.joinToString(" point ") { number(it) }   // a version
        if ('.' in s) { val (a, b) = s.split('.'); return (if (a.isEmpty()) "zero" else number(a)) + if (b.isEmpty()) "" else " point " + digits(b) }
        if (s.length > 1 && s[0] == '0' || s.length > 15 || s.length >= 9 && ',' !in raw) return digits(s)   // a code or a phone number
        return cardinal(s.toLongOrNull() ?: return digits(s))
    }

    private val MONEY = mapOf("£" to Triple("pound", "pounds", "pence"), "$" to Triple("dollar", "dollars", "cents"), "€" to Triple("euro", "euros", "cents"), "₦" to Triple("naira", "naira", "kobo"))
    private val SIZES = mapOf("k" to "thousand", "m" to "million", "mn" to "million", "bn" to "billion", "b" to "billion", "tn" to "trillion")
    private const val NUM = """\d{1,3}(?:,\d{3})+(?:\.\d+)?|\d+(?:\.\d+)?"""
    private val MONEY_RE = Regex("""([£$€₦])\s?($NUM)(?:\s?(k|mn?|bn|b|tn|thousand|million|billion|trillion)\b)?""", RegexOption.IGNORE_CASE)
    private val ISO = Regex("""\b(\d{4})-(\d{2})-(\d{2})\b""")
    private val MONTH = "(${MONTHS.joinToString("|")})"
    private val DAY_MONTH = Regex("""\b(the )?(\d{1,2})(?:st|nd|rd|th)?(?: of)? $MONTH\b""")
    private val MONTH_DAY = Regex("""\b$MONTH (?:the )?(\d{1,2})(?:st|nd|rd|th)?\b(?![:.,]?\d)""")
    private val TIME = Regex("""\b([01]?\d|2[0-3])[:.]([0-5]\d)(?::[0-5]\d)?\s?([ap]m\b|[ap]\.m\.?)""" + "|" + """\b([01]?\d|2[0-3]):([0-5]\d)(?::[0-5]\d)?\b""", RegexOption.IGNORE_CASE)
    private val HOUR = Regex("""\b(1[0-2]|[1-9])\s?([ap])(?:m\b|\.m\.?)""", RegexOption.IGNORE_CASE)
    private val ORDINAL = Regex("""\b(\d{1,3}(?:,\d{3})+|\d+)(?:st|nd|rd|th)\b""")
    private val RANGE = Regex("""(?<![\d.,-])($NUM)\s?[-–]\s?($NUM)(?![\d-])""")
    private val DECADE = Regex("""\b(1[1-9]|20)(\d)0s\b""")
    private val YEAR = Regex("""(?<![\d.,])(1[1-9]\d\d|20\d\d)(?![\d,]|\.\d)""")
    private val NUMBER = Regex("""(?<![\d.])(-)?(\d+(?:\.\d+){2,}|$NUM|\.\d+)""")
    private val UNITS = listOf("°C" to "degree Celsius|degrees Celsius", "°F" to "degree Fahrenheit|degrees Fahrenheit", "°" to "degree|degrees", "km/h" to "kilometre an hour|kilometres an hour", "mph" to "mile an hour|miles an hour",
        "km" to "kilometre|kilometres", "cm" to "centimetre|centimetres", "mm" to "millimetre|millimetres", "kg" to "kilogram|kilograms", "mg" to "milligram|milligrams", "ml" to "millilitre|millilitres",
        "GB" to "gigabyte|gigabytes", "MB" to "megabyte|megabytes", "KB" to "kilobyte|kilobytes", "TB" to "terabyte|terabytes", "GHz" to "gigahertz|gigahertz", "ms" to "millisecond|milliseconds",
        "kWh" to "kilowatt hour|kilowatt hours", "min" to "minute|minutes", "mins" to "minute|minutes", "hrs" to "hour|hours", "hr" to "hour|hours", "secs" to "second|seconds", "%" to "percent|percent")
    private val UNIT_RE = Regex("""($NUM)\s?(${UNITS.map { it.first }.sortedByDescending { it.length }.joinToString("|") { Regex.escape(it) }})(?![\p{L}\d])""")
    private val SHORT = listOf("Mr" to "Mister", "Mrs" to "Missis", "Dr" to "Doctor", "Prof" to "Professor", "vs" to "versus", "approx" to "approximately", "etc" to "et cetera", "No" to "number")
        .map { (a, b) -> Regex("""\b$a\.(?=\s${if (a == "No") "?\\d" else "|$|[,;:!?)]"})""") to b } +
        listOf(Regex("""\be\.g\.,?""") to "for example,", Regex("""\bi\.e\.,?""") to "that is,")

    private fun amount(m: MatchResult): String {
        val (one, many, small) = MONEY.getValue(m.groupValues[1]); val n = m.groupValues[2]; val size = m.groupValues[3].lowercase()
        if (size.isNotEmpty()) return number(n) + " " + (SIZES[size] ?: size) + " " + many
        val whole = n.replace(",", "").substringBefore('.'); val part = n.substringAfter('.', "")
        if (part.length !in setOf(0, 2)) return number(n) + " " + many
        val w = whole.toLongOrNull() ?: return number(n) + " " + many; val p = part.toIntOrNull() ?: 0
        val pounds = cardinal(w) + " " + if (w == 1L) one else many
        return when { p == 0 -> pounds; w == 0L -> cardinal(p.toLong()) + " " + small; else -> pounds + " " + cardinal(p.toLong()) }
    }
    private fun time(h: Int, min: Int, half: String): String {
        val hour = cardinal(h.toLong())
        return (when { min == 0 && half.isEmpty() -> if (h in 1..12) "$hour o'clock" else "$hour hundred"; min == 0 -> hour; min < 10 -> "$hour oh ${ONES[min]}"; else -> "$hour ${cardinal(min.toLong())}" }) +
            if (half.isEmpty()) "" else if (half[0] in "aA") " A.M." else " P.M."
    }

    /** The whole of [text] in words. What isn't a number or a sign stays as it is. */
    fun words(text: String): String {
        var t = java.text.Normalizer.normalize(text.replace(Regex("[™®©]"), ""), java.text.Normalizer.Form.NFKC).replace('’', '\'').replace('‘', '\'').replace('−', '-').replace("...", "…")
        for ((re, to) in SHORT) t = re.replace(t, to)
        t = MONEY_RE.replace(t) { amount(it) }
        t = ISO.replace(t) { val m = it.groupValues[2].toInt(); val d = it.groupValues[3].toLong(); if (m !in 1..12 || d !in 1..31) it.value else "the ${ordinal(d)} of ${MONTHS[m - 1]} ${year(it.groupValues[1].toInt())}" }
        t = DAY_MONTH.replace(t) { "the ${ordinal(it.groupValues[2].toLong())} of ${it.groupValues[3]}" }
        t = MONTH_DAY.replace(t) { "${it.groupValues[1]} the ${ordinal(it.groupValues[2].toLong())}" }
        t = TIME.replace(t) { val g = it.groupValues; if (g[1].isNotEmpty()) time(g[1].toInt(), g[2].toInt(), g[3]) else time(g[4].toInt(), g[5].toInt(), "") }
        t = HOUR.replace(t) { time(it.groupValues[1].toInt(), 0, it.groupValues[2]) }
        t = ORDINAL.replace(t) { ordinal(it.groupValues[1].replace(",", "").toLongOrNull() ?: return@replace it.value) }
        t = RANGE.replace(t) { val (_, a, b) = it.groupValues; if (a.length == 3 && b.length == 4) it.value else "$a to $b" }   // (555-1234 is a phone number)
        t = UNIT_RE.replace(t) { val (one, many) = UNITS.first { u -> u.first == it.groupValues[2] }.second.split('|'); number(it.groupValues[1]) + " " + if (it.groupValues[1] == "1") one else many }
        t = DECADE.replace(t) { val tens = TENS[it.groupValues[2].toInt()].trim(); if (tens.isEmpty()) it.value else ONES[it.groupValues[1].toInt().coerceAtMost(19)].let { h -> if (it.groupValues[1] == "20") "twenty" else h } + " " + tens.dropLast(1) + "ies" }
        t = YEAR.replace(t) { year(it.value.toInt()) }
        t = NUMBER.replace(t) { m -> val before = t.getOrNull(m.range.first - 1); val after = t.getOrNull(m.range.last + 1)
            (if (before?.isLetter() == true) " " else "") + (if (m.groupValues[1].isEmpty()) "" else if (before?.isLetter() == true) " " else "minus ") + number(m.groupValues[2]) + if (after?.isLetter() == true) " " else "" }
        return t.replace("%", " percent").replace("+", " plus ").replace("=", " equals ").replace("&", " and ").replace("@", " at ").replace("/", " ").replace("#", " ").replace(Regex("""\s+"""), " ").trim()
    }
}
