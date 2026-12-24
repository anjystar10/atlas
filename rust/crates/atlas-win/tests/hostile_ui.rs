//! # Clicks and keys in the real window, without a screen
//!
//! The whole window runs here on Slint's own test backend: no display, no event loop, time that moves when the test says
//! so. Mouse and key events go in at the bottom, as the window system would send them, and the services write down what
//! comes out. For what only a real window system can show (where a press lands), see `gate_app.rs`.
//!
//! Each case names the finding in REVIEW.md it holds closed.

#![allow(dead_code, unused_imports, clippy::unwrap_used, clippy::expect_used, missing_docs)] // a test

use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::Duration;

use atlas_win::app::{App, Options};
use atlas_win::mock::{MockAtlas, Scenario};
use atlas_win::services::{Bot, Bots, Chat, Event, Hub, Job, Message, Services, Voice};
use atlas_win::{LinkData, Shell, steady};
use i_slint_backend_testing::{ElementHandle, init_no_event_loop, mock_elapsed_time};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Model, SharedString};


/// Services that write down what reaches them. The chat takes what it is given but doesn't have it in the conversation
/// yet, as a slow one would.
#[derive(Default)]
struct Notes {
    answers: Mutex<Vec<(String, bool)>>,
    sent: Mutex<Vec<String>>,
    listened: Mutex<u32>,
    second: Mutex<u32>,
    /// What the job asks for; empty: something short.
    asks: Mutex<String>,
}

impl Notes {
    fn answers(&self) -> Vec<(String, bool)> {
        std::mem::take(&mut *self.answers.lock().unwrap())
    }
}

impl Bots for Notes {
    fn jobs(&self) -> Vec<Job> {
        vec![Job {
            id: "pay".into(),
            label: "TRADER // NEEDS YOU".into(),
            // a real job's clock: the card says something new every time it is read
            time: self.second.lock().unwrap().to_string(),
            title: "SEND 500 DOLLARS".into(),
            step: "Waiting for your OK".into(),
            lit: 4,
            counts: vec!["1/2 STEPS".into()],
            waiting: true,
            approval: true,
            request: "p-1".into(),
            state: "awaiting_approval".into(),
            asks: Some(self.asks.lock().unwrap().clone())
                .filter(|a| !a.is_empty())
                .unwrap_or("Send 500 dollars".into()),
            ..Job::default()
        }]
    }
    fn bots(&self) -> Vec<Bot> {
        Vec::new()
    }
    fn approve(&self, _job: &str, request: &str, allow: bool) {
        self.answers.lock().unwrap().push((request.to_owned(), allow));
    }
    fn answer(&self, _job: &str, _text: &str) {}
    fn summary(&self) -> Option<String> {
        None
    }
}

impl Chat for Notes {
    fn messages(&self) -> Vec<Message> {
        Vec::new()
    }
    fn send(&self, text: &str, _spoken: bool) -> bool {
        self.sent.lock().unwrap().push(text.to_owned());
        true
    }
    fn stop(&self) {}
    fn new_chat(&self) {}
    fn busy(&self) -> bool {
        false
    }
    fn status(&self) -> Option<String> {
        None
    }
    fn brain(&self) -> Option<String> {
        None
    }
}

impl Voice for Notes {
    fn listen(&self) {
        *self.listened.lock().unwrap() += 1;
    }
    fn cancel(&self) {}
    fn hush(&self) {}
    fn muted(&self) -> bool {
        false
    }
    fn set_muted(&self, _muted: bool) {}
    fn speaking(&self) -> bool {
        false
    }
}

struct World {
    app: App,
    notes: Arc<Notes>,
}

impl World {
    /// A window with these services, on this page (or the HUD). `scenario`: with the stand-in's chat instead.
    fn new(page: Option<&str>, scenario: Option<Scenario>) -> Self {
        let hub = Hub::new();
        let notes = Arc::new(Notes::default());
        let mut services: Services = MockAtlas::new(scenario.unwrap_or(Scenario::Fresh), hub.clone()).services();
        services.bots = notes.clone();
        services.voice = notes.clone();
        if scenario.is_none() {
            services.chat = notes.clone();
        }
        let options = Options {
            hud: Some(page.is_none()),
            page: page.map(str::to_owned),
            ephemeral: true,
            no_system: true,
            ..Options::default()
        };
        let app = App::with_services(options, &hub, services).unwrap();
        app.ui.window().set_size(LogicalSize::new(1180.0, 820.0));
        app.start();
        let w = Self { app, notes };
        w.pass(200);
        w
    }

    /// `ms` go by, on Slint's clock (timers, animations) and on the wall's (the yes button's rule).
    #[allow(clippy::unused_self)] // reads better as something the world does
    fn pass(&self, ms: u64) {
        for _ in 0..ms.div_ceil(50) {
            mock_elapsed_time(Duration::from_millis(50));
            sleep(Duration::from_millis(50));
        }
    }

    fn event(&self, e: WindowEvent) {
        self.app.ui.window().dispatch_event(e);
    }

    fn press(&self, position: LogicalPosition) {
        self.event(WindowEvent::PointerMoved { position });
        // what the app's own ear on winit's events does
        steady::pointer_down(steady::Place { x: position.x, y: position.y });
        self.event(WindowEvent::PointerPressed { position, button: PointerEventButton::Left });
    }

    fn release(&self, position: LogicalPosition) {
        self.event(WindowEvent::PointerReleased { position, button: PointerEventButton::Left });
    }

    fn click(&self, position: LogicalPosition) {
        self.press(position);
        self.release(position);
    }

    fn key(&self, text: impl Into<SharedString>) {
        let text = text.into();
        self.event(WindowEvent::KeyPressed { text: text.clone() });
        self.event(WindowEvent::KeyReleased { text });
    }

    fn typed(&self, words: &str) {
        for c in words.chars() {
            self.key(c);
        }
    }

    fn find(&self, label: &str) -> Option<ElementHandle> {
        ElementHandle::find_by_accessible_label(&self.app.ui, label).next()
    }

    /// The middle of the part with this label.
    fn at(&self, label: &str) -> LogicalPosition {
        let e = self.find(label).unwrap_or_else(|| panic!("nothing on screen is called {label:?}"));
        let (p, s) = (e.absolute_position(), e.size());
        LogicalPosition::new(p.x + s.width / 2.0, p.y + s.height / 2.0)
    }
}


fn may(w: &World) -> bool {
    w.app.ui.global::<LinkData>().get_peers().row_data(0).unwrap().may_control
}

#[test]
fn hostile_pages() {
    init_no_event_loop();
    let w = World::new(Some("link"), None);
    w.app.ui.window().set_size(LogicalSize::new(1180.0, 1700.0));
    w.pass(100);
    let title = w.app.ui.global::<LinkData>().get_peers().row_data(0).unwrap().allow_title.to_string();
    println!("switch: {title:?}, on: {}", may(&w));
    // the title's own words carry the label too: the switch is the last one
    let at = || {
        let e = ElementHandle::find_by_accessible_label(&w.app.ui, &title).last().unwrap();
        let (p, s) = (e.absolute_position(), e.size());
        LogicalPosition::new(p.x + s.width / 2.0, p.y + s.height / 2.0)
    };
    let mut lost = 0;
    for _ in 0..10 {
        let before = may(&w);
        let p = at();
        w.press(p);
        w.app.refresh(&Event::Link);
        w.pass(100);
        w.release(p);
        lost += u32::from(may(&w) == before);
    }
    println!("HOSTILE link: phone-control switch pressed while the link changes: {lost} of 10 lost (on now: {})", may(&w));
    if may(&w) {
        w.click(at());
    }
    // the page has only just appeared
    w.app.ui.global::<Shell>().set_page("home".into());
    w.pass(100);
    w.app.ui.global::<Shell>().set_page("link".into());
    w.pass(50);
    let was = may(&w);
    w.click(at());
    println!("HOSTILE link: control given 50 ms after the page appeared: {was} -> {}", may(&w));

    // DENY and keys in the HUD
    let w = World::new(None, None);
    w.pass(900);
    w.app.ui.invoke_focus_keys();
    w.key(Key::Tab);
    w.key(Key::Return);
    println!("HOSTILE keys: Tab, Enter: {:?}", w.notes.answers());
    for n in 2..8 {
        w.key(Key::Tab);
        w.key(Key::Return);
        println!("HOSTILE keys: Tab x{n}, Enter: {:?}", w.notes.answers());
    }
}
