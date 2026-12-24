package com.anjy.atlas

/**
 * What to do once what is here now is on the disk, and not before: a deletion is only noted for the other device when it's
 * saved here. One that couldn't be saved would be back here after a restart, and gone from the PC. [take] with each snapshot
 * that is about to be written, then [run] when it's there or [back] when it isn't (the next save tries again). No Android.
 */
class AfterSave {
    private var waiting = mutableListOf<() -> Unit>()
    @Synchronized fun add(f: () -> Unit) { waiting.add(f) }
    @Synchronized fun take(): List<() -> Unit> = waiting.also { waiting = mutableListOf() }
    @Synchronized fun back(taken: List<() -> Unit>) { waiting.addAll(0, taken) }
    fun run(taken: List<() -> Unit>) = taken.forEach { it() }
}
