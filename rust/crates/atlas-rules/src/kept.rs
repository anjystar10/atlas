//! # When a copy was kept
//!
//! Before Atlas replaces reminders, memories, Log and settings it couldn't use, or that a newer file lacks, it keeps a copy. The
//! copies carry a time in their names (`atlas-state.json.<ms>`, `atlas-state.store-<ms>.json`, `atlas-state.unreadable-<ms>.json`),
//! and that time decides two things: which copy "Put Back What Was Kept" offers, and whether he was already told about it ("told"
//! is the newest one he knows of).
//!
//! A clock can't promise that order. It can be set back, and two copies can be made in the same millisecond: then the newest copy
//! looked old and nobody told him, or it took the name of one that was there and replaced it. So a new copy's time is the clock's,
//! or one more than the newest copy's, whichever is later. The store (`atlas-core`) and the phone's `Store.kt` both ask here.

/// Later than this (about the year 287,000) is no time a clock gave.
const LATEST: i64 = 9_000_000_000_000_000;

/// The time in a copy's name; None for any other file.
pub fn time_of(name: &str) -> Option<i64> {
    let rest = name.strip_prefix("atlas-state.")?;
    let digits = rest.strip_prefix("json.").or_else(|| {
        let rest = rest.strip_suffix(".json")?;
        rest.strip_prefix("store-").or_else(|| rest.strip_prefix("unreadable-"))
    })?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok().filter(|t| *t < LATEST)
}

/// The time for a new copy's name: `now`, but always later than every copy in `names`.
pub fn time<S: AsRef<str>>(names: impl IntoIterator<Item = S>, now: i64) -> i64 {
    names.into_iter().filter_map(|n| time_of(n.as_ref())).max().map_or(now, |newest| now.max(newest + 1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_copy_is_always_the_newest() {
        let none: [&str; 0] = [];
        assert_eq!(time(none, 50), 50);
        let names = ["atlas-state.json.70", "atlas-state.store-90.json", "atlas-state.unreadable-80.json"];
        assert_eq!(time(names, 100), 100, "the clock, as long as it is later");
        assert_eq!(time(names, 90), 91, "the same millisecond");
        assert_eq!(time(names, 10), 91, "a clock that was set back");
        assert_eq!(time(["atlas-state.json.95"], 10), 96, "whatever kind the newest is");
    }

    #[test]
    fn other_files_say_nothing_about_the_time() {
        for n in [
            "atlas-state.json",
            "atlas-state.json.tmp",
            "atlas-state.json.",
            "atlas-state.json.+5",
            "atlas-state.store-7.json.tmp",
            "atlas-state.store-.json",
            "atlas-state.store-99999999999999999999.json",
            "atlas-state.store-9000000000000000.json",
            "trading.json.99",
            "atlas.db.99",
            "",
        ] {
            assert_eq!(time_of(n), None, "{n}");
        }
    }
}
