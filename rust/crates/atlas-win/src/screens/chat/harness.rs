//! # Screens A on a real window: pictures and frame times
//!
//! A test that needs a display (so it's `#[ignore]`d in the ordinary run). It opens the real app window with mock
//! services, once per scene, and:
//!
//! 1. takes a picture of each of screens A's pages in the states the Electron reference shows, and more (a long
//!    conversation, a reply mid-stream, the Log with entries and its reminder sheet, the whole Me page, the HUD's
//!    terminal), in night and day;
//! 2. streams a long reply (bursty, as a model does) into the chat and records every frame the renderer draws: how
//!    long each took and the gaps between them;
//! 3. checks the page costs nothing when nothing moves: with less motion on (so the shell's orb holds still) and
//!    the reply finished, no frames are drawn; hidden, none either.
//!
//! Run it under Xvfb with Skia's CPU renderer. For frame times add `--release`, which needs the platform's real gate:
//! without it a release build refuses every send (`no_hooks.rs`), and the harness fails and says so.
//!
//! ```text
//! xvfb-run -a -s "-screen 0 1920x4400x24" env SLINT_BACKEND=winit-skia-software ATLAS_UI_A_OUT=/tmp/ui-a \
//!     cargo test -p atlas-win --lib screens_a_on_screen -- --ignored --nocapture
//! ```

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use slint::ComponentHandle;
use slint::platform::WindowEvent as SlintEvent;
use slint::winit_030::{EventResult, WinitWindowAccessor, winit::event::WindowEvent};

use super::stream_mock::{LONG_REPLY, StreamingChat};
use crate::app::{App, Options};
use crate::mock::{MockAtlas, Scenario};
use crate::services::{Chat, Event, Hub, Message, Services, Whose};
use crate::{ChatData, LogData, MeData, Motion, Shell};

/// What a scene starts with.
#[derive(Clone, Copy, PartialEq, Eq)]
enum World {
    Fresh,
    Busy,
    /// Nothing said yet, with a chat whose replies stream.
    Stream,
    /// The shell's busy world, with a long conversation in a streaming chat.
    Talk,
}

struct Scene {
    name: &'static str,
    world: World,
    hud: bool,
    page: &'static str,
    light: bool,
    size: (f32, f32),
    /// Done after the window is up; the picture is taken `wait` ms later.
    setup: fn(&App),
    wait: u64,
}

const CLASSIC: (f32, f32) = (1180.0, 820.0);

fn none(_: &App) {}

fn terminal(app: &App) {
    app.ui.set_term_open(true);
    app.ui.invoke_term_submit("/status".into());
    app.ui.invoke_term_submit("/bots".into());
}

fn send(app: &App) {
    app.ui.global::<Motion>().set_live(true);
    app.ui.global::<ChatData>().invoke_send("Plan my week around the two deadlines".into(), "click".into());
}

fn reminder(app: &App) {
    app.ui.global::<LogData>().invoke_new_reminder();
    app.ui.global::<LogData>().set_ed_title("Call mum".into());
    app.ui.global::<LogData>().set_ed_when("Tomorrow 18:00".into());
}

fn full(app: &App) {
    app.ui.global::<LogData>().set_full(true);
}

fn scenes() -> Vec<Scene> {
    let s = |name, world, page, light, size, setup, wait| Scene { name, world, hud: false, page, light, size, setup, wait };
    vec![
        // the Electron reference's own states (docs/rewrite/phase-7/electron/)
        s("classic-atlas", World::Fresh, "chat", false, CLASSIC, none as fn(&App), 700),
        s("classic-atlas-light", World::Fresh, "chat", true, CLASSIC, none, 700),
        s("classic-log", World::Fresh, "log", false, CLASSIC, none, 700),
        s("classic-me", World::Busy, "me", false, CLASSIC, none, 700),
        Scene { name: "hud-4-terminal", world: World::Talk, hud: true, page: "chat", light: false, size: (1600.0, 960.0), setup: terminal, wait: 900 },
        // and beyond it
        s("classic-chat-conversation", World::Talk, "chat", false, CLASSIC, none, 900),
        s("classic-chat-conversation-tall", World::Talk, "chat", false, (1180.0, 3000.0), none, 1200),
        s("classic-chat-conversation-light", World::Talk, "chat", true, CLASSIC, none, 900),
        s("classic-chat-streaming", World::Stream, "chat", false, CLASSIC, send, 3200),
        s("classic-log-entries", World::Busy, "log", false, CLASSIC, none, 700),
        s("classic-log-history", World::Busy, "log", false, CLASSIC, full, 700),
        s("classic-log-reminder", World::Busy, "log", false, CLASSIC, reminder, 900),
        s("classic-me-tall", World::Busy, "me", false, (1180.0, 4300.0), none, 1200),
        s("classic-me-light", World::Busy, "me", true, CLASSIC, none, 700),
    ]
}

/// The mock world of a scene: the shell's mocks, with a streaming chat in place of its chat.
fn world(w: World, hub: &Hub) -> Services {
    let mock = MockAtlas::new(if matches!(w, World::Fresh | World::Stream) { Scenario::Fresh } else { Scenario::Busy }, hub.clone());
    let mut services = mock.services();
    if w == World::Fresh || w == World::Busy {
        return services;
    }
    let chat = StreamingChat::new(hub.clone(), LONG_REPLY);
    if w == World::Talk {
        chat.seed(vec![
            Message { user: true, text: "Plan my week around the two deadlines".into(), source: String::new(), steps: vec![] },
            Message {
                user: false,
                text: LONG_REPLY.into(),
                source: "Gemini".into(),
                steps: vec![
                    "Read your calendar".into(),
                    "Read the Log: 3 reminders".into(),
                    "Planned the week".into(),
                    "Set 2 reminders".into(),
                ],
            },
            Message { user: true, text: "Thanks! Move the gym to Saturday.".into(), source: String::new(), steps: vec![] },
            Message {
                user: false,
                text: "Done: the gym is on **Saturday at 10:00** now, and Thursday evening stays free.".into(),
                source: "Gemini".into(),
                steps: vec!["Moved the gym to Saturday".into()],
            },
        ]);
    }
    services.chat = chat;
    services
}

fn options(scene: &Scene) -> Options {
    Options {
        scenario: Scenario::Fresh,
        hud: Some(scene.hud),
        page: Some(scene.page.to_owned()),
        ephemeral: true,
        no_system: true,
        ..Options::default()
    }
}

fn save_png(path: &Path, buf: &slint::SharedPixelBuffer<slint::Rgba8Pixel>) -> Result<(), String> {
    let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), buf.width(), buf.height());
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    let mut w = enc.write_header().map_err(|e| e.to_string())?;
    w.write_image_data(buf.as_bytes()).map_err(|e| e.to_string())
}

/// What the run found, written to `frames.json`.
#[derive(Default)]
struct Frames {
    /// (start, end) of every frame drawn.
    drawn: Vec<(Instant, Instant)>,
}

fn percentile(v: &mut [f64], p: f64) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(f64::total_cmp);
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss, clippy::cast_precision_loss)]
    let i = ((v.len() - 1) as f64 * p).round() as usize;
    v[i]
}

fn cpu_seconds() -> f64 {
    // utime + stime of this process, from /proc (Linux; elsewhere the number is left out)
    let Ok(stat) = std::fs::read_to_string("/proc/self/stat") else { return f64::NAN };
    let after = stat.rsplit_once(')').map_or("", |(_, rest)| rest);
    let fields: Vec<&str> = after.split_whitespace().collect();
    let ticks = |i: usize| fields.get(i).and_then(|f| f.parse::<f64>().ok()).unwrap_or(0.0);
    // fields after the name: state is 0, utime is 11, stime is 12
    (ticks(11) + ticks(12)) / 100.0
}

thread_local! {
    /// The frames recorded so far (the redraw hook posts to the loop, which needs `Send`, so they're found here).
    static REC: RefCell<Option<Rc<RefCell<Frames>>>> = const { RefCell::new(None) };
}

struct Run {
    out: PathBuf,
    scenes: Vec<Scene>,
    current: RefCell<Option<App>>,
    written: RefCell<Vec<String>>,
    failure: RefCell<Option<String>>,
    report: RefCell<serde_json::Value>,
}

fn step(run: &Rc<Run>, i: usize) {
    if let Some(old) = run.current.borrow_mut().take() {
        let _ = old.ui.hide();
    }
    let Some(scene) = run.scenes.get(i) else {
        if let Err(e) = refusal() {
            *run.failure.borrow_mut() = Some(e);
        }
        keyboard(run, 0);
        return;
    };
    let hub = Hub::new();
    let services = world(scene.world, &hub);
    let app = match App::with_services(options(scene), &hub, services) {
        Ok(a) => a,
        Err(e) => {
            *run.failure.borrow_mut() = Some(format!("{}: {e}", scene.name));
            let _ = slint::quit_event_loop();
            return;
        }
    };
    if scene.light {
        app.ui.global::<Shell>().invoke_set_light(true);
    }
    app.ui.window().set_size(slint::LogicalSize::new(scene.size.0, scene.size.1));
    app.ui.global::<Motion>().set_t(4.2);
    let _ = app.ui.show();
    app.render_orb_now();
    // a still moment for the picture (a scene that streams turns the clock on itself)
    app.ui.global::<Motion>().set_live(false);
    (scene.setup)(&app);
    *run.current.borrow_mut() = Some(app);
    let (name, wait) = (scene.name, scene.wait);
    let run2 = run.clone();
    slint::Timer::single_shot(Duration::from_millis(wait), move || {
        if let Some(app) = run2.current.borrow().as_ref() {
            app.ui.global::<Motion>().set_live(false);
            match app.ui.window().take_snapshot() {
                Ok(buf) => {
                    let path = run2.out.join(format!("{name}.png"));
                    match save_png(&path, &buf) {
                        Ok(()) => run2.written.borrow_mut().push(name.to_owned()),
                        Err(e) => *run2.failure.borrow_mut() = Some(e),
                    }
                }
                Err(e) => *run2.failure.borrow_mut() = Some(format!("{name}: snapshot failed: {e}")),
            }
        }
        let next = run2.clone();
        // the next scene from a fresh turn of the loop
        slint::Timer::single_shot(Duration::from_millis(50), move || step(&next, i + 1));
    });
}

/// A chat behind the shell's lock: it takes no sends.
struct Locked(std::sync::Arc<StreamingChat>);

impl Chat for Locked {
    fn messages(&self) -> Vec<Message> {
        self.0.messages()
    }
    fn send(&self, _text: &str, _whose: Whose) -> bool {
        false
    }
    fn stop(&self) {
        self.0.stop();
    }
    fn new_chat(&self) {}
    fn busy(&self) -> bool {
        self.0.busy()
    }
    fn status(&self) -> Option<String> {
        self.0.status()
    }
    fn brain(&self) -> Option<String> {
        self.0.brain()
    }
}

/// A refused send keeps the words in the ask bar and says nothing; the same send, taken, clears them.
fn refusal() -> Result<(), String> {
    for (locked, left) in [(true, "hello"), (false, "")] {
        let hub = Hub::new();
        let mut services = world(World::Stream, &hub);
        if locked {
            services.chat = std::sync::Arc::new(Locked(StreamingChat::new(hub.clone(), "never")));
        }
        let scene = Scene {
            name: "refusal",
            world: World::Stream,
            hud: false,
            page: "chat",
            light: false,
            size: CLASSIC,
            setup: none,
            wait: 0,
        };
        let app = App::with_services(options(&scene), &hub, services).map_err(|e| e.to_string())?;
        app.ui.global::<ChatData>().set_draft("hello".into());
        app.ui.global::<ChatData>().invoke_send("hello".into(), "click".into());
        app.refresh(&Event::Chat);
        let draft = app.ui.global::<ChatData>().get_draft();
        let toast = app.ui.global::<Shell>().get_toast_text();
        if draft != left || !toast.is_empty() {
            return Err(format!("locked: {locked}: the ask bar says {draft:?}, the toast {toast:?}"));
        }
        app.services().chat.stop();
    }
    Ok(())
}

fn press(app: &App, key: impl Into<slint::SharedString>) {
    let text = key.into();
    app.ui.window().dispatch_event(SlintEvent::KeyPressed { text: text.clone() });
    app.ui.window().dispatch_event(SlintEvent::KeyReleased { text });
}

/// Without a mouse: some number of Tabs then Space flips a switch on Me, and some number of Tabs then Enter confirms
/// "Start a New Chat?", but not in the sheet's first 400 ms. Goes on to the frames when it's done.
fn keyboard(run: &Rc<Run>, tabs: usize) {
    let fail = |why: String| *run.failure.borrow_mut() = Some(why);
    if tabs == 0 {
        let hub = Hub::new();
        let services = world(World::Busy, &hub);
        let me = Scene { name: "keys-me", world: World::Busy, hud: false, page: "me", light: false, size: CLASSIC, setup: none, wait: 0 };
        match App::with_services(options(&me), &hub, services) {
            Ok(app) => {
                let _ = app.ui.show();
                let flipped = (0..12).any(|_| {
                    press(&app, slint::platform::Key::Tab);
                    press(&app, " ");
                    app.ui.global::<MeData>().get_dont_switch()
                });
                if !flipped {
                    fail("no number of Tabs reaches Don't Switch Services".into());
                }
                let _ = app.ui.hide();
            }
            Err(e) => fail(format!("keys: {e}")),
        }
    }
    if tabs > 8 {
        fail("no number of Tabs reaches the new chat sheet's answer".into());
        frames(run);
        return;
    }
    let hub = Hub::new();
    let services = world(World::Talk, &hub);
    let chat = services.chat.clone();
    let talk = Scene { name: "keys-chat", world: World::Talk, hud: false, page: "chat", light: false, size: CLASSIC, setup: none, wait: 0 };
    let Ok(app) = App::with_services(options(&talk), &hub, services) else {
        frames(run);
        return;
    };
    app.ui.window().set_size(slint::LogicalSize::new(CLASSIC.0, CLASSIC.1));
    let _ = app.ui.show();
    let run = run.clone();
    slint::Timer::single_shot(Duration::from_millis(300), move || {
        // the round New Chat button at the head's right
        let position = slint::LogicalPosition::new(1074.0, 74.0);
        let button = slint::platform::PointerEventButton::Left;
        app.ui.window().dispatch_event(SlintEvent::PointerPressed { position, button });
        app.ui.window().dispatch_event(SlintEvent::PointerReleased { position, button });
        for _ in 0..tabs {
            press(&app, slint::platform::Key::Tab);
        }
        press(&app, slint::platform::Key::Return); // too early: the sheet doesn't listen yet
        if chat.messages().is_empty() {
            *run.failure.borrow_mut() = Some("the sheet answered before anyone could read it".into());
        }
        slint::Timer::single_shot(Duration::from_millis(700), move || {
            press(&app, slint::platform::Key::Return);
            let cleared = chat.messages().is_empty();
            let _ = app.ui.hide();
            if cleared { frames(&run) } else { keyboard(&run, tabs + 1) }
        });
    });
}

/// Streams a long reply into the chat and records every frame.
fn frames(run: &Rc<Run>) {
    let hub = Hub::new();
    let services = world(World::Stream, &hub);
    let chat = services.chat.clone();
    let scene = Scene {
        name: "frames",
        world: World::Fresh,
        hud: false,
        page: "chat",
        light: false,
        size: CLASSIC,
        setup: none,
        wait: 0,
    };
    let app = match App::with_services(options(&scene), &hub, services) {
        Ok(a) => a,
        Err(e) => {
            *run.failure.borrow_mut() = Some(format!("frames: {e}"));
            let _ = slint::quit_event_loop();
            return;
        }
    };
    app.ui.window().set_size(slint::LogicalSize::new(CLASSIC.0, CLASSIC.1));
    let _ = app.ui.show();
    app.render_orb_now();
    app.ui.global::<Motion>().set_live(true);
    let rec = Rc::new(RefCell::new(Frames::default()));
    // A frame starts when the window is told to redraw (this hook runs just before Slint draws, on this thread) and
    // counts as drawn when the loop reaches the next thing queued after it, so the times are, if anything, a little
    // long. Slint's own rendering notifier isn't used: Skia's CPU surface never calls it, and setting it turns off
    // partial redraws, which would measure a different app.
    REC.with(|r| *r.borrow_mut() = Some(rec.clone()));
    app.ui.window().on_winit_window_event(|_, ev| {
        if matches!(ev, WindowEvent::RedrawRequested) {
            let began = Instant::now();
            let _ = slint::invoke_from_event_loop(move || {
                REC.with(|r| {
                    if let Some(rec) = r.borrow().as_ref() {
                        rec.borrow_mut().drawn.push((began, Instant::now()));
                    }
                });
            });
        }
        EventResult::Propagate
    });
    *run.current.borrow_mut() = Some(app);
    let started = Instant::now();
    let cpu0 = Rc::new(Cell::new(cpu_seconds()));
    // 1. stream: send, then wait for the reply to finish and flow out
    if let Some(app) = run.current.borrow().as_ref() {
        app.ui.global::<ChatData>().invoke_send("Plan my week around the two deadlines".into(), "click".into());
    }
    let poll = Rc::new(slint::Timer::default());
    let (run2, rec2, poll2, chat2) = (run.clone(), rec.clone(), poll.clone(), chat.clone());
    let streamed_at: Rc<Cell<Option<Instant>>> = Rc::default();
    // a one-second deadline check (not a busy loop: the test waits for the stream, which has no end event here)
    poll.start(slint::TimerMode::Repeated, Duration::from_millis(250), move || {
        let done_for = streamed_at.get().map(|t| t.elapsed());
        if streamed_at.get().is_none() && !chat2.busy() && started.elapsed() > Duration::from_secs(2) {
            streamed_at.set(Some(Instant::now()));
        }
        // the reply's words flow out within about a second after Atlas finishes; then measure the quiet
        if done_for.is_some_and(|d| d > Duration::from_millis(1500)) || started.elapsed() > Duration::from_secs(60) {
            poll2.stop();
            let streaming_end = Instant::now();
            let cpu_stream = cpu_seconds() - cpu0.get();
            let stream_secs = started.elapsed().as_secs_f64();
            quiet(&run2, rec2.clone(), streaming_end, cpu_stream, stream_secs);
        }
    });
}

/// After the stream: with less motion on, the page must draw nothing; hidden, nothing either.
fn quiet(run: &Rc<Run>, rec: Rc<RefCell<Frames>>, streaming_end: Instant, cpu_stream: f64, stream_secs: f64) {
    if let Some(app) = run.current.borrow().as_ref() {
        app.ui.global::<Motion>().set_reduce(true);
    }
    // let the reduce-motion change itself draw, then count from a clean start
    let run2 = run.clone();
    slint::Timer::single_shot(Duration::from_millis(500), move || {
        let quiet_from = Instant::now();
        let cpu_q0 = cpu_seconds();
        let run3 = run2.clone();
        slint::Timer::single_shot(Duration::from_secs(3), move || {
            let quiet_frames = rec.borrow().drawn.iter().filter(|f| f.0 >= quiet_from).count();
            let cpu_quiet = cpu_seconds() - cpu_q0;
            if let Some(app) = run3.current.borrow().as_ref() {
                let _ = app.ui.hide();
                app.ui.global::<Motion>().set_live(false);
            }
            let hidden_from = Instant::now();
            let cpu_h0 = cpu_seconds();
            let run4 = run3.clone();
            slint::Timer::single_shot(Duration::from_secs(3), move || {
                let hidden_frames = rec.borrow().drawn.iter().filter(|f| f.0 >= hidden_from).count();
                let cpu_hidden = cpu_seconds() - cpu_h0;
                let r = rec.borrow();
                let stream: Vec<&(Instant, Instant)> = r.drawn.iter().filter(|f| f.0 < streaming_end).collect();
                let mut draw_ms: Vec<f64> = stream.iter().map(|f| (f.1 - f.0).as_secs_f64() * 1000.0).collect();
                let mut gaps_ms: Vec<f64> =
                    stream.windows(2).map(|w| (w[1].0 - w[0].0).as_secs_f64() * 1000.0).collect();
                let over_frame = draw_ms.iter().filter(|&&d| d > 16.7).count();
                let long_gaps = gaps_ms.iter().filter(|&&g| g > 50.0).count();
                let report = serde_json::json!({
                    "renderer": std::env::var("SLINT_BACKEND").unwrap_or_default(),
                    "build": if cfg!(debug_assertions) { "debug" } else { "release" },
                    "stream_seconds": stream_secs,
                    "frames_while_streaming": stream.len(),
                    "draw_ms": {
                        "p50": percentile(&mut draw_ms, 0.5),
                        "p95": percentile(&mut draw_ms, 0.95),
                        "p99": percentile(&mut draw_ms, 0.99),
                        "max": percentile(&mut draw_ms, 1.0),
                        "over_16_7": over_frame,
                    },
                    "gap_between_frames_ms": {
                        "p50": percentile(&mut gaps_ms, 0.5),
                        "p95": percentile(&mut gaps_ms, 0.95),
                        "max": percentile(&mut gaps_ms, 1.0),
                        "over_50": long_gaps,
                    },
                    "cpu_seconds_while_streaming": cpu_stream,
                    "quiet_3s_less_motion": { "frames": quiet_frames, "cpu_seconds": cpu_quiet },
                    "hidden_3s": { "frames": hidden_frames, "cpu_seconds": cpu_hidden },
                });
                *run4.report.borrow_mut() = report;
                let _ = slint::quit_event_loop();
            });
        });
    });
}

#[test]
#[ignore = "needs a display: run under xvfb-run with --ignored (see the module's doc)"]
fn screens_a_on_screen() {
    let out = std::env::var_os("ATLAS_UI_A_OUT").map_or_else(|| PathBuf::from("target/ui-a"), PathBuf::from);
    assert!(std::fs::create_dir_all(&out).is_ok(), "can't make {}", out.display());
    let run = Rc::new(Run {
        out: out.clone(),
        scenes: scenes(),
        current: RefCell::default(),
        written: RefCell::default(),
        failure: RefCell::default(),
        report: RefCell::default(),
    });
    let r = run.clone();
    slint::Timer::single_shot(Duration::ZERO, move || step(&r, 0));
    let looped = slint::run_event_loop_until_quit();
    assert!(looped.is_ok(), "the event loop failed: {looped:?}");
    drop(run.current.borrow_mut().take());
    if let Some(e) = run.failure.borrow().as_ref() {
        panic!("{e}");
    }
    let report = run.report.borrow().clone();
    let text = serde_json::to_string_pretty(&report).unwrap_or_default();
    let _ = std::fs::write(out.join("frames.json"), &text);
    let _ = std::fs::write(out.join("index.txt"), run.written.borrow().join("\n"));
    #[allow(clippy::print_stdout)]
    {
        println!("pictures: {}\n{text}", run.written.borrow().join(", "));
    }
    // first that the counter counts at all: without this the two checks below would pass on a dead counter
    assert!(report["frames_while_streaming"].as_u64().is_some_and(|n| n > 100), "no frames recorded while streaming");
    // the page costs nothing when nothing moves
    assert_eq!(report["quiet_3s_less_motion"]["frames"], 0, "frames drawn with nothing moving");
    assert_eq!(report["hidden_3s"]["frames"], 0, "frames drawn while hidden");
}
