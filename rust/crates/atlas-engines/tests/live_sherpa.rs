//! End-to-end live `sherpa-onnx` engine tests (`P5-R3`).
//!
//! Marked `#[ignore]` for default workspace runs (which have no native libraries or models).
//! Executed by `.github/workflows/voice-engines.yml` after fetching SHA-256 verified `sherpa-onnx` v1.12.23
//! libraries and official model bundles into `ATLAS_SHERPA_TEST_MODELS_DIR`.

#![cfg(feature = "sherpa-onnx")]
#![allow(clippy::unwrap_used, clippy::cast_precision_loss, clippy::cast_possible_truncation, clippy::cast_sign_loss)]

use std::collections::HashSet;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use atlas_engines::{
    KwsConfig, OfflineSttConfig, OfflineSttKind, OfflineTtsConfig, VadConfig, open_keyword_spotter, open_offline_stt,
    open_offline_tts, open_vad,
};

fn read_wav_f32_mono(path: &Path) -> (u32, Vec<f32>) {
    let b = fs::read(path).unwrap();
    assert!(b.len() >= 44 && &b[0..4] == b"RIFF" && &b[8..12] == b"WAVE", "invalid wav: {}", path.display());
    let mut rate = 16_000u32;
    let mut channels = 1u16;
    let mut bits = 16u16;
    let mut at = 12usize;
    let mut data: &[u8] = &[];
    while at + 8 <= b.len() {
        let len = u32::from_le_bytes([b[at + 4], b[at + 5], b[at + 6], b[at + 7]]) as usize;
        if &b[at..at + 4] == b"fmt " && at + 24 <= b.len() {
            channels = u16::from_le_bytes([b[at + 10], b[at + 11]]);
            rate = u32::from_le_bytes([b[at + 12], b[at + 13], b[at + 14], b[at + 15]]);
            bits = u16::from_le_bytes([b[at + 22], b[at + 23]]);
        } else if &b[at..at + 4] == b"data" {
            let end = (at + 8 + len).min(b.len());
            data = &b[at + 8..end];
            break;
        }
        at += 8 + len + (len & 1);
    }
    assert_eq!(bits, 16, "expected 16-bit PCM WAV");
    let ch = usize::from(channels.max(1));
    let mut samples = Vec::with_capacity(data.len() / (2 * ch));
    for frame in data.chunks_exact(2 * ch) {
        let s = i16::from_le_bytes([frame[0], frame[1]]);
        samples.push(f32::from(s) / 32_768.0);
    }
    (rate, samples)
}

fn resample_linear(input: &[f32], from_rate: u32, to_rate: u32) -> Vec<f32> {
    if from_rate == to_rate || input.is_empty() {
        return input.to_vec();
    }
    let ratio = f64::from(from_rate) / f64::from(to_rate);
    let out_len = ((input.len() as f64) / ratio).round() as usize;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let pos = (i as f64) * ratio;
        let idx = pos.floor() as usize;
        let frac = (pos - idx as f64) as f32;
        let a = input.get(idx).copied().unwrap_or(0.0);
        let b = input.get(idx + 1).copied().unwrap_or(a);
        out.push(a + (b - a) * frac);
    }
    out
}

fn find_file(dir: &Path, contains: &str, ends_with: &str) -> PathBuf {
    let mut matches: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            let name = p.file_name().and_then(|s| s.to_str()).unwrap_or("");
            name.contains(contains) && name.ends_with(ends_with)
        })
        .collect();
    matches.sort();
    // Prefer int8 quantized file when both float and int8 exist.
    matches
        .iter()
        .find(|p| p.to_string_lossy().contains("int8"))
        .cloned()
        .or_else(|| matches.into_iter().next())
        .unwrap_or_else(|| panic!("no file matching *{contains}*{ends_with} in {}", dir.display()))
}

fn rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    (samples.iter().map(|s| s * s).sum::<f32>() / samples.len() as f32).sqrt()
}

#[test]
#[ignore = "requires prebuilt sherpa-onnx libs and ATLAS_SHERPA_TEST_MODELS_DIR; run by voice-engines CI"]
fn live_vad_stt_tts_and_kws_end_to_end() {
    assert_eq!(atlas_engines::sherpa_runtime_version(), atlas_engines::SHERPA_ONNX_VERSION);
    let models = PathBuf::from(env::var("ATLAS_SHERPA_TEST_MODELS_DIR").unwrap());
    let wav_path = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../desktop/voice-server/atlas-voice.wav"));
    let (wav_rate, wav_raw) = read_wav_f32_mono(&wav_path);
    let wav_16k = resample_linear(&wav_raw, wav_rate, 16_000);
    assert!(wav_16k.len() > 16_000, "reference wav too short");

    // 1. Silero VAD detects speech segments on atlas-voice.wav
    let vad_model = models.join("silero_vad.onnx");
    let mut vad = open_vad(&VadConfig {
        model_path: vad_model.to_string_lossy().into_owned(),
        threshold: 0.5,
        min_silence_duration: 0.5,
        min_speech_duration: 0.25,
        max_speech_duration: 30.0,
        window_size: 512,
        sample_rate: 16_000,
        num_threads: 1,
        buffer_size_in_seconds: 60.0,
        provider: "cpu".to_owned(),
    })
    .unwrap();
    for chunk in wav_16k.chunks(512) {
        vad.accept_waveform(chunk).unwrap();
    }
    vad.flush().unwrap();
    let mut seg_count = 0usize;
    let mut seg_samples = 0usize;
    while let Some(seg) = vad.pop_segment().unwrap() {
        seg_count += 1;
        seg_samples += seg.samples.len();
    }
    println!("VAD: {seg_count} segments, {seg_samples} samples");
    assert!(seg_count >= 1 && seg_samples > 8_000, "VAD found no speech");

    // 2. Whisper-tiny offline STT transcribes atlas-voice.wav accurately
    let whisper_dir = models.join("whisper");
    let mut stt = open_offline_stt(&OfflineSttConfig {
        kind: OfflineSttKind::Whisper,
        encoder_path: find_file(&whisper_dir, "encoder", ".onnx").to_string_lossy().into_owned(),
        decoder_path: find_file(&whisper_dir, "decoder", ".onnx").to_string_lossy().into_owned(),
        preprocessor_path: String::new(),
        uncached_decoder_path: String::new(),
        tokens_path: find_file(&whisper_dir, "tokens", ".txt").to_string_lossy().into_owned(),
        language: "en".to_owned(),
        provider: "cpu".to_owned(),
        num_threads: 2,
        sample_rate: 16_000,
        feature_dim: 80,
    })
    .unwrap();
    let tx = stt.transcribe(&wav_16k, 16_000).unwrap();
    println!("STT: {:?}", tx.text);
    let low = tx.text.to_lowercase();
    assert!(low.contains("evening") && low.contains("thursday"), "unexpected transcript: {:?}", tx.text);

    // 3. Offline TTS (Piper VITS) produces intelligible speech verified via Whisper-tiny STT round-trip
    let tts_dir = models.join("tts");
    let mut tts = open_offline_tts(&OfflineTtsConfig {
        model_path: find_file(&tts_dir, "", ".onnx").to_string_lossy().into_owned(),
        tokens_path: tts_dir.join("tokens.txt").to_string_lossy().into_owned(),
        data_dir: tts_dir.join("espeak-ng-data").to_string_lossy().into_owned(),
        lexicon_path: String::new(),
        provider: "cpu".to_owned(),
        num_threads: 2,
        // no random variation: the same speech every run (with it, "Good morning Atlas" was once heard as "Morning Apples")
        noise_scale: 0.0,
        noise_scale_w: 0.0,
        length_scale: 1.0,
    })
    .unwrap();
    let synth = tts.synthesize("Good morning. Your meeting has moved to Thursday afternoon.", 0, 1.0).unwrap();
    let synth_rms = rms(&synth.samples);
    println!("TTS: {} samples @ {} Hz, rms={synth_rms:.4}", synth.samples.len(), synth.sample_rate);
    assert!(synth.sample_rate > 0 && synth.samples.len() > 2_000 && synth_rms > 0.01);
    let tts_16k = resample_linear(&synth.samples, synth.sample_rate, 16_000);
    let tts_tx = stt.transcribe(&tts_16k, 16_000).unwrap();
    println!("TTS->STT: {:?}", tts_tx.text);
    let back = tts_tx.text.to_lowercase();
    for word in ["morning", "meeting", "moved", "thursday", "afternoon"] {
        assert!(back.contains(word), "{word:?} is missing from the TTS round-trip transcript: {:?}", tts_tx.text);
    }

    // 4. KWS binding smoke check on official human speech clip (test_wavs/0.wav) + negative (atlas-voice.wav).
    // Note (P5-R7): "LIGHT UP" only verifies the Rust/C FFI wrapper deterministically; it does NOT prove Atlas's
    // "Hey Atlas" wake phrase works. See Step 5 below and docs/rewrite/phase-5.md.
    let kws_dir = models.join("kws");
    let kw_file = kws_dir.join("test_wavs/test_keywords.txt");
    println!("KWS line: {}", fs::read_to_string(&kw_file).unwrap().lines().next().unwrap_or("").trim());
    let mut kws = open_keyword_spotter(&KwsConfig {
        encoder_path: find_file(&kws_dir, "encoder", ".onnx").to_string_lossy().into_owned(),
        decoder_path: find_file(&kws_dir, "decoder", ".onnx").to_string_lossy().into_owned(),
        joiner_path: find_file(&kws_dir, "joiner", ".onnx").to_string_lossy().into_owned(),
        tokens_path: kws_dir.join("tokens.txt").to_string_lossy().into_owned(),
        keywords_file: kw_file.to_string_lossy().into_owned(),
        provider: "cpu".to_owned(),
        num_threads: 2,
        sample_rate: 16_000,
        feature_dim: 80,
        keywords_score: 1.0,
        keywords_threshold: 0.25,
        num_trailing_blanks: 1,
    })
    .unwrap();

    let (pos_rate, pos_raw) = read_wav_f32_mono(&kws_dir.join("test_wavs/0.wav"));
    let mut pos_clip = resample_linear(&pos_raw, pos_rate, 16_000);
    pos_clip.extend(vec![0.0f32; 16_000]);
    let mut hit = None;
    for chunk in pos_clip.chunks(1_600) {
        if let Some(h) = kws.feed_pcm_f32(chunk, 16_000).unwrap() {
            hit = Some(h);
            break;
        }
    }
    println!("KWS positive hit: {hit:?}");
    let hit = hit.expect("KWS failed to detect 'LIGHT UP' in test_wavs/0.wav");
    assert!(hit.keyword.to_lowercase().contains("light up"), "unexpected keyword: {}", hit.keyword);

    kws.reset().unwrap();
    let mut neg_hit = None;
    for chunk in wav_16k.chunks(1_600) {
        if let Some(h) = kws.feed_pcm_f32(chunk, 16_000).unwrap() {
            neg_hit = Some(h);
            break;
        }
    }
    println!("KWS negative hit: {neg_hit:?}");
    assert!(neg_hit.is_none(), "KWS falsely triggered on atlas-voice.wav: {neg_hit:?}");

    // 5. Non-blocking "Hey Atlas" wake-phrase measurement (P5-R7): reports hits out of 5 varied Piper clips
    // without failing the job. `tools/hotword_eval` on real human recordings stays the gate for replacing Vosk.
    let tokens_raw = fs::read_to_string(kws_dir.join("tokens.txt")).unwrap();
    let vocab: HashSet<&str> = tokens_raw.lines().filter_map(|l| l.split_whitespace().next()).collect();
    let tokenize_word = |word: &str| -> Vec<String> {
        let w = format!("\u{2581}{}", word.to_uppercase());
        let chars: Vec<char> = w.chars().collect();
        let mut out = Vec::new();
        let mut i = 0;
        while i < chars.len() {
            let mut best: Option<(usize, String)> = None;
            for j in (i + 1..=chars.len()).rev() {
                let cand: String = chars[i..j].iter().collect();
                if vocab.contains(cand.as_str()) {
                    best = Some((j, cand));
                    break;
                }
            }
            let (next_i, tok) = best.unwrap_or_else(|| panic!("cannot tokenize {:?} in tokens.txt", &chars[i..]));
            out.push(tok);
            i = next_i;
        }
        out
    };
    let mut hey_tokens = tokenize_word("HEY");
    hey_tokens.extend(tokenize_word("ATLAS"));
    let hey_kw_line = format!("{} @hey_atlas\n", hey_tokens.join(" "));
    let hey_kw_file = kws_dir.join("hey_atlas_keywords.txt");
    fs::write(&hey_kw_file, &hey_kw_line).unwrap();

    let mut hey_kws = open_keyword_spotter(&KwsConfig {
        encoder_path: find_file(&kws_dir, "encoder", ".onnx").to_string_lossy().into_owned(),
        decoder_path: find_file(&kws_dir, "decoder", ".onnx").to_string_lossy().into_owned(),
        joiner_path: find_file(&kws_dir, "joiner", ".onnx").to_string_lossy().into_owned(),
        tokens_path: kws_dir.join("tokens.txt").to_string_lossy().into_owned(),
        keywords_file: hey_kw_file.to_string_lossy().into_owned(),
        provider: "cpu".to_owned(),
        num_threads: 2,
        sample_rate: 16_000,
        feature_dim: 80,
        keywords_score: 1.5,
        keywords_threshold: 0.25,
        num_trailing_blanks: 1,
    })
    .unwrap();

    let speeds = [0.85f32, 0.92, 1.0, 1.08, 1.15];
    let mut hits = 0usize;
    let mut per_speed = Vec::with_capacity(speeds.len());
    for speed in speeds {
        let clip_tts = tts.synthesize("Hey Atlas", 0, speed).unwrap();
        let mut clip = vec![0.0f32; 8_000];
        clip.extend(resample_linear(&clip_tts.samples, clip_tts.sample_rate, 16_000));
        clip.extend(vec![0.0f32; 16_000]);
        let mut found = false;
        for chunk in clip.chunks(1_600) {
            if hey_kws.feed_pcm_f32(chunk, 16_000).unwrap().is_some() {
                found = true;
                break;
            }
        }
        hey_kws.reset().unwrap();
        if found {
            hits += 1;
        }
        per_speed.push(format!("{speed:.2}:{}", if found { "hit" } else { "miss" }));
    }
    println!(
        "KWS hey_atlas (non-blocking, Piper speeds 0.85..1.15): {hits}/{} hits [{}]",
        speeds.len(),
        per_speed.join(", ")
    );
}
