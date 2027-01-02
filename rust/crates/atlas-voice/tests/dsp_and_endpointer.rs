//! Integration tests for `atlas-voice` DSP, endpointer, pace, wake coordinator, and speech/hotword rules.
//! Mirrors `AudioFinishTest.kt`, `SpeechTest.kt`, `VoiceFixTest.kt`, `LaptopVoiceTest.kt`, and `VoiceMemoTest.kt`.

#![allow(clippy::cast_precision_loss, clippy::float_cmp)]

use std::f64::consts::PI;

use atlas_engines::{MockKeywordSpotter, MockVad};
use atlas_voice::{
    Endpointer, EndpointerConfig, FRAME_MS, FinishAmount, Heard, NATURAL_FIRST, NATURAL_REST, Pace, TAIL_SECS,
    VOICE_CACHE_RETRY_MS, VadEndpointer, VoiceCacheHit, WakeBackendChoice, WakeConfig, WakeCoordinator, WakeEvent,
    WhileWorking, apply_pcm16_le, british_male, chunks, drop_wake_leftover, encode_wav_pcm16_mono, ends_talk,
    fallback_note, fix_heard, heard_from, heard_note, hint_of, hotword_check_passes, hotword_listener_heard,
    hotword_partial_heard, iso_name, laptop_can_speak, laptop_choose_voice, laptop_language_name, manner, memo_text,
    min_voice_for, missed_names, missed_words, pace, process_f64, rate, request_start, resample_f32, sentences, speed,
    tail_fresh, teach_phrases, tts_key_problem, tts_rest_ms, voice_cache_entry, voice_cache_read, voice_cache_rev,
    voice_id, wav_data, wav_pcm16_mono, while_working,
};
use serde_json::json;

const FS: u32 = 24_000;

fn tone(freqs: &[f64], amp: f64, secs: f64, dc: f64) -> Vec<f64> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = (secs * f64::from(FS)) as usize;
    (0..n)
        .map(|i| dc + freqs.iter().map(|&f| amp * (2.0 * PI * f * i as f64 / f64::from(FS)).sin()).sum::<f64>())
        .collect()
}

fn speech_like(secs: f64) -> Vec<f64> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let n = (secs * f64::from(FS)) as usize;
    (0..n)
        .map(|i| {
            let t = i as f64 / f64::from(FS);
            if (t % 0.25) >= 0.18 {
                0.0
            } else {
                let sum: f64 =
                    (1..=30).map(|h| 0.25 / f64::from(h) * (2.0 * PI * 120.0 * f64::from(h) * t).sin()).sum();
                sum * (0.6 + 0.4 * (2.0 * PI * 3.0 * t).sin())
            }
        })
        .collect()
}

fn goertzel(x: &[f64], hz: f64) -> f64 {
    let from = x.len() / 4;
    let to = x.len() * 3 / 4;
    let w = 2.0 * PI * hz / f64::from(FS);
    let c = 2.0 * w.cos();
    let (mut s1, mut s2) = (0.0, 0.0);
    for &xi in &x[from..to] {
        let s = xi + c * s1 - s2;
        s2 = s1;
        s1 = s;
    }
    (s1 * s1 + s2 * s2 - c * s1 * s2).max(0.0).sqrt() / (to - from) as f64
}

fn rms(x: &[f64]) -> f64 {
    (x.iter().map(|&v| v * v).sum::<f64>() / x.len().max(1) as f64).sqrt()
}

fn db(r: f64) -> f64 {
    20.0 * r.log10()
}

fn run_ep(ep: &mut Endpointer, levels: &[(f32, i32)]) -> Heard {
    let mut last = Heard::Going;
    for &(level, ms) in levels {
        for _ in 0..(ms / FRAME_MS) {
            if last == Heard::Going {
                last = ep.feed(level);
            }
        }
    }
    last
}

#[test]
fn audio_finish_dsp_invariants() {
    let silence = vec![0.0; FS as usize];
    let out = process_f64(&silence, FS, FinishAmount::default());
    assert!(out.iter().all(|&v| v == 0.0));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let expected_len = FS as usize + (TAIL_SECS * f64::from(FS)) as usize;
    assert_eq!(out.len(), expected_len);

    // Presence lifted at 3.2 kHz vs 1 kHz
    let x = tone(&[1000.0, 3200.0], 0.05, 1.0, 0.0);
    let y = process_f64(&x, FS, FinishAmount::default());
    let lift = db(goertzel(&y, 3200.0) / goertzel(&y, 1000.0)) - db(goertzel(&x, 3200.0) / goertzel(&x, 1000.0));
    assert!((1.5..=4.0).contains(&lift), "3.2 kHz lift = {lift} dB");

    // Rumble and DC offset removed
    let x = tone(&[40.0, 1000.0], 0.1, 1.0, 0.1);
    let y = process_f64(&x, FS, FinishAmount::default());
    let hum = db(goertzel(&y, 40.0) / goertzel(&y, 1000.0)) - db(goertzel(&x, 40.0) / goertzel(&x, 1000.0));
    assert!(hum < -6.0, "40 Hz cut = {}", -hum);
    let mean = y[FS as usize / 2..FS as usize].iter().sum::<f64>() / (FS as usize / 2) as f64;
    assert!(mean.abs() < 0.005, "DC offset left = {mean}");

    // Same loudness & never clips
    for gain in [0.2, 1.0, 3.0] {
        let x: Vec<f64> = speech_like(2.0).into_iter().map(|v| (v * gain).clamp(-1.0, 1.0)).collect();
        let y = process_f64(&x, FS, FinishAmount::default());
        assert!(y.iter().all(|&v| v.abs() <= 0.89 + 1e-9));
        let change = db(rms(&y[..x.len()]) / rms(&x));
        if gain <= 1.0 {
            assert!(change.abs() < 1.5, "loudness change {change} dB at gain {gain}");
        } else {
            assert!(change < 0.5, "hot input change {change} dB");
        }
    }

    // Words stay on top
    let x = speech_like(1.0);
    let y = process_f64(&x, FS, FinishAmount::default());
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let tail_start = x.len() + (0.05 * f64::from(FS)) as usize;
    assert!(db(rms(&y[tail_start..]) / rms(&y[..x.len()])) < -25.0);
    let plain = process_f64(&x, FS, FinishAmount { exciter: 0.0, chorus: 0.0, room: 0.0, ..FinishAmount::default() });
    let mut xy = 0.0;
    let mut xx = 0.0;
    let mut yy = 0.0;
    for i in 0..x.len() {
        xy += plain[i] * y[i];
        xx += plain[i] * plain[i];
        yy += y[i] * y[i];
    }
    assert!(xy / (xx * yy).sqrt() > 0.95);

    // PCM16 round-trip
    let mut pcm = Vec::with_capacity(x.len() * 2);
    for &v in &x[..FS as usize / 2] {
        #[allow(clippy::cast_possible_truncation)]
        let s = (v * 32767.0) as i16;
        pcm.extend_from_slice(&s.to_le_bytes());
    }
    let processed = apply_pcm16_le(&pcm, FS, FinishAmount::default());
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let expected_bytes = pcm.len() + 2 * (TAIL_SECS * f64::from(FS)) as usize;
    assert_eq!(processed.len(), expected_bytes);
    assert!(processed.iter().any(|&b| b != 0));
}

#[test]
fn endpointer_and_pace_match_speech_test() {
    let mut ep = Endpointer::new(EndpointerConfig::default());
    assert_eq!(run_ep(&mut ep, &[(0.003, 400), (0.08, 1200), (0.003, 1500)]), Heard::Done);
    assert!(ep.speech_ms() >= 1000);

    let mut ep = Endpointer::new(EndpointerConfig::default());
    assert_eq!(run_ep(&mut ep, &[(0.003, 300), (0.08, 800), (0.003, 900), (0.08, 600)]), Heard::Going);
    assert_eq!(run_ep(&mut ep, &[(0.003, 1400)]), Heard::Done);

    let mut ep = Endpointer::new(EndpointerConfig::default());
    assert_eq!(run_ep(&mut ep, &[(0.002, 7200)]), Heard::Nothing);

    let mut ep = Endpointer::new(EndpointerConfig::default());
    assert_eq!(run_ep(&mut ep, &[(0.003, 500), (0.2, 60), (0.003, 7000)]), Heard::Nothing);

    let mut ep = Endpointer::new(EndpointerConfig::default());
    assert_eq!(run_ep(&mut ep, &[(0.02, 600), (0.15, 1000), (0.02, 1600)]), Heard::Done);

    let mut ep = Endpointer::new(EndpointerConfig::default());
    assert_eq!(run_ep(&mut ep, &[(0.003, 300), (0.08, 500), (0.003, 1500)]), Heard::Going);
    assert!(ep.pausing());
    assert_eq!(run_ep(&mut ep, &[(0.08, 1500)]), Heard::Going);
    assert_eq!(run_ep(&mut ep, &[(0.003, 1400)]), Heard::Done);
    assert_eq!(ep.pauses(), &[1500]);

    let mut ep = Endpointer::new(EndpointerConfig::default());
    assert_eq!(run_ep(&mut ep, &[(0.002, 300), (0.01, 1500), (0.002, 6000)]), Heard::Nothing);
    let mut ep_soft =
        Endpointer::new(EndpointerConfig { min_voice: min_voice_for(Some(0.03)), ..EndpointerConfig::default() });
    assert_eq!(run_ep(&mut ep_soft, &[(0.002, 300), (0.01, 1500), (0.002, 1500)]), Heard::Done);
    assert_eq!(min_voice_for(None), 0.012);
    assert_eq!(min_voice_for(Some(0.001)), 0.006);
    assert_eq!(min_voice_for(Some(0.5)), 0.012);

    // Pace learning
    assert_eq!(Pace::default().end_silence_ms(false), 1300);
    let mut p = Pace::default();
    for _ in 0..5 {
        p = p.learn(&[300, 400, 500, 1200]);
    }
    assert!(p.n >= 8);
    assert_eq!(p.p90, 1200);
    assert_eq!(p.end_silence_ms(false), 2100);
    assert_eq!(p.end_silence_ms(true), 3360);
    assert_eq!(Pace::parse(Some(&p.save())).save(), p.save());
    assert_eq!(Pace::parse(Some("junk")).n, 0);
}

#[test]
fn vad_endpointer_and_wake_coordinator() {
    let mut vep = VadEndpointer::new(EndpointerConfig::default(), MockVad::new(0.05, 640));
    for _ in 0..10 {
        assert_eq!(vep.feed_f32(&[0.001; 320]).unwrap(), Heard::Going);
    }
    for _ in 0..40 {
        assert_eq!(vep.feed_f32(&[0.2; 320]).unwrap(), Heard::Going);
    }
    let mut finished = false;
    for _ in 0..100 {
        if vep.feed_f32(&[0.001; 320]).unwrap() == Heard::Done {
            finished = true;
            break;
        }
    }
    assert!(finished);
    assert!(vep.pop_segment().unwrap().is_some());

    // Wake coordinator keeps VoskLegacy as default and enforces cooldown + bounded tail
    let cfg = WakeConfig { max_tail_ms: 500, cooldown_ms: 2_500, ..WakeConfig::default() };
    assert_eq!(cfg.backend, WakeBackendChoice::VoskLegacy);
    let mut wake = WakeCoordinator::new(cfg, MockKeywordSpotter::new("hey atlas", 0.2));
    assert_eq!(wake.feed_f32(&[0.01; 320], 16_000, 0).unwrap(), WakeEvent::None);
    assert!(matches!(wake.feed_f32(&[0.5; 320], 16_000, 100).unwrap(), WakeEvent::Detected { .. }));
    assert!(wake.is_capturing_tail());
    // Captures tail, bounded to 500 ms = 8000 samples at 16 kHz
    for _ in 0..40 {
        let _ = wake.feed_f32(&[0.1; 320], 16_000, 200).unwrap();
    }
    let tail = wake.take_tail();
    assert_eq!(tail.len(), 8_000);
    // Cooldown suppresses immediate re-trigger
    assert!(matches!(wake.feed_f32(&[0.5; 320], 16_000, 500).unwrap(), WakeEvent::SuppressedCooldown { .. }));
    // After cooldown it detects again (also exercising resampling from 48 kHz -> 16 kHz)
    let resampled = resample_f32(&[0.5; 960], 48_000, 16_000);
    assert_eq!(resampled.len(), 320);
    assert!(matches!(wake.feed_f32(&[0.5; 960], 48_000, 4_000).unwrap(), WakeEvent::Detected { .. }));
}

#[test]
fn speech_hotword_voice_fix_and_laptop_voice_rules() {
    let sure = heard_from(r#"{"text":" Set a reminder for six ","language":"english","segments":[{"start":0,"end":2.1,"avg_logprob":-0.18,"compression_ratio":1.1,"no_speech_prob":0.01}]}"#).unwrap();
    assert_eq!(sure.text, "Set a reminder for six");
    assert_eq!(sure.language.as_deref(), Some("en"));
    assert!(!sure.unsure);
    assert!(heard_from(r#"{"text":"x","segments":[{"start":0,"end":1,"avg_logprob":-1.1,"compression_ratio":1.0,"no_speech_prob":0.1}]}"#).unwrap().unsure);
    assert!(heard_from(r#"{"text":"x","segments":[{"start":0,"end":3,"avg_logprob":-0.2,"compression_ratio":3.1,"no_speech_prob":0.1}]}"#).unwrap().unsure);
    assert_eq!(
        heard_from(r#"{"text":"Bonjour","languages":[{"code":"fr"}]}"#).unwrap().language.as_deref(),
        Some("fr")
    );
    assert_eq!(iso_name(Some("Yoruba")).as_deref(), Some("yo"));
    assert_eq!(iso_name(Some("en-GB")).as_deref(), Some("en"));
    assert_eq!(iso_name(Some("ca-ES")).as_deref(), Some("ca"));
    assert_eq!(iso_name(Some("klingon")), None);

    assert_eq!(
        missed_words("Call Tunde about the Ikorodu trip.", "call tundy about the ecorodo trip"),
        vec!["Tunde", "Ikorodu"]
    );
    assert_eq!(
        missed_names(
            "Send a message to Chidinma saying I'll be late.",
            "send a message to chidi nma saying i'll be late"
        ),
        vec!["Chidinma"]
    );
    assert_eq!(teach_phrases("", &[]).len(), 5);
    assert_eq!(
        hint_of(&[vec!["Atlas".into(), "Tunde".into()], vec!["tunde".into(), "Ada".into(), " ".into()]], 50, 700),
        "Atlas, Tunde, Ada"
    );

    assert_eq!(
        sentences("Dr. Ade is at 3.5 km. Is that fine? Good!"),
        vec!["Dr. Ade is at 3.5 km.", "Is that fine?", "Good!"]
    );
    let reply = (1..=12)
        .map(|i| format!("Sentence number {i} of a fairly ordinary spoken reply from Atlas."))
        .collect::<Vec<_>>()
        .join(" ");
    let cs = chunks(&reply, NATURAL_FIRST, NATURAL_REST, NATURAL_REST);
    assert!(cs[0].len() <= NATURAL_FIRST);
    assert_eq!(cs.join(" "), reply);

    assert_eq!(fix_heard(Some("Thank you."), 300, "", None), "");
    assert_eq!(fix_heard(Some("Thank you."), 1500, "", None), "Thank you.");
    assert_eq!(fix_heard(Some("Atlas, Anjy"), 10_000, "Atlas, Anjy", None), "");
    assert_eq!(fix_heard(Some("hey at last what's the time"), 10_000, "", None), "Hey Atlas, what's the time");
    assert_eq!(fix_heard(Some("Ask Atlus to wait"), 10_000, "", None), "Ask Atlas to wait");

    assert!(ends_talk("That's all, thanks."));
    assert!(!ends_talk("That's all I know about it, what else?"));
    assert_eq!(while_working("cancel that, Atlas"), WhileWorking::Stop);
    assert_eq!(while_working("that's all, thanks"), WhileWorking::EndTalk);
    assert_eq!(while_working("don't stop until you find it"), WhileWorking::PassOn);

    assert_eq!(drop_wake_leftover("las, set a reminder for six"), "Set a reminder for six");
    assert_eq!(drop_wake_leftover("Lesson plans for Monday"), "Lesson plans for Monday");
    assert!(tail_fresh(1_000, 4_000));
    assert!(!tail_fresh(1_000, 20_000));
    assert!(british_male(Some("en-gb-x-rjs-local")));
    assert!(!british_male(Some("en-us-x-iom-local")));
    assert_eq!(
        request_start(Some(
            r#"{"result":[{"end":0.42,"start":0.1,"word":"hey"},{"end":1.05,"start":0.45,"word":"atlas"},{"end":1.4,"start":0.98,"word":"set"}]}"#
        )),
        Some(0.73)
    );
    assert_eq!(voice_id(&json!({"voice":{"name":"voices/voice_x9"}})).as_deref(), Some("voice_x9"));
    assert_eq!(speed(Some("a bit slower")), "slow");
    assert!(rate("slow") < 1.0 && rate("fast") > 1.0);
    assert_eq!(pace("fast"), "speaking briskly");
    assert!(manner(true).contains("\"sir\" now and then"));
    assert!(heard_note(Some("yo"), true).contains("\"yo\""));

    let rev = voice_cache_rev("design one", "gemini-3.8-flash-tts");
    let e = voice_cache_entry(&rev, "abc123", Some("voice_x"), 1000);
    assert_eq!(voice_cache_read(Some(&e), &rev, "abc123", 5000), VoiceCacheHit::Use("voice_x".to_owned()));
    assert_eq!(voice_cache_read(Some("abc123|voice_old"), &rev, "abc123", 5000), VoiceCacheHit::Miss);
    let ref_e = voice_cache_entry(&rev, "abc123", None, 1000);
    assert_eq!(voice_cache_read(Some(&ref_e), &rev, "abc123", 2000), VoiceCacheHit::Refused);
    assert_eq!(voice_cache_read(Some(&ref_e), &rev, "abc123", 1000 + VOICE_CACHE_RETRY_MS + 1), VoiceCacheHit::Miss);
    assert!(tts_key_problem(429) && !tts_key_problem(400));
    assert!(tts_rest_ms(429, "Quota exceeded: PerDay", None) >= 3_600_000);
    assert!(fallback_note(None, "the phone's voice").contains("key"));

    assert!(hotword_listener_heard(Some(r#"{"text":"hey atlas"}"#)));
    assert!(!hotword_listener_heard(Some(r#"{"partial":"hey atlas"}"#)));
    assert!(hotword_partial_heard(Some(r#"{"partial":"hey atlas"}"#)));
    assert!(hotword_check_passes(Some(r#"{"text":"hey atlas"}"#), false));
    assert!(!hotword_check_passes(Some(r#"{"text":"hey at las"}"#), false));
    assert!(hotword_check_passes(Some(r#"{"text":"hey at las"}"#), true));

    assert!(laptop_can_speak(Some(&json!({"caps":["tasks","voice"]}))));
    let have = vec!["laptop".to_owned(), "gemini".to_owned()];
    assert_eq!(laptop_choose_voice(&have, Some("gemini"), false), Some("laptop"));
    assert_eq!(laptop_choose_voice(&have, Some("gemini"), true), Some("gemini"));
    assert_eq!(laptop_language_name(Some("fr-FR")), "French");
    assert_eq!(laptop_language_name(Some("yo")), "English");

    let pcm = vec![1u8, 0, 2, 0, 3, 0, 4, 0];
    let wav = encode_wav_pcm16_mono(&pcm, 22_050);
    assert_eq!(wav_data(&wav), (22_050, pcm.clone()));
    assert_eq!(wav_pcm16_mono(&wav), Some((22_050, pcm)));
    assert!(wav_pcm16_mono(&[1, 2, 3, 4]).is_none());

    let report = "## Best kettles\n\nThe Russell is best.\n\n## Sources\n- https://example.com/a";
    let memo = memo_text(report, 1100);
    assert!(memo.contains("Russell is best") && !memo.contains("example.com"));

    // P5-R4: UTF-16 lengths in chunks and memo_text (Cyrillic, Yoruba, emoji)
    let ru = (0..5)
        .map(|_| "Это достаточно длинное предложение на русском языке для проверки границ.")
        .collect::<Vec<_>>()
        .join(" ");
    let ru_chunks = chunks(&ru, 140, 320, 320);
    assert_eq!(ru_chunks.len(), 2, "got {} chunks for {} UTF-16 units", ru_chunks.len(), ru.encode_utf16().count());
    assert_eq!(ru_chunks.join(" "), ru);

    let yoruba_memo = "Ẹ kú àárọ̀. Ṣé àlàáfíà ni? ".repeat(15);
    let m = memo_text(&yoruba_memo, 120);
    assert!(m.ends_with("The full report is in the chat."));
    let head = m.strip_suffix(" The full report is in the chat.").unwrap();
    assert!(head.encode_utf16().count() <= 120, "head UTF-16 len {} > 120", head.encode_utf16().count());

    // P5-R6: non-consuming Unicode word boundaries
    assert_eq!(drop_wake_leftover("Lisää muistutus"), "Lisää muistutus");
    assert_eq!(drop_wake_leftover("atlas's birthday"), "'s birthday");
    assert_eq!(fix_heard(Some("atlus atlus stop"), 10_000, "", None), "Atlas Atlas stop");
    assert_eq!(fix_heard(Some("atlus's timer"), 10_000, "", None), "Atlas's timer");
}
