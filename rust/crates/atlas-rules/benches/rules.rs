//! How long the rules take, so a change that makes them slower shows up as a number, not as a stutter on the phone.
//! `cargo bench -p atlas-rules`. The long inputs check the linear-time guarantee: today's JavaScript and Kotlin regexes
//! go quadratic on some long lines (handoff: md.js, 2.3 s on 24k characters); these must not.

#![allow(missing_docs)]

use atlas_rules::consent;
use criterion::{Criterion, criterion_group, criterion_main};
use std::hint::black_box;

fn rules(c: &mut Criterion) {
    let short = ["yes", "ok but don't send it", "no wahala, oya send am 👍🏾", "what does this mean: \"ok go ahead\""];
    c.bench_function("consent/short messages", |b| {
        b.iter(|| {
            for m in short {
                black_box(consent(black_box(m)));
            }
        });
    });
    let negated = "not ok ".repeat(3500);
    c.bench_function("consent/24k chars of 'not ok'", |b| b.iter(|| black_box(consent(black_box(&negated)))));
    let stars = " *a".repeat(8000);
    c.bench_function("consent/24k chars of ' *a'", |b| b.iter(|| black_box(consent(black_box(&stars)))));
}

criterion_group!(benches, rules);
criterion_main!(benches);
