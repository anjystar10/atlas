//! # Smooth streaming: how much of a reply to show on this frame
//!
//! A model sends its reply in bursts: nothing for 200 ms, then 40 words at once, then a few more. Shown as they
//! arrive, the words would jump onto the page in lumps. Instead the chat keeps a little behind the words that have
//! arrived and lets them flow out at a steady pace, a few characters a frame, like a good teleprompter:
//!
//! - the speed grows with the backlog (each frame shows the share of it that [`LAG`] asks for: a steady stream is on
//!   screen about a quarter of a second after it arrives, and a sudden burst of a thousand characters within about a
//!   second), so a fast model is never held back and the text never falls far behind;
//! - it never drops below [`MIN_CPS`] characters a second, so the last words don't crawl in;
//! - a cut never splits a letter from its accent, an emoji from its skin tone, or a flag in half.
//!
//! Pure arithmetic, tested here; the chat screen runs it from a frame timer that only exists while there is text
//! still to show (and not at all when you asked for less motion or the window can't be seen).

/// About how far (in seconds) the text on screen trails the words that have arrived.
pub const LAG: f32 = 0.25;

/// The slowest the text flows, in characters a second.
pub const MIN_CPS: f32 = 120.0;

/// The frame interval the screen's timer runs at while revealing.
pub const FRAME: std::time::Duration = std::time::Duration::from_millis(16);

/// Characters that belong to the one before them: combining accents (Yorùbá's tone marks), variation selectors, the
/// zero-width joiner and what it joins, skin tones, and tag characters (subdivision flags).
fn joins_previous(c: char) -> bool {
    matches!(c,
        '\u{0300}'..='\u{036F}' | '\u{1AB0}'..='\u{1AFF}' | '\u{1DC0}'..='\u{1DFF}' | '\u{20D0}'..='\u{20FF}'
        | '\u{FE00}'..='\u{FE0F}' | '\u{200D}' | '\u{1F3FB}'..='\u{1F3FF}' | '\u{E0020}'..='\u{E007F}')
}

fn regional(c: char) -> bool {
    ('\u{1F1E6}'..='\u{1F1FF}').contains(&c)
}

/// Moves a cut at byte `at` of `text` forward until it doesn't split a character cluster.
#[must_use]
pub fn settle(text: &str, mut at: usize) -> usize {
    at = at.min(text.len());
    while !text.is_char_boundary(at) {
        at += 1;
    }
    loop {
        let mut rest = text[at..].chars();
        let Some(next) = rest.next() else { return at };
        let prev = text[..at].chars().next_back();
        let pair_open = regional(next) && text[..at].chars().rev().take_while(|&c| regional(c)).count() % 2 == 1;
        if joins_previous(next) || prev == Some('\u{200D}') || pair_open {
            at += next.len_utf8();
        } else {
            return at;
        }
    }
}

/// How many characters to add this frame, `dt` seconds after the last, with `backlog` characters waiting.
#[must_use]
pub fn chars_this_frame(backlog: usize, dt: f32) -> usize {
    if backlog == 0 {
        return 0;
    }
    #[allow(clippy::cast_precision_loss)]
    let wanted = (backlog as f32 * dt / LAG).max(MIN_CPS * dt).ceil();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = wanted.max(1.0) as usize;
    n.min(backlog)
}

/// The next cut (a byte offset into `target`) after `shown` bytes are on screen and `dt` seconds have passed.
#[must_use]
pub fn advance(target: &str, shown: usize, dt: f32) -> usize {
    let shown = settle(target, shown.min(target.len()));
    let backlog = target[shown..].chars().count();
    let n = chars_this_frame(backlog, dt);
    let at = target[shown..].char_indices().nth(n).map_or(target.len(), |(i, _)| shown + i);
    settle(target, at)
}

/// Where a cut stands when the reply's text changes under it: kept if the new text still starts with what's shown,
/// otherwise moved back to the longest common start (the brain tidied a word it had sent).
#[must_use]
pub fn rebase(old: &str, new: &str, shown: usize) -> usize {
    let shown = shown.min(old.len());
    if new.as_bytes().starts_with(&old.as_bytes()[..shown]) {
        return settle(new, shown);
    }
    let common = old.bytes().zip(new.bytes()).take_while(|(a, b)| a == b).count().min(shown);
    let mut at = common;
    while !new.is_char_boundary(at) {
        at -= 1;
    }
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_speed_grows_with_the_backlog() {
        // about 60 frames a second: a small backlog drains at the floor speed, a large one in proportion
        assert_eq!(chars_this_frame(0, 0.016), 0);
        assert_eq!(chars_this_frame(3, 0.016), 2);
        assert_eq!(chars_this_frame(1, 0.016), 1);
        assert_eq!(chars_this_frame(1000, 0.016), 64);
    }

    #[test]
    fn a_burst_is_on_screen_within_a_few_tenths_of_a_second() {
        let text = "word ".repeat(200); // 1000 characters arrive at once
        let (mut shown, mut frames) = (0, 0);
        while shown < text.len() {
            shown = advance(&text, shown, 0.016);
            frames += 1;
            assert!(frames < 200, "never finishes");
        }
        // exponential catch-up (63 % in LAG), then the tail at the floor speed: about a second in all
        assert!(frames <= 75, "{frames} frames");
    }

    #[test]
    fn a_cut_never_splits_a_cluster() {
        let yoruba = "Ẹ ṣé o"; // precomposed + combining marks in some fonts' input
        let combining = "e\u{0301}x";
        assert_eq!(settle(combining, 1), 3, "the accent goes with its letter");
        let thumbs = "👍🏾!";
        assert_eq!(settle(thumbs, 4), 8, "the skin tone goes with the thumb");
        let flag = "🇳🇬!";
        assert_eq!(settle(flag, 4), 8, "both halves of the flag");
        let family = "👩\u{200D}👧x";
        assert_eq!(settle(family, 4), 11, "a joined emoji stays whole");
        for i in 0..=yoruba.len() {
            let at = settle(yoruba, i);
            assert!(yoruba.is_char_boundary(at));
        }
    }

    #[test]
    fn a_changed_text_moves_the_cut_back_to_what_still_holds() {
        assert_eq!(rebase("Hello wor", "Hello world", 9), 9);
        assert_eq!(rebase("Hello wrold", "Hello world", 11), 7);
        assert_eq!(rebase("abc", "", 3), 0);
        assert_eq!(rebase("é", "e", 2), 0);
    }
}
