package com.anjy.atlas

import org.json.JSONObject

/** In the unit tests, in place of the app's own (which can't be set): a pretended Rust. Null, or an answer of null: the real one is asked. */
object RustStandIn {
    @Volatile var pretend: ((String, JSONObject) -> String?)? = null
    fun answer(rule: String, args: JSONObject): String? = pretend?.invoke(rule, args)
}
