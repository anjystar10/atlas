//! # The `atlas` binary
//!
//! Starts Atlas on the PC. Options:
//!
//! - `--hidden`: start in the tray, no window (what starting with the system uses);
//! - `--hud` / `--classic`: this run in HUD mode or the classic window, without changing the saved choice;
//! - `--page <id>`: open this page of the classic window (home, chat, log, bots, me, trade, link, projects, email);
//! - `--demo`: mock data with bots at work and a conversation (the HUD screenshot suite's data);
//! - `--screenshots <folder>`: write the screenshot suite and exit (src/shots.rs);
//! - `--renderer cpu|gpu|auto`: draw this way, whatever is saved (src/renderer.rs);
//! - `--less-motion`, `--no-rings`: the HUD holding still, or without its rings (ci/measure-laptop.ps1);
//! - `--hide-after <s>` / `--quit-after <s>`: test hooks for the measurement scripts (hide to the tray, or quit,
//!   after that many seconds).
//!
//! In a release build on Windows there's no console window (`windows_subsystem`).

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

use std::process::ExitCode;
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use atlas_win::AppWindow;
use atlas_win::app::{App, Options, show_from_anywhere};
use atlas_win::mock::Scenario;
use atlas_win::prefs::Prefs;
use atlas_win::renderer::Draw;
use slint::ComponentHandle;

/// The pages a notification may open.
const PAGES: [&str; 9] = ["home", "chat", "log", "bots", "me", "trade", "link", "projects", "email"];

fn seconds(arg: Option<String>) -> Option<Duration> {
    arg.and_then(|s| s.parse::<f64>().ok()).filter(|s| s.is_finite() && *s >= 0.0).map(Duration::from_secs_f64)
}

fn main() -> ExitCode {
    let started = Instant::now();
    if let Some(code) = atlas_win::hooks::startup() {
        return code;
    }
    let mut options = Options::default();
    let (mut shots, mut draw) = (None, None);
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
            "--renderer" => draw = args.next().and_then(|n| Draw::from_name(&n)),
            "--less-motion" => options.less_motion = true,
            "--rings" => options.no_rings = args.next().and_then(|n| n.parse().ok()).unwrap_or(1),
            _ => {}
        }
    }

    let saved = || if !options.ephemeral && Prefs::load().on_processor { Draw::Cpu } else { Draw::Auto };
    if atlas_win::renderer::choose(draw.unwrap_or_else(saved)).is_err() {
        return ExitCode::FAILURE;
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

    // one Atlas at a time (the measuring and test runs, --ephemeral, may run beside yours)
    let window: Arc<OnceLock<slint::Weak<AppWindow>>> = Arc::default();
    let _claim = if options.ephemeral {
        None
    } else {
        let window = window.clone();
        let show = move || {
            if let Some(ui) = window.get() {
                show_from_anywhere(ui, None);
            }
        };
        match atlas_win::hooks::claim(options.hidden, show) {
            Ok(guard) => guard,
            Err(()) => return ExitCode::SUCCESS,
        }
    };

    atlas_win::shots::measure_from(started);
    let Ok(app) = App::new(options) else { return ExitCode::FAILURE };
    let _ = window.set(app.ui.as_weak());
    let ui = app.ui.as_weak();
    atlas_win::hooks::start_notifications(move |tag| {
        // the tag names a page to open, nothing else (a notification can't approve or change anything)
        show_from_anywhere(&ui, PAGES.contains(&tag.as_str()).then_some(tag));
    });
    app.start();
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
