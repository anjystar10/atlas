//! Adaptive endpointer, learned speaking pace, and optional Silero-VAD fusion.
//!
//! Direct port of `Speech.Endpointer`, `Speech.Pace`, and `Speech.minVoiceFor`.

use atlas_engines::{EngineError, SpeechSegment, VadEngine};

use crate::dsp::{pcm16_le_to_f32, rms_f32, rms_i16};

/// Duration of one audio analysis frame (ms).
pub const FRAME_MS: i32 = 20;

/// Verdict returned by [`Endpointer::feed`] after each 20 ms frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heard {
    /// Still listening.
    Going,
    /// Speech started and finished cleanly (or hit max length after speech).
    Done,
    /// Timed out with no speech detected.
    Nothing,
}

/// Configuration for [`Endpointer`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EndpointerConfig {
    /// Trailing silence (ms) that ends a normal utterance.
    pub end_silence_ms: i32,
    /// Maximum wait (ms) before giving up when no speech occurs.
    pub no_speech_ms: i32,
    /// Hard upper bound (ms) for a single utterance.
    pub max_ms: i32,
    /// Lowest RMS threshold considered voice (lowered for soft speakers).
    pub min_voice: f32,
}

impl Default for EndpointerConfig {
    fn default() -> Self {
        Self { end_silence_ms: 1300, no_speech_ms: 7000, max_ms: 60_000, min_voice: 0.012 }
    }
}

/// Adaptive frame-by-frame end-of-speech detector (`Speech.Endpointer`).
#[derive(Clone, Debug)]
pub struct Endpointer {
    cfg: EndpointerConfig,
    frames: i32,
    floor: f32,
    recent: u8,
    speaking: bool,
    speech_ms: i32,
    start_frame: i32,
    quiet_ms: i32,
    run_ms: i32,
    last_run_ms: i32,
    pauses: Vec<i32>,
    voice_level: f32,
    voiced_frames: i32,
    pausing: bool,
}

impl Endpointer {
    /// Creates a new endpointer with `cfg`.
    pub fn new(cfg: EndpointerConfig) -> Self {
        Self {
            cfg,
            frames: 0,
            floor: -1.0,
            recent: 0,
            speaking: false,
            speech_ms: 0,
            start_frame: -1,
            quiet_ms: 0,
            run_ms: 0,
            last_run_ms: 0,
            pauses: Vec::new(),
            voice_level: 0.0,
            voiced_frames: 0,
            pausing: false,
        }
    }

    /// Loudness threshold above which a frame counts as voice.
    pub fn threshold(&self) -> f32 {
        let base = if self.floor < 0.0 { 0.004 } else { self.floor };
        (base * 3.0).max(self.cfg.min_voice)
    }

    /// Trailing silence (ms) needed to finish right now (longer after short false starts / stammers).
    pub fn need_ms(&self) -> i32 {
        if self.speech_ms < 700 || ((1..350).contains(&self.last_run_ms) && self.speech_ms < 2500) {
            self.cfg.end_silence_ms * 3 / 2
        } else {
            self.cfg.end_silence_ms
        }
    }

    /// True once steady speech has begun.
    pub fn speaking(&self) -> bool {
        self.speaking
    }

    /// Accumulated voiced speech duration (ms).
    pub fn speech_ms(&self) -> i32 {
        self.speech_ms
    }

    /// Zero-based frame index where speech started (`-1` before any).
    pub fn start_frame(&self) -> i32 {
        self.start_frame
    }

    /// True while pausing long enough for a "Still listening…" cue, but not long enough to end.
    pub fn pausing(&self) -> bool {
        self.pausing
    }

    /// Mean RMS of voiced frames heard so far.
    pub fn voice_level(&self) -> f32 {
        self.voice_level
    }

    /// Internal pauses (ms, >= 200 ms) between voiced runs.
    pub fn pauses(&self) -> &[i32] {
        &self.pauses
    }

    /// Feeds one 20 ms frame's RMS loudness (`0.0..=1.0`).
    pub fn feed(&mut self, rms: f32) -> Heard {
        self.frames += 1;
        if self.floor < 0.0 {
            self.floor = rms.min(0.02);
        }
        let loud = rms > self.threshold();
        if !loud {
            let alpha = if rms < self.floor { 0.2 } else { 0.02 };
            self.floor += (rms - self.floor) * alpha;
        } else if !self.speaking && self.frames > 150 && self.speech_ms == 0 {
            // steady drone that never became speech is the room
            self.floor += (rms.min(0.05) - self.floor) * 0.01;
        }
        self.recent = (self.recent << 1) | u8::from(loud);
        let steady = self.recent.count_ones() >= 5;
        if loud {
            if self.speaking && self.quiet_ms >= 200 {
                self.pauses.push(self.quiet_ms);
            }
            if self.quiet_ms >= 200 {
                self.run_ms = 0;
            }
            self.quiet_ms = 0;
            self.run_ms += FRAME_MS;
        } else {
            if self.quiet_ms == 0 && self.run_ms > 0 {
                self.last_run_ms = self.run_ms;
            }
            self.quiet_ms += FRAME_MS;
        }
        if !self.speaking && steady {
            self.speaking = true;
            if self.start_frame < 0 {
                self.start_frame = (self.frames - 8).max(0);
            }
        }
        if self.speaking && loud {
            self.speech_ms += FRAME_MS;
            self.voiced_frames += 1;
            #[allow(clippy::cast_precision_loss)]
            let vf = self.voiced_frames as f32;
            self.voice_level += (rms - self.voice_level) / vf;
        }
        let need = self.need_ms();
        self.pausing = self.speaking && self.speech_ms >= 200 && self.quiet_ms >= 700 && self.quiet_ms < need;
        let ms = self.frames * FRAME_MS;
        if ms >= self.cfg.max_ms {
            if self.speech_ms > 0 { Heard::Done } else { Heard::Nothing }
        } else if self.speaking && self.speech_ms >= 200 && self.quiet_ms >= need {
            Heard::Done
        } else if self.speaking && self.speech_ms < 200 && self.quiet_ms >= self.cfg.end_silence_ms {
            // click, not a voice
            self.speaking = false;
            self.speech_ms = 0;
            self.start_frame = -1;
            self.pauses.clear();
            Heard::Going
        } else if !self.speaking && self.speech_ms == 0 && ms >= self.cfg.no_speech_ms {
            Heard::Nothing
        } else {
            Heard::Going
        }
    }

    /// Feeds one 20 ms 16-bit PCM frame.
    pub fn feed_pcm16_frame(&mut self, samples: &[i16]) -> Heard {
        self.feed(rms_i16(samples))
    }
}

/// Combines [`Endpointer`] with an optional [`VadEngine`] (e.g. Silero VAD through `atlas-engines`).
pub struct VadEndpointer<V: VadEngine> {
    endpointer: Endpointer,
    vad: V,
}

impl<V: VadEngine> VadEndpointer<V> {
    /// Creates a new VAD-assisted endpointer.
    pub fn new(cfg: EndpointerConfig, vad: V) -> Self {
        Self { endpointer: Endpointer::new(cfg), vad }
    }

    /// Feeds one 20 ms normalized `f32` audio frame through both VAD and the adaptive endpointer.
    pub fn feed_f32(&mut self, frame: &[f32]) -> Result<Heard, EngineError> {
        self.vad.accept_waveform(frame)?;
        let energy = rms_f32(frame);
        // When Silero/mock VAD hears speech, ensure the frame passes the endpointer threshold;
        // when it hears non-speech noise below extreme loudness, damp the level gently.
        let effective = if self.vad.is_speech_detected() {
            energy.max(self.endpointer.threshold() + 0.001)
        } else {
            energy.min(self.endpointer.threshold() * 0.5)
        };
        let verdict = self.endpointer.feed(effective);
        if verdict == Heard::Done {
            self.vad.flush()?;
        }
        Ok(verdict)
    }

    /// Feeds one 20 ms 16-bit little-endian PCM byte frame.
    pub fn feed_pcm16_le(&mut self, bytes: &[u8]) -> Result<Heard, EngineError> {
        self.feed_f32(&pcm16_le_to_f32(bytes))
    }

    /// Pops the next completed speech segment emitted by the VAD.
    pub fn pop_segment(&mut self) -> Result<Option<SpeechSegment>, EngineError> {
        self.vad.pop_segment()
    }

    /// Access to the underlying adaptive endpointer state.
    pub fn endpointer(&self) -> &Endpointer {
        &self.endpointer
    }

    /// Resets both endpointer and VAD.
    pub fn reset(&mut self, cfg: EndpointerConfig) -> Result<(), EngineError> {
        self.endpointer = Endpointer::new(cfg);
        self.vad.reset()
    }
}

/// Computes the lowest voice threshold for a speaker with mean RMS `level` (`Speech.minVoiceFor`).
pub fn min_voice_for(level: Option<f32>) -> f32 {
    match level {
        Some(l) if l > 0.0 => (l / 4.0).clamp(0.006, 0.012),
        _ => 0.012,
    }
}

/// Learned mid-sentence pause distribution (`Speech.Pace`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pace {
    /// 90th-percentile internal pause (ms).
    pub p90: i32,
    /// Number of pauses learned from.
    pub n: i32,
}

impl Pace {
    /// Recommended trailing silence (ms) before ending a turn.
    pub fn end_silence_ms(self, patient: bool) -> i32 {
        let base = if self.n < 8 { 1300 } else { (self.p90 * 3 / 2 + 300).clamp(1100, 2800) };
        if patient { (base * 8 / 5).clamp(2200, 4500) } else { base }
    }

    /// Blends one turn's internal pauses into a new [`Pace`].
    #[must_use]
    #[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
    pub fn learn(self, turn: &[i32]) -> Self {
        let mut ps: Vec<i32> = turn.iter().copied().filter(|&p| (200..=4000).contains(&p)).collect();
        if ps.is_empty() {
            return self;
        }
        ps.sort_unstable();
        let q = ps[(ps.len() * 9).div_ceil(10) - 1];
        let turn_n = ps.len().min(6) as f32;
        let denom = self.n.min(60) as f32 + turn_n;
        let w = turn_n / denom;
        let next_p90 = if self.n == 0 { q } else { (self.p90 as f32 + (q - self.p90) as f32 * w) as i32 };
        let next_n = (self.n + i32::try_from(ps.len()).unwrap_or(1000)).min(1000);
        Self { p90: next_p90, n: next_n }
    }

    /// Serializes to `"p90,n"`.
    pub fn save(self) -> String {
        format!("{},{}", self.p90, self.n)
    }

    /// Parses `"p90,n"`, returning default [`Pace`] on malformed text.
    pub fn parse(s: Option<&str>) -> Self {
        let Some(raw) = s else {
            return Self::default();
        };
        let parts: Vec<i32> = raw.split(',').filter_map(|p| p.trim().parse::<i32>().ok()).collect();
        if parts.len() == 2 { Self { p90: parts[0], n: parts[1] } } else { Self::default() }
    }
}
