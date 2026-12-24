//! Pure-Rust deterministic mock engines for unit tests, integration tests, and Miri verification.

use std::collections::VecDeque;

use crate::error::EngineError;
use crate::traits::{
    GeneratedAudio, KeywordHit, KeywordSpotterEngine, OfflineSttEngine, OfflineTtsEngine, SpeechSegment, SttResult,
    VadEngine, validate_sample_rate,
};

/// Deterministic keyword spotter that fires when frame RMS exceeds `trigger_rms` (and optionally a sample count).
#[derive(Debug)]
pub struct MockKeywordSpotter {
    keyword: String,
    trigger_rms: f32,
    pending_hit: Option<KeywordHit>,
    triggered: bool,
    pub(crate) reset_count: u32,
}

impl MockKeywordSpotter {
    /// Creates a mock spotter configured to emit `keyword` whenever an input frame's RMS exceeds `trigger_rms`.
    pub fn new(keyword: impl Into<String>, trigger_rms: f32) -> Self {
        Self { keyword: keyword.into(), trigger_rms, pending_hit: None, triggered: false, reset_count: 0 }
    }

    /// Queues a hit to be returned on the next `feed_pcm_f32` call regardless of energy.
    pub fn queue_hit(&mut self, hit: KeywordHit) {
        self.pending_hit = Some(hit);
    }

    /// Number of times `reset` has been called.
    pub fn reset_count(&self) -> u32 {
        self.reset_count
    }
}

impl KeywordSpotterEngine for MockKeywordSpotter {
    fn feed_pcm_f32(&mut self, samples: &[f32], sample_rate: u32) -> Result<Option<KeywordHit>, EngineError> {
        validate_sample_rate(sample_rate)?;
        if let Some(hit) = self.pending_hit.take() {
            return Ok(Some(hit));
        }
        if samples.is_empty() || self.triggered {
            return Ok(None);
        }
        let rms = frame_rms(samples);
        if rms >= self.trigger_rms {
            self.triggered = true;
            return Ok(Some(KeywordHit {
                keyword: self.keyword.clone(),
                tokens: self.keyword.split_whitespace().map(str::to_owned).collect(),
                timestamps: vec![0.0],
            }));
        }
        Ok(None)
    }

    fn reset(&mut self) -> Result<(), EngineError> {
        self.triggered = false;
        self.pending_hit = None;
        self.reset_count = self.reset_count.saturating_add(1);
        Ok(())
    }
}

/// Simple energy-threshold VAD used in pure-Rust tests without Silero ONNX weights.
#[derive(Debug)]
pub struct MockVad {
    threshold: f32,
    min_silence_samples: usize,
    total_samples: usize,
    in_speech: bool,
    current_start: usize,
    current_samples: Vec<f32>,
    trailing_silence: usize,
    ready: VecDeque<SpeechSegment>,
}

impl MockVad {
    /// Creates an energy-threshold mock VAD.
    pub fn new(threshold: f32, min_silence_samples: usize) -> Self {
        Self {
            threshold,
            min_silence_samples,
            total_samples: 0,
            in_speech: false,
            current_start: 0,
            current_samples: Vec::new(),
            trailing_silence: 0,
            ready: VecDeque::new(),
        }
    }
}

impl VadEngine for MockVad {
    fn accept_waveform(&mut self, samples: &[f32]) -> Result<(), EngineError> {
        if samples.is_empty() {
            return Ok(());
        }
        let active = frame_rms(samples) >= self.threshold;
        if active {
            if !self.in_speech {
                self.in_speech = true;
                self.current_start = self.total_samples;
                self.current_samples.clear();
            }
            self.trailing_silence = 0;
            self.current_samples.extend_from_slice(samples);
        } else if self.in_speech {
            self.trailing_silence = self.trailing_silence.saturating_add(samples.len());
            self.current_samples.extend_from_slice(samples);
            if self.trailing_silence >= self.min_silence_samples {
                let seg = SpeechSegment {
                    start_sample: self.current_start,
                    samples: std::mem::take(&mut self.current_samples),
                };
                self.ready.push_back(seg);
                self.in_speech = false;
                self.trailing_silence = 0;
            }
        }
        self.total_samples = self.total_samples.saturating_add(samples.len());
        Ok(())
    }

    fn is_speech_detected(&self) -> bool {
        self.in_speech
    }

    fn pop_segment(&mut self) -> Result<Option<SpeechSegment>, EngineError> {
        Ok(self.ready.pop_front())
    }

    fn flush(&mut self) -> Result<(), EngineError> {
        if self.in_speech && !self.current_samples.is_empty() {
            let seg =
                SpeechSegment { start_sample: self.current_start, samples: std::mem::take(&mut self.current_samples) };
            self.ready.push_back(seg);
            self.in_speech = false;
            self.trailing_silence = 0;
        }
        Ok(())
    }

    fn reset(&mut self) -> Result<(), EngineError> {
        self.total_samples = 0;
        self.in_speech = false;
        self.current_start = 0;
        self.current_samples.clear();
        self.trailing_silence = 0;
        self.ready.clear();
        Ok(())
    }
}

/// Deterministic mock offline STT engine returning a scripted transcript.
#[derive(Debug)]
pub struct MockOfflineStt {
    response: String,
    language: Option<String>,
}

impl MockOfflineStt {
    /// Creates a mock STT engine returning `response`.
    pub fn new(response: impl Into<String>, language: Option<String>) -> Self {
        Self { response: response.into(), language }
    }
}

impl OfflineSttEngine for MockOfflineStt {
    fn transcribe(&mut self, samples: &[f32], sample_rate: u32) -> Result<SttResult, EngineError> {
        validate_sample_rate(sample_rate)?;
        if samples.is_empty() {
            return Err(EngineError::InvalidInput("audio buffer is empty".to_owned()));
        }
        Ok(SttResult {
            text: self.response.clone(),
            language: self.language.clone(),
            tokens: self.response.split_whitespace().map(str::to_owned).collect(),
            timestamps: Vec::new(),
        })
    }
}

/// Deterministic mock offline TTS engine synthesizing a soft sine tone proportional to text length.
#[derive(Debug)]
pub struct MockOfflineTts {
    sample_rate: u32,
}

impl MockOfflineTts {
    /// Creates a mock TTS engine at `sample_rate`.
    pub fn new(sample_rate: u32) -> Self {
        Self { sample_rate }
    }
}

impl OfflineTtsEngine for MockOfflineTts {
    fn synthesize(&mut self, text: &str, _speaker_id: i32, speed: f32) -> Result<GeneratedAudio, EngineError> {
        validate_sample_rate(self.sample_rate)?;
        if text.trim().is_empty() {
            return Err(EngineError::InvalidInput("text must not be empty".to_owned()));
        }
        let speed_clamped = if speed.is_finite() && speed > 0.25 { speed.min(4.0) } else { 1.0 };
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss)]
        let (len, samples) = {
            let clamped = text.len().min(40) as f32;
            let sr = self.sample_rate as f32;
            let secs = (clamped * 0.02 / speed_clamped).max(0.05);
            let len = (secs * sr) as usize;
            let samples = (0..len)
                .map(|i| {
                    let t = i as f32 / sr;
                    0.2 * (2.0 * std::f32::consts::PI * 440.0 * t).sin()
                })
                .collect();
            (len, samples)
        };
        let _ = len;
        Ok(GeneratedAudio { sample_rate: self.sample_rate, samples })
    }
}

fn frame_rms(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f64 = samples.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
    #[allow(clippy::cast_possible_truncation, clippy::cast_precision_loss)]
    let rms = (sum / samples.len() as f64).sqrt() as f32;
    rms
}
