package com.anjy.atlas

import android.app.Application

/**
 * Runs once as any Atlas process starts, before any screen or service. It only reads this device's colour theme,
 * so screens that can open on their own in a fresh process (the alarm, focus, the assist panel) are already in the
 * chosen theme, and loads the Rust core (the shared rules) off the main thread, so the first rule a screen needs is
 * already there. In Atlas's main process it also unlocks the saved secrets (AI keys, the sync code: Secrets.kt) off the
 * main thread, so the first screen that needs a key finds them already decrypted in memory. (The ":hotword" and
 * ":brain" processes never touch secrets.) Keep it this small: everything else starts where it always has.
 */
class AtlasApp : Application() {
    /** >>> erase atlas: an erase that was interrupted is finished here, before anything of Atlas's is opened (Erase.kt) <<< */
    override fun attachBaseContext(base: android.content.Context) { super.attachBaseContext(base); Erase.atStart(base) }
    override fun onCreate() {
        super.onCreate()
        RustParts.apply(this)   // before anything asks: which parts run in Rust, in every process (Hey Atlas uses the voice helpers)
        // then: a fallback while the core loads is counted too. Only here: a second process writing the same small file
        // would put its own old copy of the counts back
        if (Application.getProcessName() == packageName) RustParts.init(this)
        try { Themes.load(this) } catch (_: Throwable) { }
        Erase.afterErase(this)   // >>> erase atlas <<<
        OwnScreen.watch(this)   // Atlas's screens ignore touches Atlas's own AI makes
        if (Application.getProcessName().endsWith(":voice")) return   // (it only speaks: no rules, no secrets)
        Thread({ RustCore.warmUp() }, "atlas-core-load").apply { isDaemon = true; priority = Thread.NORM_PRIORITY - 1 }.start()
        if (Application.getProcessName() == packageName) {
            registerActivityLifecycleCallbacks(object : ActivityLifecycleCallbacks {
                override fun onActivityResumed(a: android.app.Activity) = AvatarService.cover(a, true)
                override fun onActivityPaused(a: android.app.Activity) = AvatarService.cover(a, false)
                override fun onActivityCreated(a: android.app.Activity, b: android.os.Bundle?) {}
                override fun onActivityStarted(a: android.app.Activity) {}
                override fun onActivityStopped(a: android.app.Activity) {}
                override fun onActivitySaveInstanceState(a: android.app.Activity, b: android.os.Bundle) {}
                override fun onActivityDestroyed(a: android.app.Activity) {}
            })
            Thread({
                try { Secrets.warmUp(this) } catch (_: Throwable) { }
                try { HearKept.sweep(this) } catch (_: Throwable) { }   // a kept recording older than 30 minutes goes now
                try { Voice.retagCaches(this) } catch (_: Throwable) { }   // remembered voices named by a key's fingerprint, not its last characters
                try { Trading.wake(this) } catch (_: Throwable) { }          // a stop that was still waiting when Atlas closed goes on
            }, "atlas-secrets-unlock").apply { isDaemon = true }.start()
        }
    }
}
