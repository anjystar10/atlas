package com.anjy.atlas

/**
 * Keeps the machinery out of sight. Whatever Atlas shows, says or saves goes through here, so you never see
 * internal ids, tool calls, JSON or model tokens: only plain language (and real code only when you asked for code).
 */
object Plain {
    private val TOOLS = listOf(
        "set_reminder", "update_reminder", "remember", "forget", "read_log", "open_app", "open_link", "read_screen",
        "tap", "long_press", "type_text", "scroll", "press_key", "wait", "web_search", "read_page", "change_setting",
        "start_focus", "default_api", "tool_code", "tool_call", "function_call"
    )
    // Atlas's own ids, as tools print them: "[3f2a…]", "(3f2a…)", "(id 3f2a…)", "#3f2a…". A bare one in a sentence is kept:
    // it may be the user's own code or key, and dropping it would lose what they asked to keep. (Same as plain.js.)
    private val UUID = Regex("""\s*(?:\[\s*|\(\s*(?:id[:\s]+)?|#)[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}\b(?:\s*[\])])?""")
    private val TOKENS = Regex("""<\|[^|>]{1,40}\|>|</?s>|<think>[\s\S]*?</think>|</?(start_of_turn|end_of_turn)>""")
    private val WHAT_I_DID = Regex("""\(What I did:[^)]*\)""")
    private val FENCE = Regex("""```([a-zA-Z_]*)\n?([\s\S]*?)```""")
    // a tool call written out on a line: name( right after the name, with arguments — prose like "wait (just a sec)" stays
    private val TOOL_LINE = Regex("""^\s*(print\()?\s*(default_api\.)?(${TOOLS.joinToString("|")})\((.*=.*|\s*["'{].*|\s*\).*)$""")

    private val TOOL_OPENS = Regex("""^\s*(print\()?\s*(default_api\.)?(${TOOLS.joinToString("|")})\(""")
    /** [line], perhaps not finished yet, may turn out to be a tool call written out, which [reply] takes away. */
    internal fun opensToolCall(line: String) = TOOL_OPENS.containsMatchIn(line)

    /** True when the text is a tool call written out (a model sometimes prints one instead of making it). */
    private fun looksLikeToolCall(code: String): Boolean {
        val c = code.trim()
        if (TOOLS.any { c.contains("$it(") || c.contains("\"$it\"") }) return true
        if (c.startsWith("{") && (c.contains("\"name\"") || c.contains("\"args\"") || c.contains("\"arguments\""))) return true
        return false
    }

    /** A reply as the user sees and hears it. Real code they asked for stays; tool calls and ids go. */
    fun reply(s: String): String =
        RustCore.rule("plain.reply", RustCore.args("text" to s), { RustCore.str(it)!! }) { replyKt(s) }
    /** The Kotlin copy (the fallback, and RustCoreTest's comparison), until phase 8 of the rewrite. */
    internal fun replyKt(s: String): String {
        var t = s.replace(TOKENS, "").replace(WHAT_I_DID, "")
        t = FENCE.replace(t) { m ->
            val lang = m.groupValues[1].lowercase()
            if (lang == "tool_code" || lang == "tool_call" || looksLikeToolCall(m.groupValues[2])) "" else m.value
        }
        t = t.lines().filterNot { TOOL_LINE.matches(it) }.joinToString("\n")
        t = t.replace(UUID, "")
        // tidy what removal left behind: "Saved memory ." / doubled spaces / runs of blank lines
        t = t.replace(Regex("""[ \t]+([.,;:!?])"""), "$1").replace(Regex("""[ \t]{2,}"""), " ").replace(Regex("""\n{3,}"""), "\n\n")
        return t.trim()
    }

    /** Text worth keeping in memory: one plain sentence, never code or JSON. */
    fun memory(s: String): String =
        RustCore.rule("plain.memory", RustCore.args("text" to s), { RustCore.str(it)!! }) { memoryKt(s) }
    /** The Kotlin copy (the fallback, and RustCoreTest's comparison), until phase 8 of the rewrite. */
    internal fun memoryKt(s: String): String {
        var t = reply(s)
        if (t.trimStart().startsWith("{")) {
            // a JSON object: keep only its words
            t = Regex("\"[^\"]*\"\\s*:\\s*\"([^\"]*)\"").findAll(t).map { it.groupValues[1] }.joinToString(". ")
        }
        t = t.replace(FENCE) { it.groupValues[2] }.replace("`", "").replace(Regex("""[{}\[\]<>]"""), "")
        t = t.replace(Regex("""\s+"""), " ").trim().trim('"', '\'')
        // a capital to start, unless the first word is written its own way (iPhone, eBay, gRPC)
        return if (t.substringBefore(' ').any { it.isUpperCase() }) t else t.replaceFirstChar { it.uppercase() }
    }

    /** Is every word of [s] in what the voice says? Code and addresses aren't: it says "some code" and "a link". The PC's onscreen.js saysAll. */
    fun saysAll(s: String) = !PASSED_OVER.containsMatchIn(s)
    private val PASSED_OVER = Regex("""```|https?://|www\.|]\(""", RegexOption.IGNORE_CASE)
    /** For speaking aloud: no symbols, no code blocks, list markers turned into pauses. */
    fun spoken(s: String): String {
        // "?", "!" and "…" are what a voice makes its tune from (R35), so they get through as written: "..." became one full stop, and
        // "**Really?**" got a full stop after its question mark. Around the shared rule, which the Rust core has too.
        val t = s.replace(DOTS, "…")
        return TUNE.replace(RustCore.rule("plain.spoken", RustCore.args("text" to t), { RustCore.str(it)!! }) { spokenKt(t) }, "$1")
    }
    private val DOTS = Regex("""\.{3,}"""); private val TUNE = Regex("""([.!?…]["'”’)]*)\.(?=\s|$)""")
    /** The Kotlin copy (the fallback, and RustCoreTest's comparison), until phase 8 of the rewrite. */
    internal fun spokenKt(s: String): String {
        var t = reply(s).replace(FENCE, " There's some code on screen. ")
        // links: say the words, not the address; a bare address becomes "a link"
        t = t.replace(Regex("""!?\[([^\]]*)]\((?:[^()\s]|\([^()\s]*\))*\)"""), "$1")
        t = t.replace(Regex("""(https?://|www\.)\S+"""), "a link")
        // tables: the divider row goes; cells are read with pauses
        t = t.lines().filterNot { it.trim().matches(Regex("""\|?[\s:|-]*-{2,}[\s:|-]*\|?""")) }.joinToString("\n")
        val lines = t.lines().map { it.trim().trimStart('#', '>', ' ').trim('|', ' ').replace(Regex("""\s*\|\s*"""), ", ").replace(Regex("""^([-*•]|\d+[.)])\s+"""), "") }.filter { it.isNotBlank() }
        // each line is its own sentence: add a full stop only where there's no ending already
        t = lines.joinToString(" ") { l -> if (l.last() in ".!?…:;,") (if (l.last() == ':') l.dropLast(1) + "." else l) else "$l." }
        t = t.replace(Regex("""[*_#`~^\\]"""), "").replace(Regex("""\s*[–—]\s*"""), ", ").replace("&", " and ").replace(Regex("""(\d)\s*%"""), "$1 percent")
            .replace(Regex("""\(\s*\)"""), "").replace(Regex("""\.\s*\.+"""), ".").replace(Regex(""",\s*([.,!?])"""), "$1").replace(Regex("""\s+"""), " ")
        return t.trim()
    }
}
