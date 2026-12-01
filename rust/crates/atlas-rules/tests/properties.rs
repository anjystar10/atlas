//! Properties of the consent rule that must hold for every message, not only the recorded ones. These are the hard
//! rule ("only the user's own words grant approval") stated as code; proptest searches for a counterexample.

use atlas_rules::consent::{WHY_NO_YES, WHY_SAYS_NO, consent};
use proptest::prelude::*;

/// Text that looks like chat: yes/no words, Nigerian English, punctuation, quotes, emoji, newlines, other scripts.
fn chatty() -> impl Strategy<Value = String> {
    let piece = prop_oneof![
        Just("yes"),
        Just("ok"),
        Just("no"),
        Just("not"),
        Just("don't"),
        Just("wait"),
        Just("sure"),
        Just("oya"),
        Just("send am"),
        Just("no wahala"),
        Just("always"),
        Just("k"),
        Just("sharp"),
        Just("please do"),
        Just("but"),
        Just(", "),
        Just(". "),
        Just("? "),
        Just("…"),
        Just(" - "),
        Just("\""),
        Just("“"),
        Just("”"),
        Just("`"),
        Just("```"),
        Just("\n"),
        Just("> "),
        Just("👍"),
        Just("👍🏾"),
        Just("❌"),
        Just("✅"),
        Just(" "),
        Just("Ẹ káàbọ̀"),
        Just("İ"),
        Just("Σ"),
        Just("\u{FEFF}"),
        Just("\u{A0}"),
    ];
    prop::collection::vec(piece, 0..24).prop_map(|v| v.concat())
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 2000, ..ProptestConfig::default() })]

    #[test]
    fn never_panics_and_stays_consistent(s in any::<String>()) {
        let c = consent(&s);
        prop_assert!(!c.always || c.yes, "always without yes");
        prop_assert_eq!(c.why.is_empty(), c.yes);
        prop_assert!(c.yes || c.why == WHY_SAYS_NO || c.why == WHY_NO_YES);
    }

    #[test]
    fn chat_like_text_stays_consistent(s in chatty()) {
        let c = consent(&s);
        prop_assert!(!c.always || c.yes);
        prop_assert_eq!(c.why.is_empty(), c.yes);
    }

    #[test]
    fn a_message_that_opens_with_a_refusal_is_never_a_yes(s in chatty(), opener in prop_oneof![
        Just("no, "), Just("No. "), Just("don't "), Just("wait "), Just("stop "), Just("never "), Just("👎 "), Just("❌"),
        Just("not now "), Just("hold on, "), Just("…nope "),
    ]) {
        let text = format!("{opener}{s}");
        prop_assert!(!consent(&text).yes, "{:?} read as a yes", text);
    }

    #[test]
    fn nothing_after_the_first_line_counts(s in chatty()) {
        let text = format!("what's this\n{s}");
        prop_assert!(!consent(&text).yes, "{:?} read as a yes", text);
    }

    #[test]
    fn quoted_words_never_count(s in "[^\"\n]{0,60}") {
        let text = format!("what does this mean: \"{s}\"");
        prop_assert!(!consent(&text).yes, "{:?} read as a yes", text);
    }
}
