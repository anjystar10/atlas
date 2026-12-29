package com.anjy.atlas

import org.json.JSONObject

/**
 * How far something heard can be trusted, and what that lets it do (board item R22). Pure: no Android, no clock, no
 * microphone. The PC's copy is desktop/renderer/hearsure.js; both are held to tools/hearing-fixtures.json.
 *
 * The rule: an unsure hearing never approves anything. A "no" or "stop" always counts, however unsure.
 */
object HearSure {
    /** From the most trusted to the least. */
    enum class Trust {
        /** He typed it or tapped a button: his words are certain. */
        TYPED,
        /** The speech engine scored its own words, and every part scored well. */
        SURE,
        /**
         * The engine gives no score (Gemini, some phones' recognisers): nobody knows how sure it was. Only a short,
         * plain yes with nothing else in it counts ("yes", "yes, go ahead"). A lone "okay" doesn't: speech models
         * write "okay" for a cough. For the same reason a sound of under 0.7 s is never better than this. Neither does a yes inside a longer sentence, where one wrong word ("now" for
         * "not") turns it round. And it never grants "always": that has to be tapped, typed, or heard surely.
         */
        NONE,
        /** The engine scored some part badly, two engines disagreed, or it's an old recording written down late. */
        UNSURE,
    }

    /** Whisper's and OpenAI's scores are log-probabilities: -0.7 is about an even chance that the words are right. */
    const val LOW = -0.7

    private fun num(o: JSONObject, k: String): Double? = (o.opt(k) as? Number)?.toDouble()
    /**
     * A part of the answer that says how sure it was is there but can't be read: a part that is nothing, a score that is text
     * or no number, a word without one. Then nobody knows what it said, which is never "sure" (014-R10).
     */
    fun damaged(o: JSONObject): Boolean {
        fun there(x: Any?) = x != null && x != JSONObject.NULL
        fun good(x: Any?) = x is Number && x.toDouble().isFinite()
        val s = o.opt("segments"); val l = o.opt("logprobs")
        if (there(s) && (s !is org.json.JSONArray || (0 until s.length()).any { i -> val g = s.opt(i)
                g !is JSONObject || listOf("avg_logprob", "compression_ratio", "no_speech_prob").any { there(g.opt(it)) && !good(g.opt(it)) } })) return true
        return there(l) && (l !is org.json.JSONArray || (0 until l.length()).any { i -> val t = l.opt(i) as? JSONObject; val w = t?.opt("token") as? String
            w == null || (if (w.any { it.isLetterOrDigit() }) !good(t.opt("logprob")) else there(t.opt("logprob")) && !good(t.opt("logprob"))) })
    }
    private fun tokens(o: JSONObject): List<Double> = o.optJSONArray("logprobs")?.let { a ->
        // punctuation tokens say nothing about the words
        (0 until a.length()).mapNotNull { a.optJSONObject(it) }.filter { t -> t.optString("token").any { it.isLetterOrDigit() } }.mapNotNull { num(it, "logprob") }
    } ?: emptyList()

    /** How far an OpenAI-style answer (Groq's Whisper, OpenAI) can be trusted: by its worst part, not its average. */
    fun trustOf(o: JSONObject): Trust {
        if (damaged(o)) return Trust.UNSURE
        val segs = o.optJSONArray("segments")
        val scored = if (segs == null) emptyList() else (0 until segs.length()).mapNotNull { segs.optJSONObject(it) }.filter { num(it, "avg_logprob") != null }
        if (scored.isNotEmpty()) {
            val bad = scored.any { (num(it, "avg_logprob") ?: 0.0) < LOW || (num(it, "compression_ratio") ?: 1.0) > 2.4 || (num(it, "no_speech_prob") ?: 0.0) >= 0.6 }
            return if (bad || scored.size < segs!!.length()) Trust.UNSURE else Trust.SURE
        }
        val t = tokens(o)
        return if (t.isEmpty()) Trust.NONE else if (t.any { it < LOW }) Trust.UNSURE else Trust.SURE
    }
    /** OpenAI's word scores say it may have misheard as a whole (for the note to the brain, as Whisper's average does). */
    fun unsureTokens(o: JSONObject): Boolean = tokens(o).let { it.isNotEmpty() && it.average() < LOW }

    /** Gemini sometimes gives an average score. A bad one counts; a good one doesn't make it sure (it's a chat model's score for its own writing, not for its hearing). */
    fun geminiTrust(candidate: JSONObject?): Trust = if ((candidate?.let { num(it, "avgLogprobs") } ?: 0.0) < LOW) Trust.UNSURE else Trust.NONE

    /** The phone's own recogniser scores from 0 to 1; -1, and on some phones 0, means it didn't say. */
    fun phoneTrust(score: Float?): Trust = when {
        score == null || score <= 0f -> Trust.NONE
        score < 0.5f -> Trust.UNSURE
        score >= 0.8f -> Trust.SURE
        else -> Trust.NONE
    }

    private val YES_WORDS = Regex("""\b(yes|yeah|yep|yup|go ahead|approved?|confirm(?:ed)?|allow it|do it|send it|proceed|do am|send am|carry go|oya)\b""")
    private val POLITE = Regex("""\b(atlas|please|okay|ok|sure|now|thanks|thank you|of course|definitely|absolutely|alright|sir|abeg|oh?)\b""")
    /** The whole message is a short plain yes and nothing else. */
    fun plainYes(text: String): Boolean {
        val t = text.lowercase().replace('’', '\'').replace(Regex("""[.,!…\s]+"""), " ").trim()
        return YES_WORDS.containsMatchIn(t) && POLITE.replace(YES_WORDS.replace(t, " "), " ").isBlank()
    }
    /** May a yes in [text] count, heard with [trust]? (Whether it says yes at all is [Crew.consent]'s business.) */
    fun mayApprove(trust: Trust, text: String): Boolean = trust == Trust.TYPED || trust == Trust.SURE || (trust == Trust.NONE && plainYes(text))
    /** May it also grant "always"? */
    fun mayAlways(trust: Trust): Boolean = trust == Trust.TYPED || trust == Trust.SURE
    /** Why it didn't count, for the brain. */
    fun whyNot(trust: Trust): String = if (trust == Trust.UNSURE) "their message was spoken and the speech engine wasn't sure it heard it right"
        else "their message was spoken through a speech engine that can't say how sure it is, so only a short, plain yes counts"

    /** The least trusted of several (messages sent together, pieces of one recording). */
    fun worst(list: List<Trust>): Trust = list.maxByOrNull { it.ordinal } ?: Trust.TYPED

    /** Voice shorter than this may be a cough or a click that a speech model wrote down as a word. */
    const val SHORT_MS = 700
    /** How far a whole recording can be trusted: as its worst piece, not at all when the pieces didn't fit ([doubt]), and never as "sure" when it was very short. */
    fun whole(trusts: List<Trust>, doubt: Boolean, speechMs: Int): Trust {
        val t = if (doubt) Trust.UNSURE else worst(trusts)
        return if (t == Trust.SURE && speechMs < SHORT_MS) Trust.NONE else t
    }

    private fun bare(s: String) = s.lowercase().replace(Regex("""[^\p{L}\p{N}]+"""), " ").trim()
    /** The first engine was unsure, so a second listened too: how far the second's words can be trusted. */
    fun secondOpinion(first: String, second: String, trust: Trust): Trust = when {
        bare(first) == bare(second) -> trust
        // a yes only one of them heard is no yes
        trust != Trust.SURE || (Crew.consent(second).yes && !Crew.consent(first).yes) -> Trust.UNSURE
        // nor may only one of them have heard "always", "all" or a level
        (wide(second) - wide(first)).isNotEmpty() -> Trust.UNSURE
        else -> Trust.SURE
    }
    private val WIDE = Regex("""\b(always|every time|from now on|all|every(?:thing|one)?|both|them|autopilot|balanced|careful)\b""")
    private fun wide(t: String): Set<String> = WIDE.findAll(bare(t)).map { it.value }.toSet()
    /** What to go by after both have listened: the second's words, unless only the first heard a no: a no is never lost. */
    fun settle(first: Speech.Transcript, second: Speech.Transcript): Speech.Transcript =
        if (Crew.refused(first.text) && !Crew.refused(second.text)) late(first)
        else Speech.Transcript(second.text, second.language, second.unsure, secondOpinion(first.text, second.text, second.trust))
    /** Words that count as unsure whatever their scores: a kept recording written down later (a "yes" said earlier never approves what's asked now). */
    fun late(t: Speech.Transcript) = Speech.Transcript(t.text, t.language, true, Trust.UNSURE)

    // ---------------------------------------------------------------- "Atlas" misheard, without rewriting real words

    // what a request to Atlas starts with; after a real phrase like "at last" only these show that the name was meant
    private const val ASKS = """(?:what|whats|what's|when|when's|where|where's|who|who's|how|how's|why|which|(?:can|could|will|would|do|did|are) you|(?:can|should) i|is (?:it|there)|are there|please|set|remind|call|send|open|play|turn|tell|show|read|check|find|search|text|message|start|stop|cancel|add|make|create|write|wake|take|give|look|close|pause|resume|mute|schedule|remember|translate|summari[sz]e)\b"""
    private const val STRONG_ASKS = """(?:what|whats|what's|when|where|who|how|why|(?:can|could|will|would) you|please|set|remind)\b"""
    private val HEY = Regex("""^(hey|hi|ok|okay|yo)[ ,]+(?:atlus|atlass|atlis|atless|at las)\b[,.!]?""", RegexOption.IGNORE_CASE)
    private val HEY_REAL = Regex("""^(hey|hi|yo)(?:[ ,]+(?:at last|alas|outlast|atlas's)\b[,.!]?(?=\s+$ASKS)| (?:at last|alas|outlast)[.!]?${'$'})""", RegexOption.IGNORE_CASE)
    private val NAME = Regex("""\b(atlus|atlass|atlis)\b""", RegexOption.IGNORE_CASE)

    /**
     * "Hey Atlas" put right when it was written as something that isn't a word ("hey atlus"), or as a real phrase that
     * is then followed by a request ("hey at last what's the time"). "Okay, at last we can release it" stays as he said
     * it: a name left wrong costs nothing (the brain reads past it), a sentence changed costs its meaning.
     */
    fun fixName(text: String): String {
        val put = { m: MatchResult -> m.groupValues[1].replaceFirstChar { it.uppercase() } + " Atlas," }
        return NAME.replace(HEY_REAL.replace(HEY.replace(text, put), put), "Atlas")
    }

    private val LEFT = Regex("""^\s*(?:hey[ ,]+)?(?:atlas|at las)\b[,.!]?\s*""", RegexOption.IGNORE_CASE)
    private val LEFT_REAL = Regex("""^\s*(?:hey[ ,]+)?(?:las|lass|les|less|lis)(?:[,.!]\s*(?=$ASKS)|\s+(?=$STRONG_ASKS)|[,.!]?\s*${'$'})""", RegexOption.IGNORE_CASE)
    /** What's left of "Hey Atlas" at the start of the words after it ("las, set a reminder" → "Set a reminder"); "Less than fifty dollars" stays. */
    fun dropWakeLeftover(text: String): String {
        val t = LEFT_REAL.replace(LEFT.replace(text, ""), "").trim()
        return if (t.isEmpty()) text.trim() else t.replaceFirstChar { it.uppercase() }
    }
}
