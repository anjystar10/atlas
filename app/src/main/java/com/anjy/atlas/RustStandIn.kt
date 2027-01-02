package com.anjy.atlas

import org.json.JSONObject

/**
 * Where the unit tests put a pretended Rust ([RustCore.call]). In the app there is none and no way to put one: this answers null, always, which means
 * "ask the real one". The tests have a class of the same name in their own folder, which stands before this one there
 * (test/java/com/anjy/atlas/RustStandIn.kt). Not "only in debug builds": the APK he installs is a debug build (PC-R10).
 */
object RustStandIn {
    @Suppress("UNUSED_PARAMETER") fun answer(rule: String, args: JSONObject): String? = null
}
