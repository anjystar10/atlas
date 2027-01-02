//! # Clicks and keys in the real window, without a screen
//!
//! The whole window runs here on Slint's own test backend: no display, no event loop, time that moves when the test says
//! so. Mouse and key events go in at the bottom, as the window system would send them, and the services write down what
//! comes out. For what only a real window system can show (where a press lands), see `gate_app.rs`.
//!
//! Each case names the finding in REVIEW.md it holds closed.

#![allow(clippy::unwrap_used, clippy::expect_used, clippy::many_single_char_names, missing_docs)] // a test

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::thread::sleep;
use std::time::Duration;

use atlas_win::app::{App, Options};
use atlas_win::mock::{MockAtlas, Scenario};
use atlas_win::services::{Bot, Bots, Chat, Event, Hub, Job, Message, Services, Voice, Whose};
use atlas_win::{BotsData, ChatData, HomeData, LinkData, Shell, TradeData, steady};
use i_slint_backend_testing::{ElementHandle, init_no_event_loop, mock_elapsed_time};
use slint::platform::{Key, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, LogicalSize, Model, SharedString};

/// Services that write down what reaches them. The chat takes what it is given but doesn't have it in the conversation
/// yet, as a slow one would.
#[derive(Default)]
struct Notes {
    answers: Mutex<Vec<(String, bool)>>,
    sent: Mutex<Vec<String>>,
    /// For each of them: was it a yes of his?
    yes: Mutex<Vec<bool>>,
    /// The conversation.
    said: Mutex<Vec<Message>>,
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
    fn answer(&self, _job: &str, _question: &str, _text: &str) {}
    fn summary(&self) -> Option<String> {
        None
    }
}

impl Chat for Notes {
    fn messages(&self) -> Vec<Message> {
        self.said.lock().unwrap().clone()
    }
    fn send(&self, text: &str, whose: Whose) -> bool {
        self.sent.lock().unwrap().push(text.to_owned());
        self.yes.lock().unwrap().push(whose.judge(text).no.is_none());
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
            // a frame is drawn, and the buttons report where they are
            steady::frame();
            mock_elapsed_time(Duration::from_millis(50));
            sleep(Duration::from_millis(50));
        }
    }

    /// One event, and the end of the event loop's pass it came in.
    fn event(&self, e: WindowEvent) {
        self.app.ui.window().dispatch_event(e);
        steady::loop_ended();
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
        if [Key::Tab, Key::Backtab].map(SharedString::from).contains(&text) {
            steady::tab_down();
        }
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

/// P7-R8: a second goes by, and the jobs are read again, while the button is held down.
fn a_press_survives_a_new_reading_of_the_jobs() {
    let w = World::new(None, None);
    w.pass(900);
    for (label, allow) in [("DENY", false), ("ALLOW", true), ("DENY", false)] {
        let at = w.at(label);
        w.press(at);
        *w.notes.second.lock().unwrap() += 1;
        w.app.refresh(&Event::Jobs);
        w.pass(150);
        w.release(at);
        assert_eq!(w.notes.answers(), [("p-1".to_owned(), allow)], "a click on {label} was lost");
    }
    // P7-R9, in the window: the second click of two doesn't count, on ALLOW; DENY never waits
    w.pass(900);
    w.click(w.at("ALLOW"));
    w.click(w.at("ALLOW"));
    assert_eq!(w.notes.answers().len(), 1);
    w.click(w.at("DENY"));
    w.click(w.at("DENY"));
    assert_eq!(w.notes.answers().len(), 2);
    // nor can another program press ALLOW through the accessibility tree
    w.pass(900);
    w.find("ALLOW").unwrap().invoke_accessible_default_action();
    assert!(w.notes.answers().is_empty());
    // the terminal comes up over the lower half and covers nothing here; full, it covers the cards
    w.app.ui.set_term_open(true);
    w.app.ui.set_term_full(true);
    w.pass(200);
    w.app.ui.set_term_open(false);
    w.click(w.at("ALLOW"));
    assert!(w.notes.answers().is_empty(), "it was covered a moment ago");
}

/// R25-R8: Atlas loses the keyboard to another window while ALLOW has the focus. It doesn't get it back by itself.
fn allow_gives_up_the_focus_when_another_window_comes() {
    let w = World::new(None, None);
    w.app.ui.invoke_focus_keys();
    w.pass(900);
    for _ in 0..2 {
        w.key(Key::Tab);
    }
    w.event(WindowEvent::WindowActiveChanged(false));
    w.pass(100);
    w.event(WindowEvent::WindowActiveChanged(true));
    w.pass(1000);
    w.key(Key::Return);
    assert!(w.notes.answers().is_empty(), "an Enter meant for another window answered");
    // the window's own keys work at once, and Tab comes to ALLOW as before
    w.key(" ");
    assert_eq!(*w.notes.listened.lock().unwrap(), 1, "Space talks");
    for _ in 0..2 {
        w.key(Key::Tab);
    }
    w.key(Key::Return);
    assert_eq!(w.notes.answers(), [("p-1".to_owned(), true)]);
}

/// P7-R11: Space held down in the HUD is one press.
fn holding_space_listens_once() {
    let w = World::new(None, None);
    w.app.ui.invoke_focus_keys();
    w.event(WindowEvent::KeyPressed { text: " ".into() });
    for _ in 0..5 {
        w.event(WindowEvent::KeyPressRepeated { text: " ".into() });
    }
    w.event(WindowEvent::KeyReleased { text: " ".into() });
    assert_eq!(*w.notes.listened.lock().unwrap(), 1);
}

/// R8-R8: a click in the text to place the cursor leaves the typing there, and Enter sends one message.
fn a_message_to_a_bot_is_typed_and_sent() {
    let w = World::new(Some("bots"), None);
    let d = w.app.ui.global::<BotsData>();
    d.invoke_open_row("research".into(), false);
    w.pass(100);
    let before = d.get_c_messages().row_count();
    let field = w.at("Message Research Bot");
    w.click(field);
    w.typed("hello");
    w.pass(700); // two quick clicks would be a double click, which selects the word
    w.click(field);
    w.typed(" you");
    let words = d.get_composer();
    assert!(words.contains("hello") && words.contains("you"), "the typing went elsewhere: {words:?}");
    w.key(Key::Return);
    w.event(WindowEvent::KeyPressRepeated { text: Key::Return.into() });
    assert_eq!(d.get_composer(), "", "Enter didn't send");
    let messages = d.get_c_messages();
    assert_eq!(messages.row_count(), before + 1);
    let last = messages.row_data(before).unwrap();
    assert!(last.you && last.text == words, "{last:?}");
    // the list is the same object as before: nothing on the page was built anew
    assert_eq!(messages, d.get_c_messages());
}

/// ONE-R7: a yes written to Atlas approves things, so a message carries whether his own hand wrote and sent it. Without that it goes
/// all the same, and is no yes.
fn a_message_is_a_yes_only_in_his_own_hand() {
    // the chat's box, and the HUD's line
    for page in [Some("chat"), None] {
        let w = World::new(page, None);
        let at = if page.is_some() { "Ask Atlas" } else { "Type to Atlas" };
        let data = w.app.ui.global::<ChatData>();
        let put = |words: &str| {
            if page.is_some() { data.set_draft(words.into()) } else { w.app.ui.set_term_input(words.into()) }
        };
        let went = |words: &str, yes: bool, why: &str| {
            assert_eq!(std::mem::take(&mut *w.notes.sent.lock().unwrap()), [words], "{at}: {why}: it must go");
            assert_eq!(std::mem::take(&mut *w.notes.yes.lock().unwrap()), [yes], "{at}: {why}");
            put("");
            w.pass(1000);
        };
        let click_in_it = || {
            w.pass(1000);
            w.click(w.at(at));
            w.pass(1000);
        };
        if page.is_none() {
            // his press on TEXT opens the line and brings the keyboard there
            w.pass(1000);
            w.click(w.at("TEXT"));
            w.pass(300);
            assert!(w.app.ui.get_term_open());
        } else {
            click_in_it();
        }
        w.typed("yes");
        w.key(Key::Return);
        went("yes", true, "his own yes");
        put("yes please");
        click_in_it();
        w.key(Key::Return);
        went("yes please", false, "somebody else's words");
        put("go ahea");
        click_in_it();
        w.typed("d");
        w.key(Key::Return);
        went("go ahead", false, "one letter of his");
        // the keyboard comes back from another window
        click_in_it();
        w.event(WindowEvent::WindowActiveChanged(false));
        w.pass(100);
        w.event(WindowEvent::WindowActiveChanged(true));
        w.pass(1000);
        w.typed("yeah");
        w.key(Key::Return);
        went("yeah", false, "an Enter he may have meant for that one");
        click_in_it();
        w.typed("yes, do it");
        if page.is_some() {
            w.click(w.at("Send"));
        } else {
            w.key(Key::Return);
        }
        went("yes, do it", true, "his own again");
    }

    // Ask Again sends words of his, but a button does it
    let w = World::new(Some("chat"), None);
    let line = |user: bool, text: &str| Message { user, text: text.into(), source: String::new(), steps: vec![] };
    *w.notes.said.lock().unwrap() = vec![line(true, "yes, send it"), line(false, "Done.")];
    w.app.refresh(&Event::Chat);
    w.pass(100);
    w.app.ui.global::<ChatData>().invoke_ask_again(1);
    assert_eq!(*w.notes.sent.lock().unwrap(), ["yes, send it"]);
    assert_eq!(*w.notes.yes.lock().unwrap(), [false], "Ask Again was a yes");
}

/// For his own try: a bot of the stand-ins that waits for an answer in words, and goes on when it has one.
fn a_bot_waits_for_an_answer_in_words() {
    let w = World::new(Some("bots"), None);
    let d = w.app.ui.global::<BotsData>();
    d.invoke_open_row("planner".into(), false);
    w.pass(1000);
    assert!(d.get_c_question() == "q-launch-day" && d.get_c_asked().contains("Which day"));
    w.click(w.at("Message Planner Bot"));
    w.typed("Friday");
    w.pass(1000);
    w.key(Key::Return);
    w.pass(100);
    assert_eq!(d.get_c_question(), "", "it still asks");
    let messages = d.get_c_messages();
    let last = messages.row_data(messages.row_count() - 1).unwrap();
    assert!(last.you && last.text == "Friday", "{last:?}");
}

/// ONE-R5: Enter in the box that answers a question is a yes: he brought the keyboard there, and he wrote the words.
fn an_answer_in_words_is_his() {
    // both boxes an answer can be written in: a conversation's, and the one on a mission's page
    for (label, mission) in [("Message Research Bot", false), ("Your answer", true)] {
        let w = World::new(Some("bots"), None);
        w.app.ui.window().set_size(LogicalSize::new(1180.0, 1700.0));
        let d = w.app.ui.global::<BotsData>();
        let sent = Rc::new(RefCell::new(Vec::<String>::new()));
        let (note, card, weak) = (sent.clone(), sent.clone(), w.app.ui.as_weak());
        d.on_say(move |field, q, words| {
            assert!(q == "q-words" && steady::saying_yes(&q) && (field == "answer") == mission);
            card.borrow_mut().push(words.into());
        });
        // what the service is asked, if it would take it as a yes to this question
        let take = move |q: SharedString| {
            let ui = weak.unwrap();
            let d = ui.global::<BotsData>();
            assert!(q == "q-words" && steady::saying_yes(&q));
            note.borrow_mut().push(if mission { d.get_f_answer() } else { d.get_composer() }.into());
        };
        if mission {
            d.invoke_open_mission("m-research".into());
            d.set_m_question("Shall I buy one?".into());
            d.set_m_question_id("q-words".into());
            d.on_answer(take);
        } else {
            d.invoke_open_row("research".into(), false);
            d.set_c_question("q-words".into());
            d.on_send(take);
        }
        let holds = || if mission { d.get_f_answer() } else { d.get_composer() };
        // somebody else's doing: no key, no click
        let put = |words: &str| if mission { d.set_f_answer(words.into()) } else { d.set_composer(words.into()) };
        let took = || std::mem::take(&mut *sent.borrow_mut());
        let click_in_it = || {
            w.pass(1000); // the button has been there, and it is no double click
            w.click(w.at(label));
            w.pass(1000);
        };
        // nothing went; the words stand on a card of their own (ONE-R8), and he turns it away
        let on_a_card = |words: &str, why: &str| {
            assert!(took().is_empty(), "{label}: {why}");
            assert_eq!(d.get_w_words(), words, "{label}: no card with the words");
            w.pass(100);
            assert!(w.find("Send This as Your Answer?").is_some());
            w.key(Key::Escape);
            w.pass(100);
            assert!(took().is_empty() && d.get_w_field().is_empty() && w.find("Send This as Your Answer?").is_none());
        };
        let empty = || {
            while !holds().is_empty() {
                let before = holds();
                w.key(Key::Backspace);
                assert_ne!(holds(), before, "the keyboard isn't in the box");
            }
        };
        w.pass(1000);

        // his click, his words
        click_in_it();
        w.typed("no");
        w.key(Key::Return);
        assert_eq!(took(), ["no"], "{label}: his own answer was lost");
        // Tab to Send and back
        w.key(Key::Tab);
        w.key(Key::Backtab);
        w.typed("!");
        w.key(Key::Return);
        assert_eq!(took(), ["no!"], "{label}: his own Tab brings the keyboard too");
        // and with a click on Send
        w.pass(1000);
        w.click(w.at("Send"));
        assert_eq!(took(), ["no!"], "{label}: his words, his click");

        // words he didn't write, alone and with his own after them
        put("yes");
        click_in_it();
        w.key(Key::Return);
        on_a_card("yes", "somebody else's words were his answer");
        click_in_it();
        w.typed("!");
        assert_eq!(holds(), "yes!");
        w.key(Key::Return);
        on_a_card("yes!", "one letter of his made the rest his");
        w.pass(1000);
        w.click(w.at("Send"));
        on_a_card("yes!", "his click on Send made the words his");
        click_in_it();
        empty();
        w.typed("ok");
        w.key(Key::Return);
        assert_eq!(took(), ["ok"], "{label}: in an empty box he starts anew");

        // the same words put there again after the box was emptied aren't the ones he typed
        put("");
        w.pass(100);
        put("ok");
        w.pass(100);
        w.key(Key::Return);
        on_a_card("ok", "his words of before answered again");
        click_in_it();
        empty();
        w.typed("ok");

        // the keyboard comes back from another window: he wrote it, but the Enter may be meant for that one
        w.event(WindowEvent::WindowActiveChanged(false));
        w.pass(100);
        w.event(WindowEvent::WindowActiveChanged(true));
        w.pass(1000);
        w.typed("!");
        assert_eq!(holds(), "ok!", "{label}: the keyboard is in the box again");
        w.key(Key::Return);
        assert!(took().is_empty(), "{label}: an Enter he didn't aim at the box answered");
        click_in_it();
        w.key(Key::Return);
        assert_eq!(took(), ["ok!"], "{label}: once he clicks in it, it counts");

        // what he dictated, or a keyboard of his wrote for him: he reads it on the card and presses its yes, calmly
        put("Bẹẹni, ra a");
        click_in_it();
        w.key(Key::Return);
        w.pass(100);
        put("something else by now");
        w.click(w.at("Send It"));
        assert!(took().is_empty() && !d.get_w_field().is_empty(), "{label}: the card answered before he could read it");
        w.pass(1000);
        w.click(w.at("Send It"));
        assert_eq!(took(), ["Bẹẹni, ra a"], "{label}: the words on the card, not what the box holds by now");
        assert!(d.get_w_field().is_empty());

        // a long one has to have been in view to its end; Tab and Enter alone don't do (ONE-R9), and it says what was asked
        let long = "Yes, buy it, but only if it is on sale. ".repeat(400);
        put(&long);
        d.set_c_asked("Shall I buy one?".into());
        click_in_it();
        w.key(Key::Return);
        w.pass(100);
        assert!(w.find("It asks: Shall I buy one?").is_some(), "{label}: the card doesn't say what was asked");
        for _ in 0..2 {
            w.key(Key::Tab);
        }
        w.pass(1000);
        w.key(Key::Return);
        assert!(took().is_empty() && !d.get_w_field().is_empty(), "{label}: sent without having been read");
        for page in 0..40 {
            w.key(if page < 15 { Key::PageUp } else { Key::PageDown });
            w.pass(50);
        }
        w.pass(1000);
        w.key(Key::Return);
        assert_eq!(took(), [long.as_str()], "{label}: read to its end, it counts");
    }
}

/// R8-R7: a message arrives, and the bots' list is read again, while Deny is held down.
fn a_press_on_a_bots_card_survives_too() {
    let w = World::new(Some("bots"), None);
    let d = w.app.ui.global::<BotsData>();
    d.invoke_open_row("inbox".into(), false);
    w.pass(900);
    // too soon after the card moved, or at the second click of two, Allow Once does nothing; the card stays open
    let open = || d.get_c_messages().iter().any(|m| m.open);
    assert!(open());
    let at = w.at("Allow Once");
    w.app.ui.global::<Shell>().set_dim(true);
    w.pass(150);
    w.app.ui.global::<Shell>().set_dim(false);
    w.click(at);
    assert!(open(), "it was under a sheet a moment ago");
    let at = w.at("Deny");
    w.press(at);
    w.app.refresh(&Event::Jobs);
    w.pass(150);
    w.release(at);
    assert!(!open(), "a click on Deny was lost");
}

/// R8-R9: the first click outside a sheet closes it, and so does Escape, at once.
fn a_sheet_closes_at_the_first_click_outside_and_on_escape() {
    let w = World::new(Some("bots"), None);
    let d = w.app.ui.global::<BotsData>();
    d.invoke_open_row("t-launch".into(), true);
    w.pass(100);
    let outside = LogicalPosition::new(300.0, 780.0);
    for close in [&(|| w.click(outside)) as &dyn Fn(), &|| w.key(Key::Escape)] {
        d.invoke_group_settings();
        w.pass(100);
        assert_eq!(d.get_sheet(), "group");
        close();
        w.pass(50);
        assert_eq!(d.get_sheet(), "");
    }
}

/// UIA-R3: Escape closes the chat's sheets. P7-R9: their yes waits like every other.
fn the_new_chat_sheet_closes_on_escape_and_its_yes_waits() {
    let w = World::new(Some("chat"), Some(Scenario::Conversation));
    let sheet = "Start a New Chat?";
    w.click(w.at("New chat"));
    w.pass(100);
    assert!(w.find(sheet).is_some());
    w.key(Key::Escape);
    w.pass(100);
    assert!(w.find(sheet).is_none(), "Escape didn't close it");
    w.click(w.at("New chat"));
    w.pass(300);
    let yes = w.at("New Chat");
    w.click(yes);
    w.pass(100);
    assert!(w.find(sheet).is_some(), "0.3 s is too soon to have read it");
    w.pass(1000);
    w.click(yes);
    w.pass(100);
    assert!(w.find(sheet).is_none(), "a calm yes counts");
}

/// R25-R4: the switches that give something away wait like every yes, taking it back always counts, and a link event
/// never takes a press away.
fn control_is_given_calmly_and_taken_back_always() {
    let w = World::new(Some("link"), None);
    w.app.ui.window().set_size(LogicalSize::new(1180.0, 1700.0));
    w.pass(100);
    let d = w.app.ui.global::<LinkData>();
    let title = d.get_peers().row_data(0).unwrap().allow_title.to_string();
    let may = || d.get_peers().row_data(0).unwrap().may_control;
    let at = || {
        // the title's words carry the label too: the switch comes last
        let e = ElementHandle::find_by_accessible_label(&w.app.ui, &title).last().unwrap();
        let (p, s) = (e.absolute_position(), e.size());
        LogicalPosition::new(p.x + s.width / 2.0, p.y + s.height / 2.0)
    };
    let press_through_an_event = || {
        let p = at();
        w.press(p);
        w.app.refresh(&Event::Link);
        w.pass(100);
        w.release(p);
    };
    if may() {
        w.click(at());
    }
    assert!(!may());
    for _ in 0..5 {
        w.pass(1000);
        press_through_an_event();
        assert!(may(), "a calm press was lost");
        // off again, at once
        press_through_an_event();
        assert!(!may(), "taking control away was lost");
    }
    // the page has only just appeared
    w.app.ui.global::<Shell>().set_page("home".into());
    w.pass(100);
    w.app.ui.global::<Shell>().set_page("link".into());
    w.pass(50);
    w.click(at());
    assert!(!may(), "control was given 50 ms after the page appeared");
    // nor by a program, through the accessibility tree
    w.pass(1000);
    for e in ElementHandle::find_by_accessible_label(&w.app.ui, &title) {
        e.invoke_accessible_default_action();
    }
    assert!(!may());
}

/// R25-R4: whatever a new button may call, only a press on the yes button says yes.
fn no_callback_says_yes_by_itself() {
    let w = World::new(Some("home"), None);
    w.pass(900);
    w.app.ui.invoke_approve("pay".into(), "p-1".into(), true);
    w.app.ui.global::<HomeData>().invoke_approve("pay".into(), "p-1".into(), true);
    assert!(w.notes.answers().is_empty(), "a callback alone allowed a request");
    let link = w.app.ui.global::<LinkData>();
    let peer = link.get_peers().row_data(0).unwrap();
    link.invoke_allow(peer.id.clone(), false);
    link.invoke_allow(peer.id, true);
    assert!(!link.get_peers().row_data(0).unwrap().may_control);
    link.invoke_share_keys_changed(false);
    link.invoke_share_keys_changed(true);
    assert!(!link.get_share_keys());
    let bots = w.app.ui.global::<BotsData>();
    bots.invoke_open_row("inbox".into(), false);
    let card = bots.get_c_messages().iter().find(|m| m.open).unwrap();
    bots.invoke_approve(card.mission, card.approval_id, true, "".into());
    assert!(bots.get_c_messages().iter().any(|m| m.open), "a callback alone allowed a bot's request");
    bots.invoke_open_mission("m-research".into());
    bots.invoke_mission_key("pause".into());
    assert!(bots.get_m_paused());
    bots.invoke_mission_key("resume".into());
    assert!(bots.get_m_paused(), "a callback alone resumed a mission");
}

/// R25-R9: a yes names exactly what it is for, the bot or the question too; and his calm press still gets through.
fn every_yes_says_to_what_and_still_counts() {
    let w = World::new(Some("bots"), None);
    w.app.ui.window().set_size(LogicalSize::new(1180.0, 2600.0));
    let d = w.app.ui.global::<BotsData>();
    d.invoke_open_row("research".into(), false);
    d.invoke_info_here();
    d.invoke_info_key("pause".into(), "".into());
    w.pass(1000);
    assert!(d.get_i_paused() && d.get_i_id() == "research");
    w.click(w.at("Resume"));
    w.pass(100);
    assert!(!d.get_i_paused(), "a paused bot didn't start again");
    // one more thing it may do
    let level = |i: usize| d.get_i_access().row_data(i).unwrap().level;
    let row = (0..d.get_i_access().row_count()).find(|i| level(*i) != "write").unwrap();
    let mut chips: Vec<LogicalPosition> = Vec::new();
    for e in ElementHandle::find_by_accessible_label(&w.app.ui, "Act") {
        let (p, s) = (e.absolute_position(), e.size());
        let middle = LogicalPosition::new(p.x + s.width / 2.0, p.y + s.height / 2.0);
        if chips.iter().all(|c| (c.y - middle.y).abs() > 5.0) {
            chips.push(middle);
        }
    }
    chips.sort_by(|a, b| a.y.total_cmp(&b.y));
    w.pass(1000);
    w.click(chips[row]);
    w.pass(100);
    assert_eq!(level(row), "write");
    // more of today's budget: the question says for whom
    d.invoke_info_key("give-more".into(), "".into());
    w.pass(1000);
    let title = format!("Give {} More Today?", d.get_i_name());
    assert!(w.find(&title).is_some(), "the sheet doesn't say {title:?}");
    w.click(w.at("Give More"));
    w.pass(100);
    assert_eq!(d.get_sheet(), "", "a calm yes was lost");

    // trading: the first press only brings the question, which has a ticket of its own
    let w = World::new(Some("trade"), None);
    w.app.ui.window().set_size(LogicalSize::new(1180.0, 1700.0));
    let d = w.app.ui.global::<TradeData>();
    d.invoke_stop();
    w.pass(1000);
    w.click(w.at("Stop Trading"));
    w.pass(1000);
    assert!(d.get_killed());
    w.click(w.at("Turn Trading Back On"));
    w.pass(1000);
    assert!(d.get_killed() && d.get_sheet() == "confirm" && !d.get_answers().is_empty());
    let yes = ElementHandle::find_by_accessible_label(&w.app.ui, "Turn Trading Back On").last().unwrap();
    let (p, s) = (yes.absolute_position(), yes.size());
    w.click(LogicalPosition::new(p.x + s.width / 2.0, p.y + s.height / 2.0));
    w.pass(100);
    assert!(!d.get_killed(), "a calm yes was lost");
}

/// R25-R4: Stop stays where it is and is never made anew: he presses it, the mission pauses by itself, he lets go.
fn stop_never_becomes_resume() {
    let w = World::new(Some("bots"), None);
    w.app.ui.window().set_size(LogicalSize::new(1180.0, 1700.0));
    let d = w.app.ui.global::<BotsData>();
    d.invoke_open_mission("m-research".into());
    w.pass(200);
    let (stop, pause) = (w.at("Stop"), w.at("Pause"));
    // to the pixel in the same place, whatever stands beside it
    d.invoke_mission_key("pause".into());
    w.pass(100);
    assert_eq!(w.at("Stop"), stop, "Stop moved when Resume came");
    assert_eq!(w.at("Resume"), pause, "Resume stands where Pause was");
    w.pass(1000);
    w.click(w.at("Resume"));
    w.pass(200);
    assert!(!d.get_m_paused());
    // what the page does when the mission pauses by itself: it is drawn again, paused
    w.press(stop);
    d.invoke_mission_key("pause".into());
    w.pass(100);
    assert!(d.get_m_paused());
    w.release(stop);
    assert!(!d.get_m_paused() || d.get_m_done(), "the press on Stop was lost");
    // Resume comes where Pause was: a press meant for Pause doesn't resume
    let w = World::new(Some("bots"), None);
    w.app.ui.window().set_size(LogicalSize::new(1180.0, 1700.0));
    let d = w.app.ui.global::<BotsData>();
    d.invoke_open_mission("m-research".into());
    w.pass(900);
    d.invoke_mission_key("pause".into());
    w.pass(100);
    w.click(pause);
    assert!(d.get_m_paused(), "Resume counted as soon as it came");
    w.pass(1000);
    w.click(w.at("Resume"));
    assert!(!d.get_m_paused(), "a calm Resume counts");
}

/// R25-R5: Tab comes to DENY before ALLOW, Enter answers, and Space talks whatever has the focus.
fn keys_in_the_hud() {
    let w = World::new(None, None);
    w.app.ui.invoke_focus_keys();
    w.pass(900);
    w.key(Key::Tab);
    w.key(Key::Return);
    assert_eq!(w.notes.answers(), [("p-1".to_owned(), false)], "the first stop is DENY");
    w.key(Key::Return);
    assert!(w.notes.answers().is_empty(), "the focus went back to the window");
    w.key(Key::Tab);
    w.key(Key::Tab);
    w.key(" ");
    assert!(w.notes.answers().is_empty(), "Space pressed ALLOW");
    assert_eq!(*w.notes.listened.lock().unwrap(), 1, "Space talks");
    w.key(Key::Return);
    assert_eq!(w.notes.answers(), [("p-1".to_owned(), true)]);
}

/// Home: Allow and Deny name the request their line showed; a long one is shown whole before it can be allowed.
fn home_asks_and_answers() {
    let w = World::new(Some("home"), None);
    w.pass(900);
    // the list stands at the left of the page, and nothing of Atlas's face lies over it
    let deny = w.find("Deny").unwrap().absolute_position();
    assert!((deny.x - (232.0 + 48.0)).abs() < 2.0, "the list begins at {}", deny.x);
    let (face, apps) = (w.find("Talk to Atlas").unwrap(), w.find("Apps, 0").unwrap());
    let list_ends = 232.0 + 48.0 + 420.0_f32.min((1180.0 - 232.0) * 0.44);
    assert!(face.absolute_position().x > list_ends && apps.absolute_position().x > list_ends);
    w.click(w.at("Allow"));
    assert_eq!(w.notes.answers(), [("p-1".to_owned(), true)]);
    w.pass(600);
    w.click(w.at("Deny"));
    assert_eq!(w.notes.answers(), [("p-1".to_owned(), false)]);
    // the job asks for something else, at length
    *w.notes.asks.lock().unwrap() = "Send 500 dollars to Bob Ltd, ".repeat(9);
    w.app.refresh(&Event::Jobs);
    w.pass(900);
    w.click(w.at("Allow"));
    w.pass(100);
    assert!(w.find("Allow This?").is_some() && w.notes.answers().is_empty(), "it has to be seen whole first");
    w.pass(900);
    // the sheet's own yes comes last: it lies over the page's (a button's words carry its label too)
    let yes = ElementHandle::find_by_accessible_label(&w.app.ui, "Allow").last().unwrap();
    assert_ne!(yes.absolute_position(), w.find("Allow").unwrap().absolute_position());
    let (p, s) = (yes.absolute_position(), yes.size());
    w.click(LogicalPosition::new(p.x + s.width / 2.0, p.y + s.height / 2.0));
    assert_eq!(w.notes.answers(), [("p-1".to_owned(), true)]);
    w.pass(100);
    assert!(w.find("Allow This?").is_none());
}

/// UIA-R2: Enter held down, or pressed twice before the conversation has the words, is one message.
fn the_same_words_go_out_once() {
    let w = World::new(Some("chat"), None);
    w.click(w.at("Ask Atlas"));
    w.typed("yes");
    assert_eq!(w.app.ui.global::<ChatData>().get_draft(), "yes");
    w.event(WindowEvent::KeyPressed { text: Key::Return.into() });
    w.event(WindowEvent::KeyPressRepeated { text: Key::Return.into() });
    w.event(WindowEvent::KeyReleased { text: Key::Return.into() });
    w.key(Key::Return);
    assert_eq!(*w.notes.sent.lock().unwrap(), ["yes"]);
}

/// One test, one thread: the window's state belongs to the thread it was made on. Every case runs, whatever the ones
/// before it did.
#[test]
fn clicks_and_keys() {
    init_no_event_loop();
    let cases: [(&str, fn()); 17] = [
        ("a bot waits for an answer in words", a_bot_waits_for_an_answer_in_words),
        ("a message is a yes only in his own hand", a_message_is_a_yes_only_in_his_own_hand),
        ("an answer in words is his", an_answer_in_words_is_his),
        ("ALLOW gives up the focus", allow_gives_up_the_focus_when_another_window_comes),
        ("every yes says to whom", every_yes_says_to_what_and_still_counts),
        ("a press survives a new reading of the jobs", a_press_survives_a_new_reading_of_the_jobs),
        ("holding Space listens once", holding_space_listens_once),
        ("a message to a bot is typed and sent", a_message_to_a_bot_is_typed_and_sent),
        ("a press on a bot's card survives too", a_press_on_a_bots_card_survives_too),
        ("a sheet closes outside and on Escape", a_sheet_closes_at_the_first_click_outside_and_on_escape),
        ("the new chat's sheet", the_new_chat_sheet_closes_on_escape_and_its_yes_waits),
        ("Home asks and answers", home_asks_and_answers),
        ("control is given calmly", control_is_given_calmly_and_taken_back_always),
        ("no callback says yes by itself", no_callback_says_yes_by_itself),
        ("Stop never becomes Resume", stop_never_becomes_resume),
        ("keys in the HUD", keys_in_the_hud),
        ("the same words go out once", the_same_words_go_out_once),
    ];
    let failed: Vec<&str> =
        cases.into_iter().filter(|(_, case)| std::panic::catch_unwind(case).is_err()).map(|(name, _)| name).collect();
    assert!(failed.is_empty(), "{failed:?}");
}
