//! Audio DSP, "AI system" finish, PCM conversion, resampling, and WAV codec.
//!
//! Direct port of `AudioFinish.kt` plus `Speech.rms`, `Speech.wavData`, and `Speech.wavPcm16Mono`.
//! Zero `unsafe` code, identical arithmetic on Android, Windows, and Linux.

use std::collections::VecDeque;
use std::f64::consts::PI;

/// Room tail appended after the last word by [`process_f64`] and [`apply_pcm16_le`] (seconds).
pub const TAIL_SECS: f64 = 0.22;

/// Tuning parameters for the "AI system" voice finish (`AudioFinish.Amount`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FinishAmount {
    /// Presence EQ peak at 3.2 kHz (dB).
    pub presence_db: f64,
    /// Air high-shelf above 8 kHz (dB).
    pub air_db: f64,
    /// Boxiness dip at 300 Hz (dB).
    pub box_db: f64,
    /// Harmonic exciter blend for the upper band.
    pub exciter: f64,
    /// Faint wavering chorus delay (~7 ms).
    pub chorus: f64,
    /// Small Schroeder room wet blend.
    pub room: f64,
    /// Soft-knee compression ratio above `threshold_db`.
    pub ratio: f64,
    /// Soft-knee compression threshold (dBFS).
    pub threshold_db: f64,
}

impl Default for FinishAmount {
    fn default() -> Self {
        Self {
            presence_db: 2.5,
            air_db: 1.5,
            box_db: -1.5,
            exciter: 0.07,
            chorus: 0.10,
            room: 0.085,
            ratio: 2.5,
            threshold_db: -20.0,
        }
    }
}

/// Second-order RBJ biquad filter.
#[derive(Clone, Copy, Debug)]
pub struct Biquad {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl Biquad {
    fn make(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> Self {
        Self { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: a1 / a0, a2: a2 / a0 }
    }

    /// Second-order high-pass filter.
    pub fn high_pass(fs: f64, freq: f64, q: f64) -> Self {
        let w = 2.0 * PI * freq / fs;
        let al = w.sin() / (2.0 * q);
        let c = w.cos();
        Self::make(f64::midpoint(1.0, c), -(1.0 + c), f64::midpoint(1.0, c), 1.0 + al, -2.0 * c, 1.0 - al)
    }

    /// Second-order peaking EQ filter.
    pub fn peak(fs: f64, freq: f64, q: f64, db: f64) -> Self {
        let a = 10.0_f64.powf(db / 40.0);
        let w = 2.0 * PI * freq / fs;
        let al = w.sin() / (2.0 * q);
        let c = w.cos();
        Self::make(1.0 + al * a, -2.0 * c, 1.0 - al * a, 1.0 + al / a, -2.0 * c, 1.0 - al / a)
    }

    /// Second-order high-shelf EQ filter.
    pub fn high_shelf(fs: f64, freq: f64, db: f64) -> Self {
        let a = 10.0_f64.powf(db / 40.0);
        let w = 2.0 * PI * freq / fs;
        let c = w.cos();
        let al = w.sin() / 2.0 * 2.0_f64.sqrt();
        let sa = 2.0 * a.sqrt() * al;
        Self::make(
            a * ((a + 1.0) + (a - 1.0) * c + sa),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * c),
            a * ((a + 1.0) + (a - 1.0) * c - sa),
            (a + 1.0) - (a - 1.0) * c + sa,
            2.0 * ((a - 1.0) - (a + 1.0) * c),
            (a + 1.0) - (a - 1.0) * c - sa,
        )
    }

    /// Applies the filter to `x` and returns a new signal.
    pub fn run(&self, x: &[f64]) -> Vec<f64> {
        let mut y = vec![0.0; x.len()];
        let (mut x1, mut x2, mut y1, mut y2) = (0.0, 0.0, 0.0, 0.0);
        for (out, &xi) in y.iter_mut().zip(x.iter()) {
            let v = self.b0 * xi + self.b1 * x1 + self.b2 * x2 - self.a1 * y1 - self.a2 * y2;
            x2 = x1;
            x1 = xi;
            y2 = y1;
            y1 = v;
            *out = v;
        }
        y
    }
}

/// Applies the "AI system" finish to 16-bit little-endian mono PCM bytes (`AudioFinish.apply`).
pub fn apply_pcm16_le(pcm: &[u8], rate: u32, amount: FinishAmount) -> Vec<u8> {
    let n = pcm.len() / 2;
    let mut x = Vec::with_capacity(n);
    for i in 0..n {
        let s = i16::from_le_bytes([pcm[2 * i], pcm[2 * i + 1]]);
        x.push(f64::from(s) / 32768.0);
    }
    let y = process_f64(&x, rate, amount);
    let mut out = Vec::with_capacity(y.len() * 2);
    for sample in y {
        #[allow(clippy::cast_possible_truncation)]
        let s = (sample * 32767.0).clamp(-32768.0, 32767.0) as i16;
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

/// Applies the "AI system" finish to normalized mono `f64` samples in `[-1.0, 1.0]` (`AudioFinish.process`).
#[allow(clippy::many_single_char_names, clippy::cast_precision_loss)]
pub fn process_f64(input: &[f64], rate: u32, amount: FinishAmount) -> Vec<f64> {
    let fs = f64::from(rate.max(1));
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let tail = (TAIL_SECS * fs) as usize;
    let n = input.len();
    let mut x = vec![0.0; n + tail];
    x[..n].copy_from_slice(input);

    let in_rms = rms_f64(input, n);
    if in_rms < 1e-6 {
        return x; // silence stays silence
    }

    // 1. tone: rumble/DC out, less box, more presence and air
    let mut y = Biquad::high_pass(fs, 80.0, 0.707).run(&x);
    y = Biquad::peak(fs, 300.0, 1.0, amount.box_db).run(&y);
    y = Biquad::peak(fs, 3200.0, 0.9, amount.presence_db).run(&y);
    if 8000.0 < 0.45 * fs {
        y = Biquad::high_shelf(fs, 8000.0, amount.air_db).run(&y);
    }

    // 2. sheen: upper-band harmonics + faint wavering chorus 7 ms behind
    if amount.exciter > 0.0 {
        let mut band = Biquad::high_pass(fs, 2500.0, 0.707).run(&y);
        for s in &mut band {
            *s = (4.0 * *s).tanh() / 4.0;
        }
        let harm = Biquad::high_pass(fs, 4000.0, 0.707).run(&band);
        for (yi, &hi) in y.iter_mut().zip(harm.iter()) {
            *yi += amount.exciter * hi;
        }
    }
    if amount.chorus > 0.0 && !y.is_empty() {
        let src = y.clone();
        let base = 0.007 * fs;
        let depth = 0.00035 * fs;
        let last = src.len() - 1;
        for (i, yi) in y.iter_mut().enumerate() {
            let d = base + depth * (2.0 * PI * 0.4 * i as f64 / fs).sin();
            let p = i as f64 - d;
            if p < 0.0 {
                continue;
            }
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            let k = p as usize;
            let f = p - k as f64;
            let k1 = (k + 1).min(last);
            *yi += amount.chorus * (src[k] * (1.0 - f) + src[k1] * f);
        }
    }

    // 3. gentle soft-knee compression
    y = compress(&y, fs, amount.threshold_db, amount.ratio);

    // 4. small Schroeder room
    if amount.room > 0.0 {
        let wet = room(&y, fs);
        for (yi, &wi) in y.iter_mut().zip(wet.iter()) {
            *yi += amount.room * wi;
        }
    }

    // 5. match loudness, then look-ahead limit to -1 dBFS (0.89)
    let g = in_rms / rms_f64(&y, n).max(1e-9);
    for yi in &mut y {
        *yi *= g;
    }
    limit(&mut y, fs, 0.89);
    y
}

#[allow(clippy::cast_precision_loss)]
fn rms_f64(v: &[f64], len: usize) -> f64 {
    let take = len.min(v.len());
    if take == 0 {
        return 0.0;
    }
    let s: f64 = v[..take].iter().map(|&x| x * x).sum();
    (s / take as f64).sqrt()
}

fn compress(x: &[f64], fs: f64, threshold_db: f64, ratio: f64) -> Vec<f64> {
    let att = (-1.0 / (0.004 * fs)).exp();
    let rel = (-1.0 / (0.09 * fs)).exp();
    let knee = 6.0;
    let mut env = 0.0;
    let mut out = Vec::with_capacity(x.len());
    for &xi in x {
        let lvl = xi.abs();
        env = if lvl > env { att * env + (1.0 - att) * lvl } else { rel * env + (1.0 - rel) * lvl };
        let db = 20.0 * env.max(1e-9).log10();
        let over = db - threshold_db;
        let cut = if over <= -knee / 2.0 {
            0.0
        } else if over >= knee / 2.0 {
            over * (1.0 - 1.0 / ratio)
        } else {
            (1.0 - 1.0 / ratio) * (over + knee / 2.0).powi(2) / (2.0 * knee)
        };
        out.push(xi * 10.0_f64.powf(-cut / 20.0));
    }
    out
}

#[allow(clippy::many_single_char_names)]
fn room(x: &[f64], fs: f64) -> Vec<f64> {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let pre = (0.008 * fs) as usize;
    let comb_secs = [0.0231, 0.0267, 0.0299, 0.0323];
    let fb = 0.62;
    let damp = 0.35;
    let mut sum = vec![0.0; x.len()];
    for &cs in &comb_secs {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let d = ((cs * fs) as usize).max(1);
        let mut buf = vec![0.0; d];
        let mut idx = 0usize;
        let mut lp = 0.0;
        for (i, sum_i) in sum.iter_mut().enumerate() {
            let inp = if i >= pre { x[i - pre] } else { 0.0 };
            let o = buf[idx];
            lp = o * (1.0 - damp) + lp * damp;
            buf[idx] = inp + lp * fb;
            idx = (idx + 1) % d;
            *sum_i += o * 0.25;
        }
    }
    let mut y = sum;
    for &(ms, g) in &[(0.005, 0.5), (0.0017, 0.5)] {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let d = ((ms * fs) as usize).max(1);
        let mut buf = vec![0.0; d];
        let mut idx = 0usize;
        let mut o = vec![0.0; y.len()];
        for (oi, &yi) in o.iter_mut().zip(y.iter()) {
            let b = buf[idx];
            let v = yi + b * g;
            *oi = b - v * g;
            buf[idx] = v;
            idx = (idx + 1) % d;
        }
        y = o;
    }
    y
}

fn limit(y: &mut [f64], fs: f64, ceiling: f64) {
    let rel = (-1.0 / (0.06 * fs)).exp();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let ahead = ((0.002 * fs) as usize).max(1);
    let n = y.len();
    if n == 0 {
        return;
    }
    let need: Vec<f64> = y
        .iter()
        .map(|&s| {
            let p = s.abs();
            if p > ceiling { ceiling / p } else { 1.0 }
        })
        .collect();
    let mut min_ahead = vec![1.0; n];
    let mut dq: VecDeque<usize> = VecDeque::new();
    for i in (0..n).rev() {
        while let Some(&front) = dq.front() {
            if front > i + ahead {
                dq.pop_front();
            } else {
                break;
            }
        }
        while let Some(&back) = dq.back() {
            if need[back] >= need[i] {
                dq.pop_back();
            } else {
                break;
            }
        }
        dq.push_back(i);
        if let Some(&front) = dq.front() {
            min_ahead[i] = need[front];
        }
    }
    let mut gain = 1.0;
    for (yi, &ma) in y.iter_mut().zip(min_ahead.iter()) {
        gain = if ma < gain { ma } else { rel * gain + (1.0 - rel) * ma.min(1.0) };
        *yi = (*yi * gain).clamp(-ceiling, ceiling);
    }
}

/// Root-mean-square loudness in `[0.0, 1.0]` of 16-bit PCM samples (`Speech.rms`).
pub fn rms_i16(samples: &[i16]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f64 = samples
        .iter()
        .map(|&s| {
            let v = f64::from(s) / 32768.0;
            v * v
        })
        .sum();
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    let out = (sum / samples.len() as f64).sqrt() as f32;
    out
}

/// Root-mean-square loudness of normalized `f32` PCM samples.
pub fn rms_f32(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f64 = samples.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    let out = (sum / samples.len() as f64).sqrt() as f32;
    out
}

/// Converts 16-bit little-endian mono PCM bytes into normalized `f32` samples in `[-1.0, 1.0]`.
pub fn pcm16_le_to_f32(bytes: &[u8]) -> Vec<f32> {
    let n = bytes.len() / 2;
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let s = i16::from_le_bytes([bytes[2 * i], bytes[2 * i + 1]]);
        out.push(f32::from(s) / 32768.0);
    }
    out
}

/// Converts normalized `f32` samples in `[-1.0, 1.0]` into 16-bit little-endian mono PCM bytes.
pub fn f32_to_pcm16_le(samples: &[f32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(samples.len() * 2);
    for &s in samples {
        #[allow(clippy::cast_possible_truncation)]
        let q = (f64::from(s) * 32767.0).clamp(-32768.0, 32767.0) as i16;
        out.extend_from_slice(&q.to_le_bytes());
    }
    out
}

/// Linear-interpolation resampler for mono `f32` audio streams.
#[allow(clippy::cast_precision_loss)]
pub fn resample_f32(input: &[f32], from_rate: u32, to_rate: u32) -> Vec<f32> {
    if input.is_empty() || from_rate == 0 || to_rate == 0 || from_rate == to_rate {
        return input.to_vec();
    }
    let ratio = f64::from(from_rate) / f64::from(to_rate);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let out_len = ((input.len() as f64 / ratio).round() as usize).max(1);
    let last = input.len() - 1;
    let mut out = Vec::with_capacity(out_len);
    for i in 0..out_len {
        let pos = i as f64 * ratio;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let idx = (pos as usize).min(last);
        let frac = pos - idx as f64;
        let next = (idx + 1).min(last);
        #[allow(clippy::cast_possible_truncation)]
        let sample = (f64::from(input[idx]) * (1.0 - frac) + f64::from(input[next]) * frac) as f32;
        out.push(sample);
    }
    out
}

/// Wraps raw 16-bit little-endian mono PCM bytes in a 44-byte RIFF/WAVE header.
pub fn encode_wav_pcm16_mono(pcm: &[u8], rate: u32) -> Vec<u8> {
    let data_len = u32::try_from(pcm.len()).unwrap_or(u32::MAX);
    let riff_len = 36u32.saturating_add(data_len);
    let byte_rate = rate.saturating_mul(2);
    let mut out = Vec::with_capacity(44 + pcm.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&riff_len.to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&byte_rate.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes()); // block align
    out.extend_from_slice(&16u16.to_le_bytes()); // bits per sample
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    out.extend_from_slice(pcm);
    out
}

/// Extracts `(sample_rate, data_bytes)` from a RIFF/WAVE file, or `(24000, bytes)` for raw audio (`Speech.wavData`).
pub fn wav_data(b: &[u8]) -> (u32, Vec<u8>) {
    if !(b.len() >= 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WAVE") {
        return (24_000, b.to_vec());
    }
    let mut rate = 24_000u32;
    let mut at = 12usize;
    while at + 8 <= b.len() {
        let len = usize::try_from(le_u32(b, at + 4)).unwrap_or(0);
        if &b[at..at + 4] == b"fmt " && at + 16 <= b.len() {
            rate = le_u32(b, at + 12);
        }
        if &b[at..at + 4] == b"data" {
            let end = b.len().min(at.saturating_add(8).saturating_add(len));
            return (rate, b[at + 8..end].to_vec());
        }
        let step = 8usize.saturating_add(len).saturating_add(len & 1);
        at = at.saturating_add(step);
    }
    (rate, Vec::new())
}

/// Parses `(sample_rate, data_bytes)` only if `b` is plain 16-bit mono PCM WAV (`Speech.wavPcm16Mono`).
pub fn wav_pcm16_mono(b: &[u8]) -> Option<(u32, Vec<u8>)> {
    if !(b.len() >= 12 && &b[0..4] == b"RIFF" && &b[8..12] == b"WAVE") {
        return None;
    }
    let mut at = 12usize;
    let mut ok = false;
    while at + 8 <= b.len() {
        let len = usize::try_from(le_u32(b, at + 4)).unwrap_or(0);
        if &b[at..at + 4] == b"fmt " && at + 24 <= b.len() {
            ok = le_u16(b, at + 8) == 1 && le_u16(b, at + 10) == 1 && le_u16(b, at + 22) == 16;
        }
        if &b[at..at + 4] == b"data" {
            return if ok { Some(wav_data(b)) } else { None };
        }
        let step = 8usize.saturating_add(len).saturating_add(len & 1);
        at = at.saturating_add(step);
    }
    None
}

fn le_u16(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

fn le_u32(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}
