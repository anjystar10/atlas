//! # atlas-win
//!
//! Atlas for Windows: the native app that replaces the Electron app (`desktop/`) at feature parity. Phase 7.
//!
//! Slint UI (GPU-rendered; the HUD, the orb and the terminal view), the system tray, the global hotkey
//! (Ctrl+Shift+Space), toast notifications, start with Windows (`--hidden`), a single instance, PC control through
//! UI Automation, and a per-user installer with delta updates. All logic comes from the shared crates; this crate is
//! the window, the OS glue and nothing else.
