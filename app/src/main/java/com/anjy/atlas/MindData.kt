package com.anjy.atlas

/**
 * What the Atlas Mind (MindView.kt) is made of, with no screen in it, so it can be tested: six clusters, and in each of
 * them only things that are really in Atlas. A cluster with nothing in it stays a single faint point: the Mind never
 * shows made-up memories or bots. The PC's copy is desktop/renderer/minddata.js.
 */
object MindData {
    /** Drawn per cluster; the count shown is always the true one. */
    const val MAX_NODES = 90
    const val BOTS = 2

    class Item(val title: String, val note: String = "")
    /** One cluster. [tab]: where "Open" goes. [angle], [depth]: where it sits around the core. */
    class Part(val id: String, val name: String, val tab: String, val color: FloatArray, val angle: Double, val depth: Double, val about: String, val none: String,
               val items: List<Item> = emptyList(), val busy: Boolean = false, val needs: Boolean = false) {
        val count get() = items.size
        fun with(items: List<Item>, busy: Boolean, needs: Boolean) = Part(id, name, tab, color, angle, depth, about, none, items, busy, needs)
    }

    /** The clusters, in the order they sit around the core. */
    val PARTS = listOf(
        Part("memories", "Memories", "log", floatArrayOf(0.62f, 0.42f, 1f), 127.0, 0.35, "What you asked Atlas to remember.", "Nothing remembered yet. Say “remember that…”."),
        Part("reminders", "Reminders", "log", floatArrayOf(1f, 0.36f, 0.62f), 49.0, -0.3, "What is coming up.", "No reminders waiting."),
        Part("bots", "Bots", "bots", floatArrayOf(0.2f, 0.86f, 1f), 7.0, 0.4, "Your team, and what it is doing.", "No bots yet."),
        Part("trading", "Trading", "me", floatArrayOf(0.22f, 1f, 0.62f), -44.0, -0.25, "The trading accounts you connected.", "No trading account connected."),
        Part("devices", "Devices", "me", floatArrayOf(0.32f, 0.5f, 1f), -124.0, 0.3, "The devices Atlas runs on.", "Only this phone."),
        Part("apps", "Apps", "me", floatArrayOf(1f, 0.52f, 0.34f), 174.0, -0.35, "Services Atlas can use for you.", "Nothing connected yet."),
    )

    class Task(val title: String?, val status: String, val at: Long? = null, val whenSaid: String = "")
    class Named(val name: String?, val note: String = "", val id: String = "")
    class Job(val state: String, val bot: String? = null, val parent: String? = null)
    /** Everything it is made from, each as Atlas keeps it. [waiting] and [running]: the job states that need the user, and that mean "at work". */
    class Src(val memories: List<String?> = emptyList(), val tasks: List<Task> = emptyList(), val openStates: Set<String> = emptySet(), val bots: List<Named> = emptyList(),
              val jobs: List<Job> = emptyList(), val waiting: Set<String> = emptySet(), val running: String = "", val accounts: List<Named> = emptyList(),
              val devices: List<Named> = emptyList(), val apps: List<Named> = emptyList(), /** The user's PC waits for their OK. */ val pcWaits: Boolean = false)

    private fun clean(s: String?) = (s ?: "").replace(Regex("\\s+"), " ").trim().take(90)
    private fun items(xs: List<Named>) = xs.map { Item(clean(it.name), it.note) }.filter { it.title.isNotEmpty() }

    fun partsFrom(src: Src = Src()): List<Part> {
        val jobs = src.jobs.filter { it.parent == null }   // a helper is part of its bot's job, not one of its own
        val needs = src.pcWaits || jobs.any { it.state in src.waiting }; val works = jobs.any { it.state == src.running }
        val items = mapOf(
            "memories" to src.memories.asReversed().map { Item(clean(it)) }.filter { it.title.isNotEmpty() },
            "reminders" to src.tasks.filter { it.status in src.openStates }.sortedBy { it.at ?: Long.MAX_VALUE }.map { Item(clean(it.title), it.whenSaid) }.filter { it.title.isNotEmpty() },
            "bots" to src.bots.map { b ->
                val mine = jobs.filter { it.bot == b.id }
                Item(clean(b.name), if (mine.any { it.state in src.waiting }) "Needs you" else if (mine.any { it.state == src.running }) "Working" else "")
            }.filter { it.title.isNotEmpty() },
            "trading" to items(src.accounts), "devices" to items(src.devices), "apps" to items(src.apps))
        return PARTS.map { it.with(items.getValue(it.id), it.id == "bots" && works, it.id == "bots" && needs) }
    }

    /** Changes only when the picture has to be built again (not when a bot starts or stops). */
    fun shapeOf(parts: List<Part>) = parts.joinToString("|") { "${it.id}:${minOf(it.count, MAX_NODES)}" }
}
