//! Wake-word coordinator with cooldown debounce and bounded post-wake tail buffer.
//!
//! Keeps Vosk as the default backend (`WakeBackendChoice::VoskLegacy`) until `tools/hotword_eval` shows
//! `sherpa-onnx` wins on recall and false accepts (`ARCHITECTURE.md` §5).

use std::collections::VecDeque;

use atlas_engines::{EngineError, KeywordHit, KeywordSpotterEngine};

use crate::dsp::{pcm16_le_to_f32, resample_f32};

/// Active wake-word backend choice.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WakeBackendChoice {
    /// Legacy Vosk recognizer in Kotlin (stays default until `hotword_eval` proves sherpa-onnx wins).
    #[default]
    VoskLegacy,
    /// `sherpa-onnx` open-vocabulary keyword spotter (`atlas-engines`).
    SherpaOnnx,
}

/// Configuration for [`WakeCoordinator`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WakeConfig {
    /// Expected input rate fed to the keyword spotter (16000 Hz).
    pub target_rate: u32,
    /// Minimum cooldown between consecutive wakes (ms).
    pub cooldown_ms: i64,
    /// Maximum post-wake audio tail kept in memory (ms).
    pub max_tail_ms: u64,
    /// Backend selection (defaults to `VoskLegacy`).
    pub backend: WakeBackendChoice,
}

impl Default for WakeConfig {
    fn default() -> Self {
        Self { target_rate: 16_000, cooldown_ms: 2_500, max_tail_ms: 6_000, backend: WakeBackendChoice::VoskLegacy }
    }
}

/// Event emitted by [`WakeCoordinator`].
#[derive(Clone, Debug, PartialEq)]
pub enum WakeEvent {
    /// No wake phrase detected on this frame.
    None,
    /// Wake phrase detected and accepted (outside cooldown).
    Detected {
        /// Keyword hit details.
        hit: KeywordHit,
        /// Caller-provided timestamp (ms).
        at_ms: i64,
    },
    /// Wake phrase detected but suppressed by cooldown.
    SuppressedCooldown {
        /// Caller-provided timestamp (ms).
        at_ms: i64,
    },
}

/// Coordinates streaming audio chunks into a [`KeywordSpotterEngine`] with debounce and tail capture.
pub struct WakeCoordinator<K: KeywordSpotterEngine> {
    cfg: WakeConfig,
    engine: K,
    last_wake_ms: Option<i64>,
    capturing_tail: bool,
    tail: VecDeque<f32>,
    max_tail_samples: usize,
}

impl<K: KeywordSpotterEngine> WakeCoordinator<K> {
    /// Creates a new wake coordinator around `engine`.
    pub fn new(cfg: WakeConfig, engine: K) -> Self {
        #[allow(clippy::cast_possible_truncation)]
        let max_tail_samples = ((u64::from(cfg.target_rate) * cfg.max_tail_ms) / 1000) as usize;
        Self { cfg, engine, last_wake_ms: None, capturing_tail: false, tail: VecDeque::new(), max_tail_samples }
    }

    /// Current wake-word backend choice.
    pub fn backend(&self) -> WakeBackendChoice {
        self.cfg.backend
    }

    /// Feeds mono `f32` PCM at `sample_rate` (automatically resampled to `target_rate` if needed).
    pub fn feed_f32(&mut self, samples: &[f32], sample_rate: u32, now_ms: i64) -> Result<WakeEvent, EngineError> {
        if samples.is_empty() {
            return Ok(WakeEvent::None);
        }
        let mono = if sample_rate == self.cfg.target_rate {
            std::borrow::Cow::Borrowed(samples)
        } else {
            std::borrow::Cow::Owned(resample_f32(samples, sample_rate, self.cfg.target_rate))
        };

        if self.capturing_tail {
            self.push_tail(&mono);
            return Ok(WakeEvent::None);
        }

        if let Some(hit) = self.engine.feed_pcm_f32(&mono, self.cfg.target_rate)? {
            if let Some(prev) = self.last_wake_ms
                && now_ms.saturating_sub(prev) < self.cfg.cooldown_ms
            {
                self.engine.reset()?;
                return Ok(WakeEvent::SuppressedCooldown { at_ms: now_ms });
            }
            self.last_wake_ms = Some(now_ms);
            self.capturing_tail = true;
            self.tail.clear();
            self.engine.reset()?;
            return Ok(WakeEvent::Detected { hit, at_ms: now_ms });
        }
        Ok(WakeEvent::None)
    }

    /// Feeds mono 16-bit little-endian PCM bytes at `sample_rate`.
    pub fn feed_pcm16_le(&mut self, bytes: &[u8], sample_rate: u32, now_ms: i64) -> Result<WakeEvent, EngineError> {
        let samples = pcm16_le_to_f32(bytes);
        self.feed_f32(&samples, sample_rate, now_ms)
    }

    /// Takes the buffered post-wake audio tail and resumes listening for the next wake word.
    pub fn take_tail(&mut self) -> Vec<f32> {
        self.capturing_tail = false;
        self.tail.drain(..).collect()
    }

    /// Returns whether post-wake tail audio is currently being captured.
    pub fn is_capturing_tail(&self) -> bool {
        self.capturing_tail
    }

    /// Resets the engine and clears any buffered tail.
    pub fn reset(&mut self) -> Result<(), EngineError> {
        self.capturing_tail = false;
        self.tail.clear();
        self.engine.reset()
    }

    fn push_tail(&mut self, samples: &[f32]) {
        if self.max_tail_samples == 0 {
            return;
        }
        for &s in samples {
            if self.tail.len() >= self.max_tail_samples {
                break;
            }
            self.tail.push_back(s);
        }
    }
}
