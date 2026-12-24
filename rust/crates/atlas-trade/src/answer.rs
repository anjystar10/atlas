//! What a broker's error means after an order was sent: "no", or "I don't know" (R13-R10).
//!
//! Taking the second for the first invites a second real order. So only what the broker's own documentation lists as a
//! clear no counts as refused; its timeouts and faults, a code that isn't listed, and HTTP 5xx mean the order may exist.
//! The same lists as `OrderAnswer.kt` and `desktop/brokers.js` (which says what was left out and why); all three are held
//! to `tools/order-answer-fixtures.json`.

use std::ops::RangeInclusive;

/// Bybit's codes that say no (bybit-exchange.github.io/docs/v5/error, read 2026-12-24).
const BYBIT_NO: &str = "-2015 429 10001-10010 10017-10018 10024 10027-10029 30035 30133-30136 30208-30209 30228 30256 \
33004 100028 110003-110007 110009 110011-110029 110031-110034 110036-110071 110073-110078 110080 110082-110083 \
110085-110090 110092-110109 110118-110121 110123-110125 110131-110132 110134-110137 170005 170010-170011 170019 170031 \
170033-170034 170036-170037 170105 170115-170117 170121 170124 170130-170134 170136-170137 170140 170145 170148-170149 \
170151 170157 170159 170192-170194 170197-170204 170206-170207 170209-170210 170215-170224 170226-170230 170241 \
170312-170313 170341 170344 170346 170348 170355 170358-170359 170371-170372 170381-170382 170709 170810 176002-176013 \
176015-176020 176022-176031 176034-176040 176132-176139 176201 182011-182012 182021 182100-182108 182110-182112";

/// ProjectX's `PlaceOrder` codes that say no (gateway.docs.projectx.com). Not 6 (still being processed) or 7 (unknown).
const PX_NO: [i32; 8] = [1, 2, 3, 4, 5, 8, 9, 10];

fn range(word: &str) -> Option<RangeInclusive<i32>> {
    // a leading minus belongs to the number, not to a range
    let dash = word.get(1..)?.find('-').map(|i| i + 1);
    let (from, to) = dash.map_or((word, word), |i| (&word[..i], &word[i + 1..]));
    Some(from.parse().ok()?..=to.parse().ok()?)
}

/// Whether Bybit's code is a clear no.
pub fn bybit_refused(code: Option<i32>) -> bool {
    code.is_some_and(|c| BYBIT_NO.split(' ').filter_map(range).any(|r| r.contains(&c)))
}

/// Whether `ProjectX`'s code for placing an order is a clear no.
pub fn px_place_refused(code: Option<i32>) -> bool {
    code.is_some_and(|c| PX_NO.contains(&c))
}

/// A fault on the broker's side: what it did with the request can't be known, whatever the answer says.
pub fn fault(http: u16) -> bool {
    http >= 500 || http == 408
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    use serde_json::Value;

    #[test]
    fn the_codes_are_the_shared_ones() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../tools/order-answer-fixtures.json");
        let fx: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
        let codes = |k: &str| -> Vec<i32> {
            fx[k].as_array().unwrap().iter().map(|c| i32::try_from(c.as_i64().unwrap()).unwrap()).collect()
        };
        for c in codes("bybitUnsure") {
            assert!(!bybit_refused(Some(c)), "Bybit {c}");
        }
        for c in codes("bybitRefused") {
            assert!(bybit_refused(Some(c)), "Bybit {c}");
        }
        for c in codes("projectxUnsure") {
            assert!(!px_place_refused(Some(c)), "ProjectX {c}");
        }
        for c in codes("projectxRefused") {
            assert!(px_place_refused(Some(c)), "ProjectX {c}");
        }
        assert!(!bybit_refused(None) && !px_place_refused(None));
        assert!(bybit_refused(Some(-2015)));
        assert!(BYBIT_NO.split(' ').all(|w| range(w).is_some()), "every entry reads");
    }
}
