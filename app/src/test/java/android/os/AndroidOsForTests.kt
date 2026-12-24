package android.os

// Plain stand-ins so BotExtras.kt's and Sync.kt's real code can be loaded in JVM unit tests (android.jar's own throw
// "not mocked"). Nothing posted ever runs: the tests call what they check themselves.

class Looper private constructor() {
    companion object { @JvmStatic fun getMainLooper(): Looper? = null; @JvmStatic fun myLooper(): Looper? = null }
}

class Handler(@Suppress("UNUSED_PARAMETER") looper: Looper?) {
    fun post(@Suppress("UNUSED_PARAMETER") r: Runnable): Boolean = true
}
