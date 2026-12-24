//! Error types for `atlas-engines`.

use std::fmt;

/// Failure returned when creating, configuring, or running a local speech/model engine.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EngineError {
    /// A configuration field was missing, empty, or out of range.
    InvalidConfig(String),
    /// Caller supplied invalid input (interior NUL byte, empty audio, bad sample rate).
    InvalidInput(String),
    /// The underlying engine failed to load its model files.
    ModelLoadFailed(String),
    /// A C API function returned a null pointer unexpectedly.
    NullPointer(&'static str),
    /// A runtime failure occurred while decoding or synthesizing.
    RuntimeError(String),
    /// The current target triple has no prebuilt engine bundle.
    UnsupportedTarget(String),
    /// The requested engine feature was not compiled into this binary.
    FeatureDisabled(&'static str),
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            EngineError::InvalidConfig(msg) => write!(f, "invalid engine config: {msg}"),
            EngineError::InvalidInput(msg) => write!(f, "invalid engine input: {msg}"),
            EngineError::ModelLoadFailed(msg) => write!(f, "model load failed: {msg}"),
            EngineError::NullPointer(what) => write!(f, "native engine returned null for {what}"),
            EngineError::RuntimeError(msg) => write!(f, "engine runtime error: {msg}"),
            EngineError::UnsupportedTarget(triple) => write!(f, "unsupported engine target: {triple}"),
            EngineError::FeatureDisabled(feat) => write!(f, "engine feature `{feat}` is not enabled"),
        }
    }
}

impl std::error::Error for EngineError {}
