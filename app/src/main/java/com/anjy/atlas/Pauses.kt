package com.anjy.atlas

/**
 * Where a sentence may be cut when it is too long to say in one piece (R35). Each piece is made on its own, and the voice
 * makes its tune from the words it has: half a question sounds like a statement, half a list like a finished one. So a
 * piece ends where a sentence ends; and only a very long sentence is cut, where a speaker would really stop. The same as
 * the PC's desktop/renderer/pauses.js; tools/voice-stream.json holds both to the same answers.
 */
object Pauses {
    private val ASKS = Regex("""^["“'‘(*_]*(who|whom|whose|what|when|where|why|how|which|is|are|am|was|were|do|does|did|can|could|shall|should|will|would|may|might|have|has|had|isn't|aren't|don't|doesn't|didn't|can't|won't)\b""", RegexOption.IGNORE_CASE)
    private val ASKED = Regex("""\?["')”’*_]*\s*$""")
    /** Two halves that lean on each other: a condition, a choice, a contrast. */
    private val LEANS = Regex("""\b(if|unless|whether|either|neither|not only|or|the (?:more|less|sooner|longer))\b|\bnot\b[^.;:]*,\s+but\b""", RegexOption.IGNORE_CASE)
    private val CLAUSE = Regex(""",\s+(?=(?:which|where)\s+\p{Ll}|(?:and|but|so|yet|because|then)\s+(?:I|you|he|she|it|we|they|there|this|that|these|those|the|your|my|his|her|our|their|nobody|everyone|nothing|everything|[A-Z]\p{Ll}+)\b)""")
    private val STRONG = Regex("""[;:]\s+|\s+[—–]\s+|—""")
    private val LIST = Regex(""";\s""")
    private val JOINED = Regex("""^(?:if|unless|or)\b""", RegexOption.IGNORE_CASE)
    private val COMMA = Regex(""",\s*$"""); private val NOT = Regex("""\bnot\b""", RegexOption.IGNORE_CASE); private val BUT = Regex("""^but\b""", RegexOption.IGNORE_CASE)
    private const val LEAST = 30
    private val OTHER_COMMA = Regex(""",(?!\d)""")

    /** The places in [s], one sentence (it may still be being written), where it may be cut: just after the pause. */
    fun strong(s: String): List<Int> {
        if (ASKS.containsMatchIn(s.trimStart()) || ASKED.containsMatchIn(s)) return emptyList()
        val list = LIST.findAll(s).count() > 1   // "a; b; and c" is a list
        val at = STRONG.findAll(s).filter { !(list && it.value[0] == ';') }.map { it.range.last + 1 }.toMutableList()
        for (m in CLAUSE.findAll(s)) if (!OTHER_COMMA.containsMatchIn(s.substring(maxOf(0, m.range.first - 30), m.range.first))) at.add(m.range.last + 1)   // another comma just before: a list (but not the one in 21,400)
        fun even(x: String) = x.count { it == '"' || it == '*' } % 2 == 0 && x.count { it == '“' } == x.count { it == '”' } && x.count { it == '(' } == x.count { it == ')' }
        return at.filter { n ->
            val a = s.substring(0, n); val b = s.substring(n)
            n >= LEAST && b.isNotEmpty() && even(a) && !LEANS.containsMatchIn(a) && !JOINED.containsMatchIn(b) && !(COMMA.containsMatchIn(a) && NOT.containsMatchIn(a) && BUT.containsMatchIn(b))
        }.sorted()
    }
}
