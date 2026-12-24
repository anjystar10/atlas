package com.anjy.atlas

/**
 * What a broker's error means after an order was sent: "no", or "I don't know" (R13-R10). Taking the second for the first
 * invites a second real order. So only what the broker's own documentation lists as a clear no counts as refused; its
 * timeouts and faults, a code that isn't listed, and HTTP 5xx mean the order may exist: Trading.send counts it and says
 * "Not sure it went through". Same as desktop/brokers.js (which says what was left out and why); both are held to
 * tools/order-answer-fixtures.json. Pure: no Android, no network.
 */
object OrderAnswer {
    /** Bybit's codes that say no, from bybit-exchange.github.io/docs/v5/error (read 2026-12-24). */
    private val BYBIT_NO: List<IntRange> = ("-2015 429 10001-10010 10017-10018 10024 10027-10029 30035 30133-30136 30208-30209 30228 30256 33004 100028 110003-110007 " +
        "110009 110011-110029 110031-110034 110036-110071 110073-110078 110080 110082-110083 110085-110090 110092-110109 110118-110121 110123-110125 " +
        "110131-110132 110134-110137 170005 170010-170011 170019 170031 170033-170034 170036-170037 170105 170115-170117 170121 170124 " +
        "170130-170134 170136-170137 170140 170145 170148-170149 170151 170157 170159 170192-170194 170197-170204 170206-170207 " +
        "170209-170210 170215-170224 170226-170230 170241 170312-170313 170341 170344 170346 170348 170355 170358-170359 170371-170372 " +
        "170381-170382 170709 170810 176002-176013 176015-176020 176022-176031 176034-176040 176132-176139 176201 182011-182012 182021 " +
        "182100-182108 182110-182112")
        .split(" ").map { r -> val m = Regex("(-?\\d+)(?:-(\\d+))?").matchEntire(r)!!; m.groupValues[1].toInt()..m.groupValues[2].ifEmpty { m.groupValues[1] }.toInt() }
    fun bybitRefused(code: Int?): Boolean = code != null && BYBIT_NO.any { code in it }

    /** ProjectX's PlaceOrder codes that say no (gateway.docs.projectx.com). Not 6 (still being processed) or 7 (unknown). For closing a position none are documented. */
    private val PX_NO = setOf(1, 2, 3, 4, 5, 8, 9, 10)
    private const val PX_PLACE = "/api/Order/place"
    private const val PX_CLOSE = "/api/Position/closeContract"
    /** The ProjectX calls that trade. */
    fun pxSends(path: String) = path == PX_PLACE || path == PX_CLOSE
    fun pxRefused(path: String, code: Int?): Boolean = if (path == PX_PLACE) code != null && code in PX_NO else path != PX_CLOSE

    /** A fault on the broker's side: what it did with the request can't be known, whatever the answer says. */
    fun fault(http: Int) = http >= 500 || http == 408
}
