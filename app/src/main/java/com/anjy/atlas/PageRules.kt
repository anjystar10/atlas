package com.anjy.atlas

import org.json.JSONObject

/**
 * What a step on a website sends, as he is shown it: asked of Rust (rust/crates/atlas-rules/src/page.rs), the one source for the phone and the PC. There is no
 * copy of it here: when Rust can't answer, the request says that it isn't sure, and then a yes in the chat doesn't count. The cases: tools/yes-fixtures.json, "page".
 */
object PageRules {
    /** Begins a request that can't be vouched for. */
    const val NOT_SURE = "Atlas can't show all that will be sent: it doesn't know for sure what it typed here."
    fun typed(record: JSONObject, field: JSONObject): JSONObject? = RustCore.only("page.typed", RustCore.args("record" to record, "field" to field), { RustCore.obj(it)?.takeIf { o -> o.has("fields") } }) { null }
    fun sends(record: JSONObject?, earlier: Boolean, press: String, page: String, link: String = "", pay: Boolean? = null): String =
        RustCore.only("page.sends", RustCore.args("record" to record, "earlier" to earlier, "press" to press, "page" to page, "link" to link, "pay" to pay), { RustCore.str(it)!! }) { NOT_SURE }
    fun hidden(field: JSONObject): Boolean = RustCore.only("page.hidden", RustCore.args("field" to field), { RustCore.bool(it) }) { true }
    fun fieldScript(id: String?): String? = RustCore.only("page.fieldScript", RustCore.args("id" to id), { RustCore.str(it) }) { null }
}
