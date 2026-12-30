package com.anjy.atlas

/**
 * Did he ask Atlas to do something, or only to tell him something? (His money, R34-R16.) No list of ways to say "done" is ever
 * complete, so this looks at his words instead of Atlas's. For a reply to something that sends, pays, trades, orders, books,
 * posts, deletes or changes anything, nothing is said or shown early: every turn waits until it's over. Questions, prices and
 * explanations keep the early start. In doubt it's an action: waiting costs a moment, and is what Atlas always did before.
 * The same as the PC's desktop/renderer/asks.js; tools/voice-stream.json holds both to the same answers.
 */
object Asks {
    private const val VERBS = """send|resend|forward|reply|respond|text|message|email|mail|dm|call|ring|phone|invite|notify|alert|post|tweet|publish|share|upload|download|submit|comment|follow|unfollow|like|pay|repay|refund|transfer|wire|deposit|withdraw|donate|tip|charge|convert|swap|exchange|buy|purchase|sell|trade|order|bid|long|short|flatten|flat|exit|enter|close|open|scale|trim|hedge|roll|cover|reverse|fill|execute|place|book|reserve|rent|subscribe|unsubscribe|renew|join|register|sign|apply|cancel|delete|remove|erase|clear|trash|archive|empty|wipe|uninstall|install|update|upgrade|change|edit|rename|replace|move|copy|paste|save|store|add|create|make|build|set|reset|adjust|raise|lower|increase|decrease|reduce|turn|switch|enable|disable|activate|deactivate|block|unblock|mute|unmute|lock|unlock|pin|connect|disconnect|link|unlink|pair|allow|approve|accept|confirm|agree|deny|reject|decline|sync|restart|reboot|shut|start|stop|pause|resume|play|skip|run|launch|deploy|schedule|reschedule|postpone|remind|snooze|dismiss|log|record|note|remember|forget|click|press|tap|type|scroll|drag|print|do|finish|fix|put|take|get|grab|bring|give|cut|double|use|try|let|keep|leave|push|pull|merge|commit|sort|organi[sz]e|clean|handle|arrange|settle|drop|go|proceed|continue|hold|undo|redo|retry|repeat|tell|ask|have|help"""
    /** These mean too many other things to count anywhere in a sentence. */
    private val LOOSE = """do|get|go|have|help|tell|ask|give|let|use|try|like|long|short|flat|note|link|post|text|mail|sign|share|order|trade|record|log|charge|play|take|make|put|keep|leave|hold|open|close|store|start|continue|repeat|change""".split('|').toSet()
    private val ACTS = Regex("^(?:$VERBS)\\b")
    private val ANYWHERE = Regex("\\b(?:(?:" + VERBS.split('|').filter { it !in LOOSE }.joinToString("|") + ")" + """(?:e?d|ing|s)?|do (?:it|that|this|so)|make (?:it|sure)|get (?:it|me|rid)|take (?:profit|it|half)|put (?:it|a|in|on)|go (?:long|short|flat|ahead)|(?:close|open|change|start|text|post|share|trade|order|tell|ask|record|log|play|hold|leave|keep) (?:it|that|this|them|him|her|my|the|a|an|one|two|all|both|everything|[a-z]+ing)|sending|buying|selling|booking|paying|closing|cancell?ing|deleting|posting|moving|ordering)\b""")
    /** Asked politely, or in his own way: "abeg send Bob…", "bro just close it", "I want you to…". */
    private val LEAD = Regex("""^(?:(?:hey|hi|yo|ok|okay|alright|right|so|now|then|well|please|pls|kindly|just|quickly|quick|actually|also|and|but|wait|atlas|bro|bros|man|boss|guy|fam|sir|abeg|oya|biko|jare|sha|e?jo+|yes|yeah|yep|sure|go ahead(?: and)?|go and|you (?:should|can|need to|must|have to)|i (?:want|need)(?: you)? to|i(?:'d| would) like(?: you)? to|i(?:'d| would) love(?: you)? to|(?:can|could|will|would) you(?: please| just| kindly)?|help me(?: to| and)?|make you|make sure(?: you| to)?|don'?t forget to|try to|let'?s|we should|it'?s time to)\b[\s,.!:-]*)+""")
    /** Only words for him: "tell me", "explain", "what's gold at?", "write me a poem". */
    private val TELLS = Regex("""^(?:tell (?:me|us)|remind me (?:what|who|when|where|why|how)|ask me|give (?:me|us) (?:a|an|the|some|your|two|three|five|ten|more)?\s?(?:\w+\s)?(?:idea|summary|overview|example|reason|price|list|update|rundown|answer|explanation|opinion|recipe|name|tip|joke|quote|definition|news|weather|time|date|score|detail|breakdown|run-?through)|explain|describe|define|summari[sz]e|translate|compare|calculate|work out|figure out|spell|show (?:me|us)|read|check|look|search|find|google|see if|list|count|recommend|suggest|describe|analy[sz]e|review|think|guess|talk|say|sing|imagine|teach|walk me|help me (?:understand|think|decide|choose|see|learn|figure|with)|(?:write|draft|compose|generate|make up|tell)(?: me| us)? (?:a|an|some|the|two|three)\b(?!.*\b(?:to (?:the|my|a) (?:file|folder|log|desktop|calendar)|and (?:send|post|save)))|help me (?:write|draft)|do you|do i|do we|do they|do people|have (?:you|i|we|they)|let me (?:know|see|hear)|keep going|go on|continue|repeat that|say (?:it|that) again|give me (?:it|that) again)\b""")
    private val ASKS = Regex("""^(?:what|whats|who|whos|whom|whose|when|where|why|how|which|is|are|am|was|were|does|did|has|had|isn|aren|wasn|doesn|didn|don|hasn|haven|should i|should we|shall i|must i|may i|might|any|anything|do you|do i|do we|do they|does|have (?:you|i|we|they))\b""")
    /** A question that is a request all the same: "why don't you close it?", "can I get a table booked?" */
    private val ASKED = Regex("""^(?:why (?:don'?t|not)|how about|what about you|what if you|do you mind|would you mind|are you able|can|could|will|would|shall|may i|should (?:you|atlas))\b""")
    private val CHAT = Regex("""^(?:hello|hi|hey|good (?:morning|afternoon|evening|night|day)|thanks|thank you|cheers|nice|cool|wow|great|lol|haha|interesting|i (?:am|feel|think|love|hate|miss|wonder|know|don'?t know|was|had|saw|heard|like|can'?t believe)|i'?m|it'?s|that'?s|this is|there'?s|my|he|she|they|we|people|nobody|everyone)\b""")
    /** "Yes", "do it", "at six": an answer to Atlas, so it belongs to what was asked before. */
    private val YES = Regex("""^(?:yes|yeah|yep|yup|ya|sure|ok|okay|alright|do it|do that|do so|go|go ahead|go for it|please do|please|correct|exactly|confirm(?:ed)?|approved?|that one|this one|both|all of (?:it|them)|same|again|carry on|no|nope|nah)\b[\s\w,.!]{0,24}$""")
    private val QUOTE = Regex("[’‘`´]"); private val OTHER = Regex("""[^\p{L}\p{N}'.,!?;:$£€₦%\n -]"""); private val SPACE = Regex("""\s+""")
    private val PART = Regex("""[.!?;\n]+(?=\s|$)|,\s+|\s+(?:and|then|also|but|so|or)\s+""")
    private val FOLLOWS = Regex("""^(?:and|also|what about|how about|same|now|then|the|this|that|him|her|them|it)\b""")
    private val ENDS_ASKING = Regex("""[?？؟]\s*$""")

    /** Behind a question, spoken without its comma ("why is it still open close it"): money, trade and sending words count anywhere … */
    private val RISKY = Regex("""\b(?:send|text|email|forward|wire|pay|transfer|buy|sell|cancel|flatten|withdraw|deposit|refund|sending|paying|buying|selling|cancell?ing|closing|closed|cancell?ed|(?:close|order|book|message|trade|post|dm|call) (?:it|that|this|them|him|her|me|my|the|all|both|everything|one|two|\d+))\b""")
    /** … unless it asks how, whether he should, or what was; and "the last email" is a thing, not a request (R34-R19). */
    private val WONDERS = Regex("""\b(?:how (?:do|does|did|can|could|would|should|to)|did (?:i|we|you|he|she|it|they|my|the|\w+)|should (?:i|we)|what happens (?:if|when)|what does)\b""")
    private val THING = Regex("""\b(?:the|my|a|an|any|no|your|his|her|their|this|that|last|latest|next|new|first|which|what) (?:(?:last|latest|next|new|first|other|same) )?(?:email|text|transfer|refund|deposit|pay|order|trade|message|post|call)\b""")
    /** "Say yes to Bob", "write a message to Bob": words for someone else. */
    private val FOR_OTHERS = Regex("""\bsay\b.*\bto (?!me\b|us\b)\p{L}|\b(?:write|draft|compose)\b.*\b(?:message|text|email|reply|note|dm|letter)\b.*\bto (?!me\b|us\b)\p{L}""")
    /** A price, the news, a sum, the best of something: a question without a question word. */
    private val LOOKUP = Regex("""\bprices?(?: (?:now|today|right now|please))?[?.!]*$|^(?:the |any )?(?:(?:latest|today's|todays) )?news(?: today| please)?[?.!]*$|^(?:the |what's the )?best\b.*\b(?:in|for|near|around)\b""")
    private val SUM = Regex("""^\s*(?:what'?s |what is )?[$£€₦(]?\s*\d[\d.,%)]*(?:\s*(?:of|plus|minus|times|divided by|x|[-+*×/÷^])\s*[$£€₦(]?\s*\d[\d.,%)]*)+\s*[=?]*\s*$""", RegexOption.IGNORE_CASE)
    private val TRADES = Regex("""\b(?:trades?|positions?|orders?)\b""")

    /** Does [text] ask for something to be done? [before]: his message before it, for one that only follows it up. */
    fun action(text: String, before: String = ""): Boolean {
        val t = text.lowercase().replace(QUOTE, "'").replace(OTHER, " ").replace(SPACE, " ").trim(); if (t.isEmpty()) return true
        if (YES.containsMatchIn(t)) return true
        // each part by itself: "what's gold at, and buy one if it's under two thousand"
        val parts = t.split(PART).map { it.trim() }.filter { it.isNotEmpty() }
        fun acts(p: String): Boolean { val x = p.replace(LEAD, ""); return x.isNotEmpty() && ACTS.containsMatchIn(x) && !TELLS.containsMatchIn(x) && !TELLS.containsMatchIn(p) }
        val first = parts.firstOrNull() ?: t; val bare = first.replace(LEAD, "").ifEmpty { first }
        if (parts.withIndex().any { (i, p) -> (i > 0 || !ASKS.containsMatchIn(p) || LEAD.containsMatchIn(p)) && acts(p) }) return true
        if (ASKED.containsMatchIn(first) && ANYWHERE.containsMatchIn(t) && !TELLS.containsMatchIn(bare)) return true
        if ((!WONDERS.containsMatchIn(t) && RISKY.containsMatchIn(t.replace(THING, " "))) || FOR_OTHERS.containsMatchIn(t)) return true
        // "one more?", "es?", "Tunde?"
        if (before.isNotEmpty() && t.split(' ').size <= 3 && !ASKS.containsMatchIn(bare) && !TELLS.containsMatchIn(bare) && !CHAT.containsMatchIn(t) && action(before)) return true
        if (before.isNotEmpty() && t.split(' ').size <= 5 && FOLLOWS.containsMatchIn(t) && action(before)) return true
        if (listOf(first, bare).any { ASKS.containsMatchIn(it) || TELLS.containsMatchIn(it) } || ASKED.containsMatchIn(first)) return false
        if (ANYWHERE.containsMatchIn(t)) return true
        if (LOOKUP.containsMatchIn(t) || SUM.containsMatchIn(text)) return false
        if (CHAT.containsMatchIn(t) && TRADES.containsMatchIn(t)) return true   // "I'm done with this trade"
        return !(CHAT.containsMatchIn(t) || ENDS_ASKING.containsMatchIn(t))
    }

    /** Tools that only look (the PC's names, and the phone's own). Any other one, known or not, may change something. */
    private val LOOKS = Regex("""^(?:read_\w+|list_\w+|web_search|look_at_screen|whats_around|wait|trade_(?:accounts?|quote|history)|about_atlas|self_status|check_updates|calendar_events|find_contact|get_location|messages_recent|email_(?:list|read|search)|file_(?:read|search)|workspace_(?:list|read)|say)$""")
    fun changes(tool: String) = !LOOKS.containsMatchIn(tool)

    /** For the AI, with every request: what it writes before a tool call may never reach him (R34-R21). */
    const val TOOL_LINE = "What you write before a tool call in the same turn may not reach the user. Put every warning, question or result they need to know into your finished reply."
    private val RISK = Regex("""\b(?:delet|eras|remov|wip|overwrit|uninstall|trash|empt)\w*""")
    private val AHEAD = Regex("""\b(?:will|would|going to|can'?t be undone|cannot be undone|careful|warning|beware|permanent\w*|irreversible|risks?|lose|costs?|fees?|charged?)\b|'ll\b""")
    private val COMING = Regex("""\b(?:will|would|going to|can'?t|cannot)\b|'ll\b""")
    /**
     * A warning about deleting or money among the words before a tool call that he was not given ([wrote], of which [said] was), to be put under the
     * finished [reply]; "" when there is none, or the reply says it itself. Never a claim that something was done.
     */
    fun lostWarning(wrote: String, said: String, reply: String): String {
        fun has(where: String, s: String) = plain(s) in plain(where)
        val lost = Speech.sentences(wrote).filter { s -> val p = plain(s)
            (RISK.containsMatchIn(p) || Claims.MONEY.containsMatchIn(p)) && AHEAD.containsMatchIn(p) && (!Claims.claims(s) || COMING.containsMatchIn(p)) && !has(said, s) && !has(reply, s) }
        return if (lost.isEmpty()) "" else "**Before I did this:** " + lost.take(2).joinToString(" ").take(300)
    }

    private val NEUTRAL = Regex("""^(?:on it|right away|at once|one moment|just a moment|a moment|one second|just a second|give me a (?:moment|second|minute)|working on it|let me (?:check|look|see)|i'll (?:check|look|see to it|get on it|do (?:it|that)(?: now)?|have a look)|very good|certainly|of course|understood|sure|okay|ok|will do)(?:[, ]+(?:sir|please|now|for you|right away))*[.!…]+$""")
    private val PLANS = Regex("""^(?:let me|i'll|i will|i'm going to|i am going to|going to|i need to|first,? (?:let me|i'll))\b""")
    private val OPENING = Regex("""^\s*[^.!…\n]{1,40}[.!…]+(?=\s)"""); private val SIGNS = Regex("""[?？؟\n|]""")
    private fun plain(s: String) = s.lowercase().replace(QUOTE, "'").replace(Regex("[*_]"), "").trim()
    /** Of the words so far in a reply to an action: a first line that says nothing yet ("On it."), or "". */
    fun neutralStart(text: String): String = OPENING.find(text)?.value?.trim()?.takeIf { NEUTRAL.containsMatchIn(plain(it)) } ?: ""
    private val CUT = Regex(""",|\s-+\s|\s*[–—]|\s+and\b""", RegexOption.IGNORE_CASE)
    /**
     * The words before a tool call in such a reply that may be said while it runs: only what Atlas is about to do, up to the first comma, dash or "and",
     * since a result may stand behind it ("I'll send it now — Bob has it.": R34-R20).
     */
    fun planOnly(text: String): String {
        val out = mutableListOf<String>()
        for (s in Speech.sentences(text)) {
            if (SIGNS.containsMatchIn(s)) break
            if (NEUTRAL.containsMatchIn(plain(s))) { out.add(s); continue }
            val cut = CUT.find(s)?.range?.first; val part = if (cut == null) s else s.substring(0, cut).trimEnd() + "."
            if (!PLANS.containsMatchIn(plain(part)) || part.split(SPACE).size < 3 || Claims.claims(part)) break
            out.add(part); if (cut != null) break
        }
        return out.joinToString(" ")
    }
}
