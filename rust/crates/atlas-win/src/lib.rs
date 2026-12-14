//! # atlas-win
//!
//! Atlas for the PC (Windows x64 and Linux): the native app that replaces the Electron app (`desktop/`). Phase 7.

#[allow(missing_docs, clippy::all, clippy::pedantic, unsafe_code)]
mod ui {
    slint::include_modules!();
}
pub use ui::*;
