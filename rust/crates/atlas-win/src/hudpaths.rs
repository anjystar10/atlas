//! # The HUD core's tick ring, as path strings
//!
//! The ring of 120 ticks around the core (desktop/renderer/hudring.js) never changes shape, only turns, so it is
//! built once here as SVG-style path commands in the core's 1000 × 1000 box and the UI just rotates it. The lit
//! sweep that follows the sound level is precomputed too: one path for each number of lit ticks per side (0..=60),
//! so the UI picks one by index instead of building strings every frame.

use std::f64::consts::TAU;
use std::fmt::Write as _;

/// The ring's radius in the 1000-unit box: hudring.js draws it at 1.62 × R, with R = 0.27 of the core.
const RING_R: f64 = 270.0 * 1.62;
/// How many ticks make the ring.
pub const TICKS: usize = 120;

fn tick_len(i: usize) -> f64 {
    let r = 270.0;
    if i.is_multiple_of(10) {
        0.09 * r
    } else if i.is_multiple_of(5) {
        0.055 * r
    } else {
        0.03 * r
    }
}

fn push_tick(out: &mut String, i: usize) {
    #[allow(clippy::cast_precision_loss)]
    let a = (i as f64 / TICKS as f64) * TAU;
    let (c, s) = (a.cos(), a.sin());
    let len = tick_len(i);
    let _ = write!(
        out,
        "M{:.1} {:.1}L{:.1} {:.1}",
        500.0 + c * RING_R,
        500.0 + s * RING_R,
        500.0 + c * (RING_R + len),
        500.0 + s * (RING_R + len)
    );
}

/// The tick ring: (every tenth tick, drawn brighter; all the others).
#[must_use]
pub fn ticks() -> (String, String) {
    let (mut major, mut minor) = (String::new(), String::new());
    for i in 0..TICKS {
        if i.is_multiple_of(10) {
            push_tick(&mut major, i);
        } else {
            push_tick(&mut minor, i);
        }
    }
    (major, minor)
}

/// For each `k` in 0..=60: the ticks lit when the sound fills `k` ticks on each side of the ring's start
/// (hudring.js: `i < L·60 || 120 − i < L·60`). Entry 0 is empty.
#[must_use]
pub fn lit_ticks() -> Vec<String> {
    (0..=TICKS / 2)
        .map(|k| {
            let mut s = String::new();
            for i in 0..TICKS {
                if i < k || TICKS - i < k {
                    push_tick(&mut s, i);
                }
            }
            s
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_ring_has_120_ticks_twelve_of_them_major() {
        let (major, minor) = ticks();
        assert_eq!(major.matches('M').count(), 12);
        assert_eq!(minor.matches('M').count(), 108);
    }

    #[test]
    fn the_lit_sweep_grows_on_both_sides() {
        let lit = lit_ticks();
        assert_eq!(lit.len(), 61);
        assert!(lit[0].is_empty());
        assert_eq!(lit[1].matches('M').count(), 1);
        assert_eq!(lit[2].matches('M').count(), 3);
        assert_eq!(lit[60].matches('M').count(), 119);
    }
}
