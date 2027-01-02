//! # The screenshot suite and the measurement hooks (what CI uses to check the look and the numbers)
//!
//! **Screenshots** (`atlas --screenshots <folder>`): the same states the Electron app's own suite shows
//! (`desktop/test/hud.shots.js`: the idle core, bots at work with one waiting for an OK, Atlas's reply under the
//! core, the terminal after `/status` and `/bots`), the HUD while listening, and the classic window's pages in night
//! and day. Each state gets a fresh window with mock data, a fixed moment of the animation clock (so pictures are
//! the same run to run), and `Window::take_snapshot()`, which reads back exactly what the renderer drew. Run on a
//! machine without a screen under Xvfb with Skia's CPU renderer (`SLINT_BACKEND=winit-skia-software`).
//!
//! **Measurements**: with `ATLAS_MEASURE=<file>`, the app appends a JSON line when its first frame has been drawn
//! (milliseconds since `main` started, and since the launcher's clock if it passed `ATLAS_LAUNCH_NS`). RAM and CPU
//! are read from outside by the CI script, which also uses `--hide-after` (hide to the tray after N seconds, as
//! closing does) to measure CPU while hidden.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use slint::ComponentHandle;

use crate::app::{App, Options};
use crate::mock::Scenario;
use crate::{Motion, Shell};

thread_local! {
    /// When `main` started, until the first frame is reported.
    static STARTED: Cell<Option<Instant>> = const { Cell::new(None) };
}

/// Asks for the first frame's time in `ATLAS_MEASURE` (if set). `started`: when `main` began.
pub fn measure_from(started: Instant) {
    STARTED.set(Some(started));
}

/// The first frame hasn't been reported yet.
#[must_use]
pub fn wants_first_frame() -> bool {
    STARTED.get().is_some()
}

/// The window has been drawn (`app.rs` calls this for every frame; only the first is reported).
pub fn first_frame_drawn() {
    let Some(started) = STARTED.take() else { return };
    let Some(path) = std::env::var_os("ATLAS_MEASURE").map(PathBuf::from) else { return };
    let since_main = started.elapsed().as_secs_f64() * 1000.0;
    let launch_ns: Option<u128> = std::env::var("ATLAS_LAUNCH_NS").ok().and_then(|v| v.trim().parse().ok());
    let since_launch = launch_ns.and_then(|l| {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_nanos();
        #[allow(clippy::cast_precision_loss)]
        let ms = now.checked_sub(l).map(|d| d as f64 / 1e6);
        ms
    });
    let line =
        serde_json::json!({ "first_frame_ms_since_main": since_main, "first_frame_ms_since_launch": since_launch });
    append(&path, &line.to_string());
}

/// With `ATLAS_FRAMES=<file>`: a line for each second the window could be seen, with the frames drawn so far. A
/// measurement of a moving HUD is worth nothing if it had stopped moving (REVIEW.md R14-R1).
pub fn a_second_passed(drawn: u64) {
    if let Some(path) = std::env::var_os("ATLAS_FRAMES") {
        append(Path::new(&path), &drawn.to_string());
    }
}

fn append(path: &Path, line: &str) {
    use std::io::Write as _;
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{line}");
    }
}

/// One picture of the suite.
struct Scene {
    name: &'static str,
    scenario: Scenario,
    hud: bool,
    page: &'static str,
    light: bool,
    size: (f32, f32),
    /// Changes made after the window is built (open the terminal, start listening…).
    setup: Box<dyn Fn(&App)>,
}

fn none(_: &App) {}

fn terminal(app: &App) {
    app.ui.set_term_open(true);
    app.ui.invoke_term_submit("/status".into());
    app.ui.invoke_term_submit("/bots".into());
}

fn listening(app: &App) {
    app.ui.set_listening(true);
    app.ui.set_mic_level(0.16);
    app.ui.set_heard("WHAT'S ON MY CALENDAR".into());
    app.refresh(&crate::services::Event::Voice {
        listening: true,
        mic: 0.16,
        out: 0.0,
        heard: "what's on my calendar".into(),
    });
}

/// The window as Windows shows it: no system frame, its own minimise / maximise / close.
fn frameless(app: &App) {
    app.ui.set_frameless(true);
}

fn toast(app: &App) {
    app.refresh(&crate::services::Event::Notice("Trading is stopped".into()));
}

const HUD: (f32, f32) = (1600.0, 960.0);
const CLASSIC: (f32, f32) = (1180.0, 820.0);

fn scenes() -> Vec<Scene> {
    let s = |name, scenario, hud, page, light, setup: fn(&App)| Scene {
        name,
        scenario,
        hud,
        page,
        light,
        size: if hud { HUD } else { CLASSIC },
        setup: Box::new(setup),
    };
    let mut all = vec![
        s("hud-0-idle", Scenario::Fresh, true, "chat", false, none),
        s("hud-1-cards", Scenario::Busy, true, "chat", false, none),
        s("hud-2-reply", Scenario::Conversation, true, "chat", false, none),
        s("hud-4-terminal", Scenario::Conversation, true, "chat", false, terminal),
        s("hud-5-listening", Scenario::Fresh, true, "chat", false, listening),
        s("classic-home", Scenario::Busy, false, "home", false, none),
        s("classic-home-light", Scenario::Busy, false, "home", true, none),
        s("classic-home-fresh", Scenario::Fresh, false, "home", false, none),
        s("classic-chat", Scenario::Fresh, false, "chat", false, none),
        s("classic-log", Scenario::Busy, false, "log", false, none),
        s("classic-bots", Scenario::Busy, false, "bots", false, none),
        s("classic-me", Scenario::Busy, false, "me", false, none),
        s("classic-trade", Scenario::Busy, false, "trade", false, none),
        s("classic-me-frameless", Scenario::Busy, false, "me", false, frameless),
        s("hud-1-cards-frameless", Scenario::Busy, true, "chat", false, frameless),
        s("classic-chat-toast", Scenario::Fresh, false, "chat", false, toast),
        s("classic-chat-light", Scenario::Fresh, false, "chat", true, none),
        s("classic-me-light", Scenario::Busy, false, "me", true, none),
    ];
    // and what the screens themselves want pictured
    for screen in crate::screens::all() {
        let page = screen.id();
        all.extend(screen.scenes().into_iter().map(|(name, set)| Scene {
            name,
            scenario: Scenario::Busy,
            hud: page == "terminal",
            page,
            light: false,
            size: if page == "terminal" { HUD } else { CLASSIC },
            setup: Box::new(move |app| set(&app.ui)),
        }));
    }
    all
}

/// Writes RGBA pixels as a PNG.
fn save_png(path: &Path, buf: &slint::SharedPixelBuffer<slint::Rgba8Pixel>) -> Result<(), String> {
    let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), buf.width(), buf.height());
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header().map_err(|e| e.to_string())?;
    w.write_image_data(buf.as_bytes()).map_err(|e| e.to_string())
}

/// Runs the suite into `dir` and returns the files written (or why it stopped).
#[allow(clippy::items_after_statements)]
pub fn run_suite(dir: &Path) -> Result<Vec<PathBuf>, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let scenes = Rc::new(scenes());
    let written: Rc<RefCell<Vec<PathBuf>>> = Rc::new(RefCell::new(Vec::new()));
    let failure: Rc<RefCell<Option<String>>> = Rc::new(RefCell::new(None));
    let current: Rc<RefCell<Option<App>>> = Rc::new(RefCell::new(None));
    let dir = dir.to_path_buf();

    // Each scene: build its window, wait for it to be drawn, take the picture, go on. Timers with real deadlines
    // (the window needs a few frames to be shown and laid out), then the loop is told to stop.
    fn step(
        i: usize,
        scenes: Rc<Vec<Scene>>,
        dir: PathBuf,
        current: Rc<RefCell<Option<App>>>,
        written: Rc<RefCell<Vec<PathBuf>>>,
        failure: Rc<RefCell<Option<String>>>,
    ) {
        if let Some(old) = current.borrow_mut().take() {
            let _ = old.ui.hide();
        }
        let Some(scene) = scenes.get(i) else {
            let _ = slint::quit_event_loop();
            return;
        };
        let options = Options {
            scenario: scene.scenario,
            hud: Some(scene.hud),
            page: Some(scene.page.to_owned()),
            ephemeral: true,
            no_system: true,
            ..Options::default()
        };
        let app = match App::new(options) {
            Ok(a) => a,
            Err(e) => {
                *failure.borrow_mut() = Some(format!("{}: {e}", scene.name));
                let _ = slint::quit_event_loop();
                return;
            }
        };
        if scene.light {
            app.ui.global::<Shell>().invoke_set_light(true);
        }
        app.ui.window().set_size(slint::LogicalSize::new(scene.size.0, scene.size.1));
        // a fixed moment of the animation, so the pictures are the same every run
        app.ui.global::<Motion>().set_t(4.2);
        app.ui.set_core_t(3.1);
        let _ = app.ui.show();
        app.render_orb_now();
        (scene.setup)(&app);
        // keep the clock still: the suite pictures a moment, it doesn't play the animation
        app.ui.global::<Motion>().set_live(false);
        *current.borrow_mut() = Some(app);
        let name = scene.name;
        slint::Timer::single_shot(Duration::from_millis(700), move || {
            if let Some(app) = current.borrow().as_ref() {
                match app.ui.window().take_snapshot() {
                    Ok(buf) => {
                        let path = dir.join(format!("{name}.png"));
                        match save_png(&path, &buf) {
                            Ok(()) => written.borrow_mut().push(path),
                            Err(e) => *failure.borrow_mut() = Some(e),
                        }
                    }
                    Err(e) => *failure.borrow_mut() = Some(format!("{name}: snapshot failed: {e}")),
                }
            }
            step(i + 1, scenes, dir, current, written, failure);
        });
    }

    let (sc, di, cu, wr, fa) = (scenes.clone(), dir.clone(), current.clone(), written.clone(), failure.clone());
    slint::Timer::single_shot(Duration::ZERO, move || step(0, sc, di, cu, wr, fa));
    slint::run_event_loop_until_quit().map_err(|e| e.to_string())?;
    drop(current.borrow_mut().take());
    if let Some(e) = failure.borrow_mut().take() {
        return Err(e);
    }
    let out = written.borrow().clone();
    Ok(out)
}
