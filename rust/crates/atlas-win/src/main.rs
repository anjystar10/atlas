//! # The `atlas` binary
//!
//! Starts Atlas on the PC. Options:
//!
//! - `--hidden`: start in the tray, no window (what starting with the system uses);
//! - `--hud` / `--classic`: this run in HUD mode or the classic window, without changing the saved choice;
//! - `--page <id>`: open this page of the classic window (chat, log, bots, me, trade, link, projects, email);
//! - `--demo`: mock data with bots at work and a conversation (the HUD screenshot suite's data);
//! - `--screenshots <folder>`: write the screenshot suite and exit (src/shots.rs);
//! - `--hide-after <s>` / `--quit-after <s>`: test hooks for the measurement scripts (hide to the tray, or quit,
//!   after that many seconds).
//!
//! In a release build on Windows there's no console window (`windows_subsystem`).

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::process::ExitCode;
use std::time::{Duration, Instant};

use atlas_win::app::{App, Options};
use atlas_win::mock::Scenario;
use slint::ComponentHandle;

fn seconds(arg: Option<String>) -> Option<Duration> {
    arg.and_then(|s| s.parse::<f64>().ok()).filter(|s| s.is_finite() && *s >= 0.0).map(Duration::from_secs_f64)
}

fn main() -> ExitCode {
    let started = Instant::now();
    let mut options = Options::default();
    let mut shots = None;
    let (mut hide_after, mut quit_after) = (None, None);
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--hidden" => options.hidden = true,
            "--hud" => options.hud = Some(true),
            "--classic" => options.hud = Some(false),
            "--page" => options.page = args.next(),
            "--demo" => options.scenario = Scenario::Conversation,
            "--screenshots" => shots = args.next(),
            "--hide-after" => hide_after = seconds(args.next()),
            "--quit-after" => quit_after = seconds(args.next()),
            "--ephemeral" => options.ephemeral = true,
            _ => {}
        }
    }

    if let Some(dir) = shots {
        return match atlas_win::shots::run_suite(std::path::Path::new(&dir)) {
            Ok(files) => {
                let list: Vec<String> = files.iter().map(|f| f.display().to_string()).collect();
                let _ = std::fs::write(std::path::Path::new(&dir).join("index.txt"), list.join("\n") + "\n");
                ExitCode::SUCCESS
            }
            Err(e) => {
                let _ = std::fs::write(std::path::Path::new(&dir).join("error.txt"), e);
                ExitCode::FAILURE
            }
        };
    }

    let app = match App::new(options) {
        Ok(a) => a,
        Err(_) => return ExitCode::FAILURE,
    };
    atlas_win::shots::report_first_frame(&app.ui, started);
    if app.start().is_err() {
        return ExitCode::FAILURE;
    }
    if let Some(d) = hide_after {
        let weak = app.ui.as_weak();
        slint::Timer::single_shot(d, move || {
            if let Some(ui) = weak.upgrade() {
                ui.invoke_hide_to_tray();
            }
        });
    }
    if let Some(d) = quit_after {
        slint::Timer::single_shot(d, || {
            let _ = slint::quit_event_loop();
        });
    }
    match slint::run_event_loop_until_quit() {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}
