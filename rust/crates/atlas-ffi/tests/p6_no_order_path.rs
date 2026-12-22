//! The shipped library can't place an order (phase 6, shadow mode): the bytes of the built `atlas_ffi` library hold
//! the trading core's read paths (so the core is in there) and no path of any order endpoint, for either exchange.
//! A path that isn't in the binary can't be requested by it: no URL to an order endpoint can be formed, because the
//! only URLs the core makes are its origin plus one of these fixed strings (see `atlas-trade/tests/no_order_path.rs`).

#![allow(missing_docs, clippy::unwrap_used)]

use std::path::PathBuf;

/// The library cargo built next to this test (`target/<profile>/`), whatever the platform calls it.
fn library() -> PathBuf {
    let exe = std::env::current_exe().unwrap();
    let deps = exe.parent().unwrap();
    let names = ["libatlas_ffi.so", "atlas_ffi.dll", "libatlas_ffi.dylib"];
    for dir in [deps.parent().unwrap(), deps] {
        for n in names {
            let p = dir.join(n);
            if p.exists() {
                return p;
            }
        }
    }
    panic!("the built atlas_ffi library wasn't found next to {}", exe.display());
}

fn find(hay: &[u8], needle: &[u8]) -> Vec<usize> {
    hay.windows(needle.len()).enumerate().filter(|(_, w)| *w == needle).map(|(i, _)| i).collect()
}

/// The path segment after `at` (letters, digits, dashes).
fn segment(hay: &[u8], at: usize) -> String {
    hay[at..].iter().take_while(|c| c.is_ascii_alphanumeric() || **c == b'-').map(|c| char::from(*c)).collect()
}

#[test]
fn the_library_holds_read_paths_and_no_order_path() {
    let lib = library();
    let bytes = std::fs::read(&lib).unwrap();
    // the trading core is linked in: its reads are there (the shadow checks Kotlin's paths against them)
    for read in ["/v5/market/tickers", "/api/Position/searchOpen", "/api/History/retrieveBars"] {
        assert!(
            !find(&bytes, read.as_bytes()).is_empty(),
            "{read} missing from {}: is atlas-trade linked?",
            lib.display()
        );
    }
    // every order-side group of endpoints may appear only with its read endings
    let allowed: [(&str, &[&str]); 4] = [
        ("/v5/order/", &["realtime", "history"]),
        ("/v5/position/", &[]),
        ("/api/Order/", &["search", "searchOpen"]),
        ("/api/Position/", &["search", "searchOpen"]),
    ];
    for (group, reads) in allowed {
        for at in find(&bytes, group.as_bytes()) {
            let rest = segment(&bytes, at + group.len());
            assert!(reads.contains(&rest.as_str()), "{group}{rest} is in {}", lib.display());
        }
    }
    for order in [
        "/v5/order/create",
        "/v5/order/cancel",
        "/v5/order/amend",
        "/api/Order/place",
        "/api/Order/cancel",
        "/api/Order/modify",
        "/api/Position/closeContract",
        "/api/Position/partialCloseContract",
    ] {
        assert!(find(&bytes, order.as_bytes()).is_empty(), "{order} is in {}", lib.display());
    }
}
