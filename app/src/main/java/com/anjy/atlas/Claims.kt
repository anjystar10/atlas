package com.anjy.atlas

/**
 * "I've sent it to Bob." Atlas's words are heard and seen while they're written, so a sentence like that could come before the
 * thing was even tried (R34-R13). The AI is told to act first; this makes sure. A sentence that says something was done or
 * found isn't said or shown early: it waits for the end of its turn. If a tool call follows, it isn't said at all, and the
 * finished reply speaks for itself. English only (any other language isn't recognised). When in doubt it says yes: waiting a
 * moment harms nothing. The same as the PC's desktop/renderer/claims.js; tools/voice-stream.json holds both to the same answers.
 */
object Claims {
    // what can have been done: the irregular ones by name, the others by their -ed
    private const val ODD = """sent|set|saved|put|found|made|did|done|written|wrote|told|given|gave|got|gotten|taken|took|left|cut|paid|bought|sold|begun|began|chosen|chose|drawn|drew|kept|seen|saw|shut|built|sorted|gone|went|run|ran|read|heard|hidden|hid|sung|spoken|spoke|forgotten|undone|reset|rung|rang|caught|brought|held|lost|won|met|laid|dealt|fed|led|split|spent"""
    private const val ED = """(?!(?:need|feed|speed|proceed|succeed|exceed|indeed|bleed|seed|weed|hundred|red|bed|naked|wicked|sacred)\b)[a-z]{2,}ed"""
    private const val DONE = "(?:$ODD|$ED)"
    // of a thing ("it is …"), only what Atlas could have done to it: "it is raining" or "is planned" is just how things are
    private const val STATE = """(?:done|sent|set|saved|booked|paid|deleted|cancell?ed|created|added|removed|moved|updated|changed|scheduled|ordered|posted|uploaded|downloaded|installed|turned|switched|placed|logged|noted|remembered|renamed|finished|completed|sorted|fixed|found|recorded|submitted|published|filed|shared|copied|started|stopped|forwarded|replied|emailed|texted|bought|transferred|told|blocked|unlocked|locked|muted|snoozed|dismissed|cleared|archived|reset|printed|registered|signed|activated|enabled|disabled|connected|reserved|arranged|handled|settled|opened|closed off|taken care of|executed|delivered|complete|confirmed|approved|refunded|processed|filled)"""
    private const val BE = """(?:'s|'re| is| are| was| were|'s been|'ve been| has been| have been| had been)"""
    private const val SOFT = """(?:\s+(?:now|just|already|also|always|all|even|[a-z]+ly))*"""
    private const val I = """(?:^|[\s,;:(“"])(?:i|we)"""
    /** I've sent it, I just deleted the old one, what I found, I'm done, I can see. */
    private val ALWAYS = listOf(
        Regex("""${I}(?:'ve| have|'d| had)${SOFT}\s+(?!not\b|never\b)${DONE}\b"""),
        Regex("""${I}${SOFT}\s+(?!needed\b|wanted\b|hoped\b)${DONE}\b"""),
        Regex("""${I}'(?:m|re)${SOFT}\s+(?:done|finished)\b"""),
        Regex("""${I}(?:\s+can)?\s+(?:now\s+)?see\b"""),
    )
    /**
     * These need nothing before them, in their own part of the sentence, that makes it a wish, a plan, a condition or a no: "I'll tell you when it's
     * done", "let me see what was sent"; but "No problem, it's sent" and "The note to Bob has been sent" are claims (R34-R16).
     */
    private val UNLESS = Regex("""\b(?:can|could|will|would|should|may|might|must|shall|to (?:be|have|get|see|make|do)|let|if|unless|when|once|until|till|before|after|while|whether|not|never|no|want|need|needs|have it|have them|get it|be)\b|'ll\b|n't\b""")
    /** It's set, your reminder for six is set, that went through, the lights are off now, Done. Reminder set for six. App closed. */
    private val STATED = listOf(
        Regex("""(?:^|\s)(?:it|that|this|they|he|she|you|everything|both|all|your\b.{0,60}?|the\b.{0,60}?)${BE}${SOFT}\s+${STATE}\b"""),
        Regex("""(?:'s| has|'ve| have)${SOFT}\s+been${SOFT}\s+${DONE}\b"""),
        Regex("""(?:'s| has| have) gone\b"""),
        Regex("""\b(?:went|gone) through\b"""),
        Regex("""\b(?:has|have|got) (?:your|the|my|his|her) (?:message|e-?mail|note|text|file|invit\w+|money|payment)\b"""),
        Regex("""\bon (?:its|their|his|her) way\b"""),
        Regex("""\byou(?:'re| are)\s+(?:now\s+)?(?:long|short|flat|in|out)\b"""),
        Regex("""\byou now (?:own|hold|have)\b"""),
        Regex("""^(?:both|all|half) filled\b"""),
        Regex("""\b(?:it|that|this|everything|all of it)\s+(?:worked|succeeded)\b"""),
        Regex("""(?: is| are|'s|'re)\s+(?:now\s+)?(?:on|off)(?:\s+now)?\s*[.!,]"""),
        Regex("""^(?:all\s+)?${STATE}\b"""),
        Regex("""^(?!the\b|a\b|an\b|there\b|he\b|she\b|they\b|you\b|it\b)(?:[\p{L}\d'-]+\s+){1,5}${STATE}(?=\s*(?:[.!,]|$|(?:for|to|at|on|in|from|as)\b))"""),
        Regex("""^(?:[\p{L}\d'-]+\s+){1,3}(?:closed|made)\s*[.!]*$"""),
    )
    /** The last three are bare words, which a list may be made of. */
    private const val BARE = 3
    /**
     * Money is held to more: a sentence about a payment, a trade or an order that has any word of an outcome in it waits, whatever else it says
     * ("was not filled" is an outcome too). Waiting costs a moment; a wrong word about money may cost him money.
     */
    internal val MONEY = Regex("""\b(?:payments?|pay|paid|trades?|orders?|positions?|transfers?|transactions?|withdrawals?|deposits?|refunds?|invoices?|bills?|purchases?|buy|bought|sell|sold|stop-?\s?loss|take-?\s?profit|shares?|stocks?|contracts?|money|funds|btc|bitcoin|eth|usdt|dollars?|pounds?|naira|euros?|nq|mnq|es|mes|gc|mgc)\b|[$£€₦]\s?\d""")
    private val OUTCOME = Regex("""\b(?:is|are|was|were|now|'s|'re) (?:now )?(?:in|live|long|short|flat|through|with)\b|'s (?:now )?(?:in|live|through)\b|\b(?:went to|now own|now hold|made|executed|filled|placed|closed|opened|completed?|success\w*|succeeded|failed|rejected|declined|went through|gone through|confirmed|approved|refunded|charged|debited|credited|sent|done|gone|processed|settled|cleared|submitted|accepted|cancell?ed|triggered|bought|sold|paid|transferred|received|withdrawn|deposited|converted|swapped|liquidated|exited)\b""")
    private val WHOLE = Regex("""(?:'s| is| are| was| were| has| have| went|'ve)\s""")
    private val PART = Regex("""[,;:—–]\s*|\s-\s""")
    private val OPENER = Regex("""^(?:(?:no problem|no worries|no wahala|not to worry|don't worry|ok|okay|sure|right|alright|all right|yes|yep|great|perfect|good|good news|there|there you go|there we go|well|so|now)\b[\s,.!:—–-]*)+""")
    private val QUOTE = Regex("[’‘`´]"); private val MARKS = Regex("[*_~#>]"); private val LABEL = Regex("""^.*:\s+""")
    /** A tick, a box, a number or an arrow in front hides nothing. */
    private val HEAD = listOf(Regex("""^\s*[-•+]?\s*\[[^\]]?\]"""), Regex("""^\s*\d+[.)]\s+"""), Regex("""^[^\p{L}\p{N}$£€₦]+"""))

    /**
     * Does [sentence] say that something was done or found? [listed]: it's an item of a list, where bare words ("Saved searches", "Changed files")
     * are how a list reads; there only a whole statement ("I've saved it", "it's done") counts.
     */
    fun claims(sentence: String, listed: Boolean = false): Boolean {
        val t = sentence.lowercase().replace(QUOTE, "'").replace(MARKS, "").let { HEAD.fold(it) { x, r -> x.replaceFirst(r, "") } }.trim(); if (t.isEmpty()) return false
        if (ALWAYS.any { it.containsMatchIn(t) }) return true
        if (MONEY.containsMatchIn(t) && OUTCOME.containsMatchIn(t) && (!listed || WHOLE.containsMatchIn(t))) return true
        val rules = if (listed) STATED.dropLast(BARE) else STATED
        return listOf(t, t.replace(OPENER, ""), t.replace(LABEL, "")).any { x -> rules.any { r -> val m = r.find(x); m != null && !UNLESS.containsMatchIn(x.substring(0, m.range.last + 1).split(PART).last()) } }
    }
}
