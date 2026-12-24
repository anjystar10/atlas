package com.anjy.atlas

/** Temporary, branch diag-emulator only. */
object Diag {
    val off: String by lazy { try { ProcessBuilder("getprop", "debug.atlas.off").start().inputStream.bufferedReader().readText().trim() } catch (_: Exception) { "" } }
    fun has(x: String) = x in off.split("-")
}
